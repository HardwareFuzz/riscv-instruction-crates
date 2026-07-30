pub mod catalog_audit;
pub mod march_util;
pub mod sequence_generator;

riscv_instruction_macros::generate_separated_riscv_instructions!(
    "../assets/riscv_instructions.json",
    "../assets/riscv_extensions.json"
);
generate_assemble_march!();
generate_sequence_generator!();

#[cfg(test)]
mod test {
    use crate::*;
    use enum_iterator::all;
    use rand::{SeedableRng, rngs::StdRng};
    use riscv_instruction_schema::{
        FloatingPointOperandFormat as SchemaFloatingPointOperandFormat, Instruction, OperandKind,
        RegisterBank as SchemaRegisterBank,
    };
    use riscv_instruction_types::{
        AsmDecodeWithContext, AsmEncode, ConditionalBranchControlFlowScenario,
        ConditionalBranchOperandScenario, CsrAccessScenario, CsrValuePattern,
        DirectJumpControlFlowScenario, DirectJumpLinkScenario, FLen, FloatingPointOperandFormat,
        FloatingPointOperandFormatHint, IndirectJumpControlFlowScenario,
        IndirectJumpRegisterScenario, InstructionSequence, InstructionSequenceHints,
        IntegerAddSubOperation, IntegerAddSubScenario, IntegerBitManipOperation,
        IntegerBitManipRegisterScenario, IntegerBitManipScenario, IntegerComparisonOperation,
        IntegerComparisonScenario, IntegerCryptoOperation, IntegerCryptoRegisterScenario,
        IntegerCryptoScenario, IntegerDivisionOperation, IntegerDivisionScenario,
        IntegerMultiplyOperation, IntegerMultiplyScenario, IntegerShamtOperation,
        IntegerShamtRegisterScenario, IntegerShamtScenario, IntegerShiftOperation,
        IntegerShiftScenario, IntegerUnaryBitManipOperation, IntegerUnaryBitManipRegisterScenario,
        IntegerUnaryBitManipScenario, IsaDecodeContext, IsaProfile, LoadImmediatePurpose,
        MemoryAccessConfig, MemoryAccessInstruction, PseudoInstruction, Random,
        RandomGenerationError, RegisterBank, RegisterOperandConfig, RuntimeMemoryOperandPatch,
        RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegisterAssignment, RuntimeRegisterRole,
        ScalarFloatingPointBoxingPattern, ScalarFloatingPointFormat,
        ScalarFloatingPointNanPayloadPattern, ScalarFloatingPointNanSign,
        ScalarFloatingPointValuePattern, ScalarIntegerDependencyClass, ValidatedValue, XLen,
        XLenImmediate, build_instruction_sequence,
    };
    use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{Arc, Mutex, OnceLock};

    fn all_scalar_floating_source_patterns() -> Vec<ScalarFloatingPointValuePattern> {
        vec![
            ScalarFloatingPointValuePattern::PositiveZero,
            ScalarFloatingPointValuePattern::NegativeZero,
            ScalarFloatingPointValuePattern::PositiveOne,
            ScalarFloatingPointValuePattern::NegativeOne,
            ScalarFloatingPointValuePattern::PositiveInfinity,
            ScalarFloatingPointValuePattern::NegativeInfinity,
            ScalarFloatingPointValuePattern::MinSubnormal,
            ScalarFloatingPointValuePattern::NegativeMinSubnormal,
            ScalarFloatingPointValuePattern::MaxSubnormal,
            ScalarFloatingPointValuePattern::NegativeMaxSubnormal,
            ScalarFloatingPointValuePattern::MinNormal,
            ScalarFloatingPointValuePattern::NegativeMinNormal,
            ScalarFloatingPointValuePattern::MaxFinite,
            ScalarFloatingPointValuePattern::NegativeMaxFinite,
            ScalarFloatingPointValuePattern::PositiveHalf,
            ScalarFloatingPointValuePattern::NegativeHalf,
            ScalarFloatingPointValuePattern::PositiveTwo,
            ScalarFloatingPointValuePattern::NegativeTwo,
            ScalarFloatingPointValuePattern::PositiveOneBelow,
            ScalarFloatingPointValuePattern::PositiveOneAbove,
            ScalarFloatingPointValuePattern::NegativeOneTowardZero,
            ScalarFloatingPointValuePattern::NegativeOneAwayFromZero,
            ScalarFloatingPointValuePattern::QuietNan,
            ScalarFloatingPointValuePattern::SignalingNan,
            ScalarFloatingPointValuePattern::RandomBits,
        ]
    }

    fn test_random_config() -> RandomConfig {
        let memory_access_config = MemoryAccessConfig {
            memory_base_register_number_range: (8, 12),
            memory_offset_immediate_range: (0, 16),
            address_patterns: vec![
                riscv_instruction_types::MemoryAddressPattern::AlignedInterior,
                riscv_instruction_types::MemoryAddressPattern::AlignedLowest,
                riscv_instruction_types::MemoryAddressPattern::AlignedHighest,
                riscv_instruction_types::MemoryAddressPattern::CacheLineEdge,
                riscv_instruction_types::MemoryAddressPattern::PageEdge,
            ],
            cache_block_size_bytes: Some(64),
            ..MemoryAccessConfig::default()
        };
        let register_operand_config = RegisterOperandConfig {
            integer_register_number_range: (13, 20),
            ..RegisterOperandConfig::default()
        };

        let mut config = RandomConfig {
            isa_profile: IsaProfile::new(XLen::X64, Some(FLen::F128)),
            memory_access_config,
            register_operand_config,
            ..RandomConfig::default()
        };
        config.table_jump_config.jvt_writable = true;
        config.privileged_return_config.machine_mode_csr_access = true;
        config
            .privileged_return_config
            .software_constructed_rnmi_context = true;
        config.privileged_return_config.external_debug_mode = true;
        config.wait_config.supervisor_tw_trap = true;
        config.lr_sc_execution_config.store_conditional_scenarios = vec![
            riscv_instruction_types::StoreConditionalScenario::ConstrainedLoopEventuallySucceeds,
            riscv_instruction_types::StoreConditionalScenario::ForcedFailureByInterveningSc,
        ];
        config.lr_sc_execution_config.eventuality_region = true;
        config
            .lr_sc_execution_config
            .reservation_set_has_no_external_writers = true;
        config
            .lr_sc_execution_config
            .trap_handlers_preserve_forced_failure = true;
        config.csr_execution_config.machine_mode_access = true;
        config.csr_execution_config.debug_mode_access = true;
        config.csr_execution_config.floating_state_enabled = true;
        config.csr_execution_config.vector_state_enabled = true;
        config.csr_execution_config.linearize_writes = true;
        config.csr_execution_config.pmp_entries_unlocked = true;
        config.floating_point_execution_config.fflags_initial_values = vec![0, 1, 2, 4, 8, 16, 31];
        config
            .floating_point_execution_config
            .dynamic_rounding_modes = vec![0, 1, 2, 3, 4];
        config.floating_point_execution_config.source_value_patterns =
            all_scalar_floating_source_patterns();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns = vec![
            ScalarFloatingPointNanPayloadPattern::Minimum,
            ScalarFloatingPointNanPayloadPattern::Maximum,
            ScalarFloatingPointNanPayloadPattern::Alternating,
            ScalarFloatingPointNanPayloadPattern::Random,
        ];
        config.floating_point_execution_config.source_nan_signs = vec![
            ScalarFloatingPointNanSign::Positive,
            ScalarFloatingPointNanSign::Negative,
        ];
        config
            .floating_point_execution_config
            .source_boxing_patterns = vec![ScalarFloatingPointBoxingPattern::Valid];
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = Some((0x3000, 0x300f));
        config.vector_execution_config = riscv_instruction_types::VectorExecutionConfig {
            state_enabled: true,
            vlen_bits: 128,
            elen_bits: 64,
            sew_bits: vec![8, 16, 32, 64],
            floating_sew_bits: vec![32, 64],
            lmul_values: vec![
                riscv_instruction_types::VectorLmul::Mf8,
                riscv_instruction_types::VectorLmul::Mf4,
                riscv_instruction_types::VectorLmul::Mf2,
                riscv_instruction_types::VectorLmul::M1,
                riscv_instruction_types::VectorLmul::M2,
                riscv_instruction_types::VectorLmul::M4,
                riscv_instruction_types::VectorLmul::M8,
            ],
            active_element_count_range: (1, 8),
            vstart_strategies: vec![
                riscv_instruction_types::VectorStartStrategy::Zero,
                riscv_instruction_types::VectorStartStrategy::FirstNonzero,
                riscv_instruction_types::VectorStartStrategy::MiddleActive,
                riscv_instruction_types::VectorStartStrategy::LastActive,
            ],
            vxrm_values: vec![0, 1, 2, 3],
            vxsat_values: vec![false, true],
            append_vxsat_readback: true,
            index_patterns: vec![
                riscv_instruction_types::VectorIndexPattern::SingleElementZero,
                riscv_instruction_types::VectorIndexPattern::ElementStride,
                riscv_instruction_types::VectorIndexPattern::ReverseElementStride,
            ],
            stride_patterns: vec![
                riscv_instruction_types::VectorStridePattern::SingleElementZero,
                riscv_instruction_types::VectorStridePattern::PositiveElementStride,
                riscv_instruction_types::VectorStridePattern::NegativeElementStride,
            ],
            tail_agnostic_probability: 0.5,
            mask_agnostic_probability: 0.5,
            masked_operation_probability: 0.0,
            mask_patterns: vec![
                riscv_instruction_types::VectorMaskPattern::AllActive,
                riscv_instruction_types::VectorMaskPattern::AllInactive,
                riscv_instruction_types::VectorMaskPattern::SparseAlternating,
                riscv_instruction_types::VectorMaskPattern::DenseAlternating,
            ],
            register_group_relationships: vec![
                riscv_instruction_types::VectorRegisterGroupRelationship::Disjoint,
            ],
            operand_value_patterns: vec![
                riscv_instruction_types::VectorOperandValuePattern::Zero,
                riscv_instruction_types::VectorOperandValuePattern::One,
                riscv_instruction_types::VectorOperandValuePattern::AllOnes,
                riscv_instruction_types::VectorOperandValuePattern::SignedMinimum,
                riscv_instruction_types::VectorOperandValuePattern::SignedMaximum,
                riscv_instruction_types::VectorOperandValuePattern::AlternatingBitsLow,
                riscv_instruction_types::VectorOperandValuePattern::AlternatingBitsHigh,
                riscv_instruction_types::VectorOperandValuePattern::LaneIndex,
                riscv_instruction_types::VectorOperandValuePattern::ReverseLaneIndex,
                riscv_instruction_types::VectorOperandValuePattern::WalkingOne,
                riscv_instruction_types::VectorOperandValuePattern::WalkingZero,
                riscv_instruction_types::VectorOperandValuePattern::SmallSignedCycle,
                riscv_instruction_types::VectorOperandValuePattern::ByteLaneSentinel,
                riscv_instruction_types::VectorOperandValuePattern::CarryPropagation,
                riscv_instruction_types::VectorOperandValuePattern::RoundingTie,
                riscv_instruction_types::VectorOperandValuePattern::RoundingTieMinusOne,
                riscv_instruction_types::VectorOperandValuePattern::RoundingTiePlusOne,
                riscv_instruction_types::VectorOperandValuePattern::RandomBits,
            ],
            operand_scratch_memory_address_range: Some((0x4000, 0x400f)),
        };
        config
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios =
            vec![ConditionalBranchControlFlowScenario::ForwardOutcome];
        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios =
            vec![DirectJumpControlFlowScenario::SkipFallthroughSentinel];
        config
    }

    #[test]
    fn checked_in_catalog_operand_inventory_is_complete_and_typed() {
        let catalog: Vec<Instruction> =
            serde_json::from_str(include_str!("../../assets/riscv_instructions.json"))
                .expect("checked-in instruction catalog must deserialize");

        assert_eq!(catalog.len(), 1_356);
        assert_eq!(
            catalog
                .iter()
                .filter(|instruction| instruction.operands.is_empty())
                .count(),
            35
        );
        assert_eq!(
            catalog
                .iter()
                .map(|instruction| instruction.operands.len())
                .max(),
            Some(5)
        );

        let mut kind_counts = BTreeMap::<&'static str, usize>::new();
        let mut one_bit_immediates = 0usize;
        let mut one_bit_immediate_names = BTreeMap::<String, usize>::new();
        let mut restricted_immediates = 0usize;
        let mut total_operands = 0usize;
        for instruction in &catalog {
            assert!(
                !instruction.isa_bases.is_empty(),
                "{} has no ISA base",
                instruction.name
            );
            for operand in &instruction.operands {
                total_operands += 1;
                for isa_base in &instruction.isa_bases {
                    assert!(
                        operand.bit_lengths.contains_key(isa_base),
                        "{} operand {} has no {isa_base} bit width",
                        instruction.name,
                        operand.name
                    );
                }

                let label = match operand.kind {
                    OperandKind::Unknown => panic!(
                        "{} operand {} was not assigned a runtime kind",
                        instruction.name, operand.name
                    ),
                    OperandKind::Register(_) => "Register",
                    OperandKind::Immediate(_) => {
                        if operand.bit_lengths.values().all(|width| *width == 1) {
                            one_bit_immediates += 1;
                            *one_bit_immediate_names
                                .entry(operand.name.clone())
                                .or_default() += 1;
                        }
                        if operand
                            .restrictions
                            .as_ref()
                            .is_some_and(|restriction| restriction.has_explicit_constraints())
                            || operand.per_isa_restrictions.values().any(|restriction| {
                                restriction
                                    .as_ref()
                                    .is_some_and(|value| value.has_explicit_constraints())
                            })
                        {
                            restricted_immediates += 1;
                        }
                        "Immediate"
                    }
                    OperandKind::RoundMode => "RoundMode",
                    OperandKind::Csr(_) => "Csr",
                    OperandKind::SavedRegListWithStackAdj { .. } => "SavedRegListWithStackAdj",
                    OperandKind::FliConstant => "FliConstant",
                    OperandKind::FenceMode => "FenceMode",
                    OperandKind::RegisterPair(_) => "RegisterPair",
                };
                *kind_counts.entry(label).or_default() += 1;
            }
        }

        assert_eq!(total_operands, 4_212);
        assert_eq!(one_bit_immediates, 598);
        assert_eq!(
            one_bit_immediate_names,
            BTreeMap::from([
                ("aq".to_string(), 2),
                ("rl".to_string(), 2),
                ("uimm".to_string(), 3),
                ("vm".to_string(), 591),
            ])
        );
        assert_eq!(restricted_immediates, 42);
        let implicit_v0_instructions = catalog
            .iter()
            .filter(|instruction| instruction.uses_implicit_vector_mask_register())
            .map(|instruction| instruction.name.as_str())
            .collect::<HashSet<_>>();
        assert_eq!(
            implicit_v0_instructions,
            HashSet::from([
                "vadc.vim",
                "vadc.vvm",
                "vadc.vxm",
                "vfmerge.vfm",
                "vmadc.vim",
                "vmadc.vvm",
                "vmadc.vxm",
                "vmerge.vim",
                "vmerge.vvm",
                "vmerge.vxm",
                "vmsbc.vvm",
                "vmsbc.vxm",
                "vsbc.vvm",
                "vsbc.vxm",
            ])
        );
        assert!(
            catalog
                .iter()
                .filter(|instruction| {
                    instruction
                        .operands
                        .iter()
                        .any(|operand| operand.name == "vm")
                })
                .all(|instruction| !instruction.uses_implicit_vector_mask_register())
        );
        assert_eq!(
            kind_counts,
            BTreeMap::from([
                ("Csr", 6),
                ("FenceMode", 2),
                ("FliConstant", 4),
                ("Immediate", 736),
                ("Register", 3_380),
                ("RegisterPair", 1),
                ("RoundMode", 79),
                ("SavedRegListWithStackAdj", 4),
            ])
        );
    }

    #[test]
    fn every_catalog_floating_register_operand_has_an_explicit_architectural_format() {
        let catalog: Vec<Instruction> =
            serde_json::from_str(include_str!("../../assets/riscv_instructions.json"))
                .expect("checked-in instruction catalog must deserialize");
        let mut instruction_count = 0usize;
        let mut operand_count = 0usize;
        let mut format_counts = BTreeMap::<SchemaFloatingPointOperandFormat, usize>::new();

        for instruction in &catalog {
            let floating_operands = instruction
                .operands
                .iter()
                .filter(|operand| {
                    matches!(
                        operand.kind,
                        OperandKind::Register(register)
                            if register.bank == SchemaRegisterBank::FloatingPoint
                    )
                })
                .collect::<Vec<_>>();
            let formats = &instruction.semantics.floating_point_operand_formats;
            assert_eq!(
                formats.len(),
                floating_operands.len(),
                "{} must have exactly one format entry per floating-point register operand",
                instruction.name
            );
            if formats.is_empty() {
                continue;
            }
            instruction_count += 1;
            for operand in floating_operands {
                let format = formats.get(&operand.name).unwrap_or_else(|| {
                    panic!(
                        "{} floating-point operand {} has no format",
                        instruction.name, operand.name
                    )
                });
                *format_counts.entry(*format).or_default() += 1;
                operand_count += 1;
            }
        }

        assert_eq!(instruction_count, 214);
        assert_eq!(operand_count, 396);
        assert_eq!(
            format_counts,
            BTreeMap::from([
                (SchemaFloatingPointOperandFormat::Binary16, 85),
                (SchemaFloatingPointOperandFormat::BFloat16, 3),
                (SchemaFloatingPointOperandFormat::Binary32, 91),
                (SchemaFloatingPointOperandFormat::Binary64, 92),
                (SchemaFloatingPointOperandFormat::Binary128, 85),
                (SchemaFloatingPointOperandFormat::VectorSew, 40),
            ])
        );

        let format = |instruction_name: &str, operand_name: &str| {
            catalog
                .iter()
                .find(|instruction| instruction.name == instruction_name)
                .unwrap_or_else(|| panic!("missing {instruction_name}"))
                .floating_point_operand_format(operand_name)
        };
        assert_eq!(
            format("fcvt.d.s", "fs1"),
            Some(SchemaFloatingPointOperandFormat::Binary32)
        );
        assert_eq!(
            format("fcvt.d.s", "fd"),
            Some(SchemaFloatingPointOperandFormat::Binary64)
        );
        assert_eq!(
            format("fcvt.s.bf16", "fs1"),
            Some(SchemaFloatingPointOperandFormat::BFloat16)
        );
        assert_eq!(
            format("vfadd.vf", "fs1"),
            Some(SchemaFloatingPointOperandFormat::VectorSew)
        );
    }

    #[test]
    fn generated_runtime_hints_preserve_per_operand_floating_formats() {
        let formats = |asm: &str| {
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"))
                .sequence_floating_point_operand_formats()
                .iter()
                .map(|hint| (hint.operand_name, hint.format))
                .collect::<BTreeMap<_, _>>()
        };
        let fixed = |format| FloatingPointOperandFormat::Fixed(format);

        assert_eq!(
            formats("fcvt.d.s f1, f2"),
            BTreeMap::from([
                ("fd", fixed(ScalarFloatingPointFormat::Binary64)),
                ("fs1", fixed(ScalarFloatingPointFormat::Binary32)),
            ])
        );
        assert_eq!(
            formats("fcvt.s.bf16 f1, f2"),
            BTreeMap::from([
                ("fd", fixed(ScalarFloatingPointFormat::Binary32)),
                ("fs1", fixed(ScalarFloatingPointFormat::BFloat16)),
            ])
        );
        assert_eq!(
            formats("vfadd.vf v1, v2, f3"),
            BTreeMap::from([("fs1", FloatingPointOperandFormat::VectorSew)])
        );
        assert!(formats("add x1, x2, x3").is_empty());

        let expected_hint = FloatingPointOperandFormatHint {
            operand_name: "fs1",
            format: fixed(ScalarFloatingPointFormat::Binary32),
        };
        let fadd = RiscvInstruction::decode_asm_with_context(
            "fadd.s f1, f2, f3, rne",
            IsaDecodeContext::RV64,
        )
        .expect("decode FADD.S");
        assert!(
            fadd.sequence_floating_point_operand_formats()
                .contains(&expected_hint)
        );
    }

    #[test]
    fn every_catalog_immediate_restriction_shape_generates_in_forced_edge_mode() {
        let config = RandomConfig {
            edge_case_probability: 1.0,
            ..RandomConfig::default()
        };
        let mut rng = StdRng::seed_from_u64(0x494d_4d45_4449_4154);

        macro_rules! assert_generates {
            ($operand_type:ty) => {
                for _ in 0..64 {
                    let value = <$operand_type as Random>::random_with_rng(&mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!(
                                "forced-edge generation failed for {}: {error}",
                                stringify!($operand_type)
                            )
                        });
                    let raw = ValidatedValue::get(&value);
                    assert!(
                        <$operand_type>::new(raw).is_ok(),
                        "{} generated an invalid value {raw}",
                        stringify!($operand_type)
                    );
                }
            };
        }

        assert_generates!(RestrictedImmediate6ForbiddenRange0To0<false>);
        assert_generates!(RestrictedImmediate6Mul16ForbiddenRange0To0<false>);
        assert_generates!(RestrictedImmediate6RangeNeg32To31ForbiddenRange0To0<false>);
        assert_generates!(RestrictedImmediate7Mul32<false>);
        assert_generates!(RestrictedShiftAmount5ForbiddenRange0To0<false>);
        assert_generates!(RestrictedShiftAmount6ForbiddenRange0To0<false>);
        assert_generates!(RestrictedUImmediate1Mul2<false>);
        assert_generates!(RestrictedUImmediate4Range0To10<false>);
        assert_generates!(RestrictedUImmediate5Mul4<false>);
        assert_generates!(RestrictedUImmediate5Mul8<false>);
        assert_generates!(RestrictedUImmediate6Mul4<false>);
        assert_generates!(RestrictedUImmediate6Mul8<false>);
        assert_generates!(RestrictedUImmediate8ForbiddenRange0To31<false>);
        assert_generates!(RestrictedUImmediate8Mul4ForbiddenRange0To0<false>);

        assert_eq!(
            RestrictedImmediate6Mul16ForbiddenRange0To0::<false>::MIN,
            -512
        );
        assert_eq!(
            RestrictedImmediate6Mul16ForbiddenRange0To0::<false>::MAX,
            496
        );
        assert_eq!(RestrictedImmediate7Mul32::<false>::MIN, -2048);
        assert_eq!(RestrictedImmediate7Mul32::<false>::MAX, 2016);
        assert_eq!(RestrictedUImmediate1Mul2::<false>::MIN, 0);
        assert_eq!(RestrictedUImmediate1Mul2::<false>::MAX, 2);
        assert_eq!(
            RestrictedUImmediate8Mul4ForbiddenRange0To0::<false>::MAX,
            1020
        );

        let scaled_halfword_offsets = (0..128)
            .map(|_| {
                <RestrictedUImmediate1Mul2<false> as Random>::random_with_rng(&mut rng, &config)
                    .expect("scaled halfword offset must generate")
                    .get()
            })
            .collect::<HashSet<_>>();
        assert_eq!(scaled_halfword_offsets, HashSet::from([0, 2]));
    }

    #[test]
    fn compressed_halfword_offsets_roundtrip_as_semantic_zero_or_two() {
        for asm in [
            "c.lh x8, 0(x9)",
            "c.lh x8, 2(x9)",
            "c.lhu x10, 2(x11)",
            "c.sh x12, 2(x13)",
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(instruction.encode_asm(), asm);
            let memory = instruction.memory_operands();
            assert_eq!(memory.len(), 1, "{asm}");
            let expected_offset = if asm.contains(", 2(") { 2 } else { 0 };
            assert_eq!(memory[0].offset_value, Some(expected_offset), "{asm}");
        }
    }

    fn scalar_base_load(
        sequence: &InstructionSequence<RiscvInstruction>,
        base_register: u8,
    ) -> u64 {
        sequence
            .pre_instructions
            .iter()
            .find_map(|instruction| match instruction {
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    rd,
                    immediate,
                    purpose: LoadImmediatePurpose::BaseAddress,
                }) if rd.get() == base_register => Some(match immediate {
                    XLenImmediate::X32(value) => u64::from(*value as u32),
                    XLenImmediate::X64(value) => *value as u64,
                }),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing base load for x{base_register}: {sequence:#?}"))
    }

    fn assert_scalar_memory_sequence_is_safe(
        sequence: &InstructionSequence<RiscvInstruction>,
        config: &RandomConfig,
    ) -> Option<riscv_instruction_types::RuntimeMemoryAccess> {
        let memories = sequence.instruction.memory_operands();
        if memories.is_empty()
            || memories
                .iter()
                .all(|memory| memory.access == riscv_instruction_types::RuntimeMemoryAccess::Vector)
        {
            return None;
        }
        assert_eq!(memories.len(), 1, "{sequence:#?}");
        let memory = &memories[0];
        let base_register = memory
            .base_register
            .as_ref()
            .map(|operand| operand.register.physical_number)
            .or_else(|| match memory.fixed_base {
                Some(riscv_instruction_types::RuntimeMemoryBase::Register(register)) => {
                    Some(register.physical_number)
                }
                _ => None,
            })
            .expect("scalar memory instruction must expose a register base");
        assert_ne!(base_register, 0, "{sequence:#?}");
        let base = scalar_base_load(sequence, base_register);
        let effective = memory
            .effective_address_from_base_value(base)
            .expect("safe scalar address arithmetic must not wrap");
        let footprint = match memory.access {
            riscv_instruction_types::RuntimeMemoryAccess::Fixed { bytes } => u64::from(bytes),
            riscv_instruction_types::RuntimeMemoryAccess::CacheBlock => u64::from(
                config
                    .memory_access_config
                    .cache_block_size_bytes
                    .expect("catalog test supplies a cache-block contract"),
            ),
            riscv_instruction_types::RuntimeMemoryAccess::Prefetch => 1,
            riscv_instruction_types::RuntimeMemoryAccess::Vector => unreachable!(),
        };
        let (minimum, maximum) = config.memory_access_config.memory_base_address_range;
        assert!((minimum..=maximum).contains(&base), "{sequence:#?}");
        assert!((minimum..=maximum).contains(&effective), "{sequence:#?}");
        assert_eq!(effective % footprint, 0, "{sequence:#?}");
        assert!(
            effective
                .checked_add(footprint - 1)
                .is_some_and(|last| last <= maximum),
            "{sequence:#?}"
        );
        Some(memory.access)
    }

    #[test]
    fn scalar_memory_footprints_offsets_and_boundary_patterns_are_exact() {
        let mut rng = StdRng::seed_from_u64(0x5343_414c_4d45_4d31);
        let mut config = test_random_config();
        config.edge_case_probability = 1.0;
        config.memory_access_config.memory_base_address_range = (0x1000, 0x100f);
        config.memory_access_config.address_patterns =
            vec![riscv_instruction_types::MemoryAddressPattern::AlignedLowest];

        let lw = RiscvInstruction::decode_asm_with_context("lw x13, 7(x8)", IsaDecodeContext::RV64)
            .expect("decode positive-offset word load");
        let lw = build_instruction_sequence(lw, &mut rng, &config).expect("build bounded lw");
        assert_eq!(scalar_base_load(&lw, 8), 0x1001);
        assert_scalar_memory_sequence_is_safe(&lw, &config);
        assert_eq!(
            lw.instruction.memory_operands()[0].access,
            riscv_instruction_types::RuntimeMemoryAccess::Fixed { bytes: 4 }
        );

        config.memory_access_config.address_patterns =
            vec![riscv_instruction_types::MemoryAddressPattern::AlignedHighest];
        let sd =
            RiscvInstruction::decode_asm_with_context("sd x13, -5(x8)", IsaDecodeContext::RV64)
                .expect("decode negative-offset doubleword store");
        let sd = build_instruction_sequence(sd, &mut rng, &config).expect("build bounded sd");
        assert_eq!(scalar_base_load(&sd, 8), 0x100d);
        assert_scalar_memory_sequence_is_safe(&sd, &config);

        config.memory_access_config.memory_base_address_range = (0x1000, 0x10ff);
        for (pattern, boundary) in [
            (
                riscv_instruction_types::MemoryAddressPattern::CacheLineEdge,
                64u64,
            ),
            (
                riscv_instruction_types::MemoryAddressPattern::PageEdge,
                4096u64,
            ),
        ] {
            config.memory_access_config.address_patterns = vec![pattern];
            if pattern == riscv_instruction_types::MemoryAddressPattern::PageEdge {
                config.memory_access_config.memory_base_address_range = (0x0ff0, 0x1010);
            }
            let ld =
                RiscvInstruction::decode_asm_with_context("ld x13, 0(x8)", IsaDecodeContext::RV64)
                    .expect("decode boundary doubleword load");
            let ld = build_instruction_sequence(ld, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            let base = scalar_base_load(&ld, 8);
            let end = base + 7;
            assert!(
                base.is_multiple_of(boundary) || end % boundary == boundary - 1,
                "{pattern:?} did not touch a boundary edge: {base:#x}..={end:#x}"
            );
            assert_scalar_memory_sequence_is_safe(&ld, &config);
            config.memory_access_config.memory_base_address_range = (0x1000, 0x10ff);
        }

        for (pattern, boundary) in [
            (
                riscv_instruction_types::MemoryAddressPattern::CacheLineSplit,
                Some(64u64),
            ),
            (
                riscv_instruction_types::MemoryAddressPattern::PageSplit,
                Some(4096u64),
            ),
            (
                riscv_instruction_types::MemoryAddressPattern::MisalignedInterior,
                None,
            ),
        ] {
            config.memory_access_config.memory_base_address_range = if boundary == Some(4096) {
                (0x0ff0, 0x1010)
            } else {
                (0x1000, 0x10ff)
            };
            config.memory_access_config.address_patterns = vec![pattern];
            let lw =
                RiscvInstruction::decode_asm_with_context("lw x13, 0(x8)", IsaDecodeContext::RV64)
                    .expect("decode deliberately misaligned word load");
            let lw = build_instruction_sequence(lw, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            let effective = scalar_base_load(&lw, 8);
            assert!(!effective.is_multiple_of(4), "{pattern:?}: {lw:#?}");
            let end = effective + 3;
            let (minimum, maximum) = config.memory_access_config.memory_base_address_range;
            assert!(
                effective >= minimum && end <= maximum,
                "{pattern:?}: {lw:#?}"
            );
            if let Some(boundary) = boundary {
                assert_ne!(effective / boundary, end / boundary, "{pattern:?}: {lw:#?}");
            }
        }
    }

    #[test]
    fn scalar_memory_contracts_reject_missing_or_empty_legal_domains() {
        let mut rng = StdRng::seed_from_u64(0x5343_414c_4552_5253);
        let instruction =
            RiscvInstruction::decode_asm_with_context("ld x13, 0(x0)", IsaDecodeContext::RV64)
                .expect("decode x0-base doubleword load");
        let mut config = test_random_config();
        config.memory_access_config.address_patterns.clear();
        let error = build_instruction_sequence(instruction.clone(), &mut rng, &config)
            .expect_err("missing scalar address strategy must not imply one");
        assert!(error.to_string().contains("address_patterns"), "{error}");

        config.memory_access_config.address_patterns =
            vec![riscv_instruction_types::MemoryAddressPattern::AlignedInterior];
        config
            .memory_access_config
            .memory_base_register_number_range = (9, 9);
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("mutable x0 base should be rewritten inside its explicit register domain");
        assert_eq!(
            sequence.instruction.memory_operands()[0]
                .base_register
                .as_ref()
                .expect("rewritten load has a base")
                .register
                .physical_number,
            9
        );

        config.memory_access_config.memory_base_address_range = (0x1000, 0x1006);
        let instruction =
            RiscvInstruction::decode_asm_with_context("ld x13, 0(x8)", IsaDecodeContext::RV64)
                .expect("decode too-wide load");
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("seven-byte window cannot hold an eight-byte load");
        assert!(error.to_string().contains("no base"), "{error}");

        config.memory_access_config.memory_base_address_range = (0x1000, 0x10ff);
        config.memory_access_config.cache_block_size_bytes = None;
        let cbo =
            RiscvInstruction::decode_asm_with_context("cbo.zero (x8)", IsaDecodeContext::RV64)
                .expect("decode CBO.ZERO");
        let error = build_instruction_sequence(cbo.clone(), &mut rng, &config)
            .expect_err("CBO size is a platform property, not an implied default");
        assert!(
            error.to_string().contains("cache_block_size_bytes"),
            "{error}"
        );
        config.memory_access_config.cache_block_size_bytes = Some(64);
        let cbo = build_instruction_sequence(cbo, &mut rng, &config)
            .expect("explicit 64-byte CBO contract should build");
        assert_scalar_memory_sequence_is_safe(&cbo, &config);
    }

    #[test]
    fn every_catalog_scalar_memory_variant_has_an_exact_safe_footprint() {
        const MEMORY_OWNERS: [&str; 19] = [
            "D", "F", "H", "I", "Q", "Zaamo", "Zabha", "Zacas", "Zalasr", "Zalrsc", "Zca", "Zcb",
            "Zcd", "Zcf", "Zfhmin", "Zicbom", "Zicbop", "Zicboz", "Zicfiss",
        ];

        fn audit_extension_sequences(
            sequences: Vec<Result<InstructionSequence<RiscvInstruction>, RandomGenerationError>>,
            config: &RandomConfig,
            label: &str,
            counts: &mut [usize; 3],
        ) {
            for result in sequences {
                let sequence = result
                    .unwrap_or_else(|error| panic!("{label} sequence generation failed: {error}"));
                let Some(access) = assert_scalar_memory_sequence_is_safe(&sequence, config) else {
                    continue;
                };
                match access {
                    riscv_instruction_types::RuntimeMemoryAccess::Fixed { .. } => counts[0] += 1,
                    riscv_instruction_types::RuntimeMemoryAccess::CacheBlock => counts[1] += 1,
                    riscv_instruction_types::RuntimeMemoryAccess::Prefetch => counts[2] += 1,
                    riscv_instruction_types::RuntimeMemoryAccess::Vector => unreachable!(),
                }
            }
        }

        let mut rng = StdRng::seed_from_u64(0x5343_414c_4341_5441);
        let mut counts = [0usize; 3];
        for extension in all::<RV32Extensions>()
            .filter(|extension| MEMORY_OWNERS.contains(&extension.to_string().as_str()))
        {
            let mut config = rv32_test_random_config(extension);
            config.isa_profile = IsaProfile::new(XLen::X32, Some(FLen::F128));
            config.memory_access_config.memory_base_address_range = (0x8000_2000, 0x8000_3fff);
            config.memory_access_config.address_patterns =
                vec![riscv_instruction_types::MemoryAddressPattern::AlignedInterior];
            audit_extension_sequences(
                extension.all_instruction_sequences_for_test(&mut rng, &config, 1),
                &config,
                &format!("RV32 {extension}"),
                &mut counts,
            );
        }
        for extension in all::<RV64Extensions>()
            .filter(|extension| MEMORY_OWNERS.contains(&extension.to_string().as_str()))
        {
            let mut config = rv64_test_random_config(extension);
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F128));
            config.memory_access_config.memory_base_address_range = (0x8000_2000, 0x8000_3fff);
            config.memory_access_config.address_patterns =
                vec![riscv_instruction_types::MemoryAddressPattern::AlignedInterior];
            audit_extension_sequences(
                extension.all_instruction_sequences_for_test(&mut rng, &config, 1),
                &config,
                &format!("RV64 {extension}"),
                &mut counts,
            );
        }

        assert_eq!(counts, [441, 8, 6]);
        assert_eq!(counts.iter().sum::<usize>(), 455);
    }

    #[test]
    fn every_lr_sc_catalog_variant_exposes_typed_operation_metadata() {
        use riscv_instruction_types::LrScSequenceOperation as Operation;

        let suffixes = ["", ".aq", ".rl", ".aqrl"];
        let cases = [
            (IsaDecodeContext::RV32, "lr.w", Operation::LoadReservedWord),
            (
                IsaDecodeContext::RV32,
                "sc.w",
                Operation::StoreConditionalWord,
            ),
            (IsaDecodeContext::RV64, "lr.w", Operation::LoadReservedWord),
            (
                IsaDecodeContext::RV64,
                "sc.w",
                Operation::StoreConditionalWord,
            ),
            (
                IsaDecodeContext::RV64,
                "lr.d",
                Operation::LoadReservedDoubleword,
            ),
            (
                IsaDecodeContext::RV64,
                "sc.d",
                Operation::StoreConditionalDoubleword,
            ),
        ];

        let mut observed = 0usize;
        for (context, mnemonic, expected) in cases {
            for suffix in suffixes {
                let asm = if mnemonic.starts_with("lr.") {
                    format!("{mnemonic}{suffix} x13, (x8)")
                } else {
                    format!("{mnemonic}{suffix} x13, x14, (x8)")
                };
                let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                assert_eq!(
                    instruction.sequence_lr_sc_operation(),
                    Some(expected),
                    "{asm}"
                );
                observed += 1;
            }
        }
        assert_eq!(observed, 24);
    }

    fn lr_sc_test_config(profile: IsaProfile) -> RandomConfig {
        let mut config = test_random_config();
        config.isa_profile = profile;
        config.memory_access_config.memory_base_address_range = (0x8000_2000, 0x8000_20ff);
        config.memory_access_config.address_patterns =
            vec![riscv_instruction_types::MemoryAddressPattern::AlignedInterior];
        config.register_operand_config.integer_register_number_range = (13, 20);
        config
    }

    #[test]
    fn store_conditional_requires_an_explicit_outcome_contract() {
        let mut rng = StdRng::seed_from_u64(0x5343_5f4d_4953_5349);
        let mut config = lr_sc_test_config(IsaProfile::rv64());
        config
            .lr_sc_execution_config
            .store_conditional_scenarios
            .clear();
        config.lr_sc_execution_config.eventuality_region = false;
        config
            .lr_sc_execution_config
            .reservation_set_has_no_external_writers = false;
        config
            .lr_sc_execution_config
            .trap_handlers_preserve_forced_failure = false;
        let instruction = RiscvInstruction::decode_asm_with_context(
            "sc.d x13, x14, (x8)",
            IsaDecodeContext::RV64,
        )
        .expect("decode SC.D");
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("an unpaired SC must not guess an architectural result");
        assert!(
            error
                .to_string()
                .contains("store_conditional_scenarios is empty"),
            "{error}"
        );
    }

    #[test]
    fn constrained_store_conditional_success_retries_the_generated_target() {
        let mut rng = StdRng::seed_from_u64(0x5343_5f53_5543_4345);
        for (context, profile, asm, helper) in [
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                "sc.w.aqrl x13, x14, (x8)",
                "lr.w x0, (x8)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "sc.d.rl x13, x14, (x8)",
                "lr.d x0, (x8)",
            ),
        ] {
            let mut config = lr_sc_test_config(profile);
            config
                .lr_sc_execution_config
                .store_conditional_scenarios = vec![
                riscv_instruction_types::StoreConditionalScenario::ConstrainedLoopEventuallySucceeds,
            ];
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(
                pre[pre.len() - 2].starts_with(".Lriscv_lrsc_retry_")
                    && pre[pre.len() - 2].ends_with(':'),
                "missing retry label: {pre:?}"
            );
            assert_eq!(pre.last().map(String::as_str), Some(helper));

            let operands = sequence.instruction.register_operands();
            let status = operands
                .iter()
                .find(|operand| operand.name == "xd")
                .expect("SC exposes xd")
                .register
                .physical_number;
            let sources = operands
                .iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<HashSet<_>>();
            assert_ne!(status, 0);
            assert!(!sources.contains(&status));
            assert!(matches!(
                sequence.post_instructions.first(),
                Some(RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                    rs,
                    label
                })) if ValidatedValue::get(rs) == status
                    && label.starts_with(".Lriscv_lrsc_retry_")
            ));
            assert_sequence_roundtrip_with_context(&sequence, context);
        }
    }

    #[test]
    fn forced_store_conditional_failure_uses_an_intervening_sc() {
        let mut rng = StdRng::seed_from_u64(0x5343_5f46_4149_4c53);
        let mut config = lr_sc_test_config(IsaProfile::rv64());
        config.lr_sc_execution_config.store_conditional_scenarios =
            vec![riscv_instruction_types::StoreConditionalScenario::ForcedFailureByInterveningSc];
        config.lr_sc_execution_config.eventuality_region = false;
        config
            .lr_sc_execution_config
            .reservation_set_has_no_external_writers = false;
        let instruction = RiscvInstruction::decode_asm_with_context(
            "sc.d.aq x13, x14, (x8)",
            IsaDecodeContext::RV64,
        )
        .expect("decode SC.D.AQ");
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build forced-failure SC capsule");
        let pre = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert_eq!(
            &pre[pre.len() - 2..],
            ["lr.d x0, (x8)", "sc.d x0, x0, (x8)"]
        );
        assert!(sequence.post_instructions.is_empty());
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
    }

    #[test]
    fn load_reserved_clears_its_reservation_before_the_next_sequence() {
        let mut rng = StdRng::seed_from_u64(0x4c52_5f43_4c45_4152);
        for (context, profile, asm, cleanup) in [
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                "lr.w.aq x13, (x8)",
                "sc.w x0, x0, (x8)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "lr.d.aqrl x13, (x8)",
                "sc.d x0, x0, (x8)",
            ),
        ] {
            let config = lr_sc_test_config(profile);
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
            assert_eq!(
                sequence
                    .post_instructions
                    .first()
                    .map(ToString::to_string)
                    .as_deref(),
                Some(cleanup)
            );
            assert_sequence_roundtrip_with_context(&sequence, context);
        }
    }

    #[test]
    fn invalid_lr_sc_capability_combinations_are_rejected_without_fallback() {
        use riscv_instruction_types::StoreConditionalScenario as Scenario;

        let mut config = RandomConfig::default();
        config.lr_sc_execution_config.store_conditional_scenarios =
            vec![Scenario::ConstrainedLoopEventuallySucceeds];
        let error = config
            .validate()
            .expect_err("eventual success without an eventuality region must fail");
        assert!(error.to_string().contains("eventuality_region=true"));

        config.lr_sc_execution_config.eventuality_region = true;
        let error = config
            .validate()
            .expect_err("eventual success with external writers must fail");
        assert!(
            error
                .to_string()
                .contains("reservation_set_has_no_external_writers=true")
        );

        config.lr_sc_execution_config.store_conditional_scenarios =
            vec![Scenario::ForcedFailureByInterveningSc];
        config.lr_sc_execution_config.eventuality_region = false;
        let error = config
            .validate()
            .expect_err("forced failure without a trap-handler contract must fail");
        assert!(
            error
                .to_string()
                .contains("trap_handlers_preserve_forced_failure=true")
        );
    }

    #[test]
    fn restricted_immediate_empty_domains_fail_without_retry_exhaustion() {
        let mut rng = StdRng::seed_from_u64(0x454d_5054_595f_444f);
        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (1, 1),
                ..MemoryAccessConfig::default()
            },
            edge_case_probability: 1.0,
            ..RandomConfig::default()
        };
        let error = <RestrictedUImmediate1Mul2<true> as Random>::random_with_rng(&mut rng, &config)
            .expect_err("1 is not divisible by 2");
        assert!(error.to_string().contains("contains no value"), "{error}");
        assert!(!error.to_string().contains("exhausted"), "{error}");

        let config = RandomConfig {
            memory_access_config: MemoryAccessConfig {
                memory_offset_immediate_range: (0, 31),
                ..MemoryAccessConfig::default()
            },
            edge_case_probability: 1.0,
            ..RandomConfig::default()
        };
        let error = <RestrictedUImmediate8ForbiddenRange0To31<true> as Random>::random_with_rng(
            &mut rng, &config,
        )
        .expect_err("the configured domain contains only forbidden values");
        assert!(error.to_string().contains("contains no value"), "{error}");
        assert!(!error.to_string().contains("exhausted"), "{error}");
    }

    #[test]
    fn restricted_register_domains_generate_exactly_or_return_a_direct_error() {
        let config = RandomConfig {
            edge_case_probability: 1.0,
            ..RandomConfig::default()
        };
        let mut rng = StdRng::seed_from_u64(0x5245_4749_5354_4552);

        macro_rules! assert_generates {
            ($operand_type:ty) => {
                for _ in 0..64 {
                    <$operand_type as Random>::random_with_rng(&mut rng, &config).unwrap_or_else(
                        |error| {
                            panic!(
                                "forced-edge generation failed for {}: {error}",
                                stringify!($operand_type)
                            )
                        },
                    );
                }
            };
        }
        assert_generates!(RestrictedIntegerRegisterXdForbidden0_2);
        assert_generates!(RestrictedIntegerRegisterXdForbiddenRange0To0);
        assert_generates!(RestrictedIntegerRegisterXs1ForbiddenRange0To0);
        assert_generates!(RestrictedIntegerRegisterXs2ForbiddenRange0To0);
        assert_generates!(RestrictedIntegerRegisterXdMul2);
        assert_generates!(RestrictedIntegerRegisterXs2Mul2);
        assert_generates!(RestrictedIntegerRegisterXdMul2Range0To30);
        assert_generates!(RestrictedIntegerRegisterXs2Mul2Range0To30);

        let invalid = RandomConfig {
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (0, 0),
                ..RegisterOperandConfig::default()
            },
            edge_case_probability: 1.0,
            ..RandomConfig::default()
        };
        let error = <RestrictedIntegerRegisterXdForbiddenRange0To0 as Random>::random_with_rng(
            &mut rng, &invalid,
        )
        .expect_err("x0 is forbidden and no other configured register is available");
        assert!(error.to_string().contains("contains no value"), "{error}");
        assert!(!error.to_string().contains("exhausted"), "{error}");
    }

    #[test]
    fn scalar_dynamic_rounding_saves_selects_and_restores_frm() {
        let mut rng = StdRng::seed_from_u64(0x4652_4d5f_4459_4e41);
        for frm in 0..=4 {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F64));
            config
                .floating_point_execution_config
                .dynamic_rounding_modes = vec![frm];
            config.floating_point_execution_config.fflags_initial_values = vec![0];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "fadd.s f1, f2, f3, dyn",
                IsaDecodeContext::RV64,
            )
            .expect("decode dynamic FADD.S");
            assert_eq!(instruction.sequence_floating_rounding_mode(), Some(7));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build dynamic frm={frm}: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert_eq!(
                &pre[pre.len() - 4..],
                &[
                    "csrrs x28, frm, x0".to_string(),
                    format!("csrrwi x0, frm, {frm}"),
                    "csrrs x29, fflags, x0".to_string(),
                    "csrrwi x0, fflags, 0".to_string(),
                ]
            );
            assert!(
                pre.iter()
                    .any(|instruction| instruction == "flw f2, 0(x28)")
            );
            assert!(
                pre.iter()
                    .any(|instruction| instruction == "flw f3, 0(x28)")
            );
            assert!(matches!(
                sequence.pre_instructions.first(),
                Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    purpose: LoadImmediatePurpose::FloatingPointSourceAddress,
                    ..
                }))
            ));
            assert_eq!(
                post,
                vec![
                    "csrrw x30, fflags, x29".to_string(),
                    "csrrw x0, frm, x28".to_string(),
                ]
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }

        let static_instruction = RiscvInstruction::decode_asm_with_context(
            "fadd.s f1, f2, f3, rne",
            IsaDecodeContext::RV64,
        )
        .expect("decode static FADD.S");
        assert_eq!(
            static_instruction.sequence_floating_rounding_mode(),
            Some(0)
        );
        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .dynamic_rounding_modes
            .clear();
        let sequence = build_instruction_sequence(static_instruction, &mut rng, &config)
            .expect("static rm does not need a dynamic frm contract");
        assert!(
            sequence
                .pre_instructions
                .iter()
                .all(|instruction| !instruction.to_string().contains("frm"))
        );
        assert_eq!(
            sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["csrrw x29, fflags, x28".to_string()]
        );

        let no_rm =
            RiscvInstruction::decode_asm_with_context("fsgnj.s f1, f2, f3", IsaDecodeContext::RV64)
                .expect("decode FSGNJ.S");
        assert_eq!(no_rm.sequence_floating_rounding_mode(), None);
    }

    #[test]
    fn scalar_dynamic_rounding_rejects_missing_or_invalid_contracts() {
        let mut rng = StdRng::seed_from_u64(0x4652_4d5f_4552_524f);
        let dynamic = || {
            RiscvInstruction::decode_asm_with_context(
                "fcvt.s.w f1, x13, dyn",
                IsaDecodeContext::RV64,
            )
            .expect("decode dynamic FCVT.S.W")
        };

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .dynamic_rounding_modes
            .clear();
        let error = build_instruction_sequence(dynamic(), &mut rng, &config)
            .expect_err("dynamic rm without frm values must fail");
        assert!(error.to_string().contains("requires a nonempty"));

        config
            .floating_point_execution_config
            .dynamic_rounding_modes = vec![0];
        config.csr_execution_config.floating_state_enabled = false;
        let error = build_instruction_sequence(dynamic(), &mut rng, &config)
            .expect_err("dynamic rm with floating state off must fail");
        assert!(error.to_string().contains("floating_state_enabled=true"));

        config.csr_execution_config.floating_state_enabled = true;
        config.register_operand_config.integer_register_number_range = (13, 31);
        let error = build_instruction_sequence(dynamic(), &mut rng, &config)
            .expect_err("dynamic frm scratch range must be reserved");
        assert!(error.to_string().contains("must be disjoint"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .dynamic_rounding_modes = vec![5];
        let error = config.validate().expect_err("frm=5 is reserved");
        assert!(error.to_string().contains("reserved frm encoding 5"));

        config
            .floating_point_execution_config
            .dynamic_rounding_modes = vec![0, 0];
        let error = config
            .validate()
            .expect_err("duplicate frm encodings must not silently add selection weight");
        assert!(error.to_string().contains("duplicate frm encoding 0"));
    }

    #[test]
    fn floating_fflags_capsule_initializes_captures_and_restores_with_strict_contracts() {
        let mut rng = StdRng::seed_from_u64(0x4646_4c41_4753_4352);
        for initial_fflags in [0u8, 1, 2, 4, 8, 16, 31] {
            let mut config = test_random_config();
            config.floating_point_execution_config.fflags_initial_values = vec![initial_fflags];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "fclass.s x13, f2",
                IsaDecodeContext::RV64,
            )
            .expect("decode FCLASS.S");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build fflags={initial_fflags:#x}: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert_eq!(
                &pre[pre.len() - 2..],
                &[
                    "csrrs x28, fflags, x0".to_string(),
                    format!("csrrwi x0, fflags, {initial_fflags}"),
                ]
            );
            assert_eq!(
                sequence
                    .post_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
                vec!["csrrw x29, fflags, x28".to_string()]
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }

        let destination_only = || {
            RiscvInstruction::decode_asm_with_context(
                "fcvt.s.w f1, x13, rne",
                IsaDecodeContext::RV64,
            )
            .expect("decode FCVT.S.W")
        };
        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .fflags_initial_values
            .clear();
        let error = build_instruction_sequence(destination_only(), &mut rng, &config)
            .expect_err("floating execution without an fflags baseline must fail");
        assert!(error.to_string().contains("fflags_initial_values contract"));

        let mut config = test_random_config();
        config.floating_point_execution_config.fflags_initial_values = vec![32];
        let error = config
            .validate()
            .expect_err("fflags bits outside the architectural CSR must fail");
        assert!(error.to_string().contains("outside the 5-bit fflags"));

        let mut config = test_random_config();
        config.floating_point_execution_config.fflags_initial_values = vec![0, 0];
        let error = config
            .validate()
            .expect_err("duplicate fflags values must not change selection weight");
        assert!(error.to_string().contains("duplicate value 0x0"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .dynamic_rounding_modes = vec![0];
        config.floating_point_execution_config.fflags_initial_values = vec![0];
        config.csr_execution_config.scratch_register_number_range = (28, 29);
        let dynamic = RiscvInstruction::decode_asm_with_context(
            "fcvt.s.w f1, x13, dyn",
            IsaDecodeContext::RV64,
        )
        .expect("decode dynamic FCVT.S.W");
        let error = build_instruction_sequence(dynamic, &mut rng, &config)
            .expect_err("frm plus fflags requires three simultaneous scratch registers");
        assert!(error.to_string().contains("2 of 3 required"));

        let mut config = test_random_config();
        config.csr_execution_config.floating_state_enabled = false;
        let error = build_instruction_sequence(destination_only(), &mut rng, &config)
            .expect_err("FS-off must reject the fflags capsule even without f-register sources");
        assert!(error.to_string().contains("floating_state_enabled=true"));
    }

    #[test]
    fn scalar_floating_bit_sampler_covers_h_bf16_s_d_and_q_without_truncation() {
        let mut rng = StdRng::seed_from_u64(0x4650_5f42_4954_5331);
        for (format, width, exponent_bits, fraction_bits, positive_one) in [
            (
                ScalarFloatingPointFormat::Binary16,
                16u32,
                5u32,
                10u32,
                0x3c00u128,
            ),
            (ScalarFloatingPointFormat::BFloat16, 16, 8, 7, 0x3f80),
            (ScalarFloatingPointFormat::Binary32, 32, 8, 23, 0x3f80_0000),
            (
                ScalarFloatingPointFormat::Binary64,
                64,
                11,
                52,
                0x3ff0_0000_0000_0000,
            ),
            (
                ScalarFloatingPointFormat::Binary128,
                128,
                15,
                112,
                0x3fff_0000_0000_0000_0000_0000_0000_0000,
            ),
        ] {
            assert_eq!(
                riscv_instruction_types::sample_scalar_floating_point_bits(
                    &mut rng,
                    format,
                    ScalarFloatingPointValuePattern::PositiveOne,
                ),
                positive_one
            );
            let sign_bit = 1u128 << (width - 1);
            let exponent_bias = (1u128 << (exponent_bits - 1)) - 1;
            for (pattern, expected) in [
                (ScalarFloatingPointValuePattern::MinSubnormal, 1),
                (
                    ScalarFloatingPointValuePattern::NegativeMinSubnormal,
                    sign_bit | 1,
                ),
                (
                    ScalarFloatingPointValuePattern::MaxSubnormal,
                    (1u128 << fraction_bits) - 1,
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeMaxSubnormal,
                    sign_bit | ((1u128 << fraction_bits) - 1),
                ),
                (
                    ScalarFloatingPointValuePattern::MinNormal,
                    1u128 << fraction_bits,
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeMinNormal,
                    sign_bit | (1u128 << fraction_bits),
                ),
                (
                    ScalarFloatingPointValuePattern::PositiveOneBelow,
                    positive_one - 1,
                ),
                (
                    ScalarFloatingPointValuePattern::PositiveOneAbove,
                    positive_one + 1,
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeOneTowardZero,
                    sign_bit | (positive_one - 1),
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeOneAwayFromZero,
                    sign_bit | (positive_one + 1),
                ),
                (
                    ScalarFloatingPointValuePattern::PositiveHalf,
                    (exponent_bias - 1) << fraction_bits,
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeHalf,
                    sign_bit | ((exponent_bias - 1) << fraction_bits),
                ),
                (
                    ScalarFloatingPointValuePattern::PositiveTwo,
                    (exponent_bias + 1) << fraction_bits,
                ),
                (
                    ScalarFloatingPointValuePattern::NegativeTwo,
                    sign_bit | ((exponent_bias + 1) << fraction_bits),
                ),
            ] {
                assert_eq!(
                    riscv_instruction_types::sample_scalar_floating_point_bits(
                        &mut rng, format, pattern,
                    ),
                    expected,
                    "{format:?} {pattern:?}"
                );
            }
            let exponent_ones = (1u128 << exponent_bits) - 1;
            let exponent_mask = exponent_ones << fraction_bits;
            let fraction_mask = (1u128 << fraction_bits) - 1;
            let quiet_bit = 1u128 << (fraction_bits - 1);
            let max_finite = ((exponent_ones - 1) << fraction_bits) | fraction_mask;
            assert_eq!(
                riscv_instruction_types::sample_scalar_floating_point_bits(
                    &mut rng,
                    format,
                    ScalarFloatingPointValuePattern::MaxFinite,
                ),
                max_finite
            );
            assert_eq!(
                riscv_instruction_types::sample_scalar_floating_point_bits(
                    &mut rng,
                    format,
                    ScalarFloatingPointValuePattern::NegativeMaxFinite,
                ),
                sign_bit | max_finite
            );
            let quiet = riscv_instruction_types::sample_scalar_floating_point_bits(
                &mut rng,
                format,
                ScalarFloatingPointValuePattern::QuietNan,
            );
            assert_eq!(quiet & exponent_mask, exponent_mask);
            assert_ne!(quiet & quiet_bit, 0);
            assert_ne!(quiet & fraction_mask, 0);
            let signaling = riscv_instruction_types::sample_scalar_floating_point_bits(
                &mut rng,
                format,
                ScalarFloatingPointValuePattern::SignalingNan,
            );
            assert_eq!(signaling & exponent_mask, exponent_mask);
            assert_eq!(signaling & quiet_bit, 0);
            assert_ne!(signaling & fraction_mask, 0);
            let random = riscv_instruction_types::sample_scalar_floating_point_bits(
                &mut rng,
                format,
                ScalarFloatingPointValuePattern::RandomBits,
            );
            if width < 128 {
                assert_eq!(random >> width, 0);
            }
        }
    }

    #[test]
    fn scalar_floating_nan_sampler_covers_payload_boundaries_classes_and_signs() {
        let mut rng = StdRng::seed_from_u64(0x4e41_4e50_4159_4c44);
        for (format, width, exponent_bits, fraction_bits) in [
            (ScalarFloatingPointFormat::Binary16, 16u32, 5u32, 10u32),
            (ScalarFloatingPointFormat::BFloat16, 16, 8, 7),
            (ScalarFloatingPointFormat::Binary32, 32, 8, 23),
            (ScalarFloatingPointFormat::Binary64, 64, 11, 52),
            (ScalarFloatingPointFormat::Binary128, 128, 15, 112),
        ] {
            let sign_bit = 1u128 << (width - 1);
            let exponent_mask = ((1u128 << exponent_bits) - 1) << fraction_bits;
            let quiet_bit = 1u128 << (fraction_bits - 1);
            let payload_mask = quiet_bit - 1;
            for class in [
                ScalarFloatingPointValuePattern::QuietNan,
                ScalarFloatingPointValuePattern::SignalingNan,
            ] {
                for payload_pattern in [
                    ScalarFloatingPointNanPayloadPattern::Minimum,
                    ScalarFloatingPointNanPayloadPattern::Maximum,
                    ScalarFloatingPointNanPayloadPattern::Alternating,
                    ScalarFloatingPointNanPayloadPattern::Random,
                ] {
                    for sign in [
                        ScalarFloatingPointNanSign::Positive,
                        ScalarFloatingPointNanSign::Negative,
                    ] {
                        let bits = riscv_instruction_types::sample_scalar_floating_point_bits_with_nan_strategy(
                            &mut rng,
                            format,
                            class,
                            payload_pattern,
                            sign,
                        );
                        assert_eq!(bits & exponent_mask, exponent_mask);
                        assert_eq!(
                            bits & sign_bit != 0,
                            sign == ScalarFloatingPointNanSign::Negative
                        );
                        assert_eq!(
                            bits & quiet_bit != 0,
                            class == ScalarFloatingPointValuePattern::QuietNan
                        );
                        let payload = bits & payload_mask;
                        match payload_pattern {
                            ScalarFloatingPointNanPayloadPattern::Minimum => assert_eq!(
                                payload,
                                if class == ScalarFloatingPointValuePattern::QuietNan {
                                    0
                                } else {
                                    1
                                }
                            ),
                            ScalarFloatingPointNanPayloadPattern::Maximum => {
                                assert_eq!(payload, payload_mask)
                            }
                            ScalarFloatingPointNanPayloadPattern::Alternating => assert_eq!(
                                payload,
                                0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaau128 & payload_mask
                            ),
                            ScalarFloatingPointNanPayloadPattern::Random => {
                                assert_eq!(payload & !payload_mask, 0)
                            }
                        }
                        if class == ScalarFloatingPointValuePattern::SignalingNan {
                            assert_ne!(payload, 0, "sNaN must not collapse into infinity");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scalar_floating_sources_use_format_specific_scratch_load_capsules() {
        for (context, profile, asm, expected_stores, expected_load) in [
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F128)),
                "fsqrt.h f1, f2, rne",
                vec!["sh x29, 0(x28)"],
                "flh f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F128)),
                "fsqrt.s f1, f2, rne",
                vec!["sw x29, 0(x28)"],
                "flw f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F128)),
                "fsqrt.d f1, f2, rne",
                vec!["sw x29, 0(x28)", "sw x29, 4(x28)"],
                "fld f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F128)),
                "fsqrt.q f1, f2, rne",
                vec![
                    "sw x29, 0(x28)",
                    "sw x29, 4(x28)",
                    "sw x29, 8(x28)",
                    "sw x29, 12(x28)",
                ],
                "flq f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fsqrt.d f1, f2, rne",
                vec!["sd x29, 0(x28)"],
                "fld f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fsqrt.q f1, f2, rne",
                vec!["sd x29, 0(x28)", "sd x29, 8(x28)"],
                "flq f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fcvt.s.bf16 f1, f2",
                vec!["sw x29, 0(x28)"],
                "flw f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fcvt.d.s f1, f2",
                vec!["sw x29, 0(x28)"],
                "flw f2, 0(x28)",
            ),
        ] {
            let mut config = test_random_config();
            config.isa_profile = profile;
            config.floating_point_execution_config.source_value_patterns =
                vec![ScalarFloatingPointValuePattern::PositiveOne];
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut rng = StdRng::seed_from_u64(0x4650_5f53_5243_4531);
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
            assert!(matches!(
                sequence.pre_instructions.first(),
                Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    purpose: LoadImmediatePurpose::FloatingPointSourceAddress,
                    ..
                }))
            ));
            let rendered = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let stores = rendered
                .iter()
                .filter(|instruction| {
                    instruction.starts_with("sh ")
                        || instruction.starts_with("sw ")
                        || instruction.starts_with("sd ")
                })
                .map(String::as_str)
                .collect::<Vec<_>>();
            assert_eq!(stores, expected_stores, "{asm}");
            assert!(
                rendered
                    .iter()
                    .any(|instruction| instruction == expected_load)
            );
            if asm == "fcvt.s.bf16 f1, f2" {
                assert!(
                    rendered
                        .iter()
                        .any(|instruction| instruction == "li x29, 4294918016"),
                    "BF16 must be boxed through the F-only SW/FLW path: {rendered:?}"
                );
            }
            assert_sequence_roundtrip_with_context(&sequence, context);
        }

        let mut config = test_random_config();
        config.floating_point_execution_config.source_value_patterns =
            vec![ScalarFloatingPointValuePattern::PositiveOne];
        let aliased = RiscvInstruction::decode_asm_with_context(
            "fadd.s f1, f2, f2, rne",
            IsaDecodeContext::RV64,
        )
        .expect("decode aliased FADD.S");
        let mut rng = StdRng::seed_from_u64(0x4650_5f41_4c49_4153);
        let sequence = build_instruction_sequence(aliased, &mut rng, &config)
            .expect("one physical source register should be initialized once");
        assert_eq!(
            sequence
                .pre_instructions
                .iter()
                .filter(|instruction| instruction.to_string() == "flw f2, 0(x28)")
                .count(),
            1
        );
    }

    #[test]
    fn scalar_floating_source_sequence_honors_nan_payload_and_sign_domains() {
        for (class, payload, sign, expected_raw) in [
            (
                ScalarFloatingPointValuePattern::QuietNan,
                ScalarFloatingPointNanPayloadPattern::Minimum,
                ScalarFloatingPointNanSign::Positive,
                0x7fc0_0000u128,
            ),
            (
                ScalarFloatingPointValuePattern::QuietNan,
                ScalarFloatingPointNanPayloadPattern::Maximum,
                ScalarFloatingPointNanSign::Negative,
                0xffff_ffff,
            ),
            (
                ScalarFloatingPointValuePattern::SignalingNan,
                ScalarFloatingPointNanPayloadPattern::Minimum,
                ScalarFloatingPointNanSign::Negative,
                0xff80_0001,
            ),
        ] {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F128));
            config.floating_point_execution_config.source_value_patterns = vec![class];
            config
                .floating_point_execution_config
                .source_nan_payload_patterns = vec![payload];
            config.floating_point_execution_config.source_nan_signs = vec![sign];
            config
                .floating_point_execution_config
                .source_boxing_patterns = vec![ScalarFloatingPointBoxingPattern::Valid];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "fclass.s x13, f2",
                IsaDecodeContext::RV64,
            )
            .expect("decode FCLASS.S");
            let mut rng = StdRng::seed_from_u64(0x4e41_4e53_4551_5545);
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {class:?}/{payload:?}/{sign:?}: {error}"));
            let rendered = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(
                rendered
                    .iter()
                    .any(|helper| helper == &format!("li x29, {expected_raw}")),
                "wrong S raw NaN for {class:?}/{payload:?}/{sign:?}: {rendered:?}"
            );
            assert!(rendered.iter().any(|helper| helper == "sw x29, 0(x28)"));
            assert!(rendered.iter().any(|helper| helper == "flw f2, 0(x28)"));
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn invalid_nan_boxes_use_full_flen_transfers_and_equal_width_empty_domains_fail() {
        for (
            context,
            profile,
            asm,
            format_width,
            expected_raw,
            expected_store,
            expected_store_count,
            expected_load,
        ) in [
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F32)),
                "fclass.h x13, f2",
                16u32,
                0x3c00u128,
                "sw ",
                1usize,
                "flw f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F32)),
                "fcvt.s.bf16 f1, f2",
                16,
                0x3f80,
                "sw ",
                1,
                "flw f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F64)),
                "fclass.s x13, f2",
                32,
                0x3f80_0000,
                "sw ",
                2,
                "fld f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F64)),
                "fclass.s x13, f2",
                32,
                0x3f80_0000,
                "sd ",
                1,
                "fld f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::new(XLen::X32, Some(FLen::F128)),
                "fclass.d x13, f2",
                64,
                0x3ff0_0000_0000_0000,
                "sw ",
                4,
                "flq f2, 0(x28)",
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fclass.d x13, f2",
                64,
                0x3ff0_0000_0000_0000,
                "sd ",
                2,
                "flq f2, 0(x28)",
            ),
        ] {
            let mut config = test_random_config();
            config.isa_profile = profile;
            config.floating_point_execution_config.source_value_patterns =
                vec![ScalarFloatingPointValuePattern::PositiveOne];
            config
                .floating_point_execution_config
                .source_boxing_patterns = vec![ScalarFloatingPointBoxingPattern::InvalidUpperZero];
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut rng = StdRng::seed_from_u64(0x494e_5641_4c49_4442);
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build invalid-box `{asm}`: {error}"));
            let rendered = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert_eq!(
                rendered
                    .iter()
                    .filter(|instruction| instruction.starts_with(expected_store))
                    .count(),
                expected_store_count,
                "{asm}: {rendered:?}"
            );
            assert!(
                rendered
                    .iter()
                    .any(|instruction| instruction == expected_load),
                "{asm}: {rendered:?}"
            );

            let chunk_width = u32::from(profile.xlen.bits());
            let mut storage_bits = 0u128;
            let mut chunk_index = 0u32;
            for instruction in &sequence.pre_instructions {
                if let RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    immediate,
                    purpose: LoadImmediatePurpose::Generic,
                    ..
                }) = instruction
                {
                    let chunk = match immediate {
                        XLenImmediate::X32(value) => u128::from(*value as u32),
                        XLenImmediate::X64(value) => u128::from(*value as u64),
                    };
                    storage_bits |= chunk << (chunk_index * chunk_width);
                    chunk_index += 1;
                }
            }
            assert_eq!(chunk_index as usize, expected_store_count, "{asm}");
            let format_mask = (1u128 << format_width) - 1;
            assert_eq!(storage_bits & format_mask, expected_raw, "{asm}");
            let flen_width = u32::from(profile.flen.expect("test FLEN").bits());
            let full_mask = if flen_width == 128 {
                u128::MAX
            } else {
                (1u128 << flen_width) - 1
            };
            assert_ne!(
                storage_bits >> format_width,
                full_mask >> format_width,
                "{asm} accidentally constructed a valid NaN-box"
            );
            assert_sequence_roundtrip_with_context(&sequence, context);
        }

        for boxing in [
            ScalarFloatingPointBoxingPattern::InvalidUpperAlternating,
            ScalarFloatingPointBoxingPattern::InvalidUpperRandom,
        ] {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F32));
            config.floating_point_execution_config.source_value_patterns =
                vec![ScalarFloatingPointValuePattern::PositiveOne];
            config
                .floating_point_execution_config
                .source_boxing_patterns = vec![boxing];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "fclass.h x13, f2",
                IsaDecodeContext::RV64,
            )
            .expect("decode FCLASS.H");
            let mut rng = StdRng::seed_from_u64(0x424f_5849_4e47_5041);
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {boxing:?}: {error}"));
            let storage = sequence
                .pre_instructions
                .iter()
                .find_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate: XLenImmediate::X64(value),
                        purpose: LoadImmediatePurpose::Generic,
                        ..
                    }) => Some(*value as u64 as u32),
                    _ => None,
                })
                .expect("invalid H source storage");
            assert_eq!(storage & 0xffff, 0x3c00, "{boxing:?}");
            assert_ne!(storage >> 16, u32::from(u16::MAX), "{boxing:?}");
        }

        for (profile, asm) in [
            (
                IsaProfile::new(XLen::X64, Some(FLen::F32)),
                "fclass.s x13, f2",
            ),
            (
                IsaProfile::new(XLen::X64, Some(FLen::F64)),
                "fclass.d x13, f2",
            ),
            (
                IsaProfile::new(XLen::X64, Some(FLen::F128)),
                "fclass.q x13, f2",
            ),
        ] {
            let mut config = test_random_config();
            config.isa_profile = profile;
            config.floating_point_execution_config.source_value_patterns =
                vec![ScalarFloatingPointValuePattern::PositiveOne];
            config
                .floating_point_execution_config
                .source_boxing_patterns = vec![ScalarFloatingPointBoxingPattern::InvalidUpperZero];
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut rng = StdRng::seed_from_u64(0x494e_5641_4c45_5157);
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("a format equal to FLEN has no invalid NaN-box encoding");
            assert!(error.to_string().contains("width"), "{asm}: {error}");
            assert!(error.to_string().contains("=FLEN"), "{asm}: {error}");
        }
    }

    #[test]
    fn scalar_floating_sources_reject_missing_or_overlapping_contracts() {
        let instruction = || {
            RiscvInstruction::decode_asm_with_context(
                "fadd.s f1, f2, f3, rne",
                IsaDecodeContext::RV64,
            )
            .expect("decode FADD.S")
        };
        let mut rng = StdRng::seed_from_u64(0x4650_5f53_5243_4552);

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_value_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_boxing_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_signs
            .clear();
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = None;
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("a source without a value-pattern contract must fail");
        assert!(error.to_string().contains("source_value_patterns"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = None;
        let error = config
            .validate()
            .expect_err("patterns without scratch memory must fail configuration validation");
        assert!(
            error
                .to_string()
                .contains("scratch_memory_address_range is missing")
        );

        let mut config = test_random_config();
        config.floating_point_execution_config.source_value_patterns = vec![
            ScalarFloatingPointValuePattern::PositiveZero,
            ScalarFloatingPointValuePattern::PositiveZero,
        ];
        let error = config
            .validate()
            .expect_err("duplicate patterns must not silently change selection weight");
        assert!(error.to_string().contains("duplicate entry PositiveZero"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns
            .clear();
        let error = config
            .validate()
            .expect_err("directed NaNs require an explicit payload domain");
        assert!(
            error
                .to_string()
                .contains("source_nan_payload_patterns is empty")
        );

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_nan_signs
            .clear();
        let error = config
            .validate()
            .expect_err("directed NaNs require an explicit sign domain");
        assert!(error.to_string().contains("source_nan_signs is empty"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns = vec![
            ScalarFloatingPointNanPayloadPattern::Minimum,
            ScalarFloatingPointNanPayloadPattern::Minimum,
        ];
        let error = config
            .validate()
            .expect_err("duplicate NaN payload patterns must not change selection weight");
        assert!(error.to_string().contains("duplicate entry Minimum"));

        let mut config = test_random_config();
        config.floating_point_execution_config.source_nan_signs = vec![
            ScalarFloatingPointNanSign::Positive,
            ScalarFloatingPointNanSign::Positive,
        ];
        let error = config
            .validate()
            .expect_err("duplicate NaN signs must not change selection weight");
        assert!(error.to_string().contains("duplicate entry Positive"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_boxing_patterns
            .clear();
        let error = config
            .validate()
            .expect_err("source values without an explicit boxing domain must fail");
        assert!(
            error
                .to_string()
                .contains("source_boxing_patterns is empty")
        );

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_boxing_patterns = vec![
            ScalarFloatingPointBoxingPattern::Valid,
            ScalarFloatingPointBoxingPattern::Valid,
        ];
        let error = config
            .validate()
            .expect_err("duplicate boxing patterns must not silently change selection weight");
        assert!(error.to_string().contains("duplicate entry Valid"));

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = Some((0x1000_0000, 0x1000_000f));
        let error = config
            .validate()
            .expect_err("source scratch and ordinary memory ranges must be disjoint");
        assert!(error.to_string().contains("overlaps ordinary"));

        let mut config = test_random_config();
        config.csr_execution_config.floating_state_enabled = false;
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("FS-off source construction must fail");
        assert!(error.to_string().contains("floating_state_enabled=true"));
    }

    #[test]
    fn vsetvli_uses_a_structured_legal_vtype_operand() {
        for (ctx, asm) in [
            (IsaDecodeContext::RV32, "vsetvli x5, x6, e32, mf2, ta, mu"),
            (IsaDecodeContext::RV64, "vsetivli x5, 7, e16, m2, tu, ma"),
        ] {
            let instruction = RiscvInstruction::decode_asm_with_context(asm, ctx)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(instruction.encode_asm(), asm);
        }
    }

    #[test]
    fn vector_sequences_require_contract_and_allocate_disjoint_groups() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "vadd.vv v1, v2, v3, v0.t",
            IsaDecodeContext::RV64,
        )
        .expect("decode vector add");
        let mut rng = StdRng::seed_from_u64(0x5645_4354_4f52_4354);
        let error =
            build_instruction_sequence(instruction.clone(), &mut rng, &RandomConfig::default())
                .expect_err("vector ISA selection must not imply runtime vector state");
        assert!(error.to_string().contains("state_enabled"), "{error}");

        let config = test_random_config();
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("explicit vector contract should build a legal sequence");
        assert!(
            sequence
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().starts_with("vsetivli x0,"))
        );
        assert!(!sequence.instruction.encode_asm().contains("v0.t"));
        let operands = sequence
            .instruction
            .register_operands()
            .into_iter()
            .filter(|operand| operand.register.bank == RegisterBank::Vector)
            .map(|operand| operand.register.physical_number)
            .collect::<Vec<_>>();
        assert_eq!(operands.len(), 3);
        assert!(operands.iter().all(|number| *number != 0));
        assert_eq!(operands.iter().copied().collect::<HashSet<_>>().len(), 3);
    }

    #[test]
    fn generated_vector_groups_are_available_without_parsing_assembly() {
        use riscv_instruction_types::VectorRegisterGroupRelationship as Relationship;

        let instruction =
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vector add");
        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![32];
        config.vector_execution_config.floating_sew_bits = vec![32];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M2];
        config.vector_execution_config.register_group_relationships = vec![Relationship::Disjoint];
        let sequence = build_instruction_sequence(
            instruction,
            &mut StdRng::seed_from_u64(0x5654_5950_454d_4554),
            &config,
        )
        .expect("build vector sequence");
        let vtype = sequence
            .pre_instructions
            .iter()
            .rev()
            .find_map(InstructionSequenceHints::sequence_vector_type_immediate)
            .expect("main VSET helper must expose a structured vtypei");
        assert_eq!(vtype.sew_bits(), 32);
        assert_eq!(vtype.lmul(), VectorLmul::M2);

        let groups =
            riscv_instruction_types::vector_register_group_operands(&sequence.instruction, vtype)
                .expect("typed group reconstruction");
        assert_eq!(groups.len(), 3);
        assert!(groups.iter().all(|group| group.register_count == 2));
        assert!(groups.iter().all(|group| group.element_bits == 32));
        assert_eq!(
            groups.iter().filter(|group| group.is_destination).count(),
            1
        );
        assert!(
            riscv_instruction_types::vector_register_group_layout_is_legal(
                &sequence.instruction,
                vtype,
                &[Relationship::Disjoint],
            )
            .expect("validate typed disjoint layout")
        );

        let destination = groups
            .iter()
            .find(|group| group.is_destination)
            .expect("destination group");
        let source = groups
            .iter()
            .find(|group| !group.is_destination)
            .expect("source group");
        let mut aliased = sequence.instruction.clone();
        aliased
            .set_register_operand(
                source.operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Vector,
                    number: destination.start_register,
                    numbering: riscv_instruction_types::RegisterNumbering::Physical,
                },
            )
            .expect("rewrite source group");
        assert!(
            !riscv_instruction_types::vector_register_group_layout_is_legal(
                &aliased,
                vtype,
                &[Relationship::Disjoint],
            )
            .expect("reject alias from disjoint domain")
        );
        assert!(
            riscv_instruction_types::vector_register_group_layout_is_legal(
                &aliased,
                vtype,
                &[Relationship::DestinationAliasesSource],
            )
            .expect("accept explicitly enabled equal-EEW alias")
        );
    }

    #[test]
    fn vector_register_relationships_cover_legal_alias_low_high_and_reserved_boundaries() {
        use riscv_instruction_types::VectorRegisterGroupRelationship as Relationship;

        fn build_with_mask_probability(
            asm: &str,
            relationship: Relationship,
            sew: u16,
            lmul: riscv_instruction_types::VectorLmul,
            masked_operation_probability: f64,
            seed: u64,
        ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
            let mut config = test_random_config();
            config.vector_execution_config.sew_bits = vec![sew];
            config.vector_execution_config.floating_sew_bits = if (asm.starts_with("vf")
                && !asm.starts_with("vfirst"))
                || asm.starts_with("vmf")
            {
                vec![sew]
            } else {
                Vec::new()
            };
            config.vector_execution_config.lmul_values = vec![lmul];
            config.vector_execution_config.active_element_count_range = (1, 8);
            config.vector_execution_config.masked_operation_probability =
                masked_operation_probability;
            config.vector_execution_config.index_patterns =
                vec![riscv_instruction_types::VectorIndexPattern::SingleElementZero];
            config.vector_execution_config.register_group_relationships = vec![relationship];
            config.register_operand_config.vector_register_number_range = (0, 31);
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            build_instruction_sequence(instruction, &mut StdRng::seed_from_u64(seed), &config)
        }

        fn build(
            asm: &str,
            relationship: Relationship,
            sew: u16,
            lmul: riscv_instruction_types::VectorLmul,
            seed: u64,
        ) -> Result<InstructionSequence<RiscvInstruction>, RandomGenerationError> {
            build_with_mask_probability(asm, relationship, sew, lmul, 0.0, seed)
        }

        fn register(sequence: &InstructionSequence<RiscvInstruction>, operand_name: &str) -> u8 {
            sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == operand_name)
                .unwrap_or_else(|| panic!("missing vector operand {operand_name}"))
                .register
                .physical_number
        }

        let source_alias = build(
            "vadd.vv v1, v2, v3",
            Relationship::SourcesAlias,
            32,
            VectorLmul::M2,
            1,
        )
        .expect("equal-EEW vector sources may alias");
        assert_eq!(
            register(&source_alias, "vs1"),
            register(&source_alias, "vs2")
        );
        assert_ne!(
            register(&source_alias, "vd"),
            register(&source_alias, "vs1")
        );

        let all_alias = build(
            "vadd.vv v1, v2, v3",
            Relationship::AllOperandsAlias,
            32,
            VectorLmul::M2,
            13,
        )
        .expect("all equal-EEW groups may use one physical group");
        assert_eq!(register(&all_alias, "vd"), register(&all_alias, "vs1"));
        assert_eq!(register(&all_alias, "vd"), register(&all_alias, "vs2"));
        assert_eq!(
            all_alias
                .pre_instructions
                .iter()
                .filter(|helper| helper.encode_asm().starts_with("vl1re8.v "))
                .count(),
            2,
            "one M2 physical group must be staged once, not once per operand"
        );

        let source_overlap = build(
            "vsuxseg2ei32.v v1, (x8), v3",
            Relationship::SourcesOverlap,
            32,
            VectorLmul::M1,
            11,
        )
        .expect("same-EEW indexed-store data and index sources may partially overlap");
        let data_start = register(&source_overlap, "vs3");
        assert!(
            (data_start..data_start + 2).contains(&register(&source_overlap, "vs2")),
            "indexed source must occupy one register of the two-register data group"
        );
        let index_register = register(&source_overlap, "vs2");
        let shared_load_position = source_overlap
            .pre_instructions
            .iter()
            .position(|helper| helper.encode_asm() == format!("vl1re8.v v{index_register}, (x28)"))
            .expect("shared data/index register must be staged");
        let index_setup_position = source_overlap
            .pre_instructions
            .iter()
            .position(|helper| helper.encode_asm() == format!("vmv.v.i v{index_register}, 0"))
            .expect("safe indexed offset pattern must be installed");
        assert!(
            index_setup_position > shared_load_position,
            "semantic index pattern must be the final write to shared source storage"
        );

        let destination_alias = build(
            "vadd.vv v1, v2, v3",
            Relationship::DestinationAliasesSource,
            32,
            VectorLmul::M2,
            2,
        )
        .expect("equal-EEW destination/source groups may alias");
        let vd = register(&destination_alias, "vd");
        assert!(
            vd == register(&destination_alias, "vs1") || vd == register(&destination_alias, "vs2")
        );

        let narrowing = build(
            "vnsrl.wv v1, v2, v3",
            Relationship::DestinationOverlapsLowSource,
            32,
            VectorLmul::M2,
            3,
        )
        .expect("narrow destination may occupy the low part of the wide source");
        assert_eq!(register(&narrowing, "vd"), register(&narrowing, "vs2"));

        let widening = build(
            "vwadd.vv v1, v2, v3",
            Relationship::DestinationOverlapsHighSource,
            32,
            VectorLmul::M2,
            4,
        )
        .expect("wide destination may end with an EMUL>=1 narrow source");
        let wide_end = register(&widening, "vd") + 3;
        assert!(
            wide_end == register(&widening, "vs1") + 1
                || wide_end == register(&widening, "vs2") + 1
        );

        let reduction = build(
            "vredsum.vs v1, v2, v3",
            Relationship::DestinationAliasesSource,
            32,
            VectorLmul::M4,
            5,
        )
        .expect("reduction destination may overlap either source");
        let reduction_vd = register(&reduction, "vd");
        let reduction_vs2 = register(&reduction, "vs2");
        assert!(
            reduction_vd == register(&reduction, "vs1")
                || (reduction_vs2..reduction_vs2 + 4).contains(&reduction_vd)
        );

        let extension = build(
            "vsext.vf2 v1, v2",
            Relationship::DestinationOverlapsHighSource,
            32,
            VectorLmul::M2,
            6,
        )
        .expect("extension source with EMUL=1 may occupy the high destination register");
        assert_eq!(register(&extension, "vd") + 1, register(&extension, "vs2"));

        let fractional_error = build(
            "vsext.vf2 v1, v2",
            Relationship::DestinationOverlapsHighSource,
            32,
            VectorLmul::M1,
            7,
        )
        .expect_err("high overlap requires source EMUL at least one");
        assert!(fractional_error.to_string().contains("no legal configured"));

        for asm in [
            "vslideup.vi v1, v2, 1",
            "vfslide1up.vf v1, v2, f3",
            "vrgather.vv v1, v2, v3",
            "vcompress.vm v1, v2, v3",
            "vmsbf.m v1, v2",
            "vluxseg2ei32.v v1, (x8), v2",
            "vaesdf.vs v1, v2",
            "vsha2ch.vv v1, v2, v3",
        ] {
            let error = build(
                asm,
                Relationship::DestinationAliasesSource,
                32,
                VectorLmul::M1,
                8,
            )
            .expect_err("reserved destination/source overlap must not be emitted");
            assert!(
                error.to_string().contains("no legal configured"),
                "{asm}: {error}"
            );
        }

        let crypto_alias = build(
            "vaesdf.vv v1, v2",
            Relationship::DestinationAliasesSource,
            32,
            VectorLmul::M1,
            9,
        )
        .expect("vector-vector AES follows the equal-EEW base overlap rule");
        assert_eq!(
            register(&crypto_alias, "vd"),
            register(&crypto_alias, "vs2")
        );

        let crypto_scalar = build(
            "vaesdf.vs v1, v2",
            Relationship::Disjoint,
            32,
            VectorLmul::M4,
            12,
        )
        .expect("vector-scalar crypto source is one 128-bit scalar element group");
        assert_eq!(
            crypto_scalar
                .pre_instructions
                .iter()
                .filter(|helper| helper.encode_asm().starts_with("vl1re8.v "))
                .count(),
            5,
            "M4 destination uses four registers while the scalar vs2 uses one"
        );

        let different_source_eew = build(
            "vrgatherei16.vv v1, v2, v3",
            Relationship::SourcesAlias,
            32,
            VectorLmul::M1,
            10,
        )
        .expect_err("one register cannot supply two source EEWs");
        assert!(
            different_source_eew
                .to_string()
                .contains("no legal configured")
        );

        let unmasked_v0 = build(
            "vadd.vv v1, v2, v3",
            Relationship::DestinationIsV0,
            32,
            VectorLmul::M2,
            14,
        )
        .expect("an unmasked data destination may begin at v0");
        assert_eq!(register(&unmasked_v0, "vd"), 0);
        assert_ne!(register(&unmasked_v0, "vs1"), 0);
        assert_ne!(register(&unmasked_v0, "vs2"), 0);

        let masked_data_error = build_with_mask_probability(
            "vadd.vv v1, v2, v3",
            Relationship::DestinationIsV0,
            32,
            VectorLmul::M1,
            1.0,
            15,
        )
        .expect_err("a masked data destination cannot overwrite its v0 source mask");
        assert!(
            masked_data_error
                .to_string()
                .contains("no legal configured")
        );

        for (asm, seed) in [
            ("vmseq.vv v1, v2, v3", 16),
            ("vredsum.vs v1, v2, v3", 17),
            ("vmadc.vvm v1, v2, v3, v0", 18),
        ] {
            let masked_v0 = build_with_mask_probability(
                asm,
                Relationship::DestinationIsV0,
                32,
                VectorLmul::M1,
                1.0,
                seed,
            )
            .unwrap_or_else(|error| panic!("masked v0 exception `{asm}`: {error}"));
            assert_eq!(register(&masked_v0, "vd"), 0, "{asm}");
            assert!(
                masked_v0
                    .pre_instructions
                    .iter()
                    .any(|helper| helper.encode_asm().starts_with("vmv.v.i v0,")),
                "{asm} must establish the v0 source-mask value after operand staging"
            );
        }

        for asm in ["vmsbf.m v1, v2", "vadc.vvm v1, v2, v3, v0"] {
            let error = build_with_mask_probability(
                asm,
                Relationship::DestinationIsV0,
                32,
                VectorLmul::M1,
                1.0,
                19,
            )
            .expect_err("opcode-specific v0 destination restriction must be preserved");
            assert!(error.to_string().contains("no legal configured"), "{asm}");
        }
    }

    #[test]
    fn vector_operand_patterns_materialize_exact_whole_register_bytes() {
        use riscv_instruction_types::VectorOperandValuePattern as Pattern;

        let cases = [
            (Pattern::Zero, [0, 0]),
            (Pattern::One, [0x0000_0001_0000_0001, 0x0000_0001_0000_0001]),
            (Pattern::AllOnes, [u64::MAX, u64::MAX]),
            (
                Pattern::SignedMinimum,
                [0x8000_0000_8000_0000, 0x8000_0000_8000_0000],
            ),
            (
                Pattern::SignedMaximum,
                [0x7fff_ffff_7fff_ffff, 0x7fff_ffff_7fff_ffff],
            ),
            (
                Pattern::AlternatingBitsLow,
                [0x5555_5555_5555_5555, 0x5555_5555_5555_5555],
            ),
            (
                Pattern::AlternatingBitsHigh,
                [0xaaaa_aaaa_aaaa_aaaa, 0xaaaa_aaaa_aaaa_aaaa],
            ),
            (
                Pattern::LaneIndex,
                [0x0000_0001_0000_0000, 0x0000_0003_0000_0002],
            ),
            (
                Pattern::ReverseLaneIndex,
                [0x0000_0002_0000_0003, 0x0000_0000_0000_0001],
            ),
            (
                Pattern::WalkingOne,
                [0x0000_0002_0000_0001, 0x0000_0008_0000_0004],
            ),
            (
                Pattern::WalkingZero,
                [0xffff_fffd_ffff_fffe, 0xffff_fff7_ffff_fffb],
            ),
            (
                Pattern::SmallSignedCycle,
                [0xffff_ffff_ffff_fffe, 0x0000_0001_0000_0000],
            ),
            (
                Pattern::ByteLaneSentinel,
                [0x0302_0100_0405_0607, 0x7654_3210_89ab_cdef],
            ),
            (
                Pattern::CarryPropagation,
                [0x0000_0003_0000_0001, 0x0000_000f_0000_0007],
            ),
            (
                Pattern::RoundingTie,
                [0x0001_0001_0001_0001, 0x0001_0001_0001_0001],
            ),
            (
                Pattern::RoundingTieMinusOne,
                [0x0001_0000_0001_0000, 0x0001_0000_0001_0000],
            ),
            (
                Pattern::RoundingTiePlusOne,
                [0x0001_0002_0001_0002, 0x0001_0002_0001_0002],
            ),
        ];
        for (pattern, expected_chunks) in cases {
            let mut config = test_random_config();
            config.vector_execution_config.sew_bits = vec![32];
            config.vector_execution_config.floating_sew_bits.clear();
            config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
            config.vector_execution_config.active_element_count_range = (4, 4);
            config.vector_execution_config.operand_value_patterns = vec![pattern];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vadd.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode vector add");
            let mut rng = StdRng::seed_from_u64(0x564f_505f_5041_5454);
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            let chunks = sequence
                .pre_instructions
                .iter()
                .filter_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate,
                        purpose: LoadImmediatePurpose::Generic,
                        ..
                    }) => Some(match immediate {
                        XLenImmediate::X32(value) => u64::from(*value as u32),
                        XLenImmediate::X64(value) => *value as u64,
                    }),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(chunks.len(), 6, "{pattern:?}: {sequence:#?}");
            for operand_chunks in chunks.chunks_exact(2) {
                assert_eq!(operand_chunks, expected_chunks, "{pattern:?}");
            }
            assert_eq!(
                sequence
                    .pre_instructions
                    .iter()
                    .filter(|instruction| instruction.encode_asm().starts_with("vl1re8.v "))
                    .count(),
                3,
                "{pattern:?}"
            );
        }

        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![32];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (4, 4);
        config.vector_execution_config.operand_value_patterns = vec![Pattern::RandomBits];
        let instruction =
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vector add");
        let build = |seed| {
            let mut rng = StdRng::seed_from_u64(seed);
            build_instruction_sequence(instruction.clone(), &mut rng, &config)
                .expect("random vector operand pattern must build")
        };
        assert_eq!(build(7), build(7), "same seed must replay raw vector bytes");
        assert_ne!(
            build(7),
            build(8),
            "different seeds must change raw vector bytes"
        );
    }

    #[test]
    fn widening_reduction_scalar_operands_use_double_eew_storage() {
        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![32];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (4, 4);
        config.vector_execution_config.operand_value_patterns =
            vec![riscv_instruction_types::VectorOperandValuePattern::SignedMinimum];
        let instruction = RiscvInstruction::decode_asm_with_context(
            "vwredsum.vs v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode widening reduction");
        let sequence = build_instruction_sequence(
            instruction,
            &mut StdRng::seed_from_u64(0x5657_5245_445f_4545),
            &config,
        )
        .expect("build widening reduction");

        let operand_register = |name| {
            sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == name)
                .unwrap_or_else(|| panic!("missing operand {name}"))
                .register
                .physical_number
        };
        let mut pending = Vec::new();
        let mut images = std::collections::BTreeMap::<u8, Vec<u64>>::new();
        for helper in &sequence.pre_instructions {
            match helper {
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    immediate,
                    purpose: LoadImmediatePurpose::Generic,
                    ..
                }) => pending.push(match immediate {
                    XLenImmediate::X32(value) => u64::from(*value as u32),
                    XLenImmediate::X64(value) => *value as u64,
                }),
                _ => {
                    let asm = helper.encode_asm();
                    if let Some(register) = asm
                        .strip_prefix("vl1re8.v v")
                        .and_then(|rest| rest.split_once(',').map(|(number, _)| number))
                        .and_then(|number| number.parse::<u8>().ok())
                    {
                        assert!(
                            images
                                .insert(register, std::mem::take(&mut pending))
                                .is_none()
                        );
                    }
                }
            }
        }
        assert!(pending.is_empty());
        assert_eq!(
            images[&operand_register("vd")],
            vec![0x8000_0000_0000_0000; 2],
            "widened scalar destination is 2*SEW"
        );
        assert_eq!(
            images[&operand_register("vs1")],
            vec![0x8000_0000_0000_0000; 2],
            "widened scalar accumulator is 2*SEW"
        );
        assert_eq!(
            images[&operand_register("vs2")],
            vec![0x8000_0000_8000_0000; 2],
            "reduced vector source remains SEW"
        );
    }

    #[test]
    fn vector_operand_contract_rejects_missing_duplicate_or_unsafe_domains() {
        let instruction = || {
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vector add")
        };
        let mut rng = StdRng::seed_from_u64(0x564f_505f_4552_524f);

        let mut config = test_random_config();
        config
            .vector_execution_config
            .register_group_relationships
            .clear();
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("empty vector register relationship domain must not imply disjoint");
        assert!(error.to_string().contains("register_group_relationships"));

        let mut config = test_random_config();
        config.vector_execution_config.register_group_relationships = vec![
            riscv_instruction_types::VectorRegisterGroupRelationship::Disjoint,
            riscv_instruction_types::VectorRegisterGroupRelationship::Disjoint,
        ];
        let error = config
            .validate()
            .expect_err("duplicate relationships must not silently change sampling weight");
        assert!(error.to_string().contains("duplicate entry Disjoint"));

        let mut config = test_random_config();
        config
            .vector_execution_config
            .operand_value_patterns
            .clear();
        config
            .vector_execution_config
            .operand_scratch_memory_address_range = None;
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("empty vector operand domain must not inherit ambient registers");
        assert!(
            error
                .to_string()
                .contains("operand_value_patterns is empty")
        );

        let mut config = test_random_config();
        config
            .vector_execution_config
            .operand_scratch_memory_address_range = None;
        let error = config
            .validate()
            .expect_err("a nonempty vector operand domain requires scratch memory");
        assert!(
            error
                .to_string()
                .contains("scratch_memory_address_range is missing")
        );

        let mut config = test_random_config();
        config.vector_execution_config.operand_value_patterns = vec![
            riscv_instruction_types::VectorOperandValuePattern::Zero,
            riscv_instruction_types::VectorOperandValuePattern::Zero,
        ];
        let error = config
            .validate()
            .expect_err("duplicates must not change vector pattern weight");
        assert!(error.to_string().contains("duplicate entry Zero"));

        let mut config = test_random_config();
        config
            .vector_execution_config
            .operand_scratch_memory_address_range = Some((0x4000, 0x4007));
        let error = config
            .validate()
            .expect_err("scratch must hold a complete VLEN register");
        assert!(error.to_string().contains("VLEN-sized"));

        let mut config = test_random_config();
        config
            .vector_execution_config
            .operand_scratch_memory_address_range = Some((0x1000_0000, 0x1000_000f));
        let error = config
            .validate()
            .expect_err("vector scratch and ordinary memory must be disjoint");
        assert!(error.to_string().contains("overlaps ordinary"));

        let mut config = test_random_config();
        config.csr_execution_config.scratch_register_number_range = (28, 28);
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("two vector setup scratch registers are mandatory");
        assert!(error.to_string().contains("does not provide two"));

        let mut config = test_random_config();
        config.vector_execution_config.vlen_bits = 131_072;
        let error = config
            .validate()
            .expect_err("VLEN above the architectural maximum must fail");
        assert!(error.to_string().contains("32..=65536"));
    }

    #[test]
    fn masked_vector_sequences_initialize_v0_without_operand_aliases() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vector add");
        let mut config = test_random_config();
        config.vector_execution_config.masked_operation_probability = 1.0;
        config.vector_execution_config.mask_patterns =
            vec![riscv_instruction_types::VectorMaskPattern::AllActive];
        let mut rng = StdRng::seed_from_u64(0x4d41_534b_5f56_4543);
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("masked vector context should be constructible");

        assert!(sequence.instruction.encode_asm().ends_with(", v0.t"));
        assert!(
            sequence
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm() == "vmv.v.i v0, -1")
        );
        assert!(
            sequence
                .instruction
                .register_operands()
                .into_iter()
                .filter(|operand| operand.register.bank == RegisterBank::Vector)
                .all(|operand| operand.register.physical_number != 0)
        );
    }

    #[test]
    fn indexed_mask_initialization_uses_a_single_register_vtype_and_restores_the_target_vtype() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "vloxei8.v v2, (x13), v1",
            IsaDecodeContext::RV64,
        )
        .expect("decode indexed masked load");
        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![64];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M2];
        config.vector_execution_config.active_element_count_range = (3, 3);
        config.vector_execution_config.masked_operation_probability = 1.0;
        config.vector_execution_config.mask_patterns =
            vec![riscv_instruction_types::VectorMaskPattern::AllActive];
        config.vector_execution_config.index_patterns =
            vec![riscv_instruction_types::VectorIndexPattern::ReverseElementStride];
        config.register_operand_config.vector_register_number_range = (1, 3);

        let sequence = build_instruction_sequence(
            instruction,
            &mut StdRng::seed_from_u64(0x4d41_534b_5f4c_4d32),
            &config,
        )
        .expect("build masked indexed sequence with a v1 offset and LMUL=2 data group");
        let index_register = sequence
            .instruction
            .register_operands()
            .into_iter()
            .find(|operand| operand.name == "vs2")
            .expect("indexed instruction has vs2")
            .register
            .physical_number;
        assert_eq!(index_register, 1, "the regression must exercise v1 offsets");

        let helpers = sequence
            .pre_instructions
            .iter()
            .map(AsmEncode::encode_asm)
            .collect::<Vec<_>>();
        let mask_index = helpers
            .iter()
            .position(|asm| asm == "vmv.v.i v0, -1")
            .expect("explicit v0 initialization");
        assert_eq!(helpers[mask_index - 1], "vsetivli x0, 1, e8, m1, tu, mu");
        assert!(
            helpers[mask_index + 1].starts_with("vsetivli x0, 3, e64, m2"),
            "target VTYPE must be restored after initializing only physical v0: {:?}",
            &helpers[mask_index - 1..=mask_index + 1]
        );
    }

    #[test]
    fn vector_mask_patterns_are_explicit_and_implicit_v0_is_always_initialized() {
        let mut rng = StdRng::seed_from_u64(0x4d41_534b_5f50_4154);
        let mut config = test_random_config();
        config.vector_execution_config.masked_operation_probability = 1.0;

        for (pattern, expected) in [
            (
                riscv_instruction_types::VectorMaskPattern::AllActive,
                "vmv.v.i v0, -1",
            ),
            (
                riscv_instruction_types::VectorMaskPattern::AllInactive,
                "vmv.v.i v0, 0",
            ),
            (
                riscv_instruction_types::VectorMaskPattern::SparseAlternating,
                "vmv.v.i v0, 10",
            ),
            (
                riscv_instruction_types::VectorMaskPattern::DenseAlternating,
                "vmv.v.i v0, -6",
            ),
        ] {
            config.vector_execution_config.mask_patterns = vec![pattern];
            let masked = RiscvInstruction::decode_asm_with_context(
                "vadd.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode masked vector add");
            let sequence = build_instruction_sequence(masked, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            assert!(sequence.instruction.encode_asm().ends_with(", v0.t"));
            assert!(
                sequence
                    .pre_instructions
                    .iter()
                    .any(|instruction| instruction.encode_asm() == expected),
                "missing `{expected}` for {pattern:?}"
            );
        }

        config.vector_execution_config.masked_operation_probability = 0.0;
        config.vector_execution_config.mask_patterns.clear();
        let carry = RiscvInstruction::decode_asm_with_context(
            "vadc.vvm v1, v2, v3, v0",
            IsaDecodeContext::RV64,
        )
        .expect("decode implicit-v0 carry instruction");
        assert!(carry.sequence_uses_implicit_vector_mask_register());
        let error = build_instruction_sequence(carry.clone(), &mut rng, &config)
            .expect_err("implicit v0 without an explicit pattern must be rejected");
        assert!(
            error.to_string().contains("mask_patterns is empty"),
            "{error}"
        );

        config.vector_execution_config.mask_patterns =
            vec![riscv_instruction_types::VectorMaskPattern::AllInactive];
        let sequence = build_instruction_sequence(carry, &mut rng, &config)
            .expect("implicit-v0 instruction should receive its explicit mask context");
        assert_eq!(
            sequence.instruction.encode_asm().split_whitespace().last(),
            Some("v0")
        );
        assert!(
            sequence
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm() == "vmv.v.i v0, 0")
        );
    }

    #[test]
    fn every_catalog_vector_variant_builds_a_legal_sequence_and_every_vm_is_initialized() {
        const VECTOR_OWNERS: [&str; 12] = [
            "Zvabd", "Zvbb", "Zvbc", "Zvfbfmin", "Zvfbfwma", "Zvkg", "Zvkned", "Zvknha", "Zvks",
            "Zvksed", "Zvksh", "Zvl32b",
        ];
        #[derive(Default)]
        struct VectorStateCounts {
            vstart: usize,
            vxrm: usize,
            vxsat: usize,
            vxsat_readback: usize,
            indexed_memory: usize,
            strided_memory: usize,
            scalar_floating_sources: usize,
            vector_operands_requiring_initialization: usize,
            vector_operand_initializations: usize,
            floating_frm_capsules: usize,
            floating_fflags_capsules: usize,
        }
        fn audit_vector_state(
            sequence: &InstructionSequence<RiscvInstruction>,
            counts: &mut VectorStateCounts,
        ) {
            let name = sequence
                .instruction
                .sequence_vector_instruction_name()
                .expect("catalog vector variant must expose its mnemonic");
            let is_vset = matches!(name, "vsetivli" | "vsetvl" | "vsetvli");
            let is_float =
                (name.starts_with("vf") && name != "vfirst.m") || name.starts_with("vmf");
            if ["vlux", "vlox", "vsux", "vsox"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
            {
                counts.indexed_memory += 1;
            }
            if name.starts_with("vlsseg")
                || name.starts_with("vssseg")
                || (name.starts_with("vlse") && !name.starts_with("vlseg"))
                || (name.starts_with("vsse") && !name.starts_with("vsseg"))
            {
                counts.strided_memory += 1;
            }
            let vstart = sequence
                .pre_instructions
                .iter()
                .filter(|instruction| instruction.encode_asm().starts_with("csrrwi x0, vstart, "))
                .count();
            assert_eq!(vstart, usize::from(!is_vset), "{name}");
            if !is_vset {
                counts.vstart += 1;
                let expected_index = sequence.pre_instructions.len() - if is_float { 5 } else { 1 };
                assert!(
                    sequence.pre_instructions[expected_index]
                        .encode_asm()
                        .starts_with("csrrwi x0, vstart, "),
                    "{name} must write vstart after every vector helper and before any scalar frm capsule"
                );
            }
            let frm_saves = sequence
                .pre_instructions
                .iter()
                .filter(|instruction| instruction.encode_asm() == "csrrs x28, frm, x0")
                .count();
            let frm_selects = sequence
                .pre_instructions
                .iter()
                .filter(|instruction| instruction.encode_asm().starts_with("csrrwi x0, frm, "))
                .count();
            let frm_restores = sequence
                .post_instructions
                .iter()
                .filter(|instruction| instruction.encode_asm() == "csrrw x0, frm, x28")
                .count();
            assert_eq!(frm_saves, usize::from(is_float), "{name}");
            assert_eq!(frm_selects, usize::from(is_float), "{name}");
            assert_eq!(frm_restores, usize::from(is_float), "{name}");
            if is_float {
                counts.floating_frm_capsules += 1;
                assert_eq!(
                    sequence.pre_instructions[sequence.pre_instructions.len() - 4].encode_asm(),
                    "csrrs x28, frm, x0",
                    "{name} must save frm immediately before selecting a concrete mode"
                );
                assert!(
                    sequence
                        .pre_instructions
                        .get(sequence.pre_instructions.len() - 3)
                        .is_some_and(|instruction| instruction
                            .encode_asm()
                            .starts_with("csrrwi x0, frm, ")),
                    "{name} must select concrete frm before the fflags capsule"
                );
                assert_eq!(
                    sequence.pre_instructions[sequence.pre_instructions.len() - 2].encode_asm(),
                    "csrrs x29, fflags, x0",
                    "{name} must save ambient fflags after selecting frm"
                );
                assert!(
                    sequence
                        .pre_instructions
                        .last()
                        .is_some_and(|instruction| instruction
                            .encode_asm()
                            .starts_with("csrrwi x0, fflags, ")),
                    "{name} must initialize fflags immediately before the target"
                );
                assert_eq!(
                    sequence
                        .post_instructions
                        .first()
                        .map(AsmEncode::encode_asm),
                    Some("csrrw x30, fflags, x29".to_string()),
                    "{name} must atomically capture and restore fflags immediately after the target"
                );
                assert_eq!(
                    sequence.post_instructions.get(1).map(AsmEncode::encode_asm),
                    Some("csrrw x0, frm, x28".to_string()),
                    "{name} must restore frm after fflags capture"
                );
                counts.floating_fflags_capsules += 1;
            }
            if sequence
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().starts_with("csrrwi x0, vxrm, "))
            {
                counts.vxrm += 1;
            }
            if sequence
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().starts_with("csrrwi x0, vxsat, "))
            {
                counts.vxsat += 1;
            }
            if sequence
                .post_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().contains(", vxsat, x0"))
            {
                counts.vxsat_readback += 1;
            }
            for operand in sequence
                .instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.register.bank == RegisterBank::FloatingPoint
                        && operand.usage == RuntimeOperandUsage::Source
                })
            {
                counts.scalar_floating_sources += 1;
                let register = operand.register.physical_number;
                let suffix = format!("f{register}, 0(x28)");
                let matching_loads = sequence
                    .pre_instructions
                    .iter()
                    .filter(|instruction| {
                        let asm = instruction.encode_asm();
                        ["flh ", "flw ", "fld ", "flq "]
                            .iter()
                            .any(|prefix| asm.starts_with(prefix))
                            && asm.ends_with(&suffix)
                    })
                    .count();
                assert_eq!(
                    matching_loads, 1,
                    "{name} source operand {}=f{register} must have exactly one format-correct scratch load",
                    operand.name
                );
            }
            let indexed = ["vlux", "vlox", "vsux", "vsox"]
                .iter()
                .any(|prefix| name.starts_with(prefix));
            for operand in sequence
                .instruction
                .register_operands()
                .into_iter()
                .filter(|operand| operand.register.bank == RegisterBank::Vector)
            {
                if indexed && operand.name == "vs2" {
                    continue;
                }
                counts.vector_operands_requiring_initialization += 1;
                let register = operand.register.physical_number;
                let expected = format!("vl1re8.v v{register}, (x28)");
                let matching_loads = sequence
                    .pre_instructions
                    .iter()
                    .filter(|instruction| instruction.encode_asm() == expected)
                    .count();
                assert_eq!(
                    matching_loads, 1,
                    "{name} operand {}=v{register} must have exactly one whole-register scratch initialization",
                    operand.name
                );
                counts.vector_operand_initializations += matching_loads;
            }
            if !is_vset {
                assert!(
                    sequence.pre_instructions.iter().any(|instruction| {
                        matches!(
                            instruction,
                            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                                purpose: LoadImmediatePurpose::VectorOperandSourceAddress {
                                    hart_stride_bytes: 16
                                },
                                ..
                            })
                        )
                    }),
                    "{name} must carry relocatable VLEN-sized vector operand scratch metadata"
                );
            }
        }

        let mut rng = StdRng::seed_from_u64(0x564d_5f43_4154_414c);
        let mut vector_variants = 0usize;
        let mut masked_variants = 0usize;
        let mut state_counts = VectorStateCounts::default();

        for extension in all::<RV32Extensions>()
            .filter(|extension| VECTOR_OWNERS.contains(&extension.to_string().as_str()))
        {
            let mut config = rv32_test_random_config(extension);
            config.vector_execution_config.masked_operation_probability = 1.0;
            config.vector_execution_config.mask_patterns =
                vec![riscv_instruction_types::VectorMaskPattern::SparseAlternating];
            for result in extension.all_instruction_sequences_for_test(&mut rng, &config, 1) {
                let mut sequence = result.unwrap_or_else(|error| {
                    panic!("masked RV32 {extension} sequence failed: {error}")
                });
                assert!(
                    sequence
                        .instruction
                        .sequence_vector_instruction_name()
                        .is_some()
                );
                audit_vector_state(&sequence, &mut state_counts);
                vector_variants += 1;
                if sequence
                    .instruction
                    .sequence_set_vector_masked(true)
                    .is_some()
                {
                    masked_variants += 1;
                    assert!(sequence.instruction.encode_asm().ends_with(", v0.t"));
                    assert!(
                        sequence
                            .pre_instructions
                            .iter()
                            .any(|instruction| { instruction.encode_asm() == "vmv.v.i v0, 10" })
                    );
                    assert!(
                        sequence
                            .instruction
                            .register_operands()
                            .into_iter()
                            .filter(|operand| operand.register.bank == RegisterBank::Vector)
                            .all(|operand| operand.register.physical_number != 0)
                    );
                }
            }
        }

        for extension in all::<RV64Extensions>()
            .filter(|extension| VECTOR_OWNERS.contains(&extension.to_string().as_str()))
        {
            let mut config = rv64_test_random_config(extension);
            config.vector_execution_config.masked_operation_probability = 1.0;
            config.vector_execution_config.mask_patterns =
                vec![riscv_instruction_types::VectorMaskPattern::SparseAlternating];
            for result in extension.all_instruction_sequences_for_test(&mut rng, &config, 1) {
                let mut sequence = result.unwrap_or_else(|error| {
                    panic!("masked RV64 {extension} sequence failed: {error}")
                });
                assert!(
                    sequence
                        .instruction
                        .sequence_vector_instruction_name()
                        .is_some()
                );
                audit_vector_state(&sequence, &mut state_counts);
                vector_variants += 1;
                if sequence
                    .instruction
                    .sequence_set_vector_masked(true)
                    .is_some()
                {
                    masked_variants += 1;
                    assert!(sequence.instruction.encode_asm().ends_with(", v0.t"));
                    assert!(
                        sequence
                            .pre_instructions
                            .iter()
                            .any(|instruction| { instruction.encode_asm() == "vmv.v.i v0, 10" })
                    );
                    assert!(
                        sequence
                            .instruction
                            .register_operands()
                            .into_iter()
                            .filter(|operand| operand.register.bank == RegisterBank::Vector)
                            .all(|operand| operand.register.physical_number != 0)
                    );
                }
            }
        }

        assert_eq!(vector_variants, 1_354);
        assert_eq!(masked_variants, 1_182);
        assert_eq!(state_counts.vstart, 1_348);
        assert_eq!(state_counts.vxrm, 44);
        assert_eq!(state_counts.vxsat, 36);
        assert_eq!(state_counts.vxsat_readback, 36);
        assert_eq!(state_counts.indexed_memory, 256);
        assert_eq!(state_counts.strided_memory, 128);
        assert_eq!(state_counts.scalar_floating_sources, 80);
        assert_eq!(
            state_counts.vector_operand_initializations,
            state_counts.vector_operands_requiring_initialization
        );
        assert_eq!(state_counts.vector_operand_initializations, 2_334);
        assert_eq!(state_counts.floating_frm_capsules, 210);
        assert_eq!(state_counts.floating_fflags_capsules, 210);
    }

    #[test]
    fn catalog_vector_relationship_domains_have_explicit_nonzero_denominators() {
        use riscv_instruction_types::VectorRegisterGroupRelationship as Relationship;

        const VECTOR_OWNERS: [&str; 12] = [
            "Zvabd", "Zvbb", "Zvbc", "Zvfbfmin", "Zvfbfwma", "Zvkg", "Zvkned", "Zvknha", "Zvks",
            "Zvksed", "Zvksh", "Zvl32b",
        ];
        let relationships = [
            (Relationship::SourcesAlias, 270usize),
            (Relationship::SourcesOverlap, 142),
            (Relationship::AllOperandsAlias, 444),
            (Relationship::DestinationAliasesSource, 458),
            (Relationship::DestinationOverlapsLowSource, 140),
            (Relationship::DestinationOverlapsHighSource, 142),
            (Relationship::DestinationIsV0, 1_062),
        ];

        for (relationship, expected_successful) in relationships {
            let mut rng = StdRng::seed_from_u64(0x5245_4c41_5449_4f4e ^ relationship as u64);
            let mut successful = 0usize;
            let mut rejected = 0usize;
            for extension in all::<RV32Extensions>()
                .filter(|extension| VECTOR_OWNERS.contains(&extension.to_string().as_str()))
            {
                let mut config = rv32_test_random_config(extension);
                config.vector_execution_config.register_group_relationships = vec![relationship];
                for result in extension.all_instruction_sequences_for_test(&mut rng, &config, 1) {
                    match result {
                        Ok(_) => successful += 1,
                        Err(error) => {
                            rejected += 1;
                            assert!(
                                error.to_string().contains("no legal configured"),
                                "RV32 {extension} {relationship:?}: {error}"
                            );
                        }
                    }
                }
            }
            for extension in all::<RV64Extensions>()
                .filter(|extension| VECTOR_OWNERS.contains(&extension.to_string().as_str()))
            {
                let mut config = rv64_test_random_config(extension);
                config.vector_execution_config.register_group_relationships = vec![relationship];
                for result in extension.all_instruction_sequences_for_test(&mut rng, &config, 1) {
                    match result {
                        Ok(_) => successful += 1,
                        Err(error) => {
                            rejected += 1;
                            assert!(
                                error.to_string().contains("no legal configured"),
                                "RV64 {extension} {relationship:?}: {error}"
                            );
                        }
                    }
                }
            }
            assert_eq!(successful + rejected, 1_354, "{relationship:?}");
            assert_eq!(successful, expected_successful, "{relationship:?}");
        }
    }

    #[test]
    fn whole_and_single_element_vector_memory_groups_are_aligned_bounded_and_initialized() {
        let mut rng = StdRng::seed_from_u64(0x4752_4f55_5053_5638);
        let mut config = test_random_config();
        config.vector_execution_config.index_patterns =
            vec![riscv_instruction_types::VectorIndexPattern::SingleElementZero];
        config.vector_execution_config.stride_patterns =
            vec![riscv_instruction_types::VectorStridePattern::SingleElementZero];

        let whole =
            RiscvInstruction::decode_asm_with_context("vmv8r.v v1, v2", IsaDecodeContext::RV64)
                .expect("decode whole-register move");
        let whole = build_instruction_sequence(whole, &mut rng, &config)
            .expect("whole-register groups should be allocated");
        let whole_starts = whole
            .instruction
            .register_operands()
            .into_iter()
            .filter(|operand| operand.register.bank == RegisterBank::Vector)
            .map(|operand| operand.register.physical_number)
            .collect::<Vec<_>>();
        assert_eq!(whole_starts.len(), 2);
        assert!(whole_starts.iter().all(|start| start % 8 == 0));
        assert!(whole_starts.iter().all(|start| *start <= 24));
        assert_ne!(whole_starts[0], whole_starts[1]);

        let indexed = RiscvInstruction::decode_asm_with_context(
            "vluxseg8ei64.v v1, (x8), v2",
            IsaDecodeContext::RV64,
        )
        .expect("decode indexed segment load");
        let indexed = build_instruction_sequence(indexed, &mut rng, &config)
            .expect("indexed segment groups and memory should be made safe");
        assert!(
            indexed
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().starts_with("vsetivli x0, 1,")),
            "the explicit single-element indexed strategy requires VL=1"
        );
        let index_register = indexed
            .instruction
            .register_operands()
            .into_iter()
            .find(|operand| operand.name == "vs2")
            .expect("indexed load exposes vs2")
            .register;
        assert!(indexed.pre_instructions.iter().any(|instruction| {
            instruction.encode_asm() == format!("vmv.v.i {index_register}, 0")
        }));
        assert!(indexed.pre_instructions.iter().any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    purpose: LoadImmediatePurpose::BaseAddress,
                    ..
                })
            )
        }));

        let strided = RiscvInstruction::decode_asm_with_context(
            "vsse8.v v1, (x8), x9",
            IsaDecodeContext::RV64,
        )
        .expect("decode strided store");
        let strided = build_instruction_sequence(strided, &mut rng, &config)
            .expect("strided vector memory should be made safe");
        assert!(
            strided
                .pre_instructions
                .iter()
                .any(|instruction| instruction.encode_asm().starts_with("vsetivli x0, 1,")),
            "the explicit single-element stride strategy requires VL=1"
        );
    }

    #[test]
    fn indexed_vector_memory_builds_forward_and_reverse_scaled_offsets() {
        fn base_address(sequence: &InstructionSequence<RiscvInstruction>) -> u64 {
            sequence
                .pre_instructions
                .iter()
                .find_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate,
                        purpose: LoadImmediatePurpose::BaseAddress,
                        ..
                    }) => Some(immediate.as_i64() as u64),
                    _ => None,
                })
                .expect("vector memory sequence must initialize its base")
        }

        let mut rng = StdRng::seed_from_u64(0x494e_4458_4f46_4653);
        let mut config = test_random_config();
        config.edge_case_probability = 0.0;
        config.memory_access_config.memory_base_address_range = (0x8000_2000, 0x8000_200f);
        config.vector_execution_config.sew_bits = vec![16];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (4, 4);
        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
        config.vector_execution_config.tail_agnostic_probability = 0.0;
        config.vector_execution_config.mask_agnostic_probability = 0.0;

        for (pattern, reverse) in [
            (
                riscv_instruction_types::VectorIndexPattern::ElementStride,
                false,
            ),
            (
                riscv_instruction_types::VectorIndexPattern::ReverseElementStride,
                true,
            ),
        ] {
            config.vector_execution_config.index_patterns = vec![pattern];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vluxseg2ei16.v v1, (x8), v2",
                IsaDecodeContext::RV64,
            )
            .expect("decode indexed segment load");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            let setup = sequence
                .pre_instructions
                .iter()
                .map(AsmEncode::encode_asm)
                .collect::<Vec<_>>();

            assert_eq!(
                setup
                    .iter()
                    .filter(|asm| asm.starts_with("vsetivli x0, 4, e16, m1"))
                    .count(),
                2,
                "index initialization must switch to its EEW/EMUL VTYPE and restore the main VTYPE: {setup:?}"
            );
            assert!(setup.iter().any(|asm| asm.starts_with("vid.v v")));
            assert_eq!(
                setup.iter().any(|asm| asm.starts_with("vrsub.vx v")),
                reverse,
                "unexpected reverse-index setup: {setup:?}"
            );
            assert!(setup.iter().any(|asm| asm.starts_with("vmul.vx v")));
            assert!(
                sequence.pre_instructions.iter().any(|instruction| matches!(
                    instruction,
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate,
                        purpose: LoadImmediatePurpose::Generic,
                        ..
                    }) if immediate.as_i64() == 4
                )),
                "missing four-byte index scale: {setup:?}"
            );
            if reverse {
                assert!(sequence.pre_instructions.iter().any(|instruction| matches!(
                    instruction,
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate,
                        purpose: LoadImmediatePurpose::Generic,
                        ..
                    }) if immediate.as_i64() == 3
                )));
            }
            assert_eq!(base_address(&sequence), 0x8000_2000);
        }
    }

    #[test]
    fn strided_vector_memory_covers_positive_and_negative_signed_footprints() {
        fn immediate_loads(
            sequence: &InstructionSequence<RiscvInstruction>,
        ) -> Vec<(u8, i64, LoadImmediatePurpose)> {
            sequence
                .pre_instructions
                .iter()
                .filter_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate,
                        purpose,
                    }) => Some((ValidatedValue::get(rd), immediate.as_i64(), *purpose)),
                    _ => None,
                })
                .collect()
        }

        let mut rng = StdRng::seed_from_u64(0x5354_5244_5349_474e);
        let mut config = test_random_config();
        config.edge_case_probability = 0.0;
        config.memory_access_config.memory_base_address_range = (0x8000_3000, 0x8000_300f);
        config.vector_execution_config.sew_bits = vec![16];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (4, 4);
        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];

        for (pattern, stride, base) in [
            (
                riscv_instruction_types::VectorStridePattern::PositiveElementStride,
                4i64,
                0x8000_3000i64,
            ),
            (
                riscv_instruction_types::VectorStridePattern::NegativeElementStride,
                -4i64,
                0x8000_300ci64,
            ),
        ] {
            config.vector_execution_config.stride_patterns = vec![pattern];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vssseg2e16.v v1, (x8), x9",
                IsaDecodeContext::RV64,
            )
            .expect("decode strided segment store");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {pattern:?}: {error}"));
            let loads = immediate_loads(&sequence);
            let stride_register = sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == "xs2")
                .expect("strided instruction exposes xs2")
                .register
                .physical_number;
            let base_register = sequence
                .instruction
                .sequence_memory_base_registers()
                .into_iter()
                .next()
                .map(|register| ValidatedValue::get(&register))
                .expect("strided instruction exposes its base");

            assert_ne!(stride_register, base_register);
            assert!(loads.contains(&(stride_register, stride, LoadImmediatePurpose::Generic)));
            assert!(loads.contains(&(base_register, base, LoadImmediatePurpose::BaseAddress)));
            let lowest = if stride < 0 { base - 12 } else { base };
            let highest = if stride < 0 { base + 3 } else { base + 15 };
            assert_eq!(lowest, 0x8000_3000i64);
            assert_eq!(highest, 0x8000_300fi64);
        }
    }

    #[test]
    fn vector_memory_address_contracts_reject_empty_or_unrepresentable_domains() {
        let mut rng = StdRng::seed_from_u64(0x4d45_4d5f_4552_5253);
        let mut config = test_random_config();
        config.vector_execution_config.index_patterns.clear();
        let indexed = RiscvInstruction::decode_asm_with_context(
            "vluxei8.v v1, (x8), v2",
            IsaDecodeContext::RV64,
        )
        .expect("decode indexed load");
        let error = build_instruction_sequence(indexed.clone(), &mut rng, &config)
            .expect_err("missing indexed-offset contract must not imply zero");
        assert!(error.to_string().contains("index_patterns"), "{error}");

        config.vector_execution_config.index_patterns =
            vec![riscv_instruction_types::VectorIndexPattern::ElementStride];
        config.vector_execution_config.vlen_bits = 4096;
        config
            .vector_execution_config
            .operand_scratch_memory_address_range = Some((0x4000, 0x41ff));
        config.vector_execution_config.sew_bits = vec![64];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (5, 5);
        let indexed_segment = RiscvInstruction::decode_asm_with_context(
            "vluxseg8ei8.v v1, (x8), v2",
            IsaDecodeContext::RV64,
        )
        .expect("decode narrow-index segment load");
        let error = build_instruction_sequence(indexed_segment, &mut rng, &config)
            .expect_err("offsets that exceed index EEW must not wrap");
        assert!(error.to_string().contains("no legal configured"), "{error}");

        let mut config = test_random_config();
        config.vector_execution_config.stride_patterns.clear();
        let strided = RiscvInstruction::decode_asm_with_context(
            "vsse8.v v1, (x8), x9",
            IsaDecodeContext::RV64,
        )
        .expect("decode strided store");
        let error = build_instruction_sequence(strided.clone(), &mut rng, &config)
            .expect_err("missing stride contract must not imply zero");
        assert!(error.to_string().contains("stride_patterns"), "{error}");

        config.vector_execution_config.stride_patterns =
            vec![riscv_instruction_types::VectorStridePattern::PositiveElementStride];
        config.register_operand_config.integer_register_number_range = (8, 8);
        let error = build_instruction_sequence(strided, &mut rng, &config)
            .expect_err("base and stride registers must not alias");
        assert!(error.to_string().contains("no nonzero register"), "{error}");
    }

    #[test]
    fn integer_vector_contexts_use_every_explicitly_legal_sew_lmul_pair() {
        let mut rng = StdRng::seed_from_u64(0x5345_575f_4c4d_554c);
        for sew in [8u16, 16, 32, 64] {
            for lmul in [
                riscv_instruction_types::VectorLmul::Mf8,
                riscv_instruction_types::VectorLmul::Mf4,
                riscv_instruction_types::VectorLmul::Mf2,
                riscv_instruction_types::VectorLmul::M1,
                riscv_instruction_types::VectorLmul::M2,
                riscv_instruction_types::VectorLmul::M4,
                riscv_instruction_types::VectorLmul::M8,
            ] {
                let mut config = test_random_config();
                config.vector_execution_config.sew_bits = vec![sew];
                config.vector_execution_config.floating_sew_bits.clear();
                config.vector_execution_config.lmul_values = vec![lmul];
                config.vector_execution_config.active_element_count_range = (1, 1);
                let instruction = RiscvInstruction::decode_asm_with_context(
                    "vadd.vv v1, v2, v3",
                    IsaDecodeContext::RV64,
                )
                .expect("decode vector add");
                let result = build_instruction_sequence(instruction, &mut rng, &config);
                let (numerator, denominator) = lmul.ratio();
                let vlmax =
                    128u64 * u64::from(numerator) / (u64::from(sew) * u64::from(denominator));
                let sew_fits_lmul_elen =
                    u64::from(sew) * u64::from(denominator) <= 64 * u64::from(numerator);
                if vlmax == 0 || !sew_fits_lmul_elen {
                    result.expect_err("reserved VTYPE contexts must be rejected");
                } else {
                    let sequence = result.unwrap_or_else(|error| {
                        panic!("e{sew},{} should be legal: {error}", lmul.mnemonic())
                    });
                    let expected = format!("vsetivli x0, 1, e{sew}, {}", lmul.mnemonic());
                    assert!(
                        sequence
                            .pre_instructions
                            .iter()
                            .any(|instruction| instruction.encode_asm().starts_with(&expected))
                    );
                }
            }
        }
    }

    #[test]
    fn vector_eew_emul_shapes_cover_widen_narrow_mask_index_segment_and_extension_sources() {
        fn build_with_context(
            asm: &str,
            sew: u16,
            lmul: riscv_instruction_types::VectorLmul,
            rng: &mut StdRng,
        ) -> InstructionSequence<RiscvInstruction> {
            let mut config = test_random_config();
            config.vector_execution_config.sew_bits = vec![sew];
            config.vector_execution_config.floating_sew_bits.clear();
            config.vector_execution_config.lmul_values = vec![lmul];
            config.vector_execution_config.active_element_count_range = (1, 1);
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            build_instruction_sequence(instruction, rng, &config).unwrap_or_else(|error| {
                panic!("build `{asm}` at e{sew},{}: {error}", lmul.mnemonic())
            })
        }

        fn start(sequence: &InstructionSequence<RiscvInstruction>, operand_name: &str) -> u8 {
            sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == operand_name)
                .unwrap_or_else(|| panic!("missing vector operand {operand_name}"))
                .register
                .physical_number
        }

        fn assert_disjoint(groups: &[(u8, u8)]) {
            let mut occupied = HashSet::new();
            for &(group_start, size) in groups {
                for number in group_start..group_start + size {
                    assert!(
                        occupied.insert(number),
                        "overlapping vector register v{number}"
                    );
                }
            }
        }

        let mut rng = StdRng::seed_from_u64(0x4545_575f_454d_554c);

        let widening = build_with_context("vwadd.vv v1, v2, v3", 32, VectorLmul::M4, &mut rng);
        let widening_groups = [
            (start(&widening, "vd"), 8),
            (start(&widening, "vs2"), 4),
            (start(&widening, "vs1"), 4),
        ];
        assert_eq!(widening_groups[0].0 % 8, 0);
        assert_eq!(widening_groups[1].0 % 4, 0);
        assert_eq!(widening_groups[2].0 % 4, 0);
        assert_disjoint(&widening_groups);

        let narrowing = build_with_context("vnsrl.wv v1, v2, v3", 32, VectorLmul::M4, &mut rng);
        let narrowing_groups = [
            (start(&narrowing, "vs2"), 8),
            (start(&narrowing, "vd"), 4),
            (start(&narrowing, "vs1"), 4),
        ];
        assert_eq!(narrowing_groups[0].0 % 8, 0);
        assert_disjoint(&narrowing_groups);

        let mask_result = build_with_context("vmseq.vv v1, v2, v3", 8, VectorLmul::M8, &mut rng);
        let mask_groups = [
            (start(&mask_result, "vd"), 1),
            (start(&mask_result, "vs2"), 8),
            (start(&mask_result, "vs1"), 8),
        ];
        assert_eq!(mask_groups[1].0 % 8, 0);
        assert_eq!(mask_groups[2].0 % 8, 0);
        assert_disjoint(&mask_groups);

        let indexed = build_with_context("vluxei64.v v1, (x8), v2", 8, VectorLmul::M1, &mut rng);
        assert_eq!(start(&indexed, "vs2") % 8, 0);
        assert_disjoint(&[(start(&indexed, "vs2"), 8), (start(&indexed, "vd"), 1)]);

        let fixed_eew = build_with_context("vle64.v v1, (x8)", 8, VectorLmul::M1, &mut rng);
        assert_eq!(start(&fixed_eew, "vd") % 8, 0);

        let segment = build_with_context("vlseg8e8.v v1, (x8)", 64, VectorLmul::M1, &mut rng);
        assert!(start(&segment, "vd") <= 24);

        let extension = build_with_context("vsext.vf8 v1, v2", 64, VectorLmul::M8, &mut rng);
        assert_eq!(start(&extension, "vd") % 8, 0);
        assert_disjoint(&[(start(&extension, "vd"), 8), (start(&extension, "vs2"), 1)]);

        for (asm, sew, lmul) in [
            ("vlseg8e64.v v1, (x8)", 8, VectorLmul::M2),
            ("vsext.vf8 v1, v2", 32, VectorLmul::M1),
        ] {
            let mut config = test_random_config();
            config.vector_execution_config.sew_bits = vec![sew];
            config.vector_execution_config.floating_sew_bits.clear();
            config.vector_execution_config.lmul_values = vec![lmul];
            config.vector_execution_config.active_element_count_range = (1, 1);
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("illegal EEW/EMUL context must not be widened or auto-corrected");
            assert!(error.to_string().contains("no legal configured"), "{error}");
        }
    }

    #[test]
    fn vector_floating_widths_are_an_explicit_capability_not_inferred_from_elen() {
        let mut rng = StdRng::seed_from_u64(0x464c_4f41_545f_5345);
        let instruction = RiscvInstruction::decode_asm_with_context(
            "vfadd.vv v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode vector floating add");

        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![64];
        config.vector_execution_config.floating_sew_bits = vec![64];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M2];
        config.vector_execution_config.active_element_count_range = (1, 1);
        let sequence = build_instruction_sequence(instruction.clone(), &mut rng, &config)
            .expect("explicit FP64 vector capability should permit e64");
        assert!(sequence.pre_instructions.iter().any(|instruction| {
            instruction
                .encode_asm()
                .starts_with("vsetivli x0, 1, e64, m2")
        }));

        config.vector_execution_config.floating_sew_bits.clear();
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("ELEN=64 alone must not imply vector FP64 support");
        assert!(error.to_string().contains("floating_sew_bits"), "{error}");

        let widening = RiscvInstruction::decode_asm_with_context(
            "vfwadd.vv v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode widening vector floating add");
        config.vector_execution_config.sew_bits = vec![32];
        config.vector_execution_config.floating_sew_bits = vec![32];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        let error = build_instruction_sequence(widening.clone(), &mut rng, &config)
            .expect_err("widening FP32 to FP64 requires both widths explicitly");
        assert!(error.to_string().contains("no legal configured"), "{error}");

        config.vector_execution_config.sew_bits = vec![32, 64];
        config.vector_execution_config.floating_sew_bits = vec![32, 64];
        let sequence = build_instruction_sequence(widening, &mut rng, &config)
            .expect("explicit FP32 and FP64 support should permit widening");
        assert!(sequence.pre_instructions.iter().any(|instruction| {
            instruction
                .encode_asm()
                .starts_with("vsetivli x0, 1, e32, m1")
        }));
    }

    #[test]
    fn every_vector_floating_instruction_saves_selects_and_restores_concrete_frm() {
        let mut rng = StdRng::seed_from_u64(0x5646_524d_5f44_594e);
        for frm in 0..=4 {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F64));
            config
                .floating_point_execution_config
                .dynamic_rounding_modes = vec![frm];
            config.floating_point_execution_config.fflags_initial_values = vec![0];
            config.vector_execution_config.sew_bits = vec![32];
            config.vector_execution_config.floating_sew_bits = vec![32];
            config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
            config.vector_execution_config.active_element_count_range = (1, 1);
            config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];

            // VFSGNJ is mathematically unaffected by rounding, but the V specification still
            // reserves execution with an invalid frm. It therefore exercises the rule that the
            // concrete-mode capsule applies to every vector floating-point instruction.
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vfsgnj.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode VFSGNJ.VV");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build VFSGNJ.VV frm={frm}: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(pre[pre.len() - 5].starts_with("csrrwi x0, vstart, "));
            assert_eq!(
                &pre[pre.len() - 4..],
                &[
                    "csrrs x28, frm, x0".to_string(),
                    format!("csrrwi x0, frm, {frm}"),
                    "csrrs x29, fflags, x0".to_string(),
                    "csrrwi x0, fflags, 0".to_string(),
                ]
            );
            assert_eq!(
                post,
                vec![
                    "csrrw x30, fflags, x29".to_string(),
                    "csrrw x0, frm, x28".to_string(),
                ]
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn vector_scalar_floating_sources_follow_active_sew_and_box_bfloat_without_flh() {
        let mut rng = StdRng::seed_from_u64(0x5646_5352_435f_5345);
        for (sew, expected_store, expected_load) in [
            (16, "sh x29, 0(x28)", "flh f3, 0(x28)"),
            (32, "sw x29, 0(x28)", "flw f3, 0(x28)"),
            (64, "sd x29, 0(x28)", "fld f3, 0(x28)"),
        ] {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F64));
            config.vector_execution_config.sew_bits = vec![sew];
            config.vector_execution_config.floating_sew_bits = vec![sew];
            config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
            config.vector_execution_config.active_element_count_range = (1, 1);
            config.vector_execution_config.masked_operation_probability = 0.0;
            config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
            config.floating_point_execution_config.source_value_patterns =
                vec![ScalarFloatingPointValuePattern::PositiveOne];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vfadd.vf v1, v2, f3",
                IsaDecodeContext::RV64,
            )
            .expect("decode VFADD.VF");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build VFADD.VF e{sew}: {error}"));
            let rendered = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            assert!(
                rendered
                    .iter()
                    .any(|instruction| instruction
                        .starts_with(&format!("vsetivli x0, 1, e{sew}, m1"))),
                "{rendered:?}"
            );
            assert!(
                rendered
                    .iter()
                    .any(|instruction| instruction == expected_store)
            );
            assert!(
                rendered
                    .iter()
                    .any(|instruction| instruction == expected_load)
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }

        let mut config = test_random_config();
        config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F32));
        config.vector_execution_config.sew_bits = vec![16];
        config.vector_execution_config.floating_sew_bits = vec![16];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (1, 1);
        config.vector_execution_config.masked_operation_probability = 0.0;
        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
        config.floating_point_execution_config.source_value_patterns =
            vec![ScalarFloatingPointValuePattern::PositiveOne];
        let bfloat = RiscvInstruction::decode_asm_with_context(
            "vfwmaccbf16.vf v1, f3, v2",
            IsaDecodeContext::RV64,
        )
        .expect("decode VFWMACCBF16.VF");
        let sequence = build_instruction_sequence(bfloat, &mut rng, &config)
            .expect("BF16 vector scalar source should require F but not FLH/Zfhmin");
        let rendered = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(
            rendered
                .iter()
                .any(|instruction| instruction == "sw x29, 0(x28)")
        );
        assert!(
            rendered
                .iter()
                .any(|instruction| instruction == "flw f3, 0(x28)")
        );
        assert!(
            rendered
                .iter()
                .any(|instruction| instruction == "li x29, 4294918016")
        );
        assert!(
            !rendered
                .iter()
                .any(|instruction| instruction.starts_with("flh "))
        );

        let mut config = test_random_config();
        config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F32));
        config.vector_execution_config.sew_bits = vec![8, 32];
        config.vector_execution_config.floating_sew_bits = vec![32];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (1, 1);
        config.vector_execution_config.masked_operation_probability = 0.0;
        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
        config.floating_point_execution_config.source_value_patterns =
            vec![ScalarFloatingPointValuePattern::PositiveOne];
        let comparison = RiscvInstruction::decode_asm_with_context(
            "vmfeq.vf v1, v2, f3",
            IsaDecodeContext::RV64,
        )
        .expect("decode VMFEQ.VF");
        let sequence = build_instruction_sequence(comparison, &mut rng, &config)
            .expect("VMF comparisons must use the floating SEW domain");
        let rendered = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert!(
            rendered
                .iter()
                .any(|instruction| instruction.starts_with("vsetivli x0, 1, e32, m1"))
        );
        assert!(
            rendered
                .iter()
                .any(|instruction| instruction == "flw f3, 0(x28)")
        );
    }

    #[test]
    fn vector_scalar_floating_sources_reject_missing_state_patterns_and_flen() {
        let instruction = || {
            RiscvInstruction::decode_asm_with_context("vfadd.vf v1, v2, f3", IsaDecodeContext::RV64)
                .expect("decode VFADD.VF")
        };
        let mut rng = StdRng::seed_from_u64(0x5646_5352_435f_4552);

        let mut config = test_random_config();
        config.csr_execution_config.floating_state_enabled = false;
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("vector state must not imply an enabled floating register file");
        assert!(error.to_string().contains("floating_state_enabled=true"));

        let rounding_insensitive = || {
            RiscvInstruction::decode_asm_with_context(
                "vfsgnj.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode VFSGNJ.VV")
        };
        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .dynamic_rounding_modes
            .clear();
        let error = build_instruction_sequence(rounding_insensitive(), &mut rng, &config)
            .expect_err("every vector floating instruction needs a concrete frm domain");
        assert!(
            error.to_string().contains("implicitly reads frm"),
            "{error}"
        );

        let mut config = test_random_config();
        config.register_operand_config.integer_register_number_range = (13, 31);
        let error = build_instruction_sequence(rounding_insensitive(), &mut rng, &config)
            .expect_err("vector frm scratch range must be explicitly reserved");
        assert!(error.to_string().contains("must be disjoint"), "{error}");

        let mut config = test_random_config();
        config
            .floating_point_execution_config
            .source_value_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_boxing_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_signs
            .clear();
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = None;
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("a VectorSew source without patterns must fail");
        assert!(error.to_string().contains("source_value_patterns"));

        let mut config = test_random_config();
        config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F32));
        config.vector_execution_config.sew_bits = vec![64];
        config.vector_execution_config.floating_sew_bits = vec![64];
        let error = build_instruction_sequence(instruction(), &mut rng, &config)
            .expect_err("floating SEW wider than FLEN must not be accepted");
        assert!(error.to_string().contains("wider than isa_profile FLEN"));

        let mut config = test_random_config();
        config.isa_profile = IsaProfile::new(XLen::X64, Some(FLen::F32));
        config.vector_execution_config.sew_bits = vec![32];
        config.vector_execution_config.floating_sew_bits = vec![32];
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (1, 1);
        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
        config
            .floating_point_execution_config
            .source_value_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_boxing_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_payload_patterns
            .clear();
        config
            .floating_point_execution_config
            .source_nan_signs
            .clear();
        config
            .floating_point_execution_config
            .source_scratch_memory_address_range = None;
        let destination_only =
            RiscvInstruction::decode_asm_with_context("vfmv.f.s f1, v2", IsaDecodeContext::RV64)
                .expect("decode VFMV.F.S");
        let sequence = build_instruction_sequence(destination_only, &mut rng, &config)
            .expect("a destination-only f operand must not invent a source contract");
        assert!(!sequence.pre_instructions.iter().any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    purpose: LoadImmediatePurpose::FloatingPointSourceAddress,
                    ..
                })
            )
        }));
    }

    #[test]
    fn vector_restart_rounding_and_saturation_states_are_explicit_and_observable() {
        let mut rng = StdRng::seed_from_u64(0x5653_5441_5445_4353);
        let mut config = test_random_config();
        config.vector_execution_config.sew_bits = vec![8];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (8, 8);
        config.vector_execution_config.masked_operation_probability = 0.0;

        for (strategy, expected) in [
            (VectorStartStrategy::Zero, 0),
            (VectorStartStrategy::FirstNonzero, 1),
            (VectorStartStrategy::MiddleActive, 4),
            (VectorStartStrategy::LastActive, 7),
        ] {
            config.vector_execution_config.vstart_strategies = vec![strategy];
            let instruction = RiscvInstruction::decode_asm_with_context(
                "vadd.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode vector add");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build {strategy:?}: {error}"));
            assert_eq!(
                sequence.pre_instructions.last().map(AsmEncode::encode_asm),
                Some(format!("csrrwi x0, vstart, {expected}"))
            );
        }

        config.vector_execution_config.vstart_strategies.clear();
        let instruction =
            RiscvInstruction::decode_asm_with_context("vadd.vv v1, v2, v3", IsaDecodeContext::RV64)
                .expect("decode vector add");
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("missing vstart contract must not imply zero");
        assert!(error.to_string().contains("vstart_strategies"), "{error}");

        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::LastActive];
        let reduction = RiscvInstruction::decode_asm_with_context(
            "vredsum.vs v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode vector reduction");
        let error = build_instruction_sequence(reduction, &mut rng, &config)
            .expect_err("a reduction must not receive a nonzero vstart");
        assert!(error.to_string().contains("zero_required=true"), "{error}");

        config.vector_execution_config.vstart_strategies = vec![VectorStartStrategy::Zero];
        for vxrm in 0..=3 {
            config.vector_execution_config.vxrm_values = vec![vxrm];
            let averaging = RiscvInstruction::decode_asm_with_context(
                "vaadd.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode averaging vector add");
            let sequence = build_instruction_sequence(averaging, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build vxrm={vxrm}: {error}"));
            assert!(sequence.pre_instructions.iter().any(|instruction| {
                instruction.encode_asm() == format!("csrrwi x0, vxrm, {vxrm}")
            }));
        }

        config.vector_execution_config.vxrm_values.clear();
        let averaging = RiscvInstruction::decode_asm_with_context(
            "vaadd.vv v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode averaging vector add");
        let error = build_instruction_sequence(averaging, &mut rng, &config)
            .expect_err("missing vxrm contract must be rejected");
        assert!(
            error.to_string().contains("vxrm_values is empty"),
            "{error}"
        );

        config.vector_execution_config.vxrm_values = vec![0, 1, 2, 3];
        for initial_vxsat in [false, true] {
            config.vector_execution_config.vxsat_values = vec![initial_vxsat];
            let saturating = RiscvInstruction::decode_asm_with_context(
                "vsadd.vv v1, v2, v3",
                IsaDecodeContext::RV64,
            )
            .expect("decode saturating vector add");
            let sequence = build_instruction_sequence(saturating, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build vxsat={initial_vxsat}: {error}"));
            assert!(sequence.pre_instructions.iter().any(|instruction| {
                instruction.encode_asm() == format!("csrrwi x0, vxsat, {}", u8::from(initial_vxsat))
            }));
            assert!(
                sequence
                    .post_instructions
                    .iter()
                    .any(|instruction| instruction.encode_asm() == "csrrs x28, vxsat, x0")
            );
        }

        config.vector_execution_config.vxsat_values.clear();
        let saturating = RiscvInstruction::decode_asm_with_context(
            "vsadd.vv v1, v2, v3",
            IsaDecodeContext::RV64,
        )
        .expect("decode saturating vector add");
        let error = build_instruction_sequence(saturating, &mut rng, &config)
            .expect_err("missing vxsat initial-state contract must be rejected");
        assert!(
            error.to_string().contains("vxsat_values is empty"),
            "{error}"
        );
    }

    #[test]
    fn vector_memory_final_base_covers_cache_and_page_boundaries_without_overrun() {
        let mut rng = StdRng::seed_from_u64(0x5645_435f_424f_554e);
        let mut config = test_random_config();
        config.edge_case_probability = 1.0;
        config.memory_access_config.memory_base_address_range = (0x8000_2000, 0x8000_3fff);
        config.vector_execution_config.sew_bits = vec![8];
        config.vector_execution_config.floating_sew_bits.clear();
        config.vector_execution_config.lmul_values = vec![VectorLmul::M1];
        config.vector_execution_config.active_element_count_range = (8, 8);
        let instruction =
            RiscvInstruction::decode_asm_with_context("vle8.v v1, (x8)", IsaDecodeContext::RV64)
                .expect("decode unit-stride vector load");

        let mut saw_cache_boundary = false;
        let mut saw_page_boundary = false;
        for _ in 0..512 {
            let sequence = build_instruction_sequence(instruction.clone(), &mut rng, &config)
                .expect("bounded vector load should always receive a safe base");
            let base_loads = sequence
                .pre_instructions
                .iter()
                .filter_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        immediate,
                        purpose: LoadImmediatePurpose::BaseAddress,
                        ..
                    }) => Some(immediate.as_i64() as u64),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert!(
                !base_loads.is_empty(),
                "footprint-aware vector setup must initialize the memory base"
            );
            assert_eq!(
                base_loads.len(),
                1,
                "vector memory setup must own the base instead of being overwritten by generic setup"
            );
            let base = *base_loads
                .last()
                .expect("vector setup must write the final base address");
            assert!(
                (0x8000_2000..=0x8000_3ff8).contains(&base),
                "unexpected final vector base {base:#x}; loads={base_loads:#x?}"
            );
            let last_byte = base + 7;
            assert!(last_byte <= 0x8000_3fff);

            saw_cache_boundary |=
                base / 64 != last_byte / 64 || base % 64 == 0 || last_byte % 64 == 63;
            saw_page_boundary |=
                base / 4096 != last_byte / 4096 || base % 4096 == 0 || last_byte % 4096 == 4095;
        }
        assert!(
            saw_cache_boundary,
            "no cache-line boundary case was generated"
        );
        assert!(saw_page_boundary, "no page boundary case was generated");
    }

    #[test]
    fn vsetvl_receives_distinct_runtime_avl_and_legal_vtype_registers() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("vsetvl x5, x6, x6", IsaDecodeContext::RV64)
                .expect("decode vsetvl");
        let mut rng = StdRng::seed_from_u64(0x5653_4554_564c_4354);
        let sequence = build_instruction_sequence(instruction, &mut rng, &test_random_config())
            .expect("vsetvl context should be constructed");
        let operands = sequence.instruction.register_operands();
        let xs1 = operands
            .iter()
            .find(|operand| operand.name == "xs1")
            .expect("xs1")
            .register
            .physical_number;
        let xs2 = operands
            .iter()
            .find(|operand| operand.name == "xs2")
            .expect("xs2")
            .register
            .physical_number;
        assert_ne!(xs1, 0);
        assert_ne!(xs2, 0);
        assert_ne!(xs1, xs2);
        assert!(sequence.pre_instructions.iter().any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { rd, .. })
                    if rd.get() == xs1
            )
        }));
        assert!(sequence.pre_instructions.iter().any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { rd, .. })
                    if rd.get() == xs2
            )
        }));
    }

    fn rv32_test_random_config(extension: RV32Extensions) -> RandomConfig {
        RandomConfig {
            isa_profile: IsaProfile::new(XLen::X32, Some(FLen::F128)),
            csr_selection_config: csr_config_from_rv32_extensions(&[extension]),
            ..test_random_config()
        }
    }

    fn rv64_test_random_config(extension: RV64Extensions) -> RandomConfig {
        RandomConfig {
            isa_profile: IsaProfile::new(XLen::X64, Some(FLen::F128)),
            csr_selection_config: csr_config_from_rv64_extensions(&[extension]),
            ..test_random_config()
        }
    }

    const SAMPLES_PER_INSTRUCTION: usize = 30;

    fn complete_rv32_test_selection(extension: RV32Extensions) -> Vec<RV32Extensions> {
        fn visit(
            extension: RV32Extensions,
            selected: &mut Vec<RV32Extensions>,
            seen: &mut HashSet<RV32Extensions>,
        ) {
            if !seen.insert(extension) {
                return;
            }
            selected.push(extension);
            let Some(branch) =
                crate::march_util::MarchExtension::requirement_branches(&extension).first()
            else {
                return;
            };
            for required in branch.all_of {
                let dependency = all::<RV32Extensions>()
                    .find(|candidate| candidate.to_string() == *required)
                    .unwrap_or_else(|| panic!("RV32 dependency {required} is not selectable"));
                visit(dependency, selected, seen);
            }
        }

        let mut selected = Vec::new();
        visit(extension, &mut selected, &mut HashSet::new());
        crate::march_util::validate_rv32_gnu_extensions(&selected)
            .expect("test dependency closure must be valid");
        selected
    }

    fn complete_rv64_test_selection(extension: RV64Extensions) -> Vec<RV64Extensions> {
        fn visit(
            extension: RV64Extensions,
            selected: &mut Vec<RV64Extensions>,
            seen: &mut HashSet<RV64Extensions>,
        ) {
            if !seen.insert(extension) {
                return;
            }
            selected.push(extension);
            let Some(branch) =
                crate::march_util::MarchExtension::requirement_branches(&extension).first()
            else {
                return;
            };
            for required in branch.all_of {
                let dependency = all::<RV64Extensions>()
                    .find(|candidate| candidate.to_string() == *required)
                    .unwrap_or_else(|| panic!("RV64 dependency {required} is not selectable"));
                visit(dependency, selected, seen);
            }
        }

        let mut selected = Vec::new();
        visit(extension, &mut selected, &mut HashSet::new());
        crate::march_util::validate_rv64_gnu_extensions(&selected)
            .expect("test dependency closure must be valid");
        selected
    }

    fn generate_rv32_instructions(
        extension: RV32Extensions,
    ) -> Result<Vec<String>, RandomGenerationError> {
        let mut rng = rand::rng();
        let config = rv32_test_random_config(extension);
        let results = extension.all_instruction_sequences_for_test(
            &mut rng,
            &config,
            SAMPLES_PER_INSTRUCTION,
        );
        results
            .into_iter()
            .map(|r| r.map(|seq| seq.encode_asm()))
            .collect()
    }

    fn generate_rv64_instructions(
        extension: RV64Extensions,
    ) -> Result<Vec<String>, RandomGenerationError> {
        let mut rng = rand::rng();
        let config = rv64_test_random_config(extension);
        let results = extension.all_instruction_sequences_for_test(
            &mut rng,
            &config,
            SAMPLES_PER_INSTRUCTION,
        );
        results
            .into_iter()
            .map(|r| r.map(|seq| seq.encode_asm()))
            .collect()
    }

    fn create_assembly_file(instructions: &[String], filename: &str) -> std::io::Result<()> {
        // Delete any existing file with the same name first.
        if std::path::Path::new(filename).exists() {
            std::fs::remove_file(filename)?;
        }

        // Build the full assembly-file contents in memory.
        let mut content = String::new();

        content.push_str(".section .text\n");
        content.push_str(".global _start\n");
        content.push_str("_start:\n");

        for inst in instructions {
            content.push_str(&format!("    {}\n", inst));
        }

        content.push_str("    # Exit program\n");
        content.push_str("    li a0, 0\n");
        content.push_str("    li a7, 93\n");
        content.push_str("    ecall\n");

        // Retry file creation several times.
        for attempt in 1..=5 {
            match std::fs::write(filename, &content) {
                Ok(_) => {
                    // After a successful write, wait briefly so the filesystem can catch up.
                    std::thread::sleep(std::time::Duration::from_millis(10));

                    // Verify that the file really exists and is readable.
                    if std::path::Path::new(filename).exists() {
                        match std::fs::read_to_string(filename) {
                            Ok(read_content) => {
                                if read_content.len() == content.len() {
                                    return Ok(());
                                } else {
                                    return Err(std::io::Error::new(
                                        std::io::ErrorKind::InvalidData,
                                        format!(
                                            "文件内容长度不匹配: 期望 {}, 实际 {}",
                                            content.len(),
                                            read_content.len()
                                        ),
                                    ));
                                }
                            }
                            Err(e) => {
                                return Err(std::io::Error::new(
                                    std::io::ErrorKind::PermissionDenied,
                                    format!("无法读取刚创建的文件: {}", e),
                                ));
                            }
                        }
                    } else {
                        if attempt < 5 {
                            println!("    尝试 {}: 文件写入后不存在，重试...", attempt);
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            continue;
                        } else {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::NotFound,
                                format!("文件创建后不存在: {} (尝试 {})", filename, attempt),
                            ));
                        }
                    }
                }
                Err(e) => {
                    if attempt < 5 {
                        println!("    尝试 {}: 写入失败 {}, 重试...", attempt, e);
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        continue;
                    } else {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::Other,
                            format!("文件写入失败 (尝试 {}): {}", attempt, e),
                        ));
                    }
                }
            }
        }

        Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "所有文件创建尝试都失败了",
        ))
    }

    fn assert_instruction_roundtrip_with_context<T: AsmEncode + AsmDecodeWithContext>(
        asm: &str,
        ctx: IsaDecodeContext,
    ) {
        let instruction = T::decode_asm_with_context(asm, ctx)
            .unwrap_or_else(|err| panic!("failed to parse `{asm}`: {err}"));
        assert_eq!(instruction.encode_asm(), asm);
    }

    fn assert_sequence_roundtrip_with_context<T>(
        sequence: &InstructionSequence<T>,
        ctx: IsaDecodeContext,
    ) where
        T: Clone
            + AsmEncode
            + AsmDecodeWithContext
            + riscv_instruction_types::InstructionSequenceItem,
    {
        let instruction_asm = sequence.instruction.encode_asm();
        assert_instruction_roundtrip_with_context::<T>(&instruction_asm, ctx);

        let sequence_asm = sequence.encode_asm();
        assert_instruction_roundtrip_with_context::<InstructionSequence<T>>(&sequence_asm, ctx);
    }

    fn assert_random_generation_roundtrip_with_context<T, F>(
        label: &str,
        sample_count: usize,
        seed: u64,
        config: &RandomConfig,
        ctx: IsaDecodeContext,
        mut generate: F,
    ) where
        T: Clone
            + AsmEncode
            + AsmDecodeWithContext
            + riscv_instruction_types::InstructionSequenceItem,
        F: FnMut(
            &mut StdRng,
            &RandomConfig,
        ) -> Result<InstructionSequence<T>, RandomGenerationError>,
    {
        let mut rng = StdRng::seed_from_u64(seed);

        for sample_idx in 0..sample_count {
            let sequence = generate(&mut rng, config).unwrap_or_else(|err| {
                panic!("failed to generate roundtrip sample {sample_idx} for {label}: {err}")
            });
            assert_sequence_roundtrip_with_context(&sequence, ctx);
        }
    }

    fn resolve_riscv_assembler() -> PathBuf {
        if let Ok(path) = std::env::var("RISCV_AS") {
            let path = path.trim();
            if !path.is_empty() {
                return PathBuf::from(path);
            }
        }

        let bundled =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/riscv64-unknown-elf-as");
        if bundled.is_file() {
            return bundled;
        }

        PathBuf::from("riscv64-unknown-elf-as")
    }

    fn test_assembly(filename: &str, march: &str, output_path: &str) -> (bool, String) {
        // Re-check that the input file exists before running the test.
        for check_attempt in 1..=3 {
            if std::path::Path::new(filename).exists() {
                break;
            } else {
                if check_attempt < 3 {
                    println!("    检查 {}: 文件不存在，等待...", check_attempt);
                    std::thread::sleep(std::time::Duration::from_millis(100));
                } else {
                    return (false, format!("输入文件在所有检查后仍不存在: {}", filename));
                }
            }
        }

        // Try reading the file to confirm permissions and content integrity.
        match std::fs::File::open(filename) {
            Ok(_) => {
                // The file can be opened, so keep validating its contents.
                match std::fs::read_to_string(filename) {
                    Ok(content) => {
                        if content.is_empty() {
                            return (false, format!("输入文件 {} 为空", filename));
                        }
                        if !content.contains(".section .text") {
                            return (false, format!("输入文件 {} 内容格式不正确", filename));
                        }
                    }
                    Err(e) => {
                        return (false, format!("无法读取输入文件 {}: {}", filename, e));
                    }
                }
            }
            Err(e) => {
                return (false, format!("无法打开输入文件 {}: {}", filename, e));
            }
        }

        // Resolve the absolute file path.
        let abs_path = match std::fs::canonicalize(filename) {
            Ok(path) => path.to_string_lossy().to_string(),
            Err(_) => filename.to_string(),
        };

        // Remove any stale output file.
        let _ = std::fs::remove_file(output_path);

        let assembler = resolve_riscv_assembler();
        let assembler_display = assembler.display().to_string();

        let output = Command::new(&assembler)
            .arg(format!("-march={}", march))
            .arg("-o")
            .arg(output_path)
            .arg(&abs_path)
            .output();

        match output {
            Ok(result) => {
                let success = result.status.success();
                let stderr = String::from_utf8_lossy(&result.stderr);
                let stdout = String::from_utf8_lossy(&result.stdout);
                let has_error = stderr.to_lowercase().contains("error");

                let error_info = if !success || has_error {
                    format!(
                        "Exit code: {}\nCommand: {} -march={} -o {} {}\nSTDOUT:\n{}\nSTDERR:\n{}",
                        result.status.code().unwrap_or(-1),
                        assembler_display,
                        march,
                        output_path,
                        abs_path,
                        stdout,
                        stderr
                    )
                } else {
                    String::new()
                };

                (success && !has_error, error_info)
            }
            Err(e) => (
                false,
                format!("Command execution failed for {}: {}", assembler_display, e),
            ),
        }
    }

    #[derive(Debug, Clone)]
    enum MarchProbe {
        Supported,
        Unsupported { reason: String },
        ProbeFailure { reason: String },
    }

    fn sanitize_filename_component(value: &str) -> String {
        value
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
                    ch
                } else {
                    '_'
                }
            })
            .collect()
    }

    fn march_probe_cache() -> &'static Mutex<HashMap<String, MarchProbe>> {
        static CACHE: OnceLock<Mutex<HashMap<String, MarchProbe>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    /// Probe the assembler with a tiny assembly file before running the heavy random test.
    fn probe_march_support(march: &str) -> MarchProbe {
        if let Some(cached) = march_probe_cache().lock().unwrap().get(march).cloned() {
            return cached;
        }

        let probe = run_march_probe(march);
        march_probe_cache()
            .lock()
            .unwrap()
            .insert(march.to_string(), probe.clone());
        probe
    }

    fn run_march_probe(march: &str) -> MarchProbe {
        let assembler = resolve_riscv_assembler();
        let assembler_display = assembler.display().to_string();
        let suffix = format!(
            "{}_{}_{}",
            std::process::id(),
            sanitize_filename_component(march),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let asm_path = format!("probe_{}.S", suffix);
        let output_path = format!("probe_{}.o", suffix);
        let asm_source = ".section .text\n.global _start\n_start:\n    addi x0, x0, 0\n";

        let probe = (|| {
            std::fs::write(&asm_path, asm_source)
                .map_err(|err| format!("无法写入 march 探测文件 {}: {}", asm_path, err))?;

            let abs_path = std::fs::canonicalize(&asm_path)
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_else(|_| asm_path.clone());

            let output = Command::new(&assembler)
                .arg(format!("-march={}", march))
                .arg("-o")
                .arg(&output_path)
                .arg(&abs_path)
                .output()
                .map_err(|err| {
                    format!(
                        "march 探测命令执行失败: {} -march={} -o {} {}: {}",
                        assembler_display, march, output_path, abs_path, err
                    )
                })?;

            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr_lower = stderr.to_ascii_lowercase();

            if stderr_lower.contains("unknown prefixed isa extension")
                || stderr_lower.contains("unknown isa extension")
                || stderr_lower.contains("unsupported isa extension")
            {
                return Ok(MarchProbe::Unsupported {
                    reason: format!(
                        "GNU as 不支持 march `{}`\nCommand: {} -march={} -o {} {}\nSTDOUT:\n{}\nSTDERR:\n{}",
                        march, assembler_display, march, output_path, abs_path, stdout, stderr
                    ),
                });
            }

            if !output.status.success() || stderr_lower.contains("error") {
                return Ok(MarchProbe::ProbeFailure {
                    reason: format!(
                        "march 探测失败\nCommand: {} -march={} -o {} {}\nSTDOUT:\n{}\nSTDERR:\n{}",
                        assembler_display, march, output_path, abs_path, stdout, stderr
                    ),
                });
            }

            Ok(MarchProbe::Supported)
        })();

        let _ = std::fs::remove_file(&asm_path);
        let _ = std::fs::remove_file(&output_path);

        probe.unwrap_or_else(|reason| MarchProbe::ProbeFailure { reason })
    }

    #[derive(Debug, Clone)]
    enum TestOutcome {
        Success,
        Failure { details: String },
        Skipped { reason: String },
    }

    #[derive(Debug, Clone)]
    struct TestResult {
        name: String,
        outcome: TestOutcome,
    }

    impl TestResult {
        fn success(name: String) -> Self {
            Self {
                name,
                outcome: TestOutcome::Success,
            }
        }

        fn failure(name: String, details: impl Into<String>) -> Self {
            Self {
                name,
                outcome: TestOutcome::Failure {
                    details: details.into(),
                },
            }
        }

        fn skipped(name: String, reason: impl Into<String>) -> Self {
            Self {
                name,
                outcome: TestOutcome::Skipped {
                    reason: reason.into(),
                },
            }
        }
    }

    const PARALLEL_ENV_VAR: &str = "RISCV_TEST_THREADS";

    fn resolve_parallelism() -> usize {
        if let Ok(value) = std::env::var(PARALLEL_ENV_VAR) {
            match value.parse::<usize>() {
                Ok(parsed) if parsed > 0 => return parsed,
                _ => println!(
                    "警告: 环境变量 {} 的值无效 ({}), 将使用默认线程数",
                    PARALLEL_ENV_VAR, value
                ),
            }
        }

        std::thread::available_parallelism()
            .map(|count| count.get().saturating_sub(5).max(1))
            .unwrap_or(1)
    }

    fn run_in_parallel<E>(
        items: Vec<E>,
        worker: fn(E) -> TestResult,
        threads: usize,
    ) -> Vec<TestResult>
    where
        E: Send + 'static,
    {
        if items.is_empty() {
            return Vec::new();
        }

        let total_items = items.len();
        let max_threads = threads.max(1).min(total_items);
        let queue = Arc::new(Mutex::new({
            let mut deque = VecDeque::with_capacity(items.len());
            for (idx, item) in items.into_iter().enumerate() {
                deque.push_back((idx, item));
            }
            deque
        }));
        let results = Arc::new(Mutex::new(vec![None; total_items]));

        let mut handles = Vec::with_capacity(max_threads);
        for _ in 0..max_threads {
            let queue = Arc::clone(&queue);
            let results = Arc::clone(&results);
            handles.push(std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut queue_lock = queue.lock().unwrap();
                        queue_lock.pop_front()
                    };
                    match job {
                        Some((idx, item)) => {
                            let result = worker(item);
                            let mut results_lock = results.lock().unwrap();
                            results_lock[idx] = Some(result);
                        }
                        None => break,
                    }
                }
            }));
        }

        for handle in handles {
            let _ = handle.join();
        }

        let results = Arc::try_unwrap(results)
            .expect("无法回收结果所有权")
            .into_inner()
            .expect("无法获取结果");

        results
            .into_iter()
            .map(|entry| entry.expect("缺少测试结果"))
            .collect()
    }

    fn run_rv32_extension(extension: RV32Extensions) -> TestResult {
        let extension_name = format!("RV32_{:?}", extension);
        let selection = complete_rv32_test_selection(extension);
        let march = crate::march_util::try_build_rv32_gnu_march(&selection)
            .expect("validated RV32 test selection must build");

        match probe_march_support(&march) {
            MarchProbe::Supported => {}
            MarchProbe::Unsupported { reason } => {
                return TestResult::skipped(extension_name, reason);
            }
            MarchProbe::ProbeFailure { reason } => {
                return TestResult::failure(extension_name, reason);
            }
        }

        let instructions = match generate_rv32_instructions(extension) {
            Ok(instrs) => instrs,
            Err(err) => {
                return TestResult::failure(extension_name, format!("随机生成指令失败: {}", err));
            }
        };

        let filename = format!("test_{}.S", extension_name);
        let _ = std::fs::remove_file(&filename);

        if let Err(e) = create_assembly_file(&instructions, &filename) {
            return TestResult::failure(
                extension_name,
                format!("无法创建汇编文件 {}: {}", filename, e),
            );
        }

        if !std::path::Path::new(&filename).exists() {
            return TestResult::failure(
                extension_name,
                format!("汇编文件 {} 创建后不存在", filename),
            );
        }

        let output_path = format!("output_{}.o", extension_name);
        let (success, error_info) = test_assembly(&filename, &march, &output_path);

        let result = if success {
            TestResult::success(extension_name)
        } else {
            let mut details = if error_info.is_empty() {
                "未知错误".to_string()
            } else {
                error_info
            };

            match create_error_log(&extension_name, &instructions, &march, &details) {
                Ok((log_file, asm_file)) => {
                    details.push_str(&format!("; 错误日志: {}; 汇编文件: {}", log_file, asm_file));
                }
                Err(e) => details.push_str(&format!("; 创建错误日志失败: {}", e)),
            }

            TestResult::failure(extension_name, details)
        };

        let _ = std::fs::remove_file(&filename);
        let _ = std::fs::remove_file(&output_path);

        result
    }

    fn run_rv64_extension(extension: RV64Extensions) -> TestResult {
        let extension_name = format!("RV64_{:?}", extension);
        let selection = complete_rv64_test_selection(extension);
        let march = crate::march_util::try_build_rv64_gnu_march(&selection)
            .expect("validated RV64 test selection must build");

        match probe_march_support(&march) {
            MarchProbe::Supported => {}
            MarchProbe::Unsupported { reason } => {
                return TestResult::skipped(extension_name, reason);
            }
            MarchProbe::ProbeFailure { reason } => {
                return TestResult::failure(extension_name, reason);
            }
        }

        let instructions = match generate_rv64_instructions(extension) {
            Ok(instrs) => instrs,
            Err(err) => {
                return TestResult::failure(extension_name, format!("随机生成指令失败: {}", err));
            }
        };

        let filename = format!("test_{}.S", extension_name);
        let _ = std::fs::remove_file(&filename);

        if let Err(e) = create_assembly_file(&instructions, &filename) {
            return TestResult::failure(
                extension_name,
                format!("无法创建汇编文件 {}: {}", filename, e),
            );
        }

        if !std::path::Path::new(&filename).exists() {
            return TestResult::failure(
                extension_name,
                format!("汇编文件 {} 创建后不存在", filename),
            );
        }

        let output_path = format!("output_{}.o", extension_name);
        let (success, error_info) = test_assembly(&filename, &march, &output_path);

        let result = if success {
            TestResult::success(extension_name)
        } else {
            let mut details = if error_info.is_empty() {
                "未知错误".to_string()
            } else {
                error_info
            };

            match create_error_log(&extension_name, &instructions, &march, &details) {
                Ok((log_file, asm_file)) => {
                    details.push_str(&format!("; 错误日志: {}; 汇编文件: {}", log_file, asm_file));
                }
                Err(e) => details.push_str(&format!("; 创建错误日志失败: {}", e)),
            }

            TestResult::failure(extension_name, details)
        };

        let _ = std::fs::remove_file(&filename);
        let _ = std::fs::remove_file(&output_path);

        result
    }

    fn collect_rv32_extensions() -> Vec<RV32Extensions> {
        all::<RV32Extensions>()
            .filter(|extension| extension.instruction_count() != 0)
            .collect()
    }

    fn collect_rv64_extensions() -> Vec<RV64Extensions> {
        all::<RV64Extensions>()
            .filter(|extension| extension.instruction_count() != 0)
            .collect()
    }

    fn create_error_log(
        extension_name: &str,
        instructions: &[String],
        march: &str,
        error_info: &str,
    ) -> std::io::Result<(String, String)> {
        // Create the error-log directory.
        std::fs::create_dir_all("error_logs")?;

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let log_filename = format!("error_logs/{}_{}_errors.log", extension_name, timestamp);

        // Build the full log contents in memory.
        let mut log_content = String::new();

        log_content.push_str("=== 错误日志 ===\n");
        log_content.push_str(&format!("指令集扩展: {}\n", extension_name));
        log_content.push_str(&format!("MARCH: {}\n", march));
        log_content.push_str(&format!("时间: {}\n", timestamp));
        log_content.push_str(&format!("指令数量: {}\n", instructions.len()));
        log_content.push_str("\n");

        log_content.push_str("=== 错误详情 ===\n");
        log_content.push_str(error_info);
        log_content.push_str("\n\n");

        log_content.push_str("=== 生成的指令 ===\n");
        for (i, inst) in instructions.iter().enumerate() {
            log_content.push_str(&format!("{:4}: {}\n", i + 1, inst));
        }

        // Write the full log contents in one shot.
        std::fs::write(&log_filename, log_content)?;

        // Also save the assembly file under the error-log directory.
        let asm_filename = format!("error_logs/{}_{}.S", extension_name, timestamp);
        create_assembly_file(instructions, &asm_filename)?;

        Ok((log_filename, asm_filename))
    }

    #[test]
    fn separated_instruction_offset_access() -> Result<(), Box<dyn std::error::Error>> {
        let xd = IntegerRegister::new(5)?;
        let base = riscv_instruction_types::BaseAddressRegister::new(9)?;
        let imm = riscv_instruction_types::Immediate::<12, true>::new(16)?;
        let lw_struct = RV32_I_LW { imm, xs1: base, xd };

        assert_eq!(lw_struct.offset_operand_value(), Some(16));

        let lw_instruction =
            RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::LW(lw_struct.clone())));
        assert_eq!(lw_instruction.offset_operand_value(), Some(16));

        Ok(())
    }

    #[test]
    fn separated_struct_runtime_operand_access_reads_and_writes_memory_operands()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut lw = RV32_I_LW {
            imm: riscv_instruction_types::Immediate::<12, true>::new(16)?,
            xs1: riscv_instruction_types::BaseAddressRegister::new(9)?,
            xd: IntegerRegister::new(5)?,
        };

        let registers = lw.register_operands();
        assert_eq!(registers.len(), 2);
        assert_eq!(registers[0].name, "xs1", "unexpected operand ordering");
        assert_eq!(registers[1].name, "xd", "unexpected operand ordering");

        let memory = lw.memory_operands();
        assert_eq!(memory.len(), 1);
        assert_eq!(memory[0].base_register_operand_name, Some("xs1"));
        assert_eq!(memory[0].offset_operand_name, Some("imm"));
        assert_eq!(memory[0].offset_value, Some(16));
        let base = memory[0]
            .base_register
            .as_ref()
            .expect("lw should expose a memory base register");
        assert_eq!(base.usage, RuntimeOperandUsage::MemoryBase);
        assert_eq!(base.role, RuntimeRegisterRole::MemoryBase);
        assert_eq!(base.register.physical_number, 9);

        assert!(lw.set_register_operand(
            "xd",
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number: 7,
                numbering: riscv_instruction_types::RegisterNumbering::Physical,
            },
        )?);
        assert!(lw.set_memory_operand(
            0,
            RuntimeMemoryOperandPatch {
                base_register: Some(RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: 11,
                    numbering: riscv_instruction_types::RegisterNumbering::Physical,
                }),
                offset_value: Some(24),
            },
        )?);

        assert_eq!(lw.xd.get(), 7);
        assert_eq!(lw.xs1.get(), 11);
        assert_eq!(lw.imm.get(), 24);

        Ok(())
    }

    #[test]
    fn separated_enum_runtime_operand_access_avoids_manual_variant_matching()
    -> Result<(), Box<dyn std::error::Error>> {
        let lw = RV32_I_LW {
            imm: riscv_instruction_types::Immediate::<12, true>::new(8)?,
            xs1: riscv_instruction_types::BaseAddressRegister::new(10)?,
            xd: IntegerRegister::new(6)?,
        };
        let mut instruction = RiscvInstruction::RV32(RV32Instruction::I(RV32IInstructions::LW(lw)));

        let registers = instruction.register_operands();
        assert_eq!(registers.len(), 2);
        assert!(registers.iter().any(|operand| operand.name == "xs1"));
        assert!(registers.iter().any(|operand| operand.name == "xd"));

        assert!(instruction.set_memory_base_register(
            0,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number: 12,
                numbering: riscv_instruction_types::RegisterNumbering::Physical,
            },
        )?);
        assert!(instruction.set_memory_offset_value(0, 20)?);
        assert!(instruction.set_register_operand(
            "xd",
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number: 13,
                numbering: riscv_instruction_types::RegisterNumbering::Physical,
            },
        )?);

        let rewritten = instruction.encode_asm();
        assert_eq!(rewritten, "lw x13, 20(x12)");

        Ok(())
    }

    #[test]
    fn pseudo_instruction_runtime_operand_access_supports_uniform_register_rewrite()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut pseudo = PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(8)?,
            immediate: XLenImmediate::X64(32),
            purpose: riscv_instruction_types::LoadImmediatePurpose::Generic,
        };

        let registers = pseudo.register_operands();
        assert_eq!(registers.len(), 1);
        assert_eq!(registers[0].name, "rd");
        assert_eq!(registers[0].register.physical_number, 8);

        assert!(pseudo.set_register_operand(
            "rd",
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number: 9,
                numbering: riscv_instruction_types::RegisterNumbering::Physical,
            },
        )?);
        assert_eq!(pseudo.encode_asm(), "li x9, 32");

        Ok(())
    }

    #[test]
    fn separated_instruction_from_str_roundtrips_canonical_asm() {
        for asm in [
            "add x1, x2, x3",
            "lw x1, 16(x2)",
            "c.lui x1, 0xfffff",
            "cm.push {ra, s0-s1}, -32",
            "vadd.vi v1, v2, 7, v0.t",
            "ssamoswap.d.aqrl x1, x2, 0(x3)",
        ] {
            assert_instruction_roundtrip_with_context::<RiscvInstruction>(
                asm,
                IsaDecodeContext::RV64,
            );
        }
    }

    #[test]
    fn separated_instruction_sequence_from_str_roundtrips() {
        for asm in [
            "add x1, x2, x3",
            "li x8, 16\nlw x1, 0(x8)",
            "li x8, 16\nfadd.s f1, f2, f3, dyn\nfrflags x9",
            "lla x1, .Lriscv_jalr_deadbeef\njalr x0, 0(x1)\n.Lriscv_jalr_deadbeef:",
        ] {
            assert_instruction_roundtrip_with_context::<InstructionSequence<RiscvInstruction>>(
                asm,
                IsaDecodeContext::RV64,
            );
        }
    }

    fn directed_integer_source_bits(
        sequence: &InstructionSequence<RiscvInstruction>,
        operand_name: &str,
    ) -> (u8, u64) {
        let register = sequence
            .instruction
            .register_operands()
            .into_iter()
            .find(|operand| operand.name == operand_name)
            .unwrap_or_else(|| panic!("missing directed integer operand {operand_name}"))
            .register
            .physical_number;
        if register == 0 {
            return (0, 0);
        }
        let bits = sequence
            .pre_instructions
            .iter()
            .rev()
            .find_map(|instruction| match instruction {
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                    rd,
                    immediate,
                    purpose: LoadImmediatePurpose::Generic,
                }) if rd.get() == register => Some(match immediate {
                    XLenImmediate::X32(value) => u64::from(*value as u32),
                    XLenImmediate::X64(value) => *value as u64,
                }),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!("missing directed integer setup for {operand_name}=x{register}")
            });
        (register, bits)
    }

    #[test]
    fn division_and_shift_catalog_records_expose_exact_operation_and_width_hints() {
        for (context, mnemonic, expected) in [
            (
                IsaDecodeContext::RV32,
                "div",
                IntegerDivisionOperation::Signed,
            ),
            (
                IsaDecodeContext::RV32,
                "rem",
                IntegerDivisionOperation::Signed,
            ),
            (
                IsaDecodeContext::RV32,
                "divu",
                IntegerDivisionOperation::Unsigned,
            ),
            (
                IsaDecodeContext::RV32,
                "remu",
                IntegerDivisionOperation::Unsigned,
            ),
            (
                IsaDecodeContext::RV64,
                "div",
                IntegerDivisionOperation::Signed,
            ),
            (
                IsaDecodeContext::RV64,
                "rem",
                IntegerDivisionOperation::Signed,
            ),
            (
                IsaDecodeContext::RV64,
                "divu",
                IntegerDivisionOperation::Unsigned,
            ),
            (
                IsaDecodeContext::RV64,
                "remu",
                IntegerDivisionOperation::Unsigned,
            ),
            (
                IsaDecodeContext::RV64,
                "divw",
                IntegerDivisionOperation::SignedWord,
            ),
            (
                IsaDecodeContext::RV64,
                "remw",
                IntegerDivisionOperation::SignedWord,
            ),
            (
                IsaDecodeContext::RV64,
                "divuw",
                IntegerDivisionOperation::UnsignedWord,
            ),
            (
                IsaDecodeContext::RV64,
                "remuw",
                IntegerDivisionOperation::UnsignedWord,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_integer_division_operation(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
        }

        for (context, mnemonic, expected) in [
            (
                IsaDecodeContext::RV32,
                "sll",
                IntegerShiftOperation::LogicalLeft,
            ),
            (
                IsaDecodeContext::RV32,
                "srl",
                IntegerShiftOperation::LogicalRight,
            ),
            (
                IsaDecodeContext::RV32,
                "sra",
                IntegerShiftOperation::ArithmeticRight,
            ),
            (
                IsaDecodeContext::RV32,
                "rol",
                IntegerShiftOperation::RotateLeft,
            ),
            (
                IsaDecodeContext::RV32,
                "ror",
                IntegerShiftOperation::RotateRight,
            ),
            (
                IsaDecodeContext::RV64,
                "sllw",
                IntegerShiftOperation::LogicalLeftWord,
            ),
            (
                IsaDecodeContext::RV64,
                "srlw",
                IntegerShiftOperation::LogicalRightWord,
            ),
            (
                IsaDecodeContext::RV64,
                "sraw",
                IntegerShiftOperation::ArithmeticRightWord,
            ),
            (
                IsaDecodeContext::RV64,
                "rolw",
                IntegerShiftOperation::RotateLeftWord,
            ),
            (
                IsaDecodeContext::RV64,
                "rorw",
                IntegerShiftOperation::RotateRightWord,
            ),
            (
                IsaDecodeContext::RV32,
                "bclr",
                IntegerShiftOperation::BitClear,
            ),
            (
                IsaDecodeContext::RV32,
                "bext",
                IntegerShiftOperation::BitExtract,
            ),
            (
                IsaDecodeContext::RV32,
                "binv",
                IntegerShiftOperation::BitInvert,
            ),
            (
                IsaDecodeContext::RV32,
                "bset",
                IntegerShiftOperation::BitSet,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_integer_shift_operation(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
        }
    }

    #[test]
    fn every_shift_amount_catalog_record_exposes_exact_operation_and_mutable_amount() {
        let rv32 = [
            ("rori x13, x14, 1", IntegerShamtOperation::RotateRight),
            ("c.slli x9, 1", IntegerShamtOperation::CompressedLogicalLeft),
            (
                "c.srli x9, 1",
                IntegerShamtOperation::CompressedLogicalRight,
            ),
            (
                "c.srai x9, 1",
                IntegerShamtOperation::CompressedArithmeticRight,
            ),
            ("slli x13, x14, 1", IntegerShamtOperation::LogicalLeft),
            ("srli x13, x14, 1", IntegerShamtOperation::LogicalRight),
            ("srai x13, x14, 1", IntegerShamtOperation::ArithmeticRight),
            ("bclri x13, x14, 1", IntegerShamtOperation::BitClear),
            ("bexti x13, x14, 1", IntegerShamtOperation::BitExtract),
            ("binvi x13, x14, 1", IntegerShamtOperation::BitInvert),
            ("bseti x13, x14, 1", IntegerShamtOperation::BitSet),
        ];
        let rv64_only = [
            ("roriw x13, x14, 1", IntegerShamtOperation::RotateRightWord),
            ("slliw x13, x14, 1", IntegerShamtOperation::LogicalLeftWord),
            ("srliw x13, x14, 1", IntegerShamtOperation::LogicalRightWord),
            (
                "sraiw x13, x14, 1",
                IntegerShamtOperation::ArithmeticRightWord,
            ),
            (
                "slli.uw x13, x14, 1",
                IntegerShamtOperation::ShiftLeftUnsignedWord,
            ),
        ];

        for (context, cases) in [
            (IsaDecodeContext::RV32, rv32.as_slice()),
            (IsaDecodeContext::RV64, rv32.as_slice()),
            (IsaDecodeContext::RV64, rv64_only.as_slice()),
        ] {
            for &(asm, expected) in cases {
                let mut instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                assert_eq!(
                    instruction.sequence_integer_shamt_setup(),
                    Some(riscv_instruction_types::IntegerShamtSequenceSetup {
                        operation: expected,
                        amount: 1,
                    }),
                    "{context:?} {asm}"
                );
                assert!(
                    instruction
                        .sequence_set_integer_shamt(if context == IsaDecodeContext::RV32 {
                            31
                        } else if matches!(
                            expected,
                            IntegerShamtOperation::RotateRightWord
                                | IntegerShamtOperation::LogicalLeftWord
                                | IntegerShamtOperation::LogicalRightWord
                                | IntegerShamtOperation::ArithmeticRightWord
                        ) {
                            31
                        } else {
                            63
                        })
                        .expect("catalog shamt must be mutable")
                );
            }
        }
    }

    #[test]
    fn add_sub_and_comparison_catalog_records_expose_exact_operation_hints() {
        for (context, mnemonic, expected) in [
            (IsaDecodeContext::RV32, "add", IntegerAddSubOperation::Add),
            (
                IsaDecodeContext::RV32,
                "sub",
                IntegerAddSubOperation::Subtract,
            ),
            (IsaDecodeContext::RV64, "add", IntegerAddSubOperation::Add),
            (
                IsaDecodeContext::RV64,
                "sub",
                IntegerAddSubOperation::Subtract,
            ),
            (
                IsaDecodeContext::RV64,
                "addw",
                IntegerAddSubOperation::AddWord,
            ),
            (
                IsaDecodeContext::RV64,
                "subw",
                IntegerAddSubOperation::SubtractWord,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_integer_add_sub_operation(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
        }

        for (context, mnemonic, expected) in [
            (
                IsaDecodeContext::RV32,
                "slt",
                IntegerComparisonOperation::Signed,
            ),
            (
                IsaDecodeContext::RV32,
                "sltu",
                IntegerComparisonOperation::Unsigned,
            ),
            (
                IsaDecodeContext::RV64,
                "slt",
                IntegerComparisonOperation::Signed,
            ),
            (
                IsaDecodeContext::RV64,
                "sltu",
                IntegerComparisonOperation::Unsigned,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_integer_comparison_operation(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
        }

        for (context, mnemonic, expected) in [
            (IsaDecodeContext::RV32, "mul", IntegerMultiplyOperation::Low),
            (
                IsaDecodeContext::RV32,
                "mulh",
                IntegerMultiplyOperation::SignedHigh,
            ),
            (
                IsaDecodeContext::RV32,
                "mulhsu",
                IntegerMultiplyOperation::SignedUnsignedHigh,
            ),
            (
                IsaDecodeContext::RV32,
                "mulhu",
                IntegerMultiplyOperation::UnsignedHigh,
            ),
            (
                IsaDecodeContext::RV64,
                "mulw",
                IntegerMultiplyOperation::LowWord,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_integer_multiply_operation(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
        }
    }

    #[test]
    fn scalar_dependency_catalog_allowlist_exposes_only_reviewed_plain_operations() {
        for (context, mnemonic, expected) in [
            (
                IsaDecodeContext::RV32,
                "add",
                ScalarIntegerDependencyClass::Arithmetic,
            ),
            (
                IsaDecodeContext::RV32,
                "sub",
                ScalarIntegerDependencyClass::Arithmetic,
            ),
            (
                IsaDecodeContext::RV64,
                "addw",
                ScalarIntegerDependencyClass::Arithmetic,
            ),
            (
                IsaDecodeContext::RV64,
                "subw",
                ScalarIntegerDependencyClass::Arithmetic,
            ),
            (
                IsaDecodeContext::RV32,
                "slt",
                ScalarIntegerDependencyClass::Comparison,
            ),
            (
                IsaDecodeContext::RV32,
                "sltu",
                ScalarIntegerDependencyClass::Comparison,
            ),
            (
                IsaDecodeContext::RV32,
                "mul",
                ScalarIntegerDependencyClass::Multiplication,
            ),
            (
                IsaDecodeContext::RV32,
                "mulh",
                ScalarIntegerDependencyClass::Multiplication,
            ),
            (
                IsaDecodeContext::RV32,
                "mulhsu",
                ScalarIntegerDependencyClass::Multiplication,
            ),
            (
                IsaDecodeContext::RV32,
                "mulhu",
                ScalarIntegerDependencyClass::Multiplication,
            ),
            (
                IsaDecodeContext::RV64,
                "mulw",
                ScalarIntegerDependencyClass::Multiplication,
            ),
            (
                IsaDecodeContext::RV32,
                "and",
                ScalarIntegerDependencyClass::Logical,
            ),
            (
                IsaDecodeContext::RV32,
                "or",
                ScalarIntegerDependencyClass::Logical,
            ),
            (
                IsaDecodeContext::RV32,
                "xor",
                ScalarIntegerDependencyClass::Logical,
            ),
            (
                IsaDecodeContext::RV32,
                "sll",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV32,
                "srl",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV32,
                "sra",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV64,
                "sllw",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV64,
                "srlw",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV64,
                "sraw",
                ScalarIntegerDependencyClass::Shift,
            ),
            (
                IsaDecodeContext::RV64,
                "add.uw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "sh1add",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV64,
                "sh1add.uw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "sh2add",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV64,
                "sh2add.uw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "sh3add",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV64,
                "sh3add.uw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "andn",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "orn",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "xnor",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "max",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "maxu",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "min",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "minu",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "rol",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV64,
                "rolw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "ror",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV64,
                "rorw",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "clmul",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "clmulh",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "clmulr",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "bclr",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "bext",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "binv",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "bset",
                ScalarIntegerDependencyClass::BitManipulation,
            ),
            (
                IsaDecodeContext::RV32,
                "czero.eqz",
                ScalarIntegerDependencyClass::Conditional,
            ),
            (
                IsaDecodeContext::RV32,
                "czero.nez",
                ScalarIntegerDependencyClass::Conditional,
            ),
        ] {
            let asm = format!("{mnemonic} x13, x14, x15");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_scalar_integer_dependency_class(),
                Some(expected),
                "{context:?} {mnemonic}"
            );
            assert!(instruction.memory_operands().is_empty());
            let operands = instruction.register_operands();
            assert_eq!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
                    .count(),
                1,
                "{context:?} {mnemonic}"
            );
            assert!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                    .count()
                    >= 2,
                "{context:?} {mnemonic}"
            );
        }

        for (context, mnemonic) in [
            (IsaDecodeContext::RV32, "clz"),
            (IsaDecodeContext::RV64, "clzw"),
            (IsaDecodeContext::RV32, "ctz"),
            (IsaDecodeContext::RV64, "ctzw"),
            (IsaDecodeContext::RV32, "cpop"),
            (IsaDecodeContext::RV64, "cpopw"),
            (IsaDecodeContext::RV32, "orc.b"),
            (IsaDecodeContext::RV32, "rev8"),
            (IsaDecodeContext::RV32, "sext.b"),
            (IsaDecodeContext::RV32, "sext.h"),
            (IsaDecodeContext::RV32, "zext.h"),
            (IsaDecodeContext::RV32, "brev8"),
            (IsaDecodeContext::RV32, "zip"),
            (IsaDecodeContext::RV32, "unzip"),
        ] {
            let asm = format!("{mnemonic} x13, x14");
            let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_scalar_integer_dependency_class(),
                Some(ScalarIntegerDependencyClass::BitManipulation),
                "{context:?} {mnemonic}"
            );
            assert!(instruction.memory_operands().is_empty());
            let operands = instruction.register_operands();
            assert_eq!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
                    .count(),
                1,
                "{context:?} {mnemonic}"
            );
            assert_eq!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                    .count(),
                1,
                "{context:?} {mnemonic}"
            );
        }

        for (context, asm, source_count) in [
            (IsaDecodeContext::RV32, "pack x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "packh x13, x14, x15", 2),
            (IsaDecodeContext::RV64, "packw x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "xperm4 x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "xperm8 x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "sha256sig0 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha256sig1 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha256sum0 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha256sum1 x13, x14", 1),
            (IsaDecodeContext::RV64, "sha512sig0 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha512sig0h x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "sha512sig0l x13, x14, x15", 2),
            (IsaDecodeContext::RV64, "sha512sig1 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha512sig1h x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "sha512sig1l x13, x14, x15", 2),
            (IsaDecodeContext::RV64, "sha512sum0 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha512sum0r x13, x14, x15", 2),
            (IsaDecodeContext::RV64, "sha512sum1 x13, x14", 1),
            (IsaDecodeContext::RV32, "sha512sum1r x13, x14, x15", 2),
            (IsaDecodeContext::RV32, "sm3p0 x13, x14", 1),
            (IsaDecodeContext::RV32, "sm3p1 x13, x14", 1),
        ] {
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_scalar_integer_dependency_class(),
                Some(ScalarIntegerDependencyClass::Cryptography),
                "{context:?} {asm}"
            );
            assert!(instruction.memory_operands().is_empty());
            let operands = instruction.register_operands();
            assert_eq!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
                    .count(),
                1,
                "{context:?} {asm}"
            );
            assert_eq!(
                operands
                    .iter()
                    .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
                    .count(),
                source_count,
                "{context:?} {asm}"
            );
        }

        for (context, asm) in [
            (IsaDecodeContext::RV64, "addi x13, x14, 1"),
            (IsaDecodeContext::RV64, "div x13, x14, x15"),
            (IsaDecodeContext::RV64, "lw x13, 0(x14)"),
            (IsaDecodeContext::RV64, "beq x13, x14, . + 8"),
            (IsaDecodeContext::RV64, "csrrw x13, mstatus, x14"),
        ] {
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            assert_eq!(
                instruction.sequence_scalar_integer_dependency_class(),
                None,
                "non-allowlisted instruction unexpectedly became dependency-safe: {asm}"
            );
        }
    }

    fn add_sub_operation_is_add(operation: IntegerAddSubOperation) -> bool {
        matches!(
            operation,
            IntegerAddSubOperation::Add | IntegerAddSubOperation::AddWord
        )
    }

    fn add_sub_operation_is_word(operation: IntegerAddSubOperation) -> bool {
        matches!(
            operation,
            IntegerAddSubOperation::AddWord | IntegerAddSubOperation::SubtractWord
        )
    }

    #[test]
    fn add_sub_scenarios_construct_exact_carry_borrow_and_overflow_boundaries() {
        let common = vec![
            IntegerAddSubScenario::ZeroIdentity,
            IntegerAddSubScenario::EqualNonzero,
            IntegerAddSubScenario::NoCarryOrBorrow,
            IntegerAddSubScenario::SignBitTransition,
            IntegerAddSubScenario::CancellationToZero,
            IntegerAddSubScenario::SignedPositiveOverflow,
            IntegerAddSubScenario::SignedNegativeOverflow,
            IntegerAddSubScenario::AlternatingBits,
        ];
        let mut add_scenarios = common.clone();
        add_scenarios.push(IntegerAddSubScenario::UnsignedCarryOut);
        add_scenarios.push(IntegerAddSubScenario::LongCarryPropagation);
        let mut subtract_scenarios = common;
        subtract_scenarios.push(IntegerAddSubScenario::UnsignedBorrow);
        subtract_scenarios.push(IntegerAddSubScenario::LongBorrowPropagation);
        let mut add_word_scenarios = add_scenarios.clone();
        add_word_scenarios.push(IntegerAddSubScenario::WordHighBitsNoise);
        let mut subtract_word_scenarios = subtract_scenarios.clone();
        subtract_word_scenarios.push(IntegerAddSubScenario::WordHighBitsNoise);

        let cases = vec![
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                "add",
                IntegerAddSubOperation::Add,
                add_scenarios.clone(),
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                "sub",
                IntegerAddSubOperation::Subtract,
                subtract_scenarios.clone(),
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "add",
                IntegerAddSubOperation::Add,
                add_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "sub",
                IntegerAddSubOperation::Subtract,
                subtract_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "addw",
                IntegerAddSubOperation::AddWord,
                add_word_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                "subw",
                IntegerAddSubOperation::SubtractWord,
                subtract_word_scenarios,
            ),
        ];

        let mut rng = StdRng::seed_from_u64(0x4144_4453_5542_4342);
        let mut generated = 0usize;
        for (context, profile, mnemonic, operation, scenarios) in cases {
            for scenario in scenarios {
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.scalar_integer_execution_config.add_sub_scenarios = vec![scenario];
                config.register_operand_config.integer_register_number_range = (8, 12);
                let asm = format!("{mnemonic} x13, x14, x15");
                let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                    .unwrap_or_else(|error| {
                        panic!("build {context:?} {mnemonic} {scenario:?}: {error}")
                    });
                assert_eq!(
                    sequence.instruction.sequence_integer_add_sub_operation(),
                    Some(operation)
                );
                let (xs1_register, xs1) = directed_integer_source_bits(&sequence, "xs1");
                let (xs2_register, xs2) = directed_integer_source_bits(&sequence, "xs2");
                let width = if add_sub_operation_is_word(operation) {
                    32
                } else {
                    profile.xlen_bits()
                };
                let mask = if width == 64 {
                    u64::MAX
                } else {
                    u64::from(u32::MAX)
                };
                let sign_bit = 1u64 << (width - 1);
                let signed_max = sign_bit - 1;
                let low_xs1 = xs1 & mask;
                let low_xs2 = xs2 & mask;
                let result = if add_sub_operation_is_add(operation) {
                    low_xs1.wrapping_add(low_xs2) & mask
                } else {
                    low_xs1.wrapping_sub(low_xs2) & mask
                };
                match scenario {
                    IntegerAddSubScenario::ZeroIdentity => {
                        assert_eq!(low_xs2, 0);
                        assert_ne!(low_xs1, 0);
                        assert_eq!(result, low_xs1);
                    }
                    IntegerAddSubScenario::EqualNonzero => {
                        assert_eq!((low_xs1, low_xs2), (3, 3));
                        assert_eq!(xs1_register, xs2_register);
                    }
                    IntegerAddSubScenario::UnsignedCarryOut => {
                        assert_eq!((low_xs1, low_xs2, result), (mask, 1, 0));
                    }
                    IntegerAddSubScenario::UnsignedBorrow => {
                        assert_eq!((low_xs1, low_xs2, result), (0, 1, mask));
                    }
                    IntegerAddSubScenario::NoCarryOrBorrow => {
                        if add_sub_operation_is_add(operation) {
                            assert_eq!((low_xs1, low_xs2, result), (mask - 1, 1, mask));
                        } else {
                            assert_eq!((low_xs1, low_xs2, result), (mask, 1, mask - 1));
                        }
                    }
                    IntegerAddSubScenario::LongCarryPropagation => {
                        let first_clear = 1u64 << if width == 64 { 48 } else { 24 };
                        assert_eq!(
                            (low_xs1, low_xs2, result),
                            (first_clear - 1, 1, first_clear)
                        );
                    }
                    IntegerAddSubScenario::LongBorrowPropagation => {
                        let first_clear = 1u64 << if width == 64 { 48 } else { 24 };
                        assert_eq!(
                            (low_xs1, low_xs2, result),
                            (first_clear, 1, first_clear - 1)
                        );
                    }
                    IntegerAddSubScenario::SignBitTransition => {
                        if add_sub_operation_is_add(operation) {
                            assert_eq!((low_xs1, low_xs2, result), (sign_bit, signed_max, mask));
                        } else {
                            assert_eq!((low_xs1, low_xs2, result), (signed_max, sign_bit, mask));
                        }
                    }
                    IntegerAddSubScenario::CancellationToZero => {
                        assert_eq!(result, 0);
                        if add_sub_operation_is_add(operation) {
                            assert_eq!(low_xs1, 0x1234);
                            assert_eq!(low_xs2, mask.wrapping_add(1).wrapping_sub(0x1234));
                            assert_ne!(xs1_register, xs2_register);
                        } else {
                            assert_eq!((low_xs1, low_xs2), (0x1234, 0x1234));
                            assert_eq!(xs1_register, xs2_register);
                        }
                    }
                    IntegerAddSubScenario::SignedPositiveOverflow => {
                        assert_eq!(low_xs1, signed_max);
                        assert_eq!(result, sign_bit);
                    }
                    IntegerAddSubScenario::SignedNegativeOverflow => {
                        assert_eq!(low_xs1, sign_bit);
                        assert_eq!(result, signed_max);
                    }
                    IntegerAddSubScenario::AlternatingBits => {
                        assert_eq!(low_xs1, 0xaaaa_aaaa_aaaa_aaaau64 & mask);
                        assert_eq!(low_xs2, 0x5555_5555_5555_5555u64 & mask);
                    }
                    IntegerAddSubScenario::WordHighBitsNoise => {
                        assert_eq!(xs2, 0x5555_5555_0000_0001);
                        if add_sub_operation_is_add(operation) {
                            assert_eq!(xs1, 0xaaaa_aaaa_ffff_ffff);
                            assert_eq!(result, 0);
                        } else {
                            assert_eq!(xs1, 0xaaaa_aaaa_0000_0000);
                            assert_eq!(result, mask);
                        }
                    }
                }
                if scenario != IntegerAddSubScenario::EqualNonzero
                    && !(scenario == IntegerAddSubScenario::CancellationToZero
                        && !add_sub_operation_is_add(operation))
                {
                    assert_ne!(xs1_register, xs2_register);
                }
                assert_sequence_roundtrip_with_context(&sequence, context);
                generated += 1;
            }
        }
        assert_eq!(generated, 62);
    }

    fn signed_value(bits: u64, width: u8) -> i128 {
        if width == 32 {
            i128::from(bits as u32 as i32)
        } else {
            i128::from(bits as i64)
        }
    }

    #[test]
    fn comparison_scenarios_cross_signed_unsigned_high_bit_boundaries() {
        let scenarios = [
            IntegerComparisonScenario::EqualNonzero,
            IntegerComparisonScenario::LowAscending,
            IntegerComparisonScenario::LowDescending,
            IntegerComparisonScenario::SignBitVsZero,
            IntegerComparisonScenario::ZeroVsSignBit,
            IntegerComparisonScenario::SignedMaxVsSignedMin,
            IntegerComparisonScenario::SignedMinVsSignedMax,
            IntegerComparisonScenario::AlternatingBits,
        ];
        let mut rng = StdRng::seed_from_u64(0x534c_5455_424f_554e);
        let mut generated = 0usize;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (mnemonic, operation) in [
                ("slt", IntegerComparisonOperation::Signed),
                ("sltu", IntegerComparisonOperation::Unsigned),
            ] {
                for &scenario in &scenarios {
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.scalar_integer_execution_config.comparison_scenarios = vec![scenario];
                    config.register_operand_config.integer_register_number_range = (8, 12);
                    let asm = format!("{mnemonic} x13, x14, x15");
                    let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                    let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!("build {context:?} {mnemonic} {scenario:?}: {error}")
                        });
                    assert_eq!(
                        sequence.instruction.sequence_integer_comparison_operation(),
                        Some(operation)
                    );
                    let (xs1_register, xs1) = directed_integer_source_bits(&sequence, "xs1");
                    let (xs2_register, xs2) = directed_integer_source_bits(&sequence, "xs2");
                    let width = profile.xlen_bits();
                    let mask = if width == 64 {
                        u64::MAX
                    } else {
                        u64::from(u32::MAX)
                    };
                    let lhs = xs1 & mask;
                    let rhs = xs2 & mask;
                    let actual = match operation {
                        IntegerComparisonOperation::Signed => {
                            signed_value(lhs, width) < signed_value(rhs, width)
                        }
                        IntegerComparisonOperation::Unsigned => lhs < rhs,
                    };
                    let expected = match scenario {
                        IntegerComparisonScenario::EqualNonzero => false,
                        IntegerComparisonScenario::LowAscending => true,
                        IntegerComparisonScenario::LowDescending => false,
                        IntegerComparisonScenario::SignBitVsZero
                        | IntegerComparisonScenario::SignedMinVsSignedMax
                        | IntegerComparisonScenario::AlternatingBits => {
                            operation == IntegerComparisonOperation::Signed
                        }
                        IntegerComparisonScenario::ZeroVsSignBit
                        | IntegerComparisonScenario::SignedMaxVsSignedMin => {
                            operation == IntegerComparisonOperation::Unsigned
                        }
                    };
                    assert_eq!(actual, expected, "{context:?} {mnemonic} {scenario:?}");
                    if scenario == IntegerComparisonScenario::EqualNonzero {
                        assert_eq!((lhs, rhs), (3, 3));
                        assert_eq!(xs1_register, xs2_register);
                    } else {
                        assert_ne!(xs1_register, xs2_register);
                    }
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    generated += 1;
                }
            }
        }
        assert_eq!(generated, 32);
    }

    fn multiply_result_bits(
        lhs: u64,
        rhs: u64,
        width: u8,
        operation: IntegerMultiplyOperation,
    ) -> u64 {
        let mask = if width == 64 {
            u128::from(u64::MAX)
        } else {
            u128::from(u32::MAX)
        };
        let lhs = u128::from(lhs) & mask;
        let rhs = u128::from(rhs) & mask;
        let product_bits = match operation {
            IntegerMultiplyOperation::Low | IntegerMultiplyOperation::LowWord => {
                lhs.wrapping_mul(rhs)
            }
            IntegerMultiplyOperation::SignedHigh => {
                (signed_value(lhs as u64, width) * signed_value(rhs as u64, width)) as u128
            }
            IntegerMultiplyOperation::SignedUnsignedHigh => {
                (signed_value(lhs as u64, width) * rhs as i128) as u128
            }
            IntegerMultiplyOperation::UnsignedHigh => lhs * rhs,
        };
        let selected = match operation {
            IntegerMultiplyOperation::Low | IntegerMultiplyOperation::LowWord => {
                product_bits & mask
            }
            IntegerMultiplyOperation::SignedHigh
            | IntegerMultiplyOperation::SignedUnsignedHigh
            | IntegerMultiplyOperation::UnsignedHigh => (product_bits >> width) & mask,
        };
        selected as u64
    }

    #[test]
    fn multiply_scenarios_construct_exact_low_and_high_half_cross_terms() {
        let common = vec![
            IntegerMultiplyScenario::ZeroProduct,
            IntegerMultiplyScenario::OneIdentity,
            IntegerMultiplyScenario::EqualNonzero,
            IntegerMultiplyScenario::PowerOfTwoCrossTerm,
            IntegerMultiplyScenario::AlternatingBits,
        ];
        let mut signed_high = common.clone();
        signed_high.extend([
            IntegerMultiplyScenario::SignedMinTimesNegativeOne,
            IntegerMultiplyScenario::SignedMinSquared,
        ]);
        let mut signed_unsigned_high = common.clone();
        signed_unsigned_high.push(IntegerMultiplyScenario::SignedNegativeTimesUnsignedMax);
        let mut unsigned_high = common.clone();
        unsigned_high.push(IntegerMultiplyScenario::UnsignedMaxSquared);
        let mut low_word = common.clone();
        low_word.push(IntegerMultiplyScenario::WordHighBitsNoise);
        let cases = [
            ("mul", IntegerMultiplyOperation::Low, common),
            ("mulh", IntegerMultiplyOperation::SignedHigh, signed_high),
            (
                "mulhsu",
                IntegerMultiplyOperation::SignedUnsignedHigh,
                signed_unsigned_high,
            ),
            (
                "mulhu",
                IntegerMultiplyOperation::UnsignedHigh,
                unsigned_high,
            ),
        ];

        let mut rng = StdRng::seed_from_u64(0x4d55_4c48_414c_5645);
        let mut generated = 0usize;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (mnemonic, operation, scenarios) in &cases {
                for &scenario in scenarios {
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.scalar_integer_execution_config.multiply_scenarios = vec![scenario];
                    config.register_operand_config.integer_register_number_range = (8, 12);
                    let asm = format!("{mnemonic} x13, x14, x15");
                    let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                    let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!("build {context:?} {mnemonic} {scenario:?}: {error}")
                        });
                    assert_eq!(
                        sequence.instruction.sequence_integer_multiply_operation(),
                        Some(*operation)
                    );
                    let (xs1_register, xs1) = directed_integer_source_bits(&sequence, "xs1");
                    let (xs2_register, xs2) = directed_integer_source_bits(&sequence, "xs2");
                    let width = profile.xlen_bits();
                    let mask = if width == 64 {
                        u64::MAX
                    } else {
                        u64::from(u32::MAX)
                    };
                    let sign_bit = 1u64 << (width - 1);
                    let low_xs1 = xs1 & mask;
                    let low_xs2 = xs2 & mask;
                    let result = multiply_result_bits(low_xs1, low_xs2, width, *operation);
                    match scenario {
                        IntegerMultiplyScenario::ZeroProduct => {
                            assert_eq!(low_xs1, 0);
                            assert_eq!(result, 0);
                        }
                        IntegerMultiplyScenario::OneIdentity => assert_eq!(low_xs1, 1),
                        IntegerMultiplyScenario::EqualNonzero => {
                            assert_eq!((low_xs1, low_xs2), (3, 3));
                            assert_eq!(xs1_register, xs2_register);
                        }
                        IntegerMultiplyScenario::PowerOfTwoCrossTerm => {
                            assert_eq!((low_xs1, low_xs2), (sign_bit, 2));
                            let expected = match operation {
                                IntegerMultiplyOperation::Low => 0,
                                IntegerMultiplyOperation::SignedHigh
                                | IntegerMultiplyOperation::SignedUnsignedHigh => mask,
                                IntegerMultiplyOperation::UnsignedHigh => 1,
                                IntegerMultiplyOperation::LowWord => unreachable!(),
                            };
                            assert_eq!(result, expected);
                        }
                        IntegerMultiplyScenario::SignedMinTimesNegativeOne => {
                            assert_eq!((low_xs1, low_xs2, result), (sign_bit, mask, 0));
                        }
                        IntegerMultiplyScenario::SignedMinSquared => {
                            assert_eq!((low_xs1, low_xs2), (sign_bit, sign_bit));
                            assert_eq!(result, 1u64 << (width - 2));
                        }
                        IntegerMultiplyScenario::SignedNegativeTimesUnsignedMax => {
                            assert_eq!((low_xs1, low_xs2, result), (mask, mask, mask));
                        }
                        IntegerMultiplyScenario::UnsignedMaxSquared => {
                            assert_eq!((low_xs1, low_xs2, result), (mask, mask, mask - 1));
                        }
                        IntegerMultiplyScenario::AlternatingBits => {
                            assert_eq!(low_xs1, 0xaaaa_aaaa_aaaa_aaaau64 & mask);
                            assert_eq!(low_xs2, 0x5555_5555_5555_5555u64 & mask);
                        }
                        IntegerMultiplyScenario::WordHighBitsNoise => unreachable!(),
                    }
                    if scenario != IntegerMultiplyScenario::EqualNonzero {
                        assert_ne!(xs1_register, xs2_register);
                    }
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    generated += 1;
                }
            }
        }

        for scenario in low_word {
            let mut config = test_random_config();
            config.isa_profile = IsaProfile::rv64();
            config.scalar_integer_execution_config.multiply_scenarios = vec![scenario];
            config.register_operand_config.integer_register_number_range = (8, 12);
            let instruction = RiscvInstruction::decode_asm_with_context(
                "mulw x13, x14, x15",
                IsaDecodeContext::RV64,
            )
            .expect("decode MULW");
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build MULW {scenario:?}: {error}"));
            let (xs1_register, xs1) = directed_integer_source_bits(&sequence, "xs1");
            let (xs2_register, xs2) = directed_integer_source_bits(&sequence, "xs2");
            if scenario == IntegerMultiplyScenario::WordHighBitsNoise {
                assert_eq!(xs1, 0xaaaa_aaaa_ffff_ffff);
                assert_eq!(xs2, 0x5555_5555_0000_0002);
                assert_eq!(
                    multiply_result_bits(xs1, xs2, 32, IntegerMultiplyOperation::LowWord),
                    u64::from(u32::MAX - 1)
                );
            }
            if scenario == IntegerMultiplyScenario::EqualNonzero {
                assert_eq!(xs1_register, xs2_register);
            } else {
                assert_ne!(xs1_register, xs2_register);
            }
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
            generated += 1;
        }
        assert_eq!(generated, 54);
    }

    fn shift_operation_is_word(operation: IntegerShiftOperation) -> bool {
        matches!(
            operation,
            IntegerShiftOperation::LogicalLeftWord
                | IntegerShiftOperation::LogicalRightWord
                | IntegerShiftOperation::ArithmeticRightWord
                | IntegerShiftOperation::RotateLeftWord
                | IntegerShiftOperation::RotateRightWord
        )
    }

    fn shift_operation_is_register_bit_index(operation: IntegerShiftOperation) -> bool {
        matches!(
            operation,
            IntegerShiftOperation::BitClear
                | IntegerShiftOperation::BitExtract
                | IntegerShiftOperation::BitInvert
                | IntegerShiftOperation::BitSet
        )
    }

    fn shift_result_bits(
        value: u64,
        amount: u64,
        operation: IntegerShiftOperation,
        xlen_width: u8,
    ) -> u64 {
        let width = if shift_operation_is_word(operation) {
            32
        } else {
            xlen_width
        };
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let value = value & mask;
        let amount = (amount & u64::from(width - 1)) as u32;
        let width = u32::from(width);
        match operation {
            IntegerShiftOperation::LogicalLeft | IntegerShiftOperation::LogicalLeftWord => {
                value.wrapping_shl(amount) & mask
            }
            IntegerShiftOperation::LogicalRight | IntegerShiftOperation::LogicalRightWord => {
                value >> amount
            }
            IntegerShiftOperation::ArithmeticRight | IntegerShiftOperation::ArithmeticRightWord => {
                (signed_value(value, width as u8) >> amount) as u64 & mask
            }
            IntegerShiftOperation::RotateLeft | IntegerShiftOperation::RotateLeftWord => {
                if amount == 0 {
                    value
                } else {
                    (value.wrapping_shl(amount) | (value >> (width - amount))) & mask
                }
            }
            IntegerShiftOperation::RotateRight | IntegerShiftOperation::RotateRightWord => {
                if amount == 0 {
                    value
                } else {
                    ((value >> amount) | value.wrapping_shl(width - amount)) & mask
                }
            }
            IntegerShiftOperation::BitClear => value & !(1u64 << amount),
            IntegerShiftOperation::BitExtract => (value >> amount) & 1,
            IntegerShiftOperation::BitInvert => value ^ (1u64 << amount),
            IntegerShiftOperation::BitSet => value | (1u64 << amount),
        }
    }

    #[test]
    fn shift_rotate_and_register_bit_scenarios_cover_masked_amounts_aliases_and_word_noise() {
        let common = vec![
            IntegerShiftScenario::ZeroAmountIdentity,
            IntegerShiftScenario::OneBitBoundary,
            IntegerShiftScenario::MaximumEffectiveAmount,
            IntegerShiftScenario::MaskedWidthAmount,
            IntegerShiftScenario::MaskedWidthPlusOne,
            IntegerShiftScenario::AllOnesAmount,
            IntegerShiftScenario::EqualNonzero,
        ];
        let normal_operations = [
            ("sll", IntegerShiftOperation::LogicalLeft),
            ("srl", IntegerShiftOperation::LogicalRight),
            ("sra", IntegerShiftOperation::ArithmeticRight),
            ("rol", IntegerShiftOperation::RotateLeft),
            ("ror", IntegerShiftOperation::RotateRight),
            ("bclr", IntegerShiftOperation::BitClear),
            ("bext", IntegerShiftOperation::BitExtract),
            ("binv", IntegerShiftOperation::BitInvert),
            ("bset", IntegerShiftOperation::BitSet),
        ];
        let word_operations = [
            ("sllw", IntegerShiftOperation::LogicalLeftWord),
            ("srlw", IntegerShiftOperation::LogicalRightWord),
            ("sraw", IntegerShiftOperation::ArithmeticRightWord),
            ("rolw", IntegerShiftOperation::RotateLeftWord),
            ("rorw", IntegerShiftOperation::RotateRightWord),
        ];
        let mut rng = StdRng::seed_from_u64(0x5348_4946_544d_4153);
        let mut generated = 0usize;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (mnemonic, operation) in normal_operations {
                for &scenario in &common {
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.scalar_integer_execution_config.shift_scenarios = vec![scenario];
                    config.register_operand_config.integer_register_number_range = (8, 12);
                    let asm = format!("{mnemonic} x13, x14, x15");
                    let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                    let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!("build {context:?} {mnemonic} {scenario:?}: {error}")
                        });
                    assert_eq!(
                        sequence.instruction.sequence_integer_shift_operation(),
                        Some(operation)
                    );
                    let (value_register, value) = directed_integer_source_bits(&sequence, "xs1");
                    let (amount_register, amount) = directed_integer_source_bits(&sequence, "xs2");
                    let width = profile.xlen_bits();
                    let mask = if width == 64 {
                        u64::MAX
                    } else {
                        u64::from(u32::MAX)
                    };
                    let result = shift_result_bits(value & mask, amount, operation, width);
                    match scenario {
                        IntegerShiftScenario::ZeroAmountIdentity => {
                            assert_eq!(amount, 0);
                            if !shift_operation_is_register_bit_index(operation) {
                                assert_eq!(result, value & mask);
                            }
                        }
                        IntegerShiftScenario::OneBitBoundary => {
                            assert_eq!(amount, 1);
                            if !shift_operation_is_register_bit_index(operation) {
                                assert_eq!(value & mask, (1u64 << (width - 1)) | 1);
                            }
                        }
                        IntegerShiftScenario::MaximumEffectiveAmount => {
                            assert_eq!(amount, u64::from(width - 1));
                            if !shift_operation_is_register_bit_index(operation) {
                                assert_eq!(value & mask, mask);
                            }
                        }
                        IntegerShiftScenario::MaskedWidthAmount => {
                            assert_eq!(amount, u64::from(width));
                            if !shift_operation_is_register_bit_index(operation) {
                                assert_eq!(result, value & mask);
                            }
                        }
                        IntegerShiftScenario::MaskedWidthPlusOne => {
                            assert_eq!(amount, u64::from(width) + 1);
                            if !shift_operation_is_register_bit_index(operation) {
                                assert_eq!(value & mask, (1u64 << (width - 1)) | 1);
                            }
                        }
                        IntegerShiftScenario::AllOnesAmount => {
                            assert_eq!(amount, mask);
                            assert_eq!(amount & u64::from(width - 1), u64::from(width - 1));
                        }
                        IntegerShiftScenario::EqualNonzero => {
                            assert_eq!((value, amount), (3, 3));
                            assert_eq!(value_register, amount_register);
                        }
                        IntegerShiftScenario::WordHighBitsNoise => unreachable!(),
                    }
                    if shift_operation_is_register_bit_index(operation)
                        && scenario != IntegerShiftScenario::EqualNonzero
                    {
                        let index = amount & u64::from(width - 1);
                        let alternating = 0xaaaa_aaaa_aaaa_aaaau64 & mask;
                        let (expected_source, expected_result) = match operation {
                            IntegerShiftOperation::BitClear => (mask, mask & !(1u64 << index)),
                            IntegerShiftOperation::BitExtract => (1u64 << index, 1),
                            IntegerShiftOperation::BitInvert => {
                                (alternating, alternating ^ (1u64 << index))
                            }
                            IntegerShiftOperation::BitSet => (0, 1u64 << index),
                            _ => unreachable!(),
                        };
                        assert_eq!(value & mask, expected_source);
                        assert_eq!(result, expected_result);
                    } else if shift_operation_is_register_bit_index(operation) {
                        assert_eq!(
                            result,
                            match operation {
                                IntegerShiftOperation::BitClear => 3,
                                IntegerShiftOperation::BitExtract => 0,
                                IntegerShiftOperation::BitInvert
                                | IntegerShiftOperation::BitSet => 11,
                                _ => unreachable!(),
                            }
                        );
                    }
                    if scenario != IntegerShiftScenario::EqualNonzero {
                        assert_ne!(value_register, amount_register);
                    }
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    generated += 1;
                }
            }
        }

        let mut word_scenarios = common;
        word_scenarios.push(IntegerShiftScenario::WordHighBitsNoise);
        for (mnemonic, operation) in word_operations {
            for &scenario in &word_scenarios {
                let mut config = test_random_config();
                config.isa_profile = IsaProfile::rv64();
                config.scalar_integer_execution_config.shift_scenarios = vec![scenario];
                config.register_operand_config.integer_register_number_range = (8, 12);
                let asm = format!("{mnemonic} x13, x14, x15");
                let instruction =
                    RiscvInstruction::decode_asm_with_context(&asm, IsaDecodeContext::RV64)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                    .unwrap_or_else(|error| panic!("build {mnemonic} {scenario:?}: {error}"));
                let (value_register, value) = directed_integer_source_bits(&sequence, "xs1");
                let (amount_register, amount) = directed_integer_source_bits(&sequence, "xs2");
                if scenario == IntegerShiftScenario::WordHighBitsNoise {
                    assert_eq!(value, 0xaaaa_aaaa_8000_0001);
                    assert_eq!(amount, 0x5555_5555_0000_0021);
                    assert_eq!(amount & 31, 1);
                }
                if scenario == IntegerShiftScenario::EqualNonzero {
                    assert_eq!(value_register, amount_register);
                } else {
                    assert_ne!(value_register, amount_register);
                }
                let _ = shift_result_bits(value, amount, operation, 64);
                assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
                generated += 1;
            }
        }
        assert_eq!(generated, 166);
    }

    #[test]
    fn shift_rotate_scenarios_reject_incompatible_unsatisfiable_and_duplicate_requests() {
        let mut rng = StdRng::seed_from_u64(0x5348_4946_5445_5252);
        let instruction =
            RiscvInstruction::decode_asm_with_context("sll x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode SLL");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.shift_scenarios =
            vec![IntegerShiftScenario::WordHighBitsNoise];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("word-only scenario must not fall back for SLL");
        assert!(
            error
                .to_string()
                .contains("contains no scenario compatible")
        );

        let instruction =
            RiscvInstruction::decode_asm_with_context("bext x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode BEXT");
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("word-only scenario must not fall back for BEXT");
        assert!(
            error
                .to_string()
                .contains("contains no scenario compatible")
        );

        let instruction =
            RiscvInstruction::decode_asm_with_context("ror x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode ROR");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.shift_scenarios =
            vec![IntegerShiftScenario::EqualNonzero];
        config.register_operand_config.integer_register_number_range = (0, 0);
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("equal nonzero shift sources cannot use x0");
        assert!(error.to_string().contains("cannot assign xs1=0x3"));

        let instruction =
            RiscvInstruction::decode_asm_with_context("srl x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode SRL");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.shift_scenarios = vec![
            IntegerShiftScenario::MaskedWidthAmount,
            IntegerShiftScenario::MaskedWidthAmount,
        ];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("duplicate shift scenarios must not change sampling weight");
        assert!(
            error
                .to_string()
                .contains("shift_scenarios contains duplicate entry")
        );
    }

    fn shamt_operation_is_compressed(operation: IntegerShamtOperation) -> bool {
        matches!(
            operation,
            IntegerShamtOperation::CompressedLogicalLeft
                | IntegerShamtOperation::CompressedLogicalRight
                | IntegerShamtOperation::CompressedArithmeticRight
        )
    }

    fn shamt_operation_is_word(operation: IntegerShamtOperation) -> bool {
        matches!(
            operation,
            IntegerShamtOperation::RotateRightWord
                | IntegerShamtOperation::LogicalLeftWord
                | IntegerShamtOperation::LogicalRightWord
                | IntegerShamtOperation::ArithmeticRightWord
        )
    }

    fn shamt_operation_supports_word_noise(operation: IntegerShamtOperation) -> bool {
        shamt_operation_is_word(operation)
            || operation == IntegerShamtOperation::ShiftLeftUnsignedWord
    }

    fn shamt_operation_width(operation: IntegerShamtOperation, xlen: u8) -> u8 {
        if shamt_operation_is_word(operation) {
            32
        } else {
            xlen
        }
    }

    fn directed_shamt_amount(
        scenario: IntegerShamtScenario,
        operation: IntegerShamtOperation,
        xlen: u8,
    ) -> u32 {
        let width = u32::from(shamt_operation_width(operation, xlen));
        match scenario {
            IntegerShamtScenario::ZeroAmountIdentity => 0,
            IntegerShamtScenario::OneBitBoundary => 1,
            IntegerShamtScenario::MidpointAmount => width / 2,
            IntegerShamtScenario::MaximumAmount => width - 1,
            IntegerShamtScenario::AlternatingBits => (width / 3).max(1),
            IntegerShamtScenario::WordHighBitsNoise => 1,
        }
    }

    fn directed_shamt_source(
        scenario: IntegerShamtScenario,
        operation: IntegerShamtOperation,
        amount: u32,
        xlen: u8,
    ) -> u64 {
        let width = shamt_operation_width(operation, xlen);
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let alternating = 0xaaaa_aaaa_aaaa_aaaa & mask;
        match operation {
            IntegerShamtOperation::BitClear => mask,
            IntegerShamtOperation::BitExtract => 1u64 << amount,
            IntegerShamtOperation::BitInvert => alternating,
            IntegerShamtOperation::BitSet => 0,
            _ => match scenario {
                IntegerShamtScenario::ZeroAmountIdentity => alternating,
                IntegerShamtScenario::OneBitBoundary => (1u64 << (width - 1)) | 1,
                IntegerShamtScenario::MidpointAmount => 0xf0f0_0f0f_f0f0_0f0f & mask,
                IntegerShamtScenario::MaximumAmount => (1u64 << (width - 1)) | 1,
                IntegerShamtScenario::AlternatingBits => alternating,
                IntegerShamtScenario::WordHighBitsNoise => 0xaaaa_aaaa_8000_0001,
            },
        }
    }

    fn directed_shamt_result(
        source: u64,
        amount: u32,
        operation: IntegerShamtOperation,
        xlen: u8,
    ) -> u64 {
        let width = shamt_operation_width(operation, xlen);
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let value = source & mask;
        let low = match operation {
            IntegerShamtOperation::LogicalLeft
            | IntegerShamtOperation::LogicalLeftWord
            | IntegerShamtOperation::CompressedLogicalLeft => value.wrapping_shl(amount) & mask,
            IntegerShamtOperation::LogicalRight
            | IntegerShamtOperation::LogicalRightWord
            | IntegerShamtOperation::CompressedLogicalRight => value >> amount,
            IntegerShamtOperation::ArithmeticRight if xlen == 32 => {
                ((value as u32 as i32) >> amount) as u32 as u64
            }
            IntegerShamtOperation::ArithmeticRight => ((value as i64) >> amount) as u64,
            IntegerShamtOperation::ArithmeticRightWord => {
                ((value as u32 as i32) >> amount) as u32 as u64
            }
            IntegerShamtOperation::CompressedArithmeticRight if xlen == 32 => {
                ((value as u32 as i32) >> amount) as u32 as u64
            }
            IntegerShamtOperation::CompressedArithmeticRight => ((value as i64) >> amount) as u64,
            IntegerShamtOperation::RotateRight | IntegerShamtOperation::RotateRightWord => {
                if amount == 0 {
                    value
                } else {
                    ((value >> amount) | value.wrapping_shl(u32::from(width) - amount)) & mask
                }
            }
            IntegerShamtOperation::ShiftLeftUnsignedWord => {
                u64::from(source as u32).wrapping_shl(amount)
            }
            IntegerShamtOperation::BitClear => source & !(1u64 << amount),
            IntegerShamtOperation::BitExtract => (source >> amount) & 1,
            IntegerShamtOperation::BitInvert => source ^ (1u64 << amount),
            IntegerShamtOperation::BitSet => source | (1u64 << amount),
        };
        if shamt_operation_is_word(operation) {
            (low as u32 as i32 as i64) as u64
        } else if xlen == 32 {
            u64::from(low as u32)
        } else {
            low
        }
    }

    #[test]
    fn immediate_shamt_scenarios_cover_all_records_values_and_register_relationships() {
        let common_scenarios = vec![
            IntegerShamtScenario::ZeroAmountIdentity,
            IntegerShamtScenario::OneBitBoundary,
            IntegerShamtScenario::MidpointAmount,
            IntegerShamtScenario::MaximumAmount,
            IntegerShamtScenario::AlternatingBits,
        ];
        let rv32_cases = [
            ("rori x13, x14, 1", IntegerShamtOperation::RotateRight),
            ("c.slli x9, 1", IntegerShamtOperation::CompressedLogicalLeft),
            (
                "c.srli x9, 1",
                IntegerShamtOperation::CompressedLogicalRight,
            ),
            (
                "c.srai x9, 1",
                IntegerShamtOperation::CompressedArithmeticRight,
            ),
            ("slli x13, x14, 1", IntegerShamtOperation::LogicalLeft),
            ("srli x13, x14, 1", IntegerShamtOperation::LogicalRight),
            ("srai x13, x14, 1", IntegerShamtOperation::ArithmeticRight),
            ("bclri x13, x14, 1", IntegerShamtOperation::BitClear),
            ("bexti x13, x14, 1", IntegerShamtOperation::BitExtract),
            ("binvi x13, x14, 1", IntegerShamtOperation::BitInvert),
            ("bseti x13, x14, 1", IntegerShamtOperation::BitSet),
        ];
        let rv64_only = [
            ("roriw x13, x14, 1", IntegerShamtOperation::RotateRightWord),
            ("slliw x13, x14, 1", IntegerShamtOperation::LogicalLeftWord),
            ("srliw x13, x14, 1", IntegerShamtOperation::LogicalRightWord),
            (
                "sraiw x13, x14, 1",
                IntegerShamtOperation::ArithmeticRightWord,
            ),
            (
                "slli.uw x13, x14, 1",
                IntegerShamtOperation::ShiftLeftUnsignedWord,
            ),
        ];
        let relationships = [
            IntegerShamtRegisterScenario::DistinctSourceDestination,
            IntegerShamtRegisterScenario::SourceAliasesDestination,
        ];
        let mut rng = StdRng::seed_from_u64(0x5348_414d_544d_4154);
        let mut generated = 0usize;

        for (context, profile, cases) in [
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                rv32_cases.as_slice(),
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                rv32_cases.as_slice(),
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                rv64_only.as_slice(),
            ),
        ] {
            for &(asm, operation) in cases {
                let mut scenarios = common_scenarios.clone();
                if shamt_operation_is_compressed(operation) {
                    scenarios
                        .retain(|scenario| *scenario != IntegerShamtScenario::ZeroAmountIdentity);
                }
                if shamt_operation_supports_word_noise(operation) {
                    scenarios.push(IntegerShamtScenario::WordHighBitsNoise);
                }
                let operation_relationships = if shamt_operation_is_compressed(operation) {
                    &relationships[1..]
                } else {
                    relationships.as_slice()
                };
                for scenario in scenarios {
                    for &relationship in operation_relationships {
                        let mut config = test_random_config();
                        config.isa_profile = profile;
                        config.scalar_integer_execution_config.shamt_scenarios = vec![scenario];
                        config
                            .scalar_integer_execution_config
                            .shamt_register_scenarios = vec![relationship];
                        config.register_operand_config.integer_register_number_range = (8, 19);
                        let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "build {context:?} {asm} {scenario:?} {relationship:?}: {error}"
                                )
                            });
                        let setup = sequence
                            .instruction
                            .sequence_integer_shamt_setup()
                            .expect("shamt operation metadata");
                        let amount =
                            directed_shamt_amount(scenario, operation, profile.xlen_bits());
                        assert_eq!(setup.operation, operation);
                        assert_eq!(setup.amount, amount);
                        let source_operand = if shamt_operation_is_compressed(operation) {
                            "xd"
                        } else {
                            "xs1"
                        };
                        let (source_register, source) =
                            directed_integer_source_bits(&sequence, source_operand);
                        let destination_register = sequence
                            .instruction
                            .register_operands()
                            .into_iter()
                            .find(|operand| operand.name == "xd")
                            .expect("shamt destination operand")
                            .register
                            .physical_number;
                        let expected_source =
                            directed_shamt_source(scenario, operation, amount, profile.xlen_bits());
                        assert_eq!(source, expected_source);
                        match relationship {
                            IntegerShamtRegisterScenario::DistinctSourceDestination => {
                                assert_ne!(source_register, destination_register)
                            }
                            IntegerShamtRegisterScenario::SourceAliasesDestination => {
                                assert_eq!(source_register, destination_register)
                            }
                        }
                        let _ =
                            directed_shamt_result(source, amount, operation, profile.xlen_bits());
                        assert_sequence_roundtrip_with_context(&sequence, context);
                        generated += 1;
                    }
                }
            }
        }
        assert_eq!(generated, 244);
    }

    #[test]
    fn immediate_shamt_scenarios_reject_reserved_incompatible_and_unsatisfiable_domains() {
        let mut rng = StdRng::seed_from_u64(0x5348_414d_5445_5252);
        let build = |asm: &str,
                     scenario: IntegerShamtScenario,
                     relationship: IntegerShamtRegisterScenario,
                     register_range: (u8, u8),
                     rng: &mut StdRng| {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config.scalar_integer_execution_config.shamt_scenarios = vec![scenario];
            config
                .scalar_integer_execution_config
                .shamt_register_scenarios = vec![relationship];
            config.register_operand_config.integer_register_number_range = register_range;
            build_instruction_sequence(instruction, rng, &config)
        };

        for (asm, scenario, relationship, register_range) in [
            (
                "c.slli x9, 1",
                IntegerShamtScenario::ZeroAmountIdentity,
                IntegerShamtRegisterScenario::SourceAliasesDestination,
                (8, 19),
            ),
            (
                "c.srli x9, 1",
                IntegerShamtScenario::OneBitBoundary,
                IntegerShamtRegisterScenario::DistinctSourceDestination,
                (8, 19),
            ),
            (
                "slli x13, x14, 1",
                IntegerShamtScenario::WordHighBitsNoise,
                IntegerShamtRegisterScenario::DistinctSourceDestination,
                (8, 19),
            ),
            (
                "rori x13, x14, 1",
                IntegerShamtScenario::OneBitBoundary,
                IntegerShamtRegisterScenario::DistinctSourceDestination,
                (8, 8),
            ),
        ] {
            let error = build(asm, scenario, relationship, register_range, &mut rng)
                .expect_err("incompatible shamt domain must fail without fallback");
            assert!(
                error
                    .to_string()
                    .contains("cannot realize configured shamt")
            );
        }

        let instruction =
            RiscvInstruction::decode_asm_with_context("slli x13, x14, 1", IsaDecodeContext::RV64)
                .expect("decode SLLI");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.shamt_scenarios =
            vec![IntegerShamtScenario::OneBitBoundary];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("one-sided shamt configuration must fail");
        assert!(error.to_string().contains("must either both be nonempty"));

        let instruction =
            RiscvInstruction::decode_asm_with_context("srli x13, x14, 1", IsaDecodeContext::RV64)
                .expect("decode SRLI");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.shamt_scenarios = vec![
            IntegerShamtScenario::MaximumAmount,
            IntegerShamtScenario::MaximumAmount,
        ];
        config
            .scalar_integer_execution_config
            .shamt_register_scenarios =
            vec![IntegerShamtRegisterScenario::SourceAliasesDestination];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("duplicate shamt scenarios must fail");
        assert!(
            error
                .to_string()
                .contains("shamt_scenarios contains duplicate")
        );

        let instruction =
            RiscvInstruction::decode_asm_with_context("srai x13, x14, 1", IsaDecodeContext::RV64)
                .expect("decode SRAI");
        let sequence = build_instruction_sequence(instruction, &mut rng, &RandomConfig::default())
            .expect("both empty shamt domains are an explicit opt-out");
        assert!(sequence.pre_instructions.is_empty());
        assert_eq!(
            sequence
                .instruction
                .sequence_integer_shamt_setup()
                .expect("SRAI shamt metadata")
                .amount,
            1
        );
    }

    fn bitmanip_scenario_is_compatible_for_test(
        scenario: IntegerBitManipScenario,
        operation: IntegerBitManipOperation,
    ) -> bool {
        let boolean = matches!(
            operation,
            IntegerBitManipOperation::And
                | IntegerBitManipOperation::Or
                | IntegerBitManipOperation::Xor
                | IntegerBitManipOperation::AndNot
                | IntegerBitManipOperation::OrNot
                | IntegerBitManipOperation::Xnor
        );
        let address = matches!(
            operation,
            IntegerBitManipOperation::AddUnsignedWord
                | IntegerBitManipOperation::ShiftOneAdd
                | IntegerBitManipOperation::ShiftOneAddUnsignedWord
                | IntegerBitManipOperation::ShiftTwoAdd
                | IntegerBitManipOperation::ShiftTwoAddUnsignedWord
                | IntegerBitManipOperation::ShiftThreeAdd
                | IntegerBitManipOperation::ShiftThreeAddUnsignedWord
        );
        let unsigned_word = matches!(
            operation,
            IntegerBitManipOperation::AddUnsignedWord
                | IntegerBitManipOperation::ShiftOneAddUnsignedWord
                | IntegerBitManipOperation::ShiftTwoAddUnsignedWord
                | IntegerBitManipOperation::ShiftThreeAddUnsignedWord
        );
        let signed_minmax = matches!(
            operation,
            IntegerBitManipOperation::MaximumSigned | IntegerBitManipOperation::MinimumSigned
        );
        let unsigned_minmax = matches!(
            operation,
            IntegerBitManipOperation::MaximumUnsigned | IntegerBitManipOperation::MinimumUnsigned
        );
        let carryless = matches!(
            operation,
            IntegerBitManipOperation::CarrylessMultiplyLow
                | IntegerBitManipOperation::CarrylessMultiplyHigh
                | IntegerBitManipOperation::CarrylessMultiplyReversed
        );
        let conditional = matches!(
            operation,
            IntegerBitManipOperation::ConditionalZeroIfEqualZero
                | IntegerBitManipOperation::ConditionalZeroIfNotEqualZero
        );
        match scenario {
            IntegerBitManipScenario::ZeroBoundary | IntegerBitManipScenario::OnesBoundary => {
                boolean || address || carryless
            }
            IntegerBitManipScenario::AlternatingBits => {
                boolean || address || signed_minmax || unsigned_minmax || carryless
            }
            IntegerBitManipScenario::EqualNonzero => true,
            IntegerBitManipScenario::SignedExtremes => signed_minmax,
            IntegerBitManipScenario::UnsignedExtremes => unsigned_minmax,
            IntegerBitManipScenario::CarrylessCrossHalf => carryless,
            IntegerBitManipScenario::ConditionalZero
            | IntegerBitManipScenario::ConditionalNonzero => conditional,
            IntegerBitManipScenario::WordHighBitsNoise => unsigned_word,
        }
    }

    fn directed_bitmanip_operands(
        scenario: IntegerBitManipScenario,
        operation: IntegerBitManipOperation,
        width: u8,
    ) -> (u64, u64) {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let sign_bit = 1u64 << (width - 1);
        let alternating_high = 0xaaaa_aaaa_aaaa_aaaa & mask;
        let alternating_low = 0x5555_5555_5555_5555 & mask;
        let boolean = matches!(
            operation,
            IntegerBitManipOperation::And
                | IntegerBitManipOperation::Or
                | IntegerBitManipOperation::Xor
                | IntegerBitManipOperation::AndNot
                | IntegerBitManipOperation::OrNot
                | IntegerBitManipOperation::Xnor
        );
        let address = matches!(
            operation,
            IntegerBitManipOperation::AddUnsignedWord
                | IntegerBitManipOperation::ShiftOneAdd
                | IntegerBitManipOperation::ShiftOneAddUnsignedWord
                | IntegerBitManipOperation::ShiftTwoAdd
                | IntegerBitManipOperation::ShiftTwoAddUnsignedWord
                | IntegerBitManipOperation::ShiftThreeAdd
                | IntegerBitManipOperation::ShiftThreeAddUnsignedWord
        );
        let carryless = matches!(
            operation,
            IntegerBitManipOperation::CarrylessMultiplyLow
                | IntegerBitManipOperation::CarrylessMultiplyHigh
                | IntegerBitManipOperation::CarrylessMultiplyReversed
        );
        match scenario {
            IntegerBitManipScenario::ZeroBoundary if boolean => (0, alternating_high),
            IntegerBitManipScenario::ZeroBoundary => (alternating_high, 0),
            IntegerBitManipScenario::OnesBoundary if carryless => (alternating_high, 1),
            IntegerBitManipScenario::OnesBoundary if address => (mask, 1),
            IntegerBitManipScenario::OnesBoundary => (alternating_high, mask),
            IntegerBitManipScenario::AlternatingBits if boolean => {
                (alternating_high, 0x3333_3333_3333_3333 & mask)
            }
            IntegerBitManipScenario::AlternatingBits => (alternating_high, alternating_low),
            IntegerBitManipScenario::EqualNonzero => (3, 3),
            IntegerBitManipScenario::SignedExtremes => (sign_bit, sign_bit - 1),
            IntegerBitManipScenario::UnsignedExtremes => (mask, 0),
            IntegerBitManipScenario::CarrylessCrossHalf => (sign_bit | 1, 3),
            IntegerBitManipScenario::ConditionalZero => (alternating_high, 0),
            IntegerBitManipScenario::ConditionalNonzero => (alternating_high, 3),
            IntegerBitManipScenario::WordHighBitsNoise => {
                (0xaaaa_aaaa_8000_0001, 0x5555_5555_0000_0003)
            }
        }
    }

    fn carryless_product(lhs: u64, rhs: u64, width: u8) -> u128 {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let lhs = lhs & mask;
        let rhs = rhs & mask;
        let mut product = 0u128;
        for bit in 0..width {
            if ((rhs >> bit) & 1) != 0 {
                product ^= u128::from(lhs) << bit;
            }
        }
        product
    }

    fn bitmanip_result_bits(
        lhs: u64,
        rhs: u64,
        operation: IntegerBitManipOperation,
        width: u8,
    ) -> u64 {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let lhs = lhs & mask;
        let rhs = rhs & mask;
        let address = |shift: u32, unsigned_word: bool| {
            let lhs = if unsigned_word {
                lhs & u64::from(u32::MAX)
            } else {
                lhs
            };
            lhs.wrapping_shl(shift).wrapping_add(rhs) & mask
        };
        match operation {
            IntegerBitManipOperation::And => lhs & rhs,
            IntegerBitManipOperation::Or => lhs | rhs,
            IntegerBitManipOperation::Xor => lhs ^ rhs,
            IntegerBitManipOperation::AndNot => lhs & !rhs & mask,
            IntegerBitManipOperation::OrNot => (lhs | !rhs) & mask,
            IntegerBitManipOperation::Xnor => !(lhs ^ rhs) & mask,
            IntegerBitManipOperation::AddUnsignedWord => address(0, true),
            IntegerBitManipOperation::ShiftOneAdd => address(1, false),
            IntegerBitManipOperation::ShiftOneAddUnsignedWord => address(1, true),
            IntegerBitManipOperation::ShiftTwoAdd => address(2, false),
            IntegerBitManipOperation::ShiftTwoAddUnsignedWord => address(2, true),
            IntegerBitManipOperation::ShiftThreeAdd => address(3, false),
            IntegerBitManipOperation::ShiftThreeAddUnsignedWord => address(3, true),
            IntegerBitManipOperation::MaximumSigned => {
                if signed_value(lhs, width) > signed_value(rhs, width) {
                    lhs
                } else {
                    rhs
                }
            }
            IntegerBitManipOperation::MaximumUnsigned => lhs.max(rhs),
            IntegerBitManipOperation::MinimumSigned => {
                if signed_value(lhs, width) < signed_value(rhs, width) {
                    lhs
                } else {
                    rhs
                }
            }
            IntegerBitManipOperation::MinimumUnsigned => lhs.min(rhs),
            IntegerBitManipOperation::CarrylessMultiplyLow => {
                carryless_product(lhs, rhs, width) as u64 & mask
            }
            IntegerBitManipOperation::CarrylessMultiplyHigh => {
                (carryless_product(lhs, rhs, width) >> width) as u64 & mask
            }
            IntegerBitManipOperation::CarrylessMultiplyReversed => {
                (carryless_product(lhs, rhs, width) >> (width - 1)) as u64 & mask
            }
            IntegerBitManipOperation::ConditionalZeroIfEqualZero => {
                if rhs == 0 {
                    0
                } else {
                    lhs
                }
            }
            IntegerBitManipOperation::ConditionalZeroIfNotEqualZero => {
                if rhs != 0 {
                    0
                } else {
                    lhs
                }
            }
        }
    }

    fn bitmanip_operation_cases() -> (
        Vec<(&'static str, IntegerBitManipOperation)>,
        Vec<(&'static str, IntegerBitManipOperation)>,
    ) {
        (
            vec![
                ("and", IntegerBitManipOperation::And),
                ("or", IntegerBitManipOperation::Or),
                ("xor", IntegerBitManipOperation::Xor),
                ("andn", IntegerBitManipOperation::AndNot),
                ("orn", IntegerBitManipOperation::OrNot),
                ("xnor", IntegerBitManipOperation::Xnor),
                ("sh1add", IntegerBitManipOperation::ShiftOneAdd),
                ("sh2add", IntegerBitManipOperation::ShiftTwoAdd),
                ("sh3add", IntegerBitManipOperation::ShiftThreeAdd),
                ("max", IntegerBitManipOperation::MaximumSigned),
                ("maxu", IntegerBitManipOperation::MaximumUnsigned),
                ("min", IntegerBitManipOperation::MinimumSigned),
                ("minu", IntegerBitManipOperation::MinimumUnsigned),
                ("clmul", IntegerBitManipOperation::CarrylessMultiplyLow),
                ("clmulh", IntegerBitManipOperation::CarrylessMultiplyHigh),
                (
                    "clmulr",
                    IntegerBitManipOperation::CarrylessMultiplyReversed,
                ),
                (
                    "czero.eqz",
                    IntegerBitManipOperation::ConditionalZeroIfEqualZero,
                ),
                (
                    "czero.nez",
                    IntegerBitManipOperation::ConditionalZeroIfNotEqualZero,
                ),
            ],
            vec![
                ("add.uw", IntegerBitManipOperation::AddUnsignedWord),
                (
                    "sh1add.uw",
                    IntegerBitManipOperation::ShiftOneAddUnsignedWord,
                ),
                (
                    "sh2add.uw",
                    IntegerBitManipOperation::ShiftTwoAddUnsignedWord,
                ),
                (
                    "sh3add.uw",
                    IntegerBitManipOperation::ShiftThreeAddUnsignedWord,
                ),
            ],
        )
    }

    #[test]
    fn plain_bitmanip_scenarios_cover_exact_values_results_and_register_relationships() {
        let scenarios = [
            IntegerBitManipScenario::ZeroBoundary,
            IntegerBitManipScenario::OnesBoundary,
            IntegerBitManipScenario::AlternatingBits,
            IntegerBitManipScenario::EqualNonzero,
            IntegerBitManipScenario::SignedExtremes,
            IntegerBitManipScenario::UnsignedExtremes,
            IntegerBitManipScenario::CarrylessCrossHalf,
            IntegerBitManipScenario::ConditionalZero,
            IntegerBitManipScenario::ConditionalNonzero,
            IntegerBitManipScenario::WordHighBitsNoise,
        ];
        let relationships = [
            IntegerBitManipRegisterScenario::AllDistinct,
            IntegerBitManipRegisterScenario::DestinationAliasesSource1,
            IntegerBitManipRegisterScenario::DestinationAliasesSource2,
            IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct,
            IntegerBitManipRegisterScenario::AllAlias,
            IntegerBitManipRegisterScenario::Source1IsZeroRegister,
            IntegerBitManipRegisterScenario::Source2IsZeroRegister,
        ];
        let (common_operations, word_operations) = bitmanip_operation_cases();
        let mut rng = StdRng::seed_from_u64(0x4249_544d_414e_4950);
        let mut generated = 0usize;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mut operations = common_operations.clone();
            if profile.xlen == XLen::X64 {
                operations.extend(word_operations.iter().copied());
            }
            for (mnemonic, operation) in operations {
                for scenario in scenarios.iter().copied().filter(|scenario| {
                    bitmanip_scenario_is_compatible_for_test(*scenario, operation)
                }) {
                    let (expected_lhs, expected_rhs) =
                        directed_bitmanip_operands(scenario, operation, profile.xlen_bits());
                    for relationship in relationships.iter().copied() {
                        let source_alias = matches!(
                            relationship,
                            IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct
                                | IntegerBitManipRegisterScenario::AllAlias
                        );
                        let source1_x0 =
                            relationship == IntegerBitManipRegisterScenario::Source1IsZeroRegister;
                        let source2_x0 =
                            relationship == IntegerBitManipRegisterScenario::Source2IsZeroRegister;
                        if (source_alias && expected_lhs != expected_rhs)
                            || (source1_x0 && expected_lhs != 0)
                            || (source2_x0 && expected_rhs != 0)
                        {
                            continue;
                        }
                        let mut config = test_random_config();
                        config.isa_profile = profile;
                        config.scalar_integer_execution_config.bitmanip_scenarios = vec![scenario];
                        config
                            .scalar_integer_execution_config
                            .bitmanip_register_scenarios = vec![relationship];
                        config.register_operand_config.integer_register_number_range = (0, 12);
                        let asm = format!("{mnemonic} x10, x11, x12");
                        let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "build {context:?} {mnemonic} {scenario:?} {relationship:?}: {error}"
                                )
                            });
                        assert_eq!(
                            sequence.instruction.sequence_integer_bitmanip_operation(),
                            Some(operation)
                        );
                        let (xs1, lhs) = directed_integer_source_bits(&sequence, "xs1");
                        let (xs2, rhs) = directed_integer_source_bits(&sequence, "xs2");
                        let xd = sequence
                            .instruction
                            .register_operands()
                            .into_iter()
                            .find(|operand| operand.name == "xd")
                            .expect("plain bitmanip target must expose xd")
                            .register
                            .physical_number;
                        assert_eq!((lhs, rhs), (expected_lhs, expected_rhs));
                        match relationship {
                            IntegerBitManipRegisterScenario::AllDistinct => {
                                assert!(xs1 != xs2 && xs1 != xd && xs2 != xd);
                                assert_ne!(xs1, 0);
                                assert_ne!(xs2, 0);
                                assert_ne!(xd, 0);
                            }
                            IntegerBitManipRegisterScenario::DestinationAliasesSource1 => {
                                assert_eq!(xd, xs1);
                                assert_ne!(xd, xs2);
                            }
                            IntegerBitManipRegisterScenario::DestinationAliasesSource2 => {
                                assert_eq!(xd, xs2);
                                assert_ne!(xd, xs1);
                            }
                            IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct => {
                                assert_eq!(xs1, xs2);
                                assert_ne!(xs1, xd);
                            }
                            IntegerBitManipRegisterScenario::AllAlias => {
                                assert_eq!(xs1, xs2);
                                assert_eq!(xs1, xd);
                            }
                            IntegerBitManipRegisterScenario::Source1IsZeroRegister => {
                                assert_eq!(xs1, 0);
                                assert!(xs2 != 0 && xd != 0 && xs2 != xd);
                            }
                            IntegerBitManipRegisterScenario::Source2IsZeroRegister => {
                                assert_eq!(xs2, 0);
                                assert!(xs1 != 0 && xd != 0 && xs1 != xd);
                            }
                        }
                        let _ = bitmanip_result_bits(lhs, rhs, operation, profile.xlen_bits());
                        assert_sequence_roundtrip_with_context(&sequence, context);
                        generated += 1;
                    }
                }
            }
        }
        assert_eq!(generated, 590);
    }

    #[test]
    fn plain_bitmanip_scenarios_reject_incompatible_partial_duplicate_and_unsatisfiable_domains() {
        let mut rng = StdRng::seed_from_u64(0x4249_544d_4552_524f);
        let build = |asm: &str,
                     scenario: IntegerBitManipScenario,
                     relationship: IntegerBitManipRegisterScenario,
                     register_range: (u8, u8),
                     rng: &mut StdRng| {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config.scalar_integer_execution_config.bitmanip_scenarios = vec![scenario];
            config
                .scalar_integer_execution_config
                .bitmanip_register_scenarios = vec![relationship];
            config.register_operand_config.integer_register_number_range = register_range;
            build_instruction_sequence(instruction, rng, &config)
        };

        for (asm, scenario, relationship, register_range) in [
            (
                "and x10, x11, x12",
                IntegerBitManipScenario::SignedExtremes,
                IntegerBitManipRegisterScenario::AllDistinct,
                (0, 12),
            ),
            (
                "sh1add x10, x11, x12",
                IntegerBitManipScenario::WordHighBitsNoise,
                IntegerBitManipRegisterScenario::AllDistinct,
                (0, 12),
            ),
            (
                "xor x10, x11, x12",
                IntegerBitManipScenario::AlternatingBits,
                IntegerBitManipRegisterScenario::AllAlias,
                (0, 12),
            ),
            (
                "czero.eqz x10, x11, x12",
                IntegerBitManipScenario::ConditionalNonzero,
                IntegerBitManipRegisterScenario::Source2IsZeroRegister,
                (0, 12),
            ),
            (
                "clmul x10, x11, x12",
                IntegerBitManipScenario::AlternatingBits,
                IntegerBitManipRegisterScenario::AllDistinct,
                (1, 2),
            ),
        ] {
            let error = build(asm, scenario, relationship, register_range, &mut rng)
                .expect_err("incompatible plain bitmanip domain must fail without fallback");
            assert!(
                error
                    .to_string()
                    .contains("cannot realize configured bitmanip"),
                "{error}"
            );
        }

        let instruction =
            RiscvInstruction::decode_asm_with_context("andn x10, x11, x12", IsaDecodeContext::RV64)
                .expect("decode ANDN");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.bitmanip_scenarios =
            vec![IntegerBitManipScenario::ZeroBoundary];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("one-sided bitmanip configuration must fail");
        assert!(error.to_string().contains("must either both be nonempty"));

        let instruction = RiscvInstruction::decode_asm_with_context(
            "clmulr x10, x11, x12",
            IsaDecodeContext::RV64,
        )
        .expect("decode CLMULR");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.bitmanip_scenarios = vec![
            IntegerBitManipScenario::CarrylessCrossHalf,
            IntegerBitManipScenario::CarrylessCrossHalf,
        ];
        config
            .scalar_integer_execution_config
            .bitmanip_register_scenarios = vec![IntegerBitManipRegisterScenario::AllDistinct];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("duplicate bitmanip scenarios must fail");
        assert!(
            error
                .to_string()
                .contains("bitmanip_scenarios contains duplicate")
        );

        let instruction = RiscvInstruction::decode_asm_with_context(
            "czero.nez x10, x11, x12",
            IsaDecodeContext::RV64,
        )
        .expect("decode CZERO.NEZ");
        let sequence = build_instruction_sequence(instruction, &mut rng, &RandomConfig::default())
            .expect("both empty bitmanip domains are an explicit opt-out");
        assert!(sequence.pre_instructions.is_empty());
        assert_eq!(
            sequence.instruction.sequence_integer_bitmanip_operation(),
            Some(IntegerBitManipOperation::ConditionalZeroIfNotEqualZero)
        );
    }

    fn unary_bitmanip_operation_cases() -> (
        Vec<(&'static str, IntegerUnaryBitManipOperation)>,
        Vec<(&'static str, IntegerUnaryBitManipOperation)>,
        Vec<(&'static str, IntegerUnaryBitManipOperation)>,
    ) {
        (
            vec![
                ("clz", IntegerUnaryBitManipOperation::CountLeadingZeros),
                ("ctz", IntegerUnaryBitManipOperation::CountTrailingZeros),
                ("cpop", IntegerUnaryBitManipOperation::PopulationCount),
                ("orc.b", IntegerUnaryBitManipOperation::OrCombineBytes),
                ("rev8", IntegerUnaryBitManipOperation::ReverseBytes),
                ("sext.b", IntegerUnaryBitManipOperation::SignExtendByte),
                ("sext.h", IntegerUnaryBitManipOperation::SignExtendHalfword),
                ("zext.h", IntegerUnaryBitManipOperation::ZeroExtendHalfword),
                ("brev8", IntegerUnaryBitManipOperation::ReverseBitsInBytes),
            ],
            vec![
                ("clzw", IntegerUnaryBitManipOperation::CountLeadingZerosWord),
                (
                    "ctzw",
                    IntegerUnaryBitManipOperation::CountTrailingZerosWord,
                ),
                ("cpopw", IntegerUnaryBitManipOperation::PopulationCountWord),
            ],
            vec![
                ("zip", IntegerUnaryBitManipOperation::Zip),
                ("unzip", IntegerUnaryBitManipOperation::Unzip),
            ],
        )
    }

    fn unary_bitmanip_scenario_is_compatible_for_test(
        scenario: IntegerUnaryBitManipScenario,
        operation: IntegerUnaryBitManipOperation,
    ) -> bool {
        let count = matches!(
            operation,
            IntegerUnaryBitManipOperation::CountLeadingZeros
                | IntegerUnaryBitManipOperation::CountLeadingZerosWord
                | IntegerUnaryBitManipOperation::CountTrailingZeros
                | IntegerUnaryBitManipOperation::CountTrailingZerosWord
                | IntegerUnaryBitManipOperation::PopulationCount
                | IntegerUnaryBitManipOperation::PopulationCountWord
        );
        let word_count = matches!(
            operation,
            IntegerUnaryBitManipOperation::CountLeadingZerosWord
                | IntegerUnaryBitManipOperation::CountTrailingZerosWord
                | IntegerUnaryBitManipOperation::PopulationCountWord
        );
        let byte_permutation = matches!(
            operation,
            IntegerUnaryBitManipOperation::OrCombineBytes
                | IntegerUnaryBitManipOperation::ReverseBytes
                | IntegerUnaryBitManipOperation::ReverseBitsInBytes
        );
        let bit_permutation = matches!(
            operation,
            IntegerUnaryBitManipOperation::ReverseBytes
                | IntegerUnaryBitManipOperation::ReverseBitsInBytes
                | IntegerUnaryBitManipOperation::Zip
                | IntegerUnaryBitManipOperation::Unzip
        );
        let extension = matches!(
            operation,
            IntegerUnaryBitManipOperation::SignExtendByte
                | IntegerUnaryBitManipOperation::SignExtendHalfword
                | IntegerUnaryBitManipOperation::ZeroExtendHalfword
        );
        let interleave = matches!(
            operation,
            IntegerUnaryBitManipOperation::Zip | IntegerUnaryBitManipOperation::Unzip
        );
        match scenario {
            IntegerUnaryBitManipScenario::Zero
            | IntegerUnaryBitManipScenario::AllOnes
            | IntegerUnaryBitManipScenario::AlternatingBits => true,
            IntegerUnaryBitManipScenario::LeastSignificantOne
            | IntegerUnaryBitManipScenario::MostSignificantOne => count || bit_permutation,
            IntegerUnaryBitManipScenario::SparseBytes => byte_permutation,
            IntegerUnaryBitManipScenario::PositiveExtensionBoundary
            | IntegerUnaryBitManipScenario::NegativeExtensionBoundary => extension,
            IntegerUnaryBitManipScenario::WordHighBitsNoise => word_count,
            IntegerUnaryBitManipScenario::InterleaveHalves => interleave,
        }
    }

    fn directed_unary_bitmanip_source(
        scenario: IntegerUnaryBitManipScenario,
        operation: IntegerUnaryBitManipOperation,
        width: u8,
    ) -> u64 {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let word_count = matches!(
            operation,
            IntegerUnaryBitManipOperation::CountLeadingZerosWord
                | IntegerUnaryBitManipOperation::CountTrailingZerosWord
                | IntegerUnaryBitManipOperation::PopulationCountWord
        );
        let operand_width = if word_count { 32 } else { width };
        match scenario {
            IntegerUnaryBitManipScenario::Zero => 0,
            IntegerUnaryBitManipScenario::AllOnes => mask,
            IntegerUnaryBitManipScenario::LeastSignificantOne => 1,
            IntegerUnaryBitManipScenario::MostSignificantOne => 1u64 << (operand_width - 1),
            IntegerUnaryBitManipScenario::AlternatingBits => 0xaaaa_aaaa_aaaa_aaaa & mask,
            IntegerUnaryBitManipScenario::SparseBytes => 0x0200_8001_8000_0140 & mask,
            IntegerUnaryBitManipScenario::PositiveExtensionBoundary => match operation {
                IntegerUnaryBitManipOperation::SignExtendByte => {
                    (0xa5a5_5a5a_a5a5_5a00 | 0x7f) & mask
                }
                IntegerUnaryBitManipOperation::SignExtendHalfword
                | IntegerUnaryBitManipOperation::ZeroExtendHalfword => {
                    (0xa5a5_5a5a_a5a5_0000 | 0x7fff) & mask
                }
                _ => unreachable!(),
            },
            IntegerUnaryBitManipScenario::NegativeExtensionBoundary => match operation {
                IntegerUnaryBitManipOperation::SignExtendByte => {
                    (0x5a5a_a5a5_5a5a_a500 | 0x80) & mask
                }
                IntegerUnaryBitManipOperation::SignExtendHalfword
                | IntegerUnaryBitManipOperation::ZeroExtendHalfword => {
                    (0x5a5a_a5a5_5a5a_0000 | 0x8000) & mask
                }
                _ => unreachable!(),
            },
            IntegerUnaryBitManipScenario::WordHighBitsNoise => 0xa5a5_5a5a_8001_0080,
            IntegerUnaryBitManipScenario::InterleaveHalves => 0xa5c3_5a3c,
        }
    }

    fn unary_bitmanip_result_bits(
        source: u64,
        operation: IntegerUnaryBitManipOperation,
        width: u8,
    ) -> u64 {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let source = source & mask;
        match operation {
            IntegerUnaryBitManipOperation::CountLeadingZeros => {
                if width == 64 {
                    u64::from(source.leading_zeros())
                } else {
                    u64::from((source as u32).leading_zeros())
                }
            }
            IntegerUnaryBitManipOperation::CountLeadingZerosWord => {
                u64::from((source as u32).leading_zeros())
            }
            IntegerUnaryBitManipOperation::CountTrailingZeros => {
                if width == 64 {
                    u64::from(source.trailing_zeros())
                } else {
                    u64::from((source as u32).trailing_zeros())
                }
            }
            IntegerUnaryBitManipOperation::CountTrailingZerosWord => {
                u64::from((source as u32).trailing_zeros())
            }
            IntegerUnaryBitManipOperation::PopulationCount => {
                if width == 64 {
                    u64::from(source.count_ones())
                } else {
                    u64::from((source as u32).count_ones())
                }
            }
            IntegerUnaryBitManipOperation::PopulationCountWord => {
                u64::from((source as u32).count_ones())
            }
            IntegerUnaryBitManipOperation::OrCombineBytes => {
                let mut output = 0u64;
                for byte in 0..(width / 8) {
                    let shift = u32::from(byte) * 8;
                    if ((source >> shift) & 0xff) != 0 {
                        output |= 0xffu64 << shift;
                    }
                }
                output
            }
            IntegerUnaryBitManipOperation::ReverseBytes => {
                if width == 64 {
                    source.swap_bytes()
                } else {
                    u64::from((source as u32).swap_bytes())
                }
            }
            IntegerUnaryBitManipOperation::SignExtendByte => {
                (source as u8 as i8 as i64) as u64 & mask
            }
            IntegerUnaryBitManipOperation::SignExtendHalfword => {
                (source as u16 as i16 as i64) as u64 & mask
            }
            IntegerUnaryBitManipOperation::ZeroExtendHalfword => source & 0xffff,
            IntegerUnaryBitManipOperation::ReverseBitsInBytes => {
                let mut output = 0u64;
                for byte in 0..(width / 8) {
                    let shift = u32::from(byte) * 8;
                    let value = ((source >> shift) & 0xff) as u8;
                    output |= u64::from(value.reverse_bits()) << shift;
                }
                output
            }
            IntegerUnaryBitManipOperation::Zip => {
                let source = source as u32;
                let mut output = 0u32;
                for bit in 0..16 {
                    output |= ((source >> bit) & 1) << (2 * bit);
                    output |= ((source >> (bit + 16)) & 1) << (2 * bit + 1);
                }
                u64::from(output)
            }
            IntegerUnaryBitManipOperation::Unzip => {
                let source = source as u32;
                let mut output = 0u32;
                for bit in 0..16 {
                    output |= ((source >> (2 * bit)) & 1) << bit;
                    output |= ((source >> (2 * bit + 1)) & 1) << (bit + 16);
                }
                u64::from(output)
            }
        }
    }

    #[test]
    fn unary_bitmanip_scenarios_cover_exact_values_results_and_register_relationships() {
        let scenarios = [
            IntegerUnaryBitManipScenario::Zero,
            IntegerUnaryBitManipScenario::AllOnes,
            IntegerUnaryBitManipScenario::LeastSignificantOne,
            IntegerUnaryBitManipScenario::MostSignificantOne,
            IntegerUnaryBitManipScenario::AlternatingBits,
            IntegerUnaryBitManipScenario::SparseBytes,
            IntegerUnaryBitManipScenario::PositiveExtensionBoundary,
            IntegerUnaryBitManipScenario::NegativeExtensionBoundary,
            IntegerUnaryBitManipScenario::WordHighBitsNoise,
            IntegerUnaryBitManipScenario::InterleaveHalves,
        ];
        let relationships = [
            IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination,
            IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination,
            IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister,
        ];
        let (common_operations, word_operations, rv32_operations) =
            unary_bitmanip_operation_cases();
        let mut rng = StdRng::seed_from_u64(0x554e_4152_5942_4954);
        let mut generated = 0usize;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mut operations = common_operations.clone();
            if profile.xlen == XLen::X64 {
                operations.extend(word_operations.iter().copied());
            } else {
                operations.extend(rv32_operations.iter().copied());
            }
            for (mnemonic, operation) in operations {
                for scenario in scenarios.iter().copied().filter(|scenario| {
                    unary_bitmanip_scenario_is_compatible_for_test(*scenario, operation)
                }) {
                    let expected_source =
                        directed_unary_bitmanip_source(scenario, operation, profile.xlen_bits());
                    for relationship in relationships.iter().copied() {
                        if relationship
                            == IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister
                            && expected_source != 0
                        {
                            continue;
                        }
                        let mut config = test_random_config();
                        config.isa_profile = profile;
                        config
                            .scalar_integer_execution_config
                            .unary_bitmanip_scenarios = vec![scenario];
                        config
                            .scalar_integer_execution_config
                            .unary_bitmanip_register_scenarios = vec![relationship];
                        config.register_operand_config.integer_register_number_range = (0, 12);
                        let asm = format!("{mnemonic} x10, x11");
                        let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "build {context:?} {mnemonic} {scenario:?} {relationship:?}: {error}"
                                )
                            });
                        assert_eq!(
                            sequence
                                .instruction
                                .sequence_integer_unary_bitmanip_operation(),
                            Some(operation)
                        );
                        let (xs1, source) = directed_integer_source_bits(&sequence, "xs1");
                        let xd = sequence
                            .instruction
                            .register_operands()
                            .into_iter()
                            .find(|operand| operand.name == "xd")
                            .expect("unary bitmanip target must expose xd")
                            .register
                            .physical_number;
                        assert_eq!(source, expected_source);
                        match relationship {
                            IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination => {
                                assert_ne!(xs1, xd);
                                assert_ne!(xs1, 0);
                                assert_ne!(xd, 0);
                            }
                            IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination => {
                                assert_eq!(xs1, xd);
                                assert_ne!(xs1, 0);
                            }
                            IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister => {
                                assert_eq!(xs1, 0);
                                assert_ne!(xd, 0);
                            }
                        }
                        let _ = unary_bitmanip_result_bits(source, operation, profile.xlen_bits());
                        assert_sequence_roundtrip_with_context(&sequence, context);
                        generated += 1;
                    }
                }
            }
        }
        assert_eq!(generated, 267);
    }

    #[test]
    fn unary_bitmanip_scenarios_reject_incompatible_partial_duplicate_and_unsatisfiable_domains() {
        let mut rng = StdRng::seed_from_u64(0x554e_4152_5945_5252);
        let build = |asm: &str,
                     scenario: IntegerUnaryBitManipScenario,
                     relationship: IntegerUnaryBitManipRegisterScenario,
                     register_range: (u8, u8),
                     rng: &mut StdRng| {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config
                .scalar_integer_execution_config
                .unary_bitmanip_scenarios = vec![scenario];
            config
                .scalar_integer_execution_config
                .unary_bitmanip_register_scenarios = vec![relationship];
            config.register_operand_config.integer_register_number_range = register_range;
            build_instruction_sequence(instruction, rng, &config)
        };

        for (asm, scenario, relationship, register_range) in [
            (
                "clz x10, x11",
                IntegerUnaryBitManipScenario::PositiveExtensionBoundary,
                IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination,
                (0, 12),
            ),
            (
                "sext.b x10, x11",
                IntegerUnaryBitManipScenario::WordHighBitsNoise,
                IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination,
                (0, 12),
            ),
            (
                "cpop x10, x11",
                IntegerUnaryBitManipScenario::AllOnes,
                IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister,
                (0, 12),
            ),
            (
                "rev8 x10, x11",
                IntegerUnaryBitManipScenario::SparseBytes,
                IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination,
                (1, 1),
            ),
        ] {
            let error = build(asm, scenario, relationship, register_range, &mut rng)
                .expect_err("incompatible unary bitmanip domain must fail without fallback");
            assert!(
                error
                    .to_string()
                    .contains("cannot realize configured unary bitmanip"),
                "{error}"
            );
        }

        let instruction =
            RiscvInstruction::decode_asm_with_context("brev8 x10, x11", IsaDecodeContext::RV64)
                .expect("decode BREV8");
        let mut config = test_random_config();
        config
            .scalar_integer_execution_config
            .unary_bitmanip_scenarios = vec![IntegerUnaryBitManipScenario::SparseBytes];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("one-sided unary bitmanip configuration must fail");
        assert!(error.to_string().contains("must either both be nonempty"));

        let instruction =
            RiscvInstruction::decode_asm_with_context("clzw x10, x11", IsaDecodeContext::RV64)
                .expect("decode CLZW");
        let mut config = test_random_config();
        config
            .scalar_integer_execution_config
            .unary_bitmanip_scenarios = vec![
            IntegerUnaryBitManipScenario::WordHighBitsNoise,
            IntegerUnaryBitManipScenario::WordHighBitsNoise,
        ];
        config
            .scalar_integer_execution_config
            .unary_bitmanip_register_scenarios =
            vec![IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("duplicate unary bitmanip scenarios must fail");
        assert!(
            error
                .to_string()
                .contains("unary_bitmanip_scenarios contains duplicate")
        );

        let instruction =
            RiscvInstruction::decode_asm_with_context("orc.b x10, x11", IsaDecodeContext::RV64)
                .expect("decode ORC.B");
        let sequence = build_instruction_sequence(instruction, &mut rng, &RandomConfig::default())
            .expect("both empty unary bitmanip domains are an explicit opt-out");
        assert!(sequence.pre_instructions.is_empty());
        assert_eq!(
            sequence
                .instruction
                .sequence_integer_unary_bitmanip_operation(),
            Some(IntegerUnaryBitManipOperation::OrCombineBytes)
        );
    }

    fn crypto_operation_cases() -> (
        Vec<(&'static str, IntegerCryptoOperation)>,
        Vec<(&'static str, IntegerCryptoOperation)>,
        Vec<(&'static str, IntegerCryptoOperation)>,
    ) {
        (
            vec![
                ("pack", IntegerCryptoOperation::Pack),
                ("packh", IntegerCryptoOperation::PackBytes),
                ("xperm4", IntegerCryptoOperation::CrossbarNibbles),
                ("xperm8", IntegerCryptoOperation::CrossbarBytes),
                ("sha256sig0", IntegerCryptoOperation::Sha256Sigma0),
                ("sha256sig1", IntegerCryptoOperation::Sha256Sigma1),
                ("sha256sum0", IntegerCryptoOperation::Sha256Sum0),
                ("sha256sum1", IntegerCryptoOperation::Sha256Sum1),
                ("sm3p0", IntegerCryptoOperation::Sm3P0),
                ("sm3p1", IntegerCryptoOperation::Sm3P1),
            ],
            vec![
                ("sha512sig0h", IntegerCryptoOperation::Sha512Sigma0High),
                ("sha512sig0l", IntegerCryptoOperation::Sha512Sigma0Low),
                ("sha512sig1h", IntegerCryptoOperation::Sha512Sigma1High),
                ("sha512sig1l", IntegerCryptoOperation::Sha512Sigma1Low),
                ("sha512sum0r", IntegerCryptoOperation::Sha512Sum0Pair),
                ("sha512sum1r", IntegerCryptoOperation::Sha512Sum1Pair),
            ],
            vec![
                ("packw", IntegerCryptoOperation::PackWord),
                ("sha512sig0", IntegerCryptoOperation::Sha512Sigma0),
                ("sha512sig1", IntegerCryptoOperation::Sha512Sigma1),
                ("sha512sum0", IntegerCryptoOperation::Sha512Sum0),
                ("sha512sum1", IntegerCryptoOperation::Sha512Sum1),
            ],
        )
    }

    fn cipher_operation_cases() -> (
        Vec<(&'static str, IntegerCryptoOperation)>,
        Vec<(&'static str, IntegerCryptoOperation)>,
        Vec<(&'static str, IntegerCryptoOperation)>,
    ) {
        (
            vec![
                ("sm4ed", IntegerCryptoOperation::Sm4EncryptRound),
                ("sm4ks", IntegerCryptoOperation::Sm4KeySchedule),
            ],
            vec![
                ("aes32dsi", IntegerCryptoOperation::Aes32DecryptSubBytes),
                ("aes32dsmi", IntegerCryptoOperation::Aes32DecryptMixColumns),
                ("aes32esi", IntegerCryptoOperation::Aes32EncryptSubBytes),
                ("aes32esmi", IntegerCryptoOperation::Aes32EncryptMixColumns),
            ],
            vec![
                ("aes64ds", IntegerCryptoOperation::Aes64DecryptSubBytes),
                ("aes64dsm", IntegerCryptoOperation::Aes64DecryptMixColumns),
                ("aes64es", IntegerCryptoOperation::Aes64EncryptSubBytes),
                ("aes64esm", IntegerCryptoOperation::Aes64EncryptMixColumns),
                ("aes64im", IntegerCryptoOperation::Aes64InverseMixColumns),
                ("aes64ks1i", IntegerCryptoOperation::Aes64KeySchedule1),
                ("aes64ks2", IntegerCryptoOperation::Aes64KeySchedule2),
            ],
        )
    }

    fn crypto_operation_is_unary(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Sha256Sigma0
                | IntegerCryptoOperation::Sha256Sigma1
                | IntegerCryptoOperation::Sha256Sum0
                | IntegerCryptoOperation::Sha256Sum1
                | IntegerCryptoOperation::Sha512Sigma0
                | IntegerCryptoOperation::Sha512Sigma1
                | IntegerCryptoOperation::Sha512Sum0
                | IntegerCryptoOperation::Sha512Sum1
                | IntegerCryptoOperation::Sm3P0
                | IntegerCryptoOperation::Sm3P1
                | IntegerCryptoOperation::Aes64InverseMixColumns
                | IntegerCryptoOperation::Aes64KeySchedule1
        )
    }

    fn crypto_operation_is_hash(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Sha256Sigma0
                | IntegerCryptoOperation::Sha256Sigma1
                | IntegerCryptoOperation::Sha256Sum0
                | IntegerCryptoOperation::Sha256Sum1
                | IntegerCryptoOperation::Sha512Sigma0
                | IntegerCryptoOperation::Sha512Sigma0High
                | IntegerCryptoOperation::Sha512Sigma0Low
                | IntegerCryptoOperation::Sha512Sigma1
                | IntegerCryptoOperation::Sha512Sigma1High
                | IntegerCryptoOperation::Sha512Sigma1Low
                | IntegerCryptoOperation::Sha512Sum0
                | IntegerCryptoOperation::Sha512Sum0Pair
                | IntegerCryptoOperation::Sha512Sum1
                | IntegerCryptoOperation::Sha512Sum1Pair
                | IntegerCryptoOperation::Sm3P0
                | IntegerCryptoOperation::Sm3P1
        )
    }

    fn crypto_operation_is_cipher(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Aes32DecryptSubBytes
                | IntegerCryptoOperation::Aes32DecryptMixColumns
                | IntegerCryptoOperation::Aes32EncryptSubBytes
                | IntegerCryptoOperation::Aes32EncryptMixColumns
                | IntegerCryptoOperation::Aes64DecryptSubBytes
                | IntegerCryptoOperation::Aes64DecryptMixColumns
                | IntegerCryptoOperation::Aes64EncryptSubBytes
                | IntegerCryptoOperation::Aes64EncryptMixColumns
                | IntegerCryptoOperation::Aes64InverseMixColumns
                | IntegerCryptoOperation::Aes64KeySchedule1
                | IntegerCryptoOperation::Aes64KeySchedule2
                | IntegerCryptoOperation::Sm4EncryptRound
                | IntegerCryptoOperation::Sm4KeySchedule
        )
    }

    fn crypto_operation_uses_byte_select(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Aes32DecryptSubBytes
                | IntegerCryptoOperation::Aes32DecryptMixColumns
                | IntegerCryptoOperation::Aes32EncryptSubBytes
                | IntegerCryptoOperation::Aes32EncryptMixColumns
                | IntegerCryptoOperation::Sm4EncryptRound
                | IntegerCryptoOperation::Sm4KeySchedule
        )
    }

    fn crypto_operation_uses_aes_round_number(operation: IntegerCryptoOperation) -> bool {
        operation == IntegerCryptoOperation::Aes64KeySchedule1
    }

    fn crypto_operation_is_aes_key_schedule(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Aes64KeySchedule1 | IntegerCryptoOperation::Aes64KeySchedule2
        )
    }

    fn crypto_operation_is_rv32_sha512_pair(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::Sha512Sigma0High
                | IntegerCryptoOperation::Sha512Sigma0Low
                | IntegerCryptoOperation::Sha512Sigma1High
                | IntegerCryptoOperation::Sha512Sigma1Low
                | IntegerCryptoOperation::Sha512Sum0Pair
                | IntegerCryptoOperation::Sha512Sum1Pair
        )
    }

    fn crypto_operation_has_rv64_word_semantics(operation: IntegerCryptoOperation) -> bool {
        matches!(
            operation,
            IntegerCryptoOperation::PackWord
                | IntegerCryptoOperation::Sha256Sigma0
                | IntegerCryptoOperation::Sha256Sigma1
                | IntegerCryptoOperation::Sha256Sum0
                | IntegerCryptoOperation::Sha256Sum1
                | IntegerCryptoOperation::Sm3P0
                | IntegerCryptoOperation::Sm3P1
                | IntegerCryptoOperation::Sm4EncryptRound
                | IntegerCryptoOperation::Sm4KeySchedule
        )
    }

    fn crypto_scenario_is_compatible_for_test(
        scenario: IntegerCryptoScenario,
        operation: IntegerCryptoOperation,
        profile: IsaProfile,
    ) -> bool {
        match scenario {
            IntegerCryptoScenario::Zero
            | IntegerCryptoScenario::AllOnes
            | IntegerCryptoScenario::AlternatingBits
            | IntegerCryptoScenario::LeastSignificantOne
            | IntegerCryptoScenario::MostSignificantOne => true,
            IntegerCryptoScenario::EqualNonzero => !crypto_operation_is_unary(operation),
            IntegerCryptoScenario::PackHalfwordBoundaries => matches!(
                operation,
                IntegerCryptoOperation::Pack | IntegerCryptoOperation::PackWord
            ),
            IntegerCryptoScenario::PackByteBoundaries => {
                operation == IntegerCryptoOperation::PackBytes
            }
            IntegerCryptoScenario::XpermIdentity | IntegerCryptoScenario::XpermReverse => matches!(
                operation,
                IntegerCryptoOperation::CrossbarNibbles | IntegerCryptoOperation::CrossbarBytes
            ),
            IntegerCryptoScenario::XpermOutOfRange => {
                operation == IntegerCryptoOperation::CrossbarBytes
                    || (operation == IntegerCryptoOperation::CrossbarNibbles
                        && profile.xlen == XLen::X32)
            }
            IntegerCryptoScenario::HashKnownPattern => crypto_operation_is_hash(operation),
            IntegerCryptoScenario::WordHighBitsNoise => {
                profile.xlen == XLen::X64 && crypto_operation_has_rv64_word_semantics(operation)
            }
            IntegerCryptoScenario::Sha512CrossWord => {
                profile.xlen == XLen::X32 && crypto_operation_is_rv32_sha512_pair(operation)
            }
            IntegerCryptoScenario::CipherKnownPattern => crypto_operation_is_cipher(operation),
            IntegerCryptoScenario::ByteSelectDistinct => {
                crypto_operation_uses_byte_select(operation)
            }
            IntegerCryptoScenario::AesKeyScheduleKnownPattern => {
                crypto_operation_is_aes_key_schedule(operation)
            }
        }
    }

    fn directed_xperm_operands(
        operation: IntegerCryptoOperation,
        scenario: IntegerCryptoScenario,
        width: u8,
    ) -> (u64, u64) {
        match (operation, width, scenario) {
            (IntegerCryptoOperation::CrossbarNibbles, 32, IntegerCryptoScenario::XpermIdentity) => {
                (0x7654_3210, 0x7654_3210)
            }
            (IntegerCryptoOperation::CrossbarNibbles, 64, IntegerCryptoScenario::XpermIdentity) => {
                (0xfedc_ba98_7654_3210, 0xfedc_ba98_7654_3210)
            }
            (IntegerCryptoOperation::CrossbarNibbles, 32, IntegerCryptoScenario::XpermReverse) => {
                (0x7654_3210, 0x0123_4567)
            }
            (IntegerCryptoOperation::CrossbarNibbles, 64, IntegerCryptoScenario::XpermReverse) => {
                (0xfedc_ba98_7654_3210, 0x0123_4567_89ab_cdef)
            }
            (
                IntegerCryptoOperation::CrossbarNibbles,
                32,
                IntegerCryptoScenario::XpermOutOfRange,
            ) => (0x7654_3210, 0x8888_8888),
            (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermIdentity) => {
                (0x3322_1100, 0x0302_0100)
            }
            (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermIdentity) => {
                (0x7766_5544_3322_1100, 0x0706_0504_0302_0100)
            }
            (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermReverse) => {
                (0x3322_1100, 0x0001_0203)
            }
            (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermReverse) => {
                (0x7766_5544_3322_1100, 0x0001_0203_0405_0607)
            }
            (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermOutOfRange) => {
                (0x3322_1100, 0x0404_0404)
            }
            (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermOutOfRange) => {
                (0x7766_5544_3322_1100, 0x0808_0808_0808_0808)
            }
            _ => unreachable!(),
        }
    }

    fn directed_crypto_operands(
        scenario: IntegerCryptoScenario,
        operation: IntegerCryptoOperation,
        width: u8,
    ) -> (u64, u64) {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let high_bit = 1u64 << (width - 1);
        let unary = crypto_operation_is_unary(operation);
        match scenario {
            IntegerCryptoScenario::Zero => (0, 0),
            IntegerCryptoScenario::AllOnes => (mask, mask),
            IntegerCryptoScenario::AlternatingBits if unary => (0xaaaa_aaaa_aaaa_aaaa & mask, 0),
            IntegerCryptoScenario::AlternatingBits => {
                (0xaaaa_aaaa_aaaa_aaaa & mask, 0x5555_5555_5555_5555 & mask)
            }
            IntegerCryptoScenario::LeastSignificantOne if unary => (1, 0),
            IntegerCryptoScenario::LeastSignificantOne => (1, 2),
            IntegerCryptoScenario::MostSignificantOne if unary => (high_bit, 0),
            IntegerCryptoScenario::MostSignificantOne => (high_bit, high_bit >> 1),
            IntegerCryptoScenario::EqualNonzero => (3, 3),
            IntegerCryptoScenario::PackHalfwordBoundaries => {
                (0xa5a5_5a5a_89ab_cdef & mask, 0x5a5a_a5a5_7654_1234 & mask)
            }
            IntegerCryptoScenario::PackByteBoundaries => {
                (0xa5a5_5a5a_89ab_cd5a & mask, 0x5a5a_a5a5_7654_12a5 & mask)
            }
            IntegerCryptoScenario::XpermIdentity
            | IntegerCryptoScenario::XpermReverse
            | IntegerCryptoScenario::XpermOutOfRange => {
                directed_xperm_operands(operation, scenario, width)
            }
            IntegerCryptoScenario::HashKnownPattern if unary => (0x0123_4567_89ab_cdef & mask, 0),
            IntegerCryptoScenario::HashKnownPattern => (0x0123_4567, 0x89ab_cdef),
            IntegerCryptoScenario::WordHighBitsNoise if unary => (0xa5a5_5a5a_8001_0080, 0),
            IntegerCryptoScenario::WordHighBitsNoise => {
                (0xa5a5_5a5a_89ab_cdef, 0x5a5a_a5a5_7654_1234)
            }
            IntegerCryptoScenario::Sha512CrossWord => (0x0123_4567, 0x89ab_cdef),
            IntegerCryptoScenario::CipherKnownPattern if width == 64 => {
                (0x0011_2233_4455_6677, 0x8899_aabb_ccdd_eeff)
            }
            IntegerCryptoScenario::CipherKnownPattern => (0x1357_9bdf, 0xff7f_5300),
            IntegerCryptoScenario::ByteSelectDistinct if width == 64 => {
                (0xa5a5_5a5a_1357_9bdf, 0x5a5a_a5a5_ff7f_5300)
            }
            IntegerCryptoScenario::ByteSelectDistinct => (0x1357_9bdf, 0xff7f_5300),
            IntegerCryptoScenario::AesKeyScheduleKnownPattern => {
                (0x0001_0203_0405_0607, 0x0809_0a0b_0c0d_0e0f)
            }
        }
    }

    fn sign_extend_word(value: u32, width: u8) -> u64 {
        if width == 64 {
            (value as i32 as i64) as u64
        } else {
            u64::from(value)
        }
    }

    fn directed_xperm_result(lhs: u64, rhs: u64, granularity: u8, width: u8) -> u64 {
        let elements = width / granularity;
        let element_mask = (1u64 << granularity) - 1;
        let mut output = 0u64;
        for element in 0..elements {
            let shift = u32::from(element * granularity);
            let index = (rhs >> shift) & element_mask;
            if index < u64::from(elements) {
                output |= ((lhs >> (index * u64::from(granularity))) & element_mask) << shift;
            }
        }
        output
    }

    fn aes_gf_multiply(mut lhs: u8, mut rhs: u8) -> u8 {
        let mut result = 0u8;
        for _ in 0..8 {
            if rhs & 1 != 0 {
                result ^= lhs;
            }
            let high = lhs & 0x80;
            lhs <<= 1;
            if high != 0 {
                lhs ^= 0x1b;
            }
            rhs >>= 1;
        }
        result
    }

    fn aes_sbox(value: u8) -> u8 {
        let inverse = if value == 0 {
            0
        } else {
            let mut result = 1u8;
            let mut base = value;
            let mut exponent = 254u8;
            while exponent != 0 {
                if exponent & 1 != 0 {
                    result = aes_gf_multiply(result, base);
                }
                base = aes_gf_multiply(base, base);
                exponent >>= 1;
            }
            result
        };
        inverse
            ^ inverse.rotate_left(1)
            ^ inverse.rotate_left(2)
            ^ inverse.rotate_left(3)
            ^ inverse.rotate_left(4)
            ^ 0x63
    }

    fn aes_inverse_sbox(value: u8) -> u8 {
        (0u16..=255)
            .find(|candidate| aes_sbox(*candidate as u8) == value)
            .expect("AES S-box must be bijective") as u8
    }

    fn aes_mix_column(column: u32) -> u32 {
        let byte = |index: u32| ((column >> (8 * index)) & 0xff) as u8;
        let mix = |b0: u32, b1: u32, b2: u32, b3: u32| {
            byte(b3) ^ byte(b2) ^ aes_gf_multiply(byte(b1), 3) ^ aes_gf_multiply(byte(b0), 2)
        };
        (u32::from(mix(3, 0, 1, 2)) << 24)
            | (u32::from(mix(2, 3, 0, 1)) << 16)
            | (u32::from(mix(1, 2, 3, 0)) << 8)
            | u32::from(mix(0, 1, 2, 3))
    }

    fn aes_inverse_mix_column(column: u32) -> u32 {
        let byte = |index: u32| ((column >> (8 * index)) & 0xff) as u8;
        let mix = |b0: u32, b1: u32, b2: u32, b3: u32| {
            aes_gf_multiply(byte(b3), 0x9)
                ^ aes_gf_multiply(byte(b2), 0xd)
                ^ aes_gf_multiply(byte(b1), 0xb)
                ^ aes_gf_multiply(byte(b0), 0xe)
        };
        (u32::from(mix(3, 0, 1, 2)) << 24)
            | (u32::from(mix(2, 3, 0, 1)) << 16)
            | (u32::from(mix(1, 2, 3, 0)) << 8)
            | u32::from(mix(0, 1, 2, 3))
    }

    fn aes_shift_rows_low(lhs: u64, rhs: u64) -> u64 {
        (((lhs >> 24) & 0xff) << 56)
            | (((rhs >> 48) & 0xff) << 48)
            | (((rhs >> 8) & 0xff) << 40)
            | (((lhs >> 32) & 0xff) << 32)
            | (((rhs >> 56) & 0xff) << 24)
            | (((rhs >> 16) & 0xff) << 16)
            | (((lhs >> 40) & 0xff) << 8)
            | (lhs & 0xff)
    }

    fn aes_inverse_shift_rows_low(lhs: u64, rhs: u64) -> u64 {
        (((rhs >> 24) & 0xff) << 56)
            | (((rhs >> 48) & 0xff) << 48)
            | (((lhs >> 8) & 0xff) << 40)
            | (((lhs >> 32) & 0xff) << 32)
            | (((lhs >> 56) & 0xff) << 24)
            | (((rhs >> 16) & 0xff) << 16)
            | (((rhs >> 40) & 0xff) << 8)
            | (lhs & 0xff)
    }

    fn aes_substitute_bytes(value: u64, inverse: bool) -> u64 {
        let mut result = 0u64;
        for index in 0..8u32 {
            let byte = ((value >> (8 * index)) & 0xff) as u8;
            let substituted = if inverse {
                aes_inverse_sbox(byte)
            } else {
                aes_sbox(byte)
            };
            result |= u64::from(substituted) << (8 * index);
        }
        result
    }

    fn aes_mix_columns_64(value: u64, inverse: bool) -> u64 {
        let low = value as u32;
        let high = (value >> 32) as u32;
        let transform = if inverse {
            aes_inverse_mix_column
        } else {
            aes_mix_column
        };
        u64::from(transform(low)) | (u64::from(transform(high)) << 32)
    }

    const SM4_SBOX: [u8; 256] = [
        0xd6, 0x90, 0xe9, 0xfe, 0xcc, 0xe1, 0x3d, 0xb7, 0x16, 0xb6, 0x14, 0xc2, 0x28, 0xfb, 0x2c,
        0x05, 0x2b, 0x67, 0x9a, 0x76, 0x2a, 0xbe, 0x04, 0xc3, 0xaa, 0x44, 0x13, 0x26, 0x49, 0x86,
        0x06, 0x99, 0x9c, 0x42, 0x50, 0xf4, 0x91, 0xef, 0x98, 0x7a, 0x33, 0x54, 0x0b, 0x43, 0xed,
        0xcf, 0xac, 0x62, 0xe4, 0xb3, 0x1c, 0xa9, 0xc9, 0x08, 0xe8, 0x95, 0x80, 0xdf, 0x94, 0xfa,
        0x75, 0x8f, 0x3f, 0xa6, 0x47, 0x07, 0xa7, 0xfc, 0xf3, 0x73, 0x17, 0xba, 0x83, 0x59, 0x3c,
        0x19, 0xe6, 0x85, 0x4f, 0xa8, 0x68, 0x6b, 0x81, 0xb2, 0x71, 0x64, 0xda, 0x8b, 0xf8, 0xeb,
        0x0f, 0x4b, 0x70, 0x56, 0x9d, 0x35, 0x1e, 0x24, 0x0e, 0x5e, 0x63, 0x58, 0xd1, 0xa2, 0x25,
        0x22, 0x7c, 0x3b, 0x01, 0x21, 0x78, 0x87, 0xd4, 0x00, 0x46, 0x57, 0x9f, 0xd3, 0x27, 0x52,
        0x4c, 0x36, 0x02, 0xe7, 0xa0, 0xc4, 0xc8, 0x9e, 0xea, 0xbf, 0x8a, 0xd2, 0x40, 0xc7, 0x38,
        0xb5, 0xa3, 0xf7, 0xf2, 0xce, 0xf9, 0x61, 0x15, 0xa1, 0xe0, 0xae, 0x5d, 0xa4, 0x9b, 0x34,
        0x1a, 0x55, 0xad, 0x93, 0x32, 0x30, 0xf5, 0x8c, 0xb1, 0xe3, 0x1d, 0xf6, 0xe2, 0x2e, 0x82,
        0x66, 0xca, 0x60, 0xc0, 0x29, 0x23, 0xab, 0x0d, 0x53, 0x4e, 0x6f, 0xd5, 0xdb, 0x37, 0x45,
        0xde, 0xfd, 0x8e, 0x2f, 0x03, 0xff, 0x6a, 0x72, 0x6d, 0x6c, 0x5b, 0x51, 0x8d, 0x1b, 0xaf,
        0x92, 0xbb, 0xdd, 0xbc, 0x7f, 0x11, 0xd9, 0x5c, 0x41, 0x1f, 0x10, 0x5a, 0xd8, 0x0a, 0xc1,
        0x31, 0x88, 0xa5, 0xcd, 0x7b, 0xbd, 0x2d, 0x74, 0xd0, 0x12, 0xb8, 0xe5, 0xb4, 0xb0, 0x89,
        0x69, 0x97, 0x4a, 0x0c, 0x96, 0x77, 0x7e, 0x65, 0xb9, 0xf1, 0x09, 0xc5, 0x6e, 0xc6, 0x84,
        0x18, 0xf0, 0x7d, 0xec, 0x3a, 0xdc, 0x4d, 0x20, 0x79, 0xee, 0x5f, 0x3e, 0xd7, 0xcb, 0x39,
        0x48,
    ];

    fn directed_cipher_result(
        lhs: u64,
        rhs: u64,
        operation: IntegerCryptoOperation,
        width: u8,
        immediate: Option<u8>,
    ) -> u64 {
        let word = |value: u32| sign_extend_word(value, width);
        match operation {
            IntegerCryptoOperation::Aes32DecryptSubBytes
            | IntegerCryptoOperation::Aes32DecryptMixColumns
            | IntegerCryptoOperation::Aes32EncryptSubBytes
            | IntegerCryptoOperation::Aes32EncryptMixColumns => {
                assert_eq!(width, 32);
                let byte_select = immediate.expect("AES32 operation requires bs");
                let selected = ((rhs as u32 >> (8 * byte_select)) & 0xff) as u8;
                let decrypt = matches!(
                    operation,
                    IntegerCryptoOperation::Aes32DecryptSubBytes
                        | IntegerCryptoOperation::Aes32DecryptMixColumns
                );
                let substituted = if decrypt {
                    aes_inverse_sbox(selected)
                } else {
                    aes_sbox(selected)
                };
                let partial = match operation {
                    IntegerCryptoOperation::Aes32DecryptSubBytes
                    | IntegerCryptoOperation::Aes32EncryptSubBytes => u32::from(substituted),
                    IntegerCryptoOperation::Aes32DecryptMixColumns => {
                        (u32::from(aes_gf_multiply(substituted, 0xb)) << 24)
                            | (u32::from(aes_gf_multiply(substituted, 0xd)) << 16)
                            | (u32::from(aes_gf_multiply(substituted, 0x9)) << 8)
                            | u32::from(aes_gf_multiply(substituted, 0xe))
                    }
                    IntegerCryptoOperation::Aes32EncryptMixColumns => {
                        (u32::from(aes_gf_multiply(substituted, 3)) << 24)
                            | (u32::from(substituted) << 16)
                            | (u32::from(substituted) << 8)
                            | u32::from(aes_gf_multiply(substituted, 2))
                    }
                    _ => unreachable!(),
                };
                word(partial.rotate_left(u32::from(8 * byte_select)) ^ lhs as u32)
            }
            IntegerCryptoOperation::Aes64DecryptSubBytes
            | IntegerCryptoOperation::Aes64DecryptMixColumns
            | IntegerCryptoOperation::Aes64EncryptSubBytes
            | IntegerCryptoOperation::Aes64EncryptMixColumns => {
                assert_eq!(width, 64);
                let decrypt = matches!(
                    operation,
                    IntegerCryptoOperation::Aes64DecryptSubBytes
                        | IntegerCryptoOperation::Aes64DecryptMixColumns
                );
                let shifted = if decrypt {
                    aes_inverse_shift_rows_low(lhs, rhs)
                } else {
                    aes_shift_rows_low(lhs, rhs)
                };
                let substituted = aes_substitute_bytes(shifted, decrypt);
                if matches!(
                    operation,
                    IntegerCryptoOperation::Aes64DecryptMixColumns
                        | IntegerCryptoOperation::Aes64EncryptMixColumns
                ) {
                    aes_mix_columns_64(substituted, decrypt)
                } else {
                    substituted
                }
            }
            IntegerCryptoOperation::Aes64InverseMixColumns => {
                assert_eq!(width, 64);
                aes_mix_columns_64(lhs, true)
            }
            IntegerCryptoOperation::Aes64KeySchedule1 => {
                assert_eq!(width, 64);
                let round_number = immediate.expect("AES64KS1I requires rnum");
                let round_constants =
                    [0x01u8, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];
                let mut temp = (lhs >> 32) as u32;
                let round_constant = if round_number == 10 {
                    0
                } else {
                    temp = temp.rotate_right(8);
                    round_constants[usize::from(round_number)]
                };
                let mut substituted = 0u32;
                for index in 0..4u32 {
                    substituted |=
                        u32::from(aes_sbox(((temp >> (8 * index)) & 0xff) as u8)) << (8 * index);
                }
                substituted ^= u32::from(round_constant);
                u64::from(substituted) | (u64::from(substituted) << 32)
            }
            IntegerCryptoOperation::Aes64KeySchedule2 => {
                assert_eq!(width, 64);
                let lhs_high = (lhs >> 32) as u32;
                let rhs_low = rhs as u32;
                let rhs_high = (rhs >> 32) as u32;
                let result_low = lhs_high ^ rhs_low;
                let result_high = result_low ^ rhs_high;
                u64::from(result_low) | (u64::from(result_high) << 32)
            }
            IntegerCryptoOperation::Sm4EncryptRound | IntegerCryptoOperation::Sm4KeySchedule => {
                let byte_select = immediate.expect("SM4 operation requires bs");
                let selected = ((rhs as u32 >> (8 * byte_select)) & 0xff) as usize;
                let substituted = u32::from(SM4_SBOX[selected]);
                let linear = if operation == IntegerCryptoOperation::Sm4EncryptRound {
                    substituted
                        ^ (substituted << 8)
                        ^ (substituted << 2)
                        ^ (substituted << 18)
                        ^ ((substituted & 0x3f) << 26)
                        ^ ((substituted & 0xc0) << 10)
                } else {
                    substituted
                        ^ ((substituted & 0x07) << 29)
                        ^ ((substituted & 0xfe) << 7)
                        ^ ((substituted & 0x01) << 23)
                        ^ ((substituted & 0xf8) << 13)
                };
                word(linear.rotate_left(u32::from(8 * byte_select)) ^ lhs as u32)
            }
            _ => unreachable!("non-cipher operation passed to cipher result model"),
        }
    }

    fn directed_crypto_result(
        lhs: u64,
        rhs: u64,
        operation: IntegerCryptoOperation,
        width: u8,
        immediate: Option<u8>,
    ) -> u64 {
        let mask = if width == 64 {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        };
        let lhs = lhs & mask;
        let rhs = rhs & mask;
        let word_lhs = lhs as u32;
        let word = |value: u32| sign_extend_word(value, width);
        match operation {
            IntegerCryptoOperation::Pack => {
                let half = width / 2;
                let half_mask = (1u64 << half) - 1;
                (lhs & half_mask) | ((rhs & half_mask) << half)
            }
            IntegerCryptoOperation::PackBytes => (lhs & 0xff) | ((rhs & 0xff) << 8),
            IntegerCryptoOperation::PackWord => {
                word(((lhs & 0xffff) | ((rhs & 0xffff) << 16)) as u32)
            }
            IntegerCryptoOperation::CrossbarNibbles => directed_xperm_result(lhs, rhs, 4, width),
            IntegerCryptoOperation::CrossbarBytes => directed_xperm_result(lhs, rhs, 8, width),
            IntegerCryptoOperation::Sha256Sigma0 => {
                word(word_lhs.rotate_right(7) ^ word_lhs.rotate_right(18) ^ (word_lhs >> 3))
            }
            IntegerCryptoOperation::Sha256Sigma1 => {
                word(word_lhs.rotate_right(17) ^ word_lhs.rotate_right(19) ^ (word_lhs >> 10))
            }
            IntegerCryptoOperation::Sha256Sum0 => word(
                word_lhs.rotate_right(2) ^ word_lhs.rotate_right(13) ^ word_lhs.rotate_right(22),
            ),
            IntegerCryptoOperation::Sha256Sum1 => word(
                word_lhs.rotate_right(6) ^ word_lhs.rotate_right(11) ^ word_lhs.rotate_right(25),
            ),
            IntegerCryptoOperation::Sha512Sigma0 => {
                lhs.rotate_right(1) ^ lhs.rotate_right(8) ^ (lhs >> 7)
            }
            IntegerCryptoOperation::Sha512Sigma1 => {
                lhs.rotate_right(19) ^ lhs.rotate_right(61) ^ (lhs >> 6)
            }
            IntegerCryptoOperation::Sha512Sum0 => {
                lhs.rotate_right(28) ^ lhs.rotate_right(34) ^ lhs.rotate_right(39)
            }
            IntegerCryptoOperation::Sha512Sum1 => {
                lhs.rotate_right(14) ^ lhs.rotate_right(18) ^ lhs.rotate_right(41)
            }
            IntegerCryptoOperation::Sha512Sigma0High => {
                word(((lhs >> 1) ^ (lhs >> 7) ^ (lhs >> 8) ^ (rhs << 31) ^ (rhs << 24)) as u32)
            }
            IntegerCryptoOperation::Sha512Sigma0Low => word(
                ((lhs >> 1) ^ (lhs >> 7) ^ (lhs >> 8) ^ (rhs << 31) ^ (rhs << 25) ^ (rhs << 24))
                    as u32,
            ),
            IntegerCryptoOperation::Sha512Sigma1High => {
                word(((lhs << 3) ^ (lhs >> 6) ^ (lhs >> 19) ^ (rhs >> 29) ^ (rhs << 13)) as u32)
            }
            IntegerCryptoOperation::Sha512Sigma1Low => word(
                ((lhs << 3) ^ (lhs >> 6) ^ (lhs >> 19) ^ (rhs >> 29) ^ (rhs << 26) ^ (rhs << 13))
                    as u32,
            ),
            IntegerCryptoOperation::Sha512Sum0Pair => word(
                ((lhs << 25) ^ (lhs << 30) ^ (lhs >> 28) ^ (rhs >> 7) ^ (rhs >> 2) ^ (rhs << 4))
                    as u32,
            ),
            IntegerCryptoOperation::Sha512Sum1Pair => word(
                ((lhs << 23) ^ (lhs >> 14) ^ (lhs >> 18) ^ (rhs >> 9) ^ (rhs << 18) ^ (rhs << 14))
                    as u32,
            ),
            IntegerCryptoOperation::Sm3P0 => {
                word(word_lhs ^ word_lhs.rotate_left(9) ^ word_lhs.rotate_left(17))
            }
            IntegerCryptoOperation::Sm3P1 => {
                word(word_lhs ^ word_lhs.rotate_left(15) ^ word_lhs.rotate_left(23))
            }
            IntegerCryptoOperation::Aes32DecryptSubBytes
            | IntegerCryptoOperation::Aes32DecryptMixColumns
            | IntegerCryptoOperation::Aes32EncryptSubBytes
            | IntegerCryptoOperation::Aes32EncryptMixColumns
            | IntegerCryptoOperation::Aes64DecryptSubBytes
            | IntegerCryptoOperation::Aes64DecryptMixColumns
            | IntegerCryptoOperation::Aes64EncryptSubBytes
            | IntegerCryptoOperation::Aes64EncryptMixColumns
            | IntegerCryptoOperation::Aes64InverseMixColumns
            | IntegerCryptoOperation::Aes64KeySchedule1
            | IntegerCryptoOperation::Aes64KeySchedule2
            | IntegerCryptoOperation::Sm4EncryptRound
            | IntegerCryptoOperation::Sm4KeySchedule => {
                directed_cipher_result(lhs, rhs, operation, width, immediate)
            }
        }
    }

    fn assert_crypto_register_relationship(
        instruction: &RiscvInstruction,
        relationship: IntegerCryptoRegisterScenario,
    ) {
        let operands = instruction.register_operands();
        let register = |name: &str| {
            operands
                .iter()
                .find(|operand| operand.name == name)
                .unwrap_or_else(|| panic!("missing crypto operand {name}"))
                .register
                .physical_number
        };
        let xs1 = register("xs1");
        let xd = register("xd");
        match relationship {
            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination => {
                assert!(xs1 != 0 && xd != 0 && xs1 != xd)
            }
            IntegerCryptoRegisterScenario::UnarySourceAliasesDestination => {
                assert_eq!(xs1, xd);
                assert_ne!(xs1, 0);
            }
            IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister => {
                assert_eq!(xs1, 0);
                assert_ne!(xd, 0);
            }
            relationship => {
                let xs2 = register("xs2");
                match relationship {
                    IntegerCryptoRegisterScenario::BinaryAllDistinct => {
                        assert!(xs1 != 0 && xs2 != 0 && xd != 0);
                        assert!(xs1 != xs2 && xs1 != xd && xs2 != xd);
                    }
                    IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource1 => {
                        assert_eq!(xd, xs1);
                        assert_ne!(xd, xs2);
                    }
                    IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource2 => {
                        assert_eq!(xd, xs2);
                        assert_ne!(xd, xs1);
                    }
                    IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct => {
                        assert_eq!(xs1, xs2);
                        assert_ne!(xs1, xd);
                    }
                    IntegerCryptoRegisterScenario::BinaryAllAlias => {
                        assert_eq!(xs1, xs2);
                        assert_eq!(xs1, xd);
                    }
                    IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister => {
                        assert_eq!(xs1, 0);
                        assert!(xs2 != 0 && xd != 0 && xs2 != xd);
                    }
                    IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister => {
                        assert_eq!(xs2, 0);
                        assert!(xs1 != 0 && xd != 0 && xs1 != xd);
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    #[test]
    fn scalar_crypto_scenarios_cover_exact_values_results_and_register_relationships() {
        let scenarios = [
            IntegerCryptoScenario::Zero,
            IntegerCryptoScenario::AllOnes,
            IntegerCryptoScenario::AlternatingBits,
            IntegerCryptoScenario::LeastSignificantOne,
            IntegerCryptoScenario::MostSignificantOne,
            IntegerCryptoScenario::EqualNonzero,
            IntegerCryptoScenario::PackHalfwordBoundaries,
            IntegerCryptoScenario::PackByteBoundaries,
            IntegerCryptoScenario::XpermIdentity,
            IntegerCryptoScenario::XpermReverse,
            IntegerCryptoScenario::XpermOutOfRange,
            IntegerCryptoScenario::HashKnownPattern,
            IntegerCryptoScenario::WordHighBitsNoise,
            IntegerCryptoScenario::Sha512CrossWord,
        ];
        let relationships = [
            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination,
            IntegerCryptoRegisterScenario::UnarySourceAliasesDestination,
            IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister,
            IntegerCryptoRegisterScenario::BinaryAllDistinct,
            IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource1,
            IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource2,
            IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct,
            IntegerCryptoRegisterScenario::BinaryAllAlias,
            IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister,
            IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister,
        ];
        let (common_operations, rv32_operations, rv64_operations) = crypto_operation_cases();
        let mut rng = StdRng::seed_from_u64(0x4352_5950_544f_4d58);
        let mut generated = 0usize;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mut operations = common_operations.clone();
            if profile.xlen == XLen::X32 {
                operations.extend(rv32_operations.iter().copied());
            } else {
                operations.extend(rv64_operations.iter().copied());
            }
            for (mnemonic, operation) in operations {
                for scenario in scenarios.iter().copied().filter(|scenario| {
                    crypto_scenario_is_compatible_for_test(*scenario, operation, profile)
                }) {
                    let (lhs, rhs) =
                        directed_crypto_operands(scenario, operation, profile.xlen_bits());
                    for relationship in relationships.iter().copied() {
                        let unary_relationship = matches!(
                            relationship,
                            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination
                                | IntegerCryptoRegisterScenario::UnarySourceAliasesDestination
                                | IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister
                        );
                        if unary_relationship != crypto_operation_is_unary(operation)
                            || (relationship
                                == IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister
                                && lhs != 0)
                            || (relationship
                                == IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister
                                && lhs != 0)
                            || (relationship
                                == IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister
                                && rhs != 0)
                            || (matches!(
                                relationship,
                                IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct
                                    | IntegerCryptoRegisterScenario::BinaryAllAlias
                            ) && lhs != rhs)
                        {
                            continue;
                        }
                        let mut config = test_random_config();
                        config.isa_profile = profile;
                        config.scalar_integer_execution_config.crypto_scenarios = vec![scenario];
                        config
                            .scalar_integer_execution_config
                            .crypto_register_scenarios = vec![relationship];
                        config.register_operand_config.integer_register_number_range = (0, 12);
                        let asm = if crypto_operation_is_unary(operation) {
                            format!("{mnemonic} x10, x11")
                        } else {
                            format!("{mnemonic} x10, x11, x12")
                        };
                        let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "build {context:?} {mnemonic} {scenario:?} {relationship:?}: {error}"
                                )
                            });
                        assert_eq!(
                            sequence.instruction.sequence_integer_crypto_operation(),
                            Some(operation)
                        );
                        let (_, generated_lhs) = directed_integer_source_bits(&sequence, "xs1");
                        assert_eq!(generated_lhs, lhs);
                        if !crypto_operation_is_unary(operation) {
                            let (_, generated_rhs) = directed_integer_source_bits(&sequence, "xs2");
                            assert_eq!(generated_rhs, rhs);
                        }
                        assert_crypto_register_relationship(&sequence.instruction, relationship);
                        let _ =
                            directed_crypto_result(lhs, rhs, operation, profile.xlen_bits(), None);
                        assert_sequence_roundtrip_with_context(&sequence, context);
                        generated += 1;
                    }
                }
            }
        }
        assert_eq!(generated, 701);
    }

    #[test]
    fn scalar_aes_sm4_scenarios_cover_every_immediate_value_and_register_relationship() {
        assert_eq!(aes_sbox(0x00), 0x63);
        assert_eq!(aes_sbox(0xff), 0x16);
        assert_eq!(aes_inverse_sbox(0x63), 0x00);
        assert_eq!(aes_inverse_sbox(0x16), 0xff);
        assert_eq!(SM4_SBOX[0x00], 0xd6);
        assert_eq!(SM4_SBOX[0xff], 0x48);

        let scenarios = [
            IntegerCryptoScenario::Zero,
            IntegerCryptoScenario::AllOnes,
            IntegerCryptoScenario::AlternatingBits,
            IntegerCryptoScenario::LeastSignificantOne,
            IntegerCryptoScenario::MostSignificantOne,
            IntegerCryptoScenario::EqualNonzero,
            IntegerCryptoScenario::CipherKnownPattern,
            IntegerCryptoScenario::ByteSelectDistinct,
            IntegerCryptoScenario::AesKeyScheduleKnownPattern,
            IntegerCryptoScenario::WordHighBitsNoise,
        ];
        let relationships = [
            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination,
            IntegerCryptoRegisterScenario::UnarySourceAliasesDestination,
            IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister,
            IntegerCryptoRegisterScenario::BinaryAllDistinct,
            IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource1,
            IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource2,
            IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct,
            IntegerCryptoRegisterScenario::BinaryAllAlias,
            IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister,
            IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister,
        ];
        let (common_operations, rv32_operations, rv64_operations) = cipher_operation_cases();
        let mut rng = StdRng::seed_from_u64(0x4349_5048_4552_4d58);
        let mut generated = 0usize;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mut operations = common_operations.clone();
            if profile.xlen == XLen::X32 {
                operations.extend(rv32_operations.iter().copied());
            } else {
                operations.extend(rv64_operations.iter().copied());
            }
            for (mnemonic, operation) in operations {
                let immediates = if crypto_operation_uses_byte_select(operation) {
                    (0u8..=3).map(Some).collect::<Vec<_>>()
                } else if crypto_operation_uses_aes_round_number(operation) {
                    (0u8..=10).map(Some).collect::<Vec<_>>()
                } else {
                    vec![None]
                };
                for scenario in scenarios.iter().copied().filter(|scenario| {
                    crypto_scenario_is_compatible_for_test(*scenario, operation, profile)
                }) {
                    let (lhs, rhs) =
                        directed_crypto_operands(scenario, operation, profile.xlen_bits());
                    for relationship in relationships.iter().copied() {
                        let unary_relationship = matches!(
                            relationship,
                            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination
                                | IntegerCryptoRegisterScenario::UnarySourceAliasesDestination
                                | IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister
                        );
                        if unary_relationship != crypto_operation_is_unary(operation)
                            || (relationship
                                == IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister
                                && lhs != 0)
                            || (relationship
                                == IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister
                                && lhs != 0)
                            || (relationship
                                == IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister
                                && rhs != 0)
                            || (matches!(
                                relationship,
                                IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct
                                    | IntegerCryptoRegisterScenario::BinaryAllAlias
                            ) && lhs != rhs)
                        {
                            continue;
                        }
                        for immediate in immediates.iter().copied() {
                            let mut config = test_random_config();
                            config.isa_profile = profile;
                            config.scalar_integer_execution_config.crypto_scenarios =
                                vec![scenario];
                            config
                                .scalar_integer_execution_config
                                .crypto_register_scenarios = vec![relationship];
                            if let Some(immediate) = immediate {
                                if crypto_operation_uses_byte_select(operation) {
                                    config
                                        .scalar_integer_execution_config
                                        .crypto_byte_select_values = vec![immediate];
                                } else {
                                    config
                                        .scalar_integer_execution_config
                                        .aes_key_schedule_round_numbers = vec![immediate];
                                }
                            }
                            config.register_operand_config.integer_register_number_range = (0, 12);
                            let asm = match (crypto_operation_is_unary(operation), immediate) {
                                (true, Some(immediate)) => {
                                    format!("{mnemonic} x10, x11, {immediate}")
                                }
                                (true, None) => format!("{mnemonic} x10, x11"),
                                (false, Some(immediate)) => {
                                    format!("{mnemonic} x10, x11, x12, {immediate}")
                                }
                                (false, None) => format!("{mnemonic} x10, x11, x12"),
                            };
                            let instruction =
                                RiscvInstruction::decode_asm_with_context(&asm, context)
                                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                            let sequence =
                                build_instruction_sequence(instruction, &mut rng, &config)
                                    .unwrap_or_else(|error| {
                                        panic!(
                                            "build {context:?} {mnemonic} {scenario:?} {relationship:?} immediate={immediate:?}: {error}"
                                        )
                                    });
                            assert_eq!(
                                sequence.instruction.sequence_integer_crypto_operation(),
                                Some(operation)
                            );
                            assert_eq!(
                                sequence.instruction.sequence_integer_crypto_immediate(),
                                immediate
                            );
                            let (_, generated_lhs) = directed_integer_source_bits(&sequence, "xs1");
                            assert_eq!(generated_lhs, lhs);
                            if !crypto_operation_is_unary(operation) {
                                let (_, generated_rhs) =
                                    directed_integer_source_bits(&sequence, "xs2");
                                assert_eq!(generated_rhs, rhs);
                            }
                            assert_crypto_register_relationship(
                                &sequence.instruction,
                                relationship,
                            );
                            let _ = directed_crypto_result(
                                lhs,
                                rhs,
                                operation,
                                profile.xlen_bits(),
                                immediate,
                            );
                            assert_sequence_roundtrip_with_context(&sequence, context);
                            generated += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(generated, 1374);
    }

    #[test]
    fn scalar_crypto_scenarios_reject_incompatible_partial_duplicate_and_unsatisfiable_domains() {
        let mut rng = StdRng::seed_from_u64(0x4352_5950_5445_5252);
        for (context, asm, scenario, relationship, register_range) in [
            (
                IsaDecodeContext::RV64,
                "sha256sig0 x10, x11",
                IntegerCryptoScenario::PackHalfwordBoundaries,
                IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination,
                (0, 12),
            ),
            (
                IsaDecodeContext::RV64,
                "pack x10, x11, x12",
                IntegerCryptoScenario::HashKnownPattern,
                IntegerCryptoRegisterScenario::BinaryAllDistinct,
                (0, 12),
            ),
            (
                IsaDecodeContext::RV64,
                "xperm4 x10, x11, x12",
                IntegerCryptoScenario::XpermOutOfRange,
                IntegerCryptoRegisterScenario::BinaryAllDistinct,
                (0, 12),
            ),
            (
                IsaDecodeContext::RV64,
                "sm3p0 x10, x11",
                IntegerCryptoScenario::AllOnes,
                IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister,
                (0, 12),
            ),
            (
                IsaDecodeContext::RV32,
                "sha512sum0r x10, x11, x12",
                IntegerCryptoScenario::Sha512CrossWord,
                IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination,
                (0, 12),
            ),
            (
                IsaDecodeContext::RV32,
                "packh x10, x11, x12",
                IntegerCryptoScenario::PackByteBoundaries,
                IntegerCryptoRegisterScenario::BinaryAllDistinct,
                (1, 2),
            ),
        ] {
            let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config.isa_profile = match context {
                IsaDecodeContext::RV32 => IsaProfile::rv32(),
                IsaDecodeContext::RV64 => IsaProfile::rv64(),
            };
            config.scalar_integer_execution_config.crypto_scenarios = vec![scenario];
            config
                .scalar_integer_execution_config
                .crypto_register_scenarios = vec![relationship];
            config.register_operand_config.integer_register_number_range = register_range;
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("incompatible crypto domain must fail without fallback");
            assert!(
                error
                    .to_string()
                    .contains("cannot realize configured crypto"),
                "{error}"
            );
        }

        let instruction = RiscvInstruction::decode_asm_with_context(
            "sha512sig0 x10, x11",
            IsaDecodeContext::RV64,
        )
        .expect("decode SHA512SIG0");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.crypto_scenarios =
            vec![IntegerCryptoScenario::HashKnownPattern];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("one-sided crypto configuration must fail");
        assert!(error.to_string().contains("must either both be nonempty"));

        let instruction = RiscvInstruction::decode_asm_with_context(
            "xperm8 x10, x11, x12",
            IsaDecodeContext::RV64,
        )
        .expect("decode XPERM8");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.crypto_scenarios = vec![
            IntegerCryptoScenario::XpermReverse,
            IntegerCryptoScenario::XpermReverse,
        ];
        config
            .scalar_integer_execution_config
            .crypto_register_scenarios = vec![IntegerCryptoRegisterScenario::BinaryAllDistinct];
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("duplicate crypto scenarios must fail");
        assert!(
            error
                .to_string()
                .contains("crypto_scenarios contains duplicate")
        );

        let instruction =
            RiscvInstruction::decode_asm_with_context("sm3p1 x10, x11", IsaDecodeContext::RV64)
                .expect("decode SM3P1");
        let sequence = build_instruction_sequence(instruction, &mut rng, &RandomConfig::default())
            .expect("both empty crypto domains are an explicit opt-out");
        assert!(sequence.pre_instructions.is_empty());
        assert_eq!(
            sequence.instruction.sequence_integer_crypto_operation(),
            Some(IntegerCryptoOperation::Sm3P1)
        );
    }

    #[test]
    fn scalar_aes_sm4_immediate_domains_reject_missing_reserved_duplicate_and_incompatible_values()
    {
        let mut rng = StdRng::seed_from_u64(0x4349_5048_4552_4552);
        let directed_config = |profile: IsaProfile| {
            let mut config = test_random_config();
            config.isa_profile = profile;
            config.scalar_integer_execution_config.crypto_scenarios =
                vec![IntegerCryptoScenario::CipherKnownPattern];
            config
                .scalar_integer_execution_config
                .crypto_register_scenarios = vec![IntegerCryptoRegisterScenario::BinaryAllDistinct];
            config
        };

        let aes32 = RiscvInstruction::decode_asm_with_context(
            "aes32esi x10, x11, x12, 0",
            IsaDecodeContext::RV32,
        )
        .expect("decode AES32ESI");
        let error = build_instruction_sequence(
            aes32.clone(),
            &mut rng,
            &directed_config(IsaProfile::rv32()),
        )
        .expect_err("directed AES32 must not retain an unconstrained random bs");
        assert!(
            error
                .to_string()
                .contains("requires nonempty crypto_byte_select_values")
        );

        let aes64ks1i = RiscvInstruction::decode_asm_with_context(
            "aes64ks1i x10, x11, 0",
            IsaDecodeContext::RV64,
        )
        .expect("decode AES64KS1I");
        let mut unary_config = test_random_config();
        unary_config.isa_profile = IsaProfile::rv64();
        unary_config
            .scalar_integer_execution_config
            .crypto_scenarios = vec![IntegerCryptoScenario::AesKeyScheduleKnownPattern];
        unary_config
            .scalar_integer_execution_config
            .crypto_register_scenarios =
            vec![IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination];
        let error = build_instruction_sequence(aes64ks1i.clone(), &mut rng, &unary_config)
            .expect_err("directed AES64KS1I must not retain an unconstrained random rnum");
        assert!(
            error
                .to_string()
                .contains("requires nonempty aes_key_schedule_round_numbers")
        );

        for (instruction, config, expected) in [
            {
                let mut config = directed_config(IsaProfile::rv32());
                config
                    .scalar_integer_execution_config
                    .crypto_byte_select_values = vec![4];
                (
                    aes32.clone(),
                    config,
                    "must contain only 2-bit bs encodings 0..=3",
                )
            },
            {
                let mut config = unary_config.clone();
                config
                    .scalar_integer_execution_config
                    .aes_key_schedule_round_numbers = vec![11];
                (
                    aes64ks1i.clone(),
                    config,
                    "must contain only AES64KS1I rnum encodings 0..=10",
                )
            },
            {
                let mut config = directed_config(IsaProfile::rv32());
                config
                    .scalar_integer_execution_config
                    .crypto_byte_select_values = vec![2, 2];
                (
                    aes32.clone(),
                    config,
                    "crypto_byte_select_values contains duplicate",
                )
            },
            {
                let mut config = unary_config.clone();
                config
                    .scalar_integer_execution_config
                    .aes_key_schedule_round_numbers = vec![10, 10];
                (
                    aes64ks1i.clone(),
                    config,
                    "aes_key_schedule_round_numbers contains duplicate",
                )
            },
        ] {
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("invalid crypto immediate domain must fail before generation");
            assert!(error.to_string().contains(expected), "{error}");
        }

        let aes64es = RiscvInstruction::decode_asm_with_context(
            "aes64es x10, x11, x12",
            IsaDecodeContext::RV64,
        )
        .expect("decode AES64ES");
        let mut incompatible = directed_config(IsaProfile::rv64());
        incompatible
            .scalar_integer_execution_config
            .crypto_scenarios = vec![IntegerCryptoScenario::ByteSelectDistinct];
        let error = build_instruction_sequence(aes64es, &mut rng, &incompatible)
            .expect_err("byte-select-only scenario must not fall back on AES64ES");
        assert!(
            error
                .to_string()
                .contains("cannot realize configured crypto")
        );
    }

    #[test]
    fn multiply_scenarios_reject_incompatible_or_unsatisfiable_requests() {
        let mut rng = StdRng::seed_from_u64(0x4d55_4c45_5252_4f52);
        for (asm, scenario) in [
            (
                "mulhu x13, x14, x15",
                IntegerMultiplyScenario::SignedMinSquared,
            ),
            (
                "mulh x13, x14, x15",
                IntegerMultiplyScenario::UnsignedMaxSquared,
            ),
            (
                "mul x13, x14, x15",
                IntegerMultiplyScenario::WordHighBitsNoise,
            ),
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config.scalar_integer_execution_config.multiply_scenarios = vec![scenario];
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("incompatible multiply scenario must fail");
            assert!(
                error
                    .to_string()
                    .contains("contains no scenario compatible")
            );
        }

        let instruction =
            RiscvInstruction::decode_asm_with_context("mulh x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode MULH");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.multiply_scenarios =
            vec![IntegerMultiplyScenario::EqualNonzero];
        config.register_operand_config.integer_register_number_range = (0, 0);
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("equal nonzero multiply sources cannot use x0");
        assert!(error.to_string().contains("cannot assign xs1=0x3"));
    }

    #[test]
    fn add_sub_and_comparison_scenarios_reject_empty_legal_domains() {
        let mut rng = StdRng::seed_from_u64(0x4342_434d_5045_5252);
        for (asm, scenario) in [
            ("add x13, x14, x15", IntegerAddSubScenario::UnsignedBorrow),
            ("sub x13, x14, x15", IntegerAddSubScenario::UnsignedCarryOut),
            (
                "add x13, x14, x15",
                IntegerAddSubScenario::WordHighBitsNoise,
            ),
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let mut config = test_random_config();
            config.scalar_integer_execution_config.add_sub_scenarios = vec![scenario];
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("incompatible add/sub scenario must fail");
            assert!(
                error
                    .to_string()
                    .contains("contains no scenario compatible")
            );
        }

        let comparison =
            RiscvInstruction::decode_asm_with_context("slt x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode SLT");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.comparison_scenarios =
            vec![IntegerComparisonScenario::EqualNonzero];
        config.register_operand_config.integer_register_number_range = (0, 0);
        let error = build_instruction_sequence(comparison, &mut rng, &config)
            .expect_err("nonzero equal sources cannot be placed in x0");
        assert!(error.to_string().contains("cannot assign xs1=0x3"));

        let add =
            RiscvInstruction::decode_asm_with_context("add x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode ADD");
        let config = RandomConfig::default();
        let sequence = build_instruction_sequence(add, &mut rng, &config)
            .expect("empty directed lists are an explicit opt-out");
        assert!(sequence.pre_instructions.is_empty());
    }

    #[test]
    fn division_scenarios_construct_exact_cross_operand_relationships() {
        let signed_scenarios = vec![
            IntegerDivisionScenario::ZeroDividend,
            IntegerDivisionScenario::ZeroDivisor,
            IntegerDivisionScenario::EqualNonzero,
            IntegerDivisionScenario::DividendLessThanDivisor,
            IntegerDivisionScenario::UnitDivisor,
            IntegerDivisionScenario::NegativeOneDivisor,
            IntegerDivisionScenario::ExactMultiple,
            IntegerDivisionScenario::NonzeroRemainder,
            IntegerDivisionScenario::OppositeSigns,
            IntegerDivisionScenario::SignedOverflow,
            IntegerDivisionScenario::SignedExtremes,
            IntegerDivisionScenario::AlternatingBits,
        ];
        let unsigned_scenarios = vec![
            IntegerDivisionScenario::ZeroDividend,
            IntegerDivisionScenario::ZeroDivisor,
            IntegerDivisionScenario::EqualNonzero,
            IntegerDivisionScenario::DividendLessThanDivisor,
            IntegerDivisionScenario::UnitDivisor,
            IntegerDivisionScenario::ExactMultiple,
            IntegerDivisionScenario::NonzeroRemainder,
            IntegerDivisionScenario::UnsignedExtremes,
            IntegerDivisionScenario::AlternatingBits,
        ];
        let mut signed_word_scenarios = signed_scenarios.clone();
        signed_word_scenarios.push(IntegerDivisionScenario::WordHighBitsNoise);
        let mut unsigned_word_scenarios = unsigned_scenarios.clone();
        unsigned_word_scenarios.push(IntegerDivisionScenario::WordHighBitsNoise);
        let cases = vec![
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                &["div", "rem"][..],
                IntegerDivisionOperation::Signed,
                signed_scenarios.clone(),
            ),
            (
                IsaDecodeContext::RV32,
                IsaProfile::rv32(),
                &["divu", "remu"][..],
                IntegerDivisionOperation::Unsigned,
                unsigned_scenarios.clone(),
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                &["div", "rem"][..],
                IntegerDivisionOperation::Signed,
                signed_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                &["divu", "remu"][..],
                IntegerDivisionOperation::Unsigned,
                unsigned_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                &["divw", "remw"][..],
                IntegerDivisionOperation::SignedWord,
                signed_word_scenarios,
            ),
            (
                IsaDecodeContext::RV64,
                IsaProfile::rv64(),
                &["divuw", "remuw"][..],
                IntegerDivisionOperation::UnsignedWord,
                unsigned_word_scenarios,
            ),
        ];
        let mut rng = StdRng::seed_from_u64(0x4449_5649_4445_5253);
        for (context, profile, mnemonics, operation, scenarios) in cases {
            for mnemonic in mnemonics {
                for &scenario in &scenarios {
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.scalar_integer_execution_config.division_scenarios = vec![scenario];
                    config.register_operand_config.integer_register_number_range = (8, 12);
                    let asm = format!("{mnemonic} x13, x14, x15");
                    let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                    let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!("build {context:?} {mnemonic} {scenario:?}: {error}")
                        });
                    assert_eq!(
                        sequence.instruction.sequence_integer_division_operation(),
                        Some(operation)
                    );
                    let (xs1_register, xs1) = directed_integer_source_bits(&sequence, "xs1");
                    let (xs2_register, xs2) = directed_integer_source_bits(&sequence, "xs2");
                    let width = if profile.xlen == XLen::X32
                        || matches!(
                            operation,
                            IntegerDivisionOperation::SignedWord
                                | IntegerDivisionOperation::UnsignedWord
                        ) {
                        32
                    } else {
                        64
                    };
                    let mask = if width == 64 {
                        u64::MAX
                    } else {
                        u64::from(u32::MAX)
                    };
                    let low_xs1 = xs1 & mask;
                    let low_xs2 = xs2 & mask;
                    match scenario {
                        IntegerDivisionScenario::ZeroDividend => {
                            assert_eq!((low_xs1, low_xs2), (0, 3));
                        }
                        IntegerDivisionScenario::ZeroDivisor => {
                            assert_ne!(low_xs1, 0);
                            assert_eq!(low_xs2, 0);
                        }
                        IntegerDivisionScenario::EqualNonzero => {
                            assert_eq!((low_xs1, low_xs2), (3, 3));
                            assert_eq!(xs1_register, xs2_register);
                        }
                        IntegerDivisionScenario::DividendLessThanDivisor => {
                            assert_eq!((low_xs1, low_xs2), (2, 3));
                        }
                        IntegerDivisionScenario::UnitDivisor => {
                            assert_eq!(low_xs2, 1);
                            assert_ne!(low_xs1, 0);
                        }
                        IntegerDivisionScenario::NegativeOneDivisor => {
                            assert_eq!(low_xs1, (1u64 << (width - 1)) - 1);
                            assert_eq!(low_xs2, mask);
                        }
                        IntegerDivisionScenario::ExactMultiple => {
                            assert_eq!((low_xs1, low_xs2), (0x1234 * 17, 17));
                            assert_eq!(low_xs1 % low_xs2, 0);
                        }
                        IntegerDivisionScenario::NonzeroRemainder => {
                            assert_eq!((low_xs1, low_xs2), (0x1234 * 17 + 5, 17));
                            assert_eq!(low_xs1 % low_xs2, 5);
                        }
                        IntegerDivisionScenario::OppositeSigns => {
                            assert_eq!(low_xs1, mask.wrapping_add(1).wrapping_sub(12_345));
                            assert_eq!(low_xs2, 37);
                            assert!(signed_value(low_xs1, width) < 0);
                            assert!(signed_value(low_xs2, width) > 0);
                        }
                        IntegerDivisionScenario::SignedOverflow => {
                            assert_eq!(low_xs1, 1u64 << (width - 1));
                            assert_eq!(low_xs2, mask);
                        }
                        IntegerDivisionScenario::SignedExtremes => {
                            assert_eq!(low_xs1, (1u64 << (width - 1)) - 1);
                            assert_eq!(low_xs2, 1u64 << (width - 1));
                        }
                        IntegerDivisionScenario::UnsignedExtremes => {
                            assert_eq!(low_xs1, mask);
                            assert_eq!(low_xs2, 1u64 << (width - 1));
                        }
                        IntegerDivisionScenario::AlternatingBits => {
                            assert_eq!(low_xs1, 0xaaaa_aaaa_aaaa_aaaau64 & mask);
                            assert_eq!(low_xs2, 3);
                        }
                        IntegerDivisionScenario::WordHighBitsNoise => {
                            assert_eq!(xs1, 0xaaaa_aaaa_8000_0000);
                            assert_eq!(xs2, 0x5555_5555_0000_0003);
                        }
                    }
                    if scenario != IntegerDivisionScenario::EqualNonzero {
                        assert_ne!(xs1_register, xs2_register);
                    }
                    assert_sequence_roundtrip_with_context(&sequence, context);
                }
            }
        }
    }

    #[test]
    fn division_scenarios_reject_incompatible_or_unsatisfiable_requests() {
        let mut rng = StdRng::seed_from_u64(0x4449_5645_5252_4f52);
        let divu =
            RiscvInstruction::decode_asm_with_context("divu x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode DIVU");
        let mut config = test_random_config();
        config.scalar_integer_execution_config.division_scenarios =
            vec![IntegerDivisionScenario::SignedOverflow];
        let error = build_instruction_sequence(divu, &mut rng, &config)
            .expect_err("signed overflow is not an unsigned scenario");
        assert!(
            error.to_string().contains("no scenario compatible"),
            "{error}"
        );

        let div =
            RiscvInstruction::decode_asm_with_context("div x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode DIV");
        config.scalar_integer_execution_config.division_scenarios =
            vec![IntegerDivisionScenario::SignedOverflow];
        config.register_operand_config.integer_register_number_range = (8, 8);
        let error = build_instruction_sequence(div, &mut rng, &config)
            .expect_err("signed overflow needs two distinct nonzero registers");
        assert!(error.to_string().contains("cannot assign xs2"), "{error}");

        let div =
            RiscvInstruction::decode_asm_with_context("div x13, x14, x15", IsaDecodeContext::RV64)
                .expect("decode DIV without directed setup");
        config
            .scalar_integer_execution_config
            .division_scenarios
            .clear();
        let sequence = build_instruction_sequence(div, &mut rng, &config)
            .expect("an empty list explicitly opts out of directed setup");
        assert!(sequence.pre_instructions.is_empty());
    }

    #[test]
    fn direct_branch_capsules_construct_taken_and_not_taken_redirects() {
        fn source_value(
            sequence: &InstructionSequence<RiscvInstruction>,
            operand_name: &str,
        ) -> i64 {
            let register = sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == operand_name)
                .unwrap_or_else(|| panic!("missing {operand_name}"))
                .register
                .physical_number;
            sequence
                .pre_instructions
                .iter()
                .find_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate,
                        ..
                    }) if rd.get() == register => Some(immediate.as_i64()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing initialization for {operand_name}=x{register}"))
        }

        for taken in [false, true] {
            let mut config = test_random_config();
            config
                .control_flow_execution_config
                .conditional_branch_taken_probability = if taken { 1.0 } else { 0.0 };
            let mut rng = StdRng::seed_from_u64(0x4252_414e_4348_0000 | u64::from(taken));
            for mnemonic in ["beq", "bne", "blt", "bge", "bltu", "bgeu"] {
                let asm = format!("{mnemonic} x1, x2, . + 8");
                let instruction =
                    RiscvInstruction::decode_asm_with_context(&asm, IsaDecodeContext::RV64)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                    .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
                let xs1 = source_value(&sequence, "xs1");
                let xs2 = source_value(&sequence, "xs2");
                let observed = match mnemonic {
                    "beq" => xs1 == xs2,
                    "bne" => xs1 != xs2,
                    "blt" => xs1 < xs2,
                    "bge" => xs1 >= xs2,
                    "bltu" => (xs1 as u64) < (xs2 as u64),
                    "bgeu" => (xs1 as u64) >= (xs2 as u64),
                    _ => unreachable!(),
                };
                assert_eq!(observed, taken, "{mnemonic}: {sequence:#?}");
                assert_eq!(
                    sequence
                        .pre_instructions
                        .iter()
                        .rev()
                        .take(2)
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec![".option norvc", ".option push"]
                );
                assert_eq!(
                    sequence
                        .post_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec!["nop", ".option pop"]
                );
                assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
            }

            for mnemonic in ["c.beqz", "c.bnez"] {
                let asm = format!("{mnemonic} x8, . + 6");
                let instruction =
                    RiscvInstruction::decode_asm_with_context(&asm, IsaDecodeContext::RV64)
                        .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                    .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
                let xs1 = source_value(&sequence, "xs1");
                let observed = if mnemonic == "c.beqz" {
                    xs1 == 0
                } else {
                    xs1 != 0
                };
                assert_eq!(observed, taken, "{mnemonic}: {sequence:#?}");
                assert_eq!(
                    sequence
                        .pre_instructions
                        .iter()
                        .rev()
                        .take(2)
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec![".option rvc", ".option push"]
                );
                assert_eq!(
                    sequence
                        .post_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec![".option norvc", "nop", ".option pop"]
                );
                assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
            }
        }
    }

    #[test]
    fn conditional_branch_scenarios_cover_xlen_boundaries_and_preserve_outcomes() {
        fn source_bits(
            sequence: &InstructionSequence<RiscvInstruction>,
            operand_name: &str,
        ) -> u64 {
            let register = sequence
                .instruction
                .register_operands()
                .into_iter()
                .find(|operand| operand.name == operand_name)
                .unwrap_or_else(|| panic!("missing {operand_name}"))
                .register
                .physical_number;
            sequence
                .pre_instructions
                .iter()
                .find_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate: XLenImmediate::X32(value),
                        ..
                    }) if rd.get() == register => Some(u64::from(*value as u32)),
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate: XLenImmediate::X64(value),
                        ..
                    }) if rd.get() == register => Some(*value as u64),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing initialization for {operand_name}=x{register}"))
        }

        fn observed_taken(mnemonic: &str, left: u64, right: u64, xlen: XLen) -> bool {
            match mnemonic {
                "beq" => left == right,
                "bne" => left != right,
                "blt" => match xlen {
                    XLen::X32 => (left as u32 as i32) < (right as u32 as i32),
                    XLen::X64 => (left as i64) < (right as i64),
                },
                "bge" => match xlen {
                    XLen::X32 => (left as u32 as i32) >= (right as u32 as i32),
                    XLen::X64 => (left as i64) >= (right as i64),
                },
                "bltu" => left < right,
                "bgeu" => left >= right,
                "c.beqz" => left == 0,
                "c.bnez" => left != 0,
                _ => unreachable!(),
            }
        }

        let scenarios = [
            ConditionalBranchOperandScenario::SmallConstants,
            ConditionalBranchOperandScenario::SignedExtremes,
            ConditionalBranchOperandScenario::UnsignedExtremes,
            ConditionalBranchOperandScenario::AlternatingBits,
            ConditionalBranchOperandScenario::RandomHighEntropy,
        ];
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mask = match profile.xlen {
                XLen::X32 => u64::from(u32::MAX),
                XLen::X64 => u64::MAX,
            };
            let sign_bit = 1u64 << (profile.xlen.bits() - 1);
            for (scenario_index, scenario) in scenarios.into_iter().enumerate() {
                for taken in [false, true] {
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config
                        .control_flow_execution_config
                        .conditional_branch_taken_probability = if taken { 1.0 } else { 0.0 };
                    config
                        .control_flow_execution_config
                        .conditional_branch_operand_scenarios = vec![scenario];
                    let mut rng = StdRng::seed_from_u64(
                        0x4252_5343_454e_0000
                            ^ ((scenario_index as u64) << 8)
                            ^ u64::from(taken)
                            ^ u64::from(profile.xlen.bits()),
                    );
                    for mnemonic in [
                        "beq", "bne", "blt", "bge", "bltu", "bgeu", "c.beqz", "c.bnez",
                    ] {
                        let asm = if mnemonic.starts_with("c.") {
                            format!("{mnemonic} x8, . + 6")
                        } else {
                            format!("{mnemonic} x8, x9, . + 8")
                        };
                        let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                            .unwrap_or_else(|error| {
                                panic!(
                                    "build {context:?} {scenario:?} taken={taken} `{asm}`: {error}"
                                )
                            });
                        let left = source_bits(&sequence, "xs1");
                        let right = if mnemonic.starts_with("c.") {
                            0
                        } else {
                            source_bits(&sequence, "xs2")
                        };
                        assert_eq!(
                            observed_taken(mnemonic, left, right, profile.xlen),
                            taken,
                            "{context:?} {scenario:?} `{mnemonic}` values={left:#x},{right:#x}"
                        );

                        if mnemonic == "bne" && taken {
                            let values = std::collections::BTreeSet::from([left, right]);
                            match scenario {
                                ConditionalBranchOperandScenario::SmallConstants => {
                                    assert_eq!(values, std::collections::BTreeSet::from([0, 1]));
                                }
                                ConditionalBranchOperandScenario::SignedExtremes => {
                                    assert_eq!(
                                        values,
                                        std::collections::BTreeSet::from([sign_bit, sign_bit - 1,])
                                    );
                                }
                                ConditionalBranchOperandScenario::UnsignedExtremes => {
                                    assert_eq!(values, std::collections::BTreeSet::from([0, mask]));
                                }
                                ConditionalBranchOperandScenario::AlternatingBits => {
                                    assert_eq!(
                                        values,
                                        std::collections::BTreeSet::from([
                                            0xaaaa_aaaa_aaaa_aaaa & mask,
                                            0x5555_5555_5555_5555 & mask,
                                        ])
                                    );
                                }
                                ConditionalBranchOperandScenario::RandomHighEntropy => {
                                    assert_ne!(left, right);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn conditional_branches_cover_a_taken_negative_offset_backward_trampoline() {
        let mut combinations = 0;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for mnemonic in [
                "beq", "bne", "blt", "bge", "bltu", "bgeu", "c.beqz", "c.bnez",
            ] {
                let asm = if mnemonic.starts_with("c.") {
                    format!("{mnemonic} x8, . + 6")
                } else {
                    format!("{mnemonic} x8, x9, . + 8")
                };
                let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                    .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.register_operand_config.integer_register_number_range = (8, 20);
                config
                    .control_flow_execution_config
                    .conditional_branch_taken_probability = 0.0;
                config
                    .control_flow_execution_config
                    .conditional_branch_control_flow_scenarios =
                    vec![ConditionalBranchControlFlowScenario::BackwardRedirectOnce];
                config
                    .control_flow_execution_config
                    .conditional_branch_operand_scenarios =
                    vec![ConditionalBranchOperandScenario::AlternatingBits];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(
                        0x4241_434b_4252_0000 ^ u64::from(profile.xlen.bits()) ^ combinations,
                    ),
                    &config,
                )
                .unwrap_or_else(|error| panic!("build {context:?} backward `{mnemonic}`: {error}"));
                assert!(
                    sequence.instruction.to_string().ends_with(". + -4"),
                    "{sequence:#?}"
                );

                let jumps = sequence
                    .pre_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => {
                            Some(label.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let pre_labels = sequence
                    .pre_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let continuation = sequence
                    .post_instructions
                    .iter()
                    .find_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .expect("backward capsule continuation label");
                assert_eq!(jumps.len(), 2, "{sequence:#?}");
                assert_eq!(pre_labels.len(), 2, "{sequence:#?}");
                assert!(pre_labels[0].starts_with(".Lriscv_branch_back_"));
                assert!(pre_labels[1].starts_with(".Lriscv_branch_main_"));
                assert_eq!(jumps[0], pre_labels[1]);
                assert_eq!(jumps[1], continuation);
                assert!(continuation.starts_with(".Lriscv_branch_continue_"));
                assert!(sequence.post_instructions.iter().any(|instruction| {
                    matches!(
                        instruction,
                        RiscvInstruction::Pseudo(PseudoInstruction::Nop)
                    )
                }));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }
        }
        assert_eq!(combinations, 16);
    }

    #[test]
    fn conditional_branches_execute_explicitly_counted_backward_loops() {
        let mut combinations = 0u64;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for mnemonic in [
                "beq", "bne", "blt", "bge", "bltu", "bgeu", "c.beqz", "c.bnez",
            ] {
                let asm = if mnemonic.starts_with("c.") {
                    format!("{mnemonic} x8, . + 6")
                } else {
                    format!("{mnemonic} x8, x9, . + 8")
                };
                let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                    .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.register_operand_config.integer_register_number_range = (8, 20);
                config
                    .control_flow_execution_config
                    .conditional_branch_taken_probability = 0.0;
                config
                    .control_flow_execution_config
                    .conditional_branch_control_flow_scenarios =
                    vec![ConditionalBranchControlFlowScenario::BackwardLoopCounted];
                config
                    .control_flow_execution_config
                    .conditional_branch_loop_iteration_count_range = (4, 4);
                config
                    .control_flow_execution_config
                    .conditional_branch_operand_scenarios =
                    vec![ConditionalBranchOperandScenario::AlternatingBits];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(
                        0x4241_434b_4c4f_0000 ^ u64::from(profile.xlen.bits()) ^ combinations,
                    ),
                    &config,
                )
                .unwrap_or_else(|error| {
                    panic!("build {context:?} counted loop `{mnemonic}`: {error}")
                });
                assert!(
                    sequence.instruction.to_string().ends_with(". + -12"),
                    "{sequence:#?}"
                );

                let branch_sources = sequence
                    .instruction
                    .register_operands()
                    .into_iter()
                    .filter(|operand| matches!(operand.name, "xs1" | "xs2"))
                    .map(|operand| operand.register.physical_number)
                    .collect::<HashSet<_>>();
                let (counter, helper_branch_target) = sequence
                    .pre_instructions
                    .iter()
                    .find_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                            rs,
                            label,
                        }) => Some((rs.get(), label.as_str())),
                        _ => None,
                    })
                    .expect("counted loop helper branch");
                assert!(!branch_sources.contains(&counter));
                assert!(sequence.pre_instructions.iter().any(|instruction| {
                    instruction.to_string() == format!("addi x{counter}, x{counter}, -1")
                        && !matches!(instruction, RiscvInstruction::Pseudo(_))
                }));

                let counter_initializations = sequence
                    .pre_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                            rd,
                            immediate,
                            ..
                        }) if rd.get() == counter => Some(immediate.as_i64()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(counter_initializations, vec![4]);

                let pre_labels = sequence
                    .pre_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(pre_labels.len(), 2, "{sequence:#?}");
                assert!(pre_labels[0].starts_with(".Lriscv_branch_loop_back_"));
                assert!(pre_labels[1].starts_with(".Lriscv_branch_loop_main_"));
                assert_eq!(helper_branch_target, pre_labels[1]);

                let jumps = sequence
                    .pre_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => {
                            Some(label.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let continuation = sequence
                    .post_instructions
                    .iter()
                    .find_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .expect("counted loop continuation label");
                assert_eq!(jumps, vec![pre_labels[1], continuation]);
                assert!(continuation.starts_with(".Lriscv_branch_loop_continue_"));
                assert!(sequence.post_instructions.iter().any(|instruction| {
                    matches!(
                        instruction,
                        RiscvInstruction::Pseudo(PseudoInstruction::Nop)
                    )
                }));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }
        }
        assert_eq!(combinations, 16);
    }

    #[test]
    fn conditional_branches_exit_backward_loops_through_their_own_operands() {
        fn source_bits(sequence: &InstructionSequence<RiscvInstruction>, register: u8) -> u64 {
            sequence
                .pre_instructions
                .iter()
                .find_map(|instruction| match instruction {
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate: XLenImmediate::X32(value),
                        ..
                    }) if rd.get() == register => Some(u64::from(*value as u32)),
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                        rd,
                        immediate: XLenImmediate::X64(value),
                        ..
                    }) if rd.get() == register => Some(*value as u64),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing initialization for x{register}"))
        }

        fn branch_outcome(mnemonic: &str, left: u64, right: u64, xlen: XLen) -> bool {
            match mnemonic {
                "beq" => left == right,
                "bne" => left != right,
                "blt" => match xlen {
                    XLen::X32 => (left as u32 as i32) < (right as u32 as i32),
                    XLen::X64 => (left as i64) < (right as i64),
                },
                "bge" => match xlen {
                    XLen::X32 => (left as u32 as i32) >= (right as u32 as i32),
                    XLen::X64 => (left as i64) >= (right as i64),
                },
                "bltu" => left < right,
                "bgeu" => left >= right,
                "c.beqz" => left == 0,
                "c.bnez" => left != 0,
                _ => unreachable!(),
            }
        }

        let operand_scenarios = [
            ConditionalBranchOperandScenario::SmallConstants,
            ConditionalBranchOperandScenario::SignedExtremes,
            ConditionalBranchOperandScenario::UnsignedExtremes,
            ConditionalBranchOperandScenario::AlternatingBits,
            ConditionalBranchOperandScenario::RandomHighEntropy,
        ];
        let mut combinations = 0u64;
        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let mask = match profile.xlen {
                XLen::X32 => u64::from(u32::MAX),
                XLen::X64 => u64::MAX,
            };
            for scenario in operand_scenarios {
                for mnemonic in [
                    "beq", "bne", "blt", "bge", "bltu", "bgeu", "c.beqz", "c.bnez",
                ] {
                    let asm = if mnemonic.starts_with("c.") {
                        format!("{mnemonic} x8, . + 6")
                    } else {
                        format!("{mnemonic} x8, x9, . + 8")
                    };
                    let instruction = RiscvInstruction::decode_asm_with_context(&asm, context)
                        .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.register_operand_config.integer_register_number_range = (8, 20);
                    config
                        .control_flow_execution_config
                        .conditional_branch_taken_probability = 0.0;
                    config
                        .control_flow_execution_config
                        .conditional_branch_control_flow_scenarios =
                        vec![ConditionalBranchControlFlowScenario::BackwardLoopOperandExit];
                    config
                        .control_flow_execution_config
                        .conditional_branch_loop_iteration_count_range = (4, 4);
                    config
                        .control_flow_execution_config
                        .conditional_branch_operand_scenarios = vec![scenario];
                    let sequence = build_instruction_sequence(
                        instruction,
                        &mut StdRng::seed_from_u64(
                            0x4f50_4558_4954_0000 ^ u64::from(profile.xlen.bits()) ^ combinations,
                        ),
                        &config,
                    )
                    .unwrap_or_else(|error| {
                        panic!("build {context:?} {scenario:?} operand-exit `{mnemonic}`: {error}")
                    });

                    let operands = sequence.instruction.register_operands();
                    let first_register = operands
                        .iter()
                        .find(|operand| operand.name == "xs1")
                        .expect("branch xs1")
                        .register
                        .physical_number;
                    let second_register = operands
                        .iter()
                        .find(|operand| operand.name == "xs2")
                        .map(|operand| operand.register.physical_number);
                    let first_value = source_bits(&sequence, first_register);
                    let second_value = second_register
                        .map(|register| source_bits(&sequence, register))
                        .unwrap_or(0);
                    assert!(
                        branch_outcome(mnemonic, first_value, second_value, profile.xlen),
                        "initial relation must be taken: {sequence:#?}"
                    );

                    let (counter, helper_index) = sequence
                        .pre_instructions
                        .iter()
                        .enumerate()
                        .find_map(|(index, instruction)| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero {
                                rs,
                                ..
                            }) => Some((rs.get(), index)),
                            _ => None,
                        })
                        .expect("operand-exit counter branch");
                    assert_ne!(counter, first_register);
                    assert_ne!(Some(counter), second_register);
                    assert_eq!(source_bits(&sequence, counter), 3);

                    let main_index = sequence
                        .pre_instructions
                        .iter()
                        .position(|instruction| {
                            matches!(
                                instruction,
                                RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                                    if name.starts_with(".Lriscv_branch_operand_main_")
                            )
                        })
                        .expect("operand-exit main label");
                    let mutations = sequence.pre_instructions[helper_index + 1..main_index]
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    let (final_first, final_second) = match mnemonic {
                        "beq" | "c.beqz" => {
                            assert_eq!(
                                mutations,
                                vec![format!("addi x{first_register}, x{first_register}, 1")]
                            );
                            (first_value.wrapping_add(1) & mask, second_value)
                        }
                        "bne" | "blt" | "bltu" => {
                            let second_register = second_register.expect("standard xs2");
                            assert_eq!(
                                mutations,
                                vec![format!("mv x{first_register}, x{second_register}")]
                            );
                            (second_value, second_value)
                        }
                        "bge" | "bgeu" if mutations.len() == 1 => {
                            assert_eq!(
                                mutations,
                                vec![format!("addi x{first_register}, x{first_register}, -1")]
                            );
                            (first_value.wrapping_sub(1) & mask, second_value)
                        }
                        "bge" | "bgeu" => {
                            let second_register = second_register.expect("standard xs2");
                            assert_eq!(
                                mutations,
                                vec![
                                    format!("mv x{first_register}, x{second_register}"),
                                    format!("addi x{second_register}, x{second_register}, 1"),
                                ]
                            );
                            (second_value, second_value.wrapping_add(1) & mask)
                        }
                        "c.bnez" => {
                            assert_eq!(mutations, vec![format!("mv x{first_register}, x0")]);
                            (0, 0)
                        }
                        _ => unreachable!(),
                    };
                    assert!(
                        !branch_outcome(mnemonic, final_first, final_second, profile.xlen),
                        "final relation must be not-taken: {sequence:#?}"
                    );

                    let expected_offset = -i32::try_from((2 + mutations.len()) * 4).unwrap();
                    assert!(
                        sequence
                            .instruction
                            .to_string()
                            .ends_with(&format!(". + {expected_offset}")),
                        "{sequence:#?}"
                    );
                    let continuation_jump = sequence
                        .post_instructions
                        .iter()
                        .find_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => {
                                Some(label.as_str())
                            }
                            _ => None,
                        })
                        .expect("operand-exit continuation jump");
                    let continuation_label = sequence
                        .post_instructions
                        .iter()
                        .find_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                                Some(name.as_str())
                            }
                            _ => None,
                        })
                        .expect("operand-exit continuation label");
                    assert_eq!(continuation_jump, continuation_label);
                    assert!(sequence.post_instructions.iter().any(|instruction| {
                        matches!(
                            instruction,
                            RiscvInstruction::Pseudo(PseudoInstruction::Nop)
                        )
                    }));
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    combinations += 1;
                }
            }
        }
        assert_eq!(combinations, 80);
    }

    #[test]
    fn conditional_branch_control_flow_scenarios_reject_empty_or_duplicate_domains() {
        let branch = || {
            RiscvInstruction::decode_asm_with_context("bne x8, x9, . + 8", IsaDecodeContext::RV64)
                .expect("decode branch target-shape contract")
        };
        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios
            .clear();
        let error = build_instruction_sequence(
            branch(),
            &mut StdRng::seed_from_u64(0x4241_434b_4552_0000),
            &config,
        )
        .expect_err("empty branch target-shape domain must not fall back");
        assert!(error.to_string().contains("requires a nonempty"), "{error}");

        config
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios = vec![
            ConditionalBranchControlFlowScenario::BackwardRedirectOnce,
            ConditionalBranchControlFlowScenario::BackwardRedirectOnce,
        ];
        let error = build_instruction_sequence(
            branch(),
            &mut StdRng::seed_from_u64(0x4241_434b_4552_0001),
            &config,
        )
        .expect_err("duplicate branch target shapes must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");

        for invalid_range in [(1, 2), (4, 3), (2, 257)] {
            let mut config = test_random_config();
            config
                .control_flow_execution_config
                .conditional_branch_control_flow_scenarios =
                vec![ConditionalBranchControlFlowScenario::BackwardLoopCounted];
            config
                .control_flow_execution_config
                .conditional_branch_loop_iteration_count_range = invalid_range;
            let error = build_instruction_sequence(
                branch(),
                &mut StdRng::seed_from_u64(
                    0x4241_434b_4552_1000
                        ^ u64::from(invalid_range.0)
                        ^ (u64::from(invalid_range.1) << 16),
                ),
                &config,
            )
            .expect_err("invalid counted-loop range must not be clamped");
            assert!(
                error
                    .to_string()
                    .contains("conditional_branch_loop_iteration_count_range"),
                "{error}"
            );
        }

        for topology in [
            ConditionalBranchControlFlowScenario::BackwardLoopCounted,
            ConditionalBranchControlFlowScenario::BackwardLoopOperandExit,
        ] {
            for (asm, context, register_range) in [
                ("bne x8, x9, . + 8", IsaDecodeContext::RV64, (8, 9)),
                ("c.bnez x8, . + 6", IsaDecodeContext::RV64, (8, 8)),
            ] {
                let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
                let mut config = test_random_config();
                config.register_operand_config.integer_register_number_range = register_range;
                config
                    .control_flow_execution_config
                    .conditional_branch_control_flow_scenarios = vec![topology];
                let error = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(0x4241_434b_4552_2000 ^ (topology as u64)),
                    &config,
                )
                .expect_err("backward loop must not alias its counter with a branch source");
                assert!(error.to_string().contains("counter register"), "{error}");
            }
        }
    }

    #[test]
    fn direct_jump_capsules_skip_a_real_fallthrough_sentinel() {
        let config = test_random_config();
        let mut rng = StdRng::seed_from_u64(0x4a55_4d50_534b_4950);
        for (asm, ctx, expected_pre, expected_post) in [
            (
                "jal x5, . + 8",
                IsaDecodeContext::RV64,
                vec![".option push", ".option norvc"],
                vec!["nop", ".option pop"],
            ),
            (
                "c.j . + 6",
                IsaDecodeContext::RV64,
                vec![".option push", ".option rvc"],
                vec![".option norvc", "nop", ".option pop"],
            ),
            (
                "c.jal . + 6",
                IsaDecodeContext::RV32,
                vec![".option push", ".option rvc"],
                vec![".option norvc", "nop", ".option pop"],
            ),
        ] {
            let mut config = config.clone();
            config.isa_profile = match ctx {
                IsaDecodeContext::RV32 => IsaProfile::rv32(),
                IsaDecodeContext::RV64 => IsaProfile::rv64(),
            };
            let instruction = RiscvInstruction::decode_asm_with_context(asm, ctx)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
            assert_eq!(
                sequence
                    .pre_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
                expected_pre
            );
            assert_eq!(
                sequence
                    .post_instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
                expected_post
            );
            assert_sequence_roundtrip_with_context(&sequence, ctx);
        }
    }

    #[test]
    fn direct_jump_link_scenarios_cover_fixed_discard_return_and_jal_boundaries() {
        let scenarios = [
            DirectJumpLinkScenario::DiscardLink,
            DirectJumpLinkScenario::ReturnAddressLink,
            DirectJumpLinkScenario::LowestAlternateLink,
            DirectJumpLinkScenario::HighestAlternateLink,
            DirectJumpLinkScenario::RandomAlternateLink,
        ];
        let mut combinations = 0;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (scenario_index, scenario) in scenarios.into_iter().enumerate() {
                let instruction =
                    RiscvInstruction::decode_asm_with_context("jal x7, . + 8", context)
                        .expect("decode JAL link scenario");
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.register_operand_config.integer_register_number_range = if matches!(
                    scenario,
                    DirectJumpLinkScenario::DiscardLink | DirectJumpLinkScenario::ReturnAddressLink
                ) {
                    (0, 31)
                } else {
                    (5, 10)
                };
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![scenario];
                let mut rng = StdRng::seed_from_u64(
                    0x444a_4c49_4e4b_0000 ^ u64::from(profile.xlen.bits()) ^ scenario_index as u64,
                );
                let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                    .unwrap_or_else(|error| panic!("build {context:?} JAL {scenario:?}: {error}"));
                let link = sequence
                    .instruction
                    .sequence_direct_control_flow_setup()
                    .and_then(|setup| setup.link_register)
                    .expect("JAL must expose its selected link register")
                    .get();
                match scenario {
                    DirectJumpLinkScenario::DiscardLink => assert_eq!(link, 0),
                    DirectJumpLinkScenario::ReturnAddressLink => assert_eq!(link, 1),
                    DirectJumpLinkScenario::LowestAlternateLink => assert_eq!(link, 5),
                    DirectJumpLinkScenario::HighestAlternateLink => assert_eq!(link, 10),
                    DirectJumpLinkScenario::RandomAlternateLink => {
                        assert!((5..=10).contains(&link))
                    }
                }
                assert!(
                    sequence
                        .instruction
                        .to_string()
                        .starts_with(&format!("jal x{link},"))
                );
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }

            let fixed_cases = if context == IsaDecodeContext::RV32 {
                &[
                    ("c.j . + 6", DirectJumpLinkScenario::DiscardLink, 0),
                    ("c.jal . + 6", DirectJumpLinkScenario::ReturnAddressLink, 1),
                ][..]
            } else {
                &[("c.j . + 6", DirectJumpLinkScenario::DiscardLink, 0)][..]
            };
            for (asm, scenario, expected_link) in fixed_cases {
                let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                    .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                let mut config = test_random_config();
                config.isa_profile = profile;
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![*scenario];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(
                        0x444a_4649_5845_4400 ^ u64::from(profile.xlen.bits()),
                    ),
                    &config,
                )
                .unwrap_or_else(|error| panic!("build {context:?} {scenario:?} `{asm}`: {error}"));
                assert_eq!(
                    sequence
                        .instruction
                        .sequence_direct_control_flow_setup()
                        .and_then(|setup| setup.link_register)
                        .expect("compressed jump must expose its fixed link")
                        .get(),
                    *expected_link
                );
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }
        }
        assert_eq!(combinations, 13);
    }

    #[test]
    fn direct_jump_link_scenarios_reject_missing_incompatible_and_out_of_domain_contracts() {
        let mut rng = StdRng::seed_from_u64(0x444a_4c49_4e4b_4552);
        let decode = |asm| {
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"))
        };
        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .direct_jump_link_scenarios
            .clear();
        let error = build_instruction_sequence(decode("jal x7, . + 8"), &mut rng, &config)
            .expect_err("an empty direct-link domain must not fall back");
        assert!(error.to_string().contains("requires a nonempty"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::ReturnAddressLink];
        let error = build_instruction_sequence(decode("c.j . + 6"), &mut rng, &config)
            .expect_err("C.J cannot substitute a return-address link");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config.register_operand_config.integer_register_number_range = (8, 20);
        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::DiscardLink];
        let error = build_instruction_sequence(decode("jal x8, . + 8"), &mut rng, &config)
            .expect_err("JAL x0 is outside the configured mutable register domain");
        assert!(error.to_string().contains("x8-x20"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![
            DirectJumpLinkScenario::RandomAlternateLink,
            DirectJumpLinkScenario::RandomAlternateLink,
        ];
        let error = build_instruction_sequence(decode("jal x8, . + 8"), &mut rng, &config)
            .expect_err("duplicate link scenarios must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");
    }

    #[test]
    fn direct_jump_call_and_return_consumes_each_nonzero_link_and_reconverges() {
        let link_scenarios = [
            DirectJumpLinkScenario::ReturnAddressLink,
            DirectJumpLinkScenario::LowestAlternateLink,
            DirectJumpLinkScenario::HighestAlternateLink,
            DirectJumpLinkScenario::RandomAlternateLink,
        ];
        let mut combinations = 0;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (scenario_index, link_scenario) in link_scenarios.into_iter().enumerate() {
                let instruction =
                    RiscvInstruction::decode_asm_with_context("jal x7, . + 8", context)
                        .expect("decode JAL call-and-return");
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.register_operand_config.integer_register_number_range =
                    if link_scenario == DirectJumpLinkScenario::ReturnAddressLink {
                        (0, 31)
                    } else {
                        (5, 10)
                    };
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![link_scenario];
                config
                    .control_flow_execution_config
                    .direct_jump_control_flow_scenarios =
                    vec![DirectJumpControlFlowScenario::CallAndReturn];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(
                        0x4341_4c4c_5245_0000
                            ^ u64::from(profile.xlen.bits())
                            ^ scenario_index as u64,
                    ),
                    &config,
                )
                .unwrap_or_else(|error| {
                    panic!("build {context:?} call {link_scenario:?}: {error}")
                });
                let link = sequence
                    .instruction
                    .sequence_direct_control_flow_setup()
                    .and_then(|setup| setup.link_register)
                    .expect("JAL call must expose its link")
                    .get();
                assert_ne!(link, 0);
                assert_eq!(
                    sequence
                        .post_instructions
                        .iter()
                        .filter_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::JumpRegister { rs }) => {
                                Some(rs.get())
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                    vec![link]
                );
                let jump_target = sequence
                    .post_instructions
                    .iter()
                    .find_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => {
                            Some(label.as_str())
                        }
                        _ => None,
                    })
                    .expect("return-site continuation jump");
                let labels = sequence
                    .post_instructions
                    .iter()
                    .filter_map(|instruction| match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) => {
                            Some(name.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(labels.len(), 2);
                assert!(labels[0].starts_with(".Lriscv_callee_"));
                assert!(labels[1].starts_with(".Lriscv_return_continue_"));
                assert_eq!(jump_target, labels[1]);
                assert!(!sequence.post_instructions.iter().any(|instruction| {
                    matches!(
                        instruction,
                        RiscvInstruction::Pseudo(PseudoInstruction::Nop)
                    )
                }));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }

            if context == IsaDecodeContext::RV32 {
                let instruction = RiscvInstruction::decode_asm_with_context("c.jal . + 6", context)
                    .expect("decode compressed call-and-return");
                let mut config = test_random_config();
                config.isa_profile = profile;
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::ReturnAddressLink];
                config
                    .control_flow_execution_config
                    .direct_jump_control_flow_scenarios =
                    vec![DirectJumpControlFlowScenario::CallAndReturn];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(0x4341_4c4c_5245_3332),
                    &config,
                )
                .expect("build compressed call-and-return");
                assert_eq!(
                    sequence
                        .post_instructions
                        .iter()
                        .find_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::JumpRegister { rs }) => {
                                Some(rs.get())
                            }
                            _ => None,
                        }),
                    Some(1)
                );
                assert!(matches!(
                    sequence.post_instructions.first(),
                    Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionNoRvc))
                ));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }
        }
        assert_eq!(combinations, 9);
    }

    #[test]
    fn direct_jump_call_and_return_rejects_missing_incompatible_or_discarded_links() {
        let decode = |asm| {
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"))
        };
        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios
            .clear();
        let error = build_instruction_sequence(
            decode("jal x1, . + 8"),
            &mut StdRng::seed_from_u64(0x4341_4c4c_4552_0000),
            &config,
        )
        .expect_err("empty direct-jump topology domain must not fall back");
        assert!(error.to_string().contains("requires a nonempty"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios =
            vec![DirectJumpControlFlowScenario::CallAndReturn];
        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::DiscardLink];
        let error = build_instruction_sequence(
            decode("jal x0, . + 8"),
            &mut StdRng::seed_from_u64(0x4341_4c4c_4552_0001),
            &config,
        )
        .expect_err("call-and-return cannot discard its return address");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::ReturnAddressLink];
        let error = build_instruction_sequence(
            decode("c.j . + 6"),
            &mut StdRng::seed_from_u64(0x4341_4c4c_4552_0002),
            &config,
        )
        .expect_err("C.J has no link and cannot form a call-and-return");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios = vec![
            DirectJumpControlFlowScenario::CallAndReturn,
            DirectJumpControlFlowScenario::CallAndReturn,
        ];
        let error = build_instruction_sequence(
            decode("jal x1, . + 8"),
            &mut StdRng::seed_from_u64(0x4341_4c4c_4552_0003),
            &config,
        )
        .expect_err("duplicate direct-jump topologies must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");
    }

    #[test]
    fn nested_direct_jump_calls_save_overwrite_restore_and_return_through_same_link() {
        let link_scenarios = [
            DirectJumpLinkScenario::ReturnAddressLink,
            DirectJumpLinkScenario::LowestAlternateLink,
            DirectJumpLinkScenario::HighestAlternateLink,
            DirectJumpLinkScenario::RandomAlternateLink,
        ];
        let mut combinations = 0;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (scenario_index, link_scenario) in link_scenarios.into_iter().enumerate() {
                let instruction =
                    RiscvInstruction::decode_asm_with_context("jal x7, . + 8", context)
                        .expect("decode JAL nested call");
                let mut config = test_random_config();
                config.isa_profile = profile;
                config.register_operand_config.integer_register_number_range =
                    if link_scenario == DirectJumpLinkScenario::ReturnAddressLink {
                        (0, 31)
                    } else {
                        (5, 10)
                    };
                let register_domain = config.register_operand_config.integer_register_number_range;
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![link_scenario];
                config
                    .control_flow_execution_config
                    .direct_jump_control_flow_scenarios =
                    vec![DirectJumpControlFlowScenario::NestedCallAndReturn];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(
                        0x4e45_5354_4544_0000
                            ^ u64::from(profile.xlen.bits())
                            ^ scenario_index as u64,
                    ),
                    &config,
                )
                .unwrap_or_else(|error| {
                    panic!("build {context:?} nested call {link_scenario:?}: {error}")
                });
                let link = sequence
                    .instruction
                    .sequence_direct_control_flow_setup()
                    .and_then(|setup| setup.link_register)
                    .expect("nested JAL must expose its outer link")
                    .get();
                assert_ne!(link, 0);
                assert_eq!(
                    sequence.instruction.to_string(),
                    format!("jal x{link}, . + 8")
                );
                assert_eq!(
                    sequence
                        .pre_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec![".option push", ".option norvc"]
                );

                let body = sequence.post_instructions.as_slice();
                assert_eq!(body.len(), 11);
                let continuation = match &body[0] {
                    RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => label,
                    instruction => panic!("expected outer return-site jump, got {instruction}"),
                };
                assert!(matches!(
                    &body[1],
                    RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                        if name.starts_with(".Lriscv_outer_callee_")
                ));
                let scratch = match &body[2] {
                    RiscvInstruction::Pseudo(PseudoInstruction::Move { rd, rs })
                        if rs.get() == link =>
                    {
                        rd.get()
                    }
                    instruction => panic!("expected outer-link save, got {instruction}"),
                };
                assert_ne!(scratch, 0);
                assert_ne!(scratch, link);
                assert!((register_domain.0..=register_domain.1).contains(&scratch));
                assert_eq!(body[3].to_string(), format!("jal x{link}, . + 12"));
                assert!(matches!(
                    &body[4],
                    RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                        if name.starts_with(".Lriscv_inner_return_")
                ));
                assert!(matches!(
                    &body[5],
                    RiscvInstruction::Pseudo(PseudoInstruction::Move { rd, rs })
                        if rd.get() == link && rs.get() == scratch
                ));
                assert!(matches!(
                    &body[6],
                    RiscvInstruction::Pseudo(PseudoInstruction::JumpRegister { rs })
                        if rs.get() == link
                ));
                assert!(matches!(
                    &body[7],
                    RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                        if name.starts_with(".Lriscv_inner_callee_")
                ));
                assert!(matches!(
                    &body[8],
                    RiscvInstruction::Pseudo(PseudoInstruction::JumpRegister { rs })
                        if rs.get() == link
                ));
                assert!(matches!(
                    &body[9],
                    RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                        if name == continuation
                ));
                assert!(matches!(
                    &body[10],
                    RiscvInstruction::Pseudo(PseudoInstruction::OptionPop)
                ));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }

            if context == IsaDecodeContext::RV32 {
                let instruction = RiscvInstruction::decode_asm_with_context("c.jal . + 6", context)
                    .expect("decode compressed nested call");
                let mut config = test_random_config();
                config.isa_profile = profile;
                let register_domain = config.register_operand_config.integer_register_number_range;
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::ReturnAddressLink];
                config
                    .control_flow_execution_config
                    .direct_jump_control_flow_scenarios =
                    vec![DirectJumpControlFlowScenario::NestedCallAndReturn];
                let sequence = build_instruction_sequence(
                    instruction,
                    &mut StdRng::seed_from_u64(0x4e45_5354_4544_3332),
                    &config,
                )
                .expect("build compressed nested call");
                assert_eq!(sequence.instruction.to_string(), "c.jal . + 6");
                assert_eq!(
                    sequence
                        .pre_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    vec![".option push", ".option rvc"]
                );
                assert!(matches!(
                    sequence.post_instructions.first(),
                    Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionNoRvc))
                ));
                let body = &sequence.post_instructions[1..];
                assert_eq!(body.len(), 11);
                let continuation = match &body[0] {
                    RiscvInstruction::Pseudo(PseudoInstruction::Jump { label }) => label,
                    instruction => {
                        panic!("expected compressed outer return-site jump, got {instruction}")
                    }
                };
                let scratch = match &body[2] {
                    RiscvInstruction::Pseudo(PseudoInstruction::Move { rd, rs })
                        if rs.get() == 1 =>
                    {
                        rd.get()
                    }
                    instruction => panic!("expected compressed outer-link save, got {instruction}"),
                };
                assert_ne!(scratch, 0);
                assert_ne!(scratch, 1);
                assert!((register_domain.0..=register_domain.1).contains(&scratch));
                assert_eq!(body[3].to_string(), "jal x1, . + 12");
                assert!(matches!(
                    &body[5],
                    RiscvInstruction::Pseudo(PseudoInstruction::Move { rd, rs })
                        if rd.get() == 1 && rs.get() == scratch
                ));
                assert_eq!(
                    body.iter()
                        .filter_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::JumpRegister { rs }) => {
                                Some(rs.get())
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                    vec![1, 1]
                );
                assert!(matches!(
                    &body[9],
                    RiscvInstruction::Pseudo(PseudoInstruction::Label { name })
                        if name == continuation
                ));
                assert_sequence_roundtrip_with_context(&sequence, context);
                combinations += 1;
            }
        }

        assert_eq!(combinations, 9);
    }

    #[test]
    fn nested_direct_jump_calls_reject_discarded_links_missing_scratch_and_invalid_topologies() {
        let decode = |asm| {
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"))
        };
        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios =
            vec![DirectJumpControlFlowScenario::NestedCallAndReturn];
        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::DiscardLink];
        let error = build_instruction_sequence(
            decode("jal x0, . + 8"),
            &mut StdRng::seed_from_u64(0x4e45_5354_4552_0000),
            &config,
        )
        .expect_err("nested calls cannot discard their shared link");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config
            .control_flow_execution_config
            .direct_jump_link_scenarios = vec![DirectJumpLinkScenario::ReturnAddressLink];
        let error = build_instruction_sequence(
            decode("c.j . + 6"),
            &mut StdRng::seed_from_u64(0x4e45_5354_4552_0001),
            &config,
        )
        .expect_err("C.J cannot form nested calls without a link");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config.register_operand_config.integer_register_number_range = (1, 1);
        let error = build_instruction_sequence(
            decode("jal x1, . + 8"),
            &mut StdRng::seed_from_u64(0x4e45_5354_4552_0002),
            &config,
        )
        .expect_err("a link-only register domain must not invent a scratch register");
        assert!(error.to_string().contains("x1-x1"), "{error}");

        config.register_operand_config.integer_register_number_range = (0, 31);
        config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios = vec![
            DirectJumpControlFlowScenario::NestedCallAndReturn,
            DirectJumpControlFlowScenario::NestedCallAndReturn,
        ];
        let error = build_instruction_sequence(
            decode("jal x1, . + 8"),
            &mut StdRng::seed_from_u64(0x4e45_5354_4552_0003),
            &config,
        )
        .expect_err("duplicate nested-call topologies must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");
    }

    #[test]
    fn direct_control_flow_rejects_neutral_offsets_and_invalid_outcome_probability() {
        let mut rng = StdRng::seed_from_u64(0x4354_524c_4552_524f);
        let neutral =
            RiscvInstruction::decode_asm_with_context("beq x1, x2, . + 4", IsaDecodeContext::RV64)
                .expect("decode neutral branch");
        let error = build_instruction_sequence(neutral, &mut rng, &test_random_config())
            .expect_err("a branch to its sequential successor must not masquerade as coverage");
        assert!(error.to_string().contains("offset 8"), "{error}");

        let branch =
            RiscvInstruction::decode_asm_with_context("beq x1, x2, . + 8", IsaDecodeContext::RV64)
                .expect("decode nontrivial branch");
        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .conditional_branch_taken_probability = f64::NAN;
        let error = build_instruction_sequence(branch, &mut rng, &config)
            .expect_err("an invalid outcome strategy must be reported");
        assert!(error.to_string().contains("must be finite"), "{error}");

        config
            .control_flow_execution_config
            .conditional_branch_taken_probability = 1.0;
        config
            .control_flow_execution_config
            .conditional_branch_operand_scenarios
            .clear();
        let branch =
            RiscvInstruction::decode_asm_with_context("beq x1, x2, . + 8", IsaDecodeContext::RV64)
                .expect("decode branch without scenario domain");
        let error = build_instruction_sequence(branch, &mut rng, &config)
            .expect_err("an empty branch operand domain must not fall back to small constants");
        assert!(error.to_string().contains("nonempty"), "{error}");

        config
            .control_flow_execution_config
            .conditional_branch_operand_scenarios = vec![
            ConditionalBranchOperandScenario::SignedExtremes,
            ConditionalBranchOperandScenario::SignedExtremes,
        ];
        let branch =
            RiscvInstruction::decode_asm_with_context("beq x1, x2, . + 8", IsaDecodeContext::RV64)
                .expect("decode branch with duplicate scenario domain");
        let error = build_instruction_sequence(branch, &mut rng, &config)
            .expect_err("duplicate branch scenarios must not skew the requested distribution");
        assert!(error.to_string().contains("duplicate entry"), "{error}");
    }

    #[test]
    fn indirect_jump_register_scenarios_cover_every_legal_opcode_relationship_on_both_xlens() {
        let cases = [
            (
                IndirectJumpRegisterScenario::DiscardLinkDistinctTarget,
                &["jalr x2, 0(x3)", "c.jr x3"][..],
            ),
            (
                IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget,
                &["jalr x2, 0(x3)", "c.jalr x3"][..],
            ),
            (
                IndirectJumpRegisterScenario::AlternateLinkDistinctTarget,
                &["jalr x2, 0(x3)"][..],
            ),
            (
                IndirectJumpRegisterScenario::LinkAliasesTarget,
                &["jalr x2, 0(x3)", "c.jalr x3"][..],
            ),
        ];
        let mut combinations = 0;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (scenario_index, (scenario, instructions)) in cases.iter().enumerate() {
                for asm in *instructions {
                    let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                        .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.register_operand_config.integer_register_number_range = (0, 31);
                    config
                        .control_flow_execution_config
                        .indirect_jump_register_scenarios = vec![*scenario];
                    let mut rng = StdRng::seed_from_u64(
                        0x494a_554d_505f_0000
                            ^ u64::from(profile.xlen.bits())
                            ^ ((scenario_index as u64) << 8)
                            ^ combinations,
                    );
                    let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                        .unwrap_or_else(|error| {
                            panic!("build {context:?} {scenario:?} `{asm}`: {error}")
                        });
                    let setup = sequence
                        .instruction
                        .sequence_indirect_control_flow_setup()
                        .unwrap_or_else(|| panic!("missing indirect setup: {sequence:#?}"));
                    let target = setup.target_register.get();
                    let link = setup.link_register.get();
                    assert_ne!(target, 0, "{context:?} {scenario:?} `{asm}`");
                    match scenario {
                        IndirectJumpRegisterScenario::DiscardLinkDistinctTarget => {
                            assert_eq!(link, 0);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget => {
                            assert_eq!(link, 1);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::AlternateLinkDistinctTarget => {
                            assert!(link > 1);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::LinkAliasesTarget => {
                            assert_eq!(target, link);
                        }
                    }

                    let (loaded_register, label) = sequence
                        .pre_instructions
                        .iter()
                        .find_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress {
                                rd,
                                label,
                            }) => Some((rd.get(), label.as_str())),
                            _ => None,
                        })
                        .unwrap_or_else(|| panic!("missing target label load: {sequence:#?}"));
                    assert_eq!(loaded_register, target);
                    assert!(label.starts_with(".Lriscv_indirect_"), "{label}");
                    assert!(matches!(
                        sequence.post_instructions.as_slice(),
                        [RiscvInstruction::Pseudo(PseudoInstruction::Nop),
                         RiscvInstruction::Pseudo(PseudoInstruction::Label { name })]
                            if name == label
                    ));
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    combinations += 1;
                }
            }
        }
        assert_eq!(combinations, 14);
    }

    #[test]
    fn indirect_jumps_build_private_instruction_access_fault_resume_capsules() {
        let cases = [
            (
                IndirectJumpRegisterScenario::DiscardLinkDistinctTarget,
                &["jalr x2, 0(x3)", "c.jr x3"][..],
            ),
            (
                IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget,
                &["jalr x2, 0(x3)", "c.jalr x3"][..],
            ),
            (
                IndirectJumpRegisterScenario::AlternateLinkDistinctTarget,
                &["jalr x2, 0(x3)"][..],
            ),
            (
                IndirectJumpRegisterScenario::LinkAliasesTarget,
                &["jalr x2, 0(x3)", "c.jalr x3"][..],
            ),
        ];
        let mut combinations = 0u64;

        for (context, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            for (scenario_index, (scenario, instructions)) in cases.iter().enumerate() {
                for asm in *instructions {
                    let instruction = RiscvInstruction::decode_asm_with_context(asm, context)
                        .unwrap_or_else(|error| panic!("decode {context:?} `{asm}`: {error}"));
                    let mut config = test_random_config();
                    config.isa_profile = profile;
                    config.register_operand_config.integer_register_number_range = (0, 20);
                    config
                        .control_flow_execution_config
                        .indirect_jump_register_scenarios = vec![*scenario];
                    config
                        .control_flow_execution_config
                        .indirect_jump_control_flow_scenarios =
                        vec![IndirectJumpControlFlowScenario::InstructionAccessFaultAndResume];
                    config
                        .instruction_fetch_fault_config
                        .machine_mode_csr_access = true;
                    config
                        .instruction_fetch_fault_config
                        .inaccessible_target_address = Some(0);
                    config
                        .instruction_fetch_fault_config
                        .scratch_register_number_range = (21, 27);
                    let sequence = build_instruction_sequence(
                        instruction,
                        &mut StdRng::seed_from_u64(
                            0x4645_5443_4846_0000
                                ^ u64::from(profile.xlen.bits())
                                ^ ((scenario_index as u64) << 8)
                                ^ combinations,
                        ),
                        &config,
                    )
                    .unwrap_or_else(|error| {
                        panic!("build {context:?} fetch fault {scenario:?} `{asm}`: {error}")
                    });
                    let setup = sequence
                        .instruction
                        .sequence_indirect_control_flow_setup()
                        .expect("instruction-access-fault target must remain an indirect jump");
                    let target = setup.target_register.get();
                    let link = setup.link_register.get();
                    assert_ne!(target, 0);
                    match scenario {
                        IndirectJumpRegisterScenario::DiscardLinkDistinctTarget => {
                            assert_eq!(link, 0);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget => {
                            assert_eq!(link, 1);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::AlternateLinkDistinctTarget => {
                            assert!(link > 1);
                            assert_ne!(target, link);
                        }
                        IndirectJumpRegisterScenario::LinkAliasesTarget => {
                            assert_eq!(target, link);
                        }
                    }

                    let target_loads = sequence
                        .pre_instructions
                        .iter()
                        .filter_map(|instruction| match instruction {
                            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                                rd,
                                immediate,
                                ..
                            }) if rd.get() == target => Some(immediate.as_i64()),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(target_loads, vec![0]);
                    let pre = sequence
                        .pre_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    assert_eq!(pre.first().map(String::as_str), Some(".option push"));
                    assert_eq!(pre.get(1).map(String::as_str), Some(".option norvc"));
                    assert!(pre[2].starts_with("csrrci x"));
                    assert!(pre[2].contains(", mstatus, 8"));
                    assert!(pre.iter().any(|line| {
                        line.starts_with(".Lriscv_fetch_fault_handler_") && line.ends_with(':')
                    }));
                    assert!(pre.iter().any(|line| line == ".balign 4"));
                    assert!(pre.iter().any(|line| line == "mret"));
                    assert!(
                        pre.iter()
                            .any(|line| { line.starts_with("addi x") && line.ends_with(", -1") })
                    );
                    assert_eq!(
                        pre.iter().filter(|line| line.starts_with("bnez x")).count(),
                        1,
                        "only mcause=1 may enter the private resume path"
                    );
                    assert!(pre.iter().any(|line| {
                        line.starts_with(".Lriscv_fetch_fault_delegate_") && line.ends_with(':')
                    }));
                    assert!(
                        pre.iter()
                            .any(|line| line.starts_with("andi x") && line.ends_with(", -4"))
                    );
                    assert!(pre.iter().any(|line| {
                        line.starts_with(".Lriscv_fetch_fault_main_") && line.ends_with(':')
                    }));
                    let compressed = asm.starts_with("c.");
                    assert_eq!(
                        pre.iter()
                            .filter(|line| line.as_str() == ".option rvc")
                            .count(),
                        usize::from(compressed)
                    );

                    let scratch_registers = sequence
                        .pre_instructions
                        .iter()
                        .flat_map(RuntimeOperandAccess::register_operands)
                        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
                        .map(|operand| operand.register.physical_number)
                        .filter(|number| (21..=27).contains(number))
                        .collect::<HashSet<_>>();
                    assert_eq!(scratch_registers.len(), 7, "{sequence:#?}");
                    assert!(!scratch_registers.contains(&target));
                    assert!(!scratch_registers.contains(&link));

                    let post = sequence
                        .post_instructions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>();
                    let body = if compressed {
                        assert_eq!(post.first().map(String::as_str), Some(".option norvc"));
                        &post[1..]
                    } else {
                        post.as_slice()
                    };
                    assert!(body[0] == "nop");
                    assert!(body[1].starts_with("j .Lriscv_fetch_fault_continue_"));
                    assert_eq!(body[1].strip_prefix("j "), body[2].strip_suffix(':'));
                    assert!(body[3].starts_with("csrrw x0, mtval, x"));
                    assert!(body[4].starts_with("csrrw x0, mcause, x"));
                    assert!(body[5].starts_with("csrrw x0, mepc, x"));
                    assert!(body[6].starts_with("csrrw x0, mtvec, x"));
                    assert!(body[7].starts_with("csrrw x0, mstatus, x"));
                    assert_eq!(body[8], ".option pop");
                    assert_sequence_roundtrip_with_context(&sequence, context);
                    combinations += 1;
                }
            }
        }
        assert_eq!(combinations, 14);
    }

    #[test]
    fn indirect_jump_scenarios_reject_missing_incompatible_or_out_of_domain_contracts() {
        let mut rng = StdRng::seed_from_u64(0x494a_554d_505f_4552);
        let decode = |asm| {
            RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"))
        };

        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .indirect_jump_register_scenarios
            .clear();
        let error = build_instruction_sequence(decode("c.jr x8"), &mut rng, &config)
            .expect_err("empty scenario domain must not fall back");
        assert!(error.to_string().contains("requires a nonempty"), "{error}");

        config
            .control_flow_execution_config
            .indirect_jump_register_scenarios =
            vec![IndirectJumpRegisterScenario::LinkAliasesTarget];
        let error = build_instruction_sequence(decode("c.jr x8"), &mut rng, &config)
            .expect_err("C.JR cannot write a link or alias x0 with its target");
        assert!(error.to_string().contains("cannot realize"), "{error}");

        config.register_operand_config.integer_register_number_range = (8, 20);
        let error = build_instruction_sequence(decode("c.jalr x8"), &mut rng, &config)
            .expect_err("C.JALR aliasing requires target x1 inside the configured domain");
        assert!(error.to_string().contains("x8-x20"), "{error}");

        config
            .control_flow_execution_config
            .indirect_jump_register_scenarios = vec![
            IndirectJumpRegisterScenario::DiscardLinkDistinctTarget,
            IndirectJumpRegisterScenario::DiscardLinkDistinctTarget,
        ];
        let error = build_instruction_sequence(decode("jalr x8, 0(x9)"), &mut rng, &config)
            .expect_err("duplicate scenarios must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");
    }

    #[test]
    fn indirect_instruction_access_fault_contracts_reject_missing_or_ambiguous_resources() {
        let decode = || {
            RiscvInstruction::decode_asm_with_context("jalr x8, 0(x9)", IsaDecodeContext::RV64)
                .expect("decode JALR instruction-access-fault contract")
        };
        let fault_topology = vec![IndirectJumpControlFlowScenario::InstructionAccessFaultAndResume];

        let mut config = test_random_config();
        config
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios
            .clear();
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0000),
            &config,
        )
        .expect_err("an empty indirect topology domain must not fall back");
        assert!(error.to_string().contains("requires a nonempty"), "{error}");

        config
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios = fault_topology.clone();
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0001),
            &config,
        )
        .expect_err("a fault topology without M-mode CSR access must fail");
        assert!(
            error.to_string().contains("machine_mode_csr_access"),
            "{error}"
        );

        config
            .instruction_fetch_fault_config
            .machine_mode_csr_access = true;
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0002),
            &config,
        )
        .expect_err("a fault topology without a certified target must fail");
        assert!(
            error.to_string().contains("inaccessible_target_address"),
            "{error}"
        );

        config
            .instruction_fetch_fault_config
            .inaccessible_target_address = Some(1);
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0003),
            &config,
        )
        .expect_err("an odd JALR target must not be silently rounded down");
        assert!(error.to_string().contains("must be even"), "{error}");

        config
            .instruction_fetch_fault_config
            .inaccessible_target_address = Some(0);
        config
            .instruction_fetch_fault_config
            .scratch_register_number_range = (21, 26);
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0004),
            &config,
        )
        .expect_err("six scratch registers must not be accepted as seven");
        assert!(error.to_string().contains("at least seven"), "{error}");

        config
            .instruction_fetch_fault_config
            .scratch_register_number_range = (14, 20);
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0005),
            &config,
        )
        .expect_err("fault scratch must not alias ordinary integer operands");
        assert!(error.to_string().contains("overlaps"), "{error}");

        config
            .instruction_fetch_fault_config
            .scratch_register_number_range = (21, 27);
        config
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios = vec![
            IndirectJumpControlFlowScenario::InstructionAccessFaultAndResume,
            IndirectJumpControlFlowScenario::InstructionAccessFaultAndResume,
        ];
        let error = build_instruction_sequence(
            decode(),
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0006),
            &config,
        )
        .expect_err("duplicate fault topologies must not skew selection");
        assert!(error.to_string().contains("duplicate entry"), "{error}");

        let mut rv32_config = config;
        rv32_config.isa_profile = IsaProfile::rv32();
        rv32_config
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios = fault_topology;
        rv32_config
            .instruction_fetch_fault_config
            .inaccessible_target_address = Some(u64::from(u32::MAX) + 1);
        let instruction =
            RiscvInstruction::decode_asm_with_context("jalr x8, 0(x9)", IsaDecodeContext::RV32)
                .expect("decode RV32 JALR");
        let error = build_instruction_sequence(
            instruction,
            &mut StdRng::seed_from_u64(0x4645_5443_4845_0007),
            &rv32_config,
        )
        .expect_err("an RV64-only target address must not be truncated for RV32");
        assert!(error.to_string().contains("exceeds RV32"), "{error}");
    }

    #[test]
    fn cm_popret_sequence_seeds_the_real_stack_return_slot_on_rv64() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("cm.popret {ra}, 16", IsaDecodeContext::RV64)
                .expect("decode cm.popret");
        let mut config = test_random_config();
        config.memory_access_config.memory_base_address_range = (0x1000, 0x2000);
        config.register_operand_config.integer_register_number_range = (13, 13);
        let mut rng = StdRng::seed_from_u64(0x5a43_4d50_4f50_3634);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe RV64 cm.popret capsule");
        assert_eq!(sequence.pre_instructions.len(), 3, "{sequence:#?}");
        let RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            purpose,
        }) = &sequence.pre_instructions[0]
        else {
            panic!("first setup instruction must initialize sp: {sequence:#?}");
        };
        assert_eq!(rd.get(), 2);
        assert_eq!(*purpose, LoadImmediatePurpose::BaseAddress);
        assert_eq!(immediate.as_i64() % 16, 0);
        assert!((0x1000..=0x1ff0).contains(&(immediate.as_i64() as u64)));

        let setup_label = sequence.pre_instructions[1].to_string();
        let continuation = sequence.post_instructions[1].to_string();
        assert!(setup_label.starts_with("lla x13, .Lriscv_stack_return_"));
        assert_eq!(sequence.pre_instructions[2].to_string(), "sd x13, 8(x2)");
        assert_eq!(sequence.instruction.to_string(), "cm.popret {ra}, 16");
        assert_eq!(sequence.post_instructions[0].to_string(), "nop");
        assert_eq!(
            setup_label.strip_prefix("lla x13, "),
            continuation.strip_suffix(':')
        );
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
    }

    #[test]
    fn cm_popret_sequence_uses_the_rv32_word_slot_layout() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "cm.popretz {ra}, 16",
            IsaDecodeContext::RV32,
        )
        .expect("decode cm.popretz");
        let mut config = test_random_config();
        config.isa_profile = IsaProfile::rv32();
        config.memory_access_config.memory_base_address_range = (0x1000, 0x2000);
        config.register_operand_config.integer_register_number_range = (13, 13);
        let mut rng = StdRng::seed_from_u64(0x5a43_4d50_4f50_3332);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe RV32 cm.popretz capsule");
        assert_eq!(sequence.pre_instructions[2].to_string(), "sw x13, 12(x2)");
        assert_eq!(sequence.instruction.to_string(), "cm.popretz {ra}, 16");
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV32);
    }

    #[test]
    fn cm_push_and_pop_receive_aligned_stack_windows_without_fake_control_flow() {
        let mut config = test_random_config();
        config.memory_access_config.memory_base_address_range = (0x1000, 0x2000);
        let mut rng = StdRng::seed_from_u64(0x5a43_4d50_5354_414b);

        for asm in ["cm.push {ra, s0-s1}, -32", "cm.pop {ra, s0-s1}, 32"] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));

            assert_eq!(sequence.pre_instructions.len(), 1, "{sequence:#?}");
            let RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                rd,
                immediate,
                purpose,
            }) = &sequence.pre_instructions[0]
            else {
                panic!("`{asm}` must initialize sp: {sequence:#?}");
            };
            assert_eq!(rd.get(), 2);
            assert_eq!(*purpose, LoadImmediatePurpose::BaseAddress);
            assert_eq!(immediate.as_i64() % 16, 0);
            assert!(sequence.post_instructions.is_empty());
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn register_and_immediate_csr_writes_restore_state_before_continuing() {
        let mut config = test_random_config();
        config.isa_profile = IsaProfile::rv64();
        config.csr_execution_config.access_scenarios = vec![CsrAccessScenario::Write];
        let mut rng = StdRng::seed_from_u64(0x4353_5257_5249_5445);

        for asm in [
            "csrrw x13, mtvec, x14",
            "csrrwi x15, mstatus, 31",
            "csrrs x16, mie, x17",
            "csrrsi x18, mscratch, 31",
            "csrrc x19, mepc, x20",
            "csrrci x13, mcause, 31",
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}` CSR capsule: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();

            let capsule_start = 1;
            assert!(pre[0].starts_with("li "), "{asm}: {pre:?}");
            assert_eq!(pre[capsule_start], "csrrci x28, mstatus, 8", "{asm}");
            assert_eq!(pre[capsule_start + 1], "csrrw x29, mie, x0", "{asm}");
            assert!(
                pre[capsule_start + 2].starts_with("csrrs x30, "),
                "{asm}: {pre:?}"
            );
            assert_eq!(post.len(), 3, "{asm}: {post:?}");
            assert!(post[0].starts_with("csrrw x31, "), "{asm}: {post:?}");
            assert_eq!(post[1], "csrrw x0, mie, x29", "{asm}");
            assert_eq!(post[2], "csrrw x0, mstatus, x28", "{asm}");
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn read_only_csrs_use_the_architectural_zero_source_without_a_fake_write() {
        let mut config = test_random_config();
        config.isa_profile = IsaProfile::rv64();
        config.register_operand_config.integer_register_number_range = (0, 20);
        let mut rng = StdRng::seed_from_u64(0x4353_525f_5245_4144);

        for (asm, expected) in [
            ("csrrs x13, cycle, x14", "csrrs x13, cycle, x0"),
            ("csrrc x14, vtype, x15", "csrrc x14, vtype, x0"),
            ("csrrsi x15, time, 7", "csrrsi x15, time, 0"),
            ("csrrci x16, hgeip, 31", "csrrci x16, hgeip, 0"),
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build read-only `{asm}`: {error}"));

            assert!(sequence.pre_instructions.is_empty(), "{asm}: {sequence:#?}");
            assert!(
                sequence.post_instructions.is_empty(),
                "{asm}: {sequence:#?}"
            );
            assert_eq!(sequence.instruction.to_string(), expected);
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn writable_set_clear_csrs_can_execute_as_pure_reads_without_a_restore_capsule() {
        let mut config = test_random_config();
        config.register_operand_config.integer_register_number_range = (0, 20);
        config.csr_execution_config.access_scenarios = vec![CsrAccessScenario::PureRead];
        let mut rng = StdRng::seed_from_u64(0x4353_525f_5055_5245);

        for (asm, expected) in [
            ("csrrs x13, mstatus, x14", "csrrs x13, mstatus, x0"),
            ("csrrc x14, mtvec, x15", "csrrc x14, mtvec, x0"),
            ("csrrsi x15, mie, 31", "csrrsi x15, mie, 0"),
            ("csrrci x16, mip, 31", "csrrci x16, mip, 0"),
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build pure read `{asm}`: {error}"));
            assert_eq!(sequence.instruction.to_string(), expected);
            assert!(sequence.pre_instructions.is_empty(), "{asm}: {sequence:#?}");
            assert!(
                sequence.post_instructions.is_empty(),
                "{asm}: {sequence:#?}"
            );
        }
    }

    #[test]
    fn csr_write_patterns_are_typed_and_post_write_readback_is_atomic_with_restore() {
        let mut config = test_random_config();
        config.csr_execution_config.access_scenarios = vec![CsrAccessScenario::Write];
        config.csr_execution_config.write_value_patterns = vec![CsrValuePattern::AllWritableBits];
        let mut rng = StdRng::seed_from_u64(0x4353_525f_5041_5454);
        let instruction = RiscvInstruction::decode_asm_with_context(
            "csrrw x13, mtvec, x14",
            IsaDecodeContext::RV64,
        )
        .expect("decode directed CSR write");

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build directed CSR write/readback capsule");
        assert!(matches!(
            &sequence.pre_instructions[0],
            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                purpose: LoadImmediatePurpose::CsrOperandValue {
                    pattern: CsrValuePattern::AllWritableBits,
                },
                ..
            })
        ));
        assert_eq!(
            sequence.post_instructions[0].to_string(),
            "csrrw x31, mtvec, x30"
        );
        assert_eq!(
            sequence.post_instructions[1].to_string(),
            "csrrw x0, mie, x29"
        );
        assert_eq!(
            sequence.post_instructions[2].to_string(),
            "csrrw x0, mstatus, x28"
        );
    }

    #[test]
    fn csr_readback_contract_requires_a_fourth_disjoint_scratch_register() {
        let mut config = test_random_config();
        config.csr_execution_config.access_scenarios = vec![CsrAccessScenario::Write];
        config.csr_execution_config.scratch_register_number_range = (28, 30);
        let instruction = RiscvInstruction::decode_asm_with_context(
            "csrrw x13, mscratch, x14",
            IsaDecodeContext::RV64,
        )
        .expect("decode CSR write");
        let mut rng = StdRng::seed_from_u64(0x4353_525f_5343_5241);

        let error = build_instruction_sequence(instruction.clone(), &mut rng, &config)
            .expect_err("readback needs four scratch registers");
        assert!(error.to_string().contains("does not contain 4"), "{error}");

        config.csr_execution_config.capture_write_readback = false;
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("three registers suffice when readback is explicitly disabled");
        assert_eq!(
            sequence.post_instructions[0].to_string(),
            "csrrw x0, mscratch, x30"
        );
    }

    #[test]
    fn read_only_csr_register_form_rejects_an_operand_domain_without_x0() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "csrrs x13, cycle, x14",
            IsaDecodeContext::RV64,
        )
        .expect("decode cycle read");
        let config = test_random_config();
        let mut rng = StdRng::seed_from_u64(0x4353_525f_5830_4552);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("x0 is required to suppress a read-only CSR write");
        assert!(
            error.to_string().contains("requires x0"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn csr_write_generation_rejects_missing_or_overlapping_runtime_contracts() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "csrrw x13, mstatus, x14",
            IsaDecodeContext::RV64,
        )
        .expect("decode CSRRW");
        let mut rng = StdRng::seed_from_u64(0x4353_525f_434f_4e54);

        let mut config = RandomConfig {
            isa_profile: IsaProfile::rv64(),
            register_operand_config: RegisterOperandConfig {
                integer_register_number_range: (13, 20),
                ..RegisterOperandConfig::default()
            },
            ..RandomConfig::default()
        };
        config.csr_execution_config.machine_mode_access = true;
        let error = build_instruction_sequence(instruction.clone(), &mut rng, &config)
            .expect_err("CSR writes without a restoration contract must fail");
        assert!(
            error
                .to_string()
                .contains("csr_execution_config.linearize_writes=true"),
            "{error}"
        );

        config.csr_execution_config.linearize_writes = true;
        config.csr_execution_config.scratch_register_number_range = (18, 21);
        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("CSR scratch registers must not alias generated operands");
        assert!(error.to_string().contains("overlaps"), "{error}");
    }

    #[test]
    fn pmp_csr_writes_require_an_unlocked_platform_contract() {
        let instruction = RiscvInstruction::decode_asm_with_context(
            "csrrw x13, pmpcfg0, x14",
            IsaDecodeContext::RV64,
        )
        .expect("decode PMP CSRRW");
        let mut config = test_random_config();
        config.csr_execution_config.pmp_entries_unlocked = false;
        config.csr_execution_config.access_scenarios = vec![CsrAccessScenario::Write];
        let mut rng = StdRng::seed_from_u64(0x504d_505f_4c4f_434b);

        let error = build_instruction_sequence(instruction.clone(), &mut rng, &config)
            .expect_err("unknown PMP lock state must reject a reversible capsule");
        assert!(
            error
                .to_string()
                .contains("csr_execution_config.pmp_entries_unlocked=true"),
            "{error}"
        );

        config.csr_execution_config.pmp_entries_unlocked = true;
        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("unlocked PMP state should permit a reversible CSR capsule");
        assert_eq!(sequence.instruction.to_string(), "csrrw x13, pmpcfg0, x14");
        assert_eq!(
            sequence.post_instructions[0].to_string(),
            "csrrw x31, pmpcfg0, x30"
        );
    }

    #[test]
    fn mret_sequence_returns_to_a_local_machine_mode_continuation_and_restores_csrs() {
        let instruction = RiscvInstruction::decode_asm_with_context("mret", IsaDecodeContext::RV64)
            .expect("decode mret");
        let config = test_random_config();
        let mut rng = StdRng::seed_from_u64(0x4d52_4554_4d4f_4445);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe MRET capsule");
        let pre = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let post = sequence
            .post_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();

        assert_eq!(pre[0], "csrrci x28, mstatus, 8");
        assert_eq!(pre[1], "csrrs x29, mepc, x0");
        assert!(pre[2].starts_with("lla x30, .Lriscv_mret_"));
        assert_eq!(pre[3], "csrrw x0, mepc, x30");
        assert_eq!(pre[4], "li x27, 6144");
        assert_eq!(pre[5], "csrrw x0, mstatus, x27");
        assert_eq!(sequence.instruction.to_string(), "mret");
        assert_eq!(post.len(), 4);
        assert_eq!(post[0], "nop");
        assert_eq!(pre[2].strip_prefix("lla x30, "), post[1].strip_suffix(':'));
        assert_eq!(post[2], "csrrw x0, mepc, x29");
        assert_eq!(post[3], "csrrw x0, mstatus, x28");
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
    }

    #[test]
    fn privileged_return_generation_requires_an_explicit_execution_contract() {
        let instruction = RiscvInstruction::decode_asm_with_context("mret", IsaDecodeContext::RV64)
            .expect("decode mret");
        let config = RandomConfig::default();
        let mut rng = StdRng::seed_from_u64(0x5052_4956_434f_4e54);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("unknown privilege and Zicsr support must reject MRET generation");
        assert!(
            error
                .to_string()
                .contains("privileged_return_config.machine_mode_csr_access=true"),
            "{error}"
        );
    }

    #[test]
    fn mnret_sequence_constructs_an_m_mode_rnmi_return_and_preserves_sticky_nmie() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("mnret", IsaDecodeContext::RV64)
                .expect("decode mnret");
        let config = test_random_config();
        let mut rng = StdRng::seed_from_u64(0x4d4e_5245_545f_4d4d);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe MNRET capsule");
        let pre = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let post = sequence
            .post_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();

        assert_eq!(pre[0], "csrrs x28, mnstatus, x0");
        assert_eq!(pre[1], "csrrs x29, mnepc, x0");
        assert!(pre[2].starts_with("lla x30, .Lriscv_mnret_"));
        assert_eq!(pre[3], "csrrw x0, mnepc, x30");
        assert_eq!(pre[4], "li x27, 6144");
        assert_eq!(pre[5], "csrrw x0, mnstatus, x27");
        assert_eq!(sequence.instruction.to_string(), "mnret");
        assert_eq!(post.len(), 4);
        assert_eq!(post[0], "nop");
        assert_eq!(pre[2].strip_prefix("lla x30, "), post[1].strip_suffix(':'));
        assert_eq!(post[2], "csrrw x0, mnepc, x29");
        assert_eq!(post[3], "csrrw x0, mnstatus, x28");
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
    }

    #[test]
    fn mnret_sequence_roundtrips_on_rv32() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("mnret", IsaDecodeContext::RV32)
                .expect("decode RV32 mnret");
        let mut config = test_random_config();
        config.isa_profile = IsaProfile::rv32();
        let mut rng = StdRng::seed_from_u64(0x4d4e_5245_545f_3332);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe RV32 MNRET capsule");

        assert_eq!(sequence.instruction.to_string(), "mnret");
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV32);
    }

    #[test]
    fn mnret_generation_requires_explicit_permission_to_construct_rnmi_state() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("mnret", IsaDecodeContext::RV64)
                .expect("decode mnret");
        let mut config = RandomConfig::default();
        config.privileged_return_config.machine_mode_csr_access = true;
        let mut rng = StdRng::seed_from_u64(0x4d4e_5245_545f_4552);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("unknown RNMI context must reject MNRET generation");
        assert!(
            error
                .to_string()
                .contains("privileged_return_config.software_constructed_rnmi_context=true"),
            "{error}"
        );
    }

    #[test]
    fn dret_sequence_enters_debug_immediately_before_the_generated_instruction() {
        for (ctx, profile) in [
            (IsaDecodeContext::RV32, IsaProfile::rv32()),
            (IsaDecodeContext::RV64, IsaProfile::rv64()),
        ] {
            let instruction =
                RiscvInstruction::decode_asm_with_context("dret", ctx).expect("decode DRET");
            let mut config = RandomConfig {
                isa_profile: profile,
                ..RandomConfig::default()
            };
            config.privileged_return_config.external_debug_mode = true;
            let mut rng = StdRng::seed_from_u64(0x4452_4554_4442_474d);

            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .expect("build a real Debug Mode DRET capsule");
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();

            assert_eq!(pre.len(), 2);
            assert!(pre[0].starts_with("lla x30, .Lriscv_dret_"));
            assert_eq!(pre[1], "ebreak");
            assert_eq!(sequence.instruction.to_string(), "dret");
            assert_eq!(post.len(), 2);
            assert_eq!(post[0], "nop");
            assert_eq!(pre[0].strip_prefix("lla x30, "), post[1].strip_suffix(':'));
            assert_sequence_roundtrip_with_context(&sequence, ctx);
        }
    }

    #[test]
    fn dret_generation_requires_an_explicit_external_debug_controller() {
        let instruction = RiscvInstruction::decode_asm_with_context("dret", IsaDecodeContext::RV64)
            .expect("decode DRET");
        let config = RandomConfig::default();
        let mut rng = StdRng::seed_from_u64(0x4452_4554_4552_524f);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("ordinary privilege modes must reject DRET generation");
        assert!(
            error
                .to_string()
                .contains("privileged_return_config.external_debug_mode=true"),
            "{error}"
        );
    }

    #[test]
    fn unbounded_wait_generation_requires_an_explicit_forward_progress_strategy() {
        let config = RandomConfig::default();
        let mut rng = StdRng::seed_from_u64(0x5741_4954_434f_4e54);

        for asm in ["wfi", "wrs.nto"] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let error = build_instruction_sequence(instruction, &mut rng, &config)
                .expect_err("missing wait strategy must reject potentially unbounded generation");
            assert!(
                error
                    .to_string()
                    .contains("wait_config.supervisor_tw_trap=true"),
                "{asm}: {error}"
            );
        }
    }

    #[test]
    fn bounded_wait_sequences_use_supervisor_tw_and_restore_machine_trap_state() {
        let mut config = test_random_config();
        config.wait_config.supervisor_tw_trap = true;
        let mut rng = StdRng::seed_from_u64(0x5741_4954_5457_5452);

        for asm in ["wfi", "wrs.nto"] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build bounded `{asm}` capsule: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();

            assert_eq!(pre[0], "csrrci x20, mstatus, 8");
            assert_eq!(pre[1], "csrrs x21, mtvec, x0");
            assert_eq!(pre[2], "csrrs x22, medeleg, x0");
            assert_eq!(pre[3], "csrrs x23, mepc, x0");
            assert_eq!(pre[4], "csrrs x24, mcause, x0");
            assert_eq!(pre[5], "csrrs x25, mtval, x0");
            assert!(pre[6].starts_with("lla x27, .Lriscv_wait_supervisor_"));
            assert_eq!(pre[7], "csrrw x0, mepc, x27");
            assert!(pre[8].starts_with("lla x28, .Lriscv_wait_trap_"));
            assert_eq!(pre[9], "csrrw x0, mtvec, x28");
            assert_eq!(pre[10], "csrrw x0, medeleg, x0");
            assert_eq!(pre[11], "li x26, 2099200");
            assert_eq!(pre[12], "csrrw x0, mstatus, x26");
            assert_eq!(pre[13], "mret");
            assert_eq!(pre[6].strip_prefix("lla x27, "), pre[14].strip_suffix(':'));
            assert_eq!(sequence.instruction.to_string(), asm);

            assert_eq!(post.len(), 15);
            assert_eq!(post[0], "ecall");
            assert_eq!(post[1], ".balign 4");
            assert_eq!(pre[8].strip_prefix("lla x28, "), post[2].strip_suffix(':'));
            assert!(post[3].starts_with("lla x27, .Lriscv_wait_resume_"));
            assert_eq!(post[4], "csrrw x0, mepc, x27");
            assert_eq!(post[5], "li x26, 6144");
            assert_eq!(post[6], "csrrw x0, mstatus, x26");
            assert_eq!(post[7], "mret");
            assert_eq!(post[3].strip_prefix("lla x27, "), post[8].strip_suffix(':'));
            assert_eq!(post[9], "csrrw x0, mtval, x25");
            assert_eq!(post[10], "csrrw x0, mcause, x24");
            assert_eq!(post[11], "csrrw x0, mepc, x23");
            assert_eq!(post[12], "csrrw x0, medeleg, x22");
            assert_eq!(post[13], "csrrw x0, mtvec, x21");
            assert_eq!(post[14], "csrrw x0, mstatus, x20");
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn bounded_wait_sequences_roundtrip_on_rv32() {
        let mut config = test_random_config();
        config.isa_profile = IsaProfile::rv32();
        config.wait_config.supervisor_tw_trap = true;
        let mut rng = StdRng::seed_from_u64(0x5741_4954_5256_3332);

        for asm in ["wfi", "wrs.nto"] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV32)
                    .unwrap_or_else(|error| panic!("decode RV32 `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build bounded RV32 `{asm}` capsule: {error}"));

            assert_eq!(sequence.instruction.to_string(), asm);
            assert!(
                sequence
                    .pre_instructions
                    .iter()
                    .any(|instruction| instruction.to_string() == "li x26, 2099200")
            );
            assert!(
                sequence
                    .post_instructions
                    .iter()
                    .any(|instruction| instruction.to_string() == "mret")
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV32);
        }
    }

    #[test]
    fn sret_sequence_returns_through_a_private_machine_trap_and_restores_state() {
        let instruction = RiscvInstruction::decode_asm_with_context("sret", IsaDecodeContext::RV64)
            .expect("decode sret");
        let config = test_random_config();
        let mut rng = StdRng::seed_from_u64(0x5352_4554_534d_4f44);

        let sequence = build_instruction_sequence(instruction, &mut rng, &config)
            .expect("build a safe SRET capsule");
        let pre = sequence
            .pre_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let post = sequence
            .post_instructions
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();

        assert_eq!(pre[0], "csrrci x20, mstatus, 8");
        assert_eq!(pre[1], "csrrs x21, sepc, x0");
        assert_eq!(pre[2], "csrrs x22, mtvec, x0");
        assert_eq!(pre[3], "csrrs x23, medeleg, x0");
        assert_eq!(pre[4], "csrrs x24, mepc, x0");
        assert_eq!(pre[5], "csrrs x25, mcause, x0");
        assert_eq!(pre[6], "csrrs x26, mtval, x0");
        assert!(pre[7].starts_with("lla x28, .Lriscv_sret_supervisor_"));
        assert_eq!(pre[8], "csrrw x0, sepc, x28");
        assert!(pre[9].starts_with("lla x29, .Lriscv_sret_trap_"));
        assert_eq!(pre[10], "csrrw x0, mtvec, x29");
        assert_eq!(pre[11], "csrrw x0, medeleg, x0");
        assert_eq!(pre[12], "li x27, 256");
        assert_eq!(pre[13], "csrrw x0, mstatus, x27");
        assert_eq!(sequence.instruction.to_string(), "sret");

        assert_eq!(post.len(), 18);
        assert_eq!(post[0], "nop");
        assert_eq!(pre[7].strip_prefix("lla x28, "), post[1].strip_suffix(':'));
        assert_eq!(post[2], "ecall");
        assert_eq!(post[3], ".balign 4");
        assert_eq!(pre[9].strip_prefix("lla x29, "), post[4].strip_suffix(':'));
        assert!(post[5].starts_with("lla x28, .Lriscv_sret_resume_"));
        assert_eq!(post[6], "csrrw x0, mepc, x28");
        assert_eq!(post[7], "li x27, 6144");
        assert_eq!(post[8], "csrrw x0, mstatus, x27");
        assert_eq!(post[9], "mret");
        assert_eq!(
            post[5].strip_prefix("lla x28, "),
            post[10].strip_suffix(':')
        );
        assert_eq!(post[11], "csrrw x0, mtval, x26");
        assert_eq!(post[12], "csrrw x0, mcause, x25");
        assert_eq!(post[13], "csrrw x0, mepc, x24");
        assert_eq!(post[14], "csrrw x0, sepc, x21");
        assert_eq!(post[15], "csrrw x0, medeleg, x23");
        assert_eq!(post[16], "csrrw x0, mtvec, x22");
        assert_eq!(post[17], "csrrw x0, mstatus, x20");
        assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
    }

    #[test]
    fn table_jump_generation_requires_an_explicit_writable_jvt_contract() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("cm.jt 31", IsaDecodeContext::RV64)
                .expect("decode cm.jt");
        let mut config = test_random_config();
        config.table_jump_config.jvt_writable = false;
        let mut rng = StdRng::seed_from_u64(0x4a56_545f_524f_0000);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("read-only or unknown JVT behavior must reject table-jump generation");
        assert!(
            error
                .to_string()
                .contains("table_jump_config.jvt_writable=true"),
            "{error}"
        );
    }

    #[test]
    fn table_jump_sequences_install_the_selected_entry_and_restore_jvt() {
        let mut config = test_random_config();
        config.table_jump_config.jvt_writable = true;
        let mut rng = StdRng::seed_from_u64(0x4a56_545f_5441_424c);

        for (asm, expected_zero_fill) in [("cm.jt 31", 248), ("cm.jalt 255", 2040)] {
            let instruction =
                RiscvInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
                    .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
            let sequence = build_instruction_sequence(instruction, &mut rng, &config)
                .unwrap_or_else(|error| panic!("build `{asm}`: {error}"));
            let pre = sequence
                .pre_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            let post = sequence
                .post_instructions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();

            assert!(pre[0].starts_with("j .Lriscv_jvt_setup_"), "{pre:#?}");
            assert_eq!(pre[1], ".balign 64");
            assert!(pre[2].starts_with(".Lriscv_jvt_table_"));
            assert_eq!(pre[3], format!(".zero {expected_zero_fill}"));
            assert!(pre[4].starts_with(".dword .Lriscv_jvt_target_"));
            assert!(pre[5].starts_with(".Lriscv_jvt_setup_"));
            assert!(pre[6].starts_with("lla x30, .Lriscv_jvt_table_"));
            assert_eq!(pre[7], "csrrw x31, jvt, x30");
            assert_eq!(sequence.instruction.to_string(), asm);
            assert_eq!(post[0], "nop");
            assert!(post[1].starts_with(".Lriscv_jvt_target_"));
            assert_eq!(post[2], "csrrw x0, jvt, x31");

            assert_eq!(
                pre[0].strip_prefix("j ").map(|label| format!("{label}:")),
                Some(pre[5].clone())
            );
            assert_eq!(
                pre[4]
                    .strip_prefix(".dword ")
                    .map(|label| format!("{label}:")),
                Some(post[1].clone())
            );
            assert_sequence_roundtrip_with_context(&sequence, IsaDecodeContext::RV64);
        }
    }

    #[test]
    fn zcmp_stack_sequences_reject_memory_windows_smaller_than_the_frame() {
        let instruction =
            RiscvInstruction::decode_asm_with_context("cm.push {ra}, -16", IsaDecodeContext::RV64)
                .expect("decode cm.push");
        let mut config = test_random_config();
        config.memory_access_config.memory_base_address_range = (0x1000, 0x1007);
        let mut rng = StdRng::seed_from_u64(0x5a43_4d50_534d_414c);

        let error = build_instruction_sequence(instruction, &mut rng, &config)
            .expect_err("an eight-byte window cannot hold a sixteen-byte frame");
        assert!(
            error.to_string().contains("no aligned stack pointer"),
            "{error}"
        );
    }

    #[test]
    fn separated_instruction_sequence_parses_expected_structure() {
        let asm = "li x8, 16\nfadd.s f1, f2, f3, dyn\nfrflags x9";
        let sequence = InstructionSequence::<RiscvInstruction>::decode_asm_with_context(
            asm,
            IsaDecodeContext::RV64,
        )
        .expect("expected sequence to parse");

        assert_eq!(sequence.encode_asm(), asm);
        assert_eq!(
            sequence.pre_instructions,
            &[RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                rd: IntegerRegister::new(8).expect("valid register"),
                immediate: XLenImmediate::X64(16),
                purpose: riscv_instruction_types::LoadImmediatePurpose::Generic,
            })]
        );
        assert_eq!(
            sequence.post_instructions,
            &[RiscvInstruction::Pseudo(PseudoInstruction::ReadFflags {
                rd: IntegerRegister::new(9).expect("valid register"),
            })]
        );

        let mut unified = Vec::with_capacity(
            sequence.pre_instructions.len() + 1 + sequence.post_instructions.len(),
        );
        unified.extend(sequence.pre_instructions.iter().cloned());
        unified.push(sequence.instruction.clone());
        unified.extend(sequence.post_instructions.iter().cloned());
        assert_eq!(unified.len(), 3);
        assert!(matches!(unified[0], RiscvInstruction::Pseudo(_)));
        assert!(matches!(
            unified[1],
            RiscvInstruction::RV32(_) | RiscvInstruction::RV64(_)
        ));
        assert!(matches!(unified[2], RiscvInstruction::Pseudo(_)));
    }

    #[test]
    fn separated_instruction_sequence_rejects_ambiguous_multiline_asm() {
        let err = InstructionSequence::<RiscvInstruction>::decode_asm_with_context(
            "frflags x1\nfrflags x2",
            IsaDecodeContext::RV64,
        )
        .expect_err("expected ambiguous sequence to be rejected");
        assert!(
            err.to_string()
                .contains("could not identify a unique main instruction line"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn separated_instruction_sequence_json_roundtrips_with_pseudos() {
        let asm = "li x8, 16\nfadd.s f1, f2, f3, dyn\nfrflags x9";
        let sequence = InstructionSequence::<RiscvInstruction>::decode_asm_with_context(
            asm,
            IsaDecodeContext::RV64,
        )
        .expect("expected sequence to parse");

        let json = serde_json::to_string(&sequence).expect("serialize sequence");
        let decoded: InstructionSequence<RiscvInstruction> =
            serde_json::from_str(&json).expect("deserialize sequence");

        assert_eq!(decoded, sequence);
        assert_eq!(decoded.encode_asm(), asm);
        decoded
            .validate_for_profile(IsaProfile::new(XLen::X64, Some(FLen::F32)))
            .expect("sequence should validate under matching profile");
        decoded
            .validate_for_profile(IsaProfile::rv64())
            .expect_err("frflags pseudo should fail without floating support");
    }

    #[test]
    fn separated_self_generated_asm_roundtrips_for_all_extensions() {
        const SAMPLE_COUNT: usize = 64;

        for (idx, extension) in all::<RV32Extensions>()
            .filter(|extension| extension.instruction_count() != 0)
            .enumerate()
        {
            let config = rv32_test_random_config(extension);
            assert_random_generation_roundtrip_with_context(
                &format!("separated::{extension:?}"),
                SAMPLE_COUNT,
                0x5256_3332_0000_0000u64 + idx as u64,
                &config,
                IsaDecodeContext::RV32,
                |rng, config| extension.random_sequence_with_rng(rng, config),
            );
        }

        for (idx, extension) in all::<RV64Extensions>()
            .filter(|extension| extension.instruction_count() != 0)
            .enumerate()
        {
            let config = rv64_test_random_config(extension);
            assert_random_generation_roundtrip_with_context(
                &format!("separated::{extension:?}"),
                SAMPLE_COUNT,
                0x5256_3634_0000_0000u64 + idx as u64,
                &config,
                IsaDecodeContext::RV64,
                |rng, config| extension.random_sequence_with_rng(rng, config),
            );
        }
    }

    #[test]
    fn test_all_separated_instructions() {
        let _ = std::fs::remove_file("output.o");
        let _ = std::fs::remove_dir_all("error_logs");

        fn toolchain_unsupported_reason(name: &str, details: &str) -> Option<String> {
            if name.contains("Zalasr") {
                return Some(details.to_string());
            }

            let details_lower = details.to_lowercase();
            let unsupported = details_lower.contains("unknown prefixed isa extension")
                || details_lower.contains("unknown isa extension")
                || details_lower.contains("unrecognized opcode")
                || details_lower.contains("requires the following: rv64i");

            unsupported.then(|| details.to_string())
        }

        let parallelism = resolve_parallelism();

        let rv32_extensions = collect_rv32_extensions();
        let mut results = run_in_parallel(rv32_extensions, run_rv32_extension, parallelism);

        let rv64_extensions = collect_rv64_extensions();
        results.extend(run_in_parallel(
            rv64_extensions,
            run_rv64_extension,
            parallelism,
        ));

        let mut failed_cases = Vec::new();
        let mut skipped_cases: Vec<(String, String)> = Vec::new();

        for result in results {
            match &result.outcome {
                TestOutcome::Failure { details } => {
                    if let Some(reason) = toolchain_unsupported_reason(&result.name, details) {
                        skipped_cases.push((result.name.clone(), reason));
                    } else {
                        failed_cases.push(result);
                    }
                }
                TestOutcome::Skipped { reason } => {
                    skipped_cases.push((result.name.clone(), reason.clone()));
                }
                TestOutcome::Success => {}
            }
        }

        if !skipped_cases.is_empty() {
            println!("跳过的用例 (当前 GNU 工具链不支持对应 -march):");
            for (name, reason) in &skipped_cases {
                println!("- {}: {}", name, reason);
            }
        }

        if failed_cases.is_empty() {
            println!("无失败用例");
        } else {
            println!("失败的测试:");
            for case in &failed_cases {
                if let TestOutcome::Failure { details, .. } = &case.outcome {
                    println!("- {}: {}", case.name, details);
                }
            }
        }

        if let Ok(entries) = std::fs::read_dir(".") {
            for entry in entries.flatten() {
                if let Some(filename) = entry.file_name().to_str() {
                    if filename.starts_with("test_") && filename.ends_with(".S") {
                        let _ = std::fs::remove_file(filename);
                    }
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir(".") {
            for entry in entries.flatten() {
                if let Some(filename) = entry.file_name().to_str() {
                    if filename.starts_with("output_") && filename.ends_with(".o") {
                        let _ = std::fs::remove_file(filename);
                    }
                }
            }
        }

        if failed_cases.is_empty() {
            return;
        }

        panic!("测试失败！有 {} 个测试用例失败", failed_cases.len());
    }
}
