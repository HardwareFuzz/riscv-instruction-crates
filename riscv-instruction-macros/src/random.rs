use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Ident};

/// 为 Random trait 生成实现代码
pub fn impl_random_derive(input_ast: &DeriveInput) -> TokenStream {
    let name: &Ident = &input_ast.ident;
    let generics = &input_ast.generics;
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let random_impl =
        generate_random_impl(input_ast, name, &impl_generics, &ty_generics, &where_clause);
    let random_sequence_impl =
        generate_random_sequence_impl(name, &impl_generics, &ty_generics, &where_clause);

    quote! {
        #random_impl
        #random_sequence_impl
    }
}

/// 生成 Random trait 的实现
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
                    // 对于带字段的结构体，为每个字段生成随机值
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
                                Ok(Self {
                                    #(#field_initializers),*
                                })
                            }
                        }
                    }
                }
                Fields::Unnamed(fields_unnamed) => {
                    // 对于元组结构体，检查是否是 ValidatedValue 类型的 newtype
                    if fields_unnamed.unnamed.len() == 1 {
                        // 这可能是一个 ValidatedValue newtype，生成特殊的随机实现
                        quote! {
                            impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                                type Output = Self;

                                fn random_with_rng<R: rand::Rng>(
                                    rng: &mut R,
                                    config: &#random_config_ident,
                                ) -> Result<Self::Output, #random_error_ident> {
                                    use rand::Rng;

                                    // 检查是否是寄存器类型并应用 RegisterConfig
                                    let (range_start, range_end) = {
                                        let type_name = stringify!(#name);

                                        // 检查是否是压缩基址寄存器类型（使用 x8-x15 和 MemConfig.register_number_range 的交集）
                                        if type_name.contains("CompressedBaseAddressRegister") {
                                            let (config_min, config_max) = config.mem_config.register_number_range;
                                            let actual_min = Self::MIN.max(config_min as _);
                                            let actual_max = Self::MAX.min(config_max as _);
                                            (actual_min, actual_max)
                                        }
                                        // 检查是否是基址寄存器类型（使用 MemConfig.register_number_range）
                                        else if type_name.contains("BaseAddressRegister") {
                                            let (config_min, config_max) = config.mem_config.register_number_range;
                                            let actual_min = Self::MIN.max(config_min as _);
                                            let actual_max = Self::MAX.min(config_max as _);
                                            (actual_min, actual_max)
                                        }
                                        // 检查是否是整数寄存器类型（包括各种变体）
                                        else if type_name.contains("IntegerRegister") {
                                            let (config_min, config_max) = config.register_config.integer_register_range;
                                            let actual_min = Self::MIN.max(config_min as _);
                                            let actual_max = Self::MAX.min(config_max as _);
                                            (actual_min, actual_max)
                                        }
                                        // 检查是否是浮点寄存器类型（包括各种变体）
                                        else if type_name.contains("FloatingPointRegister") {
                                            let (config_min, config_max) = config.register_config.floating_point_register_range;
                                            let actual_min = Self::MIN.max(config_min as _);
                                            let actual_max = Self::MAX.min(config_max as _);
                                            (actual_min, actual_max)
                                        }
                                        // 检查是否是向量寄存器类型
                                        else if type_name.contains("VectorRegister") {
                                            let (config_min, config_max) = config.register_config.vector_register_range;
                                            let actual_min = Self::MIN.max(config_min as _);
                                            let actual_max = Self::MAX.min(config_max as _);
                                            (actual_min, actual_max)
                                        }
                                        // 检查是否是内存感知的立即数类型
                                        else if Self::is_memory_aware() {
                                            // 对内存感知的立即数类型使用配置的立即数范围
                                            let (min_imm, max_imm) = config.mem_config.immediate_ranges;

                                            // 对于无符号类型（UImmediate），确保最小值不是负数
                                            let type_name = stringify!(#name);
                                            let actual_min = if type_name.contains("UImmediate") {
                                                // 无符号类型：min_imm 如果是负数则使用 0，否则取交集
                                                let config_min = if min_imm < 0 { 0 } else { min_imm as _ };
                                                Self::MIN.max(config_min)
                                            } else {
                                                // 有符号类型：直接取交集
                                                Self::MIN.max(min_imm as _)
                                            };

                                            let actual_max = Self::MAX.min(max_imm as _);
                                            (actual_min, actual_max)
                                        } else {
                                            // 非寄存器和非内存感知类型使用原有范围
                                            (Self::MIN, Self::MAX)
                                        }
                                    };

                                    if range_start > range_end {
                                        return Err(#random_error_ident::new(
                                            stringify!(#name),
                                            format!(
                                                "invalid combined range [{}, {}] computed from configuration",
                                                range_start, range_end
                                            ),
                                        ));
                                    }

                                    const MAX_ATTEMPTS: usize = 10000;
                                    let mut last_error: Option<String> = None;
                                    for _ in 0..MAX_ATTEMPTS {
                                        // 决定是否生成边界值
                                        let use_boundary_value = if config.boundary_value_probability <= 0.0 {
                                            false
                                        } else if config.boundary_value_probability >= 1.0 {
                                            true
                                        } else {
                                            rng.gen_range(0.0..1.0) < config.boundary_value_probability
                                        };

                                        let random_value = if use_boundary_value {
                                            // 生成边界值候选集合
                                            let mut boundary_candidates = Vec::new();

                                            // 基础边界值
                                            boundary_candidates.push(Self::MIN);
                                            boundary_candidates.push(Self::MAX);

                                            // 添加可能存在的边界值（使用 saturating 操作避免溢出）
                                            if let Ok(zero) = Self::new(0) {
                                                boundary_candidates.push(0);
                                            }
                                            if let Ok(one) = Self::new(1) {
                                                boundary_candidates.push(1);
                                            }
                                            if let Ok(two) = Self::new(2) {
                                                boundary_candidates.push(2);
                                            }
                                            // 尝试添加 MAX-1 和 MIN+1
                                            if Self::MAX > Self::MIN {
                                                if let Ok(max_minus_one) = Self::new(Self::MAX.saturating_sub(1)) {
                                                    boundary_candidates.push(Self::MAX.saturating_sub(1));
                                                }
                                                if let Ok(min_plus_one) = Self::new(Self::MIN.saturating_add(1)) {
                                                    boundary_candidates.push(Self::MIN.saturating_add(1));
                                                }
                                            }

                                            // 范围边界值
                                            boundary_candidates.push(range_start);
                                            boundary_candidates.push(range_end);

                                            // 范围中点
                                            if range_end > range_start {
                                                let mid = range_start + (range_end - range_start) / 2;
                                                boundary_candidates.push(mid);
                                            }

                                            // 过滤：去重 + 不在禁止列表 + 符合约束
                                            let mut valid_boundaries: Vec<_> = boundary_candidates
                                                .into_iter()
                                                .filter(|&v| v >= range_start && v <= range_end)
                                                .filter(|&v| !Self::FORBIDDEN.contains(&v))
                                                .collect();

                                            // 去重
                                            valid_boundaries.sort_unstable();
                                            valid_boundaries.dedup();

                                            // 从有效边界值中随机选择
                                            if !valid_boundaries.is_empty() {
                                                *valid_boundaries.get(rng.gen_range(0..valid_boundaries.len())).unwrap()
                                            } else {
                                                // 如果没有有效边界值，回退到常规生成
                                                if range_start == range_end {
                                                    range_start
                                                } else {
                                                    rng.gen_range(range_start..=range_end)
                                                }
                                            }
                                        } else if let Some(multiple) = Self::MULTIPLE_OF {
                                            let min_multiple = if range_start >= 0 {
                                                (range_start + multiple - 1) / multiple
                                            } else {
                                                range_start / multiple
                                            };
                                            let max_multiple = range_end / multiple;

                                            if min_multiple <= max_multiple {
                                                let multiple_factor = if min_multiple == max_multiple {
                                                    min_multiple
                                                } else {
                                                    rng.gen_range(min_multiple..=max_multiple)
                                                };
                                                multiple_factor * multiple
                                            } else {
                                                if range_start == range_end {
                                                    range_start
                                                } else {
                                                    rng.gen_range(range_start..=range_end)
                                                }
                                            }
                                        } else if Self::ODD_ONLY {
                                            // 生成奇数值
                                            // 确保起始值是奇数
                                            let odd_start = if range_start % 2 == 0 {
                                                range_start + 1
                                            } else {
                                                range_start
                                            };

                                            // 确保结束值是奇数
                                            let odd_end = if range_end % 2 == 0 {
                                                range_end - 1
                                            } else {
                                                range_end
                                            };

                                            if odd_start <= odd_end {
                                                // 计算奇数个数
                                                let odd_count = (odd_end - odd_start) / 2 + 1;
                                                let random_index = rng.gen_range(0..odd_count);
                                                odd_start + random_index * 2
                                            } else {
                                                // 没有有效的奇数值，回退到范围生成
                                                if range_start == range_end {
                                                    range_start
                                                } else {
                                                    rng.gen_range(range_start..=range_end)
                                                }
                                            }
                                        } else {
                                            if range_start == range_end {
                                                range_start
                                            } else {
                                                rng.gen_range(range_start..=range_end)
                                            }
                                        };

                                        if Self::FORBIDDEN.contains(&random_value) {
                                            continue;
                                        }

                                        match Self::new(random_value) {
                                            Ok(instance) => return Ok(instance),
                                            Err(err) => {
                                                last_error = Some(err);
                                            }
                                        }
                                    }
                                    Err(#random_error_ident::exhausted(
                                        stringify!(#name),
                                        MAX_ATTEMPTS,
                                        last_error,
                                    ))
                                }
                            }
                        }
                    } else {
                        // 对于多字段元组结构体，为每个字段生成随机值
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
                                    Ok(Self(#(#field_initializers),*))
                                }
                            }
                        }
                    }
                }
                Fields::Unit => {
                    // 对于单元结构体，直接返回结构体
                    quote! {
                        impl #impl_generics #random_trait_ident for #name #ty_generics #where_clause {
                            type Output = Self;

                            fn random_with_rng<R: rand::Rng>(
                                _rng: &mut R,
                                _config: &#random_config_ident,
                            ) -> Result<Self::Output, #random_error_ident> {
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

/// 生成 RandomInstructionSequence trait 的实现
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
    let writable_csr_ident = quote!(::riscv_instruction_types::WritableCsr);

    quote! {
        impl #impl_generics #random_sequence_trait_ident for #name #ty_generics #where_clause {
            type Output = Self;

            fn random_sequence_with_rng<R: rand::Rng>(
                rng: &mut R,
                config: &#random_config_ident
            ) -> Result<InstructionSequence<Self::Output>, #random_error_ident> {
                // 生成主指令
                // BaseAddressRegister 类型会自动使用 MemConfig.register_number_range
                let main_instruction = <Self as #random_trait_ident>::random_with_rng(rng, config)?;

                let instruction_str = format!("{}", main_instruction);
                let instruction_trimmed = instruction_str.trim();

                // 生成前置指令序列
                let (pre_instructions, pc_label) = {
                    use rand::Rng;
                    use regex::Regex;

                    // 检查指令是否包含内存访问模式 (寄存器名)
                    // 有内存访问的指令格式化后会包含括号，如 "lw x1, 0(x2)" 或 "c.fsd f9, 0(x12)"
                    let memory_access_pattern = Regex::new(r"\([^)]*\b(sp|x\d+)\b[^)]*\)").unwrap();
                    let jalr_pattern =
                        Regex::new(r"^jalr\s+[^,]+,\s*[^()]*\((sp|x\d+)\)").unwrap();
                    let c_jr_pattern = Regex::new(r"^c\.jr\s+(sp|x\d+)\b").unwrap();
                    let c_jalr_pattern = Regex::new(r"^c\.jalr\s+(sp|x\d+)\b").unwrap();
                    let csr_rs1_pattern = Regex::new(r"^csrr(?:w|s|c)\s+[^,]+,\s+([a-z0-9_]+),\s+(x\d+)\b").unwrap();
                    let mut pre_instructions = Vec::new();

                    // 只有包含内存访问模式的指令才生成伪指令
                    if memory_access_pattern.is_match(instruction_trimmed) {
                        // 使用正则表达式提取括号内的寄存器
                        // 匹配括号内的 sp、x寄存器等
                        let register_in_parentheses_pattern = Regex::new(r"\([^)]*\b(sp|x\d+)\b[^)]*\)").unwrap();

                        for cap in register_in_parentheses_pattern.captures_iter(instruction_trimmed) {
                            if let Some(reg_match) = cap.get(1) {
                                let reg_name = reg_match.as_str();

                                // 从配置中获取随机值
                                let (min_val, max_val) = config.mem_config.register_ranges;
                                let random_value = if min_val == max_val {
                                    min_val as i64
                                } else {
                                    rng.gen_range(min_val as i64..=max_val as i64)
                                };

                                // 解析寄存器号
                                let reg_num = if reg_name == "sp" {
                                    2 // sp 是 x2
                                } else {
                                    reg_name[1..].parse::<u8>().unwrap_or(0)
                                };

                                if reg_num != 0 {
                                    if let Ok(target_reg) = IntegerRegister::new(reg_num) {
                                        pre_instructions.push(PseudoInstruction::LoadImmediate {
                                            rd: target_reg,
                                            immediate: random_value,
                                            purpose: ::riscv_instruction_types::LoadImmediatePurpose::BaseAddress,
                                        });
                                    }
                                }
                            }
                        }
                    }

                    // CSR 指令写入路径需要一个寄存器源，为其注入随机值
                    if let Some(csr_cap) = csr_rs1_pattern.captures(instruction_trimmed) {
                        let csr_name = csr_cap.get(1).map(|m| m.as_str());
                        let reg_name = csr_cap.get(2).map(|m| m.as_str());
                        if let (Some(csr_name), Some(reg_name)) = (csr_name, reg_name) {
                            if let Some(csr_variant) = #writable_csr_ident::from_name(csr_name) {
                                if let Ok(reg_num) = reg_name[1..].parse::<u8>() {
                                    if reg_num != 0 {
                                        if let Ok(target_reg) = IntegerRegister::new(reg_num) {
                                            let random_value = csr_variant.random_legal_value(rng) as i64;
                                            pre_instructions.push(PseudoInstruction::LoadImmediate {
                                                rd: target_reg,
                                                immediate: random_value,
                                                purpose: ::riscv_instruction_types::LoadImmediatePurpose::CsrValue,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Add linearized JALR/C.JR/C.JALR setup: rs1 := PC + next (label-based)
                    let pc_setup = if let Some(cap) = jalr_pattern.captures(instruction_trimmed) {
                        let reg_name = cap.get(1).map(|m| m.as_str()).unwrap_or("x0");
                        let reg_num = if reg_name == "sp" { 2 } else { reg_name[1..].parse::<u8>().unwrap_or(0) };
                        if reg_num != 0 {
                            Some(reg_num)
                        } else {
                            None
                        }
                    } else if let Some(cap) = c_jr_pattern.captures(instruction_trimmed) {
                        let reg_name = cap.get(1).map(|m| m.as_str()).unwrap_or("x0");
                        let reg_num = if reg_name == "sp" { 2 } else { reg_name[1..].parse::<u8>().unwrap_or(0) };
                        if reg_num != 0 {
                            Some(reg_num)
                        } else {
                            None
                        }
                    } else if let Some(cap) = c_jalr_pattern.captures(instruction_trimmed) {
                        let reg_name = cap.get(1).map(|m| m.as_str()).unwrap_or("x0");
                        let reg_num = if reg_name == "sp" { 2 } else { reg_name[1..].parse::<u8>().unwrap_or(0) };
                        if reg_num != 0 {
                            Some(reg_num)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let mut pc_label: Option<String> = None;
                    if let Some(reg_num) = pc_setup {
                        let label = format!(".Lriscv_jalr_{:016x}", rng.random::<u64>());
                        // Use lla to compute a PC-relative address without relying on fixed sizes.
                        pre_instructions.push(PseudoInstruction::Raw {
                            asm: format!("lla x{}, {}", reg_num, label),
                        });
                        pc_label = Some(label);
                    }

                    // 去除重复的前置指令（相同寄存器）；保留所有 Raw 指令顺序
                    if !pre_instructions.is_empty() {
                        use std::collections::HashSet;
                        let mut seen: HashSet<u8> = HashSet::new();
                        pre_instructions.retain(|instr| match instr {
                            PseudoInstruction::LoadImmediate { rd, .. } => seen.insert(rd.get()),
                            PseudoInstruction::LoadAddress { rd, .. } => seen.insert(rd.get()),
                            PseudoInstruction::LoadLabelAddress { rd, .. } => seen.insert(rd.get()),
                            PseudoInstruction::ReadFflags { rd } => seen.insert(rd.get()),
                            PseudoInstruction::Raw { .. } => true,
                        });
                    }

                    (pre_instructions, pc_label)
                };

                let post_instructions = {
                    use regex::Regex;

                    let mut post = Vec::new();
                    let fp_register_pattern =
                        Regex::new(r"\bf(?:[12][0-9]|3[01]|[0-9])\b").unwrap();

                    if let Some(label) = &pc_label {
                        post.push(PseudoInstruction::Raw { asm: format!("{}:", label) });
                    }

                    if config.capture_fflags && fp_register_pattern.is_match(&instruction_str) {
                        let target_reg = <::riscv_instruction_types::IntegerRegister as #random_trait_ident>::random_with_rng(rng, config)?;
                        post.push(PseudoInstruction::ReadFflags { rd: target_reg });
                    }

                    post
                };

                Ok(InstructionSequence::with_full_instructions(
                    pre_instructions,
                    main_instruction,
                    post_instructions,
                ))
            }
        }
    }
}
