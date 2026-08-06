//! Instruction semantic inference from unified-db fields.
//!
//! The parser keeps raw YAML conversion close to upstream data, but a few
//! higher-level behaviors are still worth extracting here so later stages do
//! not fall back to instruction-name matching.

use crate::operand_inference::infer_operand_kind;
use regex::Regex;
use riscv_instruction_schema::{
    AtomicOperationKind, AtomicResultSemantics, ISABase, InstructionConcurrencySemantics,
    InstructionControlFlowSemantics, InstructionCsrSemantics, InstructionSemantics,
    MemoryConcurrencyClass, MemoryOrdering, Operand, OperandKind, RegisterBank, RegisterSpec,
    YamlInstruction,
};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) fn infer_instruction_semantics(
    yaml_inst: &YamlInstruction,
    operands: &[Operand],
) -> InstructionSemantics {
    InstructionSemantics {
        csr: infer_csr_semantics(yaml_inst, operands),
        control_flow: infer_control_flow_semantics(yaml_inst, operands),
        concurrency: infer_concurrency_semantics(yaml_inst),
        touches_floating_point: operands.iter().any(is_floating_point_register_operand),
        touches_vector_registers: operands.iter().any(is_vector_register_operand),
        ..InstructionSemantics::default()
    }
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

#[cfg(test)]
mod tests {
    use super::infer_instruction_semantics;
    use riscv_instruction_schema::{
        AtomicOperationKind, AtomicResultSemantics, ISABase, InstructionControlFlowSemantics,
        InstructionCsrSemantics, MemoryConcurrencyClass, MemoryOrdering, Operand,
    };
    use std::collections::HashMap;

    fn operand(name: &str) -> Operand {
        Operand {
            name: name.to_string(),
            kind: Default::default(),
            bit_lengths: HashMap::new(),
            restrictions: None,
            per_isa_restrictions: HashMap::new(),
        }
    }

    fn yaml(name: &str, operation: &str) -> riscv_instruction_schema::YamlInstruction {
        riscv_instruction_schema::YamlInstruction {
            schema: "inst_schema.json#".to_string(),
            kind: "instruction".to_string(),
            name: name.to_string(),
            long_name: name.to_string(),
            description: riscv_instruction_schema::Description::String(name.to_string()),
            defined_by: serde_yaml::Value::Null,
            base: None,
            assembly: name.to_string(),
            format: None,
            encoding: None,
            access: None,
            data_independent_timing: None,
            operation: Some(operation.to_string()),
            sail: None,
        }
    }

    #[test]
    fn csr_semantics_are_extracted_from_operation_text() {
        let semantics = infer_instruction_semantics(
            &yaml(
                "csrrw",
                "X[xd] = csr_sw_read(csr_handle);\ncsr_sw_write(csr_handle, X[xs1]);",
            ),
            &[operand("xd"), operand("csr"), operand("xs1")],
        );

        assert_eq!(
            semantics.csr,
            Some(InstructionCsrSemantics {
                address_operand: "csr".to_string(),
                reads: true,
                writes: true,
                source_register_operand: Some("xs1".to_string()),
            })
        );
    }

    #[test]
    fn jump_target_registers_are_resolved_through_temporaries() {
        let semantics = infer_instruction_semantics(
            &yaml(
                "jalr",
                "XReg addr = (X[xs1] + $signed(imm)) & ~MXLEN'1;\njump(addr);",
            ),
            &[operand("xd"), operand("imm"), operand("xs1")],
        );

        assert_eq!(
            semantics.control_flow,
            Some(InstructionControlFlowSemantics {
                jumps: true,
                branches: false,
                target_immediate_operand: None,
                target_register_operand: Some("xs1".to_string()),
                target_fixed_register: None,
                link_register_operand: Some("xd".to_string()),
                link_fixed_register: None,
            })
        );
    }

    #[test]
    fn fixed_jump_registers_are_preserved() {
        let semantics =
            infer_instruction_semantics(&yaml("cm.popret", "jump(X[1]);"), &[operand("reg_list")]);

        assert_eq!(
            semantics.control_flow,
            Some(InstructionControlFlowSemantics {
                jumps: true,
                branches: false,
                target_immediate_operand: None,
                target_register_operand: None,
                target_fixed_register: Some("x1".to_string()),
                link_register_operand: None,
                link_fixed_register: None,
            })
        );
    }

    #[test]
    fn direct_branches_are_classified_without_operation_text() {
        let semantics = infer_instruction_semantics(
            &yaml("beq", ""),
            &[operand("xs1"), operand("xs2"), operand("imm")],
        );

        assert_eq!(
            semantics.control_flow,
            Some(InstructionControlFlowSemantics {
                jumps: true,
                branches: true,
                target_immediate_operand: Some("imm".to_string()),
                target_register_operand: None,
                target_fixed_register: None,
                link_register_operand: None,
                link_fixed_register: None,
            })
        );
    }

    #[test]
    fn direct_jumps_are_classified_without_operation_text() {
        for (name, link_register_operand, link_fixed_register) in [
            ("jal", Some("xd"), None),
            ("c.j", None, Some("x0")),
            ("c.jal", None, Some("x1")),
        ] {
            let semantics = infer_instruction_semantics(&yaml(name, ""), &[operand("imm")]);

            assert_eq!(
                semantics.control_flow,
                Some(InstructionControlFlowSemantics {
                    jumps: true,
                    branches: false,
                    target_immediate_operand: Some("imm".to_string()),
                    target_register_operand: None,
                    target_fixed_register: None,
                    link_register_operand: link_register_operand.map(str::to_string),
                    link_fixed_register: link_fixed_register.map(str::to_string),
                }),
                "unexpected semantics for {name}"
            );
        }
    }

    #[test]
    fn atomic_families_expose_width_ordering_roles_and_xlen_register_spans() {
        let amo = infer_instruction_semantics(
            &yaml("amomaxu.h.aqrl", ""),
            &[operand("xd"), operand("xs2"), operand("xs1")],
        )
        .concurrency
        .expect("AMO concurrency semantics");
        assert_eq!(amo.class, MemoryConcurrencyClass::AtomicRmw);
        assert_eq!(amo.atomic_operation, Some(AtomicOperationKind::UnsignedMax));
        assert_eq!(amo.access_width_bytes, Some(2));
        assert_eq!(amo.fixed_ordering, Some(MemoryOrdering::AcquireRelease));
        assert_eq!(amo.address_operand.as_deref(), Some("xs1"));
        assert_eq!(amo.data_operand.as_deref(), Some("xs2"));
        assert_eq!(amo.result_operand.as_deref(), Some("xd"));

        let cas_d = infer_instruction_semantics(
            &yaml("amocas.d.rl", ""),
            &[operand("xd"), operand("xs2"), operand("xs1")],
        )
        .concurrency
        .expect("AMOCAS.D concurrency semantics");
        assert_eq!(cas_d.class, MemoryConcurrencyClass::CompareAndSwap);
        assert_eq!(cas_d.compare_operand.as_deref(), Some("xd"));
        assert_eq!(cas_d.replacement_operand.as_deref(), Some("xs2"));
        assert_eq!(cas_d.result_operand.as_deref(), Some("xd"));
        assert_eq!(cas_d.register_spans[&ISABase::RV32]["xd"], 2);
        assert_eq!(cas_d.register_spans[&ISABase::RV32]["xs2"], 2);
        assert_eq!(cas_d.register_spans[&ISABase::RV64]["xd"], 1);
        assert_eq!(cas_d.register_spans[&ISABase::RV64]["xs2"], 1);
        assert_eq!(
            cas_d.result_semantics[&ISABase::RV32],
            AtomicResultSemantics::RegisterPair
        );
        assert_eq!(
            cas_d.result_semantics[&ISABase::RV64],
            AtomicResultSemantics::RawAccessWidth
        );
        assert!(cas_d.release_on_success_only);

        let cas_q = infer_instruction_semantics(
            &yaml("amocas.q", ""),
            &[operand("xd"), operand("xs2"), operand("xs1")],
        )
        .concurrency
        .expect("AMOCAS.Q concurrency semantics");
        assert_eq!(cas_q.fixed_ordering, Some(MemoryOrdering::Relaxed));
        assert_eq!(cas_q.access_width_bytes, Some(16));
        assert!(!cas_q.register_spans.contains_key(&ISABase::RV32));
        assert_eq!(cas_q.register_spans[&ISABase::RV64]["xd"], 2);
    }

    #[test]
    fn ordering_wait_cache_and_translation_families_are_not_plain_memory_ops() {
        for (name, class) in [
            ("lw.aq", MemoryConcurrencyClass::AcquireLoad),
            ("sw.rl", MemoryConcurrencyClass::ReleaseStore),
            ("wrs.nto", MemoryConcurrencyClass::ReservationWait),
            ("fence", MemoryConcurrencyClass::MemoryFence),
            ("fence.i", MemoryConcurrencyClass::InstructionFetchFence),
            ("sfence.vma", MemoryConcurrencyClass::TranslationFence),
            ("cbo.flush", MemoryConcurrencyClass::CacheBlockOperation),
            ("prefetch.r", MemoryConcurrencyClass::PrefetchHint),
            ("ntl.pall", MemoryConcurrencyClass::NonTemporalHint),
            ("c.ntl.all", MemoryConcurrencyClass::NonTemporalHint),
            ("sspopchk.x1", MemoryConcurrencyClass::ShadowStackLoad),
            ("sspush.x5", MemoryConcurrencyClass::ShadowStackStore),
            ("cm.popret", MemoryConcurrencyClass::StackFrameLoad),
            ("cm.push", MemoryConcurrencyClass::StackFrameStore),
            ("cm.jalt", MemoryConcurrencyClass::TableJumpRead),
            ("wfi", MemoryConcurrencyClass::ProcessorWait),
            ("pause", MemoryConcurrencyClass::SpinLoopHint),
            ("ssamoswap.d", MemoryConcurrencyClass::ShadowStackAtomic),
        ] {
            let concurrency = infer_instruction_semantics(&yaml(name, ""), &[])
                .concurrency
                .unwrap_or_else(|| panic!("missing concurrency semantics for {name}"));
            assert_eq!(concurrency.class, class, "{name}");
        }

        let shadow = infer_instruction_semantics(&yaml("ssamoswap.d", ""), &[])
            .concurrency
            .expect("shadow-stack atomic semantics");
        assert_eq!(shadow.aq_operand.as_deref(), Some("aq"));
        assert_eq!(shadow.rl_operand.as_deref(), Some("rl"));
        assert_eq!(shadow.fixed_ordering, None);
    }
}
