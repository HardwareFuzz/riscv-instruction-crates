use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Data, DeriveInput, Field, Fields, FieldsNamed, Ident, Meta, Token, punctuated::Punctuated,
    spanned::Spanned as _,
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct SequenceArgs {
    catalog_instruction: Option<String>,
    result_uniqueness: BTreeMap<String, String>,
    result_requirements: BTreeMap<String, Vec<String>>,
    result_normative_reference: BTreeMap<String, String>,
    result_dependencies: BTreeMap<String, Vec<String>>,
    result_source_operands: BTreeMap<String, Vec<String>>,
    result_memory_read_widths_bits: BTreeMap<String, Vec<u16>>,
    result_memory_read_address_operands: BTreeMap<String, Vec<String>>,
    result_memory_read_count: BTreeMap<String, u16>,
    result_legality_extensions: BTreeMap<String, Vec<String>>,
    result_reads_destination: BTreeMap<String, bool>,
    result_contract_evidence: BTreeMap<String, String>,
    result_contract_complete: BTreeMap<String, bool>,
    memory_base: Option<String>,
    memory_base_fixed: Option<u8>,
    csr: Option<String>,
    csr_source: Option<String>,
    csr_immediate: Option<String>,
    record_only_result: Option<String>,
    pc_relative: Option<String>,
    pc_relative_fixed: Option<u8>,
    indirect_control_flow: Option<String>,
    control_flow_link: Option<String>,
    control_flow_link_fixed: Option<u8>,
    direct_control_flow: Option<String>,
    direct_control_flow_immediate: Option<String>,
    stack_frame_operation: Option<String>,
    stack_frame_operand: Option<String>,
    privileged_return: Option<String>,
    privileged_wait: Option<String>,
    lr_sc: Option<String>,
    integer_division: Option<String>,
    integer_add_sub: Option<String>,
    integer_comparison: Option<String>,
    integer_multiply: Option<String>,
    integer_shift: Option<String>,
    integer_shamt: Option<String>,
    integer_shamt_operand: Option<String>,
    integer_bitmanip: Option<String>,
    integer_unary_bitmanip: Option<String>,
    integer_crypto: Option<String>,
    integer_crypto_immediate_operand: Option<String>,
    scalar_integer_dependency: Option<String>,
    table_jump_index: Option<String>,
    touches_floating_point: bool,
    floating_point_operand_formats: Vec<(String, String)>,
    floating_rounding_mode: Option<String>,
    vector_instruction: Option<String>,
    vector_mask: Option<String>,
    vector_implicit_v0: bool,
}

fn result_spec_method_body(args: &SequenceArgs) -> TokenStream {
    let result_arms = args.result_uniqueness.keys().map(|operand| {
        let classification = match args.result_uniqueness[operand].as_str() {
            "normatively_unique" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::NormativelyUnique
            },
            "conditionally_unique" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::ConditionallyUnique
            },
            "architecturally_variable" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::ArchitecturallyVariable
            },
            "unknown" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown
            },
            _ => unreachable!("result uniqueness was validated while parsing"),
        };
        let requirements = args
            .result_requirements
            .get(operand)
            .into_iter()
            .flatten()
            .map(|requirement| match requirement.as_str() {
                "same_xlen" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameXlen },
                "same_isa_extensions" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameIsaExtensions },
                "same_explicit_operand_values" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameExplicitOperandValues },
                "same_relevant_architectural_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameRelevantArchitecturalState },
                "same_program_counter" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameProgramCounter },
                "same_memory_bytes" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameMemoryBytes },
                "naturally_aligned_memory_access" => quote! { ::riscv_instruction_types::InstructionResultRequirement::NaturallyAlignedMemoryAccess },
                "stable_shared_memory_observation" => quote! { ::riscv_instruction_types::InstructionResultRequirement::StableSharedMemoryObservation },
                "same_hart_and_platform_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameHartAndPlatformState },
                "same_floating_point_configuration" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameFloatingPointConfiguration },
                "same_rounding_mode_and_fp_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameRoundingModeAndFpState },
                "same_vector_configuration" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameVectorConfiguration },
                _ => unreachable!("result requirement was validated while parsing"),
            });
        let dependencies = args
            .result_dependencies
            .get(operand)
            .into_iter()
            .flatten()
            .map(|dependency| match dependency.as_str() {
                "explicit_operands" => quote! { ::riscv_instruction_types::InstructionResultDependency::ExplicitOperands },
                "execution_configuration" => quote! { ::riscv_instruction_types::InstructionResultDependency::ExecutionConfiguration },
                "memory_contents" => quote! { ::riscv_instruction_types::InstructionResultDependency::MemoryContents },
                "program_counter" => quote! { ::riscv_instruction_types::InstructionResultDependency::ProgramCounter },
                "architectural_state" => quote! { ::riscv_instruction_types::InstructionResultDependency::ArchitecturalState },
                "hart_or_platform_state" => quote! { ::riscv_instruction_types::InstructionResultDependency::HartOrPlatformState },
                "concurrent_state" => quote! { ::riscv_instruction_types::InstructionResultDependency::ConcurrentState },
                _ => unreachable!("result dependency was validated while parsing"),
            });
        let source_operands = args
            .result_source_operands
            .get(operand)
            .into_iter()
            .flatten()
            .map(|value| quote! { #value });
        let memory_read_widths_bits = args
            .result_memory_read_widths_bits
            .get(operand)
            .into_iter()
            .flatten()
            .map(|value| quote! { #value });
        let memory_read_address_operands = args
            .result_memory_read_address_operands
            .get(operand)
            .into_iter()
            .flatten()
            .map(|value| quote! { #value });
        let memory_read_count = args
            .result_memory_read_count
            .get(operand)
            .copied()
            .unwrap_or_default();
        let legality_extensions = args
            .result_legality_extensions
            .get(operand)
            .into_iter()
            .flatten()
            .map(|value| quote! { #value });
        let reads_destination = args
            .result_reads_destination
            .get(operand)
            .copied()
            .unwrap_or(false);
        let contract_complete = args
            .result_contract_complete
            .get(operand)
            .copied()
            .unwrap_or(false);
        let contract_evidence = match args.result_contract_evidence.get(operand).map(String::as_str) {
            Some("unified_db_operation") => quote! {
                Some(::riscv_instruction_types::InstructionResultContractEvidence::UnifiedDbOperation)
            },
            Some("typed_memory_semantics") => quote! {
                Some(::riscv_instruction_types::InstructionResultContractEvidence::TypedMemorySemantics)
            },
            Some("reviewed_instruction_profile") => quote! {
                Some(::riscv_instruction_types::InstructionResultContractEvidence::ReviewedInstructionProfile)
            },
            Some(other) => unreachable!("unsupported contract evidence `{other}`"),
            None => quote! { None },
        };
        let normative_reference = args
            .result_normative_reference
            .get(operand)
            .map(|reference| quote! { Some(#reference) })
            .unwrap_or_else(|| quote! { None });
        quote! {
            #operand => ::riscv_instruction_types::InstructionResultSpec {
                uniqueness: #classification,
                requirements: &[#(#requirements),*],
                dependencies: &[#(#dependencies),*],
                source_operands: &[#(#source_operands),*],
                memory_read_widths_bits: &[#(#memory_read_widths_bits),*],
                memory_read_address_operands: &[#(#memory_read_address_operands),*],
                memory_read_count: #memory_read_count,
                legality_extensions: &[#(#legality_extensions),*],
                reads_destination: #reads_destination,
                contract_evidence: #contract_evidence,
                contract_complete: #contract_complete,
                normative_reference: #normative_reference,
            }
        }
    });
    quote! {
        match result_operand {
            #(#result_arms,)*
            _ => ::riscv_instruction_types::InstructionResultSpec::default(),
        }
    }
}

fn result_uniqueness_method_bodies(args: &SequenceArgs) -> (TokenStream, TokenStream, TokenStream) {
    let class_arms = args.result_uniqueness.iter().map(|(operand, classification)| {
        let class = match classification.as_str() {
            "normatively_unique" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::NormativelyUnique
            },
            "conditionally_unique" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::ConditionallyUnique
            },
            "architecturally_variable" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::ArchitecturallyVariable
            },
            "unknown" => quote! {
                ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown
            },
            _ => unreachable!("result uniqueness was validated while parsing"),
        };
        quote! { #operand => #class }
    });
    let requirements_arms = args.result_requirements.iter().map(|(operand, requirements)| {
        let requirements = requirements.iter().map(|requirement| match requirement.as_str() {
            "same_xlen" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameXlen },
            "same_isa_extensions" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameIsaExtensions },
            "same_explicit_operand_values" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameExplicitOperandValues },
            "same_relevant_architectural_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameRelevantArchitecturalState },
            "same_program_counter" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameProgramCounter },
            "same_memory_bytes" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameMemoryBytes },
            "naturally_aligned_memory_access" => quote! { ::riscv_instruction_types::InstructionResultRequirement::NaturallyAlignedMemoryAccess },
            "stable_shared_memory_observation" => quote! { ::riscv_instruction_types::InstructionResultRequirement::StableSharedMemoryObservation },
            "same_hart_and_platform_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameHartAndPlatformState },
            "same_floating_point_configuration" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameFloatingPointConfiguration },
            "same_rounding_mode_and_fp_state" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameRoundingModeAndFpState },
            "same_vector_configuration" => quote! { ::riscv_instruction_types::InstructionResultRequirement::SameVectorConfiguration },
            _ => unreachable!("result requirement was validated while parsing"),
        });
        quote! { #operand => &[#(#requirements),*] }
    });
    let reference_arms = args
        .result_normative_reference
        .iter()
        .map(|(operand, reference)| {
            quote! { #operand => Some(#reference) }
        });
    let class = quote! {
        match result_operand {
            #(#class_arms,)*
            _ => ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown,
        }
    };
    let requirements = quote! {
        match result_operand {
            #(#requirements_arms,)*
            _ => &[],
        }
    };
    let reference = quote! {
        match result_operand {
            #(#reference_arms,)*
            _ => None,
        }
    };
    (class, requirements, reference)
}

fn integer_bitmanip_operation_tokens(
    operation: &str,
    operation_ident: &TokenStream,
) -> TokenStream {
    match operation {
        "and" => quote! { #operation_ident::And },
        "or" => quote! { #operation_ident::Or },
        "xor" => quote! { #operation_ident::Xor },
        "and_not" => quote! { #operation_ident::AndNot },
        "or_not" => quote! { #operation_ident::OrNot },
        "xnor" => quote! { #operation_ident::Xnor },
        "add_unsigned_word" => quote! { #operation_ident::AddUnsignedWord },
        "shift_one_add" => quote! { #operation_ident::ShiftOneAdd },
        "shift_one_add_unsigned_word" => {
            quote! { #operation_ident::ShiftOneAddUnsignedWord }
        }
        "shift_two_add" => quote! { #operation_ident::ShiftTwoAdd },
        "shift_two_add_unsigned_word" => {
            quote! { #operation_ident::ShiftTwoAddUnsignedWord }
        }
        "shift_three_add" => quote! { #operation_ident::ShiftThreeAdd },
        "shift_three_add_unsigned_word" => {
            quote! { #operation_ident::ShiftThreeAddUnsignedWord }
        }
        "maximum_signed" => quote! { #operation_ident::MaximumSigned },
        "maximum_unsigned" => quote! { #operation_ident::MaximumUnsigned },
        "minimum_signed" => quote! { #operation_ident::MinimumSigned },
        "minimum_unsigned" => quote! { #operation_ident::MinimumUnsigned },
        "carryless_multiply_low" => quote! { #operation_ident::CarrylessMultiplyLow },
        "carryless_multiply_high" => quote! { #operation_ident::CarrylessMultiplyHigh },
        "carryless_multiply_reversed" => {
            quote! { #operation_ident::CarrylessMultiplyReversed }
        }
        "conditional_zero_if_equal_zero" => {
            quote! { #operation_ident::ConditionalZeroIfEqualZero }
        }
        "conditional_zero_if_not_equal_zero" => {
            quote! { #operation_ident::ConditionalZeroIfNotEqualZero }
        }
        _ => unreachable!("integer bit-manipulation argument was validated while parsing"),
    }
}

fn integer_unary_bitmanip_operation_tokens(
    operation: &str,
    operation_ident: &TokenStream,
) -> TokenStream {
    match operation {
        "count_leading_zeros" => quote! { #operation_ident::CountLeadingZeros },
        "count_leading_zeros_word" => quote! { #operation_ident::CountLeadingZerosWord },
        "count_trailing_zeros" => quote! { #operation_ident::CountTrailingZeros },
        "count_trailing_zeros_word" => quote! { #operation_ident::CountTrailingZerosWord },
        "population_count" => quote! { #operation_ident::PopulationCount },
        "population_count_word" => quote! { #operation_ident::PopulationCountWord },
        "or_combine_bytes" => quote! { #operation_ident::OrCombineBytes },
        "reverse_bytes" => quote! { #operation_ident::ReverseBytes },
        "sign_extend_byte" => quote! { #operation_ident::SignExtendByte },
        "sign_extend_halfword" => quote! { #operation_ident::SignExtendHalfword },
        "zero_extend_halfword" => quote! { #operation_ident::ZeroExtendHalfword },
        "reverse_bits_in_bytes" => quote! { #operation_ident::ReverseBitsInBytes },
        "zip" => quote! { #operation_ident::Zip },
        "unzip" => quote! { #operation_ident::Unzip },
        _ => unreachable!("integer unary bit-manipulation argument was validated while parsing"),
    }
}

fn integer_crypto_operation_tokens(operation: &str, operation_ident: &TokenStream) -> TokenStream {
    match operation {
        "pack" => quote! { #operation_ident::Pack },
        "pack_bytes" => quote! { #operation_ident::PackBytes },
        "pack_word" => quote! { #operation_ident::PackWord },
        "crossbar_nibbles" => quote! { #operation_ident::CrossbarNibbles },
        "crossbar_bytes" => quote! { #operation_ident::CrossbarBytes },
        "sha256_sigma0" => quote! { #operation_ident::Sha256Sigma0 },
        "sha256_sigma1" => quote! { #operation_ident::Sha256Sigma1 },
        "sha256_sum0" => quote! { #operation_ident::Sha256Sum0 },
        "sha256_sum1" => quote! { #operation_ident::Sha256Sum1 },
        "sha512_sigma0" => quote! { #operation_ident::Sha512Sigma0 },
        "sha512_sigma0_high" => quote! { #operation_ident::Sha512Sigma0High },
        "sha512_sigma0_low" => quote! { #operation_ident::Sha512Sigma0Low },
        "sha512_sigma1" => quote! { #operation_ident::Sha512Sigma1 },
        "sha512_sigma1_high" => quote! { #operation_ident::Sha512Sigma1High },
        "sha512_sigma1_low" => quote! { #operation_ident::Sha512Sigma1Low },
        "sha512_sum0" => quote! { #operation_ident::Sha512Sum0 },
        "sha512_sum0_pair" => quote! { #operation_ident::Sha512Sum0Pair },
        "sha512_sum1" => quote! { #operation_ident::Sha512Sum1 },
        "sha512_sum1_pair" => quote! { #operation_ident::Sha512Sum1Pair },
        "sm3_p0" => quote! { #operation_ident::Sm3P0 },
        "sm3_p1" => quote! { #operation_ident::Sm3P1 },
        "aes32_decrypt_sub_bytes" => quote! { #operation_ident::Aes32DecryptSubBytes },
        "aes32_decrypt_mix_columns" => quote! { #operation_ident::Aes32DecryptMixColumns },
        "aes32_encrypt_sub_bytes" => quote! { #operation_ident::Aes32EncryptSubBytes },
        "aes32_encrypt_mix_columns" => quote! { #operation_ident::Aes32EncryptMixColumns },
        "aes64_decrypt_sub_bytes" => quote! { #operation_ident::Aes64DecryptSubBytes },
        "aes64_decrypt_mix_columns" => quote! { #operation_ident::Aes64DecryptMixColumns },
        "aes64_encrypt_sub_bytes" => quote! { #operation_ident::Aes64EncryptSubBytes },
        "aes64_encrypt_mix_columns" => quote! { #operation_ident::Aes64EncryptMixColumns },
        "aes64_inverse_mix_columns" => quote! { #operation_ident::Aes64InverseMixColumns },
        "aes64_key_schedule_1" => quote! { #operation_ident::Aes64KeySchedule1 },
        "aes64_key_schedule_2" => quote! { #operation_ident::Aes64KeySchedule2 },
        "sm4_encrypt_round" => quote! { #operation_ident::Sm4EncryptRound },
        "sm4_key_schedule" => quote! { #operation_ident::Sm4KeySchedule },
        _ => unreachable!("integer crypto argument was validated while parsing"),
    }
}

fn parse_string_literal_value(value: &syn::Expr, key: &str) -> syn::Result<String> {
    let syn::Expr::Lit(expr_lit) = value else {
        return Err(syn::Error::new(
            value.span(),
            format!("`{key}` must be a string literal"),
        ));
    };
    let syn::Lit::Str(lit_str) = &expr_lit.lit else {
        return Err(syn::Error::new(
            expr_lit.lit.span(),
            format!("`{key}` must be a string literal"),
        ));
    };

    Ok(lit_str.value())
}

fn parse_result_operand_value(value: &syn::Expr, key: &str) -> syn::Result<(String, String)> {
    let encoded = parse_string_literal_value(value, key)?;
    let Some((operand, contract_value)) = encoded.split_once(':') else {
        return Err(syn::Error::new(
            value.span(),
            format!("`{key}` must use `operand:value` form"),
        ));
    };
    if operand.is_empty() || contract_value.is_empty() {
        return Err(syn::Error::new(
            value.span(),
            format!("`{key}` must include both an operand and a value"),
        ));
    }
    Ok((operand.to_string(), contract_value.to_string()))
}

fn parse_bool_literal_value(value: &syn::Expr, key: &str) -> syn::Result<bool> {
    let syn::Expr::Lit(expr_lit) = value else {
        return Err(syn::Error::new(
            value.span(),
            format!("`{key}` must be a boolean literal"),
        ));
    };
    let syn::Lit::Bool(lit_bool) = &expr_lit.lit else {
        return Err(syn::Error::new(
            expr_lit.lit.span(),
            format!("`{key}` must be a boolean literal"),
        ));
    };

    Ok(lit_bool.value)
}

fn parse_floating_point_operand_formats(value: &syn::Expr) -> syn::Result<Vec<(String, String)>> {
    let raw = parse_string_literal_value(value, "floating_point_operand_formats")?;
    if raw.trim().is_empty() {
        return Err(syn::Error::new(
            value.span(),
            "`floating_point_operand_formats` must contain at least one `operand:format` entry",
        ));
    }
    let mut parsed = Vec::new();
    for entry in raw.split(',') {
        let Some((operand, format)) = entry.split_once(':') else {
            return Err(syn::Error::new(
                value.span(),
                format!(
                    "invalid floating-point operand format `{entry}`; expected `operand:format`"
                ),
            ));
        };
        let operand = operand.trim();
        let format = format.trim();
        if operand.is_empty() {
            return Err(syn::Error::new(
                value.span(),
                "floating-point operand format contains an empty operand name",
            ));
        }
        if !matches!(
            format,
            "binary16" | "bfloat16" | "binary32" | "binary64" | "binary128" | "vector_sew"
        ) {
            return Err(syn::Error::new(
                value.span(),
                format!(
                    "unsupported floating-point operand format `{format}`; expected binary16, bfloat16, binary32, binary64, binary128, or vector_sew"
                ),
            ));
        }
        if parsed
            .iter()
            .any(|(existing, _): &(String, String)| existing == operand)
        {
            return Err(syn::Error::new(
                value.span(),
                format!("duplicate floating-point operand format for `{operand}`"),
            ));
        }
        parsed.push((operand.to_string(), format.to_string()));
    }
    Ok(parsed)
}

fn parse_fixed_register_number(value: &str, span: proc_macro2::Span) -> syn::Result<Option<u8>> {
    let normalized = value.trim().to_ascii_lowercase();
    let register_number = match normalized.as_str() {
        "pc" => return Ok(None),
        "zero" => 0,
        "ra" => 1,
        "sp" => 2,
        "gp" => 3,
        "tp" => 4,
        "t0" => 5,
        "t1" => 6,
        "t2" => 7,
        "s0" | "fp" => 8,
        "s1" => 9,
        "a0" => 10,
        "a1" => 11,
        "a2" => 12,
        "a3" => 13,
        "a4" => 14,
        "a5" => 15,
        "a6" => 16,
        "a7" => 17,
        "s2" => 18,
        "s3" => 19,
        "s4" => 20,
        "s5" => 21,
        "s6" => 22,
        "s7" => 23,
        "s8" => 24,
        "s9" => 25,
        "s10" => 26,
        "s11" => 27,
        "t3" => 28,
        "t4" => 29,
        "t5" => 30,
        "t6" => 31,
        _ => {
            let Some(number) = normalized.strip_prefix('x') else {
                return Err(syn::Error::new(
                    span,
                    format!(
                        "unsupported fixed register '{}', expected x0-x31 or an integer ABI alias",
                        value
                    ),
                ));
            };

            number.parse::<u8>().map_err(|_| {
                syn::Error::new(
                    span,
                    format!(
                        "unsupported fixed register '{}', expected x0-x31 or an integer ABI alias",
                        value
                    ),
                )
            })?
        }
    };

    if register_number > 31 {
        return Err(syn::Error::new(
            span,
            format!("fixed register '{}' is out of range", value),
        ));
    }

    Ok(Some(register_number))
}

fn parse_sequence_args(input_ast: &DeriveInput) -> syn::Result<SequenceArgs> {
    let Some(attr) = input_ast
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("sequence"))
    else {
        return Ok(SequenceArgs::default());
    };

    let metas = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
    let mut args = SequenceArgs::default();

    for meta in metas {
        match meta {
            Meta::Path(path) if path.is_ident("touches_floating_point") => {
                args.touches_floating_point = true;
            }
            Meta::Path(path) if path.is_ident("vector_implicit_v0") => {
                args.vector_implicit_v0 = true;
            }
            Meta::NameValue(name_value) => {
                if name_value.path.is_ident("catalog_instruction") {
                    args.catalog_instruction = Some(parse_string_literal_value(
                        &name_value.value,
                        "catalog_instruction",
                    )?);
                } else if name_value.path.is_ident("result_uniqueness") {
                    let (operand, classification) =
                        parse_result_operand_value(&name_value.value, "result_uniqueness")?;
                    if !matches!(
                        classification.as_str(),
                        "normatively_unique"
                            | "conditionally_unique"
                            | "architecturally_variable"
                            | "unknown"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported result uniqueness classification `{classification}`"
                            ),
                        ));
                    }
                    if args
                        .result_uniqueness
                        .insert(operand.clone(), classification)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate result uniqueness entry for `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("result_requirement") {
                    let (operand, requirement) =
                        parse_result_operand_value(&name_value.value, "result_requirement")?;
                    if !matches!(
                        requirement.as_str(),
                        "same_xlen"
                            | "same_isa_extensions"
                            | "same_explicit_operand_values"
                            | "same_relevant_architectural_state"
                            | "same_program_counter"
                            | "same_memory_bytes"
                            | "naturally_aligned_memory_access"
                            | "stable_shared_memory_observation"
                            | "same_hart_and_platform_state"
                            | "same_floating_point_configuration"
                            | "same_rounding_mode_and_fp_state"
                            | "same_vector_configuration"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported result uniqueness requirement `{requirement}`"),
                        ));
                    }
                    args.result_requirements
                        .entry(operand)
                        .or_default()
                        .push(requirement);
                } else if name_value.path.is_ident("result_normative_reference") {
                    let (operand, reference) = parse_result_operand_value(
                        &name_value.value,
                        "result_normative_reference",
                    )?;
                    if args
                        .result_normative_reference
                        .insert(operand.clone(), reference)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate result provenance entry for `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("result_dependency") {
                    let (operand, dependency) =
                        parse_result_operand_value(&name_value.value, "result_dependency")?;
                    if !matches!(
                        dependency.as_str(),
                        "explicit_operands"
                            | "execution_configuration"
                            | "memory_contents"
                            | "program_counter"
                            | "architectural_state"
                            | "hart_or_platform_state"
                            | "concurrent_state"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported result dependency `{dependency}`"),
                        ));
                    }
                    let values = args.result_dependencies.entry(operand.clone()).or_default();
                    if values.contains(&dependency) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate result dependency `{dependency}` for `{operand}`"),
                        ));
                    }
                    values.push(dependency);
                } else if name_value.path.is_ident("result_source_operand") {
                    let (operand, source) =
                        parse_result_operand_value(&name_value.value, "result_source_operand")?;
                    let values = args
                        .result_source_operands
                        .entry(operand.clone())
                        .or_default();
                    if values.contains(&source) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate source operand `{source}` for result `{operand}`"),
                        ));
                    }
                    values.push(source);
                } else if name_value.path.is_ident("result_memory_read_width_bits") {
                    let (operand, width) = parse_result_operand_value(
                        &name_value.value,
                        "result_memory_read_width_bits",
                    )?;
                    let width = width.parse::<u16>().map_err(|_| {
                        syn::Error::new(name_value.value.span(), "memory read width must be u16")
                    })?;
                    if width == 0 {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            "memory read width must be nonzero",
                        ));
                    }
                    let values = args
                        .result_memory_read_widths_bits
                        .entry(operand.clone())
                        .or_default();
                    if values.contains(&width) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate memory read width {width} for result `{operand}`"),
                        ));
                    }
                    values.push(width);
                } else if name_value
                    .path
                    .is_ident("result_memory_read_address_operand")
                {
                    let (operand, source) = parse_result_operand_value(
                        &name_value.value,
                        "result_memory_read_address_operand",
                    )?;
                    let values = args
                        .result_memory_read_address_operands
                        .entry(operand.clone())
                        .or_default();
                    if values.contains(&source) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "duplicate memory address operand `{source}` for result `{operand}`"
                            ),
                        ));
                    }
                    values.push(source);
                } else if name_value.path.is_ident("result_memory_read_count") {
                    let (operand, count) =
                        parse_result_operand_value(&name_value.value, "result_memory_read_count")?;
                    let count = count.parse::<u16>().map_err(|_| {
                        syn::Error::new(name_value.value.span(), "memory read count must be u16")
                    })?;
                    if args
                        .result_memory_read_count
                        .insert(operand.clone(), count)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate memory read count for result `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("result_legality_extension") {
                    let (operand, extension) =
                        parse_result_operand_value(&name_value.value, "result_legality_extension")?;
                    let values = args
                        .result_legality_extensions
                        .entry(operand.clone())
                        .or_default();
                    if values.contains(&extension) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "duplicate legality extension `{extension}` for result `{operand}`"
                            ),
                        ));
                    }
                    values.push(extension);
                } else if name_value.path.is_ident("result_reads_destination") {
                    let (operand, value) =
                        parse_result_operand_value(&name_value.value, "result_reads_destination")?;
                    let value = match value.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => {
                            return Err(syn::Error::new(
                                name_value.value.span(),
                                "result_reads_destination must be true or false",
                            ));
                        }
                    };
                    if args
                        .result_reads_destination
                        .insert(operand.clone(), value)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate destination-read entry for result `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("result_contract_evidence") {
                    let (operand, evidence) =
                        parse_result_operand_value(&name_value.value, "result_contract_evidence")?;
                    if !matches!(
                        evidence.as_str(),
                        "unified_db_operation"
                            | "typed_memory_semantics"
                            | "reviewed_instruction_profile"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported result contract evidence `{evidence}`"),
                        ));
                    }
                    if args
                        .result_contract_evidence
                        .insert(operand.clone(), evidence)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate result contract evidence for `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("result_contract_complete") {
                    let (operand, value) =
                        parse_result_operand_value(&name_value.value, "result_contract_complete")?;
                    let value = match value.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => {
                            return Err(syn::Error::new(
                                name_value.value.span(),
                                "result_contract_complete must be true or false",
                            ));
                        }
                    };
                    if args
                        .result_contract_complete
                        .insert(operand.clone(), value)
                        .is_some()
                    {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("duplicate contract-completeness entry for `{operand}`"),
                        ));
                    }
                } else if name_value.path.is_ident("memory_base") {
                    args.memory_base = Some(parse_string_literal_value(
                        &name_value.value,
                        "memory_base",
                    )?);
                } else if name_value.path.is_ident("memory_base_fixed") {
                    let raw_value =
                        parse_string_literal_value(&name_value.value, "memory_base_fixed")?;
                    args.memory_base_fixed =
                        parse_fixed_register_number(&raw_value, name_value.value.span())?;
                } else if name_value.path.is_ident("csr") {
                    args.csr = Some(parse_string_literal_value(&name_value.value, "csr")?);
                } else if name_value.path.is_ident("csr_source") {
                    args.csr_source =
                        Some(parse_string_literal_value(&name_value.value, "csr_source")?);
                } else if name_value.path.is_ident("csr_immediate") {
                    args.csr_immediate = Some(parse_string_literal_value(
                        &name_value.value,
                        "csr_immediate",
                    )?);
                } else if name_value.path.is_ident("record_only_result") {
                    args.record_only_result = Some(parse_string_literal_value(
                        &name_value.value,
                        "record_only_result",
                    )?);
                } else if name_value.path.is_ident("pc_relative") {
                    args.pc_relative = Some(parse_string_literal_value(
                        &name_value.value,
                        "pc_relative",
                    )?);
                } else if name_value.path.is_ident("pc_relative_fixed") {
                    let raw_value =
                        parse_string_literal_value(&name_value.value, "pc_relative_fixed")?;
                    args.pc_relative_fixed =
                        parse_fixed_register_number(&raw_value, name_value.value.span())?;
                } else if name_value.path.is_ident("indirect_control_flow") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "indirect_control_flow")?;
                    if !matches!(operation.as_str(), "jalr" | "c.jr" | "c.jalr") {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported indirect control flow `{operation}`; expected `jalr`, `c.jr`, or `c.jalr`"
                            ),
                        ));
                    }
                    args.indirect_control_flow = Some(operation);
                } else if name_value.path.is_ident("control_flow_link") {
                    args.control_flow_link = Some(parse_string_literal_value(
                        &name_value.value,
                        "control_flow_link",
                    )?);
                } else if name_value.path.is_ident("control_flow_link_fixed") {
                    let raw_value =
                        parse_string_literal_value(&name_value.value, "control_flow_link_fixed")?;
                    args.control_flow_link_fixed =
                        parse_fixed_register_number(&raw_value, name_value.value.span())?;
                } else if name_value.path.is_ident("direct_control_flow") {
                    args.direct_control_flow = Some(parse_string_literal_value(
                        &name_value.value,
                        "direct_control_flow",
                    )?);
                } else if name_value.path.is_ident("direct_control_flow_immediate") {
                    args.direct_control_flow_immediate = Some(parse_string_literal_value(
                        &name_value.value,
                        "direct_control_flow_immediate",
                    )?);
                } else if name_value.path.is_ident("stack_frame_operation") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "stack_frame_operation")?;
                    if !matches!(operation.as_str(), "push" | "pop" | "pop_return") {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported stack frame operation `{operation}`; expected `push`, `pop`, or `pop_return`"
                            ),
                        ));
                    }
                    args.stack_frame_operation = Some(operation);
                } else if name_value.path.is_ident("stack_frame_operand") {
                    args.stack_frame_operand = Some(parse_string_literal_value(
                        &name_value.value,
                        "stack_frame_operand",
                    )?);
                } else if name_value.path.is_ident("privileged_return") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "privileged_return")?;
                    if !matches!(
                        operation.as_str(),
                        "machine" | "supervisor" | "rnmi" | "debug"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported privileged return `{operation}`; expected `machine`, `supervisor`, `rnmi`, or `debug`"
                            ),
                        ));
                    }
                    args.privileged_return = Some(operation);
                } else if name_value.path.is_ident("privileged_wait") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "privileged_wait")?;
                    if operation != "supervisor_timeout" {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported privileged wait `{operation}`; expected `supervisor_timeout`"
                            ),
                        ));
                    }
                    args.privileged_wait = Some(operation);
                } else if name_value.path.is_ident("lr_sc") {
                    let operation = parse_string_literal_value(&name_value.value, "lr_sc")?;
                    if !matches!(
                        operation.as_str(),
                        "load_reserved_word"
                            | "load_reserved_doubleword"
                            | "store_conditional_word"
                            | "store_conditional_doubleword"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported LR/SC operation `{operation}`; expected load_reserved_word, load_reserved_doubleword, store_conditional_word, or store_conditional_doubleword"
                            ),
                        ));
                    }
                    args.lr_sc = Some(operation);
                } else if name_value.path.is_ident("integer_division") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_division")?;
                    if !matches!(
                        operation.as_str(),
                        "signed" | "unsigned" | "signed_word" | "unsigned_word"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer division operation `{operation}`; expected `signed`, `unsigned`, `signed_word`, or `unsigned_word`"
                            ),
                        ));
                    }
                    args.integer_division = Some(operation);
                } else if name_value.path.is_ident("integer_add_sub") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_add_sub")?;
                    if !matches!(
                        operation.as_str(),
                        "add" | "subtract" | "add_word" | "subtract_word"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer add/sub operation `{operation}`; expected `add`, `subtract`, `add_word`, or `subtract_word`"
                            ),
                        ));
                    }
                    args.integer_add_sub = Some(operation);
                } else if name_value.path.is_ident("integer_comparison") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_comparison")?;
                    if !matches!(operation.as_str(), "signed" | "unsigned") {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer comparison operation `{operation}`; expected `signed` or `unsigned`"
                            ),
                        ));
                    }
                    args.integer_comparison = Some(operation);
                } else if name_value.path.is_ident("integer_multiply") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_multiply")?;
                    if !matches!(
                        operation.as_str(),
                        "low"
                            | "signed_high"
                            | "signed_unsigned_high"
                            | "unsigned_high"
                            | "low_word"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer multiply operation `{operation}`; expected `low`, `signed_high`, `signed_unsigned_high`, `unsigned_high`, or `low_word`"
                            ),
                        ));
                    }
                    args.integer_multiply = Some(operation);
                } else if name_value.path.is_ident("integer_shift") {
                    let operation = parse_string_literal_value(&name_value.value, "integer_shift")?;
                    if !matches!(
                        operation.as_str(),
                        "logical_left"
                            | "logical_right"
                            | "arithmetic_right"
                            | "rotate_left"
                            | "rotate_right"
                            | "logical_left_word"
                            | "logical_right_word"
                            | "arithmetic_right_word"
                            | "rotate_left_word"
                            | "rotate_right_word"
                            | "bit_clear"
                            | "bit_extract"
                            | "bit_invert"
                            | "bit_set"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer shift operation `{operation}`; expected a register shift/rotate operation with an optional `_word` suffix or a Zbs register bit operation"
                            ),
                        ));
                    }
                    args.integer_shift = Some(operation);
                } else if name_value.path.is_ident("integer_shamt") {
                    let operation = parse_string_literal_value(&name_value.value, "integer_shamt")?;
                    if !matches!(
                        operation.as_str(),
                        "rotate_right"
                            | "rotate_right_word"
                            | "compressed_logical_left"
                            | "compressed_logical_right"
                            | "compressed_arithmetic_right"
                            | "logical_left"
                            | "logical_left_word"
                            | "logical_right"
                            | "logical_right_word"
                            | "arithmetic_right"
                            | "arithmetic_right_word"
                            | "shift_left_unsigned_word"
                            | "bit_clear"
                            | "bit_extract"
                            | "bit_invert"
                            | "bit_set"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported integer shamt operation `{operation}`"),
                        ));
                    }
                    args.integer_shamt = Some(operation);
                } else if name_value.path.is_ident("integer_shamt_operand") {
                    args.integer_shamt_operand = Some(parse_string_literal_value(
                        &name_value.value,
                        "integer_shamt_operand",
                    )?);
                } else if name_value.path.is_ident("integer_bitmanip") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_bitmanip")?;
                    if !matches!(
                        operation.as_str(),
                        "and"
                            | "or"
                            | "xor"
                            | "and_not"
                            | "or_not"
                            | "xnor"
                            | "add_unsigned_word"
                            | "shift_one_add"
                            | "shift_one_add_unsigned_word"
                            | "shift_two_add"
                            | "shift_two_add_unsigned_word"
                            | "shift_three_add"
                            | "shift_three_add_unsigned_word"
                            | "maximum_signed"
                            | "maximum_unsigned"
                            | "minimum_signed"
                            | "minimum_unsigned"
                            | "carryless_multiply_low"
                            | "carryless_multiply_high"
                            | "carryless_multiply_reversed"
                            | "conditional_zero_if_equal_zero"
                            | "conditional_zero_if_not_equal_zero"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported integer bit-manipulation operation `{operation}`"),
                        ));
                    }
                    args.integer_bitmanip = Some(operation);
                } else if name_value.path.is_ident("integer_unary_bitmanip") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_unary_bitmanip")?;
                    if !matches!(
                        operation.as_str(),
                        "count_leading_zeros"
                            | "count_leading_zeros_word"
                            | "count_trailing_zeros"
                            | "count_trailing_zeros_word"
                            | "population_count"
                            | "population_count_word"
                            | "or_combine_bytes"
                            | "reverse_bytes"
                            | "sign_extend_byte"
                            | "sign_extend_halfword"
                            | "zero_extend_halfword"
                            | "reverse_bits_in_bytes"
                            | "zip"
                            | "unzip"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported integer unary bit-manipulation operation `{operation}`"
                            ),
                        ));
                    }
                    args.integer_unary_bitmanip = Some(operation);
                } else if name_value.path.is_ident("integer_crypto") {
                    let operation =
                        parse_string_literal_value(&name_value.value, "integer_crypto")?;
                    if !matches!(
                        operation.as_str(),
                        "pack"
                            | "pack_bytes"
                            | "pack_word"
                            | "crossbar_nibbles"
                            | "crossbar_bytes"
                            | "sha256_sigma0"
                            | "sha256_sigma1"
                            | "sha256_sum0"
                            | "sha256_sum1"
                            | "sha512_sigma0"
                            | "sha512_sigma0_high"
                            | "sha512_sigma0_low"
                            | "sha512_sigma1"
                            | "sha512_sigma1_high"
                            | "sha512_sigma1_low"
                            | "sha512_sum0"
                            | "sha512_sum0_pair"
                            | "sha512_sum1"
                            | "sha512_sum1_pair"
                            | "sm3_p0"
                            | "sm3_p1"
                            | "aes32_decrypt_sub_bytes"
                            | "aes32_decrypt_mix_columns"
                            | "aes32_encrypt_sub_bytes"
                            | "aes32_encrypt_mix_columns"
                            | "aes64_decrypt_sub_bytes"
                            | "aes64_decrypt_mix_columns"
                            | "aes64_encrypt_sub_bytes"
                            | "aes64_encrypt_mix_columns"
                            | "aes64_inverse_mix_columns"
                            | "aes64_key_schedule_1"
                            | "aes64_key_schedule_2"
                            | "sm4_encrypt_round"
                            | "sm4_key_schedule"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!("unsupported integer crypto operation `{operation}`"),
                        ));
                    }
                    args.integer_crypto = Some(operation);
                } else if name_value.path.is_ident("integer_crypto_immediate_operand") {
                    args.integer_crypto_immediate_operand = Some(parse_string_literal_value(
                        &name_value.value,
                        "integer_crypto_immediate_operand",
                    )?);
                } else if name_value.path.is_ident("scalar_integer_dependency") {
                    let class =
                        parse_string_literal_value(&name_value.value, "scalar_integer_dependency")?;
                    if !matches!(
                        class.as_str(),
                        "arithmetic"
                            | "comparison"
                            | "multiplication"
                            | "logical"
                            | "shift"
                            | "bit_manipulation"
                            | "conditional"
                            | "cryptography"
                    ) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            format!(
                                "unsupported scalar integer dependency class `{class}`; expected `arithmetic`, `comparison`, `multiplication`, `logical`, `shift`, `bit_manipulation`, `conditional`, or `cryptography`"
                            ),
                        ));
                    }
                    args.scalar_integer_dependency = Some(class);
                } else if name_value.path.is_ident("table_jump_index") {
                    args.table_jump_index = Some(parse_string_literal_value(
                        &name_value.value,
                        "table_jump_index",
                    )?);
                } else if name_value.path.is_ident("touches_floating_point") {
                    args.touches_floating_point =
                        parse_bool_literal_value(&name_value.value, "touches_floating_point")?;
                } else if name_value.path.is_ident("floating_point_operand_formats") {
                    args.floating_point_operand_formats =
                        parse_floating_point_operand_formats(&name_value.value)?;
                } else if name_value.path.is_ident("floating_rounding_mode") {
                    args.floating_rounding_mode = Some(parse_string_literal_value(
                        &name_value.value,
                        "floating_rounding_mode",
                    )?);
                } else if name_value.path.is_ident("vector_instruction") {
                    args.vector_instruction = Some(parse_string_literal_value(
                        &name_value.value,
                        "vector_instruction",
                    )?);
                } else if name_value.path.is_ident("vector_mask") {
                    args.vector_mask = Some(parse_string_literal_value(
                        &name_value.value,
                        "vector_mask",
                    )?);
                }
            }
            _ => {}
        }
    }

    for (operand, classification) in &args.result_uniqueness {
        let has_normative_class = matches!(
            classification.as_str(),
            "normatively_unique" | "conditionally_unique" | "architecturally_variable"
        );
        let has_reference = args.result_normative_reference.contains_key(operand);
        let has_requirements = args.result_requirements.contains_key(operand);
        if has_normative_class && !has_reference {
            return Err(syn::Error::new_spanned(
                input_ast,
                format!(
                    "result `{operand}` has a positive uniqueness classification without `result_normative_reference`"
                ),
            ));
        }
        if !has_normative_class && (has_reference || has_requirements) {
            return Err(syn::Error::new_spanned(
                input_ast,
                format!(
                    "result `{operand}` requirements/provenance require a positive uniqueness classification"
                ),
            ));
        }
    }
    if args.result_requirements.keys().any(|operand| {
        !args.result_uniqueness.contains_key(operand)
            || matches!(
                args.result_uniqueness.get(operand).map(String::as_str),
                Some("unknown")
            )
    }) || args.result_normative_reference.keys().any(|operand| {
        !args.result_uniqueness.contains_key(operand)
            || matches!(
                args.result_uniqueness.get(operand).map(String::as_str),
                Some("unknown")
            )
    }) {
        return Err(syn::Error::new_spanned(
            input_ast,
            "result requirements/provenance need a positive result uniqueness classification",
        ));
    }

    let unbound_result_metadata = args
        .result_dependencies
        .keys()
        .chain(args.result_source_operands.keys())
        .chain(args.result_memory_read_widths_bits.keys())
        .chain(args.result_memory_read_address_operands.keys())
        .chain(args.result_memory_read_count.keys())
        .chain(args.result_legality_extensions.keys())
        .chain(args.result_reads_destination.keys())
        .chain(args.result_contract_evidence.keys())
        .chain(args.result_contract_complete.keys())
        .find(|operand| !args.result_uniqueness.contains_key(*operand));
    if let Some(operand) = unbound_result_metadata {
        return Err(syn::Error::new_spanned(
            input_ast,
            format!("result effect metadata references `{operand}` without a result contract"),
        ));
    }

    Ok(args)
}

fn find_named_field<'a>(fields_named: &'a FieldsNamed, field_name: &str) -> syn::Result<&'a Field> {
    fields_named
        .named
        .iter()
        .find(|field| {
            field
                .ident
                .as_ref()
                .is_some_and(|ident| ident == field_name)
        })
        .ok_or_else(|| {
            syn::Error::new(
                fields_named.span(),
                format!("unknown field `{field_name}` in #[sequence(...)]"),
            )
        })
}

/// Generate the implementation for the `Random` trait.
pub fn impl_random_derive(input_ast: &DeriveInput) -> TokenStream {
    let name: &Ident = &input_ast.ident;
    let generics = &input_ast.generics;
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let random_impl =
        generate_random_impl(input_ast, name, &impl_generics, &ty_generics, &where_clause);
    let sequence_hints_impl =
        generate_sequence_hints_impl(input_ast, name, &impl_generics, &ty_generics, &where_clause);
    let random_sequence_impl =
        generate_random_sequence_impl(name, &impl_generics, &ty_generics, &where_clause);

    quote! {
        #random_impl
        #sequence_hints_impl
        #random_sequence_impl
    }
}

/// Generate the `Random` trait implementation.
fn generate_random_impl(
    input_ast: &DeriveInput,
    name: &Ident,
    impl_generics: &syn::ImplGenerics,
    ty_generics: &syn::TypeGenerics,
    where_clause: &Option<&syn::WhereClause>,
) -> TokenStream {
    let random_trait_ident = quote!(::riscv_instruction_types::Random);
    let random_config_ident = quote!(::riscv_instruction_types::RandomConfig);
    let random_error_ident = quote!(::riscv_instruction_types::RandomGenerationError);
    let random_range_trait_ident = quote!(::riscv_instruction_types::ValidatedValueRandomRange);

    match &input_ast.data {
        Data::Enum(data_enum) => {
            let variants_data = &data_enum.variants;

            if variants_data.is_empty() {
                return syn::Error::new_spanned(
                    name,
                    "Cannot derive Random for an enum with no variants",
                )
                .to_compile_error();
            }

            let num_variants = variants_data.len();
            let mut match_arms = TokenStream::new();

            for (idx, variant) in variants_data.iter().enumerate() {
                let variant_ident: &Ident = &variant.ident;
                let mut field_initializers = TokenStream::new();

                match &variant.fields {
                    Fields::Named(fields_named) => {
                        for field in fields_named.named.iter() {
                            let field_name_ident = field
                                .ident
                                .as_ref()
                                .expect("Named field must have an identifier");
                            let field_ty = &field.ty;
                            field_initializers.extend(quote! {
                                #field_name_ident: <#field_ty as #random_trait_ident>::random_with_rng(rng, config)?,
                            });
                        }
                        match_arms.extend(quote! {
                            #idx => Ok(#name::#variant_ident { #field_initializers }),
                        });
                    }
                    Fields::Unnamed(fields_unnamed) => {
                        let mut tuple_fields = TokenStream::new();
                        for field in fields_unnamed.unnamed.iter() {
                            let field_ty = &field.ty;
                            tuple_fields.extend(quote! {
                                <#field_ty as #random_trait_ident>::random_with_rng(rng, config)?,
                            });
                        }
                        match_arms.extend(quote! {
                            #idx => Ok(#name::#variant_ident(#tuple_fields)),
                        });
                    }
                    Fields::Unit => {
                        match_arms.extend(quote! {
                            #idx => Ok(#name::#variant_ident),
                        });
                    }
                }
            }

            quote! {
                impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &#random_config_ident,
                    ) -> Result<Self::Output, #random_error_ident> {
                        config.validate()?;
                        let variant_idx = rng.gen_range(0..#num_variants);
                        match variant_idx {
                            #match_arms
                            _=> Err(#random_error_ident::new(
                                stringify!(#name),
                                "variant index out of bounds, this should never happen if num_variants is correct",
                            )),
                        }
                    }
                }
            }
        }
        Data::Struct(data_struct) => {
            match &data_struct.fields {
                Fields::Named(fields_named) => {
                    // For structs with fields, generate a random value for each field.
                    let field_initializers = fields_named.named.iter().map(|field| {
                        let field_name = field.ident.as_ref().unwrap();
                        let field_ty = &field.ty;
                        quote! {
                            #field_name: <#field_ty as #random_trait_ident>::random_with_rng(rng, config)?
                        }
                    });

                    quote! {
                        impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                            type Output = Self;

                            fn random_with_rng<R: rand::Rng>(
                                rng: &mut R,
                                config: &#random_config_ident,
                            ) -> Result<Self::Output, #random_error_ident> {
                                config.validate()?;
                                Ok(Self {
                                    #(#field_initializers),*
                                })
                            }
                        }
                    }
                }
                Fields::Unnamed(fields_unnamed) => {
                    // For tuple structs, check whether this is a `ValidatedValue` newtype.
                    if fields_unnamed.unnamed.len() == 1 {
                        let inner_type = &fields_unnamed.unnamed.first().unwrap().ty;

                        // This may be a `ValidatedValue` newtype, so emit a specialized random implementation.
                        quote! {
                            impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                                type Output = Self;

                                fn random_with_rng<R: rand::Rng>(
                                    rng: &mut R,
                                    config: &#random_config_ident,
                                ) -> Result<Self::Output, #random_error_ident> {
                                    use rand::Rng;

                                    config.validate()?;
                                    let (range_start, range_end) =
                                        <Self as #random_range_trait_ident<#inner_type>>::configured_random_range(config)?;

                                    if range_start > range_end {
                                        return Err(#random_error_ident::new(
                                            stringify!(#name),
                                            format!(
                                                "invalid combined range [{}, {}] computed from configuration",
                                                range_start, range_end
                                            ),
                                        ));
                                    }

                                    let valid_values = (range_start..=range_end)
                                        .filter(|&value| !Self::FORBIDDEN.contains(&value))
                                        .filter(|&value| !Self::ODD_ONLY || value % 2 != 0)
                                        .filter(|&value| match Self::MULTIPLE_OF {
                                            Some(multiple) if multiple == 0 => false,
                                            Some(multiple) => value % multiple == 0,
                                            None => true,
                                        })
                                        .filter(|&value| {
                                            <Self as #random_range_trait_ident<#inner_type>>::configured_random_value_allowed(
                                                value,
                                                config,
                                            )
                                        })
                                        .filter(|&value| Self::new(value).is_ok())
                                        .collect::<Vec<_>>();
                                    if valid_values.is_empty() {
                                        return Err(#random_error_ident::new(
                                            stringify!(#name),
                                            format!(
                                                "configured range [{}, {}] contains no value satisfying the declared constraints",
                                                range_start, range_end
                                            ),
                                        ));
                                    }

                                    let use_boundary_value =
                                        ::riscv_instruction_types::should_prefer_edge_case(
                                            rng,
                                            config,
                                            true,
                                        );
                                    let random_value = if use_boundary_value {
                                        let mut boundary_values = vec![
                                            valid_values[0],
                                            *valid_values.last().unwrap(),
                                            valid_values[valid_values.len() / 2],
                                        ];
                                        for likely_edge in [0, 1, 2] {
                                            if valid_values.binary_search(&likely_edge).is_ok() {
                                                boundary_values.push(likely_edge);
                                            }
                                        }
                                        boundary_values.sort_unstable();
                                        boundary_values.dedup();
                                        boundary_values[rng.gen_range(0..boundary_values.len())]
                                    } else {
                                        valid_values[rng.gen_range(0..valid_values.len())]
                                    };

                                    Self::new(random_value).map_err(|error| {
                                        #random_error_ident::new(stringify!(#name), error)
                                    })
                                }
                            }
                        }
                    } else {
                        // For tuple structs with multiple fields, generate a random value for each field.
                        let field_initializers = fields_unnamed.unnamed.iter().map(|field| {
                            let field_ty = &field.ty;
                            quote! {
                                <#field_ty as #random_trait_ident>::random_with_rng(rng, config)?
                            }
                        });

                        quote! {
                            impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                                type Output = Self;

                                fn random_with_rng<R: rand::Rng>(
                                    rng: &mut R,
                                    config: &#random_config_ident,
                                ) -> Result<Self::Output, #random_error_ident> {
                                    config.validate()?;
                                    Ok(Self(#(#field_initializers),*))
                                }
                            }
                        }
                    }
                }
                Fields::Unit => {
                    // For unit structs, return the struct directly.
                    quote! {
                        impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                            type Output = Self;

                            fn random_with_rng<R: rand::Rng>(
                                _rng: &mut R,
                                config: &#random_config_ident,
                            ) -> Result<Self::Output, #random_error_ident> {
                                config.validate()?;
                                Ok(Self)
                            }
                        }
                    }
                }
            }
        }
        Data::Union(_) => {
            syn::Error::new_spanned(name, "Random derive macro cannot be used on unions.")
                .to_compile_error()
        }
    }
}

fn generate_sequence_hints_impl(
    input_ast: &DeriveInput,
    name: &Ident,
    impl_generics: &syn::ImplGenerics,
    ty_generics: &syn::TypeGenerics,
    where_clause: &Option<&syn::WhereClause>,
) -> TokenStream {
    let sequence_hints_trait_ident = quote!(::riscv_instruction_types::InstructionSequenceHints);
    let sequence_register_operand_ident =
        quote!(::riscv_instruction_types::SequenceIntegerRegisterOperand);
    let integer_register_ident = quote!(::riscv_instruction_types::IntegerRegister);
    let csr_setup_ident = quote!(::riscv_instruction_types::CsrWriteSequenceSetup);
    let indirect_control_flow_setup_ident =
        quote!(::riscv_instruction_types::IndirectControlFlowSequenceSetup);
    let indirect_control_flow_operation_ident =
        quote!(::riscv_instruction_types::IndirectControlFlowSequenceOperation);
    let direct_control_flow_setup_ident =
        quote!(::riscv_instruction_types::DirectControlFlowSequenceSetup);
    let stack_frame_setup_ident = quote!(::riscv_instruction_types::StackFrameSequenceSetup);
    let stack_frame_operation_ident =
        quote!(::riscv_instruction_types::StackFrameSequenceOperation);
    let privileged_return_operation_ident =
        quote!(::riscv_instruction_types::PrivilegedReturnSequenceOperation);
    let privileged_wait_operation_ident =
        quote!(::riscv_instruction_types::PrivilegedWaitSequenceOperation);
    let lr_sc_operation_ident = quote!(::riscv_instruction_types::LrScSequenceOperation);
    let integer_division_operation_ident =
        quote!(::riscv_instruction_types::IntegerDivisionOperation);
    let integer_add_sub_operation_ident = quote!(::riscv_instruction_types::IntegerAddSubOperation);
    let integer_comparison_operation_ident =
        quote!(::riscv_instruction_types::IntegerComparisonOperation);
    let integer_multiply_operation_ident =
        quote!(::riscv_instruction_types::IntegerMultiplyOperation);
    let integer_shift_operation_ident = quote!(::riscv_instruction_types::IntegerShiftOperation);
    let integer_shamt_setup_ident = quote!(::riscv_instruction_types::IntegerShamtSequenceSetup);
    let integer_shamt_operation_ident = quote!(::riscv_instruction_types::IntegerShamtOperation);
    let integer_bitmanip_operation_ident =
        quote!(::riscv_instruction_types::IntegerBitManipOperation);
    let integer_unary_bitmanip_operation_ident =
        quote!(::riscv_instruction_types::IntegerUnaryBitManipOperation);
    let integer_crypto_operation_ident = quote!(::riscv_instruction_types::IntegerCryptoOperation);
    let scalar_integer_dependency_class_ident =
        quote!(::riscv_instruction_types::ScalarIntegerDependencyClass);
    let scalar_floating_point_format_ident =
        quote!(::riscv_instruction_types::ScalarFloatingPointFormat);
    let floating_point_operand_format_ident =
        quote!(::riscv_instruction_types::FloatingPointOperandFormat);
    let floating_point_operand_format_hint_ident =
        quote!(::riscv_instruction_types::FloatingPointOperandFormatHint);

    let sequence_args = match parse_sequence_args(input_ast) {
        Ok(args) => args,
        Err(err) => return err.to_compile_error(),
    };
    let (result_uniqueness_body, result_requirements_body, result_reference_body) =
        result_uniqueness_method_bodies(&sequence_args);
    let result_spec_body = result_spec_method_body(&sequence_args);

    match &input_ast.data {
        Data::Struct(data_struct) => {
            let fields_named = match &data_struct.fields {
                Fields::Named(fields_named) => fields_named,
                Fields::Unnamed(_) | Fields::Unit => {
                    let mut fieldless_args = sequence_args.clone();
                    fieldless_args.catalog_instruction = None;
                    fieldless_args.privileged_return = None;
                    fieldless_args.privileged_wait = None;
                    fieldless_args.lr_sc = None;
                    fieldless_args.integer_division = None;
                    fieldless_args.integer_add_sub = None;
                    fieldless_args.integer_comparison = None;
                    fieldless_args.integer_multiply = None;
                    fieldless_args.integer_shift = None;
                    fieldless_args.scalar_integer_dependency = None;
                    fieldless_args.touches_floating_point = false;
                    fieldless_args.vector_implicit_v0 = false;
                    if fieldless_args != SequenceArgs::default() {
                        return syn::Error::new_spanned(
                            name,
                            "this `#[sequence(...)]` configuration requires named struct fields",
                        )
                        .to_compile_error();
                    }

                    let privileged_return_body = match sequence_args.privileged_return.as_deref() {
                        Some("machine") => {
                            quote! { Some(#privileged_return_operation_ident::Machine) }
                        }
                        Some("supervisor") => {
                            quote! { Some(#privileged_return_operation_ident::Supervisor) }
                        }
                        Some("rnmi") => {
                            quote! { Some(#privileged_return_operation_ident::ResumableNmi) }
                        }
                        Some("debug") => {
                            quote! { Some(#privileged_return_operation_ident::Debug) }
                        }
                        None => quote! { None },
                        _ => unreachable!("privileged return argument was validated while parsing"),
                    };
                    let touches_floating_point = sequence_args.touches_floating_point;
                    let integer_division_body = match sequence_args.integer_division.as_deref() {
                        Some("signed") => {
                            quote! { Some(#integer_division_operation_ident::Signed) }
                        }
                        Some("unsigned") => {
                            quote! { Some(#integer_division_operation_ident::Unsigned) }
                        }
                        Some("signed_word") => {
                            quote! { Some(#integer_division_operation_ident::SignedWord) }
                        }
                        Some("unsigned_word") => {
                            quote! { Some(#integer_division_operation_ident::UnsignedWord) }
                        }
                        None => quote! { None },
                        _ => unreachable!("integer division argument was validated while parsing"),
                    };
                    let integer_add_sub_body = match sequence_args.integer_add_sub.as_deref() {
                        Some("add") => quote! { Some(#integer_add_sub_operation_ident::Add) },
                        Some("subtract") => {
                            quote! { Some(#integer_add_sub_operation_ident::Subtract) }
                        }
                        Some("add_word") => {
                            quote! { Some(#integer_add_sub_operation_ident::AddWord) }
                        }
                        Some("subtract_word") => {
                            quote! { Some(#integer_add_sub_operation_ident::SubtractWord) }
                        }
                        None => quote! { None },
                        _ => unreachable!("integer add/sub argument was validated while parsing"),
                    };
                    let integer_comparison_body = match sequence_args.integer_comparison.as_deref()
                    {
                        Some("signed") => {
                            quote! { Some(#integer_comparison_operation_ident::Signed) }
                        }
                        Some("unsigned") => {
                            quote! { Some(#integer_comparison_operation_ident::Unsigned) }
                        }
                        None => quote! { None },
                        _ => {
                            unreachable!("integer comparison argument was validated while parsing")
                        }
                    };
                    let integer_multiply_body = match sequence_args.integer_multiply.as_deref() {
                        Some("low") => {
                            quote! { Some(#integer_multiply_operation_ident::Low) }
                        }
                        Some("signed_high") => {
                            quote! { Some(#integer_multiply_operation_ident::SignedHigh) }
                        }
                        Some("signed_unsigned_high") => {
                            quote! { Some(#integer_multiply_operation_ident::SignedUnsignedHigh) }
                        }
                        Some("unsigned_high") => {
                            quote! { Some(#integer_multiply_operation_ident::UnsignedHigh) }
                        }
                        Some("low_word") => {
                            quote! { Some(#integer_multiply_operation_ident::LowWord) }
                        }
                        None => quote! { None },
                        _ => unreachable!("integer multiply argument was validated while parsing"),
                    };
                    let integer_shift_body = match sequence_args.integer_shift.as_deref() {
                        Some("logical_left") => {
                            quote! { Some(#integer_shift_operation_ident::LogicalLeft) }
                        }
                        Some("logical_right") => {
                            quote! { Some(#integer_shift_operation_ident::LogicalRight) }
                        }
                        Some("arithmetic_right") => {
                            quote! { Some(#integer_shift_operation_ident::ArithmeticRight) }
                        }
                        Some("rotate_left") => {
                            quote! { Some(#integer_shift_operation_ident::RotateLeft) }
                        }
                        Some("rotate_right") => {
                            quote! { Some(#integer_shift_operation_ident::RotateRight) }
                        }
                        Some("logical_left_word") => {
                            quote! { Some(#integer_shift_operation_ident::LogicalLeftWord) }
                        }
                        Some("logical_right_word") => {
                            quote! { Some(#integer_shift_operation_ident::LogicalRightWord) }
                        }
                        Some("arithmetic_right_word") => {
                            quote! { Some(#integer_shift_operation_ident::ArithmeticRightWord) }
                        }
                        Some("rotate_left_word") => {
                            quote! { Some(#integer_shift_operation_ident::RotateLeftWord) }
                        }
                        Some("rotate_right_word") => {
                            quote! { Some(#integer_shift_operation_ident::RotateRightWord) }
                        }
                        Some("bit_clear") => {
                            quote! { Some(#integer_shift_operation_ident::BitClear) }
                        }
                        Some("bit_extract") => {
                            quote! { Some(#integer_shift_operation_ident::BitExtract) }
                        }
                        Some("bit_invert") => {
                            quote! { Some(#integer_shift_operation_ident::BitInvert) }
                        }
                        Some("bit_set") => {
                            quote! { Some(#integer_shift_operation_ident::BitSet) }
                        }
                        None => quote! { None },
                        _ => unreachable!("integer shift argument was validated while parsing"),
                    };
                    let integer_bitmanip_body = match sequence_args.integer_bitmanip.as_deref() {
                        Some(operation) => {
                            let operation = integer_bitmanip_operation_tokens(
                                operation,
                                &integer_bitmanip_operation_ident,
                            );
                            quote! { Some(#operation) }
                        }
                        None => quote! { None },
                    };
                    let integer_unary_bitmanip_body =
                        match sequence_args.integer_unary_bitmanip.as_deref() {
                            Some(operation) => {
                                let operation = integer_unary_bitmanip_operation_tokens(
                                    operation,
                                    &integer_unary_bitmanip_operation_ident,
                                );
                                quote! { Some(#operation) }
                            }
                            None => quote! { None },
                        };
                    let integer_crypto_body = match sequence_args.integer_crypto.as_deref() {
                        Some(operation) => {
                            let operation = integer_crypto_operation_tokens(
                                operation,
                                &integer_crypto_operation_ident,
                            );
                            quote! { Some(#operation) }
                        }
                        None => quote! { None },
                    };
                    let scalar_integer_dependency_body = match sequence_args
                        .scalar_integer_dependency
                        .as_deref()
                    {
                        Some("arithmetic") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Arithmetic) }
                        }
                        Some("comparison") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Comparison) }
                        }
                        Some("multiplication") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Multiplication) }
                        }
                        Some("logical") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Logical) }
                        }
                        Some("shift") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Shift) }
                        }
                        Some("bit_manipulation") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::BitManipulation) }
                        }
                        Some("conditional") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Conditional) }
                        }
                        Some("cryptography") => {
                            quote! { Some(#scalar_integer_dependency_class_ident::Cryptography) }
                        }
                        None => quote! { None },
                        _ => unreachable!(
                            "scalar integer dependency argument was validated while parsing"
                        ),
                    };
                    let privileged_wait_body = match sequence_args.privileged_wait.as_deref() {
                        Some("supervisor_timeout") => {
                            quote! { Some(#privileged_wait_operation_ident::SupervisorTimeoutTrap) }
                        }
                        None => quote! { None },
                        _ => unreachable!("privileged wait argument was validated while parsing"),
                    };
                    let lr_sc_body = match sequence_args.lr_sc.as_deref() {
                        Some("load_reserved_word") => {
                            quote! { Some(#lr_sc_operation_ident::LoadReservedWord) }
                        }
                        Some("load_reserved_doubleword") => {
                            quote! { Some(#lr_sc_operation_ident::LoadReservedDoubleword) }
                        }
                        Some("store_conditional_word") => {
                            quote! { Some(#lr_sc_operation_ident::StoreConditionalWord) }
                        }
                        Some("store_conditional_doubleword") => {
                            quote! { Some(#lr_sc_operation_ident::StoreConditionalDoubleword) }
                        }
                        None => quote! { None },
                        _ => unreachable!("LR/SC argument was validated while parsing"),
                    };
                    let catalog_instruction_name_body =
                        match sequence_args.catalog_instruction.as_deref() {
                            Some(instruction_name) => quote! { Some(#instruction_name) },
                            None => quote! { None },
                        };

                    return quote! {
                        impl #impl_generics #sequence_hints_trait_ident for #name #ty_generics #where_clause {
                            fn sequence_catalog_instruction_name(&self) -> Option<&'static str> {
                                #catalog_instruction_name_body
                            }

                            fn sequence_result_uniqueness_class(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultUniquenessClass {
                                #result_uniqueness_body
                            }

                            fn sequence_result_uniqueness_requirements(&self, result_operand: &str) -> &'static [::riscv_instruction_types::InstructionResultRequirement] {
                                #result_requirements_body
                            }

                            fn sequence_result_normative_reference(&self, result_operand: &str) -> Option<&'static str> {
                                #result_reference_body
                            }

                            fn sequence_result_spec(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultSpec {
                                #result_spec_body
                            }

                            fn sequence_privileged_return_setup(&self) -> Option<#privileged_return_operation_ident> {
                                #privileged_return_body
                            }

                            fn sequence_privileged_wait_setup(&self) -> Option<#privileged_wait_operation_ident> {
                                #privileged_wait_body
                            }

                            fn sequence_lr_sc_operation(&self) -> Option<#lr_sc_operation_ident> {
                                #lr_sc_body
                            }

                            fn sequence_integer_division_operation(&self) -> Option<#integer_division_operation_ident> {
                                #integer_division_body
                            }

                            fn sequence_integer_add_sub_operation(&self) -> Option<#integer_add_sub_operation_ident> {
                                #integer_add_sub_body
                            }

                            fn sequence_integer_comparison_operation(&self) -> Option<#integer_comparison_operation_ident> {
                                #integer_comparison_body
                            }

                            fn sequence_integer_multiply_operation(&self) -> Option<#integer_multiply_operation_ident> {
                                #integer_multiply_body
                            }

                            fn sequence_integer_shift_operation(&self) -> Option<#integer_shift_operation_ident> {
                                #integer_shift_body
                            }

                            fn sequence_integer_bitmanip_operation(&self) -> Option<#integer_bitmanip_operation_ident> {
                                #integer_bitmanip_body
                            }

                            fn sequence_integer_unary_bitmanip_operation(&self) -> Option<#integer_unary_bitmanip_operation_ident> {
                                #integer_unary_bitmanip_body
                            }

                            fn sequence_integer_crypto_operation(&self) -> Option<#integer_crypto_operation_ident> {
                                #integer_crypto_body
                            }

                            fn sequence_scalar_integer_dependency_class(&self) -> Option<#scalar_integer_dependency_class_ident> {
                                #scalar_integer_dependency_body
                            }

                            fn sequence_touches_floating_point(&self) -> bool {
                                #touches_floating_point
                            }
                        }
                    };
                }
            };

            let memory_base_field_ident = match &sequence_args.memory_base {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let csr_field_ident = match &sequence_args.csr {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let csr_source_field_ident = match &sequence_args.csr_source {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let csr_immediate_field_ident = match &sequence_args.csr_immediate {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            if let Some(field_name) = &sequence_args.record_only_result
                && let Err(err) = find_named_field(fields_named, field_name)
            {
                return err.to_compile_error();
            }
            let pc_relative_field_ident = match &sequence_args.pc_relative {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let control_flow_link_field_ident = match &sequence_args.control_flow_link {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let direct_control_flow_immediate_field_ident =
                match &sequence_args.direct_control_flow_immediate {
                    Some(field_name) => match find_named_field(fields_named, field_name) {
                        Ok(field) => field.ident.clone(),
                        Err(err) => return err.to_compile_error(),
                    },
                    None => None,
                };
            let integer_shamt_field_ident = match &sequence_args.integer_shamt_operand {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let integer_crypto_immediate_field_ident =
                match &sequence_args.integer_crypto_immediate_operand {
                    Some(field_name) => match find_named_field(fields_named, field_name) {
                        Ok(field) => field.ident.clone(),
                        Err(err) => return err.to_compile_error(),
                    },
                    None => None,
                };
            let stack_frame_field_ident = match &sequence_args.stack_frame_operand {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let table_jump_index_field_ident = match &sequence_args.table_jump_index {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let floating_rounding_mode_field_ident = match &sequence_args.floating_rounding_mode {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            for (field_name, _) in &sequence_args.floating_point_operand_formats {
                if let Err(err) = find_named_field(fields_named, field_name) {
                    return err.to_compile_error();
                }
            }
            let vector_mask_field_ident = match &sequence_args.vector_mask {
                Some(field_name) => match find_named_field(fields_named, field_name) {
                    Ok(field) => field.ident.clone(),
                    Err(err) => return err.to_compile_error(),
                },
                None => None,
            };
            let vector_type_field_ident = fields_named.named.iter().find_map(|field| {
                let syn::Type::Path(path) = &field.ty else {
                    return None;
                };
                path.path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "VectorTypeImmediate")
                    .then(|| field.ident.clone())
                    .flatten()
            });
            let vector_length_immediate_field_ident =
                if sequence_args.vector_instruction.as_deref() == Some("vsetivli") {
                    match find_named_field(fields_named, "uimm") {
                        Ok(field) => field.ident.clone(),
                        Err(err) => return err.to_compile_error(),
                    }
                } else {
                    None
                };

            if sequence_args.stack_frame_operation.is_some()
                != sequence_args.stack_frame_operand.is_some()
            {
                return syn::Error::new_spanned(
                    name,
                    "`stack_frame_operation` and `stack_frame_operand` must be specified together",
                )
                .to_compile_error();
            }
            if sequence_args.direct_control_flow.is_some()
                != sequence_args.direct_control_flow_immediate.is_some()
            {
                return syn::Error::new_spanned(
                    name,
                    "`direct_control_flow` and `direct_control_flow_immediate` must be specified together",
                )
                .to_compile_error();
            }
            if sequence_args.integer_shamt.is_some()
                != sequence_args.integer_shamt_operand.is_some()
            {
                return syn::Error::new_spanned(
                    name,
                    "`integer_shamt` and `integer_shamt_operand` must be specified together",
                )
                .to_compile_error();
            }
            if sequence_args.integer_crypto_immediate_operand.is_some()
                && sequence_args.integer_crypto.is_none()
            {
                return syn::Error::new_spanned(
                    name,
                    "`integer_crypto_immediate_operand` requires `integer_crypto`",
                )
                .to_compile_error();
            }
            if sequence_args.control_flow_link.is_some()
                && sequence_args.control_flow_link_fixed.is_some()
            {
                return syn::Error::new_spanned(
                    name,
                    "`control_flow_link` and `control_flow_link_fixed` are mutually exclusive",
                )
                .to_compile_error();
            }
            let has_control_flow_link = sequence_args.control_flow_link.is_some()
                || sequence_args.control_flow_link_fixed.is_some();
            if sequence_args.indirect_control_flow.is_some()
                && (sequence_args.direct_control_flow.is_some()
                    || !has_control_flow_link
                    || (sequence_args.pc_relative.is_none()
                        && sequence_args.pc_relative_fixed.is_none()))
            {
                return syn::Error::new_spanned(
                    name,
                    "`indirect_control_flow` requires a PC-relative target, exactly one link register, and no direct-control-flow contract",
                )
                .to_compile_error();
            }
            if has_control_flow_link
                && sequence_args.indirect_control_flow.is_none()
                && sequence_args.direct_control_flow.is_none()
            {
                return syn::Error::new_spanned(
                    name,
                    "a control-flow link register requires a direct or indirect control-flow contract",
                )
                .to_compile_error();
            }

            let catalog_instruction_name_body = match sequence_args.catalog_instruction.as_deref() {
                Some(instruction_name) => quote! { Some(#instruction_name) },
                None => quote! { None },
            };
            let record_only_result_operand_name_body =
                match sequence_args.record_only_result.as_deref() {
                    Some(operand_name) => quote! { Some(#operand_name) },
                    None => quote! { None },
                };
            let mut memory_register_pushes = Vec::new();
            if let Some(field_ident) = memory_base_field_ident {
                memory_register_pushes.push(quote! {
                    registers.push(
                        #sequence_register_operand_ident::sequence_integer_register(self.#field_ident)
                            .expect("sequence memory_base must map to an integer register"),
                    );
                });
            }
            if let Some(register_number) = sequence_args.memory_base_fixed {
                memory_register_pushes.push(quote! {
                    registers.push(
                        #integer_register_ident::new(#register_number)
                            .expect("sequence memory_base_fixed must be a valid integer register"),
                    );
                });
            }

            let csr_write_source_is_zero_body = match (
                csr_source_field_ident.as_ref(),
                csr_immediate_field_ident.as_ref(),
            ) {
                (Some(field_ident), None) | (None, Some(field_ident)) => quote! {
                    ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) == 0
                },
                (None, None) => quote! { false },
                (Some(_), Some(_)) => {
                    unreachable!("one CSR instruction cannot have two write sources")
                }
            };
            let csr_access_kind_body = match sequence_args.catalog_instruction.as_deref() {
                Some("csrrw" | "csrrwi") => {
                    quote! { ::riscv_instruction_types::CsrAccessKind::Swap }
                }
                Some("csrrs" | "csrrsi") => {
                    quote! { ::riscv_instruction_types::CsrAccessKind::SetBits }
                }
                Some("csrrc" | "csrrci") => {
                    quote! { ::riscv_instruction_types::CsrAccessKind::ClearBits }
                }
                _ if csr_field_ident.is_none() => {
                    quote! { ::riscv_instruction_types::CsrAccessKind::Swap }
                }
                _ => unreachable!("CSR instruction must have a known typed access kind"),
            };
            let csr_immediate_source_body = match csr_immediate_field_ident.as_ref() {
                Some(field_ident) => quote! {
                    Some(::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) as u8)
                },
                None => quote! { None },
            };
            let csr_write_setup_body = match (
                csr_field_ident.as_ref(),
                csr_source_field_ident.as_ref(),
            ) {
                (Some(csr_field_ident), Some(csr_source_field_ident)) => quote! {
                    Some(#csr_setup_ident {
                        csr: ::core::convert::Into::into(self.#csr_field_ident),
                        access_kind: #csr_access_kind_body,
                        rs1: Some(
                            #sequence_register_operand_ident::sequence_integer_register(self.#csr_source_field_ident)
                                .expect("sequence csr_source must map to an integer register"),
                        ),
                        immediate_source: #csr_immediate_source_body,
                        write_source_is_zero: #csr_write_source_is_zero_body,
                    })
                },
                (Some(csr_field_ident), None) => quote! {
                    Some(#csr_setup_ident {
                        csr: ::core::convert::Into::into(self.#csr_field_ident),
                        access_kind: #csr_access_kind_body,
                        rs1: None,
                        immediate_source: #csr_immediate_source_body,
                        write_source_is_zero: #csr_write_source_is_zero_body,
                    })
                },
                _ => quote! { None },
            };
            let disable_csr_write_body = match (
                csr_source_field_ident.as_ref(),
                csr_immediate_field_ident.as_ref(),
            ) {
                (Some(field_ident), None) | (None, Some(field_ident)) => quote! {
                    let changed = ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) != 0;
                    ::riscv_instruction_types::ValidatedValue::set(&mut self.#field_ident, 0)
                        .expect("zero must be valid for a conditional CSR write source");
                    changed
                },
                (None, None) => quote! { false },
                (Some(_), Some(_)) => {
                    unreachable!("one CSR instruction cannot have two write sources")
                }
            };
            let set_csr_source_encoded_value_body = match (
                csr_source_field_ident.as_ref(),
                csr_immediate_field_ident.as_ref(),
            ) {
                (Some(field_ident), None) | (None, Some(field_ident)) => quote! {
                    let previous = ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident);
                    ::riscv_instruction_types::ValidatedValue::set(
                        &mut self.#field_ident,
                        value.into(),
                    )
                    .map_err(|error| ::riscv_instruction_types::OperandAccessError::new(
                        "CSR source operand",
                        format!("cannot assign encoded value {value}: {error}"),
                    ))?;
                    Ok(previous != ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident))
                },
                (None, None) => quote! {
                    Err(::riscv_instruction_types::OperandAccessError::new(
                        "CSR source operand",
                        "instruction does not expose a mutable CSR source",
                    ))
                },
                (Some(_), Some(_)) => {
                    unreachable!("one CSR instruction cannot have two write sources")
                }
            };

            let pc_relative_body = match (pc_relative_field_ident, sequence_args.pc_relative_fixed)
            {
                (Some(field_ident), _) => quote! {
                    #sequence_register_operand_ident::sequence_integer_register(self.#field_ident)
                },
                (None, Some(register_number)) => quote! {
                    #integer_register_ident::new(#register_number).ok()
                },
                (None, None) => quote! { None },
            };
            let pc_relative_operand_name_body = match &sequence_args.pc_relative {
                Some(field_name) => quote! { Some(#field_name) },
                None => quote! { None },
            };
            let control_flow_link_body = match (
                control_flow_link_field_ident,
                sequence_args.control_flow_link_fixed,
            ) {
                (Some(field_ident), _) => quote! {
                    #sequence_register_operand_ident::sequence_integer_register(self.#field_ident)
                },
                (None, Some(register_number)) => quote! {
                    #integer_register_ident::new(#register_number).ok()
                },
                (None, None) => quote! { None },
            };
            let control_flow_link_operand_name_body = match &sequence_args.control_flow_link {
                Some(field_name) => quote! { Some(#field_name) },
                None => quote! { None },
            };
            let indirect_control_flow_setup_body = match sequence_args
                .indirect_control_flow
                .as_deref()
            {
                Some(operation) => {
                    let operation = match operation {
                        "jalr" => quote! { #indirect_control_flow_operation_ident::Jalr },
                        "c.jr" => quote! {
                            #indirect_control_flow_operation_ident::CompressedJumpRegister
                        },
                        "c.jalr" => quote! {
                            #indirect_control_flow_operation_ident::CompressedJumpAndLinkRegister
                        },
                        _ => unreachable!("indirect operation was validated while parsing"),
                    };
                    quote! {
                        Some(#indirect_control_flow_setup_ident {
                            operation: #operation,
                            target_register: self.sequence_pc_relative_register()
                                .expect("indirect control flow must define a target register"),
                            target_operand_name: #pc_relative_operand_name_body,
                            link_register: (#control_flow_link_body)
                                .expect("indirect control flow must define a link register"),
                            link_operand_name: #control_flow_link_operand_name_body,
                        })
                    }
                }
                None => quote! { None },
            };
            let direct_control_flow_setup_body = match (
                sequence_args.direct_control_flow.as_deref(),
                direct_control_flow_immediate_field_ident.as_ref(),
            ) {
                (Some(mnemonic), Some(field_ident)) => quote! {
                    Some(#direct_control_flow_setup_ident {
                        mnemonic: #mnemonic,
                        offset: ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident),
                        link_register: #control_flow_link_body,
                        link_operand_name: #control_flow_link_operand_name_body,
                    })
                },
                (None, None) => quote! { None },
                _ => unreachable!("direct control-flow sequence arguments were validated together"),
            };
            let set_direct_control_flow_offset_body = match (
                sequence_args.direct_control_flow_immediate.as_deref(),
                direct_control_flow_immediate_field_ident.as_ref(),
            ) {
                (Some(operand_name), Some(field_ident)) => quote! {
                    ::riscv_instruction_types::set_validated_i32_operand_from_i64(
                        &mut self.#field_ident,
                        #operand_name,
                        i64::from(offset),
                    )
                },
                (None, None) => quote! {
                    Err(::riscv_instruction_types::OperandAccessError::new(
                        "direct control-flow sequence",
                        "instruction does not expose a mutable direct-control-flow offset",
                    ))
                },
                _ => unreachable!("direct control-flow sequence arguments were validated together"),
            };
            let stack_frame_setup_body = match (
                sequence_args.stack_frame_operation.as_deref(),
                stack_frame_field_ident,
            ) {
                (Some("push"), Some(field_ident)) => quote! {
                    Some(#stack_frame_setup_ident {
                        operation: #stack_frame_operation_ident::Push,
                        register_count: self.#field_ident.register_count(),
                        stack_adjustment: self.#field_ident.get_stack_adjustment(),
                    })
                },
                (Some("pop"), Some(field_ident)) => quote! {
                    Some(#stack_frame_setup_ident {
                        operation: #stack_frame_operation_ident::Pop,
                        register_count: self.#field_ident.register_count(),
                        stack_adjustment: self.#field_ident.get_stack_adjustment(),
                    })
                },
                (Some("pop_return"), Some(field_ident)) => quote! {
                    Some(#stack_frame_setup_ident {
                        operation: #stack_frame_operation_ident::PopReturn,
                        register_count: self.#field_ident.register_count(),
                        stack_adjustment: self.#field_ident.get_stack_adjustment(),
                    })
                },
                (None, None) => quote! { None },
                _ => unreachable!("stack-frame sequence arguments were validated together"),
            };

            let touches_floating_point = sequence_args.touches_floating_point;
            let privileged_return_body = match sequence_args.privileged_return.as_deref() {
                Some("machine") => quote! { Some(#privileged_return_operation_ident::Machine) },
                Some("supervisor") => {
                    quote! { Some(#privileged_return_operation_ident::Supervisor) }
                }
                Some("rnmi") => {
                    quote! { Some(#privileged_return_operation_ident::ResumableNmi) }
                }
                Some("debug") => quote! { Some(#privileged_return_operation_ident::Debug) },
                None => quote! { None },
                _ => unreachable!("privileged return argument was validated while parsing"),
            };
            let privileged_wait_body = match sequence_args.privileged_wait.as_deref() {
                Some("supervisor_timeout") => {
                    quote! { Some(#privileged_wait_operation_ident::SupervisorTimeoutTrap) }
                }
                None => quote! { None },
                _ => unreachable!("privileged wait argument was validated while parsing"),
            };
            let lr_sc_body = match sequence_args.lr_sc.as_deref() {
                Some("load_reserved_word") => {
                    quote! { Some(#lr_sc_operation_ident::LoadReservedWord) }
                }
                Some("load_reserved_doubleword") => {
                    quote! { Some(#lr_sc_operation_ident::LoadReservedDoubleword) }
                }
                Some("store_conditional_word") => {
                    quote! { Some(#lr_sc_operation_ident::StoreConditionalWord) }
                }
                Some("store_conditional_doubleword") => {
                    quote! { Some(#lr_sc_operation_ident::StoreConditionalDoubleword) }
                }
                None => quote! { None },
                _ => unreachable!("LR/SC argument was validated while parsing"),
            };
            let integer_division_body = match sequence_args.integer_division.as_deref() {
                Some("signed") => quote! { Some(#integer_division_operation_ident::Signed) },
                Some("unsigned") => quote! { Some(#integer_division_operation_ident::Unsigned) },
                Some("signed_word") => {
                    quote! { Some(#integer_division_operation_ident::SignedWord) }
                }
                Some("unsigned_word") => {
                    quote! { Some(#integer_division_operation_ident::UnsignedWord) }
                }
                None => quote! { None },
                _ => unreachable!("integer division argument was validated while parsing"),
            };
            let integer_add_sub_body = match sequence_args.integer_add_sub.as_deref() {
                Some("add") => quote! { Some(#integer_add_sub_operation_ident::Add) },
                Some("subtract") => quote! { Some(#integer_add_sub_operation_ident::Subtract) },
                Some("add_word") => quote! { Some(#integer_add_sub_operation_ident::AddWord) },
                Some("subtract_word") => {
                    quote! { Some(#integer_add_sub_operation_ident::SubtractWord) }
                }
                None => quote! { None },
                _ => unreachable!("integer add/sub argument was validated while parsing"),
            };
            let integer_comparison_body = match sequence_args.integer_comparison.as_deref() {
                Some("signed") => quote! { Some(#integer_comparison_operation_ident::Signed) },
                Some("unsigned") => quote! { Some(#integer_comparison_operation_ident::Unsigned) },
                None => quote! { None },
                _ => unreachable!("integer comparison argument was validated while parsing"),
            };
            let integer_multiply_body = match sequence_args.integer_multiply.as_deref() {
                Some("low") => quote! { Some(#integer_multiply_operation_ident::Low) },
                Some("signed_high") => {
                    quote! { Some(#integer_multiply_operation_ident::SignedHigh) }
                }
                Some("signed_unsigned_high") => {
                    quote! { Some(#integer_multiply_operation_ident::SignedUnsignedHigh) }
                }
                Some("unsigned_high") => {
                    quote! { Some(#integer_multiply_operation_ident::UnsignedHigh) }
                }
                Some("low_word") => quote! { Some(#integer_multiply_operation_ident::LowWord) },
                None => quote! { None },
                _ => unreachable!("integer multiply argument was validated while parsing"),
            };
            let integer_shift_body = match sequence_args.integer_shift.as_deref() {
                Some("logical_left") => {
                    quote! { Some(#integer_shift_operation_ident::LogicalLeft) }
                }
                Some("logical_right") => {
                    quote! { Some(#integer_shift_operation_ident::LogicalRight) }
                }
                Some("arithmetic_right") => {
                    quote! { Some(#integer_shift_operation_ident::ArithmeticRight) }
                }
                Some("rotate_left") => {
                    quote! { Some(#integer_shift_operation_ident::RotateLeft) }
                }
                Some("rotate_right") => {
                    quote! { Some(#integer_shift_operation_ident::RotateRight) }
                }
                Some("logical_left_word") => {
                    quote! { Some(#integer_shift_operation_ident::LogicalLeftWord) }
                }
                Some("logical_right_word") => {
                    quote! { Some(#integer_shift_operation_ident::LogicalRightWord) }
                }
                Some("arithmetic_right_word") => {
                    quote! { Some(#integer_shift_operation_ident::ArithmeticRightWord) }
                }
                Some("rotate_left_word") => {
                    quote! { Some(#integer_shift_operation_ident::RotateLeftWord) }
                }
                Some("rotate_right_word") => {
                    quote! { Some(#integer_shift_operation_ident::RotateRightWord) }
                }
                Some("bit_clear") => {
                    quote! { Some(#integer_shift_operation_ident::BitClear) }
                }
                Some("bit_extract") => {
                    quote! { Some(#integer_shift_operation_ident::BitExtract) }
                }
                Some("bit_invert") => {
                    quote! { Some(#integer_shift_operation_ident::BitInvert) }
                }
                Some("bit_set") => {
                    quote! { Some(#integer_shift_operation_ident::BitSet) }
                }
                None => quote! { None },
                _ => unreachable!("integer shift argument was validated while parsing"),
            };
            let integer_shamt_setup_body = match (
                sequence_args.integer_shamt.as_deref(),
                integer_shamt_field_ident.as_ref(),
            ) {
                (Some(operation), Some(field_ident)) => {
                    let operation = match operation {
                        "rotate_right" => quote! { #integer_shamt_operation_ident::RotateRight },
                        "rotate_right_word" => {
                            quote! { #integer_shamt_operation_ident::RotateRightWord }
                        }
                        "compressed_logical_left" => {
                            quote! { #integer_shamt_operation_ident::CompressedLogicalLeft }
                        }
                        "compressed_logical_right" => {
                            quote! { #integer_shamt_operation_ident::CompressedLogicalRight }
                        }
                        "compressed_arithmetic_right" => {
                            quote! { #integer_shamt_operation_ident::CompressedArithmeticRight }
                        }
                        "logical_left" => quote! { #integer_shamt_operation_ident::LogicalLeft },
                        "logical_left_word" => {
                            quote! { #integer_shamt_operation_ident::LogicalLeftWord }
                        }
                        "logical_right" => quote! { #integer_shamt_operation_ident::LogicalRight },
                        "logical_right_word" => {
                            quote! { #integer_shamt_operation_ident::LogicalRightWord }
                        }
                        "arithmetic_right" => {
                            quote! { #integer_shamt_operation_ident::ArithmeticRight }
                        }
                        "arithmetic_right_word" => {
                            quote! { #integer_shamt_operation_ident::ArithmeticRightWord }
                        }
                        "shift_left_unsigned_word" => {
                            quote! { #integer_shamt_operation_ident::ShiftLeftUnsignedWord }
                        }
                        "bit_clear" => quote! { #integer_shamt_operation_ident::BitClear },
                        "bit_extract" => quote! { #integer_shamt_operation_ident::BitExtract },
                        "bit_invert" => quote! { #integer_shamt_operation_ident::BitInvert },
                        "bit_set" => quote! { #integer_shamt_operation_ident::BitSet },
                        _ => unreachable!("integer shamt argument was validated while parsing"),
                    };
                    quote! {
                        Some(#integer_shamt_setup_ident {
                            operation: #operation,
                            amount: ::riscv_instruction_types::ValidatedValue::get(&self.#field_ident),
                        })
                    }
                }
                (None, None) => quote! { None },
                _ => unreachable!("integer shamt sequence arguments were validated together"),
            };
            let set_integer_shamt_body = match (
                sequence_args.integer_shamt_operand.as_deref(),
                integer_shamt_field_ident.as_ref(),
            ) {
                (Some(operand_name), Some(field_ident)) => quote! {
                    ::riscv_instruction_types::set_validated_u32_operand_from_i64(
                        &mut self.#field_ident,
                        #operand_name,
                        i64::from(amount),
                    )
                },
                (None, None) => quote! {
                    Err(::riscv_instruction_types::OperandAccessError::new(
                        "integer shamt sequence",
                        "instruction does not expose a mutable shamt operand",
                    ))
                },
                _ => unreachable!("integer shamt sequence arguments were validated together"),
            };
            let integer_bitmanip_body = match sequence_args.integer_bitmanip.as_deref() {
                Some(operation) => {
                    let operation = integer_bitmanip_operation_tokens(
                        operation,
                        &integer_bitmanip_operation_ident,
                    );
                    quote! { Some(#operation) }
                }
                None => quote! { None },
            };
            let integer_unary_bitmanip_body = match sequence_args.integer_unary_bitmanip.as_deref()
            {
                Some(operation) => {
                    let operation = integer_unary_bitmanip_operation_tokens(
                        operation,
                        &integer_unary_bitmanip_operation_ident,
                    );
                    quote! { Some(#operation) }
                }
                None => quote! { None },
            };
            let integer_crypto_body = match sequence_args.integer_crypto.as_deref() {
                Some(operation) => {
                    let operation =
                        integer_crypto_operation_tokens(operation, &integer_crypto_operation_ident);
                    quote! { Some(#operation) }
                }
                None => quote! { None },
            };
            let integer_crypto_immediate_body = match integer_crypto_immediate_field_ident.as_ref()
            {
                Some(field_ident) => quote! {
                    Some(::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) as u8)
                },
                None => quote! { None },
            };
            let set_integer_crypto_immediate_body = match (
                sequence_args.integer_crypto_immediate_operand.as_deref(),
                integer_crypto_immediate_field_ident.as_ref(),
            ) {
                (Some(operand_name), Some(field_ident)) => quote! {
                    ::riscv_instruction_types::set_validated_u32_operand_from_i64(
                        &mut self.#field_ident,
                        #operand_name,
                        i64::from(value),
                    )
                },
                (None, None) => quote! {
                    Err(::riscv_instruction_types::OperandAccessError::new(
                        "integer crypto sequence",
                        "instruction does not expose a mutable crypto immediate operand",
                    ))
                },
                _ => unreachable!(
                    "integer crypto immediate field was resolved from its configured operand"
                ),
            };
            let scalar_integer_dependency_body = match sequence_args
                .scalar_integer_dependency
                .as_deref()
            {
                Some("arithmetic") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::Arithmetic) }
                }
                Some("comparison") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::Comparison) }
                }
                Some("multiplication") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::Multiplication) }
                }
                Some("logical") => quote! { Some(#scalar_integer_dependency_class_ident::Logical) },
                Some("shift") => quote! { Some(#scalar_integer_dependency_class_ident::Shift) },
                Some("bit_manipulation") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::BitManipulation) }
                }
                Some("conditional") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::Conditional) }
                }
                Some("cryptography") => {
                    quote! { Some(#scalar_integer_dependency_class_ident::Cryptography) }
                }
                None => quote! { None },
                _ => unreachable!("scalar integer dependency argument was validated while parsing"),
            };
            let table_jump_index_body = match table_jump_index_field_ident {
                Some(field_ident) => quote! {
                    Some(::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) as u16)
                },
                None => quote! { None },
            };
            let floating_rounding_mode_body = match floating_rounding_mode_field_ident {
                Some(field_ident) => quote! {
                    Some(::riscv_instruction_types::ValidatedValue::get(&self.#field_ident) as u8)
                },
                None => quote! { None },
            };
            let floating_point_operand_format_entries = sequence_args
                .floating_point_operand_formats
                .iter()
                .map(|(operand_name, format)| {
                    let format = match format.as_str() {
                        "binary16" => quote! {
                            #floating_point_operand_format_ident::Fixed(
                                #scalar_floating_point_format_ident::Binary16
                            )
                        },
                        "bfloat16" => quote! {
                            #floating_point_operand_format_ident::Fixed(
                                #scalar_floating_point_format_ident::BFloat16
                            )
                        },
                        "binary32" => quote! {
                            #floating_point_operand_format_ident::Fixed(
                                #scalar_floating_point_format_ident::Binary32
                            )
                        },
                        "binary64" => quote! {
                            #floating_point_operand_format_ident::Fixed(
                                #scalar_floating_point_format_ident::Binary64
                            )
                        },
                        "binary128" => quote! {
                            #floating_point_operand_format_ident::Fixed(
                                #scalar_floating_point_format_ident::Binary128
                            )
                        },
                        "vector_sew" => quote! { #floating_point_operand_format_ident::VectorSew },
                        _ => unreachable!("floating-point formats were validated while parsing"),
                    };
                    quote! {
                        #floating_point_operand_format_hint_ident {
                            operand_name: #operand_name,
                            format: #format,
                        }
                    }
                });
            let floating_point_operand_formats_body = quote! {
                &[#(#floating_point_operand_format_entries),*]
            };
            let vector_instruction_name_body = match sequence_args.vector_instruction.as_deref() {
                Some(instruction_name) => quote! { Some(#instruction_name) },
                None => quote! { None },
            };
            let vector_type_immediate_body = match vector_type_field_ident {
                Some(field_ident) => quote! { Some(self.#field_ident) },
                None => quote! { None },
            };
            let vector_length_immediate_body = match vector_length_immediate_field_ident {
                Some(field_ident) => quote! {
                    Some(<_ as ::riscv_instruction_types::ValidatedValue<u32>>::get(&self.#field_ident))
                },
                None => quote! { None },
            };
            let vector_masked_body = match vector_mask_field_ident.as_ref() {
                Some(field_ident) => quote! { Some(!self.#field_ident) },
                None => quote! { None },
            };
            let set_vector_masked_body = match vector_mask_field_ident {
                Some(field_ident) => quote! {
                    let encoded_vm = !masked;
                    let changed = self.#field_ident != encoded_vm;
                    self.#field_ident = encoded_vm;
                    Some(changed)
                },
                None => quote! { None },
            };
            let uses_implicit_vector_mask_register = sequence_args.vector_implicit_v0;

            quote! {
                impl #impl_generics #sequence_hints_trait_ident for #name #ty_generics #where_clause {
                    fn sequence_catalog_instruction_name(&self) -> Option<&'static str> {
                        #catalog_instruction_name_body
                    }

                    fn sequence_result_uniqueness_class(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultUniquenessClass {
                        #result_uniqueness_body
                    }

                    fn sequence_result_uniqueness_requirements(&self, result_operand: &str) -> &'static [::riscv_instruction_types::InstructionResultRequirement] {
                        #result_requirements_body
                    }

                    fn sequence_result_normative_reference(&self, result_operand: &str) -> Option<&'static str> {
                        #result_reference_body
                    }

                    fn sequence_result_spec(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultSpec {
                        #result_spec_body
                    }

                    fn sequence_record_only_result_operand_name(&self) -> Option<&'static str> {
                        #record_only_result_operand_name_body
                    }

                    fn sequence_memory_base_registers(&self) -> Vec<#integer_register_ident> {
                        let mut registers = Vec::new();
                        #(#memory_register_pushes)*
                        registers
                    }

                    fn sequence_csr_write_setup(&self) -> Option<#csr_setup_ident> {
                        #csr_write_setup_body
                    }

                    fn sequence_disable_csr_write(&mut self) -> bool {
                        #disable_csr_write_body
                    }

                    fn sequence_set_csr_source_encoded_value(
                        &mut self,
                        value: u8,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        #set_csr_source_encoded_value_body
                    }

                    fn sequence_pc_relative_register(&self) -> Option<#integer_register_ident> {
                        #pc_relative_body
                    }

                    fn sequence_pc_relative_register_operand_name(&self) -> Option<&'static str> {
                        #pc_relative_operand_name_body
                    }

                    fn sequence_direct_control_flow_setup(&self) -> Option<#direct_control_flow_setup_ident> {
                        #direct_control_flow_setup_body
                    }

                    fn sequence_set_direct_control_flow_offset(
                        &mut self,
                        offset: i32,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        #set_direct_control_flow_offset_body
                    }

                    fn sequence_indirect_control_flow_setup(&self) -> Option<#indirect_control_flow_setup_ident> {
                        #indirect_control_flow_setup_body
                    }

                    fn sequence_stack_frame_setup(&self) -> Option<#stack_frame_setup_ident> {
                        #stack_frame_setup_body
                    }

                    fn sequence_privileged_return_setup(&self) -> Option<#privileged_return_operation_ident> {
                        #privileged_return_body
                    }

                    fn sequence_privileged_wait_setup(&self) -> Option<#privileged_wait_operation_ident> {
                        #privileged_wait_body
                    }

                    fn sequence_lr_sc_operation(&self) -> Option<#lr_sc_operation_ident> {
                        #lr_sc_body
                    }

                    fn sequence_integer_division_operation(&self) -> Option<#integer_division_operation_ident> {
                        #integer_division_body
                    }

                    fn sequence_integer_add_sub_operation(&self) -> Option<#integer_add_sub_operation_ident> {
                        #integer_add_sub_body
                    }

                    fn sequence_integer_comparison_operation(&self) -> Option<#integer_comparison_operation_ident> {
                        #integer_comparison_body
                    }

                    fn sequence_integer_multiply_operation(&self) -> Option<#integer_multiply_operation_ident> {
                        #integer_multiply_body
                    }

                    fn sequence_integer_shift_operation(&self) -> Option<#integer_shift_operation_ident> {
                        #integer_shift_body
                    }

                    fn sequence_integer_shamt_setup(&self) -> Option<#integer_shamt_setup_ident> {
                        #integer_shamt_setup_body
                    }

                    fn sequence_integer_bitmanip_operation(&self) -> Option<#integer_bitmanip_operation_ident> {
                        #integer_bitmanip_body
                    }

                    fn sequence_integer_unary_bitmanip_operation(&self) -> Option<#integer_unary_bitmanip_operation_ident> {
                        #integer_unary_bitmanip_body
                    }

                    fn sequence_integer_crypto_operation(&self) -> Option<#integer_crypto_operation_ident> {
                        #integer_crypto_body
                    }

                    fn sequence_integer_crypto_immediate(&self) -> Option<u8> {
                        #integer_crypto_immediate_body
                    }

                    fn sequence_set_integer_crypto_immediate(
                        &mut self,
                        value: u8,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        #set_integer_crypto_immediate_body
                    }

                    fn sequence_set_integer_shamt(
                        &mut self,
                        amount: u32,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        #set_integer_shamt_body
                    }

                    fn sequence_scalar_integer_dependency_class(&self) -> Option<#scalar_integer_dependency_class_ident> {
                        #scalar_integer_dependency_body
                    }

                    fn sequence_table_jump_index(&self) -> Option<u16> {
                        #table_jump_index_body
                    }

                    fn sequence_touches_floating_point(&self) -> bool {
                        #touches_floating_point
                    }

                    fn sequence_floating_point_operand_formats(
                        &self,
                    ) -> &'static [#floating_point_operand_format_hint_ident] {
                        #floating_point_operand_formats_body
                    }

                    fn sequence_floating_rounding_mode(&self) -> Option<u8> {
                        #floating_rounding_mode_body
                    }

                    fn sequence_vector_instruction_name(&self) -> Option<&'static str> {
                        #vector_instruction_name_body
                    }

                    fn sequence_vector_type_immediate(
                        &self,
                    ) -> Option<::riscv_instruction_types::VectorTypeImmediate> {
                        #vector_type_immediate_body
                    }

                    fn sequence_vector_length_immediate(&self) -> Option<u32> {
                        #vector_length_immediate_body
                    }

                    fn sequence_vector_masked(&self) -> Option<bool> {
                        #vector_masked_body
                    }

                    fn sequence_set_vector_masked(&mut self, masked: bool) -> Option<bool> {
                        #set_vector_masked_body
                    }

                    fn sequence_uses_implicit_vector_mask_register(&self) -> bool {
                        #uses_implicit_vector_mask_register
                    }
                }
            }
        }
        Data::Enum(data_enum) => {
            if sequence_args != SequenceArgs::default() {
                return syn::Error::new_spanned(
                    name,
                    "`#[sequence(...)]` is only supported on structs with named fields",
                )
                .to_compile_error();
            }

            let catalog_instruction_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_catalog_instruction_name(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let result_uniqueness_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_result_uniqueness_class(inner, result_operand) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown },
                    Fields::Unit => quote! { Self::#variant_ident => ::riscv_instruction_types::InstructionResultUniquenessClass::Unknown },
                }
            });
            let result_requirements_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_result_uniqueness_requirements(inner, result_operand) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => &[] },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => &[] },
                    Fields::Unit => quote! { Self::#variant_ident => &[] },
                }
            });
            let result_reference_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_result_normative_reference(inner, result_operand) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let result_spec_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_result_spec(inner, result_operand) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => ::riscv_instruction_types::InstructionResultSpec::default() },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => ::riscv_instruction_types::InstructionResultSpec::default() },
                    Fields::Unit => quote! { Self::#variant_ident => ::riscv_instruction_types::InstructionResultSpec::default() },
                }
            });
            let record_only_result_operand_name_match_arms =
                data_enum.variants.iter().map(|variant| {
                    let variant_ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unnamed(fields_unnamed)
                            if fields_unnamed.unnamed.len() == 1 =>
                        {
                            quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_record_only_result_operand_name(inner) }
                        }
                        Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                        Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                        Fields::Unit => quote! { Self::#variant_ident => None },
                    }
                });
            let memory_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_memory_base_registers(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => Vec::new() },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => Vec::new() },
                    Fields::Unit => quote! { Self::#variant_ident => Vec::new() },
                }
            });
            let csr_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_csr_write_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let disable_csr_write_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_disable_csr_write(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => false },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => false },
                    Fields::Unit => quote! { Self::#variant_ident => false },
                }
            });
            let set_csr_source_encoded_value_match_arms =
                data_enum.variants.iter().map(|variant| {
                    let variant_ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                            quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_set_csr_source_encoded_value(inner, value) }
                        }
                        Fields::Named(_) => quote! {
                            Self::#variant_ident { .. } => Err(::riscv_instruction_types::OperandAccessError::new(
                                "CSR source operand",
                                "instruction does not expose a mutable CSR source",
                            ))
                        },
                        Fields::Unnamed(_) => quote! {
                            Self::#variant_ident(..) => Err(::riscv_instruction_types::OperandAccessError::new(
                                "CSR source operand",
                                "instruction does not expose a mutable CSR source",
                            ))
                        },
                        Fields::Unit => quote! {
                            Self::#variant_ident => Err(::riscv_instruction_types::OperandAccessError::new(
                                "CSR source operand",
                                "instruction does not expose a mutable CSR source",
                            ))
                        },
                    }
                });
            let pc_relative_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_pc_relative_register(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let pc_relative_operand_name_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_pc_relative_register_operand_name(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let direct_control_flow_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_direct_control_flow_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let set_direct_control_flow_offset_match_arms =
                data_enum.variants.iter().map(|variant| {
                    let variant_ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                            quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_set_direct_control_flow_offset(inner, offset) }
                        }
                        Fields::Named(_) => quote! { Self::#variant_ident { .. } => Err(::riscv_instruction_types::OperandAccessError::new("direct control-flow sequence", "enum variant does not expose a mutable direct-control-flow offset")) },
                        Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => Err(::riscv_instruction_types::OperandAccessError::new("direct control-flow sequence", "enum variant does not expose a mutable direct-control-flow offset")) },
                        Fields::Unit => quote! { Self::#variant_ident => Err(::riscv_instruction_types::OperandAccessError::new("direct control-flow sequence", "enum variant does not expose a mutable direct-control-flow offset")) },
                    }
                });
            let indirect_control_flow_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_indirect_control_flow_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_division_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_division_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_add_sub_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_add_sub_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_comparison_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_comparison_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_multiply_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_multiply_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_shift_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_shift_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_shamt_setup_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_shamt_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_bitmanip_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_bitmanip_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_unary_bitmanip_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_unary_bitmanip_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_crypto_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_crypto_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let integer_crypto_immediate_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_integer_crypto_immediate(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let set_integer_crypto_immediate_match_arms =
                data_enum.variants.iter().map(|variant| {
                    let variant_ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                            quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_set_integer_crypto_immediate(inner, value) }
                        }
                        Fields::Named(_) => quote! { Self::#variant_ident { .. } => Err(::riscv_instruction_types::OperandAccessError::new("integer crypto sequence", "enum variant does not expose a mutable crypto immediate operand")) },
                        Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => Err(::riscv_instruction_types::OperandAccessError::new("integer crypto sequence", "enum variant does not expose a mutable crypto immediate operand")) },
                        Fields::Unit => quote! { Self::#variant_ident => Err(::riscv_instruction_types::OperandAccessError::new("integer crypto sequence", "enum variant does not expose a mutable crypto immediate operand")) },
                    }
                });
            let set_integer_shamt_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_set_integer_shamt(inner, amount) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => Err(::riscv_instruction_types::OperandAccessError::new("integer shamt sequence", "enum variant does not expose a mutable shamt operand")) },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => Err(::riscv_instruction_types::OperandAccessError::new("integer shamt sequence", "enum variant does not expose a mutable shamt operand")) },
                    Fields::Unit => quote! { Self::#variant_ident => Err(::riscv_instruction_types::OperandAccessError::new("integer shamt sequence", "enum variant does not expose a mutable shamt operand")) },
                }
            });
            let scalar_integer_dependency_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_scalar_integer_dependency_class(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let stack_frame_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_stack_frame_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let floating_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_touches_floating_point(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => false },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => false },
                    Fields::Unit => quote! { Self::#variant_ident => false },
                }
            });
            let floating_point_operand_formats_match_arms =
                data_enum.variants.iter().map(|variant| {
                    let variant_ident = &variant.ident;
                    match &variant.fields {
                        Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                            quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_floating_point_operand_formats(inner) }
                        }
                        Fields::Named(_) => quote! { Self::#variant_ident { .. } => &[] },
                        Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => &[] },
                        Fields::Unit => quote! { Self::#variant_ident => &[] },
                    }
                });
            let floating_rounding_mode_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_floating_rounding_mode(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let privileged_return_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_privileged_return_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let privileged_wait_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_privileged_wait_setup(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let lr_sc_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_lr_sc_operation(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let table_jump_index_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_table_jump_index(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let vector_instruction_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_vector_instruction_name(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let vector_type_immediate_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_vector_type_immediate(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let vector_length_immediate_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_vector_length_immediate(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let vector_masked_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_vector_masked(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let set_vector_masked_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_set_vector_masked(inner, masked) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => None },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => None },
                    Fields::Unit => quote! { Self::#variant_ident => None },
                }
            });
            let implicit_vector_mask_match_arms = data_enum.variants.iter().map(|variant| {
                let variant_ident = &variant.ident;
                match &variant.fields {
                    Fields::Unnamed(fields_unnamed) if fields_unnamed.unnamed.len() == 1 => {
                        quote! { Self::#variant_ident(inner) => #sequence_hints_trait_ident::sequence_uses_implicit_vector_mask_register(inner) }
                    }
                    Fields::Named(_) => quote! { Self::#variant_ident { .. } => false },
                    Fields::Unnamed(_) => quote! { Self::#variant_ident(..) => false },
                    Fields::Unit => quote! { Self::#variant_ident => false },
                }
            });

            quote! {
                impl #impl_generics #sequence_hints_trait_ident for #name #ty_generics #where_clause {
                    fn sequence_catalog_instruction_name(&self) -> Option<&'static str> {
                        match self {
                            #(#catalog_instruction_match_arms),*
                        }
                    }

                    fn sequence_result_uniqueness_class(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultUniquenessClass {
                        match self {
                            #(#result_uniqueness_match_arms),*
                        }
                    }

                    fn sequence_result_uniqueness_requirements(&self, result_operand: &str) -> &'static [::riscv_instruction_types::InstructionResultRequirement] {
                        match self {
                            #(#result_requirements_match_arms),*
                        }
                    }

                    fn sequence_result_normative_reference(&self, result_operand: &str) -> Option<&'static str> {
                        match self {
                            #(#result_reference_match_arms),*
                        }
                    }

                    fn sequence_result_spec(&self, result_operand: &str) -> ::riscv_instruction_types::InstructionResultSpec {
                        match self {
                            #(#result_spec_match_arms),*
                        }
                    }

                    fn sequence_record_only_result_operand_name(&self) -> Option<&'static str> {
                        match self {
                            #(#record_only_result_operand_name_match_arms),*
                        }
                    }

                    fn sequence_memory_base_registers(&self) -> Vec<#integer_register_ident> {
                        match self {
                            #(#memory_match_arms),*
                        }
                    }

                    fn sequence_csr_write_setup(&self) -> Option<#csr_setup_ident> {
                        match self {
                            #(#csr_match_arms),*
                        }
                    }

                    fn sequence_disable_csr_write(&mut self) -> bool {
                        match self {
                            #(#disable_csr_write_match_arms),*
                        }
                    }

                    fn sequence_set_csr_source_encoded_value(
                        &mut self,
                        value: u8,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        match self {
                            #(#set_csr_source_encoded_value_match_arms),*
                        }
                    }

                    fn sequence_pc_relative_register(&self) -> Option<#integer_register_ident> {
                        match self {
                            #(#pc_relative_match_arms),*
                        }
                    }

                    fn sequence_pc_relative_register_operand_name(&self) -> Option<&'static str> {
                        match self {
                            #(#pc_relative_operand_name_match_arms),*
                        }
                    }

                    fn sequence_direct_control_flow_setup(&self) -> Option<#direct_control_flow_setup_ident> {
                        match self {
                            #(#direct_control_flow_match_arms),*
                        }
                    }

                    fn sequence_set_direct_control_flow_offset(
                        &mut self,
                        offset: i32,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        match self {
                            #(#set_direct_control_flow_offset_match_arms),*
                        }
                    }

                    fn sequence_indirect_control_flow_setup(&self) -> Option<#indirect_control_flow_setup_ident> {
                        match self {
                            #(#indirect_control_flow_match_arms),*
                        }
                    }

                    fn sequence_integer_division_operation(&self) -> Option<#integer_division_operation_ident> {
                        match self {
                            #(#integer_division_match_arms),*
                        }
                    }

                    fn sequence_integer_add_sub_operation(&self) -> Option<#integer_add_sub_operation_ident> {
                        match self {
                            #(#integer_add_sub_match_arms),*
                        }
                    }

                    fn sequence_integer_comparison_operation(&self) -> Option<#integer_comparison_operation_ident> {
                        match self {
                            #(#integer_comparison_match_arms),*
                        }
                    }

                    fn sequence_integer_multiply_operation(&self) -> Option<#integer_multiply_operation_ident> {
                        match self {
                            #(#integer_multiply_match_arms),*
                        }
                    }

                    fn sequence_integer_shift_operation(&self) -> Option<#integer_shift_operation_ident> {
                        match self {
                            #(#integer_shift_match_arms),*
                        }
                    }

                    fn sequence_integer_shamt_setup(&self) -> Option<#integer_shamt_setup_ident> {
                        match self {
                            #(#integer_shamt_setup_match_arms),*
                        }
                    }

                    fn sequence_integer_bitmanip_operation(&self) -> Option<#integer_bitmanip_operation_ident> {
                        match self {
                            #(#integer_bitmanip_match_arms),*
                        }
                    }

                    fn sequence_integer_unary_bitmanip_operation(&self) -> Option<#integer_unary_bitmanip_operation_ident> {
                        match self {
                            #(#integer_unary_bitmanip_match_arms),*
                        }
                    }

                    fn sequence_integer_crypto_operation(&self) -> Option<#integer_crypto_operation_ident> {
                        match self {
                            #(#integer_crypto_match_arms),*
                        }
                    }

                    fn sequence_integer_crypto_immediate(&self) -> Option<u8> {
                        match self {
                            #(#integer_crypto_immediate_match_arms),*
                        }
                    }

                    fn sequence_set_integer_crypto_immediate(
                        &mut self,
                        value: u8,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        match self {
                            #(#set_integer_crypto_immediate_match_arms),*
                        }
                    }

                    fn sequence_set_integer_shamt(
                        &mut self,
                        amount: u32,
                    ) -> Result<bool, ::riscv_instruction_types::OperandAccessError> {
                        match self {
                            #(#set_integer_shamt_match_arms),*
                        }
                    }

                    fn sequence_scalar_integer_dependency_class(&self) -> Option<#scalar_integer_dependency_class_ident> {
                        match self {
                            #(#scalar_integer_dependency_match_arms),*
                        }
                    }

                    fn sequence_stack_frame_setup(&self) -> Option<#stack_frame_setup_ident> {
                        match self {
                            #(#stack_frame_match_arms),*
                        }
                    }

                    fn sequence_privileged_return_setup(&self) -> Option<#privileged_return_operation_ident> {
                        match self {
                            #(#privileged_return_match_arms),*
                        }
                    }

                    fn sequence_privileged_wait_setup(&self) -> Option<#privileged_wait_operation_ident> {
                        match self {
                            #(#privileged_wait_match_arms),*
                        }
                    }

                    fn sequence_lr_sc_operation(&self) -> Option<#lr_sc_operation_ident> {
                        match self {
                            #(#lr_sc_match_arms),*
                        }
                    }

                    fn sequence_table_jump_index(&self) -> Option<u16> {
                        match self {
                            #(#table_jump_index_match_arms),*
                        }
                    }

                    fn sequence_touches_floating_point(&self) -> bool {
                        match self {
                            #(#floating_match_arms),*
                        }
                    }

                    fn sequence_floating_point_operand_formats(
                        &self,
                    ) -> &'static [#floating_point_operand_format_hint_ident] {
                        match self {
                            #(#floating_point_operand_formats_match_arms),*
                        }
                    }

                    fn sequence_floating_rounding_mode(&self) -> Option<u8> {
                        match self {
                            #(#floating_rounding_mode_match_arms),*
                        }
                    }

                    fn sequence_vector_instruction_name(&self) -> Option<&'static str> {
                        match self {
                            #(#vector_instruction_match_arms),*
                        }
                    }

                    fn sequence_vector_type_immediate(
                        &self,
                    ) -> Option<::riscv_instruction_types::VectorTypeImmediate> {
                        match self {
                            #(#vector_type_immediate_match_arms),*
                        }
                    }

                    fn sequence_vector_length_immediate(&self) -> Option<u32> {
                        match self {
                            #(#vector_length_immediate_match_arms),*
                        }
                    }

                    fn sequence_vector_masked(&self) -> Option<bool> {
                        match self {
                            #(#vector_masked_match_arms),*
                        }
                    }

                    fn sequence_set_vector_masked(&mut self, masked: bool) -> Option<bool> {
                        match self {
                            #(#set_vector_masked_match_arms),*
                        }
                    }

                    fn sequence_uses_implicit_vector_mask_register(&self) -> bool {
                        match self {
                            #(#implicit_vector_mask_match_arms),*
                        }
                    }
                }
            }
        }
        Data::Union(_) => {
            syn::Error::new_spanned(name, "Random derive macro cannot be used on unions.")
                .to_compile_error()
        }
    }
}

/// Generate the implementation for the `RandomInstructionSequence` trait.
fn generate_random_sequence_impl(
    name: &Ident,
    impl_generics: &syn::ImplGenerics,
    ty_generics: &syn::TypeGenerics,
    where_clause: &Option<&syn::WhereClause>,
) -> TokenStream {
    let random_sequence_trait_ident = quote!(::riscv_instruction_types::RandomInstructionSequence);
    let random_trait_ident = quote!(::riscv_instruction_types::Random);
    let random_config_ident = quote!(::riscv_instruction_types::RandomConfig);
    let random_error_ident = quote!(::riscv_instruction_types::RandomGenerationError);
    let instruction_sequence_ident = quote!(::riscv_instruction_types::InstructionSequence);

    quote! {
        impl #impl_generics #random_sequence_trait_ident for #name #ty_generics #where_clause {
            type Output = Self;

            fn random_sequence_with_rng<R: rand::Rng>(
                rng: &mut R,
                config: &#random_config_ident
            ) -> Result<#instruction_sequence_ident<Self::Output>, #random_error_ident> {
                let main_instruction = <Self as #random_trait_ident>::random_with_rng(rng, config)?;
                Ok(#instruction_sequence_ident::new(main_instruction))
            }
        }
    }
}

