use super::{CodeGenerator, InstructionVariant};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use riscv_instruction_schema::{
    AssemblySyntax, ISABase, ISAExtension, Instruction, Operand, OperandKind, RegisterBank,
};
use std::collections::{HashMap, HashSet};
use syn::Ident;

impl CodeGenerator {
    fn generate_attribute_token(&self, assembly_syntax: &AssemblySyntax) -> TokenStream {
        match assembly_syntax {
            AssemblySyntax::RustCode(code) => {
                let code_str = code.as_str();
                quote! { #[asm_code(#code_str)] }
            }
            AssemblySyntax::Format(format_str) => quote! { #[asm(#format_str)] },
        }
    }

    fn generate_instruction_fields(
        &self,
        instruction: &Instruction,
        isa_base: &ISABase,
    ) -> Vec<TokenStream> {
        instruction
            .operands
            .iter()
            .map(|operand| {
                let operand_name = Ident::new(&operand.name, Span::call_site());
                let operand_runtime_type =
                    self.operand_to_typed_struct(operand, isa_base, instruction);
                let field_type: TokenStream = operand_runtime_type
                    .parse()
                    .expect("Failed to parse operand type string");
                quote! { pub #operand_name: #field_type }
            })
            .collect()
    }

    fn generate_sequence_attribute(&self, instruction: &Instruction) -> Option<TokenStream> {
        let mut args = Vec::new();

        if let Some(memory_base) = instruction.memory_base_operand_name() {
            args.push(quote! { memory_base = #memory_base });
        }
        if let Some(memory_base_fixed) = instruction.memory_base_fixed_register() {
            args.push(quote! { memory_base_fixed = #memory_base_fixed });
        }
        if let Some(csr) = instruction.writable_csr_operand_name() {
            args.push(quote! { csr = #csr });
        }
        if let Some(csr_source) = instruction.csr_source_register_operand_name() {
            args.push(quote! { csr_source = #csr_source });
        }
        if let Some(pc_relative) = instruction.pc_relative_target_operand_name() {
            args.push(quote! { pc_relative = #pc_relative });
        }
        if let Some(pc_relative_fixed) = instruction.pc_relative_target_fixed_register() {
            args.push(quote! { pc_relative_fixed = #pc_relative_fixed });
        }
        if instruction.uses_floating_point_registers() {
            args.push(quote! { touches_floating_point = true });
        }

        if args.is_empty() {
            None
        } else {
            Some(quote! { #[sequence(#(#args),*)] })
        }
    }

    fn numeric_operand_fields(&self, instruction: &Instruction) -> Vec<Ident> {
        instruction
            .operands
            .iter()
            .filter(|operand| operand.supports_numeric_mutation(instruction))
            .map(|operand| Ident::new(&operand.name, Span::call_site()))
            .collect()
    }

    fn generate_numeric_mutation_impl(
        &self,
        struct_ident: &Ident,
        instruction: &Instruction,
    ) -> TokenStream {
        let numeric_fields = self.numeric_operand_fields(instruction);

        if numeric_fields.is_empty() {
            return quote! {
                impl NumericOperandMutation for #struct_ident {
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

        quote! {
            impl NumericOperandMutation for #struct_ident {
                fn mutate_numeric_operands<R: rand::Rng>(
                    &mut self,
                    rng: &mut R,
                    config: &RandomConfig,
                ) -> bool {
                    let mut changed = false;
                    #(changed |= NumericOperandMutation::mutate_numeric_operands(&mut self.#numeric_fields, rng, config);)*
                    changed
                }
            }
        }
    }

    fn generate_memory_access_impl(
        &self,
        struct_ident: &Ident,
        instruction: &Instruction,
    ) -> Option<TokenStream> {
        let memory_access = instruction.memory_access.as_ref()?;
        let none_offset_method = quote! {
            fn offset_operand_value(&self) -> Option<i64> {
                None
            }
        };

        let offset_method = if let Some(offset_operand) = &memory_access.offset_operand {
            let offset_ident = Ident::new(offset_operand, Span::call_site());
            if let Some(operand) = instruction
                .operands
                .iter()
                .find(|operand| operand.name == *offset_operand)
            {
                let value_expr = if operand.uses_inline_boolean_value(instruction) {
                    quote! { self.#offset_ident as i64 }
                } else {
                    quote! { self.#offset_ident.get() as i64 }
                };

                quote! {
                    fn offset_operand_value(&self) -> Option<i64> {
                        Some(#value_expr)
                    }
                }
            } else {
                none_offset_method.clone()
            }
        } else {
            none_offset_method
        };

        Some(quote! {
            impl MemoryAccessInstruction for #struct_ident {
                #offset_method
            }
        })
    }

    fn normalize_rust_code(&self, code: &str) -> String {
        code.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn extract_format_string_from_rust_code(&self, code: &str) -> Option<String> {
        let marker = "format!(\"";
        let start = code.find(marker)? + marker.len();
        let rest = &code[start..];
        let mut escaped = false;

        for (idx, ch) in rest.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }

            match ch {
                '\\' => escaped = true,
                '"' => return Some(rest[..idx].to_string()),
                _ => {}
            }
        }

        None
    }

    fn extract_placeholder_names(&self, pattern: &str) -> HashSet<String> {
        let mut placeholders = HashSet::new();
        let mut rest = pattern;

        while let Some(open) = rest.find('{') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('}') else {
                break;
            };
            let placeholder = after_open[..close].trim();
            if !placeholder.is_empty() && !placeholder.contains(':') {
                placeholders.insert(placeholder.to_string());
            }
            rest = &after_open[close + 1..];
        }

        placeholders
    }

    fn hidden_operand_default_text(
        &self,
        operand: &Operand,
        instruction: &Instruction,
    ) -> Option<String> {
        match &operand.kind {
            OperandKind::Register(spec) => Some(match spec.bank {
                RegisterBank::Integer => "x0".to_string(),
                RegisterBank::FloatingPoint => "f0".to_string(),
                RegisterBank::Vector => "v0".to_string(),
            }),
            OperandKind::Immediate(spec) => Some(
                operand
                    .runtime_immediate_kind(instruction)
                    .and_then(|kind| kind.fixed_value())
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| match spec.kind {
                        _ => "0".to_string(),
                    }),
            ),
            OperandKind::RoundMode => Some("dyn".to_string()),
            OperandKind::FenceMode => Some("iorw".to_string()),
            _ => None,
        }
    }

    fn generate_standard_operand_bindings(
        &self,
        struct_ident: &Ident,
        instruction: &Instruction,
        isa_base: &ISABase,
        pattern: &str,
    ) -> Vec<TokenStream> {
        let placeholders = self.extract_placeholder_names(pattern);
        instruction
            .operands
            .iter()
            .map(|operand| {
                let operand_ident = Ident::new(&operand.name, Span::call_site());
                let operand_type: TokenStream = self
                    .operand_to_typed_struct(operand, isa_base, instruction)
                    .parse()
                    .expect("Failed to parse operand type string");
                let operand_name = operand.name.clone();
                if placeholders.contains(&operand.name) {
                    quote! {
                        let #operand_ident = {
                            let text = captures.remove(#operand_name).ok_or_else(|| {
                                AsmParseError::syntax_mismatch(
                                    stringify!(#struct_ident),
                                    format!("missing operand `{}`", #operand_name),
                                )
                            })?;
                            <#operand_type as ParseAsmOperand>::parse_asm_operand(&text)
                                .map_err(|err| err.with_context(format!("while parsing operand `{}`", #operand_name)))?
                        };
                    }
                } else {
                    let default_text = self.hidden_operand_default_text(operand, instruction)
                        .unwrap_or_else(|| {
                            panic!(
                                "unsupported hidden asm operand `{}` for instruction {}",
                                operand.name, instruction.name
                            )
                        });
                    quote! {
                        let #operand_ident =
                            <#operand_type as ParseAsmOperand>::parse_asm_operand(#default_text)
                                .map_err(|err| err.with_context(format!(
                                    "while synthesizing hidden operand `{}`",
                                    #operand_name,
                                )))?;
                    }
                }
            })
            .collect()
    }

    fn generate_struct_from_str_impl(
        &self,
        struct_ident: &Ident,
        instruction: &Instruction,
        isa_base: &ISABase,
    ) -> TokenStream {
        let field_idents: Vec<_> = instruction
            .operands
            .iter()
            .map(|operand| Ident::new(&operand.name, Span::call_site()))
            .collect();
        let construct = if instruction.operands.is_empty() {
            quote! { Self }
        } else {
            quote! { Self { #(#field_idents),* } }
        };

        let body = match &instruction.assembly_syntax {
            AssemblySyntax::Format(pattern) => {
                let bindings = self.generate_standard_operand_bindings(
                    struct_ident,
                    instruction,
                    isa_base,
                    pattern,
                );
                quote! {
                    let mut captures = parse_asm_pattern(stringify!(#struct_ident), #pattern, s)?;
                    #(#bindings)*
                    Ok(#construct)
                }
            }
            AssemblySyntax::RustCode(code) => {
                let normalized = self.normalize_rust_code(code);
                if normalized.contains("let vm_suffix = if *vm { \"\" } else { \", v0.t\" };") {
                    let format_str = self
                        .extract_format_string_from_rust_code(code)
                        .expect("vm_suffix asm_code should contain format! string");
                    let base_pattern = format_str.replace("{vm_suffix}", "");
                    let bindings: Vec<_> = instruction
                        .operands
                        .iter()
                        .map(|operand| {
                            let operand_ident = Ident::new(&operand.name, Span::call_site());
                            let operand_name = operand.name.clone();
                            if operand.name == "vm" {
                                quote! { let #operand_ident = vm; }
                            } else {
                                let operand_type: TokenStream = self
                                    .operand_to_typed_struct(operand, isa_base, instruction)
                                    .parse()
                                    .expect("Failed to parse operand type string");
                                quote! {
                                    let #operand_ident = {
                                        let text = captures.remove(#operand_name).ok_or_else(|| {
                                            AsmParseError::syntax_mismatch(
                                                stringify!(#struct_ident),
                                                format!("missing operand `{}`", #operand_name),
                                            )
                                        })?;
                                        <#operand_type as ParseAsmOperand>::parse_asm_operand(&text)
                                            .map_err(|err| err.with_context(format!("while parsing operand `{}`", #operand_name)))?
                                    };
                                }
                            }
                        })
                        .collect();
                    quote! {
                        let trimmed = s.trim();
                        let (body, vm) = if let Some(prefix) = trimmed.strip_suffix(", v0.t") {
                            (prefix, false)
                        } else {
                            (trimmed, true)
                        };
                        let mut captures =
                            parse_asm_pattern(stringify!(#struct_ident), #base_pattern, body)?;
                        #(#bindings)*
                        Ok(#construct)
                    }
                } else if normalized
                    .contains("let suffix = if *aq && *rl { \".aqrl\" } else if *aq { \".aq\" } else if *rl { \".rl\" } else { \"\" };")
                {
                    let format_str = self
                        .extract_format_string_from_rust_code(code)
                        .expect("aq/rl asm_code should contain format! string");
                    let base_pattern = format_str.replace("{suffix}", "");
                    let mnemonic = instruction.name.clone();
                    let bindings: Vec<_> = instruction
                        .operands
                        .iter()
                        .map(|operand| {
                            let operand_ident = Ident::new(&operand.name, Span::call_site());
                            let operand_name = operand.name.clone();
                            match operand.name.as_str() {
                                "aq" => quote! { let #operand_ident = aq; },
                                "rl" => quote! { let #operand_ident = rl; },
                                _ => {
                                    let operand_type: TokenStream = self
                                        .operand_to_typed_struct(operand, isa_base, instruction)
                                        .parse()
                                        .expect("Failed to parse operand type string");
                                    quote! {
                                        let #operand_ident = {
                                            let text = captures.remove(#operand_name).ok_or_else(|| {
                                                AsmParseError::syntax_mismatch(
                                                    stringify!(#struct_ident),
                                                    format!("missing operand `{}`", #operand_name),
                                                )
                                            })?;
                                            <#operand_type as ParseAsmOperand>::parse_asm_operand(&text)
                                                .map_err(|err| err.with_context(format!("while parsing operand `{}`", #operand_name)))?
                                        };
                                    }
                                }
                            }
                        })
                        .collect();
                    quote! {
                        let trimmed = s.trim();
                        let (rest, aq, rl) = if let Some(rest) = trimmed.strip_prefix(concat!(#mnemonic, ".aqrl")) {
                            (rest, true, true)
                        } else if let Some(rest) = trimmed.strip_prefix(concat!(#mnemonic, ".aq")) {
                            (rest, true, false)
                        } else if let Some(rest) = trimmed.strip_prefix(concat!(#mnemonic, ".rl")) {
                            (rest, false, true)
                        } else if let Some(rest) = trimmed.strip_prefix(#mnemonic) {
                            (rest, false, false)
                        } else {
                            let actual = asm_first_token(trimmed).unwrap_or(trimmed);
                            return Err(AsmParseError::mnemonic_mismatch(
                                stringify!(#struct_ident),
                                #mnemonic,
                                actual,
                            ));
                        };
                        let normalized = format!("{}{}", #mnemonic, rest);
                        let mut captures = parse_asm_pattern(
                            stringify!(#struct_ident),
                            #base_pattern,
                            &normalized,
                        )?;
                        #(#bindings)*
                        Ok(#construct)
                    }
                } else if normalized.contains("get_saved_reg_list_string()")
                    && normalized.contains("get_stack_adjustment()")
                {
                    let mnemonic = instruction.name.clone();
                    let field_ident = Ident::new(&instruction.operands[0].name, Span::call_site());
                    let field_type: TokenStream = self
                        .operand_to_typed_struct(&instruction.operands[0], isa_base, instruction)
                        .parse()
                        .expect("Failed to parse operand type string");
                    let stack_value = if instruction.name == "cm.push" {
                        quote! {
                            let printed_stack_adj = parse_asm_i64_literal(stack_adj_text)?;
                            printed_stack_adj.checked_neg().ok_or_else(|| {
                                AsmParseError::invalid_operand(
                                    stringify!(#struct_ident),
                                    format!("expected negative stack adjustment in `{}`", s.trim()),
                                )
                            })?
                        }
                    } else {
                        quote! { parse_asm_i64_literal(stack_adj_text)? }
                    };
                    quote! {
                        let trimmed = s.trim();
                        let rest = trimmed
                            .strip_prefix(concat!(#mnemonic, " "))
                            .ok_or_else(|| {
                                let actual = asm_first_token(trimmed).unwrap_or(trimmed);
                                AsmParseError::mnemonic_mismatch(
                                    stringify!(#struct_ident),
                                    #mnemonic,
                                    actual,
                                )
                            })?;
                        let (reg_list_text, stack_adj_text) = rest.rsplit_once(',').ok_or_else(|| {
                            AsmParseError::syntax_mismatch(
                                stringify!(#struct_ident),
                                format!("expected register list and stack adjustment in `{}`", trimmed),
                            )
                        })?;
                        let stack_adj = { #stack_value };
                        let #field_ident = <#field_type>::parse_display_parts(reg_list_text, stack_adj)?;
                        Ok(#construct)
                    }
                } else if instruction.name == "c.lui" {
                    let bindings: Vec<_> = instruction
                        .operands
                        .iter()
                        .map(|operand| {
                            let operand_ident = Ident::new(&operand.name, Span::call_site());
                            let operand_name = operand.name.clone();
                            let operand_type: TokenStream = self
                                .operand_to_typed_struct(operand, isa_base, instruction)
                                .parse()
                                .expect("Failed to parse operand type string");
                            if operand.name == "imm" {
                                quote! {
                                    let #operand_ident = {
                                        let text = captures.remove(#operand_name).ok_or_else(|| {
                                            AsmParseError::syntax_mismatch(
                                                stringify!(#struct_ident),
                                                "missing operand `imm`",
                                            )
                                        })?;
                                        let sign_extended = parse_asm_sign_extended_literal(&text, 20)?;
                                        <#operand_type as ParseAsmOperand>::parse_asm_operand(
                                            &sign_extended.to_string(),
                                        )
                                        .map_err(|err| err.with_context("while parsing operand `imm`"))?
                                    };
                                }
                            } else {
                                quote! {
                                    let #operand_ident = {
                                        let text = captures.remove(#operand_name).ok_or_else(|| {
                                            AsmParseError::syntax_mismatch(
                                                stringify!(#struct_ident),
                                                format!("missing operand `{}`", #operand_name),
                                            )
                                        })?;
                                        <#operand_type as ParseAsmOperand>::parse_asm_operand(&text)
                                            .map_err(|err| err.with_context(format!("while parsing operand `{}`", #operand_name)))?
                                    };
                                }
                            }
                        })
                        .collect();
                    quote! {
                        let mut captures =
                            parse_asm_pattern(stringify!(#struct_ident), "c.lui {xd}, {imm}", s)?;
                        #(#bindings)*
                        Ok(#construct)
                    }
                } else if let Some(format_str) = self.extract_format_string_from_rust_code(code) {
                    let bindings = self.generate_standard_operand_bindings(
                        struct_ident,
                        instruction,
                        isa_base,
                        &format_str,
                    );
                    quote! {
                        let mut captures =
                            parse_asm_pattern(stringify!(#struct_ident), #format_str, s)?;
                        #(#bindings)*
                        Ok(#construct)
                    }
                } else {
                    panic!(
                        "unsupported asm_code parser generation for instruction {}",
                        instruction.name
                    );
                }
            }
        };

        quote! {
            impl FromStr for #struct_ident {
                type Err = AsmParseError;

                fn from_str(s: &str) -> Result<Self, Self::Err> {
                    #body
                }
            }
        }
    }

    fn generate_instruction_struct_definition(
        &self,
        struct_ident: &Ident,
        doc_comment: &str,
        instruction: &Instruction,
        isa_base: &ISABase,
    ) -> TokenStream {
        let attribute_token = self.generate_attribute_token(&instruction.assembly_syntax);
        let sequence_attribute = self.generate_sequence_attribute(instruction);

        if instruction.operands.is_empty() {
            return quote! {
                #[doc = #doc_comment]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                #sequence_attribute
                #attribute_token
                pub struct #struct_ident;
            };
        }

        let fields = self.generate_instruction_fields(instruction, isa_base);
        quote! {
            #[doc = #doc_comment]
            #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
            #sequence_attribute
            #attribute_token
            pub struct #struct_ident {
                #(#fields),*
            }
        }
    }

    /// 生成所有指令结构体
    pub fn generate_instruction_structs(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_structs = TokenStream::new();
        let mut processed_instructions = HashSet::new();

        for (extension, variants) in analysis {
            for variant in variants {
                let inst_name = &variant.instruction.name;

                // 创建结构体名称，包含前缀避免冲突
                let struct_name_base = self.instruction_name_to_variant(inst_name);
                let struct_name = if variant.is_shared {
                    format!(
                        "{}_Shared_{}",
                        self.extension_identifier_fragment(extension),
                        struct_name_base
                    )
                } else {
                    let isa_base = &variant.isa_bases[0];
                    format!(
                        "{}_{}_{}",
                        isa_base,
                        self.extension_identifier_fragment(extension),
                        struct_name_base
                    )
                };

                if processed_instructions.contains(&struct_name) {
                    continue;
                }
                processed_instructions.insert(struct_name.clone());

                let struct_ident = Ident::new(&struct_name, Span::call_site());
                let doc_comment = format!("{} instruction for {} extension", inst_name, extension);
                let isa_base = &variant.isa_bases[0];

                all_structs.extend(self.generate_instruction_struct_definition(
                    &struct_ident,
                    &doc_comment,
                    &variant.instruction,
                    isa_base,
                ));
                all_structs.extend(self.generate_struct_from_str_impl(
                    &struct_ident,
                    &variant.instruction,
                    isa_base,
                ));
                all_structs.extend(
                    self.generate_numeric_mutation_impl(&struct_ident, &variant.instruction),
                );
                if let Some(memory_access_impl) =
                    self.generate_memory_access_impl(&struct_ident, &variant.instruction)
                {
                    all_structs.extend(memory_access_impl);
                }
            }
        }

        all_structs
    }

    /// 生成分离版本的指令结构体
    pub fn generate_separated_instruction_structs(&self) -> TokenStream {
        let mut all_structs = TokenStream::new();
        let mut by_extension_and_isa: HashMap<(ISAExtension, ISABase), Vec<&Instruction>> =
            HashMap::new();

        // 按扩展和ISA基础分组
        for inst in &self.instructions {
            for &isa_base in &inst.isa_bases {
                by_extension_and_isa
                    .entry((inst.extension.clone(), isa_base))
                    .or_default()
                    .push(inst);
            }
        }

        let mut processed_instructions = HashSet::new();

        for ((extension, isa_base), instructions) in by_extension_and_isa {
            for inst in instructions {
                let struct_name = format!(
                    "{}_{}_{}",
                    isa_base,
                    self.extension_identifier_fragment(&extension),
                    self.instruction_name_to_variant(&inst.name)
                );

                if processed_instructions.contains(&struct_name) {
                    continue;
                }
                processed_instructions.insert(struct_name.clone());

                let struct_ident = Ident::new(&struct_name, Span::call_site());
                let doc_comment = format!("{} {} instruction: {}", isa_base, extension, inst.name);
                all_structs.extend(self.generate_instruction_struct_definition(
                    &struct_ident,
                    &doc_comment,
                    inst,
                    &isa_base,
                ));
                all_structs.extend(self.generate_struct_from_str_impl(
                    &struct_ident,
                    inst,
                    &isa_base,
                ));
                all_structs.extend(self.generate_numeric_mutation_impl(&struct_ident, inst));
                if let Some(memory_access_impl) =
                    self.generate_memory_access_impl(&struct_ident, inst)
                {
                    all_structs.extend(memory_access_impl);
                }
            }
        }

        all_structs
    }
}
