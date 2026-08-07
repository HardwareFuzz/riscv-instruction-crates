use crate::*;
use std::collections::BTreeSet;

#[test]
fn control_flow_immediates_randomize_to_bounded_nontrivial_redirects() {
    let mut rng = rand::rng();
    let config = RandomConfig::default();

    let branch = LinearBranchImmediate::<12>::random_with_rng(&mut rng, &config)
        .expect("branch continuation must be representable");
    let compressed = LinearCompressedBranchImmediate::<11>::random_with_rng(&mut rng, &config)
        .expect("compressed continuation must be representable");
    let jalr = LinearJalrImmediate::<12>::random_with_rng(&mut rng, &config)
        .expect("jalr zero offset must be representable");

    assert_eq!(branch.get(), 8);
    assert_eq!(compressed.get(), 6);
    assert_eq!(jalr.get(), 0);
}

#[test]
fn edge_case_probability_has_consistent_boundary_semantics() {
    let mut rng = rand::rng();
    let mut config = RandomConfig {
        edge_case_probability: 0.0,
        ..RandomConfig::default()
    };
    assert!(!should_prefer_edge_case(&mut rng, &config, true));
    assert!(!should_prefer_edge_case(&mut rng, &config, false));

    config.edge_case_probability = 1.0;
    assert!(should_prefer_edge_case(&mut rng, &config, true));
    assert!(!should_prefer_edge_case(&mut rng, &config, false));

    config.edge_case_probability = f64::NAN;
    let error = config
        .validate()
        .expect_err("NaN edge-case probability must be rejected at generation entrypoints");
    assert_eq!(error.ty(), "RandomConfig");
    assert!(error.to_string().contains("edge_case_probability"));
    let generation_error = RoundingMode::random_with_rng(&mut rng, &config)
        .expect_err("a public operand generator must propagate invalid configuration");
    assert_eq!(generation_error.ty(), "RandomConfig");
}

#[test]
fn register_dependency_config_requires_an_explicit_enabled_or_disabled_state() {
    let mut config = RandomConfig::default();
    config
        .validate()
        .expect("default dependency strategy is off");

    config.register_dependency_config = RegisterDependencyConfig {
        patterns: vec![RegisterDependencyPattern::Raw],
        chain_ratio: 0.5,
        chain_length_range: (2, 8),
    };
    config
        .validate()
        .expect("complete dependency strategy is valid");

    config.register_dependency_config.patterns.clear();
    let error = config
        .validate()
        .expect_err("nonzero dependency ratio needs a pattern");
    assert!(error.to_string().contains("patterns is empty"));

    config.register_dependency_config = RegisterDependencyConfig {
        patterns: vec![RegisterDependencyPattern::Raw],
        chain_ratio: 0.0,
        chain_length_range: (2, 8),
    };
    let error = config
        .validate()
        .expect_err("a configured pattern needs a nonzero ratio");
    assert!(error.to_string().contains("patterns is nonempty"));

    config.register_dependency_config = RegisterDependencyConfig {
        patterns: vec![
            RegisterDependencyPattern::Raw,
            RegisterDependencyPattern::Raw,
        ],
        chain_ratio: 0.5,
        chain_length_range: (2, 8),
    };
    let error = config
        .validate()
        .expect_err("duplicate dependency patterns are ambiguous weighting");
    assert!(error.to_string().contains("duplicate entry Raw"));

    config.register_dependency_config = RegisterDependencyConfig {
        patterns: vec![RegisterDependencyPattern::Waw],
        chain_ratio: 0.5,
        chain_length_range: (1, 8),
    };
    let error = config
        .validate()
        .expect_err("one instruction cannot form a dependency");
    assert!(error.to_string().contains("2 <= min <= max"));

    config.register_dependency_config = RegisterDependencyConfig::default();
    config.vector_register_dependency_config = RegisterDependencyConfig {
        patterns: vec![RegisterDependencyPattern::ResultFeedback],
        chain_ratio: 1.0,
        chain_length_range: (2, 4),
    };
    config
        .validate()
        .expect("a complete vector dependency strategy is independent and valid");

    config.vector_register_dependency_config.patterns.clear();
    let error = config
        .validate()
        .expect_err("vector dependencies must not inherit scalar patterns");
    assert!(
        error
            .to_string()
            .contains("vector_register_dependency_config.patterns is empty")
    );
}

#[test]
fn random_config_rejects_invalid_global_probabilities_and_ranges() {
    let mut config = RandomConfig::default();
    config
        .control_flow_execution_config
        .conditional_branch_taken_probability = 1.01;
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("conditional_branch_taken_probability")
    );

    let mut config = RandomConfig::default();
    config.vector_execution_config.masked_operation_probability = f64::INFINITY;
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("masked_operation_probability")
    );

    let mut config = RandomConfig::default();
    config.register_operand_config.integer_register_number_range = (12, 11);
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("integer_register_number_range")
    );

    let mut config = RandomConfig::default();
    config
        .memory_access_config
        .memory_base_register_number_range = (0, 32);
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("memory_base_register_number_range")
    );

    let mut config = RandomConfig {
        isa_profile: IsaProfile::rv32(),
        ..RandomConfig::default()
    };
    config.memory_access_config.memory_base_address_range =
        (u64::from(u32::MAX), u64::from(u32::MAX) + 1);
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("exceeds RV32 address space")
    );

    let mut config = RandomConfig::default();
    config.vector_execution_config.active_element_count_range = (0, 1);
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("active_element_count_range")
    );

    let mut config = RandomConfig::default();
    config.vector_execution_config.sew_bits = vec![8];
    config.vector_execution_config.floating_sew_bits = vec![8];
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("unsupported floating SEW 8")
    );

    let mut config = RandomConfig::default();
    config.vector_execution_config.sew_bits = vec![8, 16];
    config.vector_execution_config.floating_sew_bits = vec![32];
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("absent from sew_bits")
    );

    let mut config = RandomConfig::default();
    config.vector_execution_config.vxrm_values = vec![0, 1, 2, 3, 4];
    assert!(
        config
            .validate()
            .unwrap_err()
            .to_string()
            .contains("reserved VXRM encoding 4")
    );
}

#[test]
fn rounding_mode_random_generation_excludes_reserved_encodings() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        edge_case_probability: 1.0,
        ..RandomConfig::default()
    };

    for _ in 0..256 {
        let rounding_mode = RoundingMode::random_with_rng(&mut rng, &config)
            .expect("forced-edge rounding-mode generation must remain legal");
        assert!([0, 1, 2, 3, 4, 7].contains(&rounding_mode.get()));
    }
}

#[test]
fn scalar_float_and_vector_samplers_honor_forced_edge_mode() {
    let mut rng = rand::rng();
    let mut config = RandomConfig {
        edge_case_probability: 1.0,
        ..RandomConfig::default()
    };
    config
        .scalar_integer_execution_config
        .generic_value_patterns = vec![
        ScalarIntegerValuePattern::Zero,
        ScalarIntegerValuePattern::One,
        ScalarIntegerValuePattern::NegativeOne,
        ScalarIntegerValuePattern::SignedMinimum,
        ScalarIntegerValuePattern::SignedMaximum,
        ScalarIntegerValuePattern::SignedBoundaryNeighbors,
    ];

    let signed_edges = [-2048, -2047, -1, 0, 1, 2046, 2047];
    for _ in 0..128 {
        assert!(signed_edges.contains(&sample_signed_value(&mut rng, -2048, 2047, 12, &config)));
    }

    let f32_edges = [
        0x0000_0000u32,
        0x8000_0000,
        0x3f80_0000,
        0xbf80_0000,
        0x7f80_0000,
        0xff80_0000,
        0x7f7f_ffff,
        0xff7f_ffff,
        0x0080_0000,
        0x8080_0000,
        0x007f_ffff,
        0x807f_ffff,
        0x0000_0001,
        0x8000_0001,
        0x7fc0_0000,
        0xffc0_0000,
        0x7fc0_0001,
        0x7f80_0001,
        0xff80_0001,
        0x3f7f_ffff,
    ];
    for _ in 0..128 {
        assert!(f32_edges.contains(&(sample_float_bits(&mut rng, 32, &config) as u32)));
    }

    let vector_edges = [
        0u64,
        u32::MAX as u64,
        1,
        1 << 31,
        (1 << 31) - 1,
        0x5555_5555,
        0xaaaa_aaaa,
        0x0f0f_0f0f,
        0xf0f0_f0f0,
        0x0101_0101,
    ];
    for _ in 0..128 {
        assert!(vector_edges.contains(&sample_vector_pattern(&mut rng, 32, &config)));
    }
}

#[test]
fn xlen_immediates_include_full_width_signed_edges() {
    let mut rng = rand::rng();
    let mut config = RandomConfig {
        isa_profile: IsaProfile::rv64(),
        edge_case_probability: 1.0,
        ..RandomConfig::default()
    };
    config
        .scalar_integer_execution_config
        .generic_value_patterns = vec![
        ScalarIntegerValuePattern::Zero,
        ScalarIntegerValuePattern::One,
        ScalarIntegerValuePattern::NegativeOne,
        ScalarIntegerValuePattern::SignedMinimum,
        ScalarIntegerValuePattern::SignedMaximum,
        ScalarIntegerValuePattern::SignedBoundaryNeighbors,
    ];
    let expected = [
        i64::MIN,
        i64::MIN + 1,
        -0x8000_0000,
        -0x8001,
        -0x8000,
        -0x801,
        -0x800,
        -0x81,
        -0x80,
        -2,
        -1,
        0,
        1,
        2,
        0x7f,
        0x80,
        0x7ff,
        0x800,
        0x7fff,
        0x8000,
        0x7fff_ffff,
        0x8000_0000,
        i64::MAX - 1,
        i64::MAX,
    ];
    for _ in 0..256 {
        let value = XLenImmediate::random_with_rng(&mut rng, &config)
            .expect("RV64 forced-edge immediate generation must succeed")
            .as_i64();
        assert!(expected.contains(&value), "unexpected RV64 edge {value}");
    }
}

#[test]
fn coverage_cycle_visits_every_semantic_candidate_without_random_starvation() {
    let mut rng = rand::rng();
    let mut config = RandomConfig {
        edge_case_probability: 1.0,
        generation_coverage_config: GenerationCoverageConfig {
            selection_mode: GenerationSelectionMode::CoverageCycle,
            cycle_index: 0,
        },
        ..RandomConfig::default()
    };
    config
        .scalar_integer_execution_config
        .generic_value_patterns = vec![
        ScalarIntegerValuePattern::Zero,
        ScalarIntegerValuePattern::AllOnes,
        ScalarIntegerValuePattern::AlternatingBitsLow,
        ScalarIntegerValuePattern::SparseBits,
    ];

    let expected = std::collections::BTreeSet::from([
        0u64,
        u64::MAX,
        0x5555_5555_5555_5555,
        0x8000_0100_0010_0001,
    ]);
    let observed = (0..4)
        .map(|cycle_index| {
            config.generation_coverage_config.cycle_index = cycle_index;
            sample_unsigned_value(&mut rng, 0, u64::MAX, 64, &config)
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(observed, expected);

    let chosen = (0..7)
        .map(|cycle_index| {
            config.generation_coverage_config.cycle_index = cycle_index;
            choose_generation_candidate_index(&mut rng, &config, 7, "test-domain")
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(chosen, (0..7).collect());
}

#[test]
fn rich_scalar_integer_domains_cover_narrow_width_and_bit_position_hazards() {
    let names = ScalarIntegerValuePattern::ALL
        .into_iter()
        .map(ScalarIntegerValuePattern::as_str)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(names.len(), ScalarIntegerValuePattern::ALL.len());

    assert_eq!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::WalkingOne, 64).len(),
        64
    );
    assert_eq!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::WalkingZero, 32).len(),
        32
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::ByteBoundaryNeighborhood, 64)
            .contains(&0x100)
    );
    assert!(
        scalar_integer_values_for_pattern(
            ScalarIntegerValuePattern::HalfwordBoundaryNeighborhood,
            64
        )
        .contains(&0x1_0000)
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::WordBoundaryNeighborhood, 64)
            .contains(&0x1_0000_0000)
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::SignExtendedNarrow, 64)
            .contains(&0xffff_ffff_ffff_ff80)
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::ZeroExtendedNarrow, 64)
            .contains(&0x80)
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::CarryPropagation, 64)
            .contains(&0x0000_ffff_ffff_ffff)
    );
    assert!(
        scalar_integer_values_for_pattern(ScalarIntegerValuePattern::ByteLaneSentinel, 64)
            .contains(&0x0123_4567_89ab_cdef)
    );
    assert!(
        scalar_integer_values_for_pattern(
            ScalarIntegerValuePattern::Rv64LowWordWithHighWordNoise,
            32
        )
        .is_empty()
    );

    for pattern in ScalarIntegerValuePattern::ALL {
        if pattern == ScalarIntegerValuePattern::SeededHighEntropy {
            continue;
        }
        for value in scalar_integer_values_for_pattern(pattern, 64) {
            assert!(
                classify_scalar_integer_value(value, 64).contains(&pattern),
                "{pattern:?} failed to classify generated value 0x{value:016x}"
            );
        }
    }
    assert_eq!(
        classify_scalar_integer_value(0xd3b5_7a91_c468_2ef0, 64),
        vec![ScalarIntegerValuePattern::SeededHighEntropy]
    );
}

#[test]
fn comprehensive_integer_profile_is_valid_and_rejects_ambiguous_value_domains() {
    let mut config = RandomConfig {
        scalar_integer_execution_config: ScalarIntegerExecutionConfig::comprehensive_directed(),
        lr_sc_execution_config: LrScExecutionConfig {
            store_conditional_scenarios: vec![
                StoreConditionalScenario::ConstrainedLoopEventuallySucceeds,
                StoreConditionalScenario::ForcedFailureByInterveningSc,
            ],
            eventuality_region: true,
            reservation_set_has_no_external_writers: true,
            trap_handlers_preserve_forced_failure: true,
        },
        ..RandomConfig::default()
    };
    config
        .validate()
        .expect("comprehensive directed integer profile must be structurally valid");

    config
        .scalar_integer_execution_config
        .generic_value_patterns
        .push(ScalarIntegerValuePattern::Zero);
    let error = config
        .validate()
        .expect_err("duplicate value patterns must not create implicit weighting");
    assert!(error.to_string().contains("generic_value_patterns"));
}

#[test]
fn address_generation_targets_alignment_and_page_boundaries_in_edge_mode() {
    let mut rng = rand::rng();
    let min = 0x1003;
    let max = 0x30f5;
    let config = RandomConfig {
        isa_profile: IsaProfile::rv64(),
        memory_access_config: MemoryAccessConfig {
            memory_base_address_range: (min, max),
            ..MemoryAccessConfig::default()
        },
        edge_case_probability: 1.0,
        ..RandomConfig::default()
    };

    for _ in 0..256 {
        let address = XLenAddress::random_with_rng(&mut rng, &config)
            .expect("configured RV64 address range is valid")
            .as_u64();
        let near_range_edge = address <= min + 1 || address >= max - 1;
        let near_architectural_boundary = [2u64, 4, 8, 16, 64, 4096, 2 * 1024 * 1024]
            .into_iter()
            .any(|boundary| {
                let remainder = address % boundary;
                remainder <= 1 || remainder >= boundary - 1
            });
        assert!(
            near_range_edge || near_architectural_boundary,
            "edge-mode address {address:#x} is not near a configured range/alignment boundary"
        );
    }
}

#[test]
fn integer_register_reports_configured_range_errors() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (10, 5),
            ..RegisterOperandConfig::default()
        },
        ..RandomConfig::default()
    };

    let err = IntegerRegister::random_with_rng(&mut rng, &config)
        .expect_err("expected configuration error");
    assert_eq!(err.ty(), "RandomConfig");
    assert!(err.to_string().contains("must be ordered"));
}

#[test]
fn saved_integer_register_detects_disjoint_ranges() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (0, 4),
            ..RegisterOperandConfig::default()
        },
        ..RandomConfig::default()
    };

    let err = SavedIntegerRegister::random_with_rng(&mut rng, &config)
        .expect_err("expected disjoint range error");
    assert_eq!(err.ty(), "SavedIntegerRegister");
    assert!(
        err.to_string()
            .contains("no SavedIntegerRegister values overlap")
    );
}

#[test]
fn compressed_saved_integer_register_detects_disjoint_ranges() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (24, 31),
            ..RegisterOperandConfig::default()
        },
        ..RandomConfig::default()
    };

    let err = CompressedSavedIntegerRegister::random_with_rng(&mut rng, &config)
        .expect_err("expected disjoint range error");
    assert_eq!(err.ty(), "CompressedSavedIntegerRegister");
    assert!(
        err.to_string()
            .contains("no CompressedSavedIntegerRegister values overlap")
    );
}

#[test]
fn base_address_register_uses_mem_config_range() {
    let mut rng = rand::rng();
    let config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (21, 22),
            ..RegisterOperandConfig::default()
        },
        memory_access_config: MemoryAccessConfig {
            memory_base_register_number_range: (6, 6),
            ..MemoryAccessConfig::default()
        },
        ..RandomConfig::default()
    };

    let reg = BaseAddressRegister::random_with_rng(&mut rng, &config)
        .expect("expected valid base address register");
    assert_eq!(reg.get(), 6);
}

#[test]
fn validated_value_random_range_uses_memory_immediate_constraints() {
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_offset_immediate_range: (-5, 7),
            ..MemoryAccessConfig::default()
        },
        ..RandomConfig::default()
    };

    let (min, max) =
        <Immediate<12, true> as ValidatedValueRandomRange<i32>>::configured_random_range(&config)
            .expect("expected valid configured range");

    assert_eq!((min, max), (-5, 7));
}

#[test]
fn validated_value_random_range_clamps_unsigned_memory_minimum() {
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_offset_immediate_range: (-11, 5),
            ..MemoryAccessConfig::default()
        },
        ..RandomConfig::default()
    };

    let (min, max) =
        <UImmediate<5, true> as ValidatedValueRandomRange<u32>>::configured_random_range(&config)
            .expect("expected valid configured range");

    assert_eq!((min, max), (0, 5));
}

#[test]
fn validated_value_random_range_rejects_negative_unsigned_maximum() {
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_offset_immediate_range: (-11, -1),
            ..MemoryAccessConfig::default()
        },
        ..RandomConfig::default()
    };

    let err =
        <UImmediate<5, true> as ValidatedValueRandomRange<u32>>::configured_random_range(&config)
            .expect_err("expected negative unsigned maximum to be rejected");

    assert_eq!(err.ty(), "UImmediate");
    assert!(err.to_string().contains("configured max is negative"));
}

#[test]
fn validated_value_random_range_keeps_non_memory_values_unrestricted() {
    let config = RandomConfig {
        memory_access_config: MemoryAccessConfig {
            memory_offset_immediate_range: (100, 100),
            ..MemoryAccessConfig::default()
        },
        ..RandomConfig::default()
    };

    let (min, max) =
        <RoundingMode as ValidatedValueRandomRange<u8>>::configured_random_range(&config)
            .expect("expected valid configured range");

    assert_eq!((min, max), (RoundingMode::MIN, RoundingMode::MAX));
}

#[test]
fn pseudo_instruction_parses_canonical_asm() {
    let label = PseudoInstruction::decode_asm_with_context(".Lloop:", IsaDecodeContext::RV64)
        .expect("expected label to parse");
    assert_eq!(
        label,
        PseudoInstruction::Label {
            name: ".Lloop".to_string(),
        }
    );
    assert_eq!(label.encode_asm(), ".Lloop:");

    for (asm, expected) in [
        (".option push", PseudoInstruction::OptionPush),
        (".option pop", PseudoInstruction::OptionPop),
        (".option rvc", PseudoInstruction::OptionRvc),
        (".option norvc", PseudoInstruction::OptionNoRvc),
        (".balign 64", PseudoInstruction::Align { bytes: 64 }),
        (".zero 248", PseudoInstruction::ZeroFill { bytes: 248 }),
        (
            ".dword .Ltarget",
            PseudoInstruction::SymbolAddress {
                symbol: ".Ltarget".to_string(),
                xlen: XLen::X64,
            },
        ),
    ] {
        let parsed = PseudoInstruction::decode_asm_with_context(asm, IsaDecodeContext::RV64)
            .unwrap_or_else(|error| panic!("decode `{asm}`: {error}"));
        assert_eq!(parsed, expected);
        assert_eq!(parsed.encode_asm(), asm);
    }

    let load_address =
        PseudoInstruction::decode_asm_with_context("la x1, 0x10", IsaDecodeContext::RV64)
            .expect("expected `la` to parse");
    assert_eq!(
        load_address,
        PseudoInstruction::LoadAddress {
            rd: IntegerRegister::new(1).expect("valid register"),
            address: XLenAddress::X64(0x10),
        }
    );
    assert_eq!(load_address.encode_asm(), "la x1, 0x10");

    let load_immediate =
        PseudoInstruction::decode_asm_with_context("li x2, -4", IsaDecodeContext::RV64)
            .expect("expected `li` to parse");
    assert_eq!(
        load_immediate,
        PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(2).expect("valid register"),
            immediate: XLenImmediate::X64(-4),
            purpose: LoadImmediatePurpose::Generic,
        }
    );
    assert_eq!(load_immediate.encode_asm(), "li x2, -4");

    let load_label =
        PseudoInstruction::decode_asm_with_context("lla x3, label_7", IsaDecodeContext::RV64)
            .expect("expected `lla` to parse");
    assert_eq!(
        load_label,
        PseudoInstruction::LoadLabelAddress {
            rd: IntegerRegister::new(3).expect("valid register"),
            label: "label_7".to_string(),
        }
    );
    assert_eq!(load_label.encode_asm(), "lla x3, label_7");

    let mv = PseudoInstruction::decode_asm_with_context("mv x5, x6", IsaDecodeContext::RV64)
        .expect("expected `mv` to parse");
    assert_eq!(
        mv,
        PseudoInstruction::Move {
            rd: IntegerRegister::new(5).expect("valid register"),
            rs: IntegerRegister::new(6).expect("valid register"),
        }
    );
    assert_eq!(mv.encode_asm(), "mv x5, x6");

    let nop = PseudoInstruction::decode_asm_with_context("nop", IsaDecodeContext::RV64)
        .expect("expected `nop` to parse");
    assert_eq!(nop, PseudoInstruction::Nop);
    assert_eq!(nop.encode_asm(), "nop");

    let jump = PseudoInstruction::decode_asm_with_context("j label_9", IsaDecodeContext::RV64)
        .expect("expected `j` to parse");
    assert_eq!(
        jump,
        PseudoInstruction::Jump {
            label: "label_9".to_string(),
        }
    );
    assert_eq!(jump.encode_asm(), "j label_9");

    let jump_register = PseudoInstruction::decode_asm_with_context("jr x7", IsaDecodeContext::RV64)
        .expect("expected `jr` to parse");
    assert_eq!(
        jump_register,
        PseudoInstruction::JumpRegister {
            rs: IntegerRegister::new(7).expect("valid register"),
        }
    );
    assert_eq!(jump_register.encode_asm(), "jr x7");

    let ret = PseudoInstruction::decode_asm_with_context("ret", IsaDecodeContext::RV64)
        .expect("expected `ret` to parse");
    assert_eq!(ret, PseudoInstruction::Return);
    assert_eq!(ret.encode_asm(), "ret");

    let call = PseudoInstruction::decode_asm_with_context("call symbol_1", IsaDecodeContext::RV64)
        .expect("expected `call` to parse");
    assert_eq!(
        call,
        PseudoInstruction::Call {
            symbol: "symbol_1".to_string(),
        }
    );
    assert_eq!(call.encode_asm(), "call symbol_1");

    let tail = PseudoInstruction::decode_asm_with_context("tail symbol_2", IsaDecodeContext::RV64)
        .expect("expected `tail` to parse");
    assert_eq!(
        tail,
        PseudoInstruction::Tail {
            symbol: "symbol_2".to_string(),
        }
    );
    assert_eq!(tail.encode_asm(), "tail symbol_2");

    let read_fflags =
        PseudoInstruction::decode_asm_with_context("frflags x4", IsaDecodeContext::RV64)
            .expect("expected pseudo `frflags` to parse");
    assert_eq!(
        read_fflags,
        PseudoInstruction::ReadFflags {
            rd: IntegerRegister::new(4).expect("valid register"),
        }
    );
    assert_eq!(read_fflags.encode_asm(), "frflags x4");

    let read_fflags_alias =
        PseudoInstruction::decode_asm_with_context("csrrs x4, fflags, x0", IsaDecodeContext::RV64)
            .expect("expected `csrrs ..., fflags, x0` alias to parse");
    assert_eq!(read_fflags_alias, read_fflags);
}

#[test]
fn pseudo_instruction_rejects_unknown_asm() {
    let err =
        PseudoInstruction::decode_asm_with_context("custom.op x1, x2", IsaDecodeContext::RV64)
            .expect_err("unknown pseudo assembly should be rejected");
    assert_eq!(err.kind(), AsmParseErrorKind::InvalidInstruction);
}

#[test]
fn pseudo_instruction_decode_uses_xlen_context() {
    let rv32 = PseudoInstruction::decode_asm_with_context("li x1, 7", IsaDecodeContext::RV32)
        .expect("expected rv32 pseudo parse");
    let rv64 = PseudoInstruction::decode_asm_with_context("li x1, 7", IsaDecodeContext::RV64)
        .expect("expected rv64 pseudo parse");

    assert_eq!(
        rv32,
        PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(1).expect("valid register"),
            immediate: XLenImmediate::X32(7),
            purpose: LoadImmediatePurpose::Generic,
        }
    );
    assert_eq!(
        rv64,
        PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(1).expect("valid register"),
            immediate: XLenImmediate::X64(7),
            purpose: LoadImmediatePurpose::Generic,
        }
    );
}

#[test]
fn pseudo_instruction_decode_without_context_is_rejected() {
    let err = PseudoInstruction::decode_asm("li x1, 7")
        .expect_err("pseudo decode without ISA context should be rejected");
    assert_eq!(err.kind(), AsmParseErrorKind::InvalidInstruction);
    assert!(err.to_string().contains("decode_asm_with_context"));
}

#[test]
fn pseudo_instruction_decode_enforces_xlen_boundaries() {
    let rv32_imm_err =
        PseudoInstruction::decode_asm_with_context("li x1, 2147483648", IsaDecodeContext::RV32)
            .expect_err("rv32 should reject oversized li literal");
    assert_eq!(rv32_imm_err.kind(), AsmParseErrorKind::InvalidOperand);

    let rv32_addr_err =
        PseudoInstruction::decode_asm_with_context("la x1, 0x100000000", IsaDecodeContext::RV32)
            .expect_err("rv32 should reject oversized la literal");
    assert_eq!(rv32_addr_err.kind(), AsmParseErrorKind::InvalidOperand);

    let rv64_imm =
        PseudoInstruction::decode_asm_with_context("li x1, 2147483648", IsaDecodeContext::RV64)
            .expect("rv64 should accept larger li literal");
    assert_eq!(rv64_imm.encode_asm(), "li x1, 2147483648");

    let rv64_addr =
        PseudoInstruction::decode_asm_with_context("la x1, 0x100000000", IsaDecodeContext::RV64)
            .expect("rv64 should accept larger la literal");
    assert_eq!(rv64_addr.encode_asm(), "la x1, 0x100000000");
}

#[test]
fn pseudo_instruction_validate_for_profile_checks_xlen_and_flen() {
    let rv64_li = PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(1).expect("valid register"),
        immediate: XLenImmediate::X64(7),
        purpose: LoadImmediatePurpose::Generic,
    };
    let rv64_la = PseudoInstruction::LoadAddress {
        rd: IntegerRegister::new(1).expect("valid register"),
        address: XLenAddress::X64(0x10),
    };
    let read_fflags = PseudoInstruction::ReadFflags {
        rd: IntegerRegister::new(4).expect("valid register"),
    };

    rv64_li
        .validate_for_profile(IsaProfile::new(XLen::X64, None))
        .expect("rv64 immediate should validate under rv64 profile");
    rv64_la
        .validate_for_profile(IsaProfile::new(XLen::X64, None))
        .expect("rv64 address should validate under rv64 profile");
    read_fflags
        .validate_for_profile(IsaProfile::new(XLen::X64, Some(FLen::F32)))
        .expect("frflags should validate when floating support exists");

    let li_err = rv64_li
        .validate_for_profile(IsaProfile::rv32())
        .expect_err("rv64 immediate should fail under rv32 profile");
    assert!(li_err.to_string().contains("immediate payload requires"));

    let la_err = rv64_la
        .validate_for_profile(IsaProfile::rv32())
        .expect_err("rv64 address should fail under rv32 profile");
    assert!(la_err.to_string().contains("address payload requires"));

    let fflags_err = read_fflags
        .validate_for_profile(IsaProfile::rv64())
        .expect_err("frflags should fail without floating support");
    assert!(fflags_err.to_string().contains("FLEN >= 32"));
}

#[test]
fn instruction_sequence_decode_without_context_is_rejected() {
    let err = InstructionSequence::<PseudoInstruction>::decode_asm("li x1, 7")
        .expect_err("sequence decode without ISA context should be rejected");
    assert_eq!(err.kind(), AsmParseErrorKind::InvalidInstruction);
    assert!(err.to_string().contains("decode_asm_with_context"));
}

#[test]
fn instruction_sequence_validate_for_profile_checks_nested_pseudos() {
    let sequence = InstructionSequence {
        pre_instructions: vec![PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(1).expect("valid register"),
            immediate: XLenImmediate::X64(7),
            purpose: LoadImmediatePurpose::Generic,
        }],
        instruction: PseudoInstruction::ReadFflags {
            rd: IntegerRegister::new(2).expect("valid register"),
        },
        post_instructions: vec![],
    };

    let xlen_err = sequence
        .validate_asm_decode_context(IsaDecodeContext::RV32)
        .expect_err("rv64 pseudo payload should fail under rv32 context");
    assert!(xlen_err.to_string().contains("immediate payload requires"));

    let flen_err = sequence
        .validate_for_profile(IsaProfile::rv64())
        .expect_err("frflags should fail without floating support");
    assert!(flen_err.to_string().contains("FLEN >= 32"));
}

#[test]
fn float_immediate_random_requires_matching_flen() {
    let mut rng = rand::rng();
    let f_only = RandomConfig {
        isa_profile: IsaProfile::new(XLen::X64, Some(FLen::F32)),
        ..RandomConfig::default()
    };
    let no_fp = RandomConfig {
        isa_profile: IsaProfile::new(XLen::X64, None),
        ..RandomConfig::default()
    };

    FloatImmediate32::random_with_rng(&mut rng, &f_only).expect("f32 should be supported");
    FloatImmediate64::random_with_rng(&mut rng, &f_only)
        .expect_err("f64 immediate should require D/FLEN64");
    FloatImmediate32::random_with_rng(&mut rng, &no_fp)
        .expect_err("float immediate should require floating profile");
}

#[test]
fn pseudo_xlen_payloads_serde_roundtrip() {
    let immediate = XLenImmediate::X64(42);
    let immediate_json = serde_json::to_string(&immediate).expect("serialize xlen immediate");
    let decoded_immediate: XLenImmediate =
        serde_json::from_str(&immediate_json).expect("deserialize xlen immediate");
    assert_eq!(decoded_immediate, immediate);

    let address = XLenAddress::X64(0x1000);
    let address_json = serde_json::to_string(&address).expect("serialize xlen address");
    let decoded_address: XLenAddress =
        serde_json::from_str(&address_json).expect("deserialize xlen address");
    assert_eq!(decoded_address, address);
}

#[test]
fn pseudo_instruction_serde_roundtrip_and_profile_validation() {
    let pseudo = PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(5).expect("valid register"),
        immediate: XLenImmediate::X64(42),
        purpose: LoadImmediatePurpose::Generic,
    };
    let json = serde_json::to_string(&pseudo).expect("serialize pseudo instruction");
    let decoded: PseudoInstruction =
        serde_json::from_str(&json).expect("deserialize pseudo instruction");
    assert_eq!(decoded, pseudo);

    decoded
        .validate_for_profile(IsaProfile::new(XLen::X64, None))
        .expect("rv64 payload should validate under rv64 profile");
    decoded
        .validate_for_profile(IsaProfile::rv32())
        .expect_err("rv64 payload should fail under rv32 profile");

    let boundary = PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(0).expect("x0 is valid"),
        immediate: XLenImmediate::X64(0),
        purpose: LoadImmediatePurpose::MultihartInitializationBoundary {
            hart_id: 1,
            hart_count: 2,
        },
    };
    let json = serde_json::to_string(&boundary).expect("serialize initialization boundary");
    let decoded: PseudoInstruction =
        serde_json::from_str(&json).expect("deserialize initialization boundary");
    assert_eq!(decoded, boundary);
    assert_eq!(decoded.encode_asm(), "li x0, 0");
}

#[test]
fn multihart_sequence_config_rejects_deadlock_prone_or_ambiguous_domains() {
    let valid = MultihartSequenceConfig::default();
    valid.validate().expect("default multihart config");
    valid
        .validate_hart_count(2)
        .expect("minimum multi-hart count");
    valid
        .validate_hart_count(MultihartSequenceConfig::MAX_HART_COUNT)
        .expect("maximum multi-hart count");
    assert!(valid.validate_hart_count(1).is_err());
    assert!(
        valid
            .validate_hart_count(MultihartSequenceConfig::MAX_HART_COUNT + 1)
            .is_err()
    );

    let error = MultihartSequenceConfig {
        poll_budget_range: (0, 0),
        ..valid.clone()
    }
    .validate()
    .expect_err("zero poll budget must not produce an unbounded wait");
    assert!(error.to_string().contains("poll_budget_range"));

    let error = MultihartSequenceConfig {
        interaction_graphs: Vec::new(),
        ..valid.clone()
    }
    .validate()
    .expect_err("an N-hart program needs a connected interaction graph");
    assert!(error.to_string().contains("interaction_graphs"));

    let error = MultihartSequenceConfig {
        coupled_target_rendezvous_ratio: 1.1,
        ..valid.clone()
    }
    .validate()
    .expect_err("rendezvous ratio above one must be rejected");
    assert!(
        error
            .to_string()
            .contains("coupled_target_rendezvous_ratio")
    );

    let error = MultihartSequenceConfig {
        memory_interaction_scenarios: Vec::new(),
        ..valid.clone()
    }
    .validate()
    .expect_err("memory interactions need an explicit typed scenario domain");
    assert!(error.to_string().contains("memory_interaction_scenarios"));

    assert_eq!(valid.schedule_perturbation.epoch_counts, vec![1, 2, 4, 8]);
    assert!(
        valid
            .schedule_perturbation
            .pre_target_delay_counts
            .windows(2)
            .all(|window| window[0] < window[1])
    );
    let error = MultihartSequenceConfig {
        schedule_perturbation: MultihartSchedulePerturbationConfig {
            epoch_counts: vec![1, 1],
            ..valid.schedule_perturbation.clone()
        },
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate epoch values must not be silently deduplicated");
    assert!(error.to_string().contains("epoch_counts"));
    let error = MultihartSequenceConfig {
        schedule_perturbation: MultihartSchedulePerturbationConfig {
            epoch_counts: vec![MultihartSchedulePerturbationConfig::MAX_EPOCH_COUNT + 1],
            ..valid.schedule_perturbation.clone()
        },
        ..valid.clone()
    }
    .validate()
    .expect_err("an unbounded epoch domain must be rejected");
    assert!(error.to_string().contains("MAX_EPOCH_COUNT"));
    let error = MultihartSequenceConfig {
        schedule_perturbation: MultihartSchedulePerturbationConfig {
            max_total_delay_instructions_per_hart: 0,
            ..valid.schedule_perturbation.clone()
        },
        ..valid.clone()
    }
    .validate()
    .expect_err("zero schedule budget must be rejected");
    assert!(error.to_string().contains("max_total_delay"));

    let error = MultihartSequenceConfig {
        address_topologies: vec![
            MultihartAddressTopology::SameAddress,
            MultihartAddressTopology::SameAddress,
        ],
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate address topology is ambiguous weighting");
    assert!(error.to_string().contains("duplicate SameAddress"));

    let error = MultihartSequenceConfig {
        memory_interaction_scenarios: vec![
            MultihartMemoryInteractionScenario::AtomicAtomic,
            MultihartMemoryInteractionScenario::AtomicAtomic,
        ],
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate memory scenario is ambiguous weighting");
    assert!(error.to_string().contains("duplicate AtomicAtomic"));

    let error = MultihartSequenceConfig {
        hotspot_config: Some(MultihartHotspotConfig {
            group_count: 0,
            participant_hart_count_range: (3, 4),
            scenarios: vec![MultihartHotspotScenario::ManyPlainWriters],
            topologies: vec![MultihartHotspotTopology::SameAddress],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("present hotspot config cannot silently request zero groups");
    assert!(error.to_string().contains("group_count"));

    let error = MultihartSequenceConfig {
        hotspot_config: Some(MultihartHotspotConfig {
            group_count: 1,
            participant_hart_count_range: (2, 65),
            scenarios: vec![MultihartHotspotScenario::ManyPlainWriters],
            topologies: vec![MultihartHotspotTopology::SameAddress],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("hotspot participant domain must stay within the N-hart contract");
    assert!(error.to_string().contains("participant_hart_count_range"));

    let error = MultihartSequenceConfig {
        hotspot_config: Some(MultihartHotspotConfig {
            group_count: 1,
            participant_hart_count_range: (3, 4),
            scenarios: vec![
                MultihartHotspotScenario::ManyAtomicWriters,
                MultihartHotspotScenario::ManyAtomicWriters,
            ],
            topologies: vec![MultihartHotspotTopology::SameAddress],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate hotspot scenarios must not alter sampling weight implicitly");
    assert!(error.to_string().contains("duplicate ManyAtomicWriters"));

    let error = MultihartSequenceConfig {
        hotspot_config: Some(MultihartHotspotConfig {
            group_count: 1,
            participant_hart_count_range: (3, 4),
            scenarios: vec![MultihartHotspotScenario::ManyPlainWriters],
            topologies: vec![
                MultihartHotspotTopology::SameCacheLine,
                MultihartHotspotTopology::SameCacheLine,
            ],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate hotspot topologies must not alter sampling weight implicitly");
    assert!(error.to_string().contains("duplicate SameCacheLine"));

    let hotspot = MultihartSequenceConfig {
        hotspot_config: Some(MultihartHotspotConfig {
            group_count: 1,
            participant_hart_count_range: (3, 4),
            scenarios: vec![MultihartHotspotScenario::ManyPlainWriters],
            topologies: vec![MultihartHotspotTopology::SameAddress],
            rendezvous_ratio: 1.0,
            target_epoch_count_range: (1, 1),
        }),
        ..valid.clone()
    };
    let error = hotspot
        .validate_hart_count(3)
        .expect_err("the full participant-count domain must fit the program");
    assert!(error.to_string().contains("not clamped"));
    hotspot
        .validate_hart_count(4)
        .expect("the complete 3..=4 participant domain fits four harts");

    for invalid_epoch_range in [
        (0, 1),
        (4, 3),
        (
            1,
            MultihartHotspotConfig::MAX_TARGET_EPOCH_COUNT.saturating_add(1),
        ),
    ] {
        let error = MultihartSequenceConfig {
            hotspot_config: Some(MultihartHotspotConfig {
                group_count: 1,
                participant_hart_count_range: (3, 4),
                scenarios: vec![MultihartHotspotScenario::ManyPlainWriters],
                topologies: vec![MultihartHotspotTopology::SameAddress],
                rendezvous_ratio: 1.0,
                target_epoch_count_range: invalid_epoch_range,
            }),
            ..valid.clone()
        }
        .validate()
        .expect_err("hotspot epochs must always be finite and locally bounded");
        assert!(error.to_string().contains("target_epoch_count_range"));
    }

    let error = MultihartSequenceConfig {
        cross_hart_non_temporal_hint_config: Some(CrossHartNonTemporalHintConfig {
            pair_count: 0,
            scenarios: vec![CrossHartNonTemporalHintScenario::HintedLoadWithPlainStore],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("a present NTL family cannot silently request zero pairs");
    assert!(error.to_string().contains("pair_count"));

    let error = MultihartSequenceConfig {
        cross_hart_non_temporal_hint_config: Some(CrossHartNonTemporalHintConfig {
            pair_count: 1,
            scenarios: vec![
                CrossHartNonTemporalHintScenario::HintedStoreWithPlainLoad,
                CrossHartNonTemporalHintScenario::HintedStoreWithPlainLoad,
            ],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate NTL scenarios must not change sampling weight implicitly");
    assert!(
        error
            .to_string()
            .contains("duplicate HintedStoreWithPlainLoad")
    );

    let error = MultihartSequenceConfig {
        cross_hart_fence_config: Some(CrossHartFenceConfig {
            pair_count: 0,
            scenarios: vec![CrossHartFenceScenario::StoreFenceStoreObserved],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("a present fence family cannot silently request zero pairs");
    assert!(error.to_string().contains("pair_count"));

    let error = MultihartSequenceConfig {
        cross_hart_vector_memory_config: Some(CrossHartVectorMemoryConfig {
            pair_count: 1,
            scenarios: vec![
                CrossHartVectorMemoryScenario::VectorLoadWithPlainStore,
                CrossHartVectorMemoryScenario::VectorLoadWithPlainStore,
            ],
            active_vl_values: vec![1],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate vector-memory scenarios must not become implicit weighting");
    assert!(
        error
            .to_string()
            .contains("duplicate VectorLoadWithPlainStore")
    );

    let error = MultihartSequenceConfig {
        cross_hart_vector_memory_config: Some(CrossHartVectorMemoryConfig {
            pair_count: 1,
            scenarios: vec![CrossHartVectorMemoryScenario::VectorLoadWithPlainStore],
            active_vl_values: vec![0, 2],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("zero active VL must not be silently discarded");
    assert!(error.to_string().contains("active_vl_values"));

    let error = MultihartSequenceConfig {
        cross_hart_stack_frame_config: Some(CrossHartStackFrameConfig {
            pair_count: 0,
            scenarios: vec![CrossHartStackFrameScenario::PushWithPlainByteLoad],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("a present stack-frame family cannot silently request zero pairs");
    assert!(error.to_string().contains("pair_count"));

    let error = MultihartSequenceConfig {
        cross_hart_zawrs_config: Some(CrossHartZawrsConfig {
            pair_count: 1,
            scenarios: vec![
                CrossHartZawrsScenario::ShortTimeoutExternalStore,
                CrossHartZawrsScenario::ShortTimeoutExternalStore,
            ],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("duplicate Zawrs scenarios must not become implicit weighting");
    assert!(
        error
            .to_string()
            .contains("duplicate ShortTimeoutExternalStore")
    );

    let error = MultihartSequenceConfig {
        cross_hart_cmo_config: Some(CrossHartCmoConfig {
            pair_count: 0,
            scenarios: vec![CrossHartCmoScenario::SameBlockObserver],
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("a present CMO family cannot silently request zero pairs");
    assert!(error.to_string().contains("pair_count"));

    let translation = CrossHartTranslationFenceConfig {
        pair_count: 16,
        scenarios: CrossHartTranslationFenceScenario::ALL.to_vec(),
        targets: CrossHartTranslationFenceTarget::ALL.to_vec(),
        scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
        execution_context: CrossHartTranslationExecutionContext::MachineModeInactivePteMetadata,
    };
    MultihartSequenceConfig {
        cross_hart_translation_fence_config: Some(translation.clone()),
        ..valid.clone()
    }
    .validate()
    .expect("the complete translation target/scope matrix has exact denominators");
    let error = MultihartSequenceConfig {
        cross_hart_translation_fence_config: Some(CrossHartTranslationFenceConfig {
            pair_count: 8,
            ..translation.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("six operand targets cannot silently omit two of four scope occurrences");
    assert!(error.to_string().contains("operand-bearing targets"));
    MultihartSequenceConfig {
        cross_hart_translation_fence_config: Some(CrossHartTranslationFenceConfig {
            pair_count: 2,
            scenarios: CrossHartTranslationFenceScenario::ALL.to_vec(),
            targets: vec![CrossHartTranslationFenceTarget::SfenceWInval],
            scopes: Vec::new(),
            execution_context: CrossHartTranslationExecutionContext::MachineModeInactivePteMetadata,
        }),
        ..valid.clone()
    }
    .validate()
    .expect("operand-free translation targets need no fake scope domain");

    let active_satp = CrossHartActiveSatpConfig {
        pair_count: 8,
        scenarios: vec![CrossHartActiveSatpScenario::ValidToValidRemap],
        targets: CrossHartActiveSatpTarget::ALL.to_vec(),
        scopes: CrossHartTranslationFenceScope::ALL.to_vec(),
        machine_mode_csr_access: true,
        supervisor_mode_execution: true,
        writable_shared_page_tables: true,
        identity_mapped_program_region: true,
        pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
        asid_values: vec![1],
        vmid_values: vec![1],
        remote_shootdown_ipi: None,
        virtual_alias_offset_bytes: 1024 * 1024 * 1024,
    };
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(active_satp.clone()),
        ..valid.clone()
    }
    .validate()
    .expect("the active SATP target/scope matrix has exact denominators and platform opt-ins");
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            pte_globalities: CrossHartActivePteGlobality::ALL.to_vec(),
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect("global and non-global PTEs are an explicit balanced active-translation axis");
    for pte_globalities in [
        Vec::new(),
        vec![
            CrossHartActivePteGlobality::Global,
            CrossHartActivePteGlobality::Global,
        ],
    ] {
        let error = MultihartSequenceConfig {
            cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                pte_globalities,
                ..active_satp.clone()
            }),
            ..valid.clone()
        }
        .validate()
        .expect_err("empty or duplicate PTE-globality domains must not be sampled around");
        assert!(error.to_string().contains("pte_globalities"), "{error}");
    }
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            asid_values: vec![0, u16::MAX],
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect("zero and maximum ASID values form an explicit balanced domain");
    for (field, asid_values, vmid_values) in [
        ("asid_values", Vec::new(), vec![1]),
        ("asid_values", vec![1, 1], vec![1]),
        ("vmid_values", vec![1], Vec::new()),
        ("vmid_values", vec![1], vec![1, 1]),
    ] {
        let error = MultihartSequenceConfig {
            cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                asid_values,
                vmid_values,
                ..active_satp.clone()
            }),
            ..valid.clone()
        }
        .validate()
        .expect_err("empty or duplicate identifier domains must not be sampled around");
        assert!(error.to_string().contains(field), "{error}");
    }
    let error = MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            asid_values: vec![0, 1, 2],
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("an uneven ASID denominator must not silently omit or overweight a value");
    assert!(error.to_string().contains("asid_values"), "{error}");
    let error = MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            targets: CrossHartActiveSatpTarget::G_STAGE_ALL.to_vec(),
            vmid_values: vec![0, 1, 2],
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("an uneven VMID denominator must not silently omit or overweight a value");
    assert!(error.to_string().contains("vmid_values"), "{error}");
    let remote_ipi = CrossHartRemoteShootdownIpiConfig {
        machine_software_interrupt_mmio_base_address: 0x0200_0000,
        machine_software_interrupt_hart_stride_bytes: 4,
        machine_software_interrupt_value: 1,
        writable_machine_software_interrupt_mmio: true,
        machine_software_interrupt_initially_disabled: true,
    };
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            remote_shootdown_ipi: Some(remote_ipi.clone()),
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect("remote shootdown requires an explicit writable MSIP platform contract");
    for (invalid, expected) in [
        (
            CrossHartRemoteShootdownIpiConfig {
                machine_software_interrupt_hart_stride_bytes: 0,
                ..remote_ipi.clone()
            },
            "stride_bytes",
        ),
        (
            CrossHartRemoteShootdownIpiConfig {
                machine_software_interrupt_hart_stride_bytes: 6,
                ..remote_ipi.clone()
            },
            "stride_bytes",
        ),
        (
            CrossHartRemoteShootdownIpiConfig {
                machine_software_interrupt_value: 2,
                ..remote_ipi.clone()
            },
            "exactly one",
        ),
        (
            CrossHartRemoteShootdownIpiConfig {
                writable_machine_software_interrupt_mmio: false,
                ..remote_ipi.clone()
            },
            "writable_machine_software_interrupt_mmio",
        ),
        (
            CrossHartRemoteShootdownIpiConfig {
                machine_software_interrupt_initially_disabled: false,
                ..remote_ipi.clone()
            },
            "initially_disabled",
        ),
    ] {
        let error = MultihartSequenceConfig {
            cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
                remote_shootdown_ipi: Some(invalid),
                ..active_satp.clone()
            }),
            ..valid.clone()
        }
        .validate()
        .expect_err("invalid remote IPI contracts must be rejected without substitution");
        assert!(error.to_string().contains(expected), "{error}");
    }
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            scenarios: vec![
                CrossHartActiveSatpScenario::ValidToInvalid,
                CrossHartActiveSatpScenario::InvalidToValid,
            ],
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect("valid/invalid transition scenarios preserve exact target and scope denominators");
    let identifier_reuse = CrossHartActiveSatpConfig {
        pair_count: 1,
        scenarios: vec![CrossHartActiveSatpScenario::IdentifierReuseRootReassociation],
        targets: vec![CrossHartActiveSatpTarget::SfenceVma],
        scopes: vec![CrossHartTranslationFenceScope::Identifier],
        machine_mode_csr_access: true,
        supervisor_mode_execution: true,
        writable_shared_page_tables: true,
        identity_mapped_program_region: true,
        pte_globalities: vec![CrossHartActivePteGlobality::NonGlobal],
        asid_values: vec![0],
        vmid_values: vec![0],
        remote_shootdown_ipi: None,
        virtual_alias_offset_bytes: 1024 * 1024 * 1024,
    };
    MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(identifier_reuse.clone()),
        ..valid.clone()
    }
    .validate()
    .expect("identifier reuse has one non-global identifier-scoped operand target");
    for (invalid, expected) in [
        (
            CrossHartActiveSatpConfig {
                scenarios: vec![
                    CrossHartActiveSatpScenario::IdentifierReuseRootReassociation,
                    CrossHartActiveSatpScenario::ValidToValidRemap,
                ],
                pair_count: 2,
                ..identifier_reuse.clone()
            },
            "only configured scenario",
        ),
        (
            CrossHartActiveSatpConfig {
                targets: vec![CrossHartActiveSatpTarget::SfenceWInval],
                scopes: Vec::new(),
                ..identifier_reuse.clone()
            },
            "operand-bearing",
        ),
        (
            CrossHartActiveSatpConfig {
                scopes: vec![CrossHartTranslationFenceScope::AddressAndIdentifier],
                ..identifier_reuse.clone()
            },
            "scopes=[Identifier]",
        ),
        (
            CrossHartActiveSatpConfig {
                pte_globalities: vec![CrossHartActivePteGlobality::Global],
                ..identifier_reuse.clone()
            },
            "pte_globalities=[NonGlobal]",
        ),
        (
            CrossHartActiveSatpConfig {
                remote_shootdown_ipi: Some(remote_ipi.clone()),
                ..identifier_reuse.clone()
            },
            "remote_shootdown_ipi=None",
        ),
    ] {
        let error = MultihartSequenceConfig {
            cross_hart_active_satp_config: Some(invalid),
            ..valid.clone()
        }
        .validate()
        .expect_err("root reassociation must reject a weakened or ambiguous contract");
        assert!(error.to_string().contains(expected), "{error}");
    }
    let error = MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            pair_count: 4,
            ..active_satp.clone()
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("two active operand targets cannot silently omit half the scope domain");
    assert!(error.to_string().contains("operand-bearing active targets"));
    let error = MultihartSequenceConfig {
        cross_hart_active_satp_config: Some(CrossHartActiveSatpConfig {
            writable_shared_page_tables: false,
            ..active_satp
        }),
        ..valid.clone()
    }
    .validate()
    .expect_err("active page tables require an explicit writable-shared contract");
    assert!(error.to_string().contains("writable_shared_page_tables"));

    let error = MultihartSequenceConfig {
        cross_hart_lr_sc_pair_count: 1,
        cross_hart_lr_sc_scenarios: vec![
            CrossHartLrScScenario::ExternalStoreWithinReservationSetForcesFailure,
        ],
        lr_sc_reservation_set_strategy: Some(LrScReservationSetStrategy::ExactAccess),
        ..valid
    }
    .validate()
    .expect_err("different-address invalidation needs a known reservation shape");
    assert!(error.to_string().contains("64-byte or 128-byte"));
}

#[test]
fn parse_asm_i64_literal_accepts_i64_min() {
    let parsed =
        parse_asm_i64_literal("-9223372036854775808").expect("expected i64::MIN literal to parse");
    assert_eq!(parsed, i64::MIN);

    let parsed_scalar = <i64 as AsmScalar>::parse_asm_scalar("-9223372036854775808")
        .expect("expected i64 scalar parser to accept min");
    assert_eq!(parsed_scalar, i64::MIN);
}

#[test]
fn asm_operand_parsers_roundtrip_special_operands() {
    for (encoding, mnemonic) in [
        (0, "rne"),
        (1, "rtz"),
        (2, "rdn"),
        (3, "rup"),
        (4, "rmm"),
        (7, "dyn"),
    ] {
        let rounding_mode = RoundingMode::new(encoding)
            .unwrap_or_else(|error| panic!("construct rounding mode {encoding}: {error}"));
        assert_eq!(rounding_mode.encode_asm(), mnemonic);
        assert_eq!(
            RoundingMode::decode_asm(mnemonic)
                .unwrap_or_else(|error| panic!("decode rounding mode {mnemonic}: {error}")),
            rounding_mode
        );
    }
    for reserved in [5, 6] {
        assert!(
            RoundingMode::new(reserved).is_err(),
            "reserved rm encoding {reserved} must be rejected"
        );
    }

    let fence_mode = FenceMode::decode_asm("iorw").expect("expected canonical fence mode to parse");
    assert_eq!(fence_mode.encode_asm(), "iorw");

    let fli_constant =
        FliConstant::decode_asm("0x1.0p-16").expect("expected FLI constant to parse");
    assert_eq!(fli_constant, FliConstant::PowerOfTwoN16);
    assert_eq!(fli_constant.encode_asm(), "0x1.0p-16");

    let saved_reg_list = SavedRegListWithStackAdjRv32::parse_display_parts("{ra, s0-s1}", 32)
        .expect("expected saved register list to parse");
    assert_eq!(saved_reg_list.encode_asm(), "{ra, s0-s1}, 32");

    let readable_csr = ReadableCsr::decode_asm("fflags").expect("expected readable CSR to parse");
    assert_eq!(readable_csr.encode_asm(), "fflags");

    let writable_csr = WritableCsr::decode_asm("frm").expect("expected writable CSR to parse");
    assert_eq!(writable_csr.encode_asm(), "frm");

    assert_eq!(
        WritableCsr::decode_asm("mtinst").expect("H mtinst is a writable trap-state CSR"),
        WritableCsr::Mtinst
    );
    assert_eq!(
        ReadableCsr::decode_asm("mtinst").expect("H mtinst is readable"),
        ReadableCsr::Mtinst
    );

    assert_eq!(
        WritableCsr::decode_asm("jvt").expect("expected JVT to parse"),
        WritableCsr::Jvt
    );
    assert_eq!(
        ReadableCsr::decode_asm("jvt").expect("expected readable JVT to parse"),
        ReadableCsr::Jvt
    );
}

#[test]
fn writable_csr_model_rejects_architecturally_read_only_addresses() {
    for name in ["cycle", "time", "instret", "vtype", "hgeip"] {
        assert!(
            WritableCsr::decode_asm(name).is_err(),
            "{name} must not be accepted as a writable CSR"
        );
        assert!(
            ReadableCsr::decode_asm(name).is_ok(),
            "{name} must remain available to a readable CSR model"
        );
    }
}

#[test]
fn csr_selection_requires_explicit_execution_contracts() {
    let mut rng = rand::rng();
    let mut config = RandomConfig::default();
    config.csr_selection_config.machine_csr_operands_enabled = true;

    let error = WritableCsr::random_with_rng(&mut rng, &config)
        .expect_err("machine CSR selection without an execution mode must fail");
    assert!(
        error
            .to_string()
            .contains("csr_execution_config.machine_mode_access=true"),
        "{error}"
    );

    config.csr_execution_config.machine_mode_access = true;
    WritableCsr::random_with_rng(&mut rng, &config)
        .expect("an explicit M-mode contract should permit machine CSR selection");

    config.csr_selection_config.debug_csr_operands_enabled = true;
    let error = WritableCsr::random_with_rng(&mut rng, &config)
        .expect_err("Sdext availability does not place generic code in Debug Mode");
    assert!(
        error
            .to_string()
            .contains("csr_execution_config.debug_mode_access=true"),
        "{error}"
    );
}

#[test]
fn writable_csr_selection_and_values_are_xlen_aware() {
    let mut rng = rand::rng();
    for (profile, rv32) in [(IsaProfile::rv32(), true), (IsaProfile::rv64(), false)] {
        let mut config = RandomConfig {
            isa_profile: profile,
            ..RandomConfig::default()
        };
        config.csr_selection_config.machine_csr_operands_enabled = true;
        config.csr_selection_config.pmp_csr_operands_enabled = true;
        config.csr_execution_config.machine_mode_access = true;
        config.csr_execution_config.pmp_entries_unlocked = true;

        for _ in 0..2048 {
            let csr = WritableCsr::random_with_rng(&mut rng, &config)
                .expect("configured CSR domain must contain candidates");
            if !rv32 {
                assert!(!matches!(
                    csr,
                    WritableCsr::Menvcfgh
                        | WritableCsr::Pmpcfg1
                        | WritableCsr::Pmpcfg3
                        | WritableCsr::Henvcfgh
                        | WritableCsr::Htimedeltah
                ));
            }
        }

        let misa = WritableCsr::Misa.random_legal_value(&mut rng, &config);
        if rv32 {
            assert_eq!(misa >> 30, 1, "RV32 MISA must encode MXL=1");
            assert_eq!(misa >> 32, 0);
        } else {
            assert_eq!(misa >> 62, 2, "RV64 MISA must encode MXL=2");
        }

        for _ in 0..256 {
            let value = WritableCsr::Pmpcfg0.random_legal_value(&mut rng, &config);
            let entry_count = if rv32 { 4 } else { 8 };
            for index in 0..entry_count {
                let entry = ((value >> (index * 8)) & 0xff) as u8;
                assert_eq!(entry & 0x80, 0, "PMP L must remain clear");
                assert!(entry & 0b10 == 0 || entry & 0b1 != 0, "W requires R");
                assert_ne!(
                    (entry >> 3) & 0b11,
                    0b10,
                    "generic PMP values must not assume NA4 support"
                );
            }
        }
    }
}

#[test]
fn csr_coverage_cycle_visits_every_enabled_address_without_random_omission() {
    let mut rng = rand::rng();
    let mut config = RandomConfig::default();
    config.csr_selection_config.machine_csr_operands_enabled = true;
    config.csr_execution_config.machine_mode_access = true;
    config.register_operand_config.integer_register_number_range = (8, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (5, 6);
    config.generation_coverage_config.selection_mode = GenerationSelectionMode::CoverageCycle;

    let writable_count = WritableCsr::enabled_count(&config);
    let mut writable = std::collections::BTreeSet::new();
    for cycle in 0..writable_count {
        config.generation_coverage_config.cycle_index = cycle as u64;
        writable.insert(
            WritableCsr::random_with_rng(&mut rng, &config)
                .expect("coverage cycle must select a writable CSR"),
        );
    }
    assert_eq!(writable.len(), writable_count);

    let readable_count = ReadableCsr::enabled_count(&config);
    let mut readable = std::collections::BTreeSet::new();
    for cycle in 0..readable_count {
        config.generation_coverage_config.cycle_index = cycle as u64;
        readable.insert(
            ReadableCsr::random_with_rng(&mut rng, &config)
                .expect("coverage cycle must select a readable CSR"),
        );
    }
    assert_eq!(readable.len(), readable_count);
    assert!(readable.contains(&ReadableCsr::Cycle));
    assert!(readable.contains(&ReadableCsr::Mhartid));
}

#[test]
fn generic_csr_writes_never_treat_control_csr_opt_in_as_a_capsule() {
    let mut rng = rand::rng();
    let mut config = RandomConfig::default();
    config.csr_selection_config.machine_csr_operands_enabled = true;
    config.csr_execution_config.machine_mode_access = true;
    config.csr_execution_config.linearize_writes = true;
    config.register_operand_config.integer_register_number_range = (8, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (21, 23);
    config.generation_coverage_config.selection_mode = GenerationSelectionMode::CoverageCycle;

    let count_without_contract = WritableCsr::enabled_count(&config);
    let mut generic = std::collections::BTreeSet::new();
    for cycle in 0..count_without_contract {
        config.generation_coverage_config.cycle_index = cycle as u64;
        generic.insert(
            WritableCsr::random_with_rng(&mut rng, &config)
                .expect("generic machine CSR domain must retain safe candidates"),
        );
    }
    for forbidden in [
        WritableCsr::Misa,
        WritableCsr::Mtvec,
        WritableCsr::Mepc,
        WritableCsr::Medeleg,
        WritableCsr::Mideleg,
    ] {
        assert!(
            !generic.contains(&forbidden),
            "{forbidden:?} must require an explicit execution-control contract"
        );
    }
    assert!(generic.contains(&WritableCsr::Mscratch));
    assert!(generic.contains(&WritableCsr::Mstatus));

    let readable_count_without_contract = ReadableCsr::enabled_count(&config);
    let mut readable_generic = std::collections::BTreeSet::new();
    for cycle in 0..readable_count_without_contract {
        config.generation_coverage_config.cycle_index = cycle as u64;
        readable_generic.insert(
            ReadableCsr::random_with_rng(&mut rng, &config)
                .expect("generic readable CSR domain must retain safe candidates"),
        );
    }
    assert!(!readable_generic.contains(&ReadableCsr::Mtvec));
    assert!(!readable_generic.contains(&ReadableCsr::Mepc));
    assert!(!readable_generic.contains(&ReadableCsr::Misa));

    config.csr_execution_config.execution_control_writes = true;
    let count_with_contract = WritableCsr::enabled_count(&config);
    assert_eq!(count_with_contract, count_without_contract);
    let mut explicit = std::collections::BTreeSet::new();
    for cycle in 0..count_with_contract {
        config.generation_coverage_config.cycle_index = cycle as u64;
        explicit.insert(
            WritableCsr::random_with_rng(&mut rng, &config)
                .expect("generic machine CSR domain must retain safe candidates"),
        );
    }
    assert_eq!(explicit, generic);
    for forbidden in [
        WritableCsr::Misa,
        WritableCsr::Mtvec,
        WritableCsr::Mepc,
        WritableCsr::Medeleg,
        WritableCsr::Mideleg,
    ] {
        assert!(
            !explicit.contains(&forbidden),
            "{forbidden:?} needs a typed capsule, not only an opt-in bit"
        );
    }

    let readable_count_with_contract = ReadableCsr::enabled_count(&config);
    let mut readable_explicit = std::collections::BTreeSet::new();
    for cycle in 0..readable_count_with_contract {
        config.generation_coverage_config.cycle_index = cycle as u64;
        readable_explicit.insert(
            ReadableCsr::random_with_rng(&mut rng, &config)
                .expect("generic readable CSR domain must retain safe candidates"),
        );
    }
    assert_eq!(readable_explicit, readable_generic);
    assert!(!readable_explicit.contains(&ReadableCsr::Mtvec));
    assert!(!readable_explicit.contains(&ReadableCsr::Mepc));
    assert!(!readable_explicit.contains(&ReadableCsr::Misa));

    let error = WritableCsr::Mtvec
        .validate_write_execution(&config)
        .expect_err("a flag alone is not a valid mtvec execution capsule");
    assert!(
        error
            .to_string()
            .contains("typed dedicated execution capsule"),
        "{error}"
    );
}

#[test]
fn unified_db_catalog_read_probes_cover_all_396_csr_addresses_without_writes() {
    let catalog = checked_in_standard_csr_catalog();
    assert_eq!(catalog.csrs.len(), 396);
    assert_eq!(
        catalog.source.commit,
        "e909b6c9d5124dcb1b1f91dfa7f1ff8432891b14"
    );

    let mut config = RandomConfig::default();
    config.csr_selection_config.catalog_read_probes_enabled = true;
    config.csr_execution_config.machine_mode_access = true;
    config.register_operand_config.integer_register_number_range = (8, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (21, 23);
    config.generation_coverage_config.selection_mode = GenerationSelectionMode::CoverageCycle;
    assert_eq!(ReadableCsr::enabled_count(&config), catalog.csrs.len());

    let mut rng = rand::rng();
    let mut addresses = std::collections::BTreeSet::new();
    for cycle in 0..catalog.csrs.len() {
        config.generation_coverage_config.cycle_index = cycle as u64;
        let csr = ReadableCsr::random_with_rng(&mut rng, &config)
            .expect("catalog probe must select an address");
        assert!(csr.as_writable().is_none());
        addresses.insert(csr.address().expect("catalog CSR address"));
    }
    assert_eq!(addresses.len(), catalog.csrs.len());

    let mstateen0 = ReadableCsr::from_name("mstateen0").expect("catalog name lookup");
    assert_eq!(mstateen0, ReadableCsr::Catalog(0x30c));
    assert_eq!(mstateen0.canonical_name(), "mstateen0");
    assert_eq!(mstateen0.encode_asm(), "0x30c");
    assert!(!mstateen0.is_architecturally_read_only());
    assert_eq!(ReadableCsr::decode_asm("0x30c").unwrap(), mstateen0);

    let mvendorid = ReadableCsr::from_name("mvendorid").expect("builtin name lookup");
    assert!(mvendorid.is_architecturally_read_only());
}

#[test]
fn frozen_catalog_writable_csr_audit_keeps_typed_write_coverage_explicit() {
    // Keep the policy-document denominator executable.  The catalog has many
    // more writable addresses than the generic write surface: a WritableCsr
    // model means that its value fields are understood, not that every
    // control-risk CSR is enabled without a dedicated execution capsule.
    let catalog = checked_in_standard_csr_catalog();
    let writable = catalog
        .csrs
        .iter()
        .filter(|entry| entry.writable)
        .collect::<Vec<_>>();
    assert_eq!(writable.len(), 323);
    let typed_catalog_entries = writable
        .iter()
        .filter(|entry| WritableCsr::from_name(&entry.name).is_some())
        .count();
    // 84 fixed catalog names (including H `mtinst`), the explicitly modeled Zicfiss `ssp`,
    // 58 low/high entries from the
    // `mhpmcounter3..31` family, four Smcntrpmf counter-filter CSRs, and
    // the standard Smctr `mctrctl` control register.
    assert_eq!(typed_catalog_entries, 148);

    // The remaining catalog write addresses must retain their numeric read
    // coverage instead of disappearing merely because their value semantics
    // require a future HPM/PMP/stateen/Debug/translation capsule.
    assert_eq!(writable.len() - typed_catalog_entries, 175);
}

#[test]
fn mctrctl_excludes_implementation_defined_custom_bits() {
    let mut rng = rand::rng();
    let config = RandomConfig::default();
    let standard_mask = 0x0000_ff3e_0000_1b87u64;
    for pattern in CsrValuePattern::SAFE {
        let value = WritableCsr::Mctrctl.value_for_pattern(pattern, &mut rng, &config);
        assert_eq!(value & !standard_mask, 0, "{pattern:?}");
        assert_eq!(value >> 60, 0, "{pattern:?} used CUSTOM");
    }
}

#[test]
fn counter_filter_csrs_only_generate_ratified_inhibit_fields() {
    let mut rng = rand::rng();
    for profile in [IsaProfile::rv32(), IsaProfile::rv64()] {
        let config = RandomConfig {
            isa_profile: profile,
            ..RandomConfig::default()
        };
        for pattern in CsrValuePattern::SAFE {
            for csr in [WritableCsr::Mcyclecfg, WritableCsr::Minstretcfg] {
                let value = csr.value_for_pattern(pattern, &mut rng, &config);
                let mask = if config.is_rv64() {
                    0b1_1111u64 << 58
                } else {
                    0
                };
                assert_eq!(value & !mask, 0, "{csr:?} {pattern:?}");
            }
            for csr in [WritableCsr::Mcyclecfgh, WritableCsr::Minstretcfgh] {
                let value = csr.value_for_pattern(pattern, &mut rng, &config);
                assert_eq!(value & !(0b1_1111u64 << 26), 0, "{csr:?} {pattern:?}");
            }
        }
    }
}

#[test]
fn hpm_counter_family_is_typed_without_expanding_to_handwritten_variants() {
    let mut rng = rand::rng();
    for index in [3u8, 17, 31] {
        let low_name = format!("mhpmcounter{index}");
        let high_name = format!("mhpmcounter{index}h");
        assert_eq!(
            WritableCsr::from_name(&low_name),
            Some(WritableCsr::Mhpmcounter(index))
        );
        assert_eq!(
            ReadableCsr::from_name(&low_name),
            Some(ReadableCsr::Mhpmcounter(index))
        );
        assert_eq!(
            WritableCsr::from_name(&high_name),
            Some(WritableCsr::Mhpmcounterh(index))
        );
        assert_eq!(
            ReadableCsr::from_name(&high_name),
            Some(ReadableCsr::Mhpmcounterh(index))
        );
    }
    for name in [
        "mhpmcounter2",
        "mhpmcounter32",
        "mhpmcounter2h",
        "mhpmcounter32h",
    ] {
        assert!(WritableCsr::from_name(name).is_none(), "{name}");
        assert!(ReadableCsr::from_name(name).is_none(), "{name}");
    }

    for profile in [IsaProfile::rv32(), IsaProfile::rv64()] {
        let mut config = RandomConfig {
            isa_profile: profile,
            ..RandomConfig::default()
        };
        config.csr_selection_config.machine_csr_operands_enabled = true;
        config.csr_execution_config.machine_mode_access = true;
        config.csr_execution_config.linearize_writes = true;
        let low = WritableCsr::Mhpmcounter(3);
        low.validate_write_execution(&config).unwrap();
        assert_eq!(
            low.random_legal_value(&mut rng, &config)
                & if config.is_rv32() {
                    !u64::from(u32::MAX)
                } else {
                    0
                },
            0
        );
        let high = WritableCsr::Mhpmcounterh(3);
        assert_eq!(
            high.validate_write_execution(&config).is_ok(),
            config.is_rv32()
        );
    }
}

#[test]
fn state_enable_security_and_indirect_csrs_remain_numeric_read_probes_until_typed_capsules_exist() {
    // These addresses are writable in the Unified DB, but writing them is not
    // equivalent to writing an isolated data register: stateen has an M -> H
    // -> S/VS gate chain, mseccfg can alter machine protection policy, and
    // sireg* depends on the immediately selected implementation-specific
    // indirect register.  Keep the full catalog read denominator while
    // preventing a future selector change from treating them as generic
    // save/write/restore values.
    for name in ["mstateen0", "hstateen0", "sstateen0", "mseccfg", "sireg"] {
        let readable = ReadableCsr::from_name(name)
            .unwrap_or_else(|| panic!("frozen Unified DB catalog must contain {name}"));
        assert!(matches!(readable, ReadableCsr::Catalog(_)), "{name}");
        assert!(readable.as_writable().is_none(), "{name}");
        assert!(WritableCsr::from_name(name).is_none(), "{name}");
    }
}

#[test]
fn sscsrind_selector_has_a_separate_safe_typed_write_domain() {
    let mut config = RandomConfig::default();
    config.csr_selection_config.indirect_csr_operands_enabled = true;
    config.csr_execution_config.machine_mode_access = true;
    config.csr_execution_config.linearize_writes = true;
    config.generation_coverage_config.selection_mode = GenerationSelectionMode::CoverageCycle;
    let mut rng = rand::rng();

    // The opt-in selects only SSELECT itself.  It does not smuggle the
    // implementation-specific SIREG aliases into the generic write domain.
    assert_eq!(WritableCsr::enabled_count(&config), 1);
    assert_eq!(
        WritableCsr::random_with_rng(&mut rng, &config).unwrap(),
        WritableCsr::Siselect
    );
    assert_eq!(
        ReadableCsr::from_name("siselect")
            .expect("typed selector")
            .as_writable(),
        Some(WritableCsr::Siselect)
    );
    assert!(WritableCsr::from_name("sireg").is_none());

    for pattern in CsrValuePattern::SAFE {
        let selector = WritableCsr::Siselect.value_for_pattern(pattern, &mut rng, &config);
        assert!(selector <= 0x0fff, "{pattern:?}: {selector:#x}");
    }
    for _ in 0..128 {
        assert!(WritableCsr::Siselect.random_legal_value(&mut rng, &config) <= 0x0fff);
    }
}

#[test]
fn directed_csr_values_preserve_reversible_pmp_and_typed_field_rules() {
    let mut rng = rand::rng();
    for profile in [IsaProfile::rv32(), IsaProfile::rv64()] {
        let config = RandomConfig {
            isa_profile: profile,
            ..RandomConfig::default()
        };
        for pattern in CsrValuePattern::SAFE {
            // Delegation masks are sparse typed field sets, not low-bit
            // ranges.  This catches accidental writes of read-only machine/
            // virtual causes and ensures newer guest-fault causes are not
            // silently omitted from directed values.
            let medeleg = WritableCsr::Medeleg.value_for_pattern(pattern, &mut rng, &config);
            let medeleg_mask = 0x00f0_b7ffu64;
            assert_eq!(
                medeleg & !medeleg_mask,
                0,
                "safe {pattern:?} used non-writable medeleg bits"
            );
            let hedeleg = WritableCsr::Hedeleg.value_for_pattern(pattern, &mut rng, &config);
            let hedeleg_mask = 0x0000_b1ffu64;
            assert_eq!(
                hedeleg & !hedeleg_mask,
                0,
                "safe {pattern:?} used non-writable hedeleg bits"
            );
            let mideleg = WritableCsr::Mideleg.value_for_pattern(pattern, &mut rng, &config);
            let mideleg_mask = 0x2222u64;
            assert_eq!(
                mideleg & !mideleg_mask,
                0,
                "safe {pattern:?} used non-writable mideleg bits"
            );
            let hideleg = WritableCsr::Hideleg.value_for_pattern(pattern, &mut rng, &config);
            let hideleg_mask = 0x2444u64;
            assert_eq!(
                hideleg & !hideleg_mask,
                0,
                "safe {pattern:?} used non-writable hideleg bits"
            );

            let pmp = WritableCsr::Pmpcfg0.value_for_pattern(pattern, &mut rng, &config);
            let entry_count = if config.is_rv32() { 4 } else { 8 };
            for index in 0..entry_count {
                let entry = ((pmp >> (index * 8)) & 0xff) as u8;
                assert_eq!(entry & 0x80, 0, "{pattern:?} set irreversible PMP L");
                assert!(entry & 0b10 == 0 || entry & 0b1 != 0, "{pattern:?}");
                assert_ne!(
                    (entry >> 3) & 0b11,
                    0b10,
                    "{pattern:?} used NA4 without a PMP granularity contract"
                );
            }

            let frm = WritableCsr::Frm.value_for_pattern(pattern, &mut rng, &config);
            assert!(frm <= 4, "safe {pattern:?} produced reserved frm={frm}");

            // `vcsr` is an alias, not a full-width vector implementation
            // register: only VXRM[1:0] and VXSAT[2] are architecturally
            // writable through it.  This must hold for every directed source
            // pattern so a generic CSR capsule cannot manufacture reserved
            // vector state while trying to test the alias.
            let vcsr = WritableCsr::Vcsr.value_for_pattern(pattern, &mut rng, &config);
            assert_eq!(vcsr & !0b111, 0, "safe {pattern:?} used reserved vcsr bits");

            // mcountinhibit bit 1 is reserved.  Every other selected bit is
            // a standard CY/IR or implementation-WARL HPM inhibit bit; an
            // unimplemented counter is expected to read back zero.
            let mcountinhibit =
                WritableCsr::Mcountinhibit.value_for_pattern(pattern, &mut rng, &config);
            assert_eq!(
                mcountinhibit & !0xffff_fffdu64,
                0,
                "safe {pattern:?} used reserved mcountinhibit bit"
            );
            let mtvec = WritableCsr::Mtvec.value_for_pattern(pattern, &mut rng, &config);
            assert!(matches!(mtvec & 0b11, 0 | 1));
            let mepc = WritableCsr::Mepc.value_for_pattern(pattern, &mut rng, &config);
            assert_eq!(mepc & 0b11, 0);

            let satp = WritableCsr::Satp.value_for_pattern(pattern, &mut rng, &config);
            let satp_mode = if config.is_rv32() {
                satp >> 31
            } else {
                satp >> 60
            };
            if satp_mode == 0 {
                assert_eq!(satp, 0, "Bare satp must not retain ASID/PPN fields");
            }

            let hgatp = WritableCsr::Hgatp.value_for_pattern(pattern, &mut rng, &config);
            let hgatp_mode = if config.is_rv32() {
                hgatp >> 31
            } else {
                hgatp >> 60
            };
            if hgatp_mode == 0 {
                assert_eq!(hgatp, 0, "Bare hgatp must not retain VMID/PPN fields");
            } else {
                assert_eq!(hgatp & 0b11, 0, "paged hgatp is x4-aligned");
            }

            let hstatus = WritableCsr::Hstatus.value_for_pattern(pattern, &mut rng, &config);
            if config.is_rv64() {
                assert!(
                    ((hstatus >> 32) & 0b11) <= 1,
                    "safe {pattern:?} produced reserved hstatus.VSXL"
                );
            }

            let mnstatus = WritableCsr::Mnstatus.value_for_pattern(pattern, &mut rng, &config);
            assert_eq!(
                mnstatus & !(0b11 << 11 | 1 << 9 | 1 << 7),
                0,
                "safe {pattern:?} used mstatus-only bits in mnstatus"
            );
            assert_ne!(
                (mnstatus >> 11) & 0b11,
                0b10,
                "safe {pattern:?} produced reserved mnstatus.MNPP"
            );
            assert_eq!(
                mnstatus & (1 << 3),
                0,
                "safe {pattern:?} set write-one-sticky mnstatus.NMIE"
            );

            let dcsr = WritableCsr::Dcsr.value_for_pattern(pattern, &mut rng, &config);
            let dcsr_status_mask = (0b1111u64 << 28) | (0b111 << 24) | (0b111 << 6) | (1 << 3);
            assert_eq!(
                dcsr & dcsr_status_mask,
                0,
                "safe {pattern:?} wrote DCSR status fields"
            );
            assert_ne!(
                dcsr & 0b11,
                0b10,
                "safe {pattern:?} produced reserved dcsr.PRV"
            );

            let envcfg = WritableCsr::Menvcfg.value_for_pattern(pattern, &mut rng, &config);
            let envcfg_low_mask = (1 << 7) | (1 << 6) | (0b11 << 4) | (1 << 3) | 1;
            let envcfg_mask = envcfg_low_mask
                | if config.is_rv64() {
                    (1u64 << 63) | (1 << 62) | (1 << 61)
                } else {
                    0
                };
            assert_eq!(envcfg & !envcfg_mask, 0);
            assert_ne!(
                (envcfg >> 4) & 0b11,
                0b10,
                "safe {pattern:?} generated reserved envcfg.CBIE"
            );
            if config.is_rv32() {
                let envcfgh = WritableCsr::Menvcfgh.value_for_pattern(pattern, &mut rng, &config);
                assert_eq!(envcfgh & !(0b111 << 29), 0);
            }
        }

        for _ in 0..128 {
            let medeleg = WritableCsr::Medeleg.random_legal_value(&mut rng, &config);
            assert_eq!(medeleg & !0x00f0_b7ff, 0);
            let hedeleg = WritableCsr::Hedeleg.random_legal_value(&mut rng, &config);
            assert_eq!(hedeleg & !0x0000_b1ff, 0);
            let mideleg = WritableCsr::Mideleg.random_legal_value(&mut rng, &config);
            assert_eq!(mideleg & !0x2222, 0);
            let hideleg = WritableCsr::Hideleg.random_legal_value(&mut rng, &config);
            assert_eq!(hideleg & !0x2444, 0);

            let satp = WritableCsr::Satp.random_legal_value(&mut rng, &config);
            let satp_mode = if config.is_rv32() {
                satp >> 31
            } else {
                satp >> 60
            };
            if satp_mode == 0 {
                assert_eq!(satp, 0, "Bare satp must be exactly zero");
            }

            let hgatp = WritableCsr::Hgatp.random_legal_value(&mut rng, &config);
            let hgatp_mode = if config.is_rv32() {
                hgatp >> 31
            } else {
                hgatp >> 60
            };
            if hgatp_mode == 0 {
                assert_eq!(hgatp, 0, "Bare hgatp must be exactly zero");
            } else {
                assert_eq!(hgatp & 0b11, 0, "paged hgatp must be x4-aligned");
            }
            if config.is_rv64() {
                let hstatus = WritableCsr::Hstatus.random_legal_value(&mut rng, &config);
                assert!(
                    ((hstatus >> 32) & 0b11) <= 1,
                    "random hstatus must not use reserved VSXL"
                );
            }
            let mnstatus = WritableCsr::Mnstatus.random_legal_value(&mut rng, &config);
            assert_eq!(mnstatus & !(0b11 << 11 | 1 << 9 | 1 << 7), 0);
            assert_ne!((mnstatus >> 11) & 0b11, 0b10);
            assert_eq!(mnstatus & (1 << 3), 0);

            let dcsr = WritableCsr::Dcsr.random_legal_value(&mut rng, &config);
            let dcsr_status_mask = (0b1111u64 << 28) | (0b111 << 24) | (0b111 << 6) | (1 << 3);
            assert_eq!(dcsr & dcsr_status_mask, 0);
            assert_ne!(dcsr & 0b11, 0b10);

            let envcfg = WritableCsr::Menvcfg.random_legal_value(&mut rng, &config);
            let envcfg_low_mask = (1 << 7) | (1 << 6) | (0b11 << 4) | (1 << 3) | 1;
            let envcfg_mask = envcfg_low_mask
                | if config.is_rv64() {
                    (1u64 << 63) | (1 << 62) | (1 << 61)
                } else {
                    0
                };
            assert_eq!(envcfg & !envcfg_mask, 0);
            assert_ne!((envcfg >> 4) & 0b11, 0b10);
        }
    }
}

#[test]
fn csr_warl_coercion_requires_two_explicit_configuration_signals() {
    let mut config = RandomConfig::default();
    config.csr_execution_config.write_value_patterns = vec![CsrValuePattern::WarlCoercionProbe];
    let error = config
        .validate()
        .expect_err("a coercion pattern without explicit authorization must fail");
    assert!(error.to_string().contains("intentional_warl_coercion"));

    config.csr_execution_config.intentional_warl_coercion = true;
    config
        .validate()
        .expect("the explicit intentional coercion domain should validate");
    let mut rng = rand::rng();
    assert_eq!(
        WritableCsr::Frm.value_for_pattern(CsrValuePattern::WarlCoercionProbe, &mut rng, &config,),
        5
    );
}

#[test]
fn csr_behavior_metadata_separates_control_flow_risks_and_field_semantics() {
    assert_eq!(
        WritableCsr::Mtvec.execution_risk(),
        CsrExecutionRisk::TrapVector
    );
    assert_eq!(
        WritableCsr::Satp.execution_risk(),
        CsrExecutionRisk::AddressTranslation
    );
    assert_eq!(
        WritableCsr::Mepc.execution_risk(),
        CsrExecutionRisk::ExceptionPc
    );
    assert!(WritableCsr::Mstatus.behavior().warl);
    assert!(WritableCsr::Mcause.behavior().wlrl);
    assert!(WritableCsr::Vxsat.behavior().has_sticky_bits);
    assert!(WritableCsr::Vcsr.behavior().has_sticky_bits);
    assert_eq!(
        WritableCsr::Mcountinhibit.execution_risk(),
        CsrExecutionRisk::CounterControl
    );
    assert_eq!(
        WritableCsr::Mcycle.execution_risk(),
        CsrExecutionRisk::CounterControl
    );
    assert!(ReadableCsr::Cycle.is_architecturally_read_only());
    assert!(!ReadableCsr::Mcycle.is_architecturally_read_only());
    assert!(!ReadableCsr::Mstatus.is_architecturally_read_only());
}

#[test]
fn counter_and_vcsr_write_domains_are_typed_and_xlen_aware() {
    let mut rng = rand::rng();
    for profile in [IsaProfile::rv32(), IsaProfile::rv64()] {
        let mut config = RandomConfig {
            isa_profile: profile,
            ..RandomConfig::default()
        };
        config.csr_selection_config.machine_csr_operands_enabled = true;
        config.csr_selection_config.vector_csr_operands_enabled = true;
        config.csr_execution_config.machine_mode_access = true;
        config.csr_execution_config.vector_state_enabled = true;
        config.csr_execution_config.linearize_writes = true;

        for csr in [
            WritableCsr::Mcountinhibit,
            WritableCsr::Mcycle,
            WritableCsr::Minstret,
            WritableCsr::Vcsr,
        ] {
            csr.validate_write_execution(&config)
                .unwrap_or_else(|error| {
                    panic!("{csr:?} should have a linear typed capsule: {error}")
                });
            for _ in 0..64 {
                let value = csr.random_legal_value(&mut rng, &config);
                let xlen_mask = if config.is_rv32() {
                    u64::from(u32::MAX)
                } else {
                    u64::MAX
                };
                assert_eq!(value & !xlen_mask, 0, "{csr:?} escaped XLEN");
            }
        }

        if config.is_rv32() {
            for csr in [WritableCsr::Mcycleh, WritableCsr::Minstreth] {
                csr.validate_write_execution(&config)
                    .unwrap_or_else(|error| panic!("RV32 {csr:?} should be available: {error}"));
            }
        } else {
            for csr in [WritableCsr::Mcycleh, WritableCsr::Minstreth] {
                assert!(
                    csr.validate_write_execution(&config).is_err(),
                    "RV64 must not expose {csr:?}"
                );
            }
        }
    }
}

#[test]
fn parse_asm_sign_extended_literal_supports_c_lui_display_form() {
    let parsed = parse_asm_sign_extended_literal("0xfffff", 20)
        .expect("expected c.lui display literal to parse");
    assert_eq!(parsed, -1);
}

#[test]
fn vector_type_immediate_rejects_reserved_encodings_and_round_trips_canonical_asm() {
    for raw in [0b100, 0b100 << 3, 1 << 8] {
        assert!(
            VectorTypeImmediate::new(raw).is_err(),
            "reserved vtypei {raw:#x} must be rejected"
        );
    }

    let value = VectorTypeImmediate::from_fields(32, VectorLmul::Mf2, true, false)
        .expect("e32,mf2,ta,mu is structurally legal");
    assert_eq!(value.encode_asm(), "e32, mf2, ta, mu");
    assert_eq!(
        VectorTypeImmediate::decode_asm("e32,mf2,ta,mu").expect("canonical vtype must parse"),
        value
    );
    assert_eq!(
        VectorTypeImmediate::decode_asm(&value.get().to_string())
            .expect("numeric assembly compatibility must remain available"),
        value
    );
}

#[test]
fn vector_type_random_generation_requires_and_obeys_the_explicit_contract() {
    let mut rng = rand::rng();
    let mut config = RandomConfig::default();
    let error = VectorTypeImmediate::random_with_rng(&mut rng, &config)
        .expect_err("the default config must not imply vector execution state");
    assert!(error.to_string().contains("state_enabled"), "{error}");

    config.vector_execution_config = VectorExecutionConfig {
        state_enabled: true,
        vlen_bits: 128,
        elen_bits: 64,
        sew_bits: vec![8, 16, 32, 64, 128],
        floating_sew_bits: vec![32, 64],
        lmul_values: vec![
            VectorLmul::Mf8,
            VectorLmul::Mf4,
            VectorLmul::Mf2,
            VectorLmul::M1,
            VectorLmul::M2,
            VectorLmul::M4,
            VectorLmul::M8,
        ],
        active_element_count_range: (2, 2),
        vstart_strategies: vec![
            VectorStartStrategy::Zero,
            VectorStartStrategy::FirstNonzero,
            VectorStartStrategy::MiddleActive,
            VectorStartStrategy::LastActive,
        ],
        vxrm_values: vec![0, 1, 2, 3],
        vxsat_values: vec![false, true],
        append_vxsat_readback: true,
        index_patterns: vec![
            VectorIndexPattern::SingleElementZero,
            VectorIndexPattern::ElementStride,
            VectorIndexPattern::ReverseElementStride,
        ],
        stride_patterns: vec![
            VectorStridePattern::SingleElementZero,
            VectorStridePattern::PositiveElementStride,
            VectorStridePattern::NegativeElementStride,
        ],
        tail_agnostic_probability: 0.5,
        mask_agnostic_probability: 0.5,
        masked_operation_probability: 0.0,
        mask_patterns: vec![
            VectorMaskPattern::AllActive,
            VectorMaskPattern::AllInactive,
            VectorMaskPattern::SparseAlternating,
            VectorMaskPattern::DenseAlternating,
        ],
        register_group_relationships: vec![crate::VectorRegisterGroupRelationship::Disjoint],
        operand_value_patterns: vec![
            crate::VectorOperandValuePattern::Zero,
            crate::VectorOperandValuePattern::One,
            crate::VectorOperandValuePattern::AllOnes,
            crate::VectorOperandValuePattern::SignedMinimum,
            crate::VectorOperandValuePattern::SignedMaximum,
            crate::VectorOperandValuePattern::AlternatingBitsLow,
            crate::VectorOperandValuePattern::AlternatingBitsHigh,
            crate::VectorOperandValuePattern::LaneIndex,
            crate::VectorOperandValuePattern::ReverseLaneIndex,
            crate::VectorOperandValuePattern::WalkingOne,
            crate::VectorOperandValuePattern::RoundingTie,
            crate::VectorOperandValuePattern::RandomBits,
        ],
        operand_scratch_memory_address_range: Some((0x1000, 0x100f)),
    };

    let error = VectorTypeImmediate::random_with_rng(&mut rng, &config)
        .expect_err("an explicitly configured unsupported SEW must be rejected");
    assert!(error.to_string().contains("unsupported SEW 128"), "{error}");
    config.vector_execution_config.sew_bits.pop();

    for _ in 0..2048 {
        let value = VectorTypeImmediate::random_with_rng(&mut rng, &config)
            .expect("the explicit vector contract has legal candidates");
        assert!(matches!(value.sew_bits(), 8 | 16 | 32 | 64));
        assert!(value.sew_bits() <= config.vector_execution_config.elen_bits);
        let (numerator, denominator) = value.lmul().ratio();
        let vlmax = u64::from(config.vector_execution_config.vlen_bits) * u64::from(numerator)
            / (u64::from(value.sew_bits()) * u64::from(denominator));
        assert!(vlmax >= 2);
        assert_ne!(value.vlmul_encoding(), 0b100);
    }
}

#[test]
fn atomic_transition_plans_cover_widths_boundaries_cas_and_rv64_word_noise() {
    use rand::SeedableRng as _;

    let mut rng = rand::rngs::StdRng::seed_from_u64(0x4154_4f4d_4943_504c);
    for width in [1, 2, 4, 8, 16] {
        let add = build_atomic_transition(
            AtomicSequenceOperation::Add,
            width,
            8,
            AtomicValueScenario::UnsignedWraparound,
            &mut rng,
        )
        .expect("build wrapping atomic add");
        assert_eq!(add.final_memory.as_u128(), 0, "width={width}");
        assert_eq!(add.observed_old_value, add.initial_memory);

        let cas_success = build_atomic_transition(
            AtomicSequenceOperation::CompareAndSwap,
            width,
            8,
            AtomicValueScenario::CasMatch,
            &mut rng,
        )
        .expect("build successful CAS");
        assert_eq!(cas_success.compare_succeeded, Some(true));
        assert_eq!(
            cas_success.final_memory.as_u128(),
            cas_success
                .data_register
                .truncated(width)
                .expect("truncate replacement")
                .as_u128()
        );

        let cas_failure = build_atomic_transition(
            AtomicSequenceOperation::CompareAndSwap,
            width,
            8,
            AtomicValueScenario::CasMismatchHighBit,
            &mut rng,
        )
        .expect("build failed CAS");
        assert_eq!(cas_failure.compare_succeeded, Some(false));
        assert_eq!(cas_failure.final_memory, cas_failure.initial_memory);
    }

    let noisy = build_atomic_transition(
        AtomicSequenceOperation::Xor,
        4,
        8,
        AtomicValueScenario::Rv64WordHighBitsNoise,
        &mut rng,
    )
    .expect("build RV64 word high-noise plan");
    assert_ne!(noisy.data_register.as_u128() >> 32, 0);
    assert_eq!(noisy.data_register.width_bytes, 8);

    assert!(
        build_atomic_transition(
            AtomicSequenceOperation::CompareAndSwap,
            4,
            8,
            AtomicValueScenario::UnsignedWraparound,
            &mut rng,
        )
        .is_err(),
        "incompatible scenarios must not fall back"
    );
}

#[test]
fn atomic_register_planner_respects_pair_alignment_aliases_and_configured_ranges() {
    use rand::SeedableRng as _;

    let mut rng = rand::rngs::StdRng::seed_from_u64(0x4154_4f4d_5f52_4547);
    let mut config = RandomConfig::default();
    config
        .memory_access_config
        .memory_base_register_number_range = (8, 12);
    config.register_operand_config.integer_register_number_range = (13, 20);
    config.atomic_execution_config.register_relationships =
        vec![AtomicRegisterRelationship::AllDistinct];
    let pair = plan_atomic_registers(2, 2, &mut rng, &config)
        .expect("configured ranges contain legal AMOCAS pair registers");
    assert!((8..=12).contains(&pair.address));
    assert!((13..=19).contains(&pair.data));
    assert!((13..=19).contains(&pair.destination));
    assert_eq!(pair.data % 2, 0);
    assert_eq!(pair.destination % 2, 0);
    assert_ne!(pair.data, pair.destination);

    config.register_operand_config.integer_register_number_range = (13, 13);
    assert!(
        plan_atomic_registers(2, 2, &mut rng, &config).is_err(),
        "the planner must not widen a range that contains no pair"
    );

    config.register_operand_config.integer_register_number_range = (8, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (21, 23);
    config.atomic_execution_config.register_relationships =
        vec![AtomicRegisterRelationship::AllDistinct];
    let all_distinct = plan_atomic_registers(1, 1, &mut rng, &config)
        .expect("ordinary range still has nonzero all-distinct assignments");
    assert_ne!(all_distinct.data, 0);
    assert_ne!(all_distinct.destination, 0);

    config.atomic_execution_config.register_relationships =
        vec![AtomicRegisterRelationship::DestinationAliasesData];
    let aliases = plan_atomic_registers(1, 1, &mut rng, &config)
        .expect("ordinary range has a nonzero destination/data alias assignment");
    assert_eq!(aliases.destination, aliases.data);
    assert_ne!(aliases.data, 0);

    config.atomic_execution_config.register_relationships =
        vec![AtomicRegisterRelationship::DestinationIsZero];
    let zero = plan_atomic_registers(1, 1, &mut rng, &config)
        .expect("explicit x0 relationship permits discard-result coverage");
    assert_eq!(zero.destination, 0);

    config.atomic_execution_config.register_relationships =
        vec![AtomicRegisterRelationship::DataIsZero];
    let zero = plan_atomic_registers(1, 1, &mut rng, &config)
        .expect("explicit x0 relationship permits constant-zero data coverage");
    assert_eq!(zero.data, 0);
}

#[test]
fn two_hart_atomic_linearization_oracle_requires_one_complete_serial_tuple() {
    let word = |value| AtomicBitValue::new(4, value).unwrap();
    let outcomes = evaluate_two_hart_atomic_linearizations(
        word(7),
        AtomicLinearizationOperation {
            operation: AtomicSequenceOperation::Add,
            access_width_bytes: 4,
            data: word(3),
            compare: None,
        },
        AtomicLinearizationOperation {
            operation: AtomicSequenceOperation::Swap,
            access_width_bytes: 4,
            data: word(0x55),
            compare: None,
        },
    )
    .expect("same-width atomics have two serial outcomes");

    assert_eq!(outcomes[0].order, AtomicSerialOrder::Hart0ThenHart1);
    assert_eq!(outcomes[0].old_hart0.as_u128(), 7);
    assert_eq!(outcomes[0].old_hart1.as_u128(), 10);
    assert_eq!(outcomes[0].final_memory.as_u128(), 0x55);
    assert_eq!(outcomes[1].order, AtomicSerialOrder::Hart1ThenHart0);
    assert_eq!(outcomes[1].old_hart0.as_u128(), 0x55);
    assert_eq!(outcomes[1].old_hart1.as_u128(), 7);
    assert_eq!(outcomes[1].final_memory.as_u128(), 0x58);

    // This tuple combines the old values from different serial orders and is
    // therefore not a legal linearization outcome even though each scalar
    // component occurs somewhere in the result set.
    let mixed = (
        outcomes[0].old_hart0,
        outcomes[1].old_hart1,
        outcomes[0].final_memory,
    );
    assert!(
        outcomes.iter().all(|outcome| {
            (outcome.old_hart0, outcome.old_hart1, outcome.final_memory) != mixed
        })
    );
}

#[test]
fn two_hart_atomic_linearization_rejects_width_mismatch() {
    let error = evaluate_two_hart_atomic_linearizations(
        AtomicBitValue::new(4, 0).unwrap(),
        AtomicLinearizationOperation {
            operation: AtomicSequenceOperation::Add,
            access_width_bytes: 4,
            data: AtomicBitValue::new(4, 1).unwrap(),
            compare: None,
        },
        AtomicLinearizationOperation {
            operation: AtomicSequenceOperation::Add,
            access_width_bytes: 8,
            data: AtomicBitValue::new(8, 1).unwrap(),
            compare: None,
        },
    )
    .expect_err("mixed-size operation requires a different explicit oracle domain");
    assert!(
        error
            .to_string()
            .contains("does not cover shared object width")
    );
}

#[test]
fn csr_read_portability_keeps_dynamic_values_out_of_the_normal_result_domain() {
    assert_eq!(
        CsrSequenceOperand::Readable(ReadableCsr::Cycle).read_result_portability(),
        CsrReadResultPortability::RecordOnly
    );
    assert_eq!(
        CsrSequenceOperand::Readable(ReadableCsr::Mvendorid).read_result_portability(),
        CsrReadResultPortability::RecordOnly
    );
    assert_eq!(
        CsrSequenceOperand::Readable(ReadableCsr::Catalog(0x7c0)).read_result_portability(),
        CsrReadResultPortability::RecordOnly
    );
    assert_eq!(
        CsrSequenceOperand::Writable(WritableCsr::Mscratch).read_result_portability(),
        CsrReadResultPortability::ComparableWhenSeeded
    );
}

#[test]
fn csr_record_only_result_range_must_be_exclusive() {
    let mut config = RandomConfig::default();
    config.register_operand_config.integer_register_number_range = (21, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (8, 15);
    config
        .register_operand_config
        .record_only_integer_register_number_range = (20, 20);
    config
        .validate()
        .expect("the three integer roles are disjoint");
    assert!(!config.integer_register_is_comparable(20));
    assert!(config.integer_register_is_comparable(21));

    config.register_operand_config.integer_register_number_range = (19, 31);
    let error = config
        .validate()
        .expect_err("record-only results must not lie inside the ordinary range");
    assert!(error.to_string().contains("must use disjoint registers"));
    config.register_operand_config.integer_register_number_range = (21, 31);

    config
        .memory_access_config
        .memory_base_register_number_range = (20, 20);
    let error = config
        .validate()
        .expect_err("record-only values must never become addresses");
    assert!(
        error
            .to_string()
            .contains("record-only values may only be recorded")
    );
}

#[test]
fn default_integer_register_roles_are_pairwise_disjoint() {
    let config = RandomConfig::default();
    config
        .validate()
        .expect("default register roles must validate");
    assert_eq!(
        config.register_operand_config.integer_register_number_range,
        (8, 31)
    );
    assert_eq!(
        config
            .register_operand_config
            .record_only_integer_register_number_range,
        (7, 7)
    );
    assert_eq!(
        config
            .memory_access_config
            .memory_base_register_number_range,
        (5, 6)
    );
}

#[test]
fn ordinary_integer_sampling_stays_inside_its_disjoint_range() {
    let config = RandomConfig {
        register_operand_config: RegisterOperandConfig {
            integer_register_number_range: (8, 10),
            record_only_integer_register_number_range: (7, 7),
            ..RegisterOperandConfig::default()
        },
        ..RandomConfig::default()
    };
    config.validate().expect("test ranges must be disjoint");
    let mut rng = rand::rng();
    for _ in 0..256 {
        let register = IntegerRegister::random_with_rng(&mut rng, &config)
            .expect("x8-x10 remain ordinary comparable candidates");
        assert!((8..=10).contains(&register.get()));
    }
}

#[test]
fn normal_control_flow_defaults_are_local_exception_free_and_loop_free() {
    let config = RandomConfig::default();
    assert_eq!(
        config
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios,
        vec![
            ConditionalBranchControlFlowScenario::ForwardOutcome,
            ConditionalBranchControlFlowScenario::BackwardRedirectOnce,
        ]
    );
    assert_eq!(
        config
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios,
        vec![
            IndirectJumpControlFlowScenario::LocalContinuation,
            IndirectJumpControlFlowScenario::LocalBackwardTrampoline,
            IndirectJumpControlFlowScenario::LocalContinuationWithClearedLowBit,
        ]
    );
    assert!(config.instruction_fetch_fault_config.scenarios.is_empty());
}

#[test]
fn normal_and_intentional_fault_indirect_jump_domains_are_mutually_exclusive() {
    let mut config = RandomConfig::default();
    config.instruction_fetch_fault_config.scenarios =
        vec![IntentionalInstructionFetchFaultScenario::InstructionAccessFaultAndResume];
    let error = config
        .validate()
        .expect_err("normal local jumps and intentional faults must not be sampled together");
    assert!(error.to_string().contains("mutually exclusive"), "{error}");

    config
        .control_flow_execution_config
        .indirect_jump_control_flow_scenarios
        .clear();
    config
        .instruction_fetch_fault_config
        .machine_mode_csr_access = true;
    config
        .instruction_fetch_fault_config
        .inaccessible_target_address = Some(0);
    config.register_operand_config.integer_register_number_range = (8, 31);
    config
        .memory_access_config
        .memory_base_register_number_range = (21, 23);
    config
        .validate()
        .expect("an explicitly isolated intentional fault domain is valid");
}

#[test]
fn multihart_plan_rejects_per_hart_table_length_mismatch() {
    let mut plan = MultihartSequencePlan {
        hart_count: 2,
        generator_loops_are_bounded: true,
        ..MultihartSequencePlan::default()
    };
    plan.protected_sequence_indices = vec![BTreeSet::new()];
    let error = plan
        .validate_execution_contracts()
        .expect_err("per-hart protected table cannot be silently truncated");
    assert!(error.contains("protected_sequence_indices"), "{error}");
}

#[test]
fn multihart_plan_rejects_dependency_plan_for_the_wrong_hart() {
    let mut plan = MultihartSequencePlan {
        hart_count: 2,
        generator_loops_are_bounded: true,
        ..MultihartSequencePlan::default()
    };
    plan.register_dependency_plans = vec![
        HartRegisterDependencyPlan {
            hart_id: 1,
            ..HartRegisterDependencyPlan::default()
        },
        HartRegisterDependencyPlan {
            hart_id: 1,
            ..HartRegisterDependencyPlan::default()
        },
    ];
    let error = plan
        .validate_execution_contracts()
        .expect_err("dependency plan order is part of replay identity");
    assert!(
        error.contains("register dependency plan at index 0"),
        "{error}"
    );
}

#[test]
fn multihart_plan_rejects_duplicate_schedule_points() {
    let point = MultihartSchedulePoint {
        hart_id: 0,
        epoch: 0,
        phase: MultihartSchedulePhase::PreTarget,
        delay_count: 1,
        strategy: MultihartBackoffStrategy::Fixed,
    };
    let mut plan = MultihartSequencePlan {
        hart_count: 2,
        generator_loops_are_bounded: true,
        schedule: MultihartSchedulePlan {
            backoff_strategy: MultihartBackoffStrategy::Fixed,
            epoch_count: 1,
            points: vec![point.clone(), point],
            max_total_delay_instructions_per_hart: 4,
            ..MultihartSchedulePlan::default()
        },
        ..MultihartSequencePlan::default()
    };
    let error = plan
        .validate_execution_contracts()
        .expect_err("duplicate phase points make schedule replay ambiguous");
    assert!(error.contains("duplicate schedule point"), "{error}");
    plan.schedule.points.clear();
    plan.validate_execution_contracts()
        .expect("an empty schedule remains a valid finite schedule");
}

#[test]
fn multihart_plan_requires_realized_schedule_and_lifecycle_owners_to_match() {
    let lifecycle = MultihartLifecyclePlan::new(3, 9, 2).expect("valid owner lifecycle");
    let mut plan = MultihartSequencePlan {
        hart_count: 3,
        lifecycle: Some(lifecycle),
        schedule: MultihartSchedulePlan {
            completion_owner_hart: 1,
            realized_hart_order: vec![0, 1, 2],
            points: vec![MultihartSchedulePoint {
                hart_id: 0,
                epoch: 0,
                phase: MultihartSchedulePhase::Launch,
                delay_count: 0,
                strategy: MultihartBackoffStrategy::None,
            }],
            epoch_count: 1,
            max_total_delay_instructions_per_hart: 1,
            ..MultihartSchedulePlan::default()
        },
        generator_loops_are_bounded: true,
        ..MultihartSequencePlan::default()
    };
    let error = plan
        .validate_execution_contracts()
        .expect_err("realized schedule and lifecycle owners must agree");
    assert!(error.contains("does not match schedule owner"), "{error}");

    // A legacy empty schedule is allowed to deserialize with the default
    // owner field while retaining a pre-existing nonzero lifecycle owner.
    plan.schedule = MultihartSchedulePlan::default();
    plan.validate_execution_contracts()
        .expect("legacy empty schedule remains readable");
}

#[test]
fn multihart_plan_validates_persisted_graph_edges() {
    let valid = MultihartSequencePlan {
        hart_count: 4,
        interaction_graph: Some(MultihartInteractionGraph::Tree),
        interaction_graph_edges: vec![(0, 1), (0, 2), (1, 3)],
        generator_loops_are_bounded: true,
        ..MultihartSequencePlan::default()
    };
    valid
        .validate_execution_contracts()
        .expect("connected graph edges should validate");

    let duplicate = MultihartSequencePlan {
        interaction_graph_edges: vec![(0, 1), (1, 0)],
        ..valid.clone()
    };
    let error = duplicate
        .validate_execution_contracts()
        .expect_err("duplicate undirected edges must be rejected");
    assert!(error.contains("duplicate edge"), "{error}");

    let disconnected = MultihartSequencePlan {
        interaction_graph_edges: vec![(0, 1), (2, 3)],
        ..valid
    };
    let error = disconnected
        .validate_execution_contracts()
        .expect_err("disconnected graph edges must be rejected");
    assert!(error.contains("reaches 2 of 4"), "{error}");
}
