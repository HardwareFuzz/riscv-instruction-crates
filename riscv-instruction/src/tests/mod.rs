use crate::*;
use enum_iterator::all;
use rand::{SeedableRng, rngs::StdRng};
use riscv_instruction_types::{
    AsmEncode, ConditionalBranchControlFlowScenario, DirectJumpControlFlowScenario, FLen,
    IsaProfile, MemoryAccessConfig, RandomGenerationError, RegisterOperandConfig,
    ScalarFloatingPointBoxingPattern, ScalarFloatingPointNanPayloadPattern,
    ScalarFloatingPointNanSign, ScalarFloatingPointValuePattern, XLen,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicU64, Ordering},
};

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
        memory_base_register_number_ranges: (8, 12).into(),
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
        integer_register_number_ranges: (8, 31).into(),
        record_only_integer_register_number_ranges: (7, 7).into(),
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
    config.wait_config.supervisor_pmp_entry0_unlocked = true;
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
    config.lr_sc_execution_config.constrained_loop_retry_budget = Some(8);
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

fn rv32_test_random_config(extension: RV32Extensions) -> RandomConfig {
    let mut config = RandomConfig {
        isa_profile: IsaProfile::new(XLen::X32, Some(FLen::F128)),
        csr_selection_config: csr_config_from_rv32_extensions(&[extension]),
        ..test_random_config()
    };
    config
        .register_operand_config
        .integer_register_number_ranges = (8, 16).into();
    config
        .register_operand_config
        .record_only_integer_register_number_ranges = (17, 31).into();
    config
}

fn rv64_test_random_config(extension: RV64Extensions) -> RandomConfig {
    let mut config = RandomConfig {
        isa_profile: IsaProfile::new(XLen::X64, Some(FLen::F128)),
        csr_selection_config: csr_config_from_rv64_extensions(&[extension]),
        ..test_random_config()
    };
    config
        .register_operand_config
        .integer_register_number_ranges = (8, 16).into();
    config
        .register_operand_config
        .record_only_integer_register_number_ranges = (17, 31).into();
    config
}

/// This is an external-toolchain audit rather than a source of fuzzing
/// entropy.  Keep its input reproducible so a failed generated assembly
/// file can be regenerated from the reported extension and seed.
const GNU_ASSEMBLY_AUDIT_SEED: u64 = 0x474e_555f_4153_4d31;
const SAMPLES_PER_INSTRUCTION: usize = 30;

fn stable_gnu_audit_seed(label: &str) -> u64 {
    // Fixed FNV-1a mixing rather than `DefaultHasher`: the latter is not
    // a stable cross-version test input contract.
    label.bytes().fold(GNU_ASSEMBLY_AUDIT_SEED, |seed, byte| {
        (seed ^ u64::from(byte)).wrapping_mul(0x1000_0000_01b3)
    })
}

fn create_gnu_assembly_audit_dir(label: &str) -> PathBuf {
    let unique = format!(
        "{}_{}_{}",
        label,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    );
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/gnu-assembly-audit")
        .join(unique);
    std::fs::create_dir_all(&directory).unwrap_or_else(|error| {
        panic!(
            "failed to create GNU assembly audit directory {}: {error}",
            directory.display()
        )
    });
    directory
}

fn gnu_assembly_audit_dir() -> &'static PathBuf {
    static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
    DIRECTORY.get_or_init(|| create_gnu_assembly_audit_dir("full-catalog"))
}

fn next_gnu_audit_file_id() -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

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
    let mut rng = StdRng::seed_from_u64(stable_gnu_audit_seed(&format!("RV32_{extension:?}")));
    let config = rv32_test_random_config(extension);
    let results =
        extension.all_instruction_sequences_for_test(&mut rng, &config, SAMPLES_PER_INSTRUCTION);
    results
        .into_iter()
        .map(|r| r.map(|seq| seq.encode_asm()))
        .collect()
}

fn generate_rv64_instructions(
    extension: RV64Extensions,
) -> Result<Vec<String>, RandomGenerationError> {
    let mut rng = StdRng::seed_from_u64(stable_gnu_audit_seed(&format!("RV64_{extension:?}")));
    let config = rv64_test_random_config(extension);
    let results =
        extension.all_instruction_sequences_for_test(&mut rng, &config, SAMPLES_PER_INSTRUCTION);
    results
        .into_iter()
        .map(|r| r.map(|seq| seq.encode_asm()))
        .collect()
}

fn create_assembly_file(instructions: &[String], filename: &Path) -> std::io::Result<()> {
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
                if filename.exists() {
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
                            format!(
                                "文件创建后不存在: {} (尝试 {})",
                                filename.display(),
                                attempt
                            ),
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

fn resolve_riscv_assembler() -> PathBuf {
    if let Ok(path) = std::env::var("RISCV_AS") {
        let path = path.trim();
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }

    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/riscv64-unknown-elf-as");
    if bundled.is_file() {
        return bundled;
    }

    PathBuf::from("riscv64-unknown-elf-as")
}

fn test_assembly(filename: &Path, march: &str, output_path: &Path) -> (bool, String) {
    // Re-check that the input file exists before running the test.
    for check_attempt in 1..=3 {
        if filename.exists() {
            break;
        } else {
            if check_attempt < 3 {
                println!("    检查 {}: 文件不存在，等待...", check_attempt);
                std::thread::sleep(std::time::Duration::from_millis(100));
            } else {
                return (
                    false,
                    format!("输入文件在所有检查后仍不存在: {}", filename.display()),
                );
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
                        return (false, format!("输入文件 {} 为空", filename.display()));
                    }
                    if !content.contains(".section .text") {
                        return (
                            false,
                            format!("输入文件 {} 内容格式不正确", filename.display()),
                        );
                    }
                }
                Err(e) => {
                    return (
                        false,
                        format!("无法读取输入文件 {}: {}", filename.display(), e),
                    );
                }
            }
        }
        Err(e) => {
            return (
                false,
                format!("无法打开输入文件 {}: {}", filename.display(), e),
            );
        }
    }

    // Resolve the absolute file path.
    let abs_path = match std::fs::canonicalize(filename) {
        Ok(path) => path.to_string_lossy().to_string(),
        Err(_) => filename.display().to_string(),
    };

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
                    output_path.display(),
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
        "{}_{}",
        sanitize_filename_component(march),
        next_gnu_audit_file_id()
    );
    let asm_path = gnu_assembly_audit_dir().join(format!("probe_{suffix}.S"));
    let output_path = gnu_assembly_audit_dir().join(format!("probe_{suffix}.o"));
    let asm_source = ".section .text\n.global _start\n_start:\n    addi x0, x0, 0\n";

    let probe = (|| {
        std::fs::write(&asm_path, asm_source)
            .map_err(|err| format!("无法写入 march 探测文件 {}: {}", asm_path.display(), err))?;

        let abs_path = std::fs::canonicalize(&asm_path)
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|_| asm_path.display().to_string());

        let output = Command::new(&assembler)
            .arg(format!("-march={}", march))
            .arg("-o")
            .arg(&output_path)
            .arg(&abs_path)
            .output()
            .map_err(|err| {
                format!(
                    "march 探测命令执行失败: {} -march={} -o {} {}: {}",
                    assembler_display,
                    march,
                    output_path.display(),
                    abs_path,
                    err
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
                    march,
                    assembler_display,
                    march,
                    output_path.display(),
                    abs_path,
                    stdout,
                    stderr
                ),
            });
        }

        if !output.status.success() || stderr_lower.contains("error") {
            return Ok(MarchProbe::ProbeFailure {
                reason: format!(
                    "march 探测失败\nCommand: {} -march={} -o {} {}\nSTDOUT:\n{}\nSTDERR:\n{}",
                    assembler_display,
                    march,
                    output_path.display(),
                    abs_path,
                    stdout,
                    stderr
                ),
            });
        }

        Ok(MarchProbe::Supported)
    })();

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

fn run_in_parallel<E>(items: Vec<E>, worker: fn(E) -> TestResult, threads: usize) -> Vec<TestResult>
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

    let filename = gnu_assembly_audit_dir().join(format!("test_{extension_name}.S"));

    if let Err(e) = create_assembly_file(&instructions, &filename) {
        return TestResult::failure(
            extension_name,
            format!("无法创建汇编文件 {}: {}", filename.display(), e),
        );
    }

    if !filename.exists() {
        return TestResult::failure(
            extension_name,
            format!("汇编文件 {} 创建后不存在", filename.display()),
        );
    }

    let output_path = gnu_assembly_audit_dir().join(format!("output_{extension_name}.o"));
    let (success, error_info) = test_assembly(&filename, &march, &output_path);

    let result = if success {
        TestResult::success(extension_name)
    } else {
        let mut details = if error_info.is_empty() {
            "未知错误".to_string()
        } else {
            error_info
        };

        match create_error_log(
            gnu_assembly_audit_dir(),
            &extension_name,
            &instructions,
            &march,
            &details,
        ) {
            Ok((log_file, asm_file)) => {
                details.push_str(&format!("; 错误日志: {}; 汇编文件: {}", log_file, asm_file));
            }
            Err(e) => details.push_str(&format!("; 创建错误日志失败: {}", e)),
        }

        TestResult::failure(extension_name, details)
    };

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

    let filename = gnu_assembly_audit_dir().join(format!("test_{extension_name}.S"));

    if let Err(e) = create_assembly_file(&instructions, &filename) {
        return TestResult::failure(
            extension_name,
            format!("无法创建汇编文件 {}: {}", filename.display(), e),
        );
    }

    if !filename.exists() {
        return TestResult::failure(
            extension_name,
            format!("汇编文件 {} 创建后不存在", filename.display()),
        );
    }

    let output_path = gnu_assembly_audit_dir().join(format!("output_{extension_name}.o"));
    let (success, error_info) = test_assembly(&filename, &march, &output_path);

    let result = if success {
        TestResult::success(extension_name)
    } else {
        let mut details = if error_info.is_empty() {
            "未知错误".to_string()
        } else {
            error_info
        };

        match create_error_log(
            gnu_assembly_audit_dir(),
            &extension_name,
            &instructions,
            &march,
            &details,
        ) {
            Ok((log_file, asm_file)) => {
                details.push_str(&format!("; 错误日志: {}; 汇编文件: {}", log_file, asm_file));
            }
            Err(e) => details.push_str(&format!("; 创建错误日志失败: {}", e)),
        }

        TestResult::failure(extension_name, details)
    };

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
    audit_dir: &Path,
    extension_name: &str,
    instructions: &[String],
    march: &str,
    error_info: &str,
) -> std::io::Result<(String, String)> {
    let error_log_dir = audit_dir.join("failures");
    std::fs::create_dir_all(&error_log_dir)?;

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let log_filename = error_log_dir.join(format!("{extension_name}_{timestamp}_errors.log"));

    // Build the full log contents in memory.
    let mut log_content = String::new();

    log_content.push_str("=== 错误日志 ===\n");
    log_content.push_str(&format!("指令集扩展: {}\n", extension_name));
    log_content.push_str(&format!(
        "Generation seed: 0x{:016x}\n",
        stable_gnu_audit_seed(extension_name)
    ));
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
    let asm_filename = error_log_dir.join(format!("{extension_name}_{timestamp}.S"));
    create_assembly_file(instructions, &asm_filename)?;

    Ok((
        log_filename.display().to_string(),
        asm_filename.display().to_string(),
    ))
}

#[test]
#[ignore = "external 30-samples-per-instruction GNU audit; run explicitly in the GNU audit CI job"]
fn gnu_assembler_catalog_audit_covers_multiple_samples_per_instruction() {
    let audit_dir = gnu_assembly_audit_dir();
    println!(
        "GNU assembly catalog audit: seed=0x{GNU_ASSEMBLY_AUDIT_SEED:016x}, artifacts={}",
        audit_dir.display()
    );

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
            TestOutcome::Failure { .. } => {
                // A supported -march followed by an instruction assembly
                // failure is a regression, not an implicit capability gap.
                // The full catalog runner owns per-instruction capability
                // classification; this audit must not hide model errors by
                // guessing from diagnostic text.
                failed_cases.push(result);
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

    if failed_cases.is_empty() {
        std::fs::remove_dir_all(audit_dir).unwrap_or_else(|error| {
            panic!(
                "GNU assembly audit succeeded but could not clean its own directory {}: {error}",
                audit_dir.display()
            )
        });
        return;
    }

    panic!(
        "GNU 汇编审计失败：{} 个扩展失败；artifact 保留在 {}",
        failed_cases.len(),
        audit_dir.display()
    );
}

