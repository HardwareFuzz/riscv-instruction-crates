use super::{CodeGenerator, InstructionVariant};
use proc_macro2::TokenStream;
use riscv_instruction_schema::{ISABase, ISAExtension, Instruction, Operand, RegisterRole};
use std::collections::{HashMap, HashSet};

impl CodeGenerator {
    /// Generate all restricted type definitions for analysis mode.
    pub fn generate_all_restricted_type_definitions_for_analysis(
        &self,
        analysis: &HashMap<ISAExtension, Vec<InstructionVariant>>,
    ) -> (TokenStream, TokenStream) {
        let mut restricted_register_defs = TokenStream::new();
        let mut restricted_immediate_defs = TokenStream::new();
        let mut processed_register_combinations = HashSet::new();
        let mut processed_immediate_combinations = HashSet::new();

        for variants in analysis.values() {
            for variant in variants {
                if variant.instruction.operands.is_empty() || variant.isa_bases.is_empty() {
                    continue;
                }
                // Use the first ISA base as the representative for shared/analysis instructions.
                let isa_base = &variant.isa_bases[0];

                for operand in &variant.instruction.operands {
                    self.process_operand_for_restricted_type_defs(
                        operand,
                        isa_base,
                        &variant.instruction,
                        &mut processed_register_combinations,
                        &mut processed_immediate_combinations,
                        &mut restricted_register_defs,
                        &mut restricted_immediate_defs,
                    );
                }
            }
        }
        (restricted_register_defs, restricted_immediate_defs)
    }

    /// Generate all restricted type definitions for separated mode.
    pub fn generate_all_restricted_type_definitions_for_separated(
        &self,
        instructions: &[Instruction],
    ) -> (TokenStream, TokenStream) {
        let mut restricted_register_defs = TokenStream::new();
        let mut restricted_immediate_defs = TokenStream::new();
        let mut processed_register_combinations = HashSet::new();
        let mut processed_immediate_combinations = HashSet::new();

        for instruction in instructions {
            for operand in &instruction.operands {
                // In separated mode, every ISA base supported by the instruction must be considered.
                for isa_base in &instruction.isa_bases {
                    self.process_operand_for_restricted_type_defs(
                        operand,
                        isa_base,
                        instruction,
                        &mut processed_register_combinations,
                        &mut processed_immediate_combinations,
                        &mut restricted_register_defs,
                        &mut restricted_immediate_defs,
                    );
                }
            }
        }
        (restricted_register_defs, restricted_immediate_defs)
    }

    /// Process one operand and emit restricted type definitions when needed.
    pub fn process_operand_for_restricted_type_defs(
        &self,
        operand: &Operand,
        isa_base: &ISABase,
        instruction: &Instruction,
        processed_register_combinations: &mut HashSet<String>,
        processed_immediate_combinations: &mut HashSet<String>,
        restricted_register_defs: &mut TokenStream,
        restricted_immediate_defs: &mut TokenStream,
    ) {
        if let Some(restriction) = operand
            .restrictions
            .as_ref()
            .filter(|restriction| restriction.has_explicit_constraints())
        {
            if let Some(register_semantics) = operand.register_semantics(*isa_base, instruction) {
                let base_type = register_semantics.plain_runtime_type_name();
                let use_memory_register_range = register_semantics.role == RegisterRole::MemoryBase;
                let type_name_key = self.generate_restricted_register_type_name(
                    base_type,
                    &operand.name,
                    restriction,
                    use_memory_register_range,
                );
                if processed_register_combinations.insert(type_name_key) {
                    let type_def = self.generate_restricted_register_type_def(
                        register_semantics,
                        &operand.name,
                        restriction,
                        use_memory_register_range,
                    );
                    restricted_register_defs.extend(type_def);
                }
                return;
            }

            if let Some(immediate_kind) = operand
                .runtime_immediate_kind(instruction)
                .filter(|kind| kind.is_restricted_runtime_family())
            {
                let bit_length = operand.bit_length_for(*isa_base);
                let is_memory_aware = instruction.is_memory_offset_operand(&operand.name);
                let type_name_key = self.generate_restricted_immediate_type_name(
                    immediate_kind,
                    &operand.name,
                    bit_length,
                    restriction,
                );

                if processed_immediate_combinations.insert(type_name_key) {
                    let type_def = self.generate_restricted_immediate_type_def(
                        immediate_kind,
                        &operand.name,
                        bit_length,
                        restriction,
                        is_memory_aware,
                    );
                    restricted_immediate_defs.extend(type_def);
                }
            }
        }
    }

    /// Analyze how instructions are shared across ISA bases.
    pub fn analyze_instruction_sharing(
        &self,
        instructions: &[Instruction],
    ) -> HashMap<ISAExtension, Vec<InstructionVariant>> {
        let mut analysis: HashMap<ISAExtension, Vec<InstructionVariant>> = HashMap::new();
        let mut by_extension: HashMap<ISAExtension, Vec<&Instruction>> = HashMap::new();

        for inst in instructions {
            by_extension
                .entry(inst.extension.clone())
                .or_default()
                .push(inst);
        }

        for (extension, instructions_in_ext) in by_extension {
            let mut variants_for_ext = Vec::new();
            let mut processed_names = HashSet::new();

            for &inst_ref in &instructions_in_ext {
                if processed_names.contains(&inst_ref.name) {
                    continue;
                }
                processed_names.insert(&inst_ref.name);

                let same_name_instructions: Vec<&Instruction> = instructions_in_ext
                    .iter()
                    .filter(|&&i| i.name == inst_ref.name)
                    .copied()
                    .collect();

                if same_name_instructions.len() == 1 {
                    // Single definition for this name in this extension
                    let single_inst = same_name_instructions[0];
                    let potential_share = single_inst.isa_bases.len() > 1;
                    self.add_or_split_variant(
                        single_inst,
                        single_inst.isa_bases.clone(),
                        potential_share,
                        &mut variants_for_ext,
                    );
                } else {
                    // Multiple definitions for this name (e.g., RV32 and RV64 versions)
                    let is_identical = self.are_instructions_identical(&same_name_instructions);
                    if is_identical {
                        // They are identical, try to merge them
                        let mut merged_isa_bases = Vec::new();
                        for smi_inst in &same_name_instructions {
                            for &isa_base in &smi_inst.isa_bases {
                                if !merged_isa_bases.contains(&isa_base) {
                                    merged_isa_bases.push(isa_base);
                                }
                            }
                        }
                        merged_isa_bases.sort(); // Canonical order

                        let potential_share = merged_isa_bases.len() > 1;
                        self.add_or_split_variant(
                            inst_ref, // Use inst_ref as the template for the merged instruction
                            merged_isa_bases,
                            potential_share,
                            &mut variants_for_ext,
                        );
                    } else {
                        // Not identical, add them separately
                        for &different_inst_def in &same_name_instructions {
                            let potential_share_for_diff = different_inst_def.isa_bases.len() > 1;
                            self.add_or_split_variant(
                                different_inst_def,
                                different_inst_def.isa_bases.clone(),
                                potential_share_for_diff,
                                &mut variants_for_ext,
                            );
                        }
                    }
                }
            }
            analysis.insert(extension, variants_for_ext);
        }
        analysis
    }

    /// Add an instruction variant and split it when necessary.
    /// This is used for cases such as RV32/RV64-shared instructions that still need xlen-specific variants.
    pub fn add_or_split_variant(
        &self,
        instruction_template: &Instruction,
        target_isa_bases: Vec<ISABase>,
        is_potentially_shared: bool,
        variants_list: &mut Vec<InstructionVariant>,
    ) {
        let needs_split = instruction_template.requires_xlen_specific_variant()
            && is_potentially_shared
            && target_isa_bases.contains(&ISABase::RV32)
            && target_isa_bases.contains(&ISABase::RV64);

        if needs_split {
            // Create an RV32-specific variant when the target ISA bases include RV32.
            if target_isa_bases.iter().any(|b| *b == ISABase::RV32) {
                let mut rv32_inst_details = instruction_template.clone();
                rv32_inst_details.isa_bases = vec![ISABase::RV32];
                variants_list.push(InstructionVariant {
                    instruction: rv32_inst_details,
                    isa_bases: vec![ISABase::RV32],
                    is_shared: false,
                });
            }

            // Create an RV64-specific variant when the target ISA bases include RV64.
            if target_isa_bases.iter().any(|b| *b == ISABase::RV64) {
                let mut rv64_inst_details = instruction_template.clone();
                rv64_inst_details.isa_bases = vec![ISABase::RV64];
                variants_list.push(InstructionVariant {
                    instruction: rv64_inst_details,
                    isa_bases: vec![ISABase::RV64],
                    is_shared: false,
                });
            }
        } else {
            let mut inst_details = instruction_template.clone();
            inst_details.isa_bases = target_isa_bases.clone();
            variants_list.push(InstructionVariant {
                instruction: inst_details,
                isa_bases: target_isa_bases.clone(),
                is_shared: is_potentially_shared && target_isa_bases.len() > 1,
            });
        }
    }

    pub fn are_instructions_identical(&self, instructions: &[&Instruction]) -> bool {
        if instructions.len() <= 1 {
            return true;
        }

        let first_signature = self.normalized_instruction_signature(instructions[0]);
        instructions[1..].iter().all(|instruction| {
            self.normalized_instruction_signature(instruction) == first_signature
        })
    }

    fn normalized_instruction_signature(&self, instruction: &Instruction) -> Instruction {
        instruction.normalized_signature()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::CodeGenerator;
    use riscv_instruction_schema::{
        AssemblySyntax, ISABase, ISAExtension, ImmediateKind, ImmediateSpec, Instruction,
        InstructionSemantics, MemoryAddressInfo, Operand, OperandKind, RegisterBank, RegisterSpec,
    };

    #[test]
    fn identical_instruction_analysis_uses_semantic_signature() {
        let generator = CodeGenerator::new(vec![]);

        let rv32_instruction = Instruction {
            name: "lw".to_string(),
            extension: ISAExtension::new("I"),
            isa_bases: vec![ISABase::RV32],
            required_extensions: BTreeMap::new(),
            operands: vec![
                Operand {
                    name: "xd".to_string(),
                    kind: OperandKind::Register(RegisterSpec {
                        bank: RegisterBank::Integer,
                    }),
                    bit_lengths: HashMap::from([(ISABase::RV32, 5), (ISABase::RV64, 5)]),
                    restrictions: None,
                },
                Operand {
                    name: "xs1".to_string(),
                    kind: OperandKind::Register(RegisterSpec {
                        bank: RegisterBank::Integer,
                    }),
                    bit_lengths: HashMap::from([(ISABase::RV32, 5), (ISABase::RV64, 5)]),
                    restrictions: None,
                },
                Operand {
                    name: "imm".to_string(),
                    kind: OperandKind::Immediate(ImmediateSpec {
                        kind: ImmediateKind::Signed,
                    }),
                    bit_lengths: HashMap::from([(ISABase::RV32, 12), (ISABase::RV64, 12)]),
                    restrictions: None,
                },
            ],
            assembly_syntax: AssemblySyntax::Format("lw {xd}, {imm}({xs1})".to_string()),
            memory_access: Some(MemoryAddressInfo {
                base_register_operand: Some("xs1".to_string()),
                base_register_fixed: None,
                offset_operand: Some("imm".to_string()),
            }),
            semantics: InstructionSemantics::default(),
        };

        let rv64_instruction = Instruction {
            isa_bases: vec![ISABase::RV64],
            ..rv32_instruction.clone()
        };

        assert!(generator.are_instructions_identical(&[&rv32_instruction, &rv64_instruction]));
    }

    #[test]
    fn xlen_dependent_aggregate_operands_force_split() {
        let generator = CodeGenerator::new(vec![]);

        let instruction = Instruction {
            name: "cm.push".to_string(),
            extension: ISAExtension::new("Zcmp"),
            isa_bases: vec![ISABase::RV32, ISABase::RV64],
            required_extensions: BTreeMap::new(),
            operands: vec![Operand {
                name: "reg_list".to_string(),
                kind: OperandKind::SavedRegListWithStackAdj {
                    xlen_dependent: true,
                },
                bit_lengths: HashMap::from([(ISABase::RV32, 4), (ISABase::RV64, 4)]),
                restrictions: None,
            }],
            assembly_syntax: AssemblySyntax::Format("cm.push {reg_list}".to_string()),
            memory_access: None,
            semantics: InstructionSemantics::default(),
        };

        assert!(instruction.requires_xlen_specific_variant());
        assert!(matches!(
            instruction.operands[0].kind,
            OperandKind::SavedRegListWithStackAdj {
                xlen_dependent: true
            }
        ));

        let mut variants = Vec::new();
        generator.add_or_split_variant(
            &instruction,
            vec![ISABase::RV32, ISABase::RV64],
            true,
            &mut variants,
        );

        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].isa_bases, vec![ISABase::RV32]);
        assert_eq!(variants[1].isa_bases, vec![ISABase::RV64]);
        assert!(!variants[0].is_shared);
        assert!(!variants[1].is_shared);
    }
}
