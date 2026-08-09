//! Normalize RISC-V Unified Database YAML into reproducible workspace assets.
//!
//! The parser is both a library and the implementation behind the
//! `riscv-instruction-parser` binary. Its pipeline is intentionally ordered:
//!
//! 1. [`parser`] reads instruction definitions and upstream extension metadata.
//! 2. [`instruction_fixer`] applies explicit, audited normalization rules.
//! 3. [`floating_point`] annotates scalar floating-point operand formats.
//! 4. [`memory_access`] derives exact footprints and concurrency semantics.
//! 5. [`csr_catalog`] and [`extension_catalog`] preserve the same upstream Git
//!    identity as the instruction catalog.
//!
//! The resulting JSON files are consumed at compile time by
//! `riscv-instruction-macros` and embedded by `riscv-instruction-scanner`.
//! Running the parser requires a real Git checkout of Unified DB so the output
//! cannot lose its source revision.
//!
//! # Command-line use
//!
//! From the workspace root:
//!
//! ```text
//! cargo run -p riscv-instruction-parser -- \
//!   assets/riscv-unified-db target/generated-catalog
//! ```
//!
//! The first argument is the Unified DB checkout; the optional second argument
//! is the output directory. Omitting them uses `assets/riscv-unified-db` and
//! `assets` respectively.
//!
//! # Library use
//!
//! ```no_run
//! use riscv_instruction_parser::{
//!     memory_access::with_memory_access_info,
//!     parser::parse_insts_from_riscv_unified_db,
//! };
//!
//! let instructions = parse_insts_from_riscv_unified_db("assets/riscv-unified-db")?;
//! let (instructions, memory_count) = with_memory_access_info(instructions);
//! assert!(memory_count <= instructions.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![deny(rustdoc::broken_intra_doc_links)]

pub mod csr_catalog;
pub mod extension_catalog;
mod extension_requirements;
pub mod floating_point;
pub mod instruction_fixer;
mod instruction_semantics;
pub mod memory_access;
pub mod operand_extractor;
pub(crate) mod operand_inference;
pub mod parser;

#[cfg(test)]
mod tests {
    use super::memory_access::with_memory_access_info;
    use super::parser::parse_insts_from_riscv_unified_db;
    use riscv_instruction_schema::{
        AtomicResultSemantics, ISABase, Instruction, MemoryAccessKind, MemoryConcurrencyClass,
    };
    use std::{
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn memory_access_annotation_covers_expected_instructions()
    -> Result<(), Box<dyn std::error::Error>> {
        // --- File-loading section, same as before ---
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let candidates = [
            "assets/riscv_instructions.json",
            "../assets/riscv_instructions.json",
            "../../assets/riscv_instructions.json",
        ];
        let mut found_path = None;
        for rel in candidates.iter() {
            let p = Path::new(manifest_dir).join(rel);
            if p.exists() {
                found_path = Some(p);
                break;
            }
        }
        let path = found_path.ok_or_else(|| {
            let tried = candidates
                .iter()
                .map(|r| format!("{}", Path::new(manifest_dir).join(r).display()))
                .collect::<Vec<_>>()
                .join(" | ");
            format!("未找到 riscv_instructions.json，尝试的路径: {}", tried)
        })?;
        let data = std::fs::read_to_string(&path)?;
        let instructions: Vec<Instruction> = serde_json::from_str(&data)?;
        let (new_instructions, mem_instruction_count) = with_memory_access_info(instructions);

        // Frozen catalog snapshot: the exact count is stronger than a loose
        // lower-bound check and avoids flooding `--nocapture` output with all
        // catalog rows. Representative shape assertions below explain a
        // failure more precisely than a printed table.
        assert_eq!(mem_instruction_count, 587);
        let access_count = |expected: MemoryAccessKind| {
            new_instructions
                .iter()
                .filter_map(|instruction| instruction.memory_access.as_ref())
                .filter(|memory| memory.access == expected)
                .count()
        };
        assert_eq!(
            new_instructions
                .iter()
                .filter_map(|instruction| instruction.memory_access.as_ref())
                .filter(|memory| matches!(memory.access, MemoryAccessKind::Fixed { .. }))
                .count(),
            270
        );
        assert_eq!(access_count(MemoryAccessKind::Vector), 310);
        assert_eq!(access_count(MemoryAccessKind::CacheBlock), 4);
        assert_eq!(access_count(MemoryAccessKind::Prefetch), 3);

        let concurrency_count = |expected: MemoryConcurrencyClass| {
            new_instructions
                .iter()
                .filter(|instruction| instruction.memory_access.is_some())
                .filter_map(|instruction| instruction.semantics.concurrency.as_ref())
                .filter(|semantics| semantics.class == expected)
                .count()
        };
        assert_eq!(concurrency_count(MemoryConcurrencyClass::PlainLoad), 227);
        assert_eq!(concurrency_count(MemoryConcurrencyClass::PlainStore), 155);
        assert!(new_instructions.iter().all(|instruction| {
            instruction.memory_access.is_none() || instruction.semantics.concurrency.is_some()
        }));

        let lw_inst = new_instructions.iter().find(|i| i.name == "lw").unwrap();
        assert_eq!(
            lw_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_operand,
            Some("xs1".to_string())
        );
        assert_eq!(
            lw_inst.memory_access.as_ref().unwrap().offset_operand,
            Some("imm".to_string())
        );

        for (name, bytes, scale, zext32) in [
            ("lxw", 4, 0, false),
            ("lxsd", 8, 3, false),
            ("lxsuwb", 1, 0, true),
        ] {
            let instruction = new_instructions
                .iter()
                .find(|instruction| instruction.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            let memory = instruction
                .memory_access
                .as_ref()
                .unwrap_or_else(|| panic!("missing memory metadata for {name}"));
            assert_eq!(memory.base_register_operand.as_deref(), Some("xs2"));
            assert_eq!(memory.index_register_operand.as_deref(), Some("xs1"));
            assert_eq!(memory.index_scale_log2, scale);
            assert_eq!(memory.index_zero_extend_32, zext32);
            assert_eq!(memory.access, MemoryAccessKind::Fixed { bytes });
        }

        let c_lwsp_inst = new_instructions
            .iter()
            .find(|i| i.name == "c.lwsp")
            .unwrap();
        assert_eq!(
            c_lwsp_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_fixed,
            Some("sp".to_string())
        );
        assert_eq!(
            c_lwsp_inst.memory_access.as_ref().unwrap().offset_operand,
            Some("uimm".to_string())
        );

        for (name, operand) in [
            ("ld", "xd"),
            ("sd", "xs2"),
            ("c.ld", "xd"),
            ("c.sd", "xs2"),
            ("c.ldsp", "xd"),
            ("c.sdsp", "xs2"),
        ] {
            let instruction = new_instructions
                .iter()
                .find(|instruction| instruction.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert!(
                instruction.isa_bases.contains(&ISABase::RV32),
                "{name} must retain its RV32 Zilsd/Zclsd form"
            );
            let concurrency = instruction
                .semantics
                .concurrency
                .as_ref()
                .unwrap_or_else(|| panic!("missing concurrency semantics for {name}"));
            assert_eq!(concurrency.register_spans[&ISABase::RV32][operand], 2);
            if name.contains("ld") {
                assert_eq!(
                    concurrency.result_semantics[&ISABase::RV32],
                    AtomicResultSemantics::RegisterPair
                );
            }
        }

        for name in ["c.lh", "c.lhu", "c.sh"] {
            let instruction = new_instructions
                .iter()
                .find(|instruction| instruction.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(
                instruction
                    .memory_access
                    .as_ref()
                    .and_then(|info| info.offset_operand.as_deref()),
                Some("uimm"),
                "{name} must expose its scaled 0/2 displacement"
            );
        }

        let amoswap_w_inst = new_instructions
            .iter()
            .find(|i| i.name == "amoswap.w")
            .unwrap();
        assert_eq!(
            amoswap_w_inst
                .memory_access
                .as_ref()
                .unwrap()
                .base_register_operand,
            Some("xs1".to_string())
        );
        assert_eq!(
            amoswap_w_inst
                .memory_access
                .as_ref()
                .unwrap()
                .offset_operand,
            None
        );

        if let Some(prefetch_i_inst) = new_instructions.iter().find(|i| i.name == "prefetch.i") {
            assert_eq!(
                prefetch_i_inst
                    .memory_access
                    .as_ref()
                    .unwrap()
                    .base_register_operand,
                Some("xs1".to_string())
            );
            assert_eq!(
                prefetch_i_inst
                    .memory_access
                    .as_ref()
                    .unwrap()
                    .offset_operand,
                Some("imm".to_string())
            );
        }

        for non_memory in ["jalr", "lpad", "c.addi4spn", "c.addi16sp"] {
            let instruction = new_instructions
                .iter()
                .find(|instruction| instruction.name == non_memory)
                .unwrap_or_else(|| panic!("missing {non_memory}"));
            assert_eq!(
                instruction.memory_access, None,
                "{non_memory} is an address/control-flow computation, not a data-memory access"
            );
        }

        Ok(())
    }

    #[test]
    fn parser_accepts_dynamic_extension_directories() -> Result<(), Box<dyn std::error::Error>> {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-parser-dynamic-extension-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let extension_dir = root.join("arch/inst/Znewext");
        std::fs::create_dir_all(&extension_dir)?;

        let yaml = r#"
$schema: https://example.com/schema
kind: instruction
name: dyn.add
long_name: Dynamic Add
description: dynamic extension smoke test
definedBy:
  xlen: 32
base: 32
assembly: dyn.add rd, rs1
encoding:
  match: "0"
  variables:
    - name: rd
      location: "11-7"
    - name: rs1
      location: "19-15"
"#;

        let instruction_path = extension_dir.join("dyn.add.yaml");
        std::fs::write(&instruction_path, yaml)?;

        let instructions = parse_insts_from_riscv_unified_db(&root)?;

        std::fs::remove_dir_all(&root)?;

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].extension.to_string(), "Znewext");
        assert_eq!(instructions[0].name, "dyn.add");

        Ok(())
    }

    #[test]
    fn parser_prefers_defined_by_extension_name_over_directory_name()
    -> Result<(), Box<dyn std::error::Error>> {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-parser-defined-by-extension-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let extension_dir = root.join("arch/inst/C");
        std::fs::create_dir_all(&extension_dir)?;

        let yaml = r#"
$schema: https://example.com/schema
kind: instruction
name: dyn.c
long_name: Dynamic Compressed
description: dynamic extension smoke test
definedBy:
  extension:
    name: Zca
assembly: dyn.c xs1
encoding:
  match: "0"
  variables:
    - name: xs1
      location: "11-7"
"#;

        let instruction_path = extension_dir.join("dyn.c.yaml");
        std::fs::write(&instruction_path, yaml)?;

        let instructions = parse_insts_from_riscv_unified_db(&root)?;

        std::fs::remove_dir_all(&root)?;

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].extension.to_string(), "Zca");
        assert_eq!(instructions[0].name, "dyn.c");

        Ok(())
    }

    #[test]
    fn parser_uses_first_leaf_of_defined_by_alternatives_instead_of_bucket_name()
    -> Result<(), Box<dyn std::error::Error>> {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-parser-defined-by-alternative-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let extension_dir = root.join("arch/inst/B");
        std::fs::create_dir_all(&extension_dir)?;
        std::fs::write(
            extension_dir.join("dyn.clmul.yaml"),
            r#"
$schema: https://example.com/schema
kind: instruction
name: dyn.clmul
long_name: Dynamic carry-less multiply
description: alternative extension ownership smoke test
definedBy:
  allOf:
    - xlen: 64
    - extension:
        anyOf:
          - name: Zbc
          - name: Zbkc
assembly: dyn.clmul xs1
encoding:
  match: "0"
  variables:
    - name: xs1
      location: "11-7"
"#,
        )?;

        let instructions = parse_insts_from_riscv_unified_db(&root)?;
        std::fs::remove_dir_all(&root)?;

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].extension.to_string(), "Zbc");
        assert_eq!(
            instructions[0].isa_bases,
            vec![riscv_instruction_schema::ISABase::RV64]
        );
        Ok(())
    }

    #[test]
    fn parser_uses_extension_metadata_to_constrain_supported_isa_bases()
    -> Result<(), Box<dyn std::error::Error>> {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-parser-extension-base-support-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let extension_dir = root.join("arch/inst/Zcf");
        let ext_metadata_dir = root.join("arch/ext");
        std::fs::create_dir_all(&extension_dir)?;
        std::fs::create_dir_all(&ext_metadata_dir)?;

        let extension_yaml = r#"
name: Zcf
requirements:
  allOf:
    - extension:
        name: F
    - xlen: 32
"#;
        std::fs::write(ext_metadata_dir.join("Zcf.yaml"), extension_yaml)?;

        let instruction_yaml = r#"
$schema: https://example.com/schema
kind: instruction
name: dyn.zcf
long_name: Dynamic Zcf
description: extension metadata xlen smoke test
definedBy:
  extension:
    name: Zcf
assembly: dyn.zcf xs1
encoding:
  match: "0"
  variables:
    - name: xs1
      location: "11-7"
"#;

        let instruction_path = extension_dir.join("dyn.zcf.yaml");
        std::fs::write(&instruction_path, instruction_yaml)?;

        let instructions = parse_insts_from_riscv_unified_db(&root)?;

        std::fs::remove_dir_all(&root)?;

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].extension.to_string(), "Zcf");
        assert_eq!(
            instructions[0].isa_bases,
            vec![riscv_instruction_schema::ISABase::RV32]
        );

        Ok(())
    }

    #[test]
    fn parser_keeps_all_xlens_when_defined_by_uses_different_per_xlen_leaves()
    -> Result<(), Box<dyn std::error::Error>> {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-parser-per-xlen-owner-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let instruction_dir = root.join("arch/inst/Bucket");
        let extension_dir = root.join("arch/ext");
        std::fs::create_dir_all(&instruction_dir)?;
        std::fs::create_dir_all(&extension_dir)?;

        std::fs::write(
            extension_dir.join("Zrv32.yaml"),
            "name: Zrv32\nrequirements:\n  xlen: 32\n",
        )?;
        std::fs::write(extension_dir.join("Zboth.yaml"), "name: Zboth\n")?;
        std::fs::write(
            instruction_dir.join("dyn.per-xlen.yaml"),
            r#"
$schema: https://example.com/schema
kind: instruction
name: dyn.per-xlen
long_name: Dynamic per-XLEN owner
description: per-XLEN extension ownership smoke test
definedBy:
  anyOf:
    - allOf:
        - xlen: 32
        - extension: { name: Zrv32 }
    - allOf:
        - xlen: 64
        - extension: { name: Zboth }
assembly: dyn.per-xlen xs1
encoding:
  RV32:
    match: "0"
    variables:
      - name: xs1
        location: "11-7"
  RV64:
    match: "0"
    variables:
      - name: xs1
        location: "11-7"
"#,
        )?;

        let instructions = parse_insts_from_riscv_unified_db(&root)?;
        std::fs::remove_dir_all(&root)?;

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].extension.to_string(), "Zboth");
        assert_eq!(
            instructions[0].isa_bases,
            vec![
                riscv_instruction_schema::ISABase::RV32,
                riscv_instruction_schema::ISABase::RV64,
            ]
        );
        assert_eq!(
            instructions[0].required_extensions_for(riscv_instruction_schema::ISABase::RV32),
            &[riscv_instruction_schema::ISAExtension::new("Zrv32")]
        );
        assert!(
            instructions[0]
                .required_extensions_for(riscv_instruction_schema::ISABase::RV64)
                .is_empty()
        );

        Ok(())
    }
}
