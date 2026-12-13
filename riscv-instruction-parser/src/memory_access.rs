//! Derivation of typed memory footprints and concurrency semantics.
//!
//! The pass recognizes scalar, atomic, vector, cache-block, prefetch and
//! instruction-fetch behavior. It records base/offset operands, fixed or
//! variable access extent, ordering and atomic result semantics for downstream
//! sequence planning. Absence of an annotation means “not modeled as a memory
//! access”; it must not be treated as a zero-byte access.

use regex::Regex;
use riscv_instruction_schema::{
    AssemblySyntax, AtomicResultSemantics, ISABase, Instruction, InstructionConcurrencySemantics,
    InstructionResultContractEvidence, InstructionResultDependency, MemoryAccessKind,
    MemoryAddressInfo, MemoryConcurrencyClass,
};
use std::collections::{BTreeMap, BTreeSet};

fn strip_atomic_ordering_suffix(name: &str) -> &str {
    for suffix in [".aqrl", ".aq", ".rl"] {
        if let Some(base) = name.strip_suffix(suffix) {
            return base;
        }
    }
    name
}

fn atomic_access_bytes(name: &str) -> Option<u16> {
    let base = strip_atomic_ordering_suffix(name);
    if !(base.starts_with("amo")
        || base.starts_with("lr.")
        || base.starts_with("sc.")
        || base.starts_with("ssamoswap."))
    {
        return None;
    }
    match base.rsplit_once('.')?.1 {
        "b" => Some(1),
        "h" => Some(2),
        "w" => Some(4),
        "d" => Some(8),
        "q" => Some(16),
        _ => None,
    }
}

fn fixed_scalar_access_bytes(name: &str) -> Option<u16> {
    if let Some(bytes) = atomic_access_bytes(name) {
        return Some(bytes);
    }

    let base = strip_atomic_ordering_suffix(name);
    match base {
        "lxd" | "lxsd" | "lxsuwd" => Some(8),
        "lxw" | "lxwu" | "lxsw" | "lxswu" | "lxsuww" | "lxsuwwu" => Some(4),
        "lxh" | "lxhu" | "lxsh" | "lxshu" | "lxsuwh" | "lxsuwhu" => Some(2),
        "lxsb" | "lxsbu" | "lxsuwb" | "lxsuwbu" => Some(1),
        "lb" | "lbu" | "sb" | "c.lbu" | "c.sb" | "hlv.b" | "hlv.bu" | "hsv.b" => Some(1),
        "lh" | "lhu" | "sh" | "flh" | "fsh" | "c.lh" | "c.lhu" | "c.sh" | "hlv.h" | "hlv.hu"
        | "hlvx.hu" | "hsv.h" => Some(2),
        "lw" | "lwu" | "sw" | "flw" | "fsw" | "c.lw" | "c.lwsp" | "c.sw" | "c.swsp" | "c.flw"
        | "c.flwsp" | "c.fsw" | "c.fswsp" | "hlv.w" | "hlv.wu" | "hlvx.wu" | "hsv.w" => Some(4),
        "ld" | "sd" | "fld" | "fsd" | "c.ld" | "c.ldsp" | "c.sd" | "c.sdsp" | "c.fld"
        | "c.fldsp" | "c.fsd" | "c.fsdsp" | "hlv.d" | "hsv.d" => Some(8),
        "flq" | "fsq" => Some(16),
        _ => None,
    }
}

/// Return the indexed-address metadata for the Zilx load family:
/// `(access_bytes, index_scale_log2, zero_extend_index_from_rv32)`.
fn indexed_access_profile(name: &str) -> Option<(u16, u8, bool)> {
    let bytes = fixed_scalar_access_bytes(name)?;
    let (scale, zero_extend_32) = match name {
        "lxsd" | "lxsuwd" => (3, name == "lxsuwd"),
        "lxsh" | "lxshu" | "lxsuwh" | "lxsuwhu" => (1, name.starts_with("lxsu")),
        "lxsw" | "lxswu" | "lxsuww" | "lxsuwwu" => (2, name.starts_with("lxsu")),
        "lxsuwb" | "lxsuwbu" => (0, true),
        "lxd" | "lxh" | "lxhu" | "lxsb" | "lxsbu" | "lxw" | "lxwu" => (0, false),
        _ => return None,
    };
    Some((bytes, scale, zero_extend_32))
}

fn memory_access_kind(name: &str) -> MemoryAccessKind {
    if name.starts_with('v') {
        MemoryAccessKind::Vector
    } else if name.starts_with("cbo.") {
        MemoryAccessKind::CacheBlock
    } else if name.starts_with("prefetch.") {
        MemoryAccessKind::Prefetch
    } else if let Some(bytes) = fixed_scalar_access_bytes(name) {
        MemoryAccessKind::Fixed { bytes }
    } else {
        panic!("memory instruction `{name}` has no classified architectural footprint")
    }
}

/// Consume an instruction vector, annotate it and return the memory-record count.
pub fn with_memory_access_info(mut instructions: Vec<Instruction>) -> (Vec<Instruction>, usize) {
    let count = annotate_memory_access_info(&mut instructions);
    (instructions, count)
}

/// Annotate memory semantics in place and return the number of annotated rows.
pub fn annotate_memory_access_info(instructions: &mut [Instruction]) -> usize {
    let addr_re = Regex::new(
        r"(?x)
        (?P<offset>\{[^}]+\})?
        \s*
        \(
        \s*
        (?P<base>sp|\{[^}]+\})
        \s*
        \)
        ",
    )
    .expect("memory access regex should compile");
    let indexed_addr_re = Regex::new(
        r"(?x)
        \(\s*
        (?P<base>sp|\{[^}]+\}|[A-Za-z_][A-Za-z0-9_]*)
        \s*\)\s*,\s*
        (?P<index>\{[^}]+\}|[A-Za-z_][A-Za-z0-9_]*)
        ",
    )
    .expect("indexed memory access regex should compile");

    let mut mem_instruction_count = 0;

    for inst in instructions {
        let syntax_str = match &inst.assembly_syntax {
            AssemblySyntax::Format(s) => s.as_str(),
            AssemblySyntax::RustCode(s) => s.as_str(),
        };

        let mut mem_info: Option<MemoryAddressInfo> = None;

        // Parenthesized assembly syntax is also used by indirect control flow
        // (`jalr rd, imm(rs1)`). Never reinterpret a known control-flow target
        // as a data-memory base register. Likewise, LPAD and the compressed SP
        // arithmetic forms compute values but do not access memory.
        let is_non_memory_address_expression = inst.semantics.control_flow.is_some()
            || matches!(inst.name.as_str(), "lpad" | "c.addi4spn" | "c.addi16sp");

        if !is_non_memory_address_expression
            && let Some((bytes, index_scale_log2, index_zero_extend_32)) =
                indexed_access_profile(&inst.name)
            && let Some(caps) = indexed_addr_re.captures(syntax_str)
        {
            let clean_placeholder = |raw: &str| {
                let mut name = raw.trim().trim_matches('{').trim_matches('}').to_string();
                if name.ends_with("_enc") {
                    name.truncate(name.len() - 4);
                }
                name
            };
            let base = caps
                .name("base")
                .map(|value| clean_placeholder(value.as_str()));
            let index = caps
                .name("index")
                .map(|value| clean_placeholder(value.as_str()));
            let (base_register_operand, base_register_fixed) = match base.as_deref() {
                Some("sp") => (None, Some("sp".to_string())),
                Some(name) => (Some(name.to_string()), None),
                None => (None, None),
            };
            if base_register_operand.is_some() || base_register_fixed.is_some() {
                mem_info = Some(MemoryAddressInfo {
                    base_register_operand,
                    base_register_fixed,
                    offset_operand: None,
                    index_register_operand: index,
                    index_scale_log2,
                    index_zero_extend_32,
                    access: MemoryAccessKind::Fixed { bytes },
                });
            }
        } else if !is_non_memory_address_expression && let Some(caps) = addr_re.captures(syntax_str)
        {
            let mut base_register_operand = None;
            let mut base_register_fixed = None;

            if let Some(base_match) = caps.name("base") {
                let base_str = base_match.as_str();
                if base_str == "sp" {
                    base_register_fixed = Some("sp".to_string());
                } else if base_str.starts_with('{') && base_str.ends_with('}') {
                    let mut name = base_str[1..base_str.len() - 1].to_string();
                    if name.ends_with("_enc") {
                        name.truncate(name.len() - 4);
                    }
                    base_register_operand = Some(name);
                }
            }

            if base_register_operand.is_some() || base_register_fixed.is_some() {
                let offset_operand = caps.name("offset").map(|m| m.as_str()).map(|s| {
                    let mut name = s[1..s.len() - 1].to_string();
                    if name.ends_with("_enc") {
                        name.truncate(name.len() - 4);
                    }
                    name
                });

                mem_info = Some(MemoryAddressInfo {
                    base_register_operand,
                    base_register_fixed,
                    offset_operand,
                    index_register_operand: None,
                    index_scale_log2: 0,
                    index_zero_extend_32: false,
                    access: memory_access_kind(&inst.name),
                });
            }
        }

        if matches!(inst.name.as_str(), "c.lh" | "c.lhu" | "c.sh")
            && let Some(info) = mem_info.as_mut()
        {
            info.offset_operand = Some("uimm".to_string());
        }

        if let Some(info) = mem_info.as_ref()
            && inst.semantics.concurrency.is_none()
        {
            inst.semantics.concurrency = Some(plain_memory_concurrency_semantics(inst, info));
        }

        if mem_info.is_some() {
            mem_instruction_count += 1;
        }
        inst.memory_access = mem_info;
        annotate_memory_result_contract(inst);
    }

    mem_instruction_count
}

/// Cross-check operation-derived result dependencies against the typed memory
/// footprint and concurrency class. This pass must not invent a result
/// contract for an operation body that the dataflow analyzer could not prove,
/// and must not replace an exact operation contract with a mnemonic-level
/// approximation.
fn annotate_memory_result_contract(instruction: &mut Instruction) {
    let Some(concurrency) = instruction.semantics.concurrency.as_ref() else {
        return;
    };
    let destination = match concurrency.class {
        MemoryConcurrencyClass::PlainLoad
        | MemoryConcurrencyClass::AcquireLoad
        | MemoryConcurrencyClass::LoadReserved
        | MemoryConcurrencyClass::AtomicRmw
        | MemoryConcurrencyClass::CompareAndSwap
        | MemoryConcurrencyClass::ShadowStackAtomic => concurrency.result_operand.as_deref(),
        MemoryConcurrencyClass::StoreConditional => concurrency.status_operand.as_deref(),
        _ => None,
    };
    let Some(destination) = destination else {
        return;
    };
    let Some(contract) = instruction.semantics.result_contracts.get_mut(destination) else {
        // Missing operation-derived output analysis fails closed.
        return;
    };
    if contract.evidence != Some(InstructionResultContractEvidence::UnifiedDbOperation) {
        return;
    }

    match concurrency.class {
        MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::AcquireLoad => {
            let Some(memory) = instruction.memory_access.as_ref() else {
                contract.evidence = None;
                return;
            };
            let MemoryAccessKind::Fixed { bytes } = memory.access else {
                contract.evidence = None;
                return;
            };
            let Some(width_bits) = bytes.checked_mul(8) else {
                contract.evidence = None;
                return;
            };
            let mut address_operands = BTreeSet::new();
            address_operands.extend(memory.base_register_operand.iter().cloned());
            address_operands.extend(memory.offset_operand.iter().cloned());
            address_operands.extend(memory.index_register_operand.iter().cloned());
            if !contract
                .dependencies
                .contains(&InstructionResultDependency::MemoryContents)
                || !address_operands.is_subset(&contract.source_operands)
                || contract.memory_read_widths_bits != BTreeSet::from([width_bits])
            {
                // The operation and typed memory views disagree about the
                // result's source. Keep the record diagnostic-only.
                contract.evidence = None;
            }
        }
        MemoryConcurrencyClass::LoadReserved => {
            contract
                .dependencies
                .insert(InstructionResultDependency::MemoryContents);
            if concurrency.class == MemoryConcurrencyClass::LoadReserved {
                contract
                    .dependencies
                    .insert(InstructionResultDependency::ConcurrentState);
            }
        }
        MemoryConcurrencyClass::AtomicRmw
        | MemoryConcurrencyClass::CompareAndSwap
        | MemoryConcurrencyClass::ShadowStackAtomic => {
            contract
                .dependencies
                .insert(InstructionResultDependency::MemoryContents);
            contract
                .dependencies
                .insert(InstructionResultDependency::ConcurrentState);
        }
        MemoryConcurrencyClass::StoreConditional => {
            contract
                .dependencies
                .insert(InstructionResultDependency::ConcurrentState);
        }
        _ => {}
    }
}

fn plain_memory_concurrency_semantics(
    instruction: &Instruction,
    memory: &MemoryAddressInfo,
) -> InstructionConcurrencySemantics {
    let (class, data_operand, result_operand) = if is_plain_load_name(&instruction.name) {
        (
            MemoryConcurrencyClass::PlainLoad,
            None,
            first_present_operand(instruction, &["xd", "fd", "vd"]),
        )
    } else if is_plain_store_name(&instruction.name) {
        (
            MemoryConcurrencyClass::PlainStore,
            first_present_operand(instruction, &["xs2", "fs2", "vs3"]),
            None,
        )
    } else {
        panic!(
            "memory instruction `{}` has no load/store concurrency classification",
            instruction.name
        );
    };

    let mut register_spans = BTreeMap::new();
    let mut result_semantics = BTreeMap::new();
    if instruction.isa_bases.contains(&ISABase::RV32)
        && matches!(
            instruction.name.as_str(),
            "ld" | "sd" | "c.ld" | "c.sd" | "c.ldsp" | "c.sdsp"
        )
    {
        let pair_operand = result_operand.as_ref().or(data_operand.as_ref());
        if let Some(pair_operand) = pair_operand {
            register_spans.insert(ISABase::RV32, BTreeMap::from([(pair_operand.clone(), 2)]));
        }
        if result_operand.is_some() {
            result_semantics.insert(ISABase::RV32, AtomicResultSemantics::RegisterPair);
        }
    }

    InstructionConcurrencySemantics {
        class,
        atomic_operation: None,
        access_width_bytes: match memory.access {
            MemoryAccessKind::Fixed { bytes } => Some(bytes),
            MemoryAccessKind::Vector
            | MemoryAccessKind::CacheBlock
            | MemoryAccessKind::Prefetch => None,
        },
        fixed_ordering: None,
        aq_operand: None,
        rl_operand: None,
        address_operand: memory.base_register_operand.clone(),
        data_operand,
        compare_operand: None,
        replacement_operand: None,
        result_operand,
        status_operand: None,
        register_spans,
        result_semantics,
        release_on_success_only: false,
    }
}

fn is_plain_load_name(name: &str) -> bool {
    name.starts_with("lx")
        || name.starts_with("vl")
        || name.starts_with("hlv")
        || name.starts_with("c.l")
        || name.starts_with("c.fl")
        || name.starts_with("fl")
        || matches!(name, "lb" | "lbu" | "lh" | "lhu" | "lw" | "lwu" | "ld")
}

fn is_plain_store_name(name: &str) -> bool {
    name.starts_with("vs")
        || name.starts_with("hsv")
        || name.starts_with("c.s")
        || name.starts_with("c.fs")
        || name.starts_with("fs")
        || matches!(name, "sb" | "sh" | "sw" | "sd")
}

fn first_present_operand(instruction: &Instruction, candidates: &[&str]) -> Option<String> {
    candidates
        .iter()
        .find(|candidate| {
            instruction
                .operands
                .iter()
                .any(|operand| operand.name == **candidate)
        })
        .map(|candidate| (*candidate).to_string())
}
