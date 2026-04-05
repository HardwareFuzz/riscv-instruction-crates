use super::{CodeGenerator, InstructionVariant};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use riscv_instruction_schema::{ISABase, ISAExtension, Instruction};
use std::collections::{BTreeSet, HashMap, HashSet};
use syn::Ident;

impl CodeGenerator {
    fn required_extensions_for_variants(
        &self,
        variants: &[InstructionVariant],
        isa_base: ISABase,
    ) -> Vec<String> {
        let mut required = BTreeSet::new();

        for variant in variants
            .iter()
            .filter(|variant| variant.isa_bases.contains(&isa_base))
        {
            required.extend(
                variant
                    .instruction
                    .required_extensions_for(isa_base)
                    .iter()
                    .map(ToString::to_string),
            );
        }

        required.into_iter().collect()
    }

    fn required_extensions_for_instruction_set(
        &self,
        instructions: &[&Instruction],
        isa_base: ISABase,
    ) -> Vec<String> {
        let mut required = BTreeSet::new();

        for instruction in instructions {
            required.extend(
                instruction
                    .required_extensions_for(isa_base)
                    .iter()
                    .map(ToString::to_string),
            );
        }

        required.into_iter().collect()
    }

    pub fn generate_instruction_enums(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();

        // 首先生成所有指令结构体
        let instruction_structs = self.generate_instruction_structs(analysis);
        all_enums.extend(instruction_structs);

        let shared_enums = self.generate_shared_instructions_enum(analysis);
        all_enums.extend(shared_enums);

        let specific_enums = self.generate_isa_specific_instructions_enum(analysis);
        all_enums.extend(specific_enums);

        let main_enums = self.generate_extension_main_enum(analysis);
        all_enums.extend(main_enums);

        all_enums
    }

    /// 生成共享指令枚举
    pub fn generate_shared_instructions_enum(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();
        for (extension, variants) in analysis {
            let shared_variants: Vec<_> = variants.iter().filter(|v| v.is_shared).collect();
            if shared_variants.is_empty() {
                continue;
            }

            let enum_name = Ident::new(
                &format!(
                    "{}SharedInstructions",
                    self.extension_identifier_fragment(extension)
                ),
                Span::call_site(),
            );
            let doc_comment = format!("Shared instructions for {} extension", extension);

            let variant_tokens = self.build_variants(&shared_variants, None);

            all_enums.extend(quote! {
                #[doc = #doc_comment]
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                #[rustfmt::skip]
                pub enum #enum_name {
                    #(#variant_tokens),*
                }
            });

            let offset_impl =
                self.generate_instruction_enum_offset_impl(&enum_name, &shared_variants);
            let numeric_impl =
                self.generate_instruction_enum_numeric_mutation_impl(&enum_name, &shared_variants);
            all_enums.extend(offset_impl);
            all_enums.extend(numeric_impl);
        }
        all_enums
    }

    /// 生成 ISA 特定指令枚举
    pub fn generate_isa_specific_instructions_enum(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();
        for isa_base in &[ISABase::RV32, ISABase::RV64] {
            for (extension, variants) in analysis {
                let isa_specific_variants: Vec<_> = variants
                    .iter()
                    .filter(|v| !v.is_shared && v.isa_bases.contains(isa_base))
                    .collect();

                if isa_specific_variants.is_empty() {
                    continue;
                }

                let enum_name = Ident::new(
                    &format!(
                        "{}{}SpecificInstructions",
                        isa_base,
                        self.extension_identifier_fragment(extension)
                    ),
                    Span::call_site(),
                );
                let doc_comment = format!(
                    "{} specific instructions for {} extension",
                    isa_base, extension
                );

                let variant_tokens = self.build_variants(&isa_specific_variants, Some(isa_base));

                all_enums.extend(quote! {
                    #[doc = #doc_comment]
                    #[allow(non_camel_case_types)]
                    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                    #[rustfmt::skip]
                    pub enum #enum_name {
                        #(#variant_tokens),*
                    }
                });

                let offset_impl =
                    self.generate_instruction_enum_offset_impl(&enum_name, &isa_specific_variants);
                let numeric_impl = self.generate_instruction_enum_numeric_mutation_impl(
                    &enum_name,
                    &isa_specific_variants,
                );
                all_enums.extend(offset_impl);
                all_enums.extend(numeric_impl);
            }
        }
        all_enums
    }

    /// 生成扩展主枚举
    pub fn generate_extension_main_enum(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut main_enums = TokenStream::new();

        // 生成共享指令枚举
        let mut shared_variants = Vec::new();
        let mut shared_variant_idents = Vec::new();
        for (ext, vars) in analysis {
            if vars.iter().any(|v| v.is_shared) {
                let ext_ident = self.extension_variant_ident(ext);
                let enum_name = Ident::new(
                    &format!(
                        "{}SharedInstructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );
                shared_variant_idents.push(ext_ident.clone());
                shared_variants.push(quote! { #ext_ident(#enum_name) });
            }
        }

        if !shared_variants.is_empty() {
            let shared_enum_name = Ident::new("SharedInstruction", Span::call_site());
            let shared_doc = "Instructions shared across all ISA bases, grouped by extension.";
            main_enums.extend(quote! {
                #[doc = #shared_doc]
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #shared_enum_name {
                    #(#shared_variants),*
                }
            });

            let offset_impl =
                self.generate_wrapper_enum_offset_impl(&shared_enum_name, &shared_variant_idents);
            let numeric_impl = self.generate_wrapper_enum_numeric_mutation_impl(
                &shared_enum_name,
                &shared_variant_idents,
            );
            main_enums.extend(offset_impl);
            main_enums.extend(numeric_impl);
        }

        // 生成 ISA 特定枚举
        for isa_base in &[ISABase::RV32, ISABase::RV64] {
            let isa_base_str = isa_base.to_string();
            let specific_enum_name = Ident::new(
                &format!("{}SpecificInstruction", isa_base),
                Span::call_site(),
            );
            let doc_comment = format!(
                "{} specific instructions, grouped by extension.",
                isa_base_str
            );

            let mut extension_variants = Vec::new();
            let mut extension_variant_idents = Vec::new();
            for (ext, vars) in analysis {
                if vars
                    .iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(isa_base))
                {
                    let ext_ident = self.extension_variant_ident(ext);
                    let enum_name = Ident::new(
                        &format!(
                            "{}{}SpecificInstructions",
                            isa_base,
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    extension_variant_idents.push(ext_ident.clone());
                    extension_variants.push(quote! { #ext_ident(#enum_name) });
                }
            }

            if !extension_variants.is_empty() {
                main_enums.extend(quote! {
                    #[doc = #doc_comment]
                    #[allow(non_camel_case_types)]
                    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                    pub enum #specific_enum_name {
                        #(#extension_variants),*
                    }
                });

                let offset_impl = self.generate_wrapper_enum_offset_impl(
                    &specific_enum_name,
                    &extension_variant_idents,
                );
                let numeric_impl = self.generate_wrapper_enum_numeric_mutation_impl(
                    &specific_enum_name,
                    &extension_variant_idents,
                );
                main_enums.extend(offset_impl);
                main_enums.extend(numeric_impl);
            }
        }

        // 生成特定指令枚举
        let mut specific_variants = Vec::new();
        let mut specific_variant_idents = Vec::new();
        for isa_base in [ISABase::RV32, ISABase::RV64].iter() {
            let has_specific = analysis.values().any(|vars| {
                vars.iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(isa_base))
            });
            if has_specific {
                let isa_base_ident = Ident::new(&isa_base.to_string(), Span::call_site());
                let enum_name = Ident::new(
                    &format!("{}SpecificInstruction", isa_base),
                    Span::call_site(),
                );
                specific_variant_idents.push(isa_base_ident.clone());
                specific_variants.push(quote! { #isa_base_ident(#enum_name) });
            }
        }

        if !specific_variants.is_empty() {
            let specific_enum_name = Ident::new("SpecificInstruction", Span::call_site());
            let specific_doc = "ISA base specific instructions.";
            main_enums.extend(quote! {
                #[doc = #specific_doc]
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #specific_enum_name {
                    #(#specific_variants),*
                }
            });

            let offset_impl = self
                .generate_wrapper_enum_offset_impl(&specific_enum_name, &specific_variant_idents);
            let numeric_impl = self.generate_wrapper_enum_numeric_mutation_impl(
                &specific_enum_name,
                &specific_variant_idents,
            );
            main_enums.extend(offset_impl);
            main_enums.extend(numeric_impl);
        }

        main_enums
    }

    /// 生成主指令枚举
    pub fn generate_main_enum(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut variant_tokens = Vec::new();
        let mut variant_idents = Vec::new();

        // 检查是否有共享指令
        if analysis
            .values()
            .any(|vars| vars.iter().any(|v| v.is_shared))
        {
            variant_tokens.push(quote! {
                #[doc = "Instructions shared across ISA bases"]
                Shared(SharedInstruction)
            });
            variant_idents.push(Ident::new("Shared", Span::call_site()));
        }

        // 检查是否有特定指令
        if analysis
            .values()
            .any(|vars| vars.iter().any(|v| !v.is_shared))
        {
            variant_tokens.push(quote! {
                #[doc = "ISA base specific instructions"]
                Specific(SpecificInstruction)
            });
            variant_idents.push(Ident::new("Specific", Span::call_site()));
        }

        let enum_name = Ident::new("RiscvInstruction", Span::call_site());
        let enum_tokens = if !variant_tokens.is_empty() {
            quote! {
                /// Main RISC-V instruction enum.
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #enum_name {
                    #(#variant_tokens),*
                }
            }
        } else {
            quote! {
                /// Main RISC-V instruction enum.
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #enum_name {}
            }
        };

        let offset_impl = self.generate_wrapper_enum_offset_impl(&enum_name, &variant_idents);
        let numeric_impl =
            self.generate_wrapper_enum_numeric_mutation_impl(&enum_name, &variant_idents);

        quote! {
            #enum_tokens
            #offset_impl
            #numeric_impl
        }
    }

    /// 生成完全分离的指令枚举（按扩展和ISA基础完全分开）
    pub fn generate_separated_enums(&self) -> TokenStream {
        let mut all_enums = TokenStream::new();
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

        // 为每个组合生成枚举
        for ((extension, isa_base), instructions) in by_extension_and_isa {
            let enum_name = Ident::new(
                &format!(
                    "{}{}Instructions",
                    isa_base,
                    self.extension_identifier_fragment(&extension)
                ),
                Span::call_site(),
            );
            let doc_comment = format!("{} {} instructions", isa_base, extension);

            let variants = instructions
                .iter()
                .map(|&inst| {
                    let variant_name = Ident::new(
                        &self.instruction_name_to_variant(&inst.name),
                        Span::call_site(),
                    );

                    let struct_name = format!(
                        "{}_{}_{}",
                        isa_base,
                        self.extension_identifier_fragment(&extension),
                        self.instruction_name_to_variant(&inst.name)
                    );
                    let struct_ident = Ident::new(&struct_name, Span::call_site());

                    quote! {
                        #variant_name(#struct_ident)
                    }
                })
                .collect::<Vec<_>>();

            all_enums.extend(quote! {
                #[doc = #doc_comment]
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                #[rustfmt::skip]
                pub enum #enum_name {
                    #(#variants),*
                }
            });

            let offset_impl =
                self.generate_separated_instruction_enum_offset_impl(&enum_name, &instructions);
            let numeric_impl = self.generate_separated_instruction_enum_numeric_mutation_impl(
                &enum_name,
                &instructions,
            );
            all_enums.extend(offset_impl);
            all_enums.extend(numeric_impl);
        }

        all_enums
    }

    /// 生成分离版本的主枚举
    pub fn generate_separated_main_enum(&self) -> TokenStream {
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

        // 按ISA基础分组生成枚举
        let mut isa_enums = Vec::new();
        for isa_base in &[ISABase::RV32, ISABase::RV64] {
            let mut extensions_for_isa: Vec<_> = by_extension_and_isa
                .keys()
                .filter(|(_, base)| base == isa_base)
                .map(|(ext, _)| ext.clone())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            extensions_for_isa.sort();

            if !extensions_for_isa.is_empty() {
                let isa_enum_name =
                    Ident::new(&format!("{}Instruction", isa_base), Span::call_site());
                let isa_doc = format!("{} instructions grouped by extension", isa_base);

                let mut extension_variants = Vec::new();
                let mut extension_variant_idents = Vec::new();
                for ext in &extensions_for_isa {
                    let ext_ident = self.extension_variant_ident(ext);
                    let enum_name = Ident::new(
                        &format!(
                            "{}{}Instructions",
                            isa_base,
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    extension_variant_idents.push(ext_ident.clone());
                    extension_variants.push(quote! { #ext_ident(#enum_name) });
                }

                isa_enums.push(quote! {
                    #[doc = #isa_doc]
                    #[allow(non_camel_case_types)]
                    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                    pub enum #isa_enum_name {
                        #(#extension_variants),*
                    }
                });

                let offset_impl = self
                    .generate_wrapper_enum_offset_impl(&isa_enum_name, &extension_variant_idents);
                let numeric_impl = self.generate_wrapper_enum_numeric_mutation_impl(
                    &isa_enum_name,
                    &extension_variant_idents,
                );
                isa_enums.push(offset_impl);
                isa_enums.push(numeric_impl);
            }
        }

        // 生成最终的主枚举
        let mut main_variants = Vec::new();
        let mut main_variant_idents = Vec::new();
        for isa_base in &[ISABase::RV32, ISABase::RV64] {
            let has_instructions = by_extension_and_isa
                .keys()
                .any(|(_, base)| *base == *isa_base);
            if has_instructions {
                let isa_ident = Ident::new(&isa_base.to_string(), Span::call_site());
                let enum_name = Ident::new(&format!("{}Instruction", isa_base), Span::call_site());
                main_variant_idents.push(isa_ident.clone());
                main_variants.push(quote! { #isa_ident(#enum_name) });
            }
        }

        let mut result = TokenStream::new();
        result.extend(isa_enums.into_iter());

        let main_enum_name = Ident::new("RiscvInstruction", Span::call_site());
        if !main_variants.is_empty() {
            result.extend(quote! {
                /// Main RISC-V instruction enum, separated by ISA base.
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #main_enum_name {
                    #(#main_variants),*
                }
            });
        } else {
            result.extend(quote! {
                /// Main RISC-V instruction enum.
                #[allow(non_camel_case_types)]
                #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, DeriveInstructionDisplay, DeriveRandom)]
                pub enum #main_enum_name {}
            });
        }

        let offset_impl =
            self.generate_wrapper_enum_offset_impl(&main_enum_name, &main_variant_idents);
        let numeric_impl =
            self.generate_wrapper_enum_numeric_mutation_impl(&main_enum_name, &main_variant_idents);
        result.extend(offset_impl);
        result.extend(numeric_impl);

        result
    }

    /// 生成扩展枚举和对应的随机生成方法
    pub fn generate_extension_enums_with_random(&self) -> TokenStream {
        let analysis = self.analyze_instruction_sharing(&self.instructions);

        let extension_enums = self.generate_extension_enums(&analysis);
        let extension_impls = self.generate_extension_random_impls(&analysis);

        quote! {
            #extension_enums
            #extension_impls
        }
    }

    /// 生成扩展枚举定义
    fn generate_extension_enums(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();

        // 收集所有扩展并按ISA基础分组
        let mut rv32_extensions = HashSet::new();
        let mut rv64_extensions = HashSet::new();

        for (extension, variants) in analysis {
            for variant in variants {
                for &isa_base in &variant.isa_bases {
                    match isa_base {
                        ISABase::RV32 => {
                            rv32_extensions.insert(extension.clone());
                        }
                        ISABase::RV64 => {
                            rv64_extensions.insert(extension.clone());
                        }
                    }
                }
            }
        }

        // 生成 RV32Extensions 枚举
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions.into_iter().collect::<Vec<_>>();
            rv32_variants.sort();

            let rv32_enum_variants = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! {
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv32_display_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv32_required_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let required = self.required_extensions_for_variants(
                    analysis.get(ext).expect("extension analysis exists"),
                    ISABase::RV32,
                );
                quote! { Self::#ident => &[#(#required),*] }
            });

            all_enums.extend(quote! {
                /// Available extensions for RV32 ISA base
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Sequence)]
                #[allow(non_camel_case_types)]
                pub enum RV32Extensions {
                    #(#rv32_enum_variants),*
                }

                impl std::fmt::Display for RV32Extensions {
                    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        let extension_name = match self {
                            #(#rv32_display_arms),*
                        };
                        write!(f, "{}", extension_name)
                    }
                }

                impl crate::march_util::MarchExtension for RV32Extensions {
                    fn required_extension_names(&self) -> &'static [&'static str] {
                        match self {
                            #(#rv32_required_arms),*
                        }
                    }
                }
            });
        }

        // 生成 RV64Extensions 枚举
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions.into_iter().collect::<Vec<_>>();
            rv64_variants.sort();

            let rv64_enum_variants = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! {
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv64_display_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv64_required_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let required = self.required_extensions_for_variants(
                    analysis.get(ext).expect("extension analysis exists"),
                    ISABase::RV64,
                );
                quote! { Self::#ident => &[#(#required),*] }
            });

            all_enums.extend(quote! {
                /// Available extensions for RV64 ISA base
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Sequence)]
                #[allow(non_camel_case_types)]
                pub enum RV64Extensions {
                    #(#rv64_enum_variants),*
                }

                impl std::fmt::Display for RV64Extensions {
                    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        let extension_name = match self {
                            #(#rv64_display_arms),*
                        };
                        write!(f, "{}", extension_name)
                    }
                }

                impl crate::march_util::MarchExtension for RV64Extensions {
                    fn required_extension_names(&self) -> &'static [&'static str] {
                        match self {
                            #(#rv64_required_arms),*
                        }
                    }
                }
            });
        }

        all_enums
    }

    /// 生成扩展枚举的随机生成实现
    fn generate_extension_random_impls(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> TokenStream {
        let mut all_impls = TokenStream::new();

        // 收集所有扩展并按ISA基础分组
        let mut rv32_extensions = HashSet::new();
        let mut rv64_extensions = HashSet::new();

        for (extension, variants) in analysis {
            for variant in variants {
                for &isa_base in &variant.isa_bases {
                    match isa_base {
                        ISABase::RV32 => {
                            rv32_extensions.insert(extension.clone());
                        }
                        ISABase::RV64 => {
                            rv64_extensions.insert(extension.clone());
                        }
                    }
                }
            }
        }

        // 为 RV32Extensions 生成实现
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions.into_iter().collect::<Vec<_>>();
            rv32_variants.sort();

            let rv32_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);

                // 检查该扩展是否有共享指令和特定指令
                let variants = analysis.get(ext).unwrap();
                let has_shared = variants.iter().any(|v| v.is_shared);
                let has_rv32_specific = variants
                    .iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(&ISABase::RV32));

                if has_shared && has_rv32_specific {
                    // 既有共享又有特定的指令
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV32{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            if rng.random() {
                                Ok(RiscvInstruction::Shared(SharedInstruction::#ext_ident(
                                    #shared_enum_name::random_with_rng(rng, config)?
                                )))
                            } else {
                                Ok(RiscvInstruction::Specific(SpecificInstruction::RV32(
                                    RV32SpecificInstruction::#ext_ident(
                                        #specific_enum_name::random_with_rng(rng, config)?
                                    )
                                )))
                            }
                        }
                    }
                } else if has_shared {
                    // 只有共享指令
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            Ok(RiscvInstruction::Shared(SharedInstruction::#ext_ident(
                                #shared_enum_name::random_with_rng(rng, config)?
                            )))
                        }
                    }
                } else if has_rv32_specific {
                    // 只有特定指令
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV32{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            Ok(RiscvInstruction::Specific(SpecificInstruction::RV32(
                                RV32SpecificInstruction::#ext_ident(
                                    #specific_enum_name::random_with_rng(rng, config)?
                                )
                            )))
                        }
                    }
                } else {
                    // 不应该发生
                    quote! {
                        RV32Extensions::#ext_ident => Err(RandomGenerationError::new(
                            stringify!(RV32Extensions),
                            concat!("No instructions for extension: ", stringify!(#ext_ident)),
                        ))
                    }
                }
            });

            let rv32_sequence_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);

                let variants = analysis.get(ext).unwrap();
                let has_shared = variants.iter().any(|v| v.is_shared);
                let has_rv32_specific = variants
                    .iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(&ISABase::RV32));

                if has_shared && has_rv32_specific {
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV32{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            if rng.random() {
                                let seq = #shared_enum_name::random_sequence_with_rng(rng, config)?;
                                let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                                Ok(InstructionSequence::with_full_instructions(
                                    pre_instructions,
                                    RiscvInstruction::Shared(SharedInstruction::#ext_ident(instruction)),
                                    post_instructions,
                                ))
                            } else {
                                let seq = #specific_enum_name::random_sequence_with_rng(rng, config)?;
                                let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                                Ok(InstructionSequence::with_full_instructions(
                                    pre_instructions,
                                    RiscvInstruction::Specific(SpecificInstruction::RV32(
                                        RV32SpecificInstruction::#ext_ident(instruction),
                                    )),
                                    post_instructions,
                                ))
                            }
                        }
                    }
                } else if has_shared {
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            let seq = #shared_enum_name::random_sequence_with_rng(rng, config)?;
                            let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                            Ok(InstructionSequence::with_full_instructions(
                                pre_instructions,
                                RiscvInstruction::Shared(SharedInstruction::#ext_ident(instruction)),
                                post_instructions,
                            ))
                        }
                    }
                } else if has_rv32_specific {
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV32{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV32Extensions::#ext_ident => {
                            let seq = #specific_enum_name::random_sequence_with_rng(rng, config)?;
                            let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                            Ok(InstructionSequence::with_full_instructions(
                                pre_instructions,
                                RiscvInstruction::Specific(SpecificInstruction::RV32(
                                    RV32SpecificInstruction::#ext_ident(instruction),
                                )),
                                post_instructions,
                            ))
                        }
                    }
                } else {
                    quote! {
                        RV32Extensions::#ext_ident => Err(RandomGenerationError::new(
                            stringify!(RV32Extensions),
                            concat!("No instructions for extension: ", stringify!(#ext_ident)),
                        ))
                    }
                }
            });

            let rv32_instruction_count_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let variants = analysis.get(ext).unwrap();
                let count = variants
                    .iter()
                    .filter(|v| v.isa_bases.contains(&ISABase::RV32))
                    .count();

                quote! {
                    RV32Extensions::#ext_ident => #count
                }
            });

            all_impls.extend(quote! {
                impl RV32Extensions {
                    /// Generate a random instruction for this extension
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        match self {
                            #(#rv32_match_arms),*
                        }
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        match self {
                            #(#rv32_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV32 instructions provided by this extension (shared + RV32-specific)
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv32_instruction_count_arms),*
                        }
                    }
                }
            });
        }

        // 为 RV64Extensions 生成实现
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions.into_iter().collect::<Vec<_>>();
            rv64_variants.sort();

            let rv64_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);

                // 检查该扩展是否有共享指令和特定指令
                let variants = analysis.get(ext).unwrap();
                let has_shared = variants.iter().any(|v| v.is_shared);
                let has_rv64_specific = variants
                    .iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(&ISABase::RV64));

                if has_shared && has_rv64_specific {
                    // 既有共享又有特定的指令
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV64{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            if rng.random() {
                                Ok(RiscvInstruction::Shared(SharedInstruction::#ext_ident(
                                    #shared_enum_name::random_with_rng(rng, config)?
                                )))
                            } else {
                                Ok(RiscvInstruction::Specific(SpecificInstruction::RV64(
                                    RV64SpecificInstruction::#ext_ident(
                                        #specific_enum_name::random_with_rng(rng, config)?
                                    )
                                )))
                            }
                        }
                    }
                } else if has_shared {
                    // 只有共享指令
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            Ok(RiscvInstruction::Shared(SharedInstruction::#ext_ident(
                                #shared_enum_name::random_with_rng(rng, config)?
                            )))
                        }
                    }
                } else if has_rv64_specific {
                    // 只有特定指令
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV64{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            Ok(RiscvInstruction::Specific(SpecificInstruction::RV64(
                                RV64SpecificInstruction::#ext_ident(
                                    #specific_enum_name::random_with_rng(rng, config)?
                                )
                            )))
                        }
                    }
                } else {
                    // 不应该发生
                    quote! {
                        RV64Extensions::#ext_ident => Err(RandomGenerationError::new(
                            stringify!(RV64Extensions),
                            concat!("No instructions for extension: ", stringify!(#ext_ident)),
                        ))
                    }
                }
            });

            let rv64_sequence_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);

                let variants = analysis.get(ext).unwrap();
                let has_shared = variants.iter().any(|v| v.is_shared);
                let has_rv64_specific = variants
                    .iter()
                    .any(|v| !v.is_shared && v.isa_bases.contains(&ISABase::RV64));

                if has_shared && has_rv64_specific {
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV64{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            if rng.random() {
                                let seq = #shared_enum_name::random_sequence_with_rng(rng, config)?;
                                let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                                Ok(InstructionSequence::with_full_instructions(
                                    pre_instructions,
                                    RiscvInstruction::Shared(SharedInstruction::#ext_ident(instruction)),
                                    post_instructions,
                                ))
                            } else {
                                let seq = #specific_enum_name::random_sequence_with_rng(rng, config)?;
                                let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                                Ok(InstructionSequence::with_full_instructions(
                                    pre_instructions,
                                    RiscvInstruction::Specific(SpecificInstruction::RV64(
                                        RV64SpecificInstruction::#ext_ident(instruction),
                                    )),
                                    post_instructions,
                                ))
                            }
                        }
                    }
                } else if has_shared {
                    let shared_enum_name = Ident::new(
                        &format!(
                            "{}SharedInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            let seq = #shared_enum_name::random_sequence_with_rng(rng, config)?;
                            let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                            Ok(InstructionSequence::with_full_instructions(
                                pre_instructions,
                                RiscvInstruction::Shared(SharedInstruction::#ext_ident(instruction)),
                                post_instructions,
                            ))
                        }
                    }
                } else if has_rv64_specific {
                    let specific_enum_name = Ident::new(
                        &format!(
                            "RV64{}SpecificInstructions",
                            self.extension_identifier_fragment(ext)
                        ),
                        Span::call_site(),
                    );
                    quote! {
                        RV64Extensions::#ext_ident => {
                            let seq = #specific_enum_name::random_sequence_with_rng(rng, config)?;
                            let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                            Ok(InstructionSequence::with_full_instructions(
                                pre_instructions,
                                RiscvInstruction::Specific(SpecificInstruction::RV64(
                                    RV64SpecificInstruction::#ext_ident(instruction),
                                )),
                                post_instructions,
                            ))
                        }
                    }
                } else {
                    quote! {
                        RV64Extensions::#ext_ident => Err(RandomGenerationError::new(
                            stringify!(RV64Extensions),
                            concat!("No instructions for extension: ", stringify!(#ext_ident)),
                        ))
                    }
                }
            });

            let rv64_instruction_count_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let variants = analysis.get(ext).unwrap();
                let count = variants
                    .iter()
                    .filter(|v| v.isa_bases.contains(&ISABase::RV64))
                    .count();

                quote! {
                    RV64Extensions::#ext_ident => #count
                }
            });

            all_impls.extend(quote! {
                impl RV64Extensions {
                    /// Generate a random instruction for this extension
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        match self {
                            #(#rv64_match_arms),*
                        }
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        match self {
                            #(#rv64_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV64 instructions provided by this extension (shared + RV64-specific)
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv64_instruction_count_arms),*
                        }
                    }
                }
            });
        }

        all_impls
    }

    /// 生成分离模式的扩展枚举和对应的随机生成方法
    pub fn generate_separated_extension_enums_with_random(&self) -> TokenStream {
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

        let extension_enums = self.generate_separated_extension_enums(&by_extension_and_isa);
        let extension_impls = self.generate_separated_extension_random_impls(&by_extension_and_isa);

        quote! {
            #extension_enums
            #extension_impls
        }
    }

    /// 生成分离模式的扩展枚举定义
    fn generate_separated_extension_enums(
        &self,
        by_extension_and_isa: &HashMap<(ISAExtension, ISABase), Vec<&Instruction>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();

        // 收集扩展并按ISA基础分组
        let mut rv32_extensions = HashSet::new();
        let mut rv64_extensions = HashSet::new();

        for ((extension, isa_base), _) in by_extension_and_isa {
            match isa_base {
                ISABase::RV32 => {
                    rv32_extensions.insert(extension.clone());
                }
                ISABase::RV64 => {
                    rv64_extensions.insert(extension.clone());
                }
            }
        }

        // 生成 RV32Extensions 枚举
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions.into_iter().collect::<Vec<_>>();
            rv32_variants.sort();

            let rv32_enum_variants = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! {
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv32_display_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv32_required_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let required = self.required_extensions_for_instruction_set(
                    by_extension_and_isa
                        .get(&(ext.clone(), ISABase::RV32))
                        .expect("extension instruction set exists"),
                    ISABase::RV32,
                );
                quote! { Self::#ident => &[#(#required),*] }
            });

            all_enums.extend(quote! {
                /// Available extensions for RV32 ISA base
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Sequence)]
                #[allow(non_camel_case_types)]
                pub enum RV32Extensions {
                    #(#rv32_enum_variants),*
                }

                impl std::fmt::Display for RV32Extensions {
                    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        let extension_name = match self {
                            #(#rv32_display_arms),*
                        };
                        write!(f, "{}", extension_name)
                    }
                }

                impl crate::march_util::MarchExtension for RV32Extensions {
                    fn required_extension_names(&self) -> &'static [&'static str] {
                        match self {
                            #(#rv32_required_arms),*
                        }
                    }
                }
            });
        }

        // 生成 RV64Extensions 枚举
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions.into_iter().collect::<Vec<_>>();
            rv64_variants.sort();

            let rv64_enum_variants = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! {
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv64_display_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv64_required_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let required = self.required_extensions_for_instruction_set(
                    by_extension_and_isa
                        .get(&(ext.clone(), ISABase::RV64))
                        .expect("extension instruction set exists"),
                    ISABase::RV64,
                );
                quote! { Self::#ident => &[#(#required),*] }
            });

            all_enums.extend(quote! {
                /// Available extensions for RV64 ISA base
                #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Sequence)]
                #[allow(non_camel_case_types)]
                pub enum RV64Extensions {
                    #(#rv64_enum_variants),*
                }

                impl std::fmt::Display for RV64Extensions {
                    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        let extension_name = match self {
                            #(#rv64_display_arms),*
                        };
                        write!(f, "{}", extension_name)
                    }
                }

                impl crate::march_util::MarchExtension for RV64Extensions {
                    fn required_extension_names(&self) -> &'static [&'static str] {
                        match self {
                            #(#rv64_required_arms),*
                        }
                    }
                }
            });
        }

        all_enums
    }

    /// 生成分离模式扩展枚举的随机生成实现
    fn generate_separated_extension_random_impls(
        &self,
        by_extension_and_isa: &HashMap<(ISAExtension, ISABase), Vec<&Instruction>>,
    ) -> TokenStream {
        let mut all_impls = TokenStream::new();

        // 收集扩展并按ISA基础分组
        let mut rv32_extensions = HashSet::new();
        let mut rv64_extensions = HashSet::new();

        for ((extension, isa_base), _) in by_extension_and_isa {
            match isa_base {
                ISABase::RV32 => {
                    rv32_extensions.insert(extension.clone());
                }
                ISABase::RV64 => {
                    rv64_extensions.insert(extension.clone());
                }
            }
        }

        // 为 RV32Extensions 生成实现
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions.into_iter().collect::<Vec<_>>();
            rv32_variants.sort();

            let rv32_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let enum_name = Ident::new(
                    &format!(
                        "RV32{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV32Extensions::#ext_ident => {
                        Ok(RiscvInstruction::RV32(RV32Instruction::#ext_ident(
                            #enum_name::random_with_rng(rng, config)?
                        )))
                    }
                }
            });

            let rv32_sequence_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let enum_name = Ident::new(
                    &format!(
                        "RV32{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV32Extensions::#ext_ident => {
                        let seq = #enum_name::random_sequence_with_rng(rng, config)?;
                        let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                        Ok(InstructionSequence::with_full_instructions(
                            pre_instructions,
                            RiscvInstruction::RV32(RV32Instruction::#ext_ident(instruction)),
                            post_instructions,
                        ))
                    }
                }
            });

            let rv32_instruction_count_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let key = (ext.clone(), ISABase::RV32);
                let count = by_extension_and_isa
                    .get(&key)
                    .map(|instructions| instructions.len())
                    .unwrap_or(0);

                quote! {
                    RV32Extensions::#ext_ident => #count
                }
            });

            all_impls.extend(quote! {
                impl RV32Extensions {
                    /// Generate a random instruction for this extension
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        match self {
                            #(#rv32_match_arms),*
                        }
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        match self {
                            #(#rv32_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV32 instructions exposed by this extension
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv32_instruction_count_arms),*
                        }
                    }
                }
            });
        }

        // 为 RV64Extensions 生成实现
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions.into_iter().collect::<Vec<_>>();
            rv64_variants.sort();

            let rv64_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let enum_name = Ident::new(
                    &format!(
                        "RV64{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV64Extensions::#ext_ident => {
                        Ok(RiscvInstruction::RV64(RV64Instruction::#ext_ident(
                            #enum_name::random_with_rng(rng, config)?
                        )))
                    }
                }
            });

            let rv64_sequence_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let enum_name = Ident::new(
                    &format!(
                        "RV64{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV64Extensions::#ext_ident => {
                        let seq = #enum_name::random_sequence_with_rng(rng, config)?;
                        let InstructionSequence { pre_instructions, instruction, post_instructions } = seq;
                        Ok(InstructionSequence::with_full_instructions(
                            pre_instructions,
                            RiscvInstruction::RV64(RV64Instruction::#ext_ident(instruction)),
                            post_instructions,
                        ))
                    }
                }
            });

            let rv64_instruction_count_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                let key = (ext.clone(), ISABase::RV64);
                let count = by_extension_and_isa
                    .get(&key)
                    .map(|instructions| instructions.len())
                    .unwrap_or(0);

                quote! {
                    RV64Extensions::#ext_ident => #count
                }
            });

            all_impls.extend(quote! {
                impl RV64Extensions {
                    /// Generate a random instruction for this extension
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        match self {
                            #(#rv64_match_arms),*
                        }
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        match self {
                            #(#rv64_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV64 instructions exposed by this extension
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv64_instruction_count_arms),*
                        }
                    }
                }
            });
        }

        all_impls
    }
}
