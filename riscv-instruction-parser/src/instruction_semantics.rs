//! Instruction semantic inference from unified-db fields.
//!
//! The parser keeps raw YAML conversion close to upstream data, but a few
//! higher-level behaviors are still worth extracting here so later stages do
//! not fall back to instruction-name matching.

use crate::operand_inference::infer_operand_kind;
use crate::operation_dataflow::{analyze_operation_for_bases, operation_has_deterministic_result};
use regex::Regex;
use riscv_instruction_schema::{
    AtomicOperationKind, AtomicResultSemantics, ISABase, InstructionConcurrencySemantics,
    InstructionControlFlowSemantics, InstructionCsrSemantics, InstructionResultContract,
    InstructionResultContractEvidence, InstructionResultDataflowStatus,
    InstructionResultDefinedness, InstructionResultDefinednessEvidence,
    InstructionResultNormativeProvenance, InstructionResultRequirement,
    InstructionResultUniqueness, InstructionResultUniquenessClass, InstructionSemantics,
    MemoryConcurrencyClass, MemoryOrdering, Operand, OperandKind, RegisterBank, RegisterSpec,
    YamlInstruction,
};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) fn infer_instruction_semantics(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
) -> InstructionSemantics {
    infer_instruction_semantics_for_bases(yaml_inst, operands, &[ISABase::RV32, ISABase::RV64])
}

pub(crate) fn infer_instruction_semantics_for_bases(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
    isa_bases: &[ISABase],
) -> InstructionSemantics {
    let csr = infer_csr_semantics(yaml_inst, operands);
    let control_flow = infer_control_flow_semantics(yaml_inst, operands);
    let concurrency = infer_concurrency_semantics(yaml_inst);
    let (result_contracts, result_dataflow) =
        infer_register_result_contracts(yaml_inst, operands, isa_bases);
    InstructionSemantics {
        result_contracts,
        result_dataflow,
        csr,
        control_flow,
        concurrency,
        touches_floating_point: operands.iter().any(is_floating_point_register_operand),
        touches_vector_registers: operands.iter().any(is_vector_register_operand),
        ..InstructionSemantics::default()
    }
}

/// Build exact dependency contracts only when the Unified DB operation body
/// can be conservatively traced from the destination to named inputs. Unknown
/// syntax and helper functions intentionally leave the output uncontracted.
fn infer_register_result_contracts(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
    isa_bases: &[ISABase],
) -> (
    BTreeMap<String, InstructionResultContract>,
    BTreeMap<String, InstructionResultDataflowStatus>,
) {
    let mut contracts = BTreeMap::new();
    let mut statuses = BTreeMap::new();
    let Some(integer_destination) = integer_xd_destination(operands) else {
        return (contracts, statuses);
    };
    if yaml_inst
        .operation
        .as_deref()
        .is_none_or(|operation| operation.trim().is_empty())
    {
        return (contracts, statuses);
    }
    let Some(flow) = analyze_operation_for_bases(
        yaml_inst.operation.as_deref(),
        operands,
        &integer_destination.name,
        isa_bases,
    ) else {
        statuses.insert(
            integer_destination.name.clone(),
            InstructionResultDataflowStatus::Unsupported,
        );
        if let Some(contract) =
            reviewed_loop_result_contract(yaml_inst, operands, &integer_destination.name, isa_bases)
        {
            contracts.insert(integer_destination.name.clone(), contract);
        }
        return (contracts, statuses);
    };
    statuses.insert(
        integer_destination.name.clone(),
        InstructionResultDataflowStatus::Analyzed,
    );
    // Operation parsing and description scanning are screening signals only.
    // They cannot establish a normative architectural result contract.
    let passed_operation_screening = operation_has_deterministic_result(
        yaml_inst.operation.as_deref(),
        operands,
        &integer_destination.name,
        isa_bases,
    );
    let screening_has_alternate_result_warning =
        description_permits_alternate_result(&yaml_inst.description);
    let uniqueness = reviewed_integer_result_uniqueness(
        &yaml_inst.name,
        isa_bases,
        &flow.dependencies,
        &flow.source_operands,
        &flow.memory_read_widths_bits,
        flow.memory_read_count,
        &flow.memory_read_address_operands,
        flow.reads_destination,
        &flow.legality_extensions,
    );
    contracts.insert(
        integer_destination.name.clone(),
        InstructionResultContract {
            dependencies: flow.dependencies,
            source_operands: flow.source_operands,
            memory_read_widths_bits: flow.memory_read_widths_bits,
            memory_read_count: flow.memory_read_count,
            memory_read_address_operands: flow.memory_read_address_operands,
            legality_extensions: flow.legality_extensions,
            reads_destination: flow.reads_destination,
            evidence: Some(InstructionResultContractEvidence::UnifiedDbOperation),
            definedness: if passed_operation_screening && !screening_has_alternate_result_warning {
                InstructionResultDefinedness::FullyDefined
            } else {
                InstructionResultDefinedness::MayBeUnspecified
            },
            definedness_evidence: (passed_operation_screening
                && !screening_has_alternate_result_warning)
                .then_some(
                    InstructionResultDefinednessEvidence::UnifiedDbDeterministicOperationSubset,
                ),
            uniqueness,
        },
    );
    (contracts, statuses)
}

/// Hand-reviewed normative result classifications for a small scalar
/// integer subset. Operation parsing contributes only the dependency facts;
/// a citation is attached only when the mnemonic, ISA-base applicability,
/// exact source shape, implicit destination read, memory footprint, and
/// legality guards match this reviewed profile.
struct ReviewedIntegerResultProfile {
    section: &'static str,
    version: &'static str,
    expected_sources: &'static [&'static str],
    expected_memory_read_width_bits: Option<u16>,
    reads_destination: bool,
    legality_extensions: &'static [&'static str],
    rv64_only: bool,
    same_isa_extensions: bool,
}

fn reviewed_integer_result_profile(name: &str) -> Option<ReviewedIntegerResultProfile> {
    use ReviewedIntegerResultProfile as Profile;

    const REG_SOURCES: &[&str] = &["xs1", "xs2"];
    const IMM_SOURCES: &[&str] = &["imm", "xs1"];
    const SHAMT_SOURCES: &[&str] = &["shamt", "xs1"];

    let register = |section: &'static str| Profile {
        section,
        version: "20240411",
        expected_sources: REG_SOURCES,
        expected_memory_read_width_bits: None,
        reads_destination: false,
        legality_extensions: &[],
        rv64_only: false,
        same_isa_extensions: false,
    };
    let immediate = |section: &'static str, expected_sources: &'static [&'static str]| Profile {
        section,
        version: "20240411",
        expected_sources,
        expected_memory_read_width_bits: None,
        reads_destination: false,
        legality_extensions: &[],
        rv64_only: false,
        same_isa_extensions: false,
    };

    Some(match name {
        "addi" | "slti" | "sltiu" | "xori" | "ori" | "andi" => immediate(
            "RV32I §2.4.2, Integer Register-Immediate Instructions",
            IMM_SOURCES,
        ),
        "slli" | "srli" | "srai" => immediate(
            "RV32I §2.4.2, Integer Register-Immediate Instructions",
            SHAMT_SOURCES,
        ),
        "add" | "sub" | "sll" | "slt" | "sltu" | "xor" | "srl" | "sra" | "or" | "and" => {
            register("RV32I §2.4.3, Integer Register-Register Instructions")
        }
        "mul" | "mulh" | "mulhsu" | "mulhu" | "div" | "divu" | "rem" | "remu" => Profile {
            section: if matches!(name, "mul" | "mulh" | "mulhsu" | "mulhu") {
                "M Extension §8.1, Multiplication Operations"
            } else {
                "M Extension §8.2, Division Operations and division-by-zero/overflow table"
            },
            version: "20240411; M 2.0",
            expected_sources: &["xs1", "xs2"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["M"],
            rv64_only: false,
            same_isa_extensions: true,
        },
        "mulw" | "divw" | "divuw" | "remw" | "remuw" => Profile {
            section: if name == "mulw" {
                "M Extension §8.1, Multiplication Operations"
            } else {
                "M Extension §8.2, Division Operations and division-by-zero/overflow table"
            },
            version: "20240411; M 2.0",
            expected_sources: &["xs1", "xs2"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["M"],
            rv64_only: true,
            same_isa_extensions: true,
        },
        "lui" => Profile {
            section: "RV32I/RV64I, LUI (Load Upper Immediate) Instruction",
            version: "20240411",
            expected_sources: &["uimm"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: false,
            same_isa_extensions: false,
        },
        "addw" | "subw" | "sllw" | "srlw" | "sraw" => Profile {
            section: "RV64I, 32-bit Integer Computational Instructions",
            version: "20240411; RV64I 2.1",
            expected_sources: &["xs1", "xs2"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: true,
            same_isa_extensions: false,
        },
        "addiw" => Profile {
            section: "RV64I, 32-bit Integer Register-Immediate Instructions",
            version: "20240411; RV64I 2.1",
            expected_sources: &["imm", "xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: true,
            same_isa_extensions: false,
        },
        "slliw" | "srliw" | "sraiw" => Profile {
            section: "RV64I, 32-bit Integer Register-Immediate Instructions",
            version: "20240411; RV64I 2.1",
            expected_sources: &["shamt", "xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: true,
            same_isa_extensions: false,
        },
        "lb" | "lbu" => Profile {
            section: "RV32I/RV64I, Load and Store Instructions",
            version: "20240411",
            expected_sources: &["imm", "xs1"],
            expected_memory_read_width_bits: Some(8),
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: false,
            same_isa_extensions: false,
        },
        "lh" | "lhu" => Profile {
            section: "RV32I/RV64I, Load and Store Instructions",
            version: "20240411",
            expected_sources: &["imm", "xs1"],
            expected_memory_read_width_bits: Some(16),
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: false,
            same_isa_extensions: false,
        },
        "lw" => Profile {
            section: "RV32I/RV64I, Load and Store Instructions",
            version: "20240411",
            expected_sources: &["imm", "xs1"],
            expected_memory_read_width_bits: Some(32),
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: false,
            same_isa_extensions: false,
        },
        "lwu" => Profile {
            section: "RV64I, Load and Store Instructions",
            version: "20240411; RV64I 2.1",
            expected_sources: &["imm", "xs1"],
            expected_memory_read_width_bits: Some(32),
            reads_destination: false,
            legality_extensions: &[],
            rv64_only: true,
            same_isa_extensions: false,
        },
        "c.add" => Profile {
            section: "Zca, C.ADD Integer Register-Register Instruction",
            version: "20240411; Zca 1.0",
            expected_sources: &["xs2"],
            expected_memory_read_width_bits: None,
            reads_destination: true,
            legality_extensions: &[],
            rv64_only: false,
            same_isa_extensions: true,
        },
        "rev8" => Profile {
            section: "Zbb 1.0, rev8 Byte-reverse register",
            version: "20240411; Zbb 1.0",
            expected_sources: &["xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["B"],
            rv64_only: false,
            same_isa_extensions: true,
        },
        "orc.b" => Profile {
            section: "Zbb 1.0, OR-combine, byte granule",
            version: "20240411; Zbb 1.0",
            expected_sources: &["xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["B"],
            rv64_only: false,
            same_isa_extensions: true,
        },
        "cpop" => Profile {
            section: "Zbb 1.0, Count set bits",
            version: "20240411; Zbb 1.0",
            expected_sources: &["xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["B"],
            rv64_only: false,
            same_isa_extensions: true,
        },
        "cpopw" => Profile {
            section: "Zbb 1.0, Count set bits in word",
            version: "20240411; Zbb 1.0",
            expected_sources: &["xs1"],
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["B"],
            rv64_only: true,
            same_isa_extensions: true,
        },
        "clmul" | "clmulh" | "clmulr" => Profile {
            section: "Zbc 1.0, Carry-less multiplication",
            version: "20240411; Zbc 1.0",
            expected_sources: REG_SOURCES,
            expected_memory_read_width_bits: None,
            reads_destination: false,
            legality_extensions: &["B"],
            rv64_only: false,
            same_isa_extensions: true,
        },
        // `ld` is intentionally absent: its normalized record represents
        // RV32 Zilsd's register-pair result and RV64I's single-register result
        // under one mnemonic. The current result-contract model cannot bind
        // that difference to an ISA base without misclassifying RV32 output.
        _ => return None,
    })
}

/// Supply a result dependency contract for a small reviewed set whose
/// Unified DB operations use loops that the general dataflow parser does not
/// model. The exact ISA profile, typed operand roles, extension guard, and all
/// architectural register references must agree before these facts are used.
fn reviewed_loop_result_contract(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
    destination: &str,
    isa_bases: &[ISABase],
) -> Option<InstructionResultContract> {
    let profile = reviewed_integer_result_profile(&yaml_inst.name)?;
    if !matches!(
        yaml_inst.name.as_str(),
        "rev8" | "orc.b" | "cpop" | "cpopw" | "clmul" | "clmulh" | "clmulr"
    ) || destination != "xd"
        || isa_bases.is_empty()
        || (profile.rv64_only && isa_bases.iter().any(|base| *base != ISABase::RV64))
    {
        return None;
    }

    let expected_sources = profile
        .expected_sources
        .iter()
        .map(|name| (*name).to_string())
        .collect::<std::collections::BTreeSet<_>>();
    if operands.len() != expected_sources.len() + 1 {
        return None;
    }
    let mut found_destination = false;
    let mut found_sources = std::collections::BTreeSet::new();
    for operand in operands {
        match &operand.kind {
            OperandKind::Register(register)
                if register.bank == RegisterBank::Integer && operand.name == destination =>
            {
                if found_destination {
                    return None;
                }
                found_destination = true;
            }
            OperandKind::Register(register)
                if register.bank == RegisterBank::Integer
                    && expected_sources.contains(&operand.name) =>
            {
                if !found_sources.insert(operand.name.clone()) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if !found_destination || found_sources != expected_sources {
        return None;
    }

    let operation = yaml_inst.operation.as_deref()?;
    if !reviewed_loop_operation_uses_only_profile_registers(
        operation,
        &expected_sources,
        destination,
    ) {
        return None;
    }

    let dependencies = std::collections::BTreeSet::from([
        riscv_instruction_schema::InstructionResultDependency::ExplicitOperands,
    ]);
    let legality_extensions = profile
        .legality_extensions
        .iter()
        .map(|extension| (*extension).to_string())
        .collect::<std::collections::BTreeSet<_>>();
    let uniqueness = reviewed_integer_result_uniqueness(
        &yaml_inst.name,
        isa_bases,
        &dependencies,
        &expected_sources,
        &std::collections::BTreeSet::new(),
        0,
        &std::collections::BTreeSet::new(),
        false,
        &legality_extensions,
    );
    if !uniqueness.is_normatively_supported() {
        return None;
    }
    Some(InstructionResultContract {
        dependencies,
        source_operands: expected_sources,
        legality_extensions,
        evidence: Some(InstructionResultContractEvidence::ReviewedInstructionProfile),
        uniqueness,
        ..InstructionResultContract::default()
    })
}

/// Check the supported loop-shaped operations' register read/write directions
/// without pretending to evaluate their arithmetic. These seven reviewed
/// forms have one exact base-extension guard followed by a small local
/// integer-computation language. Unknown identifiers and register banks are
/// rejected so a future operation change cannot silently add implicit state.
fn reviewed_loop_operation_uses_only_profile_registers(
    operation: &str,
    expected_sources: &std::collections::BTreeSet<String>,
    destination: &str,
) -> bool {
    let compact = operation
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect::<String>();
    let guard = "if(implemented?(ExtensionName::B)&&(CSR[misa].B==1'b0)){raise(ExceptionCode::IllegalInstruction,mode(),$encoding);}";
    let Some(body) = compact.strip_prefix(guard) else {
        return false;
    };
    if !reviewed_loop_body_identifiers_are_known(body) {
        return false;
    }

    let mut source_reads = std::collections::BTreeSet::new();
    let mut source_writes = std::collections::BTreeSet::new();
    let mut destination_reads = 0usize;
    let mut destination_writes = 0usize;
    let mut cursor = 0usize;
    while cursor < body.len() {
        let Some(relative) = body[cursor..].find("X[") else {
            break;
        };
        let start = cursor + relative;
        let after = start + 2;
        // `X` is an identifier, not an arbitrary substring (for example, a
        // future local named `someX[...]` must not be mistaken for a GPR ref).
        if start > 0 && is_ascii_identifier_continue(body.as_bytes()[start - 1]) {
            return false;
        }
        let Some(relative_end) = body[after..].find(']') else {
            return false;
        };
        let end = after + relative_end;
        let register = &body[after..end];
        if register.is_empty() || !register.bytes().all(is_ascii_identifier_continue) {
            return false;
        }
        let mut following = end + 1;
        while body
            .as_bytes()
            .get(following)
            .is_some_and(u8::is_ascii_whitespace)
        {
            following += 1;
        }
        // Subregister writes, indexed register banks, and other compound
        // l-values are outside this reviewed contract's supported syntax.
        if body.as_bytes().get(following) == Some(&b'[')
            || body.as_bytes().get(following) == Some(&b'.')
            || body[start.saturating_sub(2)..start].ends_with("++")
            || body[start.saturating_sub(2)..start].ends_with("--")
        {
            return false;
        }
        let suffix = &body[following..];
        let is_write = if suffix.starts_with("==") || suffix.starts_with("!=") {
            false
        } else if suffix.starts_with('=') {
            true
        } else if ["+=", "-=", "*=", "/=", "&=", "|=", "^=", "++", "--"]
            .iter()
            .any(|operator| suffix.starts_with(operator))
        {
            // Do not infer read/write direction for compound or increment
            // operations. The current reviewed forms use simple `=` only.
            return false;
        } else {
            false
        };

        if register == destination {
            if is_write {
                destination_writes += 1;
            } else {
                destination_reads += 1;
            }
        } else if expected_sources.contains(register) {
            if is_write {
                source_writes.insert(register.to_string());
            } else {
                source_reads.insert(register.to_string());
            }
        } else {
            // This rejects all unmodeled GPR operands.
            return false;
        }
        cursor = end + 1;
    }

    destination_reads == 0
        && destination_writes == 1
        && source_reads == *expected_sources
        && source_writes.is_empty()
}

/// The reviewed loop bodies may use only local scalar names, loop/control
/// syntax, integer literals, and `xlen()`. In particular, this rejects
/// additional GPR/FPR/vector/CSR state references that are not represented by
/// an `X[...]` occurrence collected by the directional pass above.
fn reviewed_loop_body_identifiers_are_known(body: &str) -> bool {
    const ALLOWED_IDENTIFIERS: &[&str] = &[
        "XReg", "U32", "for", "if", "xlen", "input", "output", "j", "i", "bitcount", "xs1_val",
        "xs2_val",
    ];

    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if is_ascii_identifier_start(bytes[index]) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_ascii_identifier_continue(bytes[index]) {
                index += 1;
            }
            let identifier = &body[start..index];
            if identifier == "X" {
                // The directional register scanner validates the complete
                // `X[operand]` spelling and its access direction.
                if bytes.get(index) != Some(&b'[') {
                    return false;
                }
            } else if !ALLOWED_IDENTIFIERS.contains(&identifier) {
                return false;
            }
            continue;
        }

        if bytes[index].is_ascii_digit() {
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            // Sail-sized bit literals such as `8'd0` and `1'b1` are data,
            // not identifiers. Accept only this decimal-width form.
            if bytes.get(index) == Some(&b'\'') {
                index += 1;
                if bytes.get(index) != Some(&b'd') && bytes.get(index) != Some(&b'b') {
                    return false;
                }
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                if value_start == index {
                    return false;
                }
            }
            continue;
        }

        // All other accepted characters are punctuation from the reviewed
        // expression, slice, block, and assignment syntax. Reject comments,
        // escapes, and future syntax until it has been deliberately reviewed.
        if !b"(){}[];=<>!+-*/&|^~?:'.,".contains(&bytes[index]) {
            return false;
        }
        index += 1;
    }
    true
}

fn is_ascii_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ascii_identifier_continue(byte: u8) -> bool {
    is_ascii_identifier_start(byte) || byte.is_ascii_digit()
}

/// Return a sourced uniqueness contract only when the bounded operation
/// dependency result exactly matches the hand-reviewed profile. The parser's
/// finite operation subset never supplies the normative claim itself.
fn reviewed_integer_result_uniqueness(
    name: &str,
    isa_bases: &[ISABase],
    dependencies: &std::collections::BTreeSet<
        riscv_instruction_schema::InstructionResultDependency,
    >,
    source_operands: &std::collections::BTreeSet<String>,
    memory_read_widths_bits: &std::collections::BTreeSet<u16>,
    memory_read_count: u16,
    memory_read_address_operands: &std::collections::BTreeSet<String>,
    reads_destination: bool,
    legality_extensions: &std::collections::BTreeSet<String>,
) -> InstructionResultUniqueness {
    use riscv_instruction_schema::InstructionResultDependency as Dependency;

    let is_mop = name
        .strip_prefix("mop.r.")
        .and_then(|suffix| suffix.parse::<u8>().ok())
        .is_some_and(|index| index <= 31)
        || name
            .strip_prefix("mop.rr.")
            .and_then(|suffix| suffix.parse::<u8>().ok())
            .is_some_and(|index| index <= 7);
    if is_mop {
        // Zimop explicitly permits later extensions to redefine these
        // encodings. This is a sourced normative variability class, not a
        // conclusion inferred from Unified DB operation or description text.
        return InstructionResultUniqueness {
            classification: InstructionResultUniquenessClass::ArchitecturallyVariable,
            requirements: Default::default(),
            provenance: Some(InstructionResultNormativeProvenance {
                specification: "RISC-V Unprivileged ISA".to_string(),
                version: "20240411; Zimop 1.0".to_string(),
                section: "Zimop: May-Be-Operations, MOP.R and MOP.RR".to_string(),
                repository: Some("https://github.com/riscv/riscv-isa-manual".to_string()),
                revision: None,
            }),
        };
    }
    let Some(profile) = reviewed_integer_result_profile(name) else {
        return InstructionResultUniqueness::default();
    };
    if isa_bases.is_empty()
        || (profile.rv64_only && isa_bases.iter().any(|base| *base != ISABase::RV64))
    {
        return InstructionResultUniqueness::default();
    }

    let expected_sources = profile
        .expected_sources
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let actual_sources = source_operands
        .iter()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    let expected_legality_extensions = profile
        .legality_extensions
        .iter()
        .map(|extension| extension.to_ascii_uppercase())
        .collect::<std::collections::BTreeSet<_>>();
    let actual_legality_extensions = legality_extensions
        .iter()
        .map(|extension| extension.to_ascii_uppercase())
        .collect::<std::collections::BTreeSet<_>>();
    let expected_address_operands: std::collections::BTreeSet<&str> =
        if profile.expected_memory_read_width_bits.is_some() {
            ["imm", "xs1"].into_iter().collect()
        } else {
            std::collections::BTreeSet::new()
        };
    let actual_address_operands = memory_read_address_operands
        .iter()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    let memory_contract_matches = match profile.expected_memory_read_width_bits {
        Some(expected_width) => {
            memory_read_count == 1
                && memory_read_widths_bits.len() == 1
                && memory_read_widths_bits.contains(&expected_width)
                && actual_address_operands == expected_address_operands
                && dependencies.contains(&Dependency::MemoryContents)
        }
        None => {
            memory_read_count == 0
                && memory_read_widths_bits.is_empty()
                && memory_read_address_operands.is_empty()
                && !dependencies.contains(&Dependency::MemoryContents)
        }
    };
    let dependencies_match = dependencies.contains(&Dependency::ExplicitOperands)
        && dependencies.iter().all(|dependency| {
            matches!(
                dependency,
                Dependency::ExplicitOperands
                    | Dependency::ExecutionConfiguration
                    | Dependency::MemoryContents
            )
        });
    if !dependencies_match
        || actual_sources != expected_sources
        || !memory_contract_matches
        || reads_destination != profile.reads_destination
        || actual_legality_extensions != expected_legality_extensions
    {
        return InstructionResultUniqueness::default();
    }

    let mut requirements = std::collections::BTreeSet::from([
        InstructionResultRequirement::SameXlen,
        InstructionResultRequirement::SameExplicitOperandValues,
    ]);
    if profile.expected_memory_read_width_bits.is_some() {
        requirements.insert(InstructionResultRequirement::SameMemoryBytes);
        requirements.insert(InstructionResultRequirement::NaturallyAlignedMemoryAccess);
        requirements.insert(InstructionResultRequirement::StableSharedMemoryObservation);
    }
    if profile.same_isa_extensions {
        requirements.insert(InstructionResultRequirement::SameIsaExtensions);
    }
    InstructionResultUniqueness {
        classification: InstructionResultUniquenessClass::ConditionallyUnique,
        requirements,
        provenance: Some(InstructionResultNormativeProvenance {
            specification: "RISC-V Unprivileged ISA".to_string(),
            version: profile.version.to_string(),
            section: profile.section.to_string(),
            repository: Some("https://github.com/riscv/riscv-isa-manual".to_string()),
            revision: None,
        }),
    }
}

/// Short Unified DB instruction descriptions can explicitly say that another
/// result is permitted even when the executable operation gives one default
/// value (for example, an encoding reserved for future extension redefinition).
/// Such prose raises a screening warning so a catalog reviewer sees a likely
/// variability case. This is deliberately a small list of explicit terms, not
/// a normative parser and not a source of architectural classification.
fn description_permits_alternate_result(
    description: &riscv_instruction_schema::Description,
) -> bool {
    let text = match description {
        riscv_instruction_schema::Description::String(text) => text.clone(),
        riscv_instruction_schema::Description::Structured(items) => items
            .iter()
            .map(|item| item.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    }
    .to_ascii_lowercase();
    [
        "unspecified",
        "unpredictable",
        "agnostic",
        "undefined",
        "implementation-defined",
        "implementation defined",
        "unless redefined",
        "redefined by another extension",
        "allows future extensions to define it",
        "may choose a custom value",
        "may choose any value",
    ]
    .iter()
    .any(|marker| text.contains(marker))
}

fn integer_xd_destination(operands: &[Operand]) -> Option<&Operand> {
    operands.iter().find(|operand| {
        operand.name == "xd"
            && matches!(
                resolved_operand_kind(operand),
                OperandKind::Register(RegisterSpec {
                    bank: RegisterBank::Integer
                })
            )
    })
}

fn infer_concurrency_semantics(
    yaml_inst: &YamlInstruction,
) -> Option<InstructionConcurrencySemantics> {
    let name = yaml_inst.name.as_str();
    let (base_name, fixed_ordering) = split_atomic_ordering(name);
    let width = access_width_from_suffix(base_name);
    let address = || Some("xs1".to_string());
    let operand = |name: &str| Some(name.to_string());

    let atomic = match atomic_operation(base_name) {
        Some(AtomicOperationKind::CompareAndSwap) => {
            let mut register_spans = scalar_register_spans(&["xs1", "xd", "xs2"]);
            let mut result_semantics = sign_extended_result_semantics();
            if base_name == "amocas.d" {
                register_spans
                    .entry(ISABase::RV32)
                    .or_default()
                    .insert("xd".to_string(), 2);
                register_spans
                    .entry(ISABase::RV32)
                    .or_default()
                    .insert("xs2".to_string(), 2);
                result_semantics.insert(ISABase::RV32, AtomicResultSemantics::RegisterPair);
                result_semantics.insert(ISABase::RV64, AtomicResultSemantics::RawAccessWidth);
            } else if base_name == "amocas.q" {
                register_spans = BTreeMap::from([(
                    ISABase::RV64,
                    BTreeMap::from([
                        ("xs1".to_string(), 1),
                        ("xd".to_string(), 2),
                        ("xs2".to_string(), 2),
                    ]),
                )]);
                result_semantics =
                    BTreeMap::from([(ISABase::RV64, AtomicResultSemantics::RegisterPair)]);
            }
            Some(InstructionConcurrencySemantics {
                class: MemoryConcurrencyClass::CompareAndSwap,
                atomic_operation: Some(AtomicOperationKind::CompareAndSwap),
                access_width_bytes: width,
                fixed_ordering: Some(fixed_ordering.unwrap_or(MemoryOrdering::Relaxed)),
                aq_operand: None,
                rl_operand: None,
                address_operand: address(),
                data_operand: operand("xs2"),
                compare_operand: operand("xd"),
                replacement_operand: operand("xs2"),
                result_operand: operand("xd"),
                status_operand: None,
                register_spans,
                result_semantics,
                release_on_success_only: true,
            })
        }
        Some(operation @ AtomicOperationKind::LoadReserved) => {
            Some(InstructionConcurrencySemantics {
                class: MemoryConcurrencyClass::LoadReserved,
                atomic_operation: Some(operation),
                access_width_bytes: width,
                fixed_ordering: Some(fixed_ordering.unwrap_or(MemoryOrdering::Relaxed)),
                aq_operand: None,
                rl_operand: None,
                address_operand: address(),
                data_operand: None,
                compare_operand: None,
                replacement_operand: None,
                result_operand: operand("xd"),
                status_operand: None,
                register_spans: scalar_register_spans(&["xs1", "xd"]),
                result_semantics: sign_extended_result_semantics(),
                release_on_success_only: false,
            })
        }
        Some(operation @ AtomicOperationKind::StoreConditional) => {
            Some(InstructionConcurrencySemantics {
                class: MemoryConcurrencyClass::StoreConditional,
                atomic_operation: Some(operation),
                access_width_bytes: width,
                fixed_ordering: Some(fixed_ordering.unwrap_or(MemoryOrdering::Relaxed)),
                aq_operand: None,
                rl_operand: None,
                address_operand: address(),
                data_operand: operand("xs2"),
                compare_operand: None,
                replacement_operand: None,
                result_operand: None,
                status_operand: operand("xd"),
                register_spans: scalar_register_spans(&["xs1", "xs2", "xd"]),
                result_semantics: BTreeMap::from([
                    (ISABase::RV32, AtomicResultSemantics::StoreConditionalStatus),
                    (ISABase::RV64, AtomicResultSemantics::StoreConditionalStatus),
                ]),
                release_on_success_only: true,
            })
        }
        Some(operation) => Some(InstructionConcurrencySemantics {
            class: MemoryConcurrencyClass::AtomicRmw,
            atomic_operation: Some(operation),
            access_width_bytes: width,
            fixed_ordering: Some(fixed_ordering.unwrap_or(MemoryOrdering::Relaxed)),
            aq_operand: None,
            rl_operand: None,
            address_operand: address(),
            data_operand: operand("xs2"),
            compare_operand: None,
            replacement_operand: None,
            result_operand: operand("xd"),
            status_operand: None,
            register_spans: scalar_register_spans(&["xs1", "xs2", "xd"]),
            result_semantics: sign_extended_result_semantics(),
            release_on_success_only: false,
        }),
        None => None,
    };
    if atomic.is_some() {
        return atomic;
    }

    if matches!(base_name, "lb" | "lh" | "lw" | "ld") && fixed_ordering.is_some() {
        return Some(InstructionConcurrencySemantics {
            class: MemoryConcurrencyClass::AcquireLoad,
            atomic_operation: None,
            access_width_bytes: width,
            fixed_ordering,
            aq_operand: None,
            rl_operand: None,
            address_operand: address(),
            data_operand: None,
            compare_operand: None,
            replacement_operand: None,
            result_operand: operand("xd"),
            status_operand: None,
            register_spans: scalar_register_spans(&["xs1", "xd"]),
            result_semantics: sign_extended_result_semantics(),
            release_on_success_only: false,
        });
    }
    if matches!(base_name, "sb" | "sh" | "sw" | "sd") && fixed_ordering.is_some() {
        return Some(InstructionConcurrencySemantics {
            class: MemoryConcurrencyClass::ReleaseStore,
            atomic_operation: None,
            access_width_bytes: width,
            fixed_ordering,
            aq_operand: None,
            rl_operand: None,
            address_operand: address(),
            data_operand: operand("xs2"),
            compare_operand: None,
            replacement_operand: None,
            result_operand: None,
            status_operand: None,
            register_spans: scalar_register_spans(&["xs1", "xs2"]),
            result_semantics: BTreeMap::new(),
            release_on_success_only: false,
        });
    }

    if matches!(name, "ssamoswap.w" | "ssamoswap.d") {
        return Some(InstructionConcurrencySemantics {
            class: MemoryConcurrencyClass::ShadowStackAtomic,
            atomic_operation: Some(AtomicOperationKind::Swap),
            access_width_bytes: access_width_from_suffix(name),
            fixed_ordering: None,
            aq_operand: operand("aq"),
            rl_operand: operand("rl"),
            address_operand: address(),
            data_operand: operand("xs2"),
            compare_operand: None,
            replacement_operand: None,
            result_operand: operand("xd"),
            status_operand: None,
            register_spans: scalar_register_spans(&["xs1", "xs2", "xd"]),
            result_semantics: sign_extended_result_semantics(),
            release_on_success_only: false,
        });
    }

    let class = match name {
        "wrs.nto" | "wrs.sto" => MemoryConcurrencyClass::ReservationWait,
        "fence" | "fence.tso" => MemoryConcurrencyClass::MemoryFence,
        "fence.i" => MemoryConcurrencyClass::InstructionFetchFence,
        "sfence.vma" | "hfence.vvma" | "hfence.gvma" | "sinval.vma" | "hinval.vvma"
        | "hinval.gvma" | "sfence.w.inval" | "sfence.inval.ir" => {
            MemoryConcurrencyClass::TranslationFence
        }
        "cbo.clean" | "cbo.flush" | "cbo.inval" | "cbo.zero" => {
            MemoryConcurrencyClass::CacheBlockOperation
        }
        "prefetch.i" | "prefetch.r" | "prefetch.w" => MemoryConcurrencyClass::PrefetchHint,
        "ntl.p1" | "ntl.pall" | "ntl.s1" | "ntl.all" | "c.ntl.p1" | "c.ntl.pall" | "c.ntl.s1"
        | "c.ntl.all" => MemoryConcurrencyClass::NonTemporalHint,
        "sspopchk" | "sspopchk.x1" | "sspopchk.x5" | "c.sspopchk" => {
            MemoryConcurrencyClass::ShadowStackLoad
        }
        "sspush" | "sspush.x1" | "sspush.x5" | "c.sspush" => {
            MemoryConcurrencyClass::ShadowStackStore
        }
        "cm.pop" | "cm.popret" | "cm.popretz" => MemoryConcurrencyClass::StackFrameLoad,
        "cm.push" => MemoryConcurrencyClass::StackFrameStore,
        "cm.jt" | "cm.jalt" => MemoryConcurrencyClass::TableJumpRead,
        "wfi" => MemoryConcurrencyClass::ProcessorWait,
        "pause" => MemoryConcurrencyClass::SpinLoopHint,
        _ => return None,
    };
    Some(InstructionConcurrencySemantics {
        class,
        atomic_operation: None,
        access_width_bytes: None,
        fixed_ordering: None,
        aq_operand: None,
        rl_operand: None,
        address_operand: matches!(
            class,
            MemoryConcurrencyClass::CacheBlockOperation | MemoryConcurrencyClass::PrefetchHint
        )
        .then(|| "xs1".to_string()),
        data_operand: None,
        compare_operand: None,
        replacement_operand: None,
        result_operand: None,
        status_operand: None,
        register_spans: BTreeMap::new(),
        result_semantics: BTreeMap::new(),
        release_on_success_only: false,
    })
}

fn split_atomic_ordering(name: &str) -> (&str, Option<MemoryOrdering>) {
    for (suffix, ordering) in [
        (".aqrl", MemoryOrdering::AcquireRelease),
        (".aq", MemoryOrdering::Acquire),
        (".rl", MemoryOrdering::Release),
    ] {
        if let Some(base) = name.strip_suffix(suffix) {
            return (base, Some(ordering));
        }
    }
    (name, None)
}

fn access_width_from_suffix(name: &str) -> Option<u16> {
    match name.rsplit('.').next()? {
        "b" => Some(1),
        "h" => Some(2),
        "w" => Some(4),
        "d" => Some(8),
        "q" => Some(16),
        _ => None,
    }
}

fn atomic_operation(name: &str) -> Option<AtomicOperationKind> {
    let operation = name.split('.').next()?;
    Some(match operation {
        "amoswap" => AtomicOperationKind::Swap,
        "amoadd" => AtomicOperationKind::Add,
        "amoxor" => AtomicOperationKind::Xor,
        "amoand" => AtomicOperationKind::And,
        "amoor" => AtomicOperationKind::Or,
        "amomin" => AtomicOperationKind::SignedMin,
        "amomax" => AtomicOperationKind::SignedMax,
        "amominu" => AtomicOperationKind::UnsignedMin,
        "amomaxu" => AtomicOperationKind::UnsignedMax,
        "amocas" => AtomicOperationKind::CompareAndSwap,
        "lr" => AtomicOperationKind::LoadReserved,
        "sc" => AtomicOperationKind::StoreConditional,
        _ => return None,
    })
}

fn scalar_register_spans(operands: &[&str]) -> BTreeMap<ISABase, BTreeMap<String, u8>> {
    [ISABase::RV32, ISABase::RV64]
        .into_iter()
        .map(|base| {
            (
                base,
                operands
                    .iter()
                    .map(|operand| ((*operand).to_string(), 1))
                    .collect(),
            )
        })
        .collect()
}

fn sign_extended_result_semantics() -> BTreeMap<ISABase, AtomicResultSemantics> {
    BTreeMap::from([
        (ISABase::RV32, AtomicResultSemantics::SignExtendAccessWidth),
        (ISABase::RV64, AtomicResultSemantics::SignExtendAccessWidth),
    ])
}

fn infer_csr_semantics(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
) -> Option<InstructionCsrSemantics> {
    let address_operand = operands
        .iter()
        .find(|operand| is_csr_operand(operand))
        .map(|operand| operand.name.clone())?;

    let operation = yaml_inst.operation.as_deref().unwrap_or_default();
    let reads = csr_read_regex().is_match(operation);
    let writes = csr_write_regex().is_match(operation);
    let source_register_operand =
        writes.then(|| first_source_integer_register_operand_name(operands));

    Some(InstructionCsrSemantics {
        address_operand,
        reads,
        writes,
        source_register_operand: source_register_operand.flatten(),
    })
}

fn infer_control_flow_semantics(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
) -> Option<InstructionControlFlowSemantics> {
    if let Some(semantics) = explicit_control_flow_semantics(&yaml_inst.name) {
        return Some(semantics);
    }

    let operation = yaml_inst.operation.as_deref()?;
    let jump_expr = capture_jump_expression(operation)?;
    let (target_register_operand, target_fixed_register) =
        resolve_jump_target(operation, &jump_expr, operands);

    Some(InstructionControlFlowSemantics {
        jumps: true,
        branches: jump_expr.contains("$pc") && contains_if_guard(operation),
        target_immediate_operand: None,
        target_register_operand,
        target_fixed_register,
        link_register_operand: None,
        link_fixed_register: None,
    })
}

fn explicit_control_flow_semantics(name: &str) -> Option<InstructionControlFlowSemantics> {
    let (
        branches,
        target_immediate_operand,
        target_register_operand,
        link_register_operand,
        link_fixed_register,
    ) = match name {
        "beq" | "bne" | "blt" | "bge" | "bltu" | "bgeu" | "c.beqz" | "c.bnez" => {
            (true, Some("imm"), None, None, None)
        }
        "jal" => (false, Some("imm"), None, Some("xd"), None),
        "c.j" => (false, Some("imm"), None, None, Some("x0")),
        "c.jal" => (false, Some("imm"), None, None, Some("x1")),
        "jalr" => (false, None, Some("xs1"), Some("xd"), None),
        "c.jr" => (false, None, Some("xs1"), None, Some("x0")),
        "c.jalr" => (false, None, Some("xs1"), None, Some("x1")),
        _ => return None,
    };

    Some(InstructionControlFlowSemantics {
        jumps: true,
        branches,
        target_immediate_operand: target_immediate_operand.map(str::to_string),
        target_register_operand: target_register_operand.map(str::to_string),
        target_fixed_register: None,
        link_register_operand: link_register_operand.map(str::to_string),
        link_fixed_register: link_fixed_register.map(str::to_string),
    })
}

fn is_csr_operand(operand: &Operand) -> bool {
    operand.name.eq_ignore_ascii_case("csr")
        || matches!(resolved_operand_kind(operand), OperandKind::Csr(_))
}

fn is_floating_point_register_operand(operand: &Operand) -> bool {
    matches!(
        resolved_operand_kind(operand),
        OperandKind::Register(RegisterSpec {
            bank: RegisterBank::FloatingPoint
        })
    )
}

fn is_vector_register_operand(operand: &Operand) -> bool {
    matches!(
        resolved_operand_kind(operand),
        OperandKind::Register(RegisterSpec {
            bank: RegisterBank::Vector
        })
    )
}

fn first_source_integer_register_operand_name(operands: &[Operand]) -> Option<String> {
    operands
        .iter()
        .find(|operand| {
            operand.name != "csr"
                && matches!(
                    resolved_operand_kind(operand),
                    OperandKind::Register(RegisterSpec {
                        bank: RegisterBank::Integer
                    })
                )
                && looks_like_source_operand_name(&operand.name)
        })
        .map(|operand| operand.name.clone())
}

fn looks_like_source_operand_name(name: &str) -> bool {
    name.starts_with("rs")
        || name.starts_with("xs")
        || name.starts_with("r1")
        || name.starts_with("r2")
}

fn resolved_operand_kind(operand: &Operand) -> OperandKind {
    match operand.kind {
        OperandKind::Unknown => infer_operand_kind(&operand.name),
        _ => operand.kind.clone(),
    }
}

fn capture_jump_expression(operation: &str) -> Option<String> {
    jump_regex()
        .captures(operation)
        .and_then(|captures| captures.name("expr"))
        .map(|expr| expr.as_str().trim().to_string())
}

fn resolve_jump_target(
    operation: &str,
    jump_expr: &str,
    operands: &[Operand],
) -> (Option<String>, Option<String>) {
    if jump_expr.contains("$pc") {
        return (None, None);
    }

    if let Some(target) = resolve_register_reference(jump_expr, operands) {
        return target;
    }

    let identifier = jump_expr.trim();
    if !identifier_regex().is_match(identifier) {
        return (None, None);
    }

    let assignment_regex = Regex::new(&format!(
        r"(?m)^\s*(?:[A-Za-z0-9_<>'\[\]]+\s+)?{}\s*=\s*(?P<expr>[^;]+);",
        regex::escape(identifier)
    ))
    .expect("assignment lookup regex should compile");

    assignment_regex
        .captures(operation)
        .and_then(|captures| captures.name("expr"))
        .map(|expr| resolve_jump_target(operation, expr.as_str().trim(), operands))
        .unwrap_or((None, None))
}

fn resolve_register_reference(
    expression: &str,
    operands: &[Operand],
) -> Option<(Option<String>, Option<String>)> {
    let captures = x_register_reference_regex().captures(expression)?;
    let register_ref = captures.name("reg")?.as_str();

    if operands.iter().any(|operand| operand.name == register_ref) {
        return Some((Some(register_ref.to_string()), None));
    }

    if register_ref.chars().all(|ch| ch.is_ascii_digit()) {
        return Some((None, Some(format!("x{}", register_ref))));
    }

    register_ref
        .strip_prefix('x')
        .filter(|suffix| suffix.chars().all(|ch| ch.is_ascii_digit()))
        .map(|suffix| (None, Some(format!("x{}", suffix))))
}

fn csr_read_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"\bcsr_[A-Za-z0-9_]*read\s*\(").unwrap())
}

fn csr_write_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"\bcsr_[A-Za-z0-9_]*write\s*\(").unwrap())
}

fn jump_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"(?s)\bjump\s*\((?P<expr>[^;]*?)\);").unwrap())
}

fn x_register_reference_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"X\[(?P<reg>[A-Za-z0-9_]+)\]").unwrap())
}

fn identifier_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").unwrap())
}

fn contains_if_guard(operation: &str) -> bool {
    operation.contains("if (") || operation.contains("if(")
}

