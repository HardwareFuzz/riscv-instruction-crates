#[macro_export]
macro_rules! generate_assemble_march {
    () => {
        use riscv_instruction_types::CsrConfig as TypesCsrConfig;
        use std::collections::BTreeSet;

        #[derive(Default)]
        struct CsrDomainFlags {
            supervisor: bool,
            hypervisor: bool,
            virtual_supervisor: bool,
            rnmi: bool,
            floating: bool,
            vector: bool,
            debug: bool,
        }

        impl CsrDomainFlags {
            fn finalize(mut self) -> TypesCsrConfig {
                if self.hypervisor {
                    self.supervisor = true;
                    self.virtual_supervisor = true;
                }
                TypesCsrConfig {
                    enable_machine_csrs: true,
                    enable_supervisor_csrs: self.supervisor,
                    enable_hypervisor_csrs: self.hypervisor,
                    enable_virtual_supervisor_csrs: self.virtual_supervisor,
                    enable_rnmi_csrs: self.rnmi,
                    enable_floating_csrs: self.floating,
                    enable_vector_csrs: self.vector,
                    enable_debug_csrs: self.debug,
                }
            }
        }

        /// 将收集到的扩展组件组装成最终的 march 字符串。
        fn assemble_march(
            base: &str,
            mut std_exts: BTreeSet<char>,
            other_exts: BTreeSet<String>,
        ) -> String {
            // 如果没有指定任何扩展，则返回仅包含基础整数指令集 'i' 的字符串。
            if std_exts.is_empty() && other_exts.is_empty() {
                return format!("{}i", base);
            }

            // 如果指定了任何其他扩展，则基础的 'i' 扩展是必须的。
            std_exts.insert('i');

            // 按照规范顺序（IMAFDQCV）构建标准扩展部分。
            let mut std_str = String::new();
            let canonical_order = "imafdqcv";

            for ext_char in canonical_order.chars() {
                if std_exts.remove(&ext_char) {
                    std_str.push(ext_char);
                }
            }
            // 附加任何在规范顺序之外但在集合中的标准扩展（按字母顺序）。
            for ext_char in std_exts {
                std_str.push(ext_char);
            }

            let mut result = format!("{}{}", base, std_str);

            // 附加所有其他扩展，用下划线分隔。BTreeSet 保证了它们是按字母顺序排列的。
            if !other_exts.is_empty() {
                let other_str = other_exts.into_iter().collect::<Vec<String>>().join("_");
                result.push('_');
                result.push_str(&other_str);
            }

            result
        }

        fn insert_other_exts(other_exts: &mut BTreeSet<String>, extensions: &[&str]) {
            for extension in extensions {
                other_exts.insert((*extension).to_string());
            }
        }

        fn apply_extension_to_march(
            ext_name: &str,
            xlen: u32,
            std_exts: &mut BTreeSet<char>,
            other_exts: &mut BTreeSet<String>,
        ) {
            match ext_name {
                "I" => {
                    std_exts.insert('i');
                    if xlen == 32 {
                        insert_other_exts(other_exts, &["zilsd"]);
                    }
                }
                "M" => {
                    std_exts.insert('m');
                }
                "A" => {
                    std_exts.insert('a');
                }
                "F" => {
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfa"]);
                }
                "D" => {
                    std_exts.insert('d');
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfa"]);
                }
                "Q" => {
                    std_exts.insert('q');
                    std_exts.insert('d');
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfa", "zfhmin"]);
                }
                "C" => {
                    std_exts.insert('c');
                    if xlen == 32 {
                        insert_other_exts(other_exts, &["zclsd"]);
                    }
                }
                "V" => {
                    std_exts.insert('v');
                }
                "H" => {
                    insert_other_exts(other_exts, &["h"]);
                }
                "B" => {
                    insert_other_exts(other_exts, &["zba", "zbb", "zbc", "zbs"]);
                }
                "Zaamo" => {
                    std_exts.insert('a');
                    insert_other_exts(other_exts, &["zaamo"]);
                }
                "Zalrsc" => {
                    std_exts.insert('a');
                }
                "Zacas" => {
                    std_exts.insert('a');
                    insert_other_exts(other_exts, &["zacas"]);
                }
                "Zabha" => {
                    std_exts.insert('a');
                    insert_other_exts(other_exts, &["zabha", "zacas"]);
                }
                "Zcb" => {
                    std_exts.insert('c');
                    std_exts.insert('m');
                    insert_other_exts(other_exts, &["zcb", "zbb"]);
                    if xlen == 64 {
                        insert_other_exts(other_exts, &["zba"]);
                    }
                }
                "Zcmp" => {
                    std_exts.insert('c');
                    insert_other_exts(other_exts, &["zcmp"]);
                }
                "Zcmt" => {
                    std_exts.insert('c');
                    insert_other_exts(other_exts, &["zcmt"]);
                }
                "Zcmop" => {
                    std_exts.insert('c');
                    insert_other_exts(other_exts, &["zcmop"]);
                    if xlen == 32 {
                        std_exts.insert('a');
                        insert_other_exts(other_exts, &["zacas"]);
                    }
                }
                "Zcd" => {
                    std_exts.insert('c');
                    std_exts.insert('d');
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zcd"]);
                }
                "Zcf" => {
                    std_exts.insert('c');
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zcf"]);
                }
                "S" | "Sdext" => {}
                "Zalasr" => {
                    std_exts.insert('a');
                    insert_other_exts(other_exts, &["zalasr"]);
                }
                "Zilsd" => {
                    insert_other_exts(other_exts, &["zilsd"]);
                }
                "Smrnmi" => {
                    insert_other_exts(other_exts, &["smrnmi"]);
                }
                "Zfh" => {
                    std_exts.insert('d');
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfh", "zfa"]);
                }
                "Zfa" => {
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfa"]);
                }
                "Zfbfmin" => {
                    std_exts.insert('f');
                    insert_other_exts(other_exts, &["zfbfmin"]);
                }
                "Zicbop" => {
                    insert_other_exts(other_exts, &["zicbop"]);
                }
                "Svinval" => {
                    insert_other_exts(other_exts, &["svinval"]);
                }
                "Smdbltrp" => {
                    insert_other_exts(other_exts, &["smdbltrp", "smctr"]);
                }
                "Zihintntl" => {
                    std_exts.insert('c');
                    insert_other_exts(other_exts, &["zihintntl"]);
                }
                "Zihintpause" => {
                    insert_other_exts(other_exts, &["zihintpause"]);
                }
                "Zkn" => {
                    insert_other_exts(other_exts, &["zkn"]);
                }
                _ if ext_name.starts_with("Zv") || ext_name.starts_with("Zve") => {
                    std_exts.insert('v');
                    if matches!(ext_name, "Zvfbfmin" | "Zvfbfwma") {
                        std_exts.insert('f');
                    }
                    other_exts.insert(ext_name.to_ascii_lowercase());
                }
                _ => {
                    other_exts.insert(ext_name.to_ascii_lowercase());
                }
            }
        }

        fn apply_extension_to_csr_flags(ext_name: &str, flags: &mut CsrDomainFlags) {
            match ext_name {
                "S" | "Svinval" | "Smdbltrp" => {
                    flags.supervisor = true;
                }
                "Sdext" => {
                    flags.supervisor = true;
                    flags.debug = true;
                }
                "H" => {
                    flags.hypervisor = true;
                }
                "Smrnmi" => {
                    flags.rnmi = true;
                }
                "F" | "D" | "Q" | "Zfh" | "Zfa" | "Zfbfmin" => {
                    flags.floating = true;
                }
                _ if ext_name == "V"
                    || ext_name.starts_with("Zv")
                    || ext_name.starts_with("Zve") =>
                {
                    flags.vector = true;
                }
                _ => {}
            }
        }

        fn build_march_from_extensions<T: std::fmt::Display>(
            base: &str,
            xlen: u32,
            extensions: &[T],
        ) -> String {
            if extensions.is_empty() {
                return format!("{}i", base);
            }

            let mut std_exts = BTreeSet::new();
            let mut other_exts = BTreeSet::new();

            for ext in extensions {
                let ext_name = ext.to_string();
                apply_extension_to_march(&ext_name, xlen, &mut std_exts, &mut other_exts);
            }

            assemble_march(base, std_exts, other_exts)
        }

        fn csr_config_from_extensions<T: std::fmt::Display>(extensions: &[T]) -> TypesCsrConfig {
            let mut flags = CsrDomainFlags::default();

            for ext in extensions {
                let ext_name = ext.to_string();
                apply_extension_to_csr_flags(&ext_name, &mut flags);
            }

            flags.finalize()
        }

        /// 根据给定的 RV32Extensions 向量构建一个 RISC-V march 字符串。
        pub fn build_rv32_march(extensions: &[RV32Extensions]) -> String {
            build_march_from_extensions("rv32", 32, extensions)
        }

        /// 根据 RV32 扩展集合推导需要启用的 CSR 域配置。
        pub fn csr_config_from_rv32_extensions(extensions: &[RV32Extensions]) -> TypesCsrConfig {
            csr_config_from_extensions(extensions)
        }

        /// 根据给定的 RV64Extensions 向量构建一个 RISC-V march 字符串。
        pub fn build_rv64_march(extensions: &[RV64Extensions]) -> String {
            build_march_from_extensions("rv64", 64, extensions)
        }

        /// 根据 RV64 扩展集合推导需要启用的 CSR 域配置。
        pub fn csr_config_from_rv64_extensions(extensions: &[RV64Extensions]) -> TypesCsrConfig {
            csr_config_from_extensions(extensions)
        }
    };
}

#[cfg(test)]
mod tests {
    use std::fmt;

    #[derive(Clone, Copy)]
    pub(crate) enum RV32Extensions {
        Dummy,
    }

    impl fmt::Display for RV32Extensions {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Dummy => write!(f, "I"),
            }
        }
    }

    #[derive(Clone, Copy)]
    pub(crate) enum RV64Extensions {
        Dummy,
    }

    impl fmt::Display for RV64Extensions {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Dummy => write!(f, "I"),
            }
        }
    }

    crate::generate_assemble_march!();

    #[derive(Clone, Copy)]
    enum FakeMarchExtension {
        WeirdVector,
    }

    impl fmt::Display for FakeMarchExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::WeirdVector => write!(f, "Zve32x-test"),
            }
        }
    }

    impl fmt::Debug for FakeMarchExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::WeirdVector => write!(f, "Zve32x_test"),
            }
        }
    }

    #[derive(Clone, Copy)]
    enum FakeCsrExtension {
        DebugSupervisor,
    }

    impl fmt::Display for FakeCsrExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::DebugSupervisor => write!(f, "Sdext"),
            }
        }
    }

    impl fmt::Debug for FakeCsrExtension {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::DebugSupervisor => write!(f, "Sdext_sanitized"),
            }
        }
    }

    fn build_fake_march(extensions: &[FakeMarchExtension]) -> String {
        build_march_from_extensions("rv32", 32, extensions)
    }

    fn build_fake_csr_config(
        extensions: &[FakeCsrExtension],
    ) -> riscv_instruction_types::CsrConfig {
        csr_config_from_extensions(extensions)
    }

    #[test]
    fn build_march_from_extensions_uses_display_names() {
        assert_eq!(
            build_fake_march(&[FakeMarchExtension::WeirdVector]),
            "rv32iv_zve32x-test"
        );
    }

    #[test]
    fn csr_config_from_extensions_uses_display_names() {
        let config = build_fake_csr_config(&[FakeCsrExtension::DebugSupervisor]);

        assert!(config.enable_machine_csrs);
        assert!(config.enable_supervisor_csrs);
        assert!(config.enable_debug_csrs);
    }

    #[test]
    fn generated_wrapper_functions_smoke_test() {
        assert_eq!(build_rv32_march(&[RV32Extensions::Dummy]), "rv32i_zilsd");
        assert_eq!(build_rv64_march(&[RV64Extensions::Dummy]), "rv64i");

        let rv32_csr = csr_config_from_rv32_extensions(&[RV32Extensions::Dummy]);
        let rv64_csr = csr_config_from_rv64_extensions(&[RV64Extensions::Dummy]);

        assert!(rv32_csr.enable_machine_csrs);
        assert!(rv64_csr.enable_machine_csrs);
        assert!(!rv32_csr.enable_supervisor_csrs);
        assert!(!rv64_csr.enable_supervisor_csrs);
    }
}
