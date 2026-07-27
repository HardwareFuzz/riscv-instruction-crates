use regex::Regex;
use riscv_instruction_schema::{AssemblySyntax, Instruction, MemoryAccessKind, MemoryAddressInfo};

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

pub fn with_memory_access_info(mut instructions: Vec<Instruction>) -> (Vec<Instruction>, usize) {
    let count = annotate_memory_access_info(&mut instructions);
    (instructions, count)
}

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

        if !is_non_memory_address_expression && let Some(caps) = addr_re.captures(syntax_str) {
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
                    access: memory_access_kind(&inst.name),
                });
            }
        }

        if matches!(inst.name.as_str(), "c.lh" | "c.lhu" | "c.sh")
            && let Some(info) = mem_info.as_mut()
        {
            info.offset_operand = Some("uimm".to_string());
        }

        if mem_info.is_some() {
            mem_instruction_count += 1;
        }
        inst.memory_access = mem_info;
    }

    mem_instruction_count
}
