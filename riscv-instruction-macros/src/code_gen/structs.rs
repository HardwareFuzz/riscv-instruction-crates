use super::{CodeGenerator, InstructionVariant};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use riscv_instruction_schema::{AssemblySyntax, ISABase, ISAExtension, Instruction};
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
