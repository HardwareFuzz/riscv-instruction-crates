use super::CodeGenerator;
use proc_macro2::TokenStream;
use quote::quote;
use std::hash::{Hash, Hasher};

impl CodeGenerator {
    fn format_identifier_number(value: i64) -> String {
        if value < 0 {
            format!("Neg{}", value.abs())
        } else {
            value.to_string()
        }
    }

    fn forbidden_identifier_fragment(&self, values: &[i64]) -> String {
        if values.is_empty() {
            return String::new();
        }

        if values.windows(2).all(|pair| pair[1] == pair[0] + 1) {
            return format!(
                "ForbiddenRange{}To{}",
                Self::format_identifier_number(values[0]),
                Self::format_identifier_number(*values.last().unwrap())
            );
        }

        if values.len() <= 8 {
            return format!(
                "Forbidden{}",
                values
                    .iter()
                    .map(|value| Self::format_identifier_number(*value))
                    .collect::<Vec<_>>()
                    .join("_")
            );
        }

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        values.hash(&mut hasher);
        format!("ForbiddenSet{:016x}", hasher.finish())
    }

    pub fn get_register_base_type_from_operand_type(
        &self,
        operand_type: &riscv_instruction_parser::types::OperandType,
        bit_length: u8,
    ) -> &'static str {
        match operand_type {
            riscv_instruction_parser::types::OperandType::IntegerRegister => {
                // 根据位长度判断是否为压缩寄存器
                match bit_length {
                    3 => "CompressedIntegerRegister",
                    5 => "IntegerRegister",
                    _ => unreachable!("Invalid bit length for integer register: {}", bit_length),
                }
            }
            riscv_instruction_parser::types::OperandType::FloatingPointRegister => {
                // 根据位长度判断是否为压缩寄存器
                match bit_length {
                    3 => "CompressedFloatingPointRegister",
                    5 => "FloatingPointRegister",
                    _ => unreachable!(
                        "Invalid bit length for floating point register: {}",
                        bit_length
                    ),
                }
            }
            riscv_instruction_parser::types::OperandType::VectorRegister => "VectorRegister",
            _ => unreachable!("Invalid operand type for register"),
        }
    }

    /// 获取寄存器类型的显示格式
    pub fn get_register_display_format(&self, base_type: &str) -> &'static str {
        match base_type {
            "IntegerRegister" | "CompressedIntegerRegister" => "x{}",
            "FloatingPointRegister" | "CompressedFloatingPointRegister" => "f{}",
            "VectorRegister" => "v{}",
            _ => "x{}", // 默认使用整数寄存器格式
        }
    }

    /// 获取寄存器类型的友好名称
    pub fn get_register_type_name(&self, base_type: &str) -> &'static str {
        match base_type {
            "IntegerRegister" => "Integer register",
            "CompressedIntegerRegister" => "Compressed integer register",
            "FloatingPointRegister" => "Floating point register",
            "CompressedFloatingPointRegister" => "Compressed floating point register",
            "VectorRegister" => "Vector register",
            _ => "Register", // 默认名称
        }
    }

    /// 生成受限寄存器类型名称
    pub fn generate_restricted_register_type_name(
        &self,
        base_type: &str,
        operand_name: &str,
        restriction: &riscv_instruction_parser::types::OperandRestriction,
    ) -> String {
        let mut name_parts = vec![format!("Restricted{}", base_type)];

        // 添加操作数名称以区分不同用途的寄存器
        let operand_name_capitalized = operand_name
            .chars()
            .next()
            .unwrap()
            .to_uppercase()
            .collect::<String>()
            + &operand_name[1..];
        name_parts.push(operand_name_capitalized);

        // 添加限制条件到类型名
        if let Some(multiple) = restriction.multiple_of {
            name_parts.push(format!("Mul{}", multiple));
        }
        if let Some((min, max)) = restriction.min_max {
            // 处理负数，将负号替换为Neg
            let min_str = if min < 0 {
                format!("Neg{}", min.abs())
            } else {
                min.to_string()
            };
            let max_str = if max < 0 {
                format!("Neg{}", max.abs())
            } else {
                max.to_string()
            };
            name_parts.push(format!("Range{}To{}", min_str, max_str));
        }
        if !restriction.forbidden_values.is_empty() {
            name_parts.push(self.forbidden_identifier_fragment(&restriction.forbidden_values));
        }
        if restriction.odd_only.unwrap_or(false) {
            name_parts.push("OddOnly".to_string());
        }

        name_parts.join("")
    }

    /// 生成受限立即数类型名称
    pub fn generate_restricted_immediate_type_name(
        &self,
        operand_type: &riscv_instruction_parser::types::OperandType,
        operand_name: &str,
        bit_length: u8,
        restriction: &riscv_instruction_parser::types::OperandRestriction,
    ) -> String {
        let mut name_parts = vec![format!("Restricted")];

        // 基础类型
        let base_type = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger => "UImmediate",
            riscv_instruction_parser::types::OperandType::SignedInteger => match operand_name {
                "nzimm" => "NZImmediate",
                _ => "Immediate",
            },
            riscv_instruction_parser::types::OperandType::ShiftAmount => "ShiftAmount",
            riscv_instruction_parser::types::OperandType::CompressedSignedImmediate => {
                "CompressedImmediate"
            }
            riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate => {
                "CompressedUImmediate"
            }
            riscv_instruction_parser::types::OperandType::LinearBranchImmediate => {
                "LinearBranchImmediate"
            }
            riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate => {
                "LinearCompressedBranchImmediate"
            }
            riscv_instruction_parser::types::OperandType::LinearJalrImmediate => {
                "LinearJalrImmediate"
            }
            riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => {
                "VectorUImmediate"
            }
            riscv_instruction_parser::types::OperandType::VectorSignedImmediate => {
                "VectorImmediate"
            }
            _ => unreachable!("Invalid operand type for immediate"),
        };
        name_parts.push(base_type.to_string());
        name_parts.push(format!("{}", bit_length));

        // 添加限制条件到类型名
        if let Some(multiple) = restriction.multiple_of {
            name_parts.push(format!("Mul{}", multiple));
        }
        if let Some((min, max)) = restriction.min_max {
            // 处理负数，将负号替换为Neg
            let min_str = if min < 0 {
                format!("Neg{}", min.abs())
            } else {
                min.to_string()
            };
            let max_str = if max < 0 {
                format!("Neg{}", max.abs())
            } else {
                max.to_string()
            };
            name_parts.push(format!("Range{}To{}", min_str, max_str));
        }
        if !restriction.forbidden_values.is_empty() {
            name_parts.push(self.forbidden_identifier_fragment(&restriction.forbidden_values));
        }
        if restriction.odd_only.unwrap_or(false) {
            name_parts.push("OddOnly".to_string());
        }

        // 不再在名称中添加 MemAware 后缀，而是通过泛型参数来区分
        name_parts.join("")
    }

    /// 生成受限寄存器类型定义
    pub fn generate_restricted_register_type_def(
        &self,
        base_type: &str,
        operand_name: &str,
        restriction: &riscv_instruction_parser::types::OperandRestriction,
    ) -> TokenStream {
        let type_name = syn::Ident::new(
            &self.generate_restricted_register_type_name(base_type, operand_name, restriction),
            proc_macro2::Span::call_site(),
        );

        let display_format = self.get_register_display_format(base_type);
        let register_name = self.get_register_type_name(base_type);

        // 设置默认的 min 和 max 值
        let (min_str, max_str) = if let Some((min, max)) = restriction.min_max {
            (min.to_string(), max.to_string())
        } else {
            match base_type {
                "IntegerRegister" | "FloatingPointRegister" => ("0".to_string(), "31".to_string()),
                "CompressedIntegerRegister" | "CompressedFloatingPointRegister" => {
                    ("8".to_string(), "15".to_string())
                }
                _ => ("0".to_string(), "31".to_string()),
            }
        };

        let mut attrs = vec![
            quote! { min = #min_str },
            quote! { max = #max_str },
            quote! { name = #register_name },
            quote! { display = #display_format },
        ];

        if let Some(multiple) = restriction.multiple_of {
            let multiple_str = multiple.to_string();
            attrs.push(quote! { multiple_of = #multiple_str });
        }

        if !restriction.forbidden_values.is_empty() {
            let forbidden_str = restriction
                .forbidden_values
                .iter()
                .map(|v| format!("{}u8", v))
                .collect::<Vec<_>>()
                .join(",");
            attrs.push(quote! { forbidden = #forbidden_str });
        }

        if restriction.odd_only.unwrap_or(false) {
            attrs.push(quote! { odd_only = "true" });
        }

        let doc_comment = format!(
            "{} for {} with constraints: {:?}",
            register_name, operand_name, restriction
        );

        quote! {
            #[doc = #doc_comment]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue, DeriveRandom)]
            #[validated(#(#attrs),*)]
            pub struct #type_name(u8);

            impl MemoryAware for #type_name {
                fn is_memory_aware() -> bool { false }
            }
        }
    }

    /// 生成受限立即数类型定义
    pub fn generate_restricted_immediate_type_def(
        &self,
        operand_type: &riscv_instruction_parser::types::OperandType,
        operand_name: &str,
        bit_length: u8,
        restriction: &riscv_instruction_parser::types::OperandRestriction,
        is_memory_aware: bool,
    ) -> TokenStream {
        let type_name = syn::Ident::new(
            &self.generate_restricted_immediate_type_name(
                operand_type,
                operand_name,
                bit_length,
                restriction,
            ),
            proc_macro2::Span::call_site(),
        );

        let inner_type = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger
            | riscv_instruction_parser::types::OperandType::ShiftAmount
            | riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate
            | riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => {
                quote! { u32 }
            }
            riscv_instruction_parser::types::OperandType::SignedInteger
            | riscv_instruction_parser::types::OperandType::CompressedSignedImmediate
            | riscv_instruction_parser::types::OperandType::LinearBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearJalrImmediate
            | riscv_instruction_parser::types::OperandType::VectorSignedImmediate => {
                quote! { i32 }
            }
            _ => unreachable!("Invalid operand type for immediate"),
        };

        let (min_str, max_str) = if let Some((min, max)) = restriction.min_max {
            (min.to_string(), max.to_string())
        } else {
            match operand_type {
                riscv_instruction_parser::types::OperandType::UnsignedInteger
                | riscv_instruction_parser::types::OperandType::ShiftAmount
                | riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate
                | riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => (
                    "0".to_string(),
                    format!("((1u64 << {}) - 1) as u32", bit_length),
                ),
                riscv_instruction_parser::types::OperandType::SignedInteger
                | riscv_instruction_parser::types::OperandType::CompressedSignedImmediate
                | riscv_instruction_parser::types::OperandType::LinearBranchImmediate
                | riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate
                | riscv_instruction_parser::types::OperandType::LinearJalrImmediate
                | riscv_instruction_parser::types::OperandType::VectorSignedImmediate => (
                    format!("-(1i32 << ({} - 1))", bit_length),
                    format!("(1i32 << ({} - 1)) - 1", bit_length),
                ),
                _ => unreachable!("Invalid operand type for immediate"),
            }
        };

        let mut attrs = vec![
            quote! { min = #min_str },
            quote! { max = #max_str },
            quote! { name = #operand_name },
        ];

        if let Some(multiple) = restriction.multiple_of {
            let multiple_str = multiple.to_string();
            attrs.push(quote! { multiple_of = #multiple_str });
        }

        if !restriction.forbidden_values.is_empty() {
            let forbidden_str = restriction
                .forbidden_values
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",");
            attrs.push(quote! { forbidden = #forbidden_str });
        }

        if restriction.odd_only.unwrap_or(false) {
            attrs.push(quote! { odd_only = "true" });
        }

        let doc_comment = format!(
            "Restricted {} with bit length {}, constraints: {:?}, memory aware: {}",
            operand_name, bit_length, restriction, is_memory_aware
        );

        let base_min = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger
            | riscv_instruction_parser::types::OperandType::ShiftAmount
            | riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate
            | riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => {
                if let Some((min, _)) = restriction.min_max {
                    quote! { #min as u64 }
                } else {
                    quote! { 0u64 }
                }
            }
            riscv_instruction_parser::types::OperandType::SignedInteger
            | riscv_instruction_parser::types::OperandType::CompressedSignedImmediate
            | riscv_instruction_parser::types::OperandType::LinearBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearJalrImmediate
            | riscv_instruction_parser::types::OperandType::VectorSignedImmediate => {
                if let Some((min, _)) = restriction.min_max {
                    quote! { #min as i64 }
                } else {
                    quote! { (-(1i64 << (#bit_length - 1))) }
                }
            }
            _ => unreachable!("Invalid operand type for immediate"),
        };

        let base_max = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger
            | riscv_instruction_parser::types::OperandType::ShiftAmount
            | riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate
            | riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => {
                if let Some((_, max)) = restriction.min_max {
                    quote! { #max as u64 }
                } else {
                    quote! { ((1u64 << #bit_length) - 1) }
                }
            }
            riscv_instruction_parser::types::OperandType::SignedInteger
            | riscv_instruction_parser::types::OperandType::CompressedSignedImmediate
            | riscv_instruction_parser::types::OperandType::LinearBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate
            | riscv_instruction_parser::types::OperandType::LinearJalrImmediate
            | riscv_instruction_parser::types::OperandType::VectorSignedImmediate => {
                if let Some((_, max)) = restriction.min_max {
                    quote! { #max as i64 }
                } else {
                    quote! { ((1i64 << (#bit_length - 1)) - 1) }
                }
            }
            _ => unreachable!("Invalid operand type for immediate"),
        };

        let mutation_impl = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return false;
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return false;
                        }
                        let candidate = sample_unsigned_value(rng, min_u, max_u, #bit_length);
                        self.set(candidate as u32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::ShiftAmount => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return false;
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return false;
                        }
                        let candidate = sample_shamt_value(rng, min_u, max_u, #bit_length);
                        self.set(candidate as u32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::SignedInteger => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        let candidate = sample_signed_value(rng, min_val, max_val, #bit_length);
                        self.set(candidate as i32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::CompressedSignedImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        let candidate = sample_compressed_signed_immediate(rng, min_val, max_val, #bit_length);
                        self.set(candidate as i32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return false;
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return false;
                        }
                        let candidate = sample_compressed_unsigned_immediate(rng, min_u, max_u, #bit_length);
                        self.set(candidate as u32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::LinearBranchImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> bool {
                        self.set(4).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate => {
                quote! {
                    impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                        fn mutate_numeric_operands<R: rand::Rng>(
                            &mut self,
                            _rng: &mut R,
                            _config: &RandomConfig,
                        ) -> bool {
                            self.set(2).is_ok()
                        }
                    }
                }
            }
            riscv_instruction_parser::types::OperandType::LinearJalrImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> bool {
                        self.set(0).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return false;
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return false;
                        }
                        let candidate = sample_vector_unsigned_immediate(rng, min_u, max_u, #bit_length);
                        self.set(candidate as u32).is_ok()
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::VectorSignedImmediate => quote! {
                impl<const MEM_AWARE: bool> NumericOperandMutation for #type_name<MEM_AWARE> {
                    fn mutate_numeric_operands<R: rand::Rng>(
                        &mut self,
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> bool {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        let candidate = sample_vector_signed_immediate(rng, min_val, max_val, #bit_length);
                        self.set(candidate as i32).is_ok()
                    }
                }
            },
            _ => unreachable!("Invalid operand type for immediate"),
        };

        let random_impl = match operand_type {
            riscv_instruction_parser::types::OperandType::UnsignedInteger => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                "configured max is negative",
                            ));
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_u, max_u),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_unsigned_value(rng, min_u, max_u, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as u32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as u32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as u32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::ShiftAmount => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                "configured max is negative",
                            ));
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_u, max_u),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_shamt_value(rng, min_u, max_u, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as u32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as u32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as u32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::SignedInteger => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if min_val > max_val {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_val, max_val),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_signed_value(rng, min_val, max_val, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as i32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as i32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as i32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::LinearBranchImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        #type_name::new(4).map_err(|err| {
                            RandomGenerationError::new(stringify!(#type_name), err)
                        })
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::LinearCompressedBranchImmediate => {
                quote! {
                    impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                        type Output = Self;

                        fn random_with_rng<R: rand::Rng>(
                            _rng: &mut R,
                            _config: &RandomConfig,
                        ) -> Result<Self::Output, RandomGenerationError> {
                            #type_name::new(2).map_err(|err| {
                                RandomGenerationError::new(stringify!(#type_name), err)
                            })
                        }
                    }
                }
            }
            riscv_instruction_parser::types::OperandType::LinearJalrImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        _rng: &mut R,
                        _config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        #type_name::new(0).map_err(|err| {
                            RandomGenerationError::new(stringify!(#type_name), err)
                        })
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::CompressedSignedImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if min_val > max_val {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_val, max_val),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate =
                                sample_compressed_signed_immediate(rng, min_val, max_val, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as i32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as i32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as i32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::CompressedUnsignedImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                "configured max is negative",
                            ));
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_u, max_u),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_compressed_unsigned_immediate(
                                rng,
                                min_u,
                                max_u,
                                #bit_length,
                            );
                            if Self::FORBIDDEN.contains(&(candidate as u32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as u32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as u32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::VectorUnsignedImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min as i64, #base_max as i64);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if max_val < 0 {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                "configured max is negative",
                            ));
                        }
                        let min_u = min_val.max(0) as u64;
                        let max_u = max_val as u64;
                        if min_u > max_u {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_u, max_u),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_vector_unsigned_immediate(rng, min_u, max_u, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as u32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as u32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as u32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            riscv_instruction_parser::types::OperandType::VectorSignedImmediate => quote! {
                impl<const MEM_AWARE: bool> Random for #type_name<MEM_AWARE> {
                    type Output = Self;

                    fn random_with_rng<R: rand::Rng>(
                        rng: &mut R,
                        config: &RandomConfig,
                    ) -> Result<Self::Output, RandomGenerationError> {
                        let (mut min_val, mut max_val) = (#base_min, #base_max);
                        if MEM_AWARE {
                            let (cfg_min, cfg_max) = config.mem_config.immediate_ranges;
                            if cfg_min > min_val {
                                min_val = cfg_min;
                            }
                            if cfg_max < max_val {
                                max_val = cfg_max;
                            }
                        }
                        if min_val > max_val {
                            return Err(RandomGenerationError::new(
                                stringify!(#type_name),
                                format!("invalid combined range [{}, {}]", min_val, max_val),
                            ));
                        }

                        const MAX_ATTEMPTS: usize = 10000;
                        let mut last_error: Option<String> = None;
                        for _ in 0..MAX_ATTEMPTS {
                            let candidate = sample_vector_signed_immediate(rng, min_val, max_val, #bit_length);
                            if Self::FORBIDDEN.contains(&(candidate as i32)) {
                                continue;
                            }
                            if Self::ODD_ONLY && candidate % 2 == 0 {
                                continue;
                            }
                            if let Some(multiple) = Self::MULTIPLE_OF {
                                if multiple != 0 && (candidate as i32) % multiple != 0 {
                                    continue;
                                }
                            }
                            match Self::new(candidate as i32) {
                                Ok(value) => return Ok(value),
                                Err(err) => last_error = Some(err),
                            }
                        }

                        Err(RandomGenerationError::exhausted(
                            stringify!(#type_name),
                            MAX_ATTEMPTS,
                            last_error,
                        ))
                    }
                }
            },
            _ => unreachable!("Invalid operand type for immediate"),
        };

        // 为受限类型添加泛型参数，并使用 impl 来指定 MemoryAware
        quote! {
            #[doc = #doc_comment]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, DeriveValidatedValue)]
            #[validated(#(#attrs),*)]
            pub struct #type_name<const MEM_AWARE: bool = false>(#inner_type);

            impl<const MEM_AWARE: bool> MemoryAware for #type_name<MEM_AWARE> {
                fn is_memory_aware() -> bool { MEM_AWARE }
            }

            #random_impl
            #mutation_impl
        }
    }
}
