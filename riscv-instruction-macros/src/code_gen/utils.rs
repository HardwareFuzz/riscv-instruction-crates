use super::{CodeGenerator, InstructionVariant};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use riscv_instruction_parser::types::{ISABase, ISAExtension, Instruction, Operand};
use syn::Ident;

impl CodeGenerator {
    pub(crate) fn is_vector_extension(
        &self,
        extension: &riscv_instruction_parser::types::ISAExtension,
    ) -> bool {
        let extension_name = extension.as_str();
        extension_name == "V"
            || extension_name.starts_with("Zv")
            || extension_name.starts_with("Zve")
    }
    /// 生成导入语句
    pub fn generate_imports(&self) -> TokenStream {
        quote! {
            use std::fmt::{self, Display};
            pub use riscv_instruction_types::*;
            use riscv_instruction_macros::{DeriveValidatedValue, DeriveInstructionDisplay, DeriveRandom};
            use serde::{Deserialize, Serialize};
            use enum_iterator::Sequence;
        }
    }

    pub fn instruction_name_to_variant(&self, name: &str) -> String {
        name.replace('.', "_").replace('-', "_").to_uppercase()
    }

    fn sanitize_identifier_fragment(&self, value: &str) -> String {
        const RUST_KEYWORDS: &[&str] = &[
            "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
            "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
            "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
            "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become",
            "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual",
            "yield", "try",
        ];

        let mut out = String::new();

        for (index, ch) in value.chars().enumerate() {
            let is_valid_start = ch == '_' || ch.is_ascii_alphabetic();
            let is_valid_continue = ch == '_' || ch.is_ascii_alphanumeric();

            if index == 0 {
                if is_valid_start {
                    out.push(ch);
                } else if ch.is_ascii_digit() {
                    out.push('_');
                    out.push(ch);
                } else {
                    out.push_str(&format!("_x{:X}_", ch as u32));
                }
            } else if is_valid_continue {
                out.push(ch);
            } else {
                out.push_str(&format!("_x{:X}_", ch as u32));
            }
        }

        if out.is_empty() {
            out.push('_');
        }

        if RUST_KEYWORDS.contains(&out.as_str()) {
            out.push('_');
        }

        out
    }

    pub fn extension_identifier_fragment(&self, extension: &ISAExtension) -> String {
        self.sanitize_identifier_fragment(extension.as_str())
    }

    pub fn extension_variant_ident(&self, extension: &ISAExtension) -> Ident {
        Ident::new(
            &self.extension_identifier_fragment(extension),
            Span::call_site(),
        )
    }

    pub fn operand_to_typed_struct(
        &self,
        operand: &Operand,
        isa_base: &ISABase,
        instruction: &riscv_instruction_parser::types::Instruction,
    ) -> String {
        let bit_length = operand.bit_lengths.get(isa_base).unwrap_or_else(|| {
            panic!(
                "No bit length defined for operand '{}' in ISA base '{}'",
                operand.name, isa_base
            )
        });
        let restrictions = operand.restrictions.as_ref();

        // 检查是否为内存访问偏移量操作数
        let is_memory_aware = instruction
            .memory_access
            .as_ref()
            .map(|ma| ma.offset_operand.as_ref() == Some(&operand.name))
            .unwrap_or(false);

        // 检查是否为内存访问基址寄存器操作数
        let is_base_address_register = instruction
            .memory_access
            .as_ref()
            .map(|ma| ma.base_register_operand.as_ref() == Some(&operand.name))
            .unwrap_or(false);

        // 必须有 operand_type 字段
        let operand_type = operand
            .operand_type
            .as_ref()
            .unwrap_or_else(|| panic!("No operand_type defined for operand '{}'", operand.name));
        let effective_operand_type =
            if self.is_vector_extension(&instruction.extension) && !is_memory_aware {
                match operand_type {
                    riscv_instruction_parser::types::OperandType::SignedInteger => {
                        &riscv_instruction_parser::types::OperandType::VectorSignedImmediate
                    }
                    riscv_instruction_parser::types::OperandType::UnsignedInteger => {
                        &riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate
                    }
                    _ => operand_type,
                }
            } else {
                operand_type
            };

        match effective_operand_type {
            riscv_instruction_parser::types::OperandType::IntegerRegister => {
                                        // 如果是基址寄存器且无限制，使用特殊的基址寄存器类型
                                        if is_base_address_register && restrictions.is_none() {
                                            return match *bit_length {
                                                5 => "BaseAddressRegister".to_string(),          // 普通指令: x0-x31
                                                3 => "CompressedBaseAddressRegister".to_string(), // 压缩指令: x8-x15
                                                _ => unreachable!("Invalid bit length for base address register: {}", bit_length),
                                            };
                                        }

                                        let base_type =
                                            self.get_register_base_type_from_operand_type(operand_type, *bit_length);

                                        if let Some(restriction) = restrictions {
                                            if !restriction.forbidden_values.is_empty()
                                                || restriction.multiple_of.is_some()
                                                || restriction.min_max.is_some()
                                                || restriction.odd_only.unwrap_or(false) {
                                                return self.generate_restricted_register_type_name(
                                                    base_type,
                                                    &operand.name,
                                                    restriction,
                                                );
                                            }
                                        }
                                        base_type.to_string()
                                    }
            riscv_instruction_parser::types::OperandType::FloatingPointRegister => {
                                        let base_type =
                                            self.get_register_base_type_from_operand_type(operand_type, *bit_length);

                                        if let Some(restriction) = restrictions {
                                            if !restriction.forbidden_values.is_empty()
                                                || restriction.multiple_of.is_some()
                                                || restriction.min_max.is_some()
                                                || restriction.odd_only.unwrap_or(false) {
                                                return self.generate_restricted_register_type_name(
                                                    base_type,
                                                    &operand.name,
                                                    restriction,
                                                );
                                            }
                                        }
                                        base_type.to_string()
                                    }
            riscv_instruction_parser::types::OperandType::VectorRegister => {
                                        if let Some(restriction) = restrictions {
                                            if !restriction.forbidden_values.is_empty()
                                                || restriction.multiple_of.is_some()
                                                || restriction.min_max.is_some()
                                                || restriction.odd_only.unwrap_or(false) {
                                                return self.generate_restricted_register_type_name(
                                                    "VectorRegister",
                                                    &operand.name,
                                                    restriction,
                                                );
                                            }
                                        }
                                        "VectorRegister".to_string()
                                    }
            riscv_instruction_parser::types::OperandType::CSRAddress => {
                self.map_csr_operand_type(instruction, operand)
            }
            riscv_instruction_parser::types::OperandType::RoundMode => "RoundingMode".to_string(),
            riscv_instruction_parser::types::OperandType::FenceMode => "FenceMode".to_string(),
            riscv_instruction_parser::types::OperandType::SignedInteger => {
                                        if let Some(restriction) = restrictions {
                                            if restriction.min_max.is_some()
                                                || restriction.multiple_of.is_some()
                                                || !restriction.forbidden_values.is_empty()
                                                || restriction.odd_only.unwrap_or(false)
                                            {
                                                return format!("{}< {} >", 
                                                    self.generate_restricted_immediate_type_name(
                                                        operand_type,
                                                        &operand.name,
                                                        *bit_length,
                                                        restriction,
                                                    ),
                                                    is_memory_aware
                                                );
                                            }
                                        }
                                        format!("Immediate<{}, {}>", bit_length, is_memory_aware)
                                    }
            riscv_instruction_parser::types::OperandType::UnsignedInteger => {
                                        // 特殊处理1位布尔类型
                                        if *bit_length == 1 {
                                            return "bool".to_string();
                                        }

                                        if let Some(restriction) = restrictions {
                                            if restriction.min_max.is_some()
                                                || restriction.multiple_of.is_some()
                                                || !restriction.forbidden_values.is_empty()
                                                || restriction.odd_only.unwrap_or(false)
                                            {
                                                return format!("{}< {} >", 
                                                    self.generate_restricted_immediate_type_name(
                                                        operand_type,
                                                        &operand.name,
                                                        *bit_length,
                                                        restriction,
                                                    ),
                                                    is_memory_aware
                                                );
                                            }
                                        }

                                        format!("UImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::ShiftAmount => {
                                        if let Some(restriction) = restrictions {
                                            if restriction.min_max.is_some()
                                                || restriction.multiple_of.is_some()
                                                || !restriction.forbidden_values.is_empty()
                                                || restriction.odd_only.unwrap_or(false)
                                            {
                                                return format!(
                                                    "{}< {} >",
                                                    self.generate_restricted_immediate_type_name(
                                                        operand_type,
                                                        &operand.name,
                                                        *bit_length,
                                                        restriction,
                                                    ),
                                                    is_memory_aware
                                                );
                                            }
                                        }
                                        format!("ShiftAmount<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::CompressedSignedImmediate => {
                                        if let Some(restriction) = restrictions {
                                            if restriction.min_max.is_some()
                                                || restriction.multiple_of.is_some()
                                                || !restriction.forbidden_values.is_empty()
                                                || restriction.odd_only.unwrap_or(false)
                                            {
                                                return format!(
                                                    "{}< {} >",
                                                    self.generate_restricted_immediate_type_name(
                                                        operand_type,
                                                        &operand.name,
                                                        *bit_length,
                                                        restriction,
                                                    ),
                                                    is_memory_aware
                                                );
                                            }
                                        }
                                        format!("CompressedImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate => {
                                        if let Some(restriction) = restrictions {
                                            if restriction.min_max.is_some()
                                                || restriction.multiple_of.is_some()
                                                || !restriction.forbidden_values.is_empty()
                                                || restriction.odd_only.unwrap_or(false)
                                            {
                                                return format!(
                                                    "{}< {} >",
                                                    self.generate_restricted_immediate_type_name(
                                                        operand_type,
                                                        &operand.name,
                                                        *bit_length,
                                                        restriction,
                                                    ),
                                                    is_memory_aware
                                                );
                                            }
                                        }
                                        format!("CompressedUImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::LinearBranchImmediate => {
                if let Some(restriction) = restrictions {
                    if restriction.min_max.is_some()
                        || restriction.multiple_of.is_some()
                        || !restriction.forbidden_values.is_empty()
                        || restriction.odd_only.unwrap_or(false)
                    {
                        return format!(
                            "{}< {} >",
                            self.generate_restricted_immediate_type_name(
                                operand_type,
                                &operand.name,
                                *bit_length,
                                restriction,
                            ),
                            is_memory_aware
                        );
                    }
                }
                format!("LinearBranchImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate => {
                if let Some(restriction) = restrictions {
                    if restriction.min_max.is_some()
                        || restriction.multiple_of.is_some()
                        || !restriction.forbidden_values.is_empty()
                        || restriction.odd_only.unwrap_or(false)
                    {
                        return format!(
                            "{}< {} >",
                            self.generate_restricted_immediate_type_name(
                                operand_type,
                                &operand.name,
                                *bit_length,
                                restriction,
                            ),
                            is_memory_aware
                        );
                    }
                }
                format!(
                    "LinearCompressedBranchImmediate<{}, {}>",
                    bit_length, is_memory_aware
                )
            }
            riscv_instruction_parser::types::OperandType::LinearJalrImmediate => {
                if let Some(restriction) = restrictions {
                    if restriction.min_max.is_some()
                        || restriction.multiple_of.is_some()
                        || !restriction.forbidden_values.is_empty()
                        || restriction.odd_only.unwrap_or(false)
                    {
                        return format!(
                            "{}< {} >",
                            self.generate_restricted_immediate_type_name(
                                operand_type,
                                &operand.name,
                                *bit_length,
                                restriction,
                            ),
                            is_memory_aware
                        );
                    }
                }
                format!("LinearJalrImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::VectorSignedImmediate => {
                if let Some(restriction) = restrictions {
                    if restriction.min_max.is_some()
                        || restriction.multiple_of.is_some()
                        || !restriction.forbidden_values.is_empty()
                        || restriction.odd_only.unwrap_or(false)
                    {
                        return format!(
                            "{}< {} >",
                            self.generate_restricted_immediate_type_name(
                                effective_operand_type,
                                &operand.name,
                                *bit_length,
                                restriction,
                            ),
                            is_memory_aware
                        );
                    }
                }
                format!("VectorImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => {
                if *bit_length == 1 {
                    return "bool".to_string();
                }
                if let Some(restriction) = restrictions {
                    if restriction.min_max.is_some()
                        || restriction.multiple_of.is_some()
                        || !restriction.forbidden_values.is_empty()
                        || restriction.odd_only.unwrap_or(false)
                    {
                        return format!(
                            "{}< {} >",
                            self.generate_restricted_immediate_type_name(
                                effective_operand_type,
                                &operand.name,
                                *bit_length,
                                restriction,
                            ),
                            is_memory_aware
                        );
                    }
                }
                format!("VectorUImmediate<{}, {}>", bit_length, is_memory_aware)
            }
            riscv_instruction_parser::types::OperandType::FloatImmediate16 => {
                "FloatImmediate16".to_string()
            }
            riscv_instruction_parser::types::OperandType::FloatImmediate32 => {
                "FloatImmediate32".to_string()
            }
            riscv_instruction_parser::types::OperandType::FloatImmediate64 => {
                "FloatImmediate64".to_string()
            }
            riscv_instruction_parser::types::OperandType::FloatImmediate128 => {
                "FloatImmediate128".to_string()
            }
            riscv_instruction_parser::types::OperandType::FliConstant => "FliConstant".to_string(),
            riscv_instruction_parser::types::OperandType::SavedRegListWithStackAdj => {
                        match isa_base {
                            ISABase::RV32 => "SavedRegListWithStackAdjRv32".to_string(),
                            ISABase::RV64 => "SavedRegListWithStackAdjRv64".to_string(),
                            // ISABase::RV128 => "SavedRegListWithStackAdjRv128".to_string(), // Placeholder for future RV128 support
                        }
                    }
            riscv_instruction_parser::types::OperandType::SavedIntegerRegister => {
                        match *bit_length {
                            3 => "CompressedSavedIntegerRegister".to_string(),
                            5 => "SavedIntegerRegister".to_string(),
                            _ => unreachable!("Invalid bit length for saved integer register: {}", bit_length),
                        }
                    }
            riscv_instruction_parser::types::OperandType::NotEqualCompressedSavedIntegerRegisterPair => "NotEqualCompressedSavedIntegerRegisterPair".to_string(),
        }
    }

    /// 获取变体所属的扩展
    pub fn get_extension_for_variant(&self, variant: &InstructionVariant) -> String {
        self.extension_identifier_fragment(&variant.instruction.extension)
    }

    /// 构建枚举变体
    pub fn build_variants(
        &self,
        variants: &[&InstructionVariant],
        isa_base_override: Option<&ISABase>,
    ) -> Vec<TokenStream> {
        variants
            .iter()
            .map(|variant| {
                let variant_name = Ident::new(
                    &self.instruction_name_to_variant(&variant.instruction.name),
                    Span::call_site(),
                );

                // 创建结构体名称，包含前缀避免冲突
                let struct_name = if variant.is_shared {
                    format!(
                        "{}_Shared_{}",
                        self.get_extension_for_variant(variant),
                        self.instruction_name_to_variant(&variant.instruction.name)
                    )
                } else {
                    let isa_base = isa_base_override.unwrap_or_else(|| &variant.isa_bases[0]);
                    format!(
                        "{}_{}_{}",
                        isa_base,
                        self.get_extension_for_variant(variant),
                        self.instruction_name_to_variant(&variant.instruction.name)
                    )
                };

                let struct_ident = Ident::new(&struct_name, Span::call_site());

                quote! {
                    #variant_name(#struct_ident)
                }
            })
            .collect()
    }

    fn map_csr_operand_type(&self, instruction: &Instruction, operand: &Operand) -> String {
        if operand.name.to_ascii_lowercase() != "csr" {
            return "CSRAddress".to_string();
        }

        match instruction.name.as_str() {
            "csrrw" | "csrrs" | "csrrc" | "csrrwi" | "csrrsi" | "csrrci" => {
                "WritableCsr".to_string()
            }
            _ => "ReadableCsr".to_string(),
        }
    }

    pub fn generate_instruction_enum_offset_impl(
        &self,
        enum_name: &Ident,
        variants: &[&InstructionVariant],
    ) -> TokenStream {
        if variants.is_empty() {
            return quote! {
                impl MemoryAccessInstruction for #enum_name {
                    fn offset_operand_value(&self) -> Option<i64> {
                        None
                    }
                }
            };
        }

        let match_arms = variants
            .iter()
            .map(|variant| {
                let variant_ident = Ident::new(
                    &self.instruction_name_to_variant(&variant.instruction.name),
                    Span::call_site(),
                );

                if variant.instruction.memory_access.is_some() {
                    quote! {
                        Self::#variant_ident(inner) => MemoryAccessInstruction::offset_operand_value(inner)
                    }
                } else {
                    quote! {
                        Self::#variant_ident(_) => None
                    }
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl MemoryAccessInstruction for #enum_name {
                fn offset_operand_value(&self) -> Option<i64> {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }

    pub fn generate_instruction_enum_numeric_mutation_impl(
        &self,
        enum_name: &Ident,
        variants: &[&InstructionVariant],
    ) -> TokenStream {
        if variants.is_empty() {
            return quote! {
                impl NumericOperandMutation for #enum_name {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> bool {
                        false
                    }
                }
            };
        }

        let match_arms = variants
            .iter()
            .map(|variant| {
                let variant_ident = Ident::new(
                    &self.instruction_name_to_variant(&variant.instruction.name),
                    Span::call_site(),
                );
                quote! {
                    Self::#variant_ident(inner) => {
                        NumericOperandMutation::mutate_numeric_operands(inner, rng, config)
                    }
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl NumericOperandMutation for #enum_name {
                fn mutate_numeric_operands<R: rand::Rng>(
                    &mut self,
                    rng: &mut R,
                    config: &RandomConfig,
                ) -> bool {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }

    pub fn generate_wrapper_enum_offset_impl(
        &self,
        enum_name: &Ident,
        variant_idents: &[Ident],
    ) -> TokenStream {
        if variant_idents.is_empty() {
            return quote! {
                impl MemoryAccessInstruction for #enum_name {
                    fn offset_operand_value(&self) -> Option<i64> {
                        None
                    }
                }
            };
        }

        let match_arms = variant_idents
            .iter()
            .map(|variant_ident| {
                quote! {
                    Self::#variant_ident(inner) => MemoryAccessInstruction::offset_operand_value(inner)
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl MemoryAccessInstruction for #enum_name {
                fn offset_operand_value(&self) -> Option<i64> {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }

    pub fn generate_wrapper_enum_numeric_mutation_impl(
        &self,
        enum_name: &Ident,
        variant_idents: &[Ident],
    ) -> TokenStream {
        if variant_idents.is_empty() {
            return quote! {
                impl NumericOperandMutation for #enum_name {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> bool {
                        false
                    }
                }
            };
        }

        let match_arms = variant_idents
            .iter()
            .map(|variant_ident| {
                quote! {
                    Self::#variant_ident(inner) => {
                        NumericOperandMutation::mutate_numeric_operands(inner, rng, config)
                    }
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl NumericOperandMutation for #enum_name {
                fn mutate_numeric_operands<R: rand::Rng>(
                    &mut self,
                    rng: &mut R,
                    config: &RandomConfig,
                ) -> bool {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }

    pub fn generate_separated_instruction_enum_offset_impl(
        &self,
        enum_name: &Ident,
        instructions: &[&Instruction],
    ) -> TokenStream {
        if instructions.is_empty() {
            return quote! {
                impl MemoryAccessInstruction for #enum_name {
                    fn offset_operand_value(&self) -> Option<i64> {
                        None
                    }
                }
            };
        }

        let match_arms = instructions
            .iter()
            .map(|inst| {
                let variant_ident = Ident::new(
                    &self.instruction_name_to_variant(&inst.name),
                    Span::call_site(),
                );

                if inst.memory_access.is_some() {
                    quote! {
                        Self::#variant_ident(inner) => MemoryAccessInstruction::offset_operand_value(inner)
                    }
                } else {
                    quote! {
                        Self::#variant_ident(_) => None
                    }
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl MemoryAccessInstruction for #enum_name {
                fn offset_operand_value(&self) -> Option<i64> {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }

    pub fn generate_separated_instruction_enum_numeric_mutation_impl(
        &self,
        enum_name: &Ident,
        instructions: &[&Instruction],
    ) -> TokenStream {
        if instructions.is_empty() {
            return quote! {
                impl NumericOperandMutation for #enum_name {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> bool {
                        false
                    }
                }
            };
        }

        let match_arms = instructions
            .iter()
            .map(|inst| {
                let variant_ident = Ident::new(
                    &self.instruction_name_to_variant(&inst.name),
                    Span::call_site(),
                );
                quote! {
                    Self::#variant_ident(inner) => {
                        NumericOperandMutation::mutate_numeric_operands(inner, rng, config)
                    }
                }
            })
            .collect::<Vec<_>>();

        quote! {
            impl NumericOperandMutation for #enum_name {
                fn mutate_numeric_operands<R: rand::Rng>(
                    &mut self,
                    rng: &mut R,
                    config: &RandomConfig,
                ) -> bool {
                    match self {
                        #(#match_arms),*
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CodeGenerator;
    use riscv_instruction_parser::types::{AssemblySyntax, ISABase, ISAExtension, Instruction};

    #[test]
    fn sanitize_identifier_fragment_handles_problematic_extensions() {
        let generator = CodeGenerator::new(vec![]);

        assert_eq!(
            generator.extension_identifier_fragment(&ISAExtension::new("32-bit-ext")),
            "_32_x2D_bit_x2D_ext"
        );
        assert_eq!(
            generator.extension_identifier_fragment(&ISAExtension::new("type")),
            "type_"
        );
        assert_eq!(
            generator.extension_identifier_fragment(&ISAExtension::new("v.ext+foo")),
            "v_x2E_ext_x2B_foo"
        );
    }

    #[test]
    fn separated_generation_sanitizes_identifiers_but_keeps_raw_extension_names() {
        let generator = CodeGenerator::new(vec![Instruction {
            name: "foo.bar".to_string(),
            extension: ISAExtension::new("32-bit-ext"),
            isa_bases: vec![ISABase::RV32],
            operands: vec![],
            assembly_syntax: AssemblySyntax::Format("foo.bar".to_string()),
            memory_access: None,
        }]);

        let generated = generator.generate_separated_instruction_enum().to_string();
        let normalized: String = generated.split_whitespace().collect();

        assert!(
            normalized.contains(
                "pubenumRV32Extensions{#[serde(rename=\"32-bit-ext\")]_32_x2D_bit_x2D_ext"
            )
        );
        assert!(normalized.contains("pubenumRV32_32_x2D_bit_x2D_extInstructions"));
        assert!(normalized.contains("pubstructRV32__32_x2D_bit_x2D_ext_FOO_BAR;"));
        assert!(normalized.contains("Self::_32_x2D_bit_x2D_ext=>\"32-bit-ext\""));
    }
}
