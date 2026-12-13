use super::CodeGenerator;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use riscv_instruction_schema::{ISABase, ISAExtension, Instruction};
use std::collections::{BTreeMap, HashSet};
use syn::Ident;

impl CodeGenerator {
    fn extract_format_string_for_enum_parse(&self, code: &str) -> Option<String> {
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

    fn instruction_display_mnemonic(&self, instruction: &Instruction) -> Option<String> {
        let token = match &instruction.assembly_syntax {
            riscv_instruction_schema::AssemblySyntax::Format(pattern) => {
                pattern.split_ascii_whitespace().next()?.to_string()
            }
            riscv_instruction_schema::AssemblySyntax::RustCode(code) => self
                .extract_format_string_for_enum_parse(code)?
                .split_ascii_whitespace()
                .next()?
                .to_string(),
        };

        Some(
            token
                .split('{')
                .next()
                .expect("split always returns at least one segment")
                .to_string(),
        )
    }

    fn instruction_parse_keys(&self, instruction: &Instruction) -> Vec<String> {
        if instruction.name.starts_with("ssamoswap.") {
            return vec![
                instruction.name.clone(),
                format!("{}.aq", instruction.name),
                format!("{}.rl", instruction.name),
                format!("{}.aqrl", instruction.name),
            ];
        }

        self.instruction_display_mnemonic(instruction)
            .map(|mnemonic| vec![mnemonic])
            .unwrap_or_else(|| vec![instruction.name.clone()])
    }

    fn struct_ident_for_instruction(
        &self,
        instruction: &Instruction,
        extension: &ISAExtension,
        isa_base: &ISABase,
    ) -> Ident {
        Ident::new(
            &format!(
                "{}_{}_{}",
                isa_base,
                self.extension_identifier_fragment(extension),
                self.instruction_name_to_variant(&instruction.name)
            ),
            Span::call_site(),
        )
    }

    fn generate_leaf_enum_from_str(
        &self,
        enum_name: &Ident,
        cases: Vec<(Vec<String>, Ident, Ident)>,
    ) -> TokenStream {
        let mut grouped: BTreeMap<String, Vec<(Ident, Ident)>> = BTreeMap::new();
        for (keys, variant_ident, inner_ident) in cases {
            for key in keys {
                grouped
                    .entry(key)
                    .or_default()
                    .push((variant_ident.clone(), inner_ident.clone()));
            }
        }

        let match_arms: Vec<_> = grouped
            .into_iter()
            .map(|(key, candidates)| {
                let attempts: Vec<_> = candidates
                    .into_iter()
                    .map(|(variant_ident, inner_ident)| {
                        quote! {
                            match <#inner_ident as AsmDecode>::decode_asm(trimmed) {
                                Ok(value) => return Ok(Self::#variant_ident(value)),
                                Err(err) => {
                                    if !err.is_mnemonic_mismatch() && first_error.is_none() {
                                        first_error = Some(err);
                                    }
                                }
                            };
                        }
                    })
                    .collect();

                quote! {
                    #key => {
                        let mut first_error = None;
                        #(#attempts)*
                        Err(first_error.unwrap_or_else(|| {
                            AsmParseError::invalid_instruction(
                                stringify!(#enum_name),
                                format!("unable to parse `{}`", trimmed),
                            )
                        }))
                    }
                }
            })
            .collect();

        quote! {
            impl AsmDecode for #enum_name {
                fn decode_asm(s: &str) -> Result<Self, AsmParseError> {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        return Err(AsmParseError::empty_input(stringify!(#enum_name)));
                    }

                    let mnemonic = asm_first_token(trimmed)
                        .ok_or_else(|| AsmParseError::empty_input(stringify!(#enum_name)))?;

                    match mnemonic {
                        #(#match_arms),*,
                        _ => Err(AsmParseError::new(
                            stringify!(#enum_name),
                            AsmParseErrorKind::MnemonicMismatch,
                            format!("unsupported mnemonic `{}`", mnemonic),
                        )),
                    }
                }
            }

            impl std::str::FromStr for #enum_name {
                type Err = AsmParseError;
                fn from_str(s: &str) -> Result<Self, Self::Err> {
                    <Self as AsmDecode>::decode_asm(s)
                }
            }
        }
    }

    fn generate_wrapper_enum_from_str(
        &self,
        enum_name: &Ident,
        wrappers: &[(Ident, Ident)],
    ) -> TokenStream {
        let attempts: Vec<_> = wrappers
            .iter()
            .map(|(variant_ident, inner_ident)| {
                quote! {
                    match <#inner_ident as AsmDecode>::decode_asm(trimmed) {
                        Ok(value) => return Ok(Self::#variant_ident(value)),
                        Err(err) => {
                            if !err.is_mnemonic_mismatch() && first_error.is_none() {
                                first_error = Some(err);
                            }
                        }
                    };
                }
            })
            .collect();

        quote! {
            impl AsmDecode for #enum_name {
                fn decode_asm(s: &str) -> Result<Self, AsmParseError> {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        return Err(AsmParseError::empty_input(stringify!(#enum_name)));
                    }

                    let mut first_error = None;
                    #(#attempts)*

                    if let Some(err) = first_error {
                        Err(err)
                    } else {
                        let mnemonic = asm_first_token(trimmed).unwrap_or(trimmed);
                        Err(AsmParseError::new(
                            stringify!(#enum_name),
                            AsmParseErrorKind::MnemonicMismatch,
                            format!("unsupported mnemonic `{}`", mnemonic),
                        ))
                    }
                }
            }

            impl std::str::FromStr for #enum_name {
                type Err = AsmParseError;
                fn from_str(s: &str) -> Result<Self, Self::Err> {
                    <Self as AsmDecode>::decode_asm(s)
                }
            }
        }
    }

    /// Generate `impl AsmDecodeWithContext` for the top-level separated
    /// `RiscvInstruction` which has `RV32(RV32Instruction)` / `RV64(RV64Instruction)`
    /// variants.  The context selects which ISA-specific inner enum to try first,
    /// then falls back to the other.
    fn generate_separated_top_level_with_context(
        &self,
        enum_name: &Ident,
        rv32_inner: Option<&Ident>,
        rv64_inner: Option<&Ident>,
        pseudo_inner: &Ident,
    ) -> TokenStream {
        let rv32_attempt = rv32_inner.map(|inner| {
            quote! {
                match <#inner as AsmDecode>::decode_asm(trimmed) {
                    Ok(value) => return Ok(Self::RV32(value)),
                    Err(err) => {
                        if !err.is_mnemonic_mismatch() && first_error.is_none() {
                            first_error = Some(err);
                        }
                    }
                };
            }
        });
        let rv64_attempt = rv64_inner.map(|inner| {
            quote! {
                match <#inner as AsmDecode>::decode_asm(trimmed) {
                    Ok(value) => return Ok(Self::RV64(value)),
                    Err(err) => {
                        if !err.is_mnemonic_mismatch() && first_error.is_none() {
                            first_error = Some(err);
                        }
                    }
                };
            }
        });

        let ctx_preferred = quote! {
            match ctx {
                IsaDecodeContext::RV32 => {
                    #rv32_attempt
                    #rv64_attempt
                }
                IsaDecodeContext::RV64 => {
                    #rv64_attempt
                    #rv32_attempt
                }
            }
        };

        quote! {
            impl AsmDecodeWithContext for #enum_name {
                fn decode_asm_with_context(
                    s: &str,
                    ctx: IsaDecodeContext,
                ) -> Result<Self, AsmParseError> {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        return Err(AsmParseError::empty_input(stringify!(#enum_name)));
                    }

                    let mut first_error = None;

                    #ctx_preferred

                    match <#pseudo_inner as AsmDecodeWithContext>::decode_asm_with_context(trimmed, ctx) {
                        Ok(value) => return Ok(Self::Pseudo(value)),
                        Err(err) => {
                            if !err.is_mnemonic_mismatch() && first_error.is_none() {
                                first_error = Some(err);
                            }
                        }
                    };

                    if let Some(err) = first_error {
                        Err(err)
                    } else {
                        let mnemonic = asm_first_token(trimmed).unwrap_or(trimmed);
                        Err(AsmParseError::new(
                            stringify!(#enum_name),
                            AsmParseErrorKind::MnemonicMismatch,
                            format!("unsupported mnemonic `{}`", mnemonic),
                        ))
                    }
                }
            }
        }
    }

    /// Generate fully separated instruction enums.
    /// Instructions remain split by extension and ISA base with no merging.
    pub fn generate_separated_enums(&self) -> TokenStream {
        let mut all_enums = TokenStream::new();
        let mut by_extension_and_isa: BTreeMap<(ISAExtension, ISABase), Vec<&Instruction>> =
            BTreeMap::new();

        // Group by extension and ISA base.
        for inst in &self.instructions {
            for &isa_base in &inst.isa_bases {
                by_extension_and_isa
                    .entry((inst.primary_extension_for(isa_base).clone(), isa_base))
                    .or_default()
                    .push(inst);
            }
        }

        // Generate an enum for each combination.
        for ((extension, isa_base), instructions) in by_extension_and_isa {
            let enum_name = Ident::new(
                &format!(
                    "{}{}Instructions",
                    isa_base,
                    self.extension_identifier_fragment(&extension)
                ),
                Span::call_site(),
            );
            let doc_comment = format!(
                "All generated {} instructions whose primary catalog extension is `{}`.\n\nEach variant wraps one concrete instruction structure. Use [`Self::VARIANT_COUNT`] and [`Self::random_at_index`] for stable exhaustive traversal, or [`Self::random_supported_with_rng`] to sample from an explicit capability set.",
                isa_base, extension,
            );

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
                    let variant_doc = format!(
                        "The `{}` catalog instruction, represented by [`{}`].",
                        inst.name, struct_name,
                    );

                    quote! {
                        #[doc = #variant_doc]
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

            let parse_cases: Vec<_> = instructions
                .iter()
                .map(|instruction| {
                    (
                        self.instruction_parse_keys(instruction),
                        Ident::new(
                            &self.instruction_name_to_variant(&instruction.name),
                            Span::call_site(),
                        ),
                        self.struct_ident_for_instruction(instruction, &extension, &isa_base),
                    )
                })
                .collect();
            all_enums.extend(self.generate_leaf_enum_from_str(&enum_name, parse_cases));

            // Generate VARIANT_COUNT + random_at_index for exhaustive per-instruction testing.
            let variant_count = instructions.len();
            let random_at_index_arms = instructions
                .iter()
                .enumerate()
                .map(|(idx, inst)| {
                    let variant_ident = Ident::new(
                        &self.instruction_name_to_variant(&inst.name),
                        Span::call_site(),
                    );
                    let struct_ident =
                        self.struct_ident_for_instruction(inst, &extension, &isa_base);
                    quote! {
                        #idx => Ok(Self::#variant_ident(
                            <#struct_ident as ::riscv_instruction_types::Random>::random_with_rng(rng, config)?
                        ))
                    }
                })
                .collect::<Vec<_>>();

            let supported_variant_pushes = instructions
                .iter()
                .enumerate()
                .map(|(idx, inst)| {
                    let mnemonic = inst.name.to_ascii_lowercase();
                    let primary_extension = extension.to_string();
                    let required_extensions = inst
                        .required_extensions_for(isa_base)
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    quote! {
                        if enabled_extension_names.contains(#primary_extension)
                            #(&& enabled_extension_names.contains(#required_extensions))*
                            && candidate_filter(#mnemonic)
                        {
                            candidate_indices.push(#idx);
                        }
                    }
                })
                .collect::<Vec<_>>();

            all_enums.extend(quote! {
                impl #enum_name {
                    /// Number of concrete instruction variants in this primary-extension bucket.
                    pub const VARIANT_COUNT: usize = #variant_count;

                    /// Generate the concrete variant at a stable catalog-derived index.
                    ///
                    /// This is intended for exhaustive audits. An out-of-range index returns a
                    /// [`RandomGenerationError`](::riscv_instruction_types::RandomGenerationError)
                    /// instead of wrapping or selecting another instruction.
                    pub fn random_at_index<R: rand::Rng>(
                        idx: usize,
                        rng: &mut R,
                        config: &::riscv_instruction_types::RandomConfig,
                    ) -> Result<Self, ::riscv_instruction_types::RandomGenerationError> {
                        config.validate()?;
                        match idx {
                            #(#random_at_index_arms,)*
                            _ => Err(::riscv_instruction_types::RandomGenerationError::new(
                                stringify!(#enum_name),
                                format!("variant index {} out of range (0..{})", idx, #variant_count),
                            )),
                        }
                    }

                    /// Generate from candidates admitted by an exact extension-name set and a
                    /// caller-provided mnemonic capability predicate.
                    ///
                    /// Required extensions are checked before sampling. If the legal candidate
                    /// domain is empty, generation fails without substituting another extension.
                    pub fn random_supported_with_rng<R, F>(
                        rng: &mut R,
                        config: &::riscv_instruction_types::RandomConfig,
                        enabled_extension_names: &::std::collections::BTreeSet<String>,
                        candidate_filter: &F,
                    ) -> Result<Self, ::riscv_instruction_types::RandomGenerationError>
                    where
                        R: rand::Rng,
                        F: Fn(&str) -> bool,
                    {
                        config.validate()?;
                        let mut candidate_indices = Vec::new();
                        #(#supported_variant_pushes)*
                        if candidate_indices.is_empty() {
                            return Err(::riscv_instruction_types::RandomGenerationError::new(
                                stringify!(#enum_name),
                                format!(
                                    "no instruction candidate satisfies the explicit extension set {:?} and caller capability filter",
                                    enabled_extension_names,
                                ),
                            ));
                        }
                        let selected = ::rand::Rng::random_range(rng, 0..candidate_indices.len());
                        Self::random_at_index(candidate_indices[selected], rng, config)
                    }
                }
            });

            let offset_impl =
                self.generate_separated_instruction_enum_offset_impl(&enum_name, &instructions);
            let numeric_impl = self.generate_separated_instruction_enum_numeric_mutation_impl(
                &enum_name,
                &instructions,
            );
            let runtime_impl = self
                .generate_separated_instruction_enum_runtime_operand_access_impl(
                    &enum_name,
                    &instructions,
                );
            all_enums.extend(offset_impl);
            all_enums.extend(numeric_impl);
            all_enums.extend(runtime_impl);
        }

        all_enums
    }

    /// Generate the main enum for separated mode.
    pub fn generate_separated_main_enum(&self) -> TokenStream {
        let mut by_extension_and_isa: BTreeMap<(ISAExtension, ISABase), Vec<&Instruction>> =
            BTreeMap::new();

        // Group by extension and ISA base.
        for inst in &self.instructions {
            for &isa_base in &inst.isa_bases {
                by_extension_and_isa
                    .entry((inst.primary_extension_for(isa_base).clone(), isa_base))
                    .or_default()
                    .push(inst);
            }
        }

        // Generate enums grouped by ISA base.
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
                let isa_doc = format!(
                    "All generated {} instructions grouped by primary extension.\n\nThe enum preserves catalog ownership: extension dependencies are capabilities and do not move an instruction into a different bucket.",
                    isa_base,
                );

                let mut extension_variants = Vec::new();
                let mut extension_variant_idents = Vec::new();
                let mut extension_inner_enums = Vec::new();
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
                    extension_inner_enums.push(enum_name.clone());
                    let variant_doc =
                        format!("Instructions whose primary catalog extension is `{}`.", ext,);
                    extension_variants.push(quote! {
                        #[doc = #variant_doc]
                        #ext_ident(#enum_name)
                    });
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
                let runtime_impl = self.generate_wrapper_enum_runtime_operand_access_impl(
                    &isa_enum_name,
                    &extension_variant_idents,
                );
                let parse_wrappers: Vec<_> = extension_variant_idents
                    .iter()
                    .cloned()
                    .zip(extension_inner_enums.iter().cloned())
                    .collect();
                isa_enums
                    .push(self.generate_wrapper_enum_from_str(&isa_enum_name, &parse_wrappers));
                isa_enums.push(offset_impl);
                isa_enums.push(numeric_impl);
                isa_enums.push(runtime_impl);
            }
        }

        // Generate the final top-level enum.
        let mut main_variants = Vec::new();
        let mut main_variant_idents = Vec::new();
        let mut main_inner_enums = Vec::new();
        for isa_base in &[ISABase::RV32, ISABase::RV64] {
            let has_instructions = by_extension_and_isa
                .keys()
                .any(|(_, base)| *base == *isa_base);
            if has_instructions {
                let isa_ident = Ident::new(&isa_base.to_string(), Span::call_site());
                let enum_name = Ident::new(&format!("{}Instruction", isa_base), Span::call_site());
                main_variant_idents.push(isa_ident.clone());
                main_inner_enums.push(enum_name.clone());
                let variant_doc = format!("A typed {} instruction.", isa_base);
                main_variants.push(quote! {
                    #[doc = #variant_doc]
                    #isa_ident(#enum_name)
                });
            }
        }

        main_variant_idents.push(Ident::new("Pseudo", Span::call_site()));
        main_inner_enums.push(Ident::new("PseudoInstruction", Span::call_site()));
        main_variants.push(quote! {
            /// A typed helper instruction used to prepare or observe a target.
            Pseudo(PseudoInstruction)
        });

        let mut result = TokenStream::new();
        result.extend(isa_enums.into_iter());

        let main_enum_name = Ident::new("RiscvInstruction", Span::call_site());
        if !main_variants.is_empty() {
            result.extend(quote! {
                /// Main generated instruction enum, separated by ISA base.
                ///
                /// Real instructions retain their RV32/RV64 identity. The [`Pseudo`](Self::Pseudo)
                /// variant carries typed setup and observation helpers used by instruction
                /// sequences. Canonical text conversion is provided by
                /// [`AsmEncode`](::riscv_instruction_types::AsmEncode) and
                /// [`AsmDecodeWithContext`](::riscv_instruction_types::AsmDecodeWithContext).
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
        let runtime_impl = self.generate_wrapper_enum_runtime_operand_access_impl(
            &main_enum_name,
            &main_variant_idents,
        );

        // `AsmDecodeWithContext` for separated RiscvInstruction: try context-preferred ISA first.
        let rv32_inner = main_variant_idents
            .iter()
            .zip(main_inner_enums.iter())
            .find(|(v, _)| v.to_string() == "RV32")
            .map(|(_, inner)| inner.clone());
        let rv64_inner = main_variant_idents
            .iter()
            .zip(main_inner_enums.iter())
            .find(|(v, _)| v.to_string() == "RV64")
            .map(|(_, inner)| inner.clone());
        let pseudo_inner = Ident::new("PseudoInstruction", Span::call_site());
        result.extend(self.generate_separated_top_level_with_context(
            &main_enum_name,
            rv32_inner.as_ref(),
            rv64_inner.as_ref(),
            &pseudo_inner,
        ));
        result.extend(quote! {
            impl From<PseudoInstruction> for #main_enum_name {
                fn from(value: PseudoInstruction) -> Self {
                    Self::Pseudo(value)
                }
            }

            impl InstructionSequenceItem for #main_enum_name {
                fn as_pseudo_instruction(&self) -> Option<&PseudoInstruction> {
                    match self {
                        Self::Pseudo(inner) => Some(inner),
                        _ => None,
                    }
                }

                fn as_pseudo_instruction_mut(&mut self) -> Option<&mut PseudoInstruction> {
                    match self {
                        Self::Pseudo(inner) => Some(inner),
                        _ => None,
                    }
                }
            }
        });
        result.extend(offset_impl);
        result.extend(numeric_impl);
        result.extend(runtime_impl);

        result
    }

    /// Generate separated-mode extension enums together with their random-generation methods.
    pub fn generate_separated_extension_enums_with_random(&self) -> TokenStream {
        let mut by_extension_and_isa: BTreeMap<(ISAExtension, ISABase), Vec<&Instruction>> =
            BTreeMap::new();

        // Group by extension and ISA base.
        for inst in &self.instructions {
            for &isa_base in &inst.isa_bases {
                by_extension_and_isa
                    .entry((inst.primary_extension_for(isa_base).clone(), isa_base))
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

    /// Generate separated-mode extension enum definitions.
    fn generate_separated_extension_enums(
        &self,
        _by_extension_and_isa: &BTreeMap<(ISAExtension, ISABase), Vec<&Instruction>>,
    ) -> TokenStream {
        let mut all_enums = TokenStream::new();

        // Capability-only extensions must remain selectable even when they do
        // not own instruction YAML files (for example Zmmul or Zve64d).
        let rv32_extensions = self
            .extension_catalog
            .extensions
            .iter()
            .filter(|extension| extension.supported_bases.contains(&ISABase::RV32))
            .map(|extension| extension.name.clone())
            .collect::<Vec<_>>();
        let rv64_extensions = self
            .extension_catalog
            .extensions
            .iter()
            .filter(|extension| extension.supported_bases.contains(&ISABase::RV64))
            .map(|extension| extension.name.clone())
            .collect::<Vec<_>>();

        // Generate the `RV32Extensions` enum.
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions;
            rv32_variants.sort();

            let rv32_enum_variants = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                let variant_doc = format!("The `{}` extension capability.", ext_name);
                quote! {
                    #[doc = #variant_doc]
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv32_display_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv32_requirement_arms = rv32_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let metadata = self.extension_catalog.extensions.iter().find(|metadata| metadata.name == *ext).unwrap();
                let branches = metadata.requirements.get(&ISABase::RV32).into_iter().flatten().map(|branch| {
                    let all_of = branch.all_of.iter().map(ToString::to_string);
                    let none_of = branch.none_of.iter().map(ToString::to_string);
                    quote! { crate::march_util::ExtensionRequirement { all_of: &[#(#all_of),*], none_of: &[#(#none_of),*] } }
                });
                quote! { Self::#ident => &[#(#branches),*] }
            });

            all_enums.extend(quote! {
                /// Unified DB extension capabilities applicable to the RV32 ISA base.
                ///
                /// The enum contains instruction-owning and capability-only extensions. Use
                /// [`instruction_count`](Self::instruction_count) to distinguish an empty primary
                /// bucket from an unavailable capability.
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
                    fn requirement_branches(&self) -> &'static [crate::march_util::ExtensionRequirement] {
                        match self {
                            #(#rv32_requirement_arms),*
                        }
                    }
                }
            });
        }

        // Generate the `RV64Extensions` enum.
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions;
            rv64_variants.sort();

            let rv64_enum_variants = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                let variant_doc = format!("The `{}` extension capability.", ext_name);
                quote! {
                    #[doc = #variant_doc]
                    #[serde(rename = #ext_name)]
                    #ident
                }
            });
            let rv64_display_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let ext_name = ext.to_string();
                quote! { Self::#ident => #ext_name }
            });
            let rv64_requirement_arms = rv64_variants.iter().map(|ext| {
                let ident = self.extension_variant_ident(ext);
                let metadata = self.extension_catalog.extensions.iter().find(|metadata| metadata.name == *ext).unwrap();
                let branches = metadata.requirements.get(&ISABase::RV64).into_iter().flatten().map(|branch| {
                    let all_of = branch.all_of.iter().map(ToString::to_string);
                    let none_of = branch.none_of.iter().map(ToString::to_string);
                    quote! { crate::march_util::ExtensionRequirement { all_of: &[#(#all_of),*], none_of: &[#(#none_of),*] } }
                });
                quote! { Self::#ident => &[#(#branches),*] }
            });

            all_enums.extend(quote! {
                /// Unified DB extension capabilities applicable to the RV64 ISA base.
                ///
                /// The enum contains instruction-owning and capability-only extensions. Use
                /// [`instruction_count`](Self::instruction_count) to distinguish an empty primary
                /// bucket from an unavailable capability.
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
                    fn requirement_branches(&self) -> &'static [crate::march_util::ExtensionRequirement] {
                        match self {
                            #(#rv64_requirement_arms),*
                        }
                    }
                }
            });
        }

        all_enums
    }

    /// Generate random-generation implementations for separated-mode extension enums.
    fn generate_separated_extension_random_impls(
        &self,
        by_extension_and_isa: &BTreeMap<(ISAExtension, ISABase), Vec<&Instruction>>,
    ) -> TokenStream {
        let mut all_impls = TokenStream::new();

        let rv32_extensions = self
            .extension_catalog
            .extensions
            .iter()
            .filter(|extension| extension.supported_bases.contains(&ISABase::RV32))
            .map(|extension| extension.name.clone())
            .collect::<Vec<_>>();
        let rv64_extensions = self
            .extension_catalog
            .extensions
            .iter()
            .filter(|extension| extension.supported_bases.contains(&ISABase::RV64))
            .map(|extension| extension.name.clone())
            .collect::<Vec<_>>();

        // Generate the implementation for `RV32Extensions`.
        if !rv32_extensions.is_empty() {
            let mut rv32_variants = rv32_extensions;
            rv32_variants.sort();

            let rv32_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV32)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV32Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV32Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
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
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV32)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV32Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV32Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV32{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV32Extensions::#ext_ident => {
                        let instruction = RiscvInstruction::RV32(RV32Instruction::#ext_ident(
                            #enum_name::random_with_rng(rng, config)?
                        ));
                        build_instruction_sequence(instruction, rng, config)
                    }
                }
            });

            let rv32_filtered_sequence_match_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV32)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV32Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV32Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV32{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV32Extensions::#ext_ident => {
                        let instruction = RiscvInstruction::RV32(RV32Instruction::#ext_ident(
                            #enum_name::random_supported_with_rng(
                                rng,
                                config,
                                &enabled_extension_names,
                                candidate_filter,
                            )?
                        ));
                        build_instruction_sequence(instruction, rng, config)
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

            let rv32_all_sequences_arms = rv32_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV32)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV32Extensions::#ext_ident => vec![Err(RandomGenerationError::new(
                            "RV32Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))]
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV32{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );
                quote! {
                    RV32Extensions::#ext_ident => {
                        let mut sequences = Vec::new();
                        for idx in 0..#enum_name::VARIANT_COUNT {
                            for _ in 0..samples_per_instruction {
                                match #enum_name::random_at_index(idx, rng, config) {
                                    Ok(inst) => {
                                        let instruction = RiscvInstruction::RV32(RV32Instruction::#ext_ident(inst));
                                        match build_instruction_sequence(instruction, rng, config) {
                                            Ok(seq) => sequences.push(Ok(seq)),
                                            Err(e) => sequences.push(Err(e)),
                                        }
                                    }
                                    Err(e) => sequences.push(Err(e)),
                                }
                            }
                        }
                        sequences
                    }
                }
            });

            all_impls.extend(quote! {
                impl RV32Extensions {
                    /// Generate a random instruction for this extension.
                    ///
                    /// Catalog results that may vary across executions are
                    /// assigned from the configured record-only register range.
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        config.validate()?;
                        let mut instruction = match self {
                            #(#rv32_match_arms),*
                        }?;
                        riscv_instruction_types::route_record_only_instruction_result(
                            &mut instruction,
                            rng,
                            config,
                        )?;
                        Ok(instruction)
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        config.validate()?;
                        match self {
                            #(#rv32_sequence_match_arms),*
                        }
                    }

                    /// Generate from the legal instruction candidate domain for
                    /// an explicit extension selection and caller capability contract.
                    pub fn random_sequence_with_rng_for_enabled_extensions<R, F>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                        enabled_extensions: &[RV32Extensions],
                        candidate_filter: &F,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError>
                    where
                        R: rand::Rng,
                        F: Fn(&str) -> bool,
                    {
                        config.validate()?;
                        let enabled_extension_names =
                            crate::march_util::expand_enabled_rv32_extension_names(enabled_extensions);
                        match self {
                            #(#rv32_filtered_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV32 instructions exposed by this extension
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv32_instruction_count_arms),*
                        }
                    }

                    /// Generate `samples_per_instruction` sequences for every instruction variant in this extension.
                    /// Used by assembler compatibility tests to guarantee full instruction coverage.
                    pub fn all_instruction_sequences_for_test<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                        samples_per_instruction: usize,
                    ) -> Vec<Result<InstructionSequence<RiscvInstruction>, RandomGenerationError>> {
                        if let Err(error) = config.validate() {
                            return vec![Err(error)];
                        }
                        match self {
                            #(#rv32_all_sequences_arms),*
                        }
                    }
                }
            });
        }

        // Generate the implementation for `RV64Extensions`.
        if !rv64_extensions.is_empty() {
            let mut rv64_variants = rv64_extensions;
            rv64_variants.sort();

            let rv64_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV64)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV64Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV64Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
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
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV64)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV64Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV64Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV64{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV64Extensions::#ext_ident => {
                        let instruction = RiscvInstruction::RV64(RV64Instruction::#ext_ident(
                            #enum_name::random_with_rng(rng, config)?
                        ));
                        build_instruction_sequence(instruction, rng, config)
                    }
                }
            });

            let rv64_filtered_sequence_match_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV64)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV64Extensions::#ext_ident => Err(RandomGenerationError::new(
                            "RV64Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV64{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );

                quote! {
                    RV64Extensions::#ext_ident => {
                        let instruction = RiscvInstruction::RV64(RV64Instruction::#ext_ident(
                            #enum_name::random_supported_with_rng(
                                rng,
                                config,
                                &enabled_extension_names,
                                candidate_filter,
                            )?
                        ));
                        build_instruction_sequence(instruction, rng, config)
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

            let rv64_all_sequences_arms = rv64_variants.iter().map(|ext| {
                let ext_ident = self.extension_variant_ident(ext);
                if !by_extension_and_isa.contains_key(&(ext.clone(), ISABase::RV64)) {
                    let ext_name = ext.to_string();
                    return quote! {
                        RV64Extensions::#ext_ident => vec![Err(RandomGenerationError::new(
                            "RV64Extensions",
                            format!("extension {} defines no directly owned instructions", #ext_name),
                        ))]
                    };
                }
                let enum_name = Ident::new(
                    &format!(
                        "RV64{}Instructions",
                        self.extension_identifier_fragment(ext)
                    ),
                    Span::call_site(),
                );
                quote! {
                    RV64Extensions::#ext_ident => {
                        let mut sequences = Vec::new();
                        for idx in 0..#enum_name::VARIANT_COUNT {
                            for _ in 0..samples_per_instruction {
                                match #enum_name::random_at_index(idx, rng, config) {
                                    Ok(inst) => {
                                        let instruction = RiscvInstruction::RV64(RV64Instruction::#ext_ident(inst));
                                        match build_instruction_sequence(instruction, rng, config) {
                                            Ok(seq) => sequences.push(Ok(seq)),
                                            Err(e) => sequences.push(Err(e)),
                                        }
                                    }
                                    Err(e) => sequences.push(Err(e)),
                                }
                            }
                        }
                        sequences
                    }
                }
            });

            all_impls.extend(quote! {
                impl RV64Extensions {
                    /// Generate a random instruction for this extension.
                    ///
                    /// Catalog results that may vary across executions are
                    /// assigned from the configured record-only register range.
                    pub fn random_instruction<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<RiscvInstruction, RandomGenerationError> {
                        config.validate()?;
                        let mut instruction = match self {
                            #(#rv64_match_arms),*
                        }?;
                        riscv_instruction_types::route_record_only_instruction_result(
                            &mut instruction,
                            rng,
                            config,
                        )?;
                        Ok(instruction)
                    }

                    /// Generate a random instruction sequence (including necessary pseudo instructions) for this extension
                    pub fn random_sequence_with_rng<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
                        config.validate()?;
                        match self {
                            #(#rv64_sequence_match_arms),*
                        }
                    }

                    /// Generate from the legal instruction candidate domain for
                    /// an explicit extension selection and caller capability contract.
                    pub fn random_sequence_with_rng_for_enabled_extensions<R, F>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                        enabled_extensions: &[RV64Extensions],
                        candidate_filter: &F,
                    ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError>
                    where
                        R: rand::Rng,
                        F: Fn(&str) -> bool,
                    {
                        config.validate()?;
                        let enabled_extension_names =
                            crate::march_util::expand_enabled_rv64_extension_names(enabled_extensions);
                        match self {
                            #(#rv64_filtered_sequence_match_arms),*
                        }
                    }

                    /// Return the total number of RV64 instructions exposed by this extension
                    pub const fn instruction_count(&self) -> usize {
                        match self {
                            #(#rv64_instruction_count_arms),*
                        }
                    }

                    /// Generate `samples_per_instruction` sequences for every instruction variant in this extension.
                    /// Used by assembler compatibility tests to guarantee full instruction coverage.
                    pub fn all_instruction_sequences_for_test<R: rand::Rng>(
                        &self,
                        rng: &mut R,
                        config: &RandomConfig,
                        samples_per_instruction: usize,
                    ) -> Vec<Result<InstructionSequence<RiscvInstruction>, RandomGenerationError>> {
                        if let Err(error) = config.validate() {
                            return vec![Err(error)];
                        }
                        match self {
                            #(#rv64_all_sequences_arms),*
                        }
                    }
                }
            });
        }

        all_impls
    }
}
