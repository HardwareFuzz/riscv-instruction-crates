// Exercise the same generator in independent instances: HashMap iteration in
// emitted item order used to invalidate rustc work even for unchanged catalogs.
#[path = "../src/code_gen/mod.rs"]
mod code_gen;

use code_gen::CodeGenerator;
use riscv_instruction_schema::{ExtensionCatalog, Instruction};
use std::collections::BTreeSet;

#[test]
fn catalog_codegen_has_stable_item_order() {
    let mut expected = None;
    for _ in 0..4 {
        let mut instructions: Vec<Instruction> =
            serde_json::from_str(include_str!("../../assets/riscv_instructions.json")).unwrap();
        let extensions: ExtensionCatalog =
            serde_json::from_str(include_str!("../../assets/riscv_extensions.json")).unwrap();
        let mut groups = BTreeSet::new();
        instructions.retain(|instruction| {
            instruction
                .isa_bases
                .iter()
                .any(|&base| groups.insert((base, instruction.primary_extension_for(base).clone())))
        });
        instructions.truncate(24);
        assert!(
            instructions.len() >= 16,
            "exercise many independent item groups"
        );
        let actual = CodeGenerator::new(instructions, extensions)
            .generate_separated_instruction_enum()
            .to_string();
        if let Some(expected) = &expected {
            assert!(
                expected == &actual,
                "unchanged catalog produced different Rust tokens"
            );
        } else {
            expected = Some(actual);
        }
    }
}
