//! Fail-closed structural and symbolic validation of the emitted program.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use riscv_instruction_schema::{AssemblySyntax, AtomicOperationKind, MemoryConcurrencyClass};
use riscv_instruction_types::{
    FragmentInstructionRole, FragmentKind, FragmentPlanRecord, MultihartComparisonEffect,
    MemoryAccessInstruction, PseudoInstruction, RegisterBank, RuntimeMemoryAccess, RuntimeOperandAccess,
    RuntimeOperandUsage,
};

use crate::RiscvInstruction;
use crate::march_util::InstructionMetadataLookup;

use super::composer::{HartStream, append_data_section, hart_program_record};
use super::effect::PairFragment;
use super::kinds::system::{
    S18_NEW_PAGE_PAYLOAD_SPAN_ID, S18_OLD_PAGE_PAYLOAD_SPAN_ID,
    S19_FAULT_VALUE_PRODUCER_SPAN_ID,
};
use super::emitter::{
    B2_TABLE_INIT_PRODUCER_SPAN_PREFIX,
    FP_ACCRUED_FLAGS_CONSUMER_SPAN_ID, INTEGER_DATAFLOW_SPAN_ID, LocalAccess, REG_LOCAL_CALL_V23_SPAN_ID,
    REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID,
    S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX, S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID, SyncKind,
    SHARED_TABLE_READ_ITERATION_SPAN_PREFIX,
    VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID, VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID,
    VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID,
};
use super::kinds::{CONTROL_WORD_STRIDE, FragmentBuildContext, build_fragment, variant_shapes};
use super::resource::{ByteRange, ByteSet};
use super::scene_ir::{
    SceneLocalCfgContract, SceneLocalCfgDominanceRequirement, SceneLocalCfgEdgeKind,
    SceneLocalCfgMilestoneKind, SceneMemoryRole, local_cfg_contract_from_stream,
};
use super::spec::{
    B0_BOUNDED_LOOP_TRIP_COUNT, FP_GPR_MOVE_INPUTS, FragmentLayout,
    FragmentProgramRequest, FragmentSpec, IntegerAluShape,
    b0_bounded_loop_instruction_budget,
    integer_alu_shape,
    randomized_focused_integer_alu_shape,
};
use super::symbolic::{AddressDomain, MemoryByteVersion, RegisterKnowledge, RegisterValues, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FragmentValidationError {
    Request(String),
    InternalConflict(String),
    ResourceViolation(String),
    UninitializedRead(String),
    UnorderedSharedWrite(String),
    InterleavingMismatch(String),
    TemporaryRoleViolation(String),
    CapabilityUnavailable(String),
}
impl fmt::Display for FragmentValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, detail) = match self {
            Self::Request(s) => ("invalid fragment request", s),
            Self::InternalConflict(s) => ("internal cross-hart conflict", s),
            Self::ResourceViolation(s) => ("fragment resource violation", s),
            Self::UninitializedRead(s) => ("uninitialized fragment input", s),
            Self::UnorderedSharedWrite(s) => ("unordered shared write", s),
            Self::InterleavingMismatch(s) => ("invalid sealed skeleton", s),
            Self::TemporaryRoleViolation(s) => ("invalid permanent TEMP role", s),
            Self::CapabilityUnavailable(s) => ("unavailable fragment capability", s),
        };
        write!(f, "{kind}: {detail}")
    }
}
impl std::error::Error for FragmentValidationError {}
fn invalid(message: impl Into<String>) -> FragmentValidationError {
    FragmentValidationError::InterleavingMismatch(message.into())
}

fn contains(set: &ByteSet, range: ByteRange) -> bool {
    set.contains_range(range)
}

fn apply_signed_offset(value: u64, displacement: i64) -> Option<u64> {
    if displacement >= 0 {
        value.checked_add(displacement as u64)
    } else {
        value.checked_sub(displacement.unsigned_abs())
    }
}

fn dynamic_access_envelope(
    domain: AddressDomain,
    displacement: i64,
    width_bytes: u8,
) -> Option<ByteRange> {
    let domain_span = domain.maximum_offset.checked_sub(domain.minimum_offset)?;
    if (domain.minimum_offset == domain.maximum_offset) != (domain.step_bytes == 0)
        || (domain.step_bytes != 0 && domain_span % domain.step_bytes != 0)
    {
        return None;
    }
    let start = apply_signed_offset(domain.minimum_offset, displacement)?;
    let maximum = apply_signed_offset(domain.maximum_offset, displacement)?;
    Some(ByteRange {
        start,
        end: maximum.checked_add(u64::from(width_bytes))?,
    })
}

fn local_access_envelope(access: &LocalAccess) -> ByteRange {
    access
        .dynamic
        .map(|dynamic| dynamic.envelope)
        .unwrap_or_else(|| ByteRange::new(access.offset, u64::from(access.width_bytes)))
}

fn local_access_is_data(access: &LocalAccess, control_base: u64) -> bool {
    local_access_envelope(access).end <= control_base
}

fn exact_owner_private_atomic_access_pair(
    accesses: &[LocalAccess],
    ordinal: usize,
    offset: u64,
    width: u8,
) -> bool {
    let mut site = accesses
        .iter()
        .filter(|access| access.ordinal == ordinal)
        .collect::<Vec<_>>();
    site.sort_unstable_by_key(|access| access.local_order);
    matches!(site.as_slice(), [read, write]
        if !read.write
            && write.write
            && [read, write].iter().all(|access| {
                access.offset == offset
                    && access.width_bytes == width
                    && !access.poll
                    && !access.invariant
                    && access.dynamic.is_none()
            }))
}

/// Certify the independent structural part of a private AMO transfer. The
/// certificate is intentionally narrow: only B1's declared `PrivateData`
/// Scene role, a statically resolved naturally aligned access, its exact
/// sealed LocalAccess read/write pair, and a byte range inside the current
/// hart's allocated private object can enable the stronger symbolic transfer.
fn owner_private_atomic_rmw_is_certified(
    fragment: &PairFragment,
    layout: &FragmentLayout,
    hart: usize,
    ordinal: usize,
    instruction: &RiscvInstruction,
    resolved_offset: u64,
    width: u8,
) -> bool {
    if fragment.kind != FragmentKind::PrivateMem
        || fragment.variant != "private-memory-mix"
        || hart >= 2
        || width == 0
        || resolved_offset % u64::from(width) != 0
        || !instruction.instruction_metadata().is_some_and(|metadata| {
            metadata
                .concurrency_semantics()
                .is_some_and(|semantics| semantics.class == MemoryConcurrencyClass::AtomicRmw)
        })
        || !super::scene_ir::fragment_scene_annotation(fragment.kind, &fragment.variant)
            .is_some_and(|annotation| annotation.memory_roles.contains(&SceneMemoryRole::PrivateData))
        || !exact_owner_private_atomic_access_pair(
            &fragment.local_accesses[hart],
            ordinal,
            resolved_offset,
            width,
        )
    {
        return false;
    }

    let Some(end) = resolved_offset.checked_add(u64::from(width)) else {
        return false;
    };
    let access = ByteRange {
        start: resolved_offset,
        end,
    };
    let (owner_base, owner_size) = layout.private_region(hart as u32);
    let owner_window = ByteRange::new(owner_base, owner_size);
    let (peer_base, peer_size) = layout.private_region((1 - hart) as u32);
    let forbidden_aliases = [
        ByteRange::new(peer_base, peer_size),
        ByteRange::new(layout.shared_image_offset, layout.shared_image_size),
        ByteRange::new(layout.shared_rw_base, layout.shared_rw_size),
        ByteRange::new(layout.control_base, layout.control_size),
    ];
    owner_window.start <= access.start
        && access.end <= owner_window.end
        && fragment.effects.resources.private_mem[hart]
            .ranges
            .iter()
            .any(|range| range.start <= access.start && access.end <= range.end)
        && !forbidden_aliases
            .iter()
            .any(|forbidden| owner_window.overlaps(forbidden) || access.overlaps(forbidden))
}

fn site_code(fragment: &PairFragment, hart: usize) -> Vec<&RiscvInstruction> {
    fragment.code[hart]
        .iter()
        .filter(|instruction| super::is_traceable(instruction))
        .collect()
}

fn matches_assembly(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
    text: &str,
) -> bool {
    use riscv_instruction_types::{AsmDecodeWithContext, IsaDecodeContext, XLen};
    let context = if request.xlen == XLen::X64 {
        IsaDecodeContext::RV64
    } else {
        IsaDecodeContext::RV32
    };
    RiscvInstruction::decode_asm_with_context(text, context)
        .is_ok_and(|expected| expected == *instruction)
}

/// Build the zero-source CSR spellings admitted by the checked-in instruction
/// catalog for this exact request. Stateful extension capsules use these
/// forms only after establishing the selected CSR's zero value.
fn zero_source_csr_forms(
    request: &FragmentProgramRequest,
    csr: &str,
    destination: u8,
) -> Vec<String> {
    crate::catalog_audit::checked_in_instruction_catalog()
        .iter()
        .filter_map(|instruction| {
            if instruction.semantics.csr.is_none()
                || !request.supports_instruction(&instruction.name)
            {
                return None;
            }
            let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
                return None;
            };
            if pattern.split_whitespace().next() != Some(instruction.name.as_str())
                || !pattern.contains("{xd}")
                || !pattern.contains("{csr}")
            {
                return None;
            }
            let has_register_source = pattern.contains("{xs1}");
            let has_immediate_source = pattern.contains("{uimm}");
            if has_register_source == has_immediate_source {
                return None;
            }
            let assembly = pattern
                .replace("{xd}", &format!("x{destination}"))
                .replace("{csr}", csr)
                .replace("{xs1}", "x0")
                .replace("{uimm}", "0");
            (!assembly.contains('{')).then_some(assembly)
        })
        .collect()
}

/// Validate and append one builder-shuffled batch of all request-supported
/// zero-source forms for a CSR. The forms are a catalog-derived set, while
/// their order is randomized independently for each CSR.
fn append_zero_source_csr_forms(
    projected: &[(usize, &&RiscvInstruction)],
    request: &FragmentProgramRequest,
    csr: &str,
    destination: u8,
    expected: &mut Vec<String>,
) -> Result<(), FragmentValidationError> {
    let forms = zero_source_csr_forms(request, csr, destination);
    let start = expected.len();
    let end = start
        .checked_add(forms.len())
        .ok_or_else(|| invalid("zero-source CSR form count overflowed"))?;
    let Some(actual) = projected.get(start..end) else {
        return Err(invalid(format!(
            "stateful CSR sequence is missing request-supported zero-source forms for {csr}"
        )));
    };
    let mut seen = vec![false; forms.len()];
    for (_, instruction) in actual {
        let Some(index) = forms.iter().enumerate().find_map(|(index, form)| {
            (!seen[index] && matches_assembly(instruction, request, form)).then_some(index)
        }) else {
            return Err(invalid(format!(
                "stateful CSR sequence has an unsupported or duplicate zero-source form for {csr}"
            )));
        };
        seen[index] = true;
        expected.push(forms[index].clone());
    }
    if seen.iter().any(|present| !present) {
        return Err(invalid(format!(
            "stateful CSR sequence omitted a request-supported zero-source form for {csr}"
        )));
    }
    Ok(())
}

fn operand_number(instruction: &RiscvInstruction, name: &str) -> Option<u8> {
    instruction
        .register_operands()
        .iter()
        .find(|operand| {
            operand.name == name
                && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
        })
        .map(|operand| operand.register.physical_number)
}

/// Return the integer destination from typed operand roles rather than
/// assuming every instruction family calls it `rd` (`lw` uses `xd`, for
/// example).
fn integer_destination(instruction: &RiscvInstruction) -> Option<u8> {
    instruction
        .register_operands()
        .into_iter()
        .find(|operand| {
            operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
        })
        .map(|operand| operand.register.physical_number)
}

/// A small number of catalogued ALU forms use the architectural destination
/// as an input as well as writing it. The runtime operand list labels that
/// tied operand as a destination, so consumers that prove dataflow must add
/// the catalog's `reads_destination` contract explicitly.
fn integer_alu_reads_destination(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
) -> bool {
    let assembly = instruction.to_string();
    let mnemonic = assembly.split_whitespace().next().unwrap_or_default();
    randomized_focused_integer_alu_shape(mnemonic, request.xlen)
        .is_some_and(|shape| shape.reads_destination)
}

/// Only an ordinary, deterministic GPR ALU instruction can currently claim
/// randomized BODY provenance. Memory, control flow, CSR, FP, vector and
/// concurrency effects continue to require their scenario-specific roles.
fn randomized_gpr_alu_rejection_reason(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
) -> Option<&'static str> {
    let Some(metadata) = instruction.instruction_metadata() else {
        return Some("instruction has no catalog metadata");
    };
    let mnemonic = metadata.mnemonic();
    if !request.supports_instruction(mnemonic)
        || !request
            .alu_ops
            .iter()
            .any(|candidate| candidate == mnemonic)
    {
        return Some("instruction is outside the request-supported ISA and ALU domain");
    }
    let regular_shape = super::spec::integer_alu_shape(mnemonic, request.xlen).is_some();
    let randomized_focused_shape =
        super::spec::randomized_focused_integer_alu_shape(mnemonic, request.xlen).is_some();
    let exact_focused_shape = request.focus_alu_opcode.as_deref() == Some(mnemonic)
        && super::spec::focused_integer_alu_shape(mnemonic, request.xlen).is_some();
    if !regular_shape && !randomized_focused_shape && !exact_focused_shape {
        return Some("instruction has no validated XLEN-specific integer ALU shape");
    }
    if metadata.has_control_flow()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.concurrency_semantics().is_some()
        || !instruction.memory_operands().is_empty()
    {
        return Some("instruction has a control, state, concurrency, or memory effect");
    }
    if !instruction
        .register_operands()
        .iter()
        .all(|operand| operand.register.bank == riscv_instruction_types::RegisterBank::Integer)
    {
        return Some("instruction has a non-integer register operand");
    }
    match integer_destination(instruction) {
        None => Some("instruction has no decoded integer destination"),
        Some(0) => Some("instruction writes x0 instead of an observable destination"),
        Some(_) => None,
    }
}

fn is_randomized_gpr_alu(instruction: &RiscvInstruction, request: &FragmentProgramRequest) -> bool {
    randomized_gpr_alu_rejection_reason(instruction, request).is_none()
}

/// Randomized GPR ALU sites are non-trapping under their validated extension
/// contract. If a future RANDOM_BODY slot admits memory, system, control-flow,
/// or otherwise unclassified instructions, their handler-skipped path must
/// be merged with the successful destination write below.
pub(super) fn random_body_may_raise_skippable_exception(instruction: &RiscvInstruction) -> bool {
    if !instruction.memory_operands().is_empty() {
        return true;
    }
    if matches!(
        instruction,
        RiscvInstruction::Pseudo(
            PseudoInstruction::LoadImmediate { .. }
                | PseudoInstruction::LoadLabelAddress { .. }
                | PseudoInstruction::LoadAddress { .. }
                | PseudoInstruction::Move { .. }
        )
    ) {
        return false;
    }
    instruction.instruction_metadata().is_none_or(|metadata| {
        metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || metadata.touches_floating_point()
            || metadata.touches_vector_registers()
            || metadata.concurrency_semantics().is_some()
    })
}

fn has_control_flow(instruction: &RiscvInstruction) -> bool {
    match instruction {
        RiscvInstruction::Pseudo(
            PseudoInstruction::Jump { .. }
            | PseudoInstruction::BranchNotZero { .. }
            | PseudoInstruction::JumpRegister { .. }
            | PseudoInstruction::Return
            | PseudoInstruction::Call { .. }
            | PseudoInstruction::Tail { .. }
            | PseudoInstruction::BranchNotEqual { .. }
            | PseudoInstruction::ConditionalBranch { .. },
        ) => true,
        RiscvInstruction::Pseudo(_) => false,
        _ => instruction
            .instruction_metadata()
            .is_some_and(|metadata| metadata.has_control_flow()),
    }
}

/// Reconstruct the narrow case where INIT has already written a private byte
/// before the fixed READY poll. The symbolic walk marks all later sources
/// uncertain once it sees a branch; this independent check may restore only a
/// local INIT store that is visibly reached before any control-flow edge.
fn guaranteed_local_init_store_source(
    fragment: &PairFragment,
    hart: usize,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
    source: MemoryByteVersion,
) -> bool {
    let Some(site) = source.store_site else {
        return false;
    };
    let seal = &fragment.seals[hart];
    if site >= seal.init_end
        || fragment.instruction_roles[hart].get(site)
            != Some(&FragmentInstructionRole::RequiredStep)
        || fragment.system.as_ref().is_some_and(|system| {
            system
                .expected_traps
                .iter()
                .any(|trap| trap.hart_id as usize == hart && trap.instruction_ordinal == site)
        })
        || code[hart]
            .get(..=site)
            .is_none_or(|prefix| prefix.iter().copied().any(has_control_flow))
    {
        return false;
    }
    let Some(instruction) = code[hart].get(site).copied() else {
        return false;
    };
    let Some(semantics) = instruction
        .instruction_metadata()
        .and_then(|metadata| metadata.concurrency_semantics())
    else {
        return false;
    };
    if semantics.class != MemoryConcurrencyClass::PlainStore {
        return false;
    }
    let memory_operands = instruction.memory_operands();
    let Some(memory) = memory_operands.first() else {
        return false;
    };
    let RuntimeMemoryAccess::Fixed { bytes } = memory.access else {
        return false;
    };
    if u16::from(source.store_byte_index) >= bytes {
        return false;
    }
    let Some(store_start) = source
        .byte_offset
        .checked_sub(u64::from(source.store_byte_index))
    else {
        return false;
    };
    let Some(state) = states[hart].get(site) else {
        return false;
    };
    if state.memory_address(instruction) != Some(store_start) {
        return false;
    }
    let Some(data_name) = semantics.data_operand.as_deref() else {
        return false;
    };
    let Some(data_register) = operand_number(instruction, data_name) else {
        return false;
    };
    source.data_register == Some(data_register)
        && source.data_register_version == Some(state.version(data_register).version)
        && source.data_deterministic
        && state.knowledge(data_register) == RegisterKnowledge::DeterministicUnknown
}

fn data_value(instruction: &RiscvInstruction, values: &RegisterValues) -> Value {
    instruction
        .instruction_metadata()
        .and_then(|metadata| metadata.concurrency_semantics())
        .and_then(|semantics| semantics.data_operand.as_deref())
        .and_then(|name| operand_number(instruction, name))
        .map(|register| values.0[register as usize])
        .unwrap_or(Value::Unknown)
}

/// Reconstruct address-role uses from actual operands before the symbolic
/// transfer. Record-only address writes do not license ordinary data, store
/// payload, CSR/FP/vector input, or control predicates to depend on relocation.
fn validate_address_role_use(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
    fragment: &PairFragment,
    hart: usize,
    ordinal: usize,
    values: &RegisterValues,
) -> Result<(), FragmentValidationError> {
    let address = request.registers.address;
    let operands = instruction.register_operands();
    let destinations = operands
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
        .collect::<Vec<_>>();
    let only_address_destination = !destinations.is_empty()
        && destinations.iter().all(|operand| {
            operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number == address
        });
    let mnemonic = instruction
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic());
    let address_arithmetic = instruction.memory_operands().is_empty()
        && matches!(mnemonic, Some("add" | "addi" | "lui" | "auipc"));
    let address_literal = matches!(
        instruction,
        RiscvInstruction::Pseudo(
            PseudoInstruction::LoadImmediate { .. }
                | PseudoInstruction::LoadLabelAddress { .. }
                | PseudoInstruction::LoadAddress { .. }
        )
    );
    if destinations.iter().any(|operand| {
        operand.register.bank == RegisterBank::Integer
            && operand.register.physical_number == address
    }) && (!only_address_destination || !(address_arithmetic || address_literal))
    {
        return Err(invalid(format!(
            "hart {hart} site {ordinal} uses dedicated address x{address} as a data/CSR/FP/vector result: {instruction}"
        )));
    }
    let certified_code_call = fragment.system.as_ref().is_some_and(|system| {
        system.code_versions.iter().any(|version| {
            version.calls.iter().any(|call| {
                call.hart_id as usize == hart && call.call_ordinal == ordinal
            })
        })
    }) && mnemonic == Some("jalr");
    // validate_pair() has already reconstructed the exact system capsule.
    let certified_translation_operand = fragment.system.is_some()
        && mnemonic == Some("sfence.vma");
    for source in operands.iter().filter(|operand| {
        operand.register.bank == RegisterBank::Integer
            && operand.usage == RuntimeOperandUsage::Source
    }) {
        let register = source.register.physical_number;
        if register != address && !matches!(values.0[register as usize], Value::Address(_)) {
            continue;
        }
        let same_role_address_arithmetic = address_arithmetic
            && !destinations.is_empty()
            && destinations.iter().all(|destination| {
                destination.register.bank == RegisterBank::Integer
                    && destination.register.physical_number == register
                    && request.record_only_registers.contains(register)
            });
        if !same_role_address_arithmetic
            && !certified_code_call
            && !certified_translation_operand
        {
            return Err(invalid(format!(
                "hart {hart} site {ordinal} lets relocatable address x{register} enter a data or control operand: {instruction}"
            )));
        }
    }
    if matches!(
        instruction,
        RiscvInstruction::Pseudo(
            PseudoInstruction::LoadLabelAddress { .. } | PseudoInstruction::LoadAddress { .. }
        )
    ) && destinations.iter().any(|destination| {
        destination.register.bank == RegisterBank::Integer
            && !request.record_only_registers.contains(destination.register.physical_number)
    }) {
        return Err(invalid(format!(
            "hart {hart} site {ordinal} constructs a relocatable address in an ordinary data register"
        )));
    }
    Ok(())
}

fn validate_resources(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    layout: &FragmentLayout,
) -> Result<(), FragmentValidationError> {
    let resources = &fragment.effects.resources;
    if resources
        .validate_shape(2, super::DATA_SYMBOL, layout.total_size)
        .is_err()
        || fragment.effects.register_reads.len() != 2
        || fragment.effects.normal_register_writes.len() != 2
        || fragment.effects.address_register_writes.len() != 2
        || fragment.effects.temp_clobbers.len() != 2
        || fragment.effects.memory_reads.len() != 2
        || fragment.effects.memory_writes.len() != 2
        || fragment.effects.invariant_writes.len() != 2
        || fragment.entry_requirements.defined_registers.len() != 2
    {
        return Err(invalid(
            "the seven-field resource and effect contracts must cover both harts",
        ));
    }
    let ordinary = request.writable_registers.union(&request.common_registers);
    if !resources.common_regs.difference(&ordinary).is_empty() {
        return Err(invalid(
            "common register permissions exceed the program's ordinary pool",
        ));
    }
    for hart in 0..2 {
        let writable = resources
            .checked_writable(hart as u32)
            .ok_or_else(|| invalid("resource vectors do not bind both hart permission sets"))?;
        if !resources.private_regs[hart]
            .difference(&ordinary)
            .is_empty()
            || resources.temp_regs[hart] != request.temp_registers
            || resources.address_regs[hart]
                != super::resource::RegSet::from_numbers(&[request.registers.address])
            || writable.intersects(&request.temp_registers)
            || resources.readonly_regs[hart]
                .intersects(&writable.union(&resources.temp_regs[hart]).union(&resources.address_regs[hart]))
            || resources.private_regs[hart]
                .iter()
                .chain(resources.common_regs.iter())
                .chain(resources.temp_regs[hart].iter())
                .chain(resources.address_regs[hart].iter())
                .chain(resources.readonly_regs[hart].iter())
                .any(|register| !(5..=31).contains(&register))
        {
            return Err(invalid(
                "register permissions exceed the configuration or change permanent TEMP identity",
            ));
        }
    }
    let immutable = ByteRange::new(layout.shared_image_offset, layout.shared_image_size);
    let mutable = ByteRange::new(layout.shared_rw_base, layout.shared_rw_size);
    for hart in 0..2 {
        if resources.private_mem[hart].ranges.iter().any(|range| {
            !(0..2).any(|owner| {
                let (base, bytes) = layout.private_region(owner);
                base <= range.start && range.end <= base + bytes
            })
        }) || resources.private_mem[hart].overlaps(&resources.private_mem[1 - hart])
        {
            return Err(invalid(
                "private permissions alias or escape the two physical private windows",
            ));
        }
    }
    if resources
        .shared_ro_mem
        .ranges
        .iter()
        .any(|range| range.start < immutable.start || immutable.end < range.end)
        || resources
            .shared_rw_mem
            .ranges
            .iter()
            .any(|range| range.start < mutable.start || mutable.end < range.end)
        || !fragment.entry_requirements.initialized_bytes.is_empty()
        || fragment
            .entry_requirements
            .defined_registers
            .iter()
            .any(|set| !set.is_empty())
        || !fragment
            .entry_requirements
            .stable_regions
            .is_canonical_within(layout.control_base)
    {
        return Err(invalid(
            "fragment inputs must be established locally or use the bound immutable image",
        ));
    }
    Ok(())
}

/// This entrypoint re-derives effects from typed instructions. A public caller
/// cannot manufacture a certificate by setting invariant, join or TEMP tags.
pub fn validate_pair_fragment(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    layout: &FragmentLayout,
) -> Result<(), FragmentValidationError> {
    validate_pair_fragment_inner(fragment, request, layout, None)
}

pub(crate) fn validate_pair_fragment_with_spec(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    layout: &FragmentLayout,
    spec: &FragmentSpec,
) -> Result<(), FragmentValidationError> {
    validate_pair_fragment_inner(fragment, request, layout, Some(spec))
}

fn validate_pair_fragment_inner(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    layout: &FragmentLayout,
    spec: Option<&FragmentSpec>,
) -> Result<(), FragmentValidationError> {
    request
        .validate()
        .map_err(FragmentValidationError::Request)?;
    if *layout != request.layout
        || fragment.code.len() != 2
        || fragment.local_effects.len() != 2
        || fragment.local_accesses.len() != 2
        || fragment.traceable_counts.len() != 2
        || fragment.seals.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.internal_joins.len() != 2
    {
        return Err(invalid(
            "a sealed instance must use the bound profile and cover both complete hart streams",
        ));
    }
    validate_resources(fragment, request, layout)?;
    super::kinds::system::validate_pair(fragment, request)?;
    let shape = variant_shapes(fragment.kind)
        .iter()
        .find(|shape| shape.name == fragment.variant)
        .ok_or_else(|| invalid("unknown fragment variant"))?;
    if !shape.requires.is_satisfied_by(request.capabilities) {
        return Err(FragmentValidationError::CapabilityUnavailable(
            "variant capability is absent".into(),
        ));
    }
    super::scenario_slots::validate_materialized_slot_contracts(fragment, request, spec)
        .map_err(invalid)?;
    if fragment.variant == "cross-page-access"
        && (request.execution_profile.page_bytes != Some(4096)
            || !request.execution_profile.contiguous_private_pages
            || !request.execution_profile.architectural_byte_effects
            || layout.private_size < 8192
            || (0..2).any(|hart| layout.private_region(hart).0 % 4096 != 0))
    {
        return Err(invalid(
            "cross-page shape lacks two complete identically permitted private pages",
        ));
    }
    if fragment.variant == "lr-sc-retry"
        && (0..2).any(|hart| !fragment.retries.iter().any(|retry| retry.hart_id == hart))
    {
        return Err(invalid(
            "LR/SC shape must contain a declared success unit for both harts",
        ));
    }
    let resources = &fragment.effects.resources;
    let owned: BTreeSet<_> = fragment.control_words.iter().copied().collect();
    if owned.len() != fragment.control_words.len()
        || owned.len() != shape.control_words as usize + 4
        || fragment
            .ready_words
            .into_iter()
            .chain(fragment.done_words)
            .collect::<BTreeSet<_>>()
            .len()
            != 4
        || fragment
            .ready_words
            .into_iter()
            .chain(fragment.done_words)
            .any(|word| !owned.contains(&word))
        || owned.iter().any(|word| {
            *word >= request.max_control_words
                || u64::from(*word) * CONTROL_WORD_STRIDE + 4 > layout.control_size
        })
    {
        return Err(invalid(
            "one-shot words are reused, missing, or outside the allocation",
        ));
    }
    let mut all_labels = BTreeSet::new();
    let mut code = Vec::new();
    let mut labels = Vec::new();
    for hart in 0..2 {
        let instructions = &fragment.code[hart];
        if !matches!(
            instructions.first(),
            Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionPush))
        ) || !matches!(
            instructions.get(1),
            Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionNoRvc))
        ) || !matches!(
            instructions.get(2),
            Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionNoRelax))
        ) || !matches!(
            instructions.last(),
            Some(RiscvInstruction::Pseudo(PseudoInstruction::OptionPop))
        ) {
            return Err(invalid(
                "a sealed instruction image needs a complete norvc/norelax option scope",
            ));
        }
        let mut local_labels = BTreeMap::new();
        let mut ordinal = 0usize;
        for (index, instruction) in instructions.iter().enumerate() {
            if let RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) = instruction {
                if name.is_empty() {
                    return Err(invalid("labels must be nonempty"));
                }
                if !all_labels.insert(name.clone()) {
                    return Err(invalid(format!(
                        "label `{name}` is duplicated across the hart images"
                    )));
                }
                local_labels.insert(name.as_str(), ordinal);
            } else if !super::is_traceable(instruction)
                && !((index == 0 || index == 1 || index == 2 || index + 1 == instructions.len())
                    && matches!(
                        instruction,
                        RiscvInstruction::Pseudo(
                            PseudoInstruction::OptionPush
                                | PseudoInstruction::OptionNoRvc
                                | PseudoInstruction::OptionNoRelax
                                | PseudoInstruction::OptionPop
                        )
                    ))
            {
                return Err(invalid(
                    "unsealed directives or literal executable bytes occur inside an instance",
                ));
            }
            if super::is_traceable(instruction) {
                ordinal += 1;
            }
        }
        let sites = site_code(fragment, hart);
        let seal = &fragment.seals[hart];
        if sites.len() != fragment.traceable_counts[hart]
            || fragment.instruction_roles[hart].len() != sites.len()
            || seal.init_end >= seal.body_start
            || seal.body_start > seal.body_end
            || seal.body_end >= seal.end
            || seal.end != sites.len()
        {
            return Err(invalid(
                "INIT/READY/BODY/DONE ordinals do not delimit the complete stream",
            ));
        }
        labels.push(local_labels);
        code.push(sites);
    }
    for hart in 0..2 {
        validate_must_not_retire_paths(
            fragment,
            hart,
            &code[hart],
            &labels[hart],
        )?;
    }
    validate_repeated_sites(fragment, request, &code, &labels)?;

    // Read all INIT constants before checking either BODY. Hart iteration order
    // must not decide whether a peer's narrow invariant operation is certified.
    let initial_image = initial_byte_image(fragment, &code)?;
    let mut initial_writes = [ByteSet::new(), ByteSet::new()];
    let mut word_writers = BTreeMap::<u64, (usize, usize)>::new();
    let mut states = [Vec::new(), Vec::new()];
    for hart in 0..2 {
        let seal = &fragment.seals[hart];
        let mut values = RegisterValues::new_with_xlen(request.xlen);
        if request.capabilities.vector && request.execution_profile.admits_vector() {
            values.set_vector_implementation_profile(
                request.execution_profile.vlen_bits,
                request.execution_profile.elen_bits,
            );
        }
        let mut defined = BTreeSet::from([(0u8, 0u8)]);
        let mut actual_accesses = Vec::new();
        let mut actual_dynamic_accesses = Vec::new();
        let mut actual_effects = Vec::new();
        let mut reads = ByteSet::new();
        let mut writes = ByteSet::new();
        let mut invariant = ByteSet::new();
        let mut ordinary_writes = super::resource::RegSet::new();
        let mut address_writes = super::resource::RegSet::new();
        let mut temp_writes = super::resource::RegSet::new();
        let mut register_reads = super::resource::RegSet::new();
        for (ordinal, instruction) in code[hart].iter().enumerate() {
            states[hart].push(values.clone());
            validate_instruction_domain(instruction, hart, ordinal, fragment, request)?;
            let poll = fragment
                .polls
                .iter()
                .find(|poll| poll.hart_id as usize == hart && poll.load_ordinal == ordinal);
            let retry = fragment.retries.iter().find(|retry| {
                retry.hart_id as usize == hart
                    && retry.lr_ordinal <= ordinal
                    && ordinal <= retry.branch_ordinal
            });
            let expected_trap = fragment.system.as_ref().and_then(|system| {
                system.expected_traps.iter().find(|trap| {
                    trap.hart_id as usize == hart && trap.instruction_ordinal == ordinal
                })
            });
            let required_role = if expected_trap.is_some() {
                FragmentInstructionRole::ExpectedTrap
            } else if poll.is_some()
                || fragment
                    .polls
                    .iter()
                    .any(|poll| poll.hart_id as usize == hart && poll.branch_ordinal == ordinal)
            {
                FragmentInstructionRole::Poll
            } else if retry.is_some() {
                FragmentInstructionRole::Retry
            } else {
                FragmentInstructionRole::RequiredStep
            };
            let declared_role = fragment.instruction_roles[hart][ordinal];
            if declared_role == FragmentInstructionRole::RandomBody
                && (request.randomization == super::spec::FragmentRandomization::Off
                    || request.body_length_range.max == 0)
            {
                return Err(invalid(format!(
                    "randomization-off/zero-budget request emitted RandomBody at {} instance {} hart {hart} site {ordinal}",
                    fragment.kind.as_str(),
                    fragment.instance_id,
                )));
            }
            let randomized_body_site = declared_role == FragmentInstructionRole::RandomBody
                && seal.body_start <= ordinal
                && ordinal < seal.body_end
                && is_randomized_gpr_alu(instruction, request);
            let random_exception_skip = declared_role == FragmentInstructionRole::RandomBody
                && random_body_may_raise_skippable_exception(instruction);
            let must_not_retire_body_site = declared_role
                == FragmentInstructionRole::MustNotRetire
                && expected_trap.is_none()
                && poll.is_none()
                && !fragment.polls.iter().any(|poll| {
                    poll.hart_id as usize == hart && poll.branch_ordinal == ordinal
                })
                && retry.is_none()
                && seal.body_start <= ordinal
                && ordinal < seal.body_end;
            let role_matches = if declared_role == FragmentInstructionRole::RandomBody {
                randomized_body_site
            } else if declared_role == FragmentInstructionRole::MustNotRetire {
                must_not_retire_body_site
            } else {
                declared_role == required_role
            };
            if !role_matches {
                return Err(invalid(format!(
                    "instruction-role mismatch in {} instance {} variant `{}` at hart {hart} site {ordinal}: `{instruction}` has role {declared_role:?}, expected {required_role:?}; body=[{}, {}), randomized GPR ALU={randomized_body_site}, rejection={:?}",
                    fragment.kind.as_str(),
                    fragment.instance_id,
                    fragment.variant,
                    seal.body_start,
                    seal.body_end,
                    randomized_gpr_alu_rejection_reason(instruction, request)
                )));
            }
            if declared_role == FragmentInstructionRole::MustNotRetire {
                // The sealed role stream gives this wrong-path source site a
                // stable ordinal for runtime checking, but it is not an
                // architectural transfer. Do not let its hypothetical
                // destination initialize a later source or add a normal
                // write/memory effect.
                continue;
            }
            let operands = instruction.register_operands();
            validate_address_role_use(instruction, request, fragment, hart, ordinal, &values)?;
            let bank_key = |bank| match bank {
                riscv_instruction_types::RegisterBank::Integer => 0u8,
                riscv_instruction_types::RegisterBank::FloatingPoint => 1,
                riscv_instruction_types::RegisterBank::Vector => 2,
            };
            for source in operands.iter().filter(|operand| {
                matches!(
                    operand.usage,
                    RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                )
            }) {
                if source.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && source.register.physical_number != 0
                {
                    register_reads.insert(source.register.physical_number);
                }
                if !defined.contains(&(
                    bank_key(source.register.bank),
                    source.register.physical_number,
                )) {
                    return Err(FragmentValidationError::UninitializedRead(format!(
                        "hart {hart} site {ordinal} reads uninitialized {:?} register {}",
                        source.register.bank, source.register.physical_number
                    )));
                }
            }
            if integer_alu_reads_destination(instruction, request) {
                let destination = integer_destination(instruction).ok_or_else(|| {
                    invalid("catalogued tied-destination ALU instruction has no GPR destination")
                })?;
                if destination != 0 {
                    register_reads.insert(destination);
                }
                if !defined.contains(&(0, destination)) {
                    return Err(FragmentValidationError::UninitializedRead(format!(
                        "hart {hart} site {ordinal} reads its tied integer destination x{destination} before initialization"
                    )));
                }
            }
            if let Some(compare) = instruction
                .instruction_metadata()
                .and_then(|metadata| metadata.concurrency_semantics())
                .and_then(|semantics| semantics.compare_operand.as_deref())
                .and_then(|name| operand_number(instruction, name))
            {
                if compare != 0 {
                    register_reads.insert(compare);
                }
                if !defined.contains(&(0, compare)) {
                    return Err(FragmentValidationError::UninitializedRead(
                        "AMOCAS compare-input rd was not initialized".into(),
                    ));
                }
            }
            if ordinal == seal.init_end
                && request
                    .temp_registers
                    .iter()
                    .any(|register| !defined.contains(&(0, register)))
            {
                return Err(FragmentValidationError::TemporaryRoleViolation(
                    "all permanent TEMP registers must be initialized before READY".into(),
                ));
            }
            if let RiscvInstruction::Pseudo(PseudoInstruction::BranchNotEqual { .. }) = instruction
            {
                if values.0[request.registers.counter as usize] != Value::Constant(1) {
                    return Err(invalid(
                        "a poll comparison input is not the fixed publication value one",
                    ));
                }
            }
            let mut stable_scalar_load = false;
            let mut owner_private_atomic_rmw = None;
            for memory in instruction.memory_operands() {
                let resolved_offset = super::kinds::system::resolve_access(
                    fragment,
                    hart,
                    ordinal,
                    instruction,
                    &values,
                );
                let dynamic_declared = fragment.local_accesses[hart]
                    .iter()
                    .any(|access| access.ordinal == ordinal && access.dynamic.is_some());
                let dynamic_address = if resolved_offset.is_none() || dynamic_declared {
                    if memory.index_register.is_some() || memory.fixed_base.is_some() {
                        return Err(invalid(
                            "bounded dynamic accesses require a single GPR base plus displacement",
                        ));
                    }
                    let base_register = memory
                        .base_register
                        .as_ref()
                        .filter(|base| {
                            base.register.bank == riscv_instruction_types::RegisterBank::Integer
                        })
                        .map(|base| base.register.physical_number)
                        .ok_or_else(|| invalid("dynamic memory access has no integer base GPR"))?;
                    let domain = values.address_domain(base_register).ok_or_else(|| {
                        invalid("dynamic memory base has no deterministic bounded data address")
                    })?;
                    Some((base_register, memory.offset_value.unwrap_or(0), domain))
                } else {
                    None
                };
                let shared_table_dynamic = fragment.kind == FragmentKind::SharedRead
                    && fragment.variant == "shared-table-read";
                if dynamic_address.is_some()
                    && fragment.kind != FragmentKind::PrivateMem
                    && !shared_table_dynamic
                {
                    return Err(invalid(
                        "bounded dynamic accesses require PRIVATE_MEM or the frozen shared-table-read window",
                    ));
                }
                let offset = dynamic_address
                    .and_then(|(_, displacement, domain)| {
                        apply_signed_offset(domain.minimum_offset, displacement)
                    })
                    .or(resolved_offset)
                    .ok_or_else(|| {
                        invalid(
                            "the typed memory address is not a resolved physical footprint, declared system VA, or bounded data-symbol address",
                        )
                    })?;
                if memory.access == RuntimeMemoryAccess::CacheBlock {
                    if dynamic_address.is_some() {
                        return Err(invalid(
                            "dynamic cache-block accesses are not admitted by the scalar ownership-envelope contract",
                        ));
                    }
                    let bytes = request
                        .execution_profile
                        .cache_block_bytes
                        .ok_or_else(|| invalid("CMO block size is absent"))?
                        as u64;
                    let block = ByteRange::new(offset / bytes * bytes, bytes);
                    if !request.execution_profile.admits_cmo()
                        || !contains(&resources.shared_rw_mem.ranges, block)
                        || block.end > layout.control_base
                        || !["cbo.clean", "cbo.flush"].iter().any(|operation| {
                            matches_assembly(
                                instruction,
                                request,
                                &format!("{operation} (x{})", request.registers.address),
                            )
                        })
                    {
                        return Err(invalid(
                            "CMO must clean or flush a complete exclusively allocated physical block",
                        ));
                    }
                    continue;
                }
                let bytes = match memory.access {
                    RuntimeMemoryAccess::Fixed { bytes } => bytes,
                    RuntimeMemoryAccess::Vector
                        if fragment.variant == "vector-frozen"
                            && request.execution_profile.admits_vector() =>
                    {
                        16
                    }
                    _ => {
                        return Err(FragmentValidationError::CapabilityUnavailable(
                            "memory effects lack an admitted architectural byte adapter".into(),
                        ));
                    }
                };
                let width = u8::try_from(bytes).map_err(|_| invalid("unsupported memory width"))?;
                let dynamic_envelope = dynamic_address.and_then(|(_, displacement, domain)| {
                    dynamic_access_envelope(domain, displacement, width)
                });
                let static_range = ByteRange::new(offset, u64::from(width));
                let ownership_envelope = dynamic_envelope.unwrap_or(static_range);
                if !matches!(width, 1 | 2 | 4 | 8 | 16)
                    || ownership_envelope.end > layout.total_size
                    || (dynamic_address.is_some() && dynamic_envelope.is_none())
                {
                    return Err(FragmentValidationError::ResourceViolation(
                        "the complete memory byte footprint or bounded address envelope exceeds the object".into(),
                    ));
                }
                // Scalar FP memory widths are determined by the operand
                // format/FLEN, not XLEN or the ordinary integer memory-width
                // domain. In particular RV32D uses 64-bit transfers and Q
                // uses complete 128-bit transfers on either XLEN.
                let fp_scalar_memory = request.capabilities.fp
                    && request.execution_profile.admits_fp()
                    && instruction.instruction_metadata().is_some_and(|metadata| {
                        match metadata.mnemonic() {
                            "fld" | "fsd" => {
                                width == 8
                                    && request
                                        .execution_profile
                                        .flen_bits
                                        .is_some_and(|flen| flen >= 64)
                            }
                            "flq" | "fsq" => {
                                width == 16 && request.execution_profile.flen_bits == Some(128)
                            }
                            _ => false,
                        }
                    });
                let rv32_double_fp_memory =
                    width == 8 && request.xlen.bits() == 32 && fp_scalar_memory;
                if width != 16
                    && !rv32_double_fp_memory
                    && u16::from(width) > u16::from(request.xlen.bits() / 8)
                {
                    return Err(invalid(
                        "scalar footprint exceeds the common XLEN instruction profile",
                    ));
                }
                let metadata = instruction
                    .instruction_metadata()
                    .and_then(|metadata| metadata.concurrency_semantics());
                let (read, write) = match metadata.map(|semantics| semantics.class) {
                    Some(
                        MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::AcquireLoad,
                    ) => (true, false),
                    Some(
                        MemoryConcurrencyClass::PlainStore | MemoryConcurrencyClass::ReleaseStore,
                    ) => (false, true),
                    Some(MemoryConcurrencyClass::AtomicRmw) => {
                        if !request.amo_width_bytes_domain.contains(&width) {
                            return Err(invalid("AMO width was not granted by the ISA domain"));
                        }
                        (true, true)
                    }
                    Some(MemoryConcurrencyClass::CompareAndSwap) => {
                        if fragment.variant != "guaranteed-cas"
                            || !request.capabilities.atomic_cas
                            || width != request.capabilities.cas_width_bytes
                        {
                            return Err(invalid("CAS is outside the guaranteed-success contract"));
                        }
                        (true, true)
                    }
                    Some(MemoryConcurrencyClass::LoadReserved)
                        if retry.is_some_and(|retry| retry.lr_ordinal == ordinal) =>
                    {
                        (true, false)
                    }
                    Some(MemoryConcurrencyClass::StoreConditional)
                        if retry.is_some_and(|retry| retry.sc_ordinal == ordinal) =>
                    {
                        (false, true)
                    }
                    None if fragment.variant == "fp-rounding"
                        && ((width == 4
                            && matches_assembly(
                                instruction,
                                request,
                                &format!("fsw f0, 0(x{})", request.registers.address),
                            ))
                            || (width == 4
                                && spec.is_some_and(|spec| {
                                    request.admits_fp_private_memory_gpr_dataflow(spec)
                                })
                                && matches_assembly(
                                    instruction,
                                    request,
                                    &format!("fsw f3, 0(x{})", request.registers.address),
                                ))
                            || (width == 8
                                && matches_assembly(
                                    instruction,
                                    request,
                                    &format!("fsd f0, 0(x{})", request.registers.address),
                                ))
                            || (width == 16
                                && matches_assembly(
                                    instruction,
                                    request,
                                    &format!("fsq f0, 0(x{})", request.registers.address),
                                ))) =>
                    {
                        (false, true)
                    }
                    None if fragment.variant == "fp-rounding"
                        && width == 4
                        && spec.is_some_and(|spec| {
                            request.admits_fp_private_memory_gpr_dataflow(spec)
                        })
                        && matches_assembly(
                            instruction,
                            request,
                            &format!("flw f4, 0(x{})", request.registers.address),
                        ) =>
                    {
                        (true, false)
                    }
                    None if fragment.variant == "vector-frozen"
                        && width == 16
                        && matches_assembly(
                            instruction,
                            request,
                            &format!("vle32.v v2, (x{})", request.registers.address),
                        ) =>
                    {
                        (true, false)
                    }
                    None if fragment.variant == "vector-frozen"
                        && width == 16
                        && request_admits_vector_private_memory_round_trip(request, spec)
                        && resources.private_mem[hart].ranges.iter().any(|range| {
                            range.start.checked_add(16) == Some(offset)
                                && offset
                                    .checked_add(16)
                                    .is_some_and(|end| end <= range.end)
                        })
                        && (([3u8, 4u8].iter().any(|source| {
                            matches_assembly(
                                instruction,
                                request,
                                &format!("vse8.v v{source}, (x{})", request.registers.address),
                            )
                        }) && fragment.local_accesses[hart].iter().any(|access| {
                            access.ordinal == ordinal
                                && access.offset == offset
                                && access.width_bytes == width
                                && access.write
                                && !access.poll
                                && access.dynamic.is_none()
                        }))
                            || (matches_assembly(
                                instruction,
                                request,
                                &format!("vle8.v v5, (x{})", request.registers.address),
                            ) && fragment.local_accesses[hart].iter().any(|access| {
                                access.ordinal == ordinal
                                    && access.offset == offset
                                    && access.width_bytes == width
                                    && !access.write
                                    && !access.poll
                                    && access.dynamic.is_none()
                            }))) =>
                    {
                        let is_store = instruction
                            .instruction_metadata()
                            .is_some_and(|metadata| metadata.mnemonic() == "vse8.v");
                        if is_store {
                            (false, true)
                        } else {
                            (true, false)
                        }
                    }
                    _ => {
                        return Err(invalid(
                            "memory instruction is outside the admitted typed access family",
                        ));
                    }
                };
                if fragment.variant == "vector-frozen"
                    && instruction.instruction_metadata().is_some_and(|metadata| {
                        matches!(metadata.mnemonic(), "vse8.v" | "vle8.v")
                    })
                {
                    let vector_store = instruction
                        .instruction_metadata()
                        .is_some_and(|metadata| metadata.mnemonic() == "vse8.v");
                    let exact_private_slot = resources.private_mem[hart].ranges.iter().any(|range| {
                        range.start.checked_add(16) == Some(offset)
                            && offset
                                .checked_add(16)
                                .is_some_and(|end| end <= range.end)
                    });
                    let exact_local_effect = fragment.local_accesses[hart].iter().any(|access| {
                        access.ordinal == ordinal
                            && access.offset == offset
                            && access.width_bytes == 16
                            && access.write == vector_store
                            && !access.poll
                            && !access.invariant
                            && access.dynamic.is_none()
                    });
                    let exact_instruction = if vector_store {
                        [3u8, 4].iter().any(|source| {
                            matches_assembly(
                                instruction,
                                request,
                                &format!("vse8.v v{source}, (x{})", request.registers.address),
                            )
                        })
                    } else {
                        matches_assembly(
                            instruction,
                            request,
                            &format!("vle8.v v5, (x{})", request.registers.address),
                        )
                    };
                    if !request_admits_vector_private_memory_round_trip(request, spec)
                        || width != 16
                        || !exact_private_slot
                        || !exact_local_effect
                        || !exact_instruction
                        || write != vector_store
                        || read == vector_store
                    {
                        return Err(invalid(
                            "V15 vector memory instruction differs from its complete private-byte round-trip contract",
                        ));
                    }
                }
                if dynamic_address.is_some()
                    && shared_table_dynamic
                    && (!read
                        || write
                        || metadata.is_none_or(|semantics| {
                            semantics.class != MemoryConcurrencyClass::PlainLoad
                        }))
                {
                    return Err(invalid(
                        "shared-table dynamic addresses permit only ordinary PlainLoad events from the frozen table",
                    ));
                }
                if metadata.is_some_and(|semantics| {
                    semantics
                        .access_width_bytes
                        .is_some_and(|bytes| bytes != u16::from(width))
                }) {
                    return Err(invalid("typed operand and concurrency widths disagree"));
                }
                let range = static_range;
                let control = if dynamic_address.is_some() {
                    if ownership_envelope.end > layout.control_base {
                        return Err(invalid(
                            "a dynamic address envelope may not reach one-shot control words",
                        ));
                    }
                    false
                } else {
                    offset >= layout.control_base
                };
                if !control
                    && memory.access != RuntimeMemoryAccess::Vector
                    && !fp_scalar_memory
                    && matches!(
                        metadata.map(|semantics| semantics.class),
                        Some(
                            MemoryConcurrencyClass::PlainLoad
                                | MemoryConcurrencyClass::AcquireLoad
                                | MemoryConcurrencyClass::PlainStore
                                | MemoryConcurrencyClass::ReleaseStore
                        )
                    )
                    && !request.width_bytes_domain.contains(&width)
                {
                    return Err(invalid(
                        "ordinary data access width was not granted by the configured domain",
                    ));
                }
                if poll.is_some_and(|poll| poll.byte_offset != offset || poll.width_bytes != width)
                    || retry.is_some_and(|retry| {
                        (ordinal == retry.lr_ordinal || ordinal == retry.sc_ordinal)
                            && (retry.byte_offset != offset || retry.width_bytes != width)
                    })
                {
                    return Err(invalid(
                        "poll or retry records do not identify the actual typed memory footprint",
                    ));
                }
                if !control {
                    let own = if dynamic_address.is_some() && !shared_table_dynamic {
                        resources.private_mem[hart].ranges.iter().any(|owned| {
                            owned.start <= ownership_envelope.start
                                && ownership_envelope.end <= owned.end
                        })
                    } else {
                        dynamic_address.is_none()
                            && contains(&resources.private_mem[hart].ranges, range)
                    };
                    let shared = if dynamic_address.is_some() {
                        shared_table_dynamic
                            && read
                            && !write
                            && contains(&resources.shared_rw_mem.ranges, ownership_envelope)
                    } else {
                        contains(&resources.shared_rw_mem.ranges, range)
                    };
                    let immutable = dynamic_address.is_none()
                        && read
                        && !write
                        && contains(&resources.shared_ro_mem.ranges, range);
                    if !own && !shared && !immutable {
                        return Err(invalid(
                            "access footprint or dynamic address envelope crosses undeclared physical byte permissions",
                        ));
                    }

                    if read
                        && write
                        && own
                        && dynamic_address.is_none()
                        && expected_trap.is_none()
                        && !random_exception_skip
                        && values.memory_address(instruction) == Some(offset)
                        && values.memory_footprint_is_initialized_deterministic(
                            offset,
                            width,
                            ordinal,
                        )
                        && owner_private_atomic_rmw_is_certified(
                            fragment,
                            layout,
                            hart,
                            ordinal,
                            instruction,
                            offset,
                            width,
                        )
                    {
                        owner_private_atomic_rmw = Some((offset, width));
                    }

                    // A scalar load is a deterministic GPR producer only when
                    // every byte comes from a definite local store version and
                    // the complete footprint belongs to this hart's exclusive
                    // private window. Shared mutable and external image bytes
                    // remain conservative until their own sealed-source proof
                    // is implemented.
                    let ordinary_plain_load = metadata.is_some_and(|semantics| {
                        semantics.class == MemoryConcurrencyClass::PlainLoad
                    }) && matches!(
                        memory.access,
                        RuntimeMemoryAccess::Fixed {
                            bytes: 1 | 2 | 4 | 8
                        }
                    ) && instruction.memory_operands().len() == 1
                        && width <= request.xlen.bits() / 8
                        && instruction.instruction_metadata().is_some_and(|metadata| {
                            !metadata.has_control_flow()
                                && !metadata.reads_csr()
                                && !metadata.writes_csr()
                                && !metadata.touches_floating_point()
                                && !metadata.touches_vector_registers()
                                && metadata.concurrency_semantics().is_some_and(|semantics| {
                                    semantics.class == MemoryConcurrencyClass::PlainLoad
                                })
                        })
                        && instruction
                            .register_operands()
                            .iter()
                            .filter(|operand| {
                                operand.usage == RuntimeOperandUsage::Destination
                                    && operand.register.bank
                                        == riscv_instruction_types::RegisterBank::Integer
                            })
                            .count()
                            == 1
                        && integer_destination(instruction)
                            .is_some_and(|destination| destination != 0);
                    let naturally_aligned = offset % u64::from(width) == 0
                        && dynamic_address.is_none_or(|(_, displacement, domain)| {
                            let first = apply_signed_offset(domain.minimum_offset, displacement);
                            first.is_some_and(|first| {
                                first % u64::from(width) == 0
                                    && (domain.step_bytes == 0
                                        || domain.step_bytes % u64::from(width) == 0)
                            })
                        });
                    let private_single_writer = own
                        && !resources.private_mem[1 - hart]
                            .ranges
                            .iter()
                            .any(|range| range.overlaps(&ownership_envelope))
                        && !resources
                            .shared_rw_mem
                            .ranges
                            .iter()
                            .any(|range| range.overlaps(&ownership_envelope))
                        && !resources
                            .shared_ro_mem
                            .ranges
                            .iter()
                            .any(|range| range.overlaps(&ownership_envelope));
                    let all_byte_sources_deterministic =
                        (ownership_envelope.start..ownership_envelope.end).all(|byte| {
                            values.memory_byte_source(byte).is_some_and(|source| {
                                source.store_site.is_some()
                                    && source.data_register.is_some()
                                    && source.data_register_version.is_some()
                                    && source.data_deterministic
                                    && (source.certain
                                        || guaranteed_local_init_store_source(
                                            fragment, hart, &code, &states, source,
                                        ))
                            })
                        });
                    stable_scalar_load = read
                        && !write
                        && ordinary_plain_load
                        && naturally_aligned
                        && private_single_writer
                        && all_byte_sources_deterministic;
                } else {
                    let relative = offset - layout.control_base;
                    let word = u32::try_from(relative / CONTROL_WORD_STRIDE)
                        .map_err(|_| invalid("control word index overflow"))?;
                    if relative % CONTROL_WORD_STRIDE != 0
                        || width != 4
                        || !owned.contains(&word)
                        || ordinal < seal.init_end
                        || (read && poll.is_none())
                        || (read && write)
                    {
                        return Err(invalid(
                            "one-shot control words admit only their declared scalar store and poll",
                        ));
                    }
                    if write
                        && (data_value(instruction, &values) != Value::Constant(1)
                            || word_writers.insert(offset, (hart, ordinal)).is_some())
                    {
                        return Err(invalid(
                            "each control word requires one writer and one architectural store of one",
                        ));
                    }
                }
                if width != 16
                    && (offset % u64::from(width) != 0
                        || dynamic_address.is_some_and(|(_, _, domain)| {
                            domain.step_bytes != 0 && domain.step_bytes % u64::from(width) != 0
                        }))
                    && (!request.capabilities.misaligned_complete
                        || !request.execution_profile.architectural_byte_effects
                        || !matches!(
                            metadata.map(|semantics| semantics.class),
                            Some(
                                MemoryConcurrencyClass::PlainLoad
                                    | MemoryConcurrencyClass::PlainStore
                            )
                        ))
                {
                    return Err(invalid(
                        "unaligned or atomic access lacks a complete normal-completion byte contract",
                    ));
                }
                if width == 16 {
                    let required_alignment = if fragment.variant == "fp-rounding"
                        && instruction
                            .instruction_metadata()
                            .is_some_and(|metadata| metadata.mnemonic() == "fsq")
                    {
                        16
                    } else {
                        // The current Vector capsule loads 32-bit elements;
                        // the aggregate footprint is 16 bytes but alignment
                        // follows that element width.
                        4
                    };
                    if offset % required_alignment != 0
                        || dynamic_address.is_some_and(|(_, _, domain)| {
                            domain.step_bytes != 0 && domain.step_bytes % required_alignment != 0
                        })
                    {
                        return Err(invalid(if required_alignment == 16 {
                            "quad-precision scalar store must be naturally aligned"
                        } else {
                            "vector elements must be naturally aligned"
                        }));
                    }
                }
                if read {
                    if let Some((base_register, displacement, domain)) = dynamic_address {
                        if ordinal < seal.body_start
                            || ordinal >= seal.body_end
                            || poll.is_some()
                            || retry.is_some()
                            || expected_trap.is_some()
                        {
                            return Err(invalid(
                                "bounded dynamic accesses are admitted only as ordinary BODY events",
                            ));
                        }
                        actual_dynamic_accesses.push((
                            ordinal,
                            base_register,
                            displacement,
                            domain.minimum_offset,
                            domain.maximum_offset,
                            domain.step_bytes,
                            ownership_envelope.start,
                            ownership_envelope.end,
                            width,
                            false,
                            false,
                            false,
                        ));
                    } else {
                        actual_accesses.push((ordinal, offset, width, false, poll.is_some()));
                        reads.insert(range);
                    }
                }
                if write {
                    if ordinal < seal.init_end
                        && metadata.map(|semantics| semantics.class)
                            != Some(MemoryConcurrencyClass::PlainStore)
                    {
                        return Err(invalid(
                            "INIT memory versions must use ordinary deterministic stores",
                        ));
                    }
                    if let Some((base_register, displacement, domain)) = dynamic_address {
                        if ordinal < seal.body_start
                            || ordinal >= seal.body_end
                            || poll.is_some()
                            || retry.is_some()
                            || expected_trap.is_some()
                        {
                            return Err(invalid(
                                "bounded dynamic accesses are admitted only as ordinary BODY events",
                            ));
                        }
                        let tagged = fragment.local_accesses[hart].iter().any(|access| {
                            access.ordinal == ordinal
                                && access.write
                                && access.invariant
                                && access.dynamic.is_some()
                        });
                        if tagged {
                            return Err(invalid(
                                "a dynamic access cannot use an invariant-write certificate",
                            ));
                        }
                        actual_dynamic_accesses.push((
                            ordinal,
                            base_register,
                            displacement,
                            domain.minimum_offset,
                            domain.maximum_offset,
                            domain.step_bytes,
                            ownership_envelope.start,
                            ownership_envelope.end,
                            width,
                            true,
                            false,
                            false,
                        ));
                    } else {
                        actual_accesses.push((ordinal, offset, width, true, false));
                        writes.insert(range);
                        if ordinal < seal.init_end {
                            initial_writes[hart].insert(range);
                        }
                        let tagged = fragment.local_accesses[hart].iter().any(|access| {
                            access.ordinal == ordinal && access.write && access.invariant
                        });
                        if tagged {
                            if fragment.kind != FragmentKind::StableUpdate
                                || control
                                || ordinal < seal.body_start
                                || ordinal >= seal.body_end
                            {
                                return Err(invalid(
                                    "invariant tags require an entirely invariant BODY, and cannot exempt INIT or control transitions",
                                ));
                            }
                            certify_invariant(
                                instruction,
                                offset,
                                width,
                                &values,
                                &initial_image,
                                seal.body_start,
                            )?;
                            invariant.insert(range);
                        } else if fragment.kind == FragmentKind::StableUpdate
                            && !control
                            && ordinal >= seal.body_start
                            && ordinal < seal.body_end
                        {
                            return Err(invalid(
                                "every STABLE_UPDATE body write needs an independent invariant certificate",
                            ));
                        }
                    }
                }
            }
            // A certified synchronous load fault preserves the preinitialized
            // destination. The existing handler's own events remain compared.
            if expected_trap.is_none() {
                if random_exception_skip {
                    values.advance_with_exception_skip_at(instruction, ordinal);
                } else if let Some((offset, width)) = owner_private_atomic_rmw {
                    values.advance_at_with_owner_private_atomic_rmw(
                        instruction,
                        ordinal,
                        offset,
                        width,
                    );
                } else {
                    values.advance_at_with_stable_load(instruction, ordinal, stable_scalar_load);
                }
            }
            if let Some(call) = fragment.system.as_ref().and_then(|system| {
                system
                    .code_versions
                    .iter()
                    .flat_map(|version| &version.calls)
                    .find(|call| call.hart_id as usize == hart && call.call_ordinal == ordinal)
            }) {
                values.invalidate_after_write(call.result_register);
            }
            for destination in operands
                .iter()
                .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
            {
                let rd = destination.register.physical_number;
                let bank = bank_key(destination.register.bank);
                if expected_trap.is_some() {
                    continue;
                }
                if bank == 0 && rd == 0 {
                    continue;
                }
                if bank != 0 {
                    let randomized_fp_input = request.randomization
                        == super::spec::FragmentRandomization::On
                        && request.body_length_range.max > 0;
                    if !((bank == 1
                        && fragment.variant == "fp-rounding"
                        && (rd == 0 || (randomized_fp_input && matches!(rd, 1 | 2)))
                        && request.execution_profile.admits_fp())
                        || (bank == 2
                            && fragment.variant == "vector-frozen"
                            && (matches!(rd, 1 | 2 | 3 | 4)
                                || (matches!(rd, 5 | 6)
                                    && request_admits_vector_private_memory_round_trip(
                                        request, spec,
                                    )))
                            && request.execution_profile.admits_vector()))
                    {
                        return Err(invalid(format!(
                            "extended register write lacks its full-bank trace contract: variant={} hart={hart} site={ordinal} instruction={instruction} bank={bank} rd={rd}",
                            fragment.variant
                        )));
                    }
                } else {
                    if (!request.registers.ordinary().contains(&rd)
                        && rd != request.registers.address
                        && !request.temp_registers.contains(rd))
                        || (resources
                            .checked_writable(hart as u32)
                            .map_or(true, |writable| !writable.contains(rd))
                            && !resources.temp_regs[hart].contains(rd)
                            && !resources.address_regs[hart].contains(rd))
                        || resources.readonly_regs[hart].contains(rd)
                    {
                        return Err(invalid(
                            "architectural GPR write escapes its writable resource pool",
                        ));
                    }
                    let effect = if request.temp_registers.contains(rd) {
                        temp_writes.insert(rd);
                        MultihartComparisonEffect::RecordOnlyRegister { reason: riscv_instruction_types::MultihartRecordOnlyReason::ConfiguredRecordOnly }
                    } else {
                        if rd == request.registers.address {
                            address_writes.insert(rd);
                        } else {
                            ordinary_writes.insert(rd);
                        }
                        if let Value::Address(offset) = values.0[rd as usize] {
                            MultihartComparisonEffect::RelocatedAddress {
                                symbol: super::DATA_SYMBOL.into(),
                                addend: offset as i64,
                            }
                        } else {
                            MultihartComparisonEffect::ComparableRegister
                        }
                    };
                    actual_effects.push(super::emitter::LocalEffect {
                        ordinal,
                        destination: Some(rd),
                        effect,
                    });
                }
                defined.insert((bank, rd));
            }
            if fragment
                .polls
                .iter()
                .any(|poll| poll.hart_id as usize == hart && poll.branch_ordinal == ordinal)
            {
                values.0[request.registers.poll as usize] = Value::Constant(1);
            }
            if let Some(retry) = fragment
                .retries
                .iter()
                .find(|retry| retry.hart_id as usize == hart && retry.branch_ordinal == ordinal)
            {
                values.0[retry.status_register as usize] = Value::Constant(0);
            }
        }
        let mut recorded = Vec::new();
        let mut recorded_dynamic = Vec::new();
        for (index, access) in fragment.local_accesses[hart].iter().enumerate() {
            if access.local_order != index as u32
                || (access.poll && access.write)
                || (access.invariant && !access.write)
            {
                return Err(invalid(
                    "local access identities or annotation directions are invalid",
                ));
            }
            if let Some(dynamic) = access.dynamic {
                recorded_dynamic.push((
                    access.ordinal,
                    dynamic.base_register,
                    dynamic.displacement,
                    dynamic.domain.minimum_offset,
                    dynamic.domain.maximum_offset,
                    dynamic.domain.step_bytes,
                    dynamic.envelope.start,
                    dynamic.envelope.end,
                    access.width_bytes,
                    access.write,
                    access.poll,
                    access.invariant,
                ));
            } else {
                recorded.push((
                    access.ordinal,
                    access.offset,
                    access.width_bytes,
                    access.write,
                    access.poll,
                ));
            }
        }
        if actual_accesses != recorded
            || actual_dynamic_accesses != recorded_dynamic
            || actual_effects != fragment.local_effects[hart]
            || reads != fragment.effects.memory_reads[hart]
            || writes != fragment.effects.memory_writes[hart]
            || invariant != fragment.effects.invariant_writes[hart]
            || ordinary_writes != fragment.effects.normal_register_writes[hart]
            || address_writes != fragment.effects.address_register_writes[hart]
            || temp_writes != fragment.effects.temp_clobbers[hart]
            || register_reads != fragment.effects.register_reads[hart]
        {
            return Err(invalid(format!(
                "hart {hart} declared effects differ from the actual typed instruction effects"
            )));
        }
    }
    validate_s07_known_image_random_flow(fragment, request, spec, &code, &states, &initial_image)?;
    validate_s07_known_image_iteration_spans(fragment, request, spec, &code)?;
    validate_sealed_b0_local_call_capsule_v23(fragment, request, spec, &code, &states)?;
    validate_sealed_b0_local_indirect_call_capsule_v31(fragment, request, spec, &code, &states)?;
    validate_emitted_integer_slot_contract(fragment, request, spec, &code, &states)?;
    if fragment.variant == "forward-diamond" {
        for hart in 0..2 {
            validate_forward_diamond(
                fragment,
                request,
                spec,
                hart,
                &code[hart],
                &labels[hart],
                &states[hart],
            )?;
        }
    }
    if fragment.variant == "bounded-loop" {
        for hart in 0..2 {
            validate_bounded_loop(fragment, request, hart, &code[hart], &labels[hart])?;
        }
    }
    if initial_writes[0].overlaps(&initial_writes[1]) {
        return Err(invalid("INIT writers overlap physical bytes"));
    }
    validate_sync_skeletons(fragment, request, &code, &states)?;
    validate_kind_structure(fragment, layout)?;
    validate_cross_hart_memory_order(fragment, request, &states)?;
    validate_extension_state(fragment, request, &code, &states, spec)?;
    validate_initialized_reads(fragment, layout, &initial_writes)?;
    validate_publication_progress(fragment, layout, &word_writers, &code, &states)?;
    if word_writers.len() != owned.len() {
        return Err(invalid(
            "reserved control words are missing their unique architectural stores",
        ));
    }
    Ok(())
}

/// A MUST_NOT_RETIRE role is accepted only as the middle node of the
/// emitter's explicit statically-skipped path. Rebuild that path from typed
/// source instructions and the final local-label map, then prove that the
/// node owns no ordinary register-write or memory-access record.
fn validate_must_not_retire_paths(
    fragment: &PairFragment,
    hart: usize,
    code: &[&RiscvInstruction],
    labels: &BTreeMap<&str, usize>,
) -> Result<(), FragmentValidationError> {
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("MUST_NOT_RETIRE validation has no role stream"))?;
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("MUST_NOT_RETIRE validation has no hart seal"))?;
    let sites = roles
        .iter()
        .enumerate()
        .filter_map(|(ordinal, role)| {
            (*role == FragmentInstructionRole::MustNotRetire).then_some(ordinal)
        })
        .collect::<BTreeSet<_>>();
    if sites.len() != seal.must_not_retire_paths.len() {
        return Err(invalid(format!(
            "hart {hart} has {} MUST_NOT_RETIRE source roles but {} explicit non-retiring paths",
            sites.len(),
            seal.must_not_retire_paths.len()
        )));
    }
    let local_effects = fragment
        .local_effects
        .get(hart)
        .ok_or_else(|| invalid("MUST_NOT_RETIRE validation has no local effects"))?;
    let local_accesses = fragment
        .local_accesses
        .get(hart)
        .ok_or_else(|| invalid("MUST_NOT_RETIRE validation has no local accesses"))?;
    let mut seen_sites = BTreeSet::new();
    let mut seen_guards = BTreeSet::new();
    for path in &seal.must_not_retire_paths {
        if path.guard_ordinal < seal.body_start
            || path.instruction_ordinal < seal.body_start
            || path.instruction_ordinal >= seal.body_end
            || path.guard_ordinal.checked_add(1) != Some(path.instruction_ordinal)
            || path.instruction_ordinal.checked_add(1) != Some(path.resume_ordinal)
            || path.resume_ordinal > seal.body_end
            || roles.get(path.guard_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
            || roles.get(path.instruction_ordinal)
                != Some(&FragmentInstructionRole::MustNotRetire)
            || !seen_sites.insert(path.instruction_ordinal)
            || !seen_guards.insert(path.guard_ordinal)
        {
            return Err(invalid(format!(
                "hart {hart} has a malformed or overlapping MUST_NOT_RETIRE path annotation"
            )));
        }
        let guard = code
            .get(path.guard_ordinal)
            .ok_or_else(|| invalid("MUST_NOT_RETIRE guard is outside the typed stream"))?;
        let target = match guard {
            RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch {
                mnemonic,
                rs1,
                rs2: Some(rs2),
                label,
            }) if mnemonic.eq_ignore_ascii_case("beq")
                && rs1.physical_index() == 0
                && rs2.physical_index() == 0 => labels.get(label.as_str()).copied(),
            _ => None,
        };
        if target != Some(path.resume_ordinal) {
            return Err(invalid(format!(
                "hart {hart} MUST_NOT_RETIRE node {} is not guarded by an immediate statically-taken beq x0,x0 to its resume ordinal",
                path.instruction_ordinal
            )));
        }
        if code
            .get(path.instruction_ordinal)
            .is_none_or(|instruction| !super::is_traceable(instruction))
        {
            return Err(invalid(format!(
                "hart {hart} MUST_NOT_RETIRE node {} is not a traceable instruction",
                path.instruction_ordinal
            )));
        }
        if local_effects
            .iter()
            .any(|effect| effect.ordinal == path.instruction_ordinal)
            || local_accesses
                .iter()
                .any(|access| access.ordinal == path.instruction_ordinal)
        {
            return Err(invalid(format!(
                "hart {hart} MUST_NOT_RETIRE node {} owns an ordinary register or memory effect",
                path.instruction_ordinal
            )));
        }
    }
    if seen_sites != sites {
        return Err(invalid(format!(
            "hart {hart} has an unannotated MUST_NOT_RETIRE role"
        )));
    }
    Ok(())
}

fn s07_positive_alu(
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    mnemonic: &str,
) -> bool {
    request.supports_instruction(mnemonic)
        && request.alu_ops.iter().any(|candidate| candidate == mnemonic)
        && spec.is_none_or(|spec| {
            spec.opcode_weights.get(mnemonic).copied().unwrap_or(1.0) > 0.0
        })
}

fn s07_amoor_suffix(width: u8, xlen: riscv_instruction_types::XLen) -> Option<&'static str> {
    match (width, xlen) {
        (1, _) => Some("b"),
        (2, _) => Some("h"),
        (4, _) => Some("w"),
        (8, riscv_instruction_types::XLen::X64) => Some("d"),
        _ => None,
    }
}

fn s07_width_has_supported_amoor(request: &FragmentProgramRequest, width: u8) -> bool {
    let Some(suffix) = s07_amoor_suffix(width, request.xlen) else {
        return false;
    };
    ["", ".aq", ".rl", ".aqrl"].into_iter().any(|ordering| {
        request.supports_instruction(&format!("amoor.{suffix}{ordering}"))
    })
}

fn s07_mnemonic(instruction: &RiscvInstruction) -> Option<&str> {
    instruction
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic())
}

fn s07_integer_sources(instruction: &RiscvInstruction) -> BTreeSet<u8> {
    instruction
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.register.bank == RegisterBank::Integer
                && matches!(
                    operand.usage,
                    RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                )
        })
        .map(|operand| operand.register.physical_number)
        .collect()
}

fn s07_last_assembly_immediate(instruction: &RiscvInstruction) -> Option<i64> {
    instruction
        .to_string()
        .split_once(' ')?
        .1
        .rsplit_once(',')?
        .1
        .trim()
        .parse()
        .ok()
}

/// Independently rebuild S07's optional random producer -> AMOOR -> consumer
/// relation from the sealed typed stream. The named span only locates the
/// candidate; the general stable-write checker independently certifies every
/// retained store against the initialized byte image.
fn validate_s07_known_image_random_flow(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
    initial_image: &BTreeMap<u64, u8>,
) -> Result<(), FragmentValidationError> {
    let s07 = fragment.kind == FragmentKind::StableUpdate
        && fragment.variant == "known-image-mirror";
    let spans = fragment
        .scene_spans
        .iter()
        .map(|hart_spans| {
            hart_spans
                .iter()
                .filter(|span| span.slot_id == S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let has_any_span = spans.iter().any(|hart_spans| !hart_spans.is_empty());
    if !s07 {
        if has_any_span {
            return Err(invalid(
                "the S07 known-image random-flow span appears in another scene",
            ));
        }
        return Ok(());
    }

    let base = request.layout.shared_rw_base;
    let word = if request.xlen == riscv_instruction_types::XLen::X64 {
        8
    } else {
        4
    };
    let body_length = spec.map(|spec| spec.body_length).unwrap_or_else(|| {
        usize::try_from(request.body_length_range.max).unwrap_or(usize::MAX)
    });
    let descriptor_matches = spec.is_none_or(|spec| {
        spec.kind == FragmentKind::StableUpdate
            && spec.variant == "known-image-mirror"
            && spec.rng_scheme.uses_isolated_v7_behavior()
            && spec.body_length > 0
    });
    let request_matches = request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
        && request.rng_scheme.uses_isolated_v7_behavior();
    let alu_domain_matches = s07_positive_alu(request, spec, "addi")
        && s07_positive_alu(request, spec, "andi");
    let atomic_widths = &request.amo_width_bytes_domain;
    for hart in 0..2 {
        if spans[hart].len() > 1 {
            return Err(invalid(format!(
                "S07 hart {hart} has duplicate known-image random-flow spans",
            )));
        }
        let should_emit = spec.is_some()
            && descriptor_matches
            && request_matches
            && alu_domain_matches
            && !atomic_widths.is_empty()
            && (0..body_length).any(|step| {
                let width = atomic_widths[(step + hart) % atomic_widths.len()];
                width <= word && s07_width_has_supported_amoor(request, width)
            });
        let Some(span) = spans[hart].first().copied() else {
            if should_emit {
                return Err(invalid(format!(
                    "eligible S07 hart {hart} omitted its sealed random producer/AMO/consumer chain",
                )));
            }
            continue;
        };
        if !descriptor_matches
            || !request_matches
            || !alu_domain_matches
            || !atomic_widths
                .iter()
                .any(|width| *width <= word && s07_width_has_supported_amoor(request, *width))
        {
            return Err(invalid(format!(
                "S07 hart {hart} has a random-flow span outside the request and descriptor gate",
            )));
        }
        let seal = &fragment.seals[hart];
        let start = span.first_ordinal;
        let end = span.end_ordinal;
        if start >= end
            || start < seal.body_start
            || end > seal.body_end
            || end > code[hart].len()
            || fragment.instruction_roles[hart].len() != code[hart].len()
        {
            return Err(invalid(format!(
                "S07 hart {hart} random-flow span escapes its sealed BODY",
            )));
        }
        let roles = &fragment.instruction_roles[hart][start..end];
        let random_sites = (start..end)
            .filter(|ordinal| roles[ordinal - start] == FragmentInstructionRole::RandomBody)
            .collect::<Vec<_>>();
        if random_sites.len() != 2 {
            return Err(invalid(format!(
                "S07 hart {hart} random-flow span must contain exactly one producer and one consumer",
            )));
        }
        let producer = random_sites[0];
        let consumer = random_sites[1];
        let value_register = request.registers.value;
        let result_register = request.registers.result;
        let accumulator_register = request.registers.accumulator;
        let address_register = request.registers.address;
        if producer != start + 1
            || consumer + 1 != end
            || roles[0] != FragmentInstructionRole::RequiredStep
            || !matches!(
                code[hart][start],
                RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { rd, .. })
                    if rd.physical_index() == value_register
            )
            || s07_mnemonic(code[hart][producer]) != Some("addi")
            || integer_destination(code[hart][producer]) != Some(value_register)
            || !s07_integer_sources(code[hart][producer]).contains(&value_register)
            || !matches!(
                code[hart][producer + 1],
                instruction if s07_mnemonic(instruction) == Some("andi")
                    && integer_destination(instruction) == Some(accumulator_register)
                    && s07_integer_sources(instruction).contains(&value_register)
                    && s07_last_assembly_immediate(instruction) == Some(1)
            )
            || s07_mnemonic(code[hart][consumer]) != Some("addi")
            || integer_destination(code[hart][consumer]) != Some(accumulator_register)
            || !s07_integer_sources(code[hart][consumer]).contains(&result_register)
        {
            return Err(invalid(format!(
                "S07 hart {hart} random-flow stream is not the certified producer -> mask -> AMO result consumer shape",
            )));
        }

        let target = consumer - 1;
        let target_instruction = code[hart][target];
        let Some(target_metadata) = target_instruction.instruction_metadata() else {
            return Err(invalid(format!(
                "S07 hart {hart} random-flow target has no typed instruction metadata",
            )));
        };
        let target_mnemonic = target_metadata.mnemonic();
        let target_semantics = target_metadata.concurrency_semantics();
        let target_width = target_instruction
            .memory_operands()
            .first()
            .and_then(|memory| match memory.access {
                RuntimeMemoryAccess::Fixed { bytes } => u8::try_from(bytes).ok(),
                _ => None,
            });
        let body_loads_before_target = fragment.local_accesses[hart]
            .iter()
            .filter(|access| {
                access.ordinal >= seal.body_start
                    && access.ordinal < target
                    && !access.write
                    && !access.poll
                    && access.offset >= base
                    && access.offset < base + u64::from(word)
                    && code[hart][access.ordinal]
                        .instruction_metadata()
                        .and_then(|metadata| metadata.concurrency_semantics())
                        .is_some_and(|semantics| {
                            semantics.class == MemoryConcurrencyClass::PlainLoad
                        })
            })
            .count();
        let selected_atomic_width = body_loads_before_target.checked_sub(1).and_then(|step| {
            (!atomic_widths.is_empty())
                .then(|| atomic_widths[(step + hart) % atomic_widths.len()])
        });
        let target_base = target_instruction
            .memory_operands()
            .first()
            .and_then(|memory| memory.base_register.as_ref())
            .map(|register| register.register.physical_number);
        let accesses = fragment.local_accesses[hart]
            .iter()
            .filter(|access| access.ordinal == target)
            .collect::<Vec<_>>();
        let atomic_read = accesses
            .iter()
            .filter(|access| !access.write && !access.poll)
            .count();
        let atomic_write = accesses
            .iter()
            .filter(|access| access.write && access.invariant && !access.poll)
            .count();
        let target_address = states[hart]
            .get(target)
            .and_then(|state| state.memory_address(target_instruction));
        let operand_value = states[hart]
            .get(target)
            .map(|state| state.0[accumulator_register as usize]);
        let initialized_value = target_width
            .and_then(|width| image_value(initial_image, base, width));
        let expected_suffix = target_width.and_then(|width| s07_amoor_suffix(width, request.xlen));
        let exact_amoor = expected_suffix.is_some_and(|suffix| {
            target_mnemonic.starts_with(&format!("amoor.{suffix}"))
                && request.supports_instruction(target_mnemonic)
        });
        let target_is_amoor = target_semantics.is_some_and(|semantics| {
            semantics.class == MemoryConcurrencyClass::AtomicRmw
                && semantics.atomic_operation == Some(AtomicOperationKind::Or)
        });
        if !exact_amoor
            || !target_is_amoor
            || target_width.is_none_or(|width| width > word)
            || target_width.is_none_or(|width| !atomic_widths.contains(&width))
            || target_width != selected_atomic_width
            || target_base != Some(address_register)
            || target_address != Some(base)
            || !s07_integer_sources(target_instruction).contains(&accumulator_register)
            || integer_destination(target_instruction) != Some(result_register)
            || operand_value.is_none_or(|value| !matches!(value, Value::Constant(0 | 1)))
            || initialized_value.is_none_or(|value| value & 1 == 0)
            || atomic_read != 1
            || atomic_write != 1
            || accesses.len() != 2
            || roles[target - start] != FragmentInstructionRole::RequiredStep
            || !s07_positive_alu(request, spec, "addi")
            || !s07_positive_alu(request, spec, "andi")
        {
            return Err(invalid(format!(
                "S07 hart {hart} random AMOOR does not consume a 0/1 producer on odd K or lacks its exact shared-image read/write event",
            )));
        }

        let mut saw_address_label = false;
        let mut saw_address_addi = false;
        for ordinal in (producer + 2)..target {
            let instruction = code[hart][ordinal];
            if matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress { rd, label })
                    if rd.physical_index() == address_register
                        && label == super::emitter::DATA_SYMBOL
            ) {
                saw_address_label = true;
                continue;
            }
            if s07_mnemonic(instruction) == Some("addi")
                && integer_destination(instruction) == Some(address_register)
                && s07_integer_sources(instruction).contains(&address_register)
            {
                saw_address_addi = true;
                continue;
            }
            return Err(invalid(format!(
                "S07 hart {hart} random-flow span contains an unapproved instruction around its target",
            )));
        }
        if !saw_address_label || !saw_address_addi {
            return Err(invalid(format!(
                "S07 hart {hart} random-flow target lacks a sealed shared-image address construction",
            )));
        }
    }
    Ok(())
}

/// Validate complete S07 per-iteration spans used by the dedicated reducer.
/// Spans are additive evidence: the ordinary S07 validator still proves the
/// shared image and every AMO result independently.
fn validate_s07_known_image_iteration_spans(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    code: &[Vec<&RiscvInstruction>],
) -> Result<(), FragmentValidationError> {
    let is_s07 = fragment.kind == FragmentKind::StableUpdate
        && fragment.variant == "known-image-mirror";
    let mut spans_by_hart = Vec::with_capacity(fragment.scene_spans.len());
    for hart_spans in &fragment.scene_spans {
        let mut spans = hart_spans
            .iter()
            .filter(|span| span.slot_id.starts_with(S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX))
            .collect::<Vec<_>>();
        spans.sort_by_key(|span| span.first_ordinal);
        spans_by_hart.push(spans);
    }
    let has_any_span = spans_by_hart.iter().any(|spans| !spans.is_empty());
    if !is_s07 {
        if has_any_span {
            return Err(invalid(
                "S07 known-image iteration spans appear in another fragment shape",
            ));
        }
        return Ok(());
    }
    let body_length = spec.map(|spec| spec.body_length).unwrap_or(0);
    let should_track = request.randomization == super::spec::FragmentRandomization::On
        && request.rng_scheme.uses_isolated_v7_behavior()
        && body_length > 0;
    if !should_track {
        if has_any_span {
            return Err(invalid(
                "S07 known-image iteration spans appear outside the randomized V7+ slot",
            ));
        }
        return Ok(());
    }
    if !has_any_span {
        // Existing serialized scenes may predate the additive iteration
        // evidence. New reduction candidates must carry the evidence and the
        // reducer separately rejects a span-less original.
        if request.s07_known_image_reduction.is_some() {
            return Err(invalid(
                "S07 reduction candidate lacks complete known-image iteration spans",
            ));
        }
        return Ok(());
    }
    if fragment.seals.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.local_accesses.len() != 2
        || code.len() != 2
        || spans_by_hart.len() != 2
    {
        return Err(invalid(
            "S07 known-image iteration spans require two complete hart streams",
        ));
    }
    let base = request.layout.shared_rw_base;
    let word = if request.xlen == riscv_instruction_types::XLen::X64 {
        8
    } else {
        4
    };
    for hart in 0..2usize {
        let seal = &fragment.seals[hart];
        let roles = &fragment.instruction_roles[hart];
        let spans = &spans_by_hart[hart];
        if spans.len() != body_length {
            return Err(invalid(format!(
                "S07 h{hart} has {} iteration spans for body length {body_length}",
                spans.len()
            )));
        }
        let mut expected_first = seal.body_start;
        for (step, span) in spans.iter().enumerate() {
            if span.slot_id
                != format!("{S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX}h{hart}-i{step}")
                || span.first_ordinal != expected_first
                || span.first_ordinal >= span.end_ordinal
                || span.end_ordinal > seal.body_end
                || span.end_ordinal > roles.len()
            {
                return Err(invalid(format!(
                    "S07 h{hart} iteration {step} has a malformed sealed boundary"
                )));
            }
            expected_first = span.end_ordinal;
            let mut events = fragment.local_accesses[hart]
                .iter()
                .filter(|access| {
                    !access.poll
                        && span.first_ordinal <= access.ordinal
                        && access.ordinal < span.end_ordinal
                })
                .collect::<Vec<_>>();
            events.sort_by_key(|access| access.local_order);
            let needs_amo = !request.amo_width_bytes_domain.is_empty();
            if events.len() != if needs_amo { 4 } else { 2 } {
                return Err(invalid(format!(
                    "S07 h{hart} iteration {step} does not contain one mirror access and one complete AMO event"
                )));
            }
            let mirror_load = events[0];
            let mirror_store = events[1];
            if mirror_load.write
                || mirror_load.invariant
                || mirror_store.ordinal != mirror_load.ordinal + 1
                || !mirror_store.write
                || !mirror_store.invariant
                || mirror_store.offset != mirror_load.offset
                || mirror_store.width_bytes != mirror_load.width_bytes
                || !spec.is_some_and(|spec| {
                    spec.access_widths.contains(&mirror_load.width_bytes)
                })
                || mirror_load.width_bytes == 0
                || mirror_load.offset < base
                || mirror_load
                    .offset
                    .checked_add(u64::from(mirror_load.width_bytes))
                    .is_none_or(|end| end > base + u64::from(word))
            {
                return Err(invalid(format!(
                    "S07 h{hart} iteration {step} does not preserve its exact shared-byte mirror"
                )));
            }
            if needs_amo {
                let amo_read = events[2];
                let amo_write = events[3];
                let expected_width = request.amo_width_bytes_domain
                    [(step + hart) % request.amo_width_bytes_domain.len()];
                let atomic = code[hart]
                    .get(amo_read.ordinal)
                    .and_then(|instruction| instruction.instruction_metadata())
                    .and_then(|metadata| metadata.concurrency_semantics())
                    .is_some_and(|semantics| {
                        semantics.class == MemoryConcurrencyClass::AtomicRmw
                    });
                if amo_read.write
                    || amo_read.invariant
                    || amo_write.ordinal != amo_read.ordinal
                    || amo_write.write == false
                    || !amo_write.invariant
                    || amo_read.offset != base
                    || amo_write.offset != base
                    || amo_read.width_bytes != expected_width
                    || amo_write.width_bytes != expected_width
                    || expected_width > word
                    || !atomic
                    || roles.get(amo_read.ordinal)
                        != Some(&FragmentInstructionRole::RequiredStep)
                {
                    return Err(invalid(format!(
                        "S07 h{hart} iteration {step} lacks its exact invariant AMO read/write event"
                    )));
                }
            }
        }
        if expected_first > seal.body_end {
            return Err(invalid(format!(
                "S07 h{hart} iteration spans escape the sealed BODY"
            )));
        }
    }
    Ok(())
}

fn v23_local_call_alu_domain(
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
) -> BTreeSet<String> {
    request
        .alu_ops
        .iter()
        .filter(|mnemonic| request.supports_instruction(mnemonic))
        .filter(|mnemonic| {
            integer_alu_shape(mnemonic, request.xlen)
                .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
        })
        .filter(|mnemonic| {
            crate::march_util::lookup_instruction_metadata(mnemonic)
                .is_some_and(|metadata| !metadata.is_compressed_encoding())
        })
        .filter(|mnemonic| {
            spec.is_none_or(|spec| {
                spec.opcode_weights.get(*mnemonic).copied().unwrap_or(1.0) > 0.0
            })
        })
        .cloned()
        .collect()
}

fn v23_local_call_link_temporaries(request: &FragmentProgramRequest) -> Vec<u8> {
    let fixed_temporaries = request.registers.temporaries();
    let ordinary = request.registers.ordinary();
    request
        .temp_registers
        .iter()
        .filter(|register| {
            request.record_only_registers.contains(*register)
                && !fixed_temporaries.contains(register)
                && !matches!(*register, 1 | 2 | 5)
                && !ordinary.contains(register)
                && !request.writable_registers.contains(*register)
                && !request.common_registers.contains(*register)
        })
        .collect()
}

/// Rebuild the V23 B0 local CFG from the final typed per-hart instruction
/// streams. Its six sites are exactly: skip, one ordinary callee ALU result,
/// TEMP-based return, direct call, ordinary caller consumer, and TEMP cleanup.
/// The two relative JAL displacements are valid only because the sealed span
/// contains six adjacent four-byte instructions under `.option norvc`.
fn validate_sealed_b0_local_call_capsule_v23(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let spans_by_hart = fragment
        .scene_spans
        .iter()
        .map(|spans| {
            spans
                .iter()
                .filter(|span| span.slot_id == REG_LOCAL_CALL_V23_SPAN_ID)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let any_span = spans_by_hart.iter().any(|spans| !spans.is_empty());
    let descriptor_gate = spec.is_none_or(|spec| {
        spec.kind == FragmentKind::Reg
            && spec.variant == "register-chain"
            && spec.rng_scheme.uses_isolated_v23_behavior()
            && spec.body_length > 0
    });
    let request_gate = fragment.kind == FragmentKind::Reg
        && fragment.variant == "register-chain"
        && request.rng_scheme.uses_isolated_v23_behavior()
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0;
    let emit_required = descriptor_gate
        && request_gate
        && !v23_local_call_alu_domain(request, spec).is_empty()
        && !v23_local_call_link_temporaries(request).is_empty();

    if !any_span {
        if spec.is_some() && emit_required {
            return Err(invalid(
                "eligible V23 register-chain omitted its sealed local-call capsule",
            ));
        }
        return Ok(());
    }
    if !descriptor_gate
        || !request_gate
        || v23_local_call_alu_domain(request, spec).is_empty()
        || v23_local_call_link_temporaries(request).is_empty()
        || fragment.system.is_some()
        || !request.execution_profile.admits_poll()
        || code.len() != 2
        || states.len() != 2
        || spans_by_hart.len() != 2
    {
        return Err(invalid(
            "V23 local-call capsule is outside the positive-budget B0 TEMP/ALU profile",
        ));
    }

    let eligible_opcodes = v23_local_call_alu_domain(request, spec);
    let allowed_link_temporaries = v23_local_call_link_temporaries(request);
    for hart in 0..2 {
        let [span] = spans_by_hart[hart].as_slice() else {
            return Err(invalid(format!(
                "V23 register-chain hart {hart} must contain exactly one local-call span"
            )));
        };
        let seal = &fragment.seals[hart];
        let start = span.first_ordinal;
        let end = span.end_ordinal;
        if end.checked_sub(start) != Some(6)
            || start < seal.body_start
            || end > seal.body_end
            || end > code[hart].len()
            || fragment.instruction_roles[hart].len() != code[hart].len()
        {
            return Err(invalid(format!(
                "V23 local-call span for hart {hart} is not six sites wholly inside BODY"
            )));
        }

        // Scene spans count architectural ordinals, so also prove there is no
        // pseudo label/directive interleaved between the relative jump sites.
        let raw_traceable_indices = fragment.code[hart]
            .iter()
            .enumerate()
            .filter_map(|(index, instruction)| super::is_traceable(instruction).then_some(index))
            .collect::<Vec<_>>();
        let raw_start = *raw_traceable_indices
            .get(start)
            .ok_or_else(|| invalid("V23 local-call span has no first raw instruction"))?;
        let raw_last = *raw_traceable_indices
            .get(end - 1)
            .ok_or_else(|| invalid("V23 local-call span has no final raw instruction"))?;
        if raw_last - raw_start + 1 != 6 {
            return Err(invalid(
                "V23 local-call instructions are not adjacent in the sealed source stream",
            ));
        }

        let sites = &code[hart][start..end];
        let link = integer_destination(sites[3]).ok_or_else(|| {
            invalid("V23 local JAL call does not expose one link destination")
        })?;
        let integer_sources = |instruction: &RiscvInstruction| {
            instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<Vec<_>>()
        };
        let site_mnemonic = |instruction: &RiscvInstruction, expected: &str| {
            instruction
                .instruction_metadata()
                .is_some_and(|metadata| metadata.mnemonic() == expected)
        };
        // JAL's immediate is PC-relative and the instruction encoder emits
        // the canonical `. + offset` spelling. Bind the capsule to its typed
        // destination and decoded immediate instead of comparing assembly
        // text, which can differ while describing the same fixed edge.
        if !site_mnemonic(sites[0], "jal")
            || integer_destination(sites[0]) != Some(0)
            || rendered_last_immediate_value(sites[0]) != Some(12)
            || sites[2].instruction_metadata().is_none_or(|metadata| {
                metadata.mnemonic() != "jalr" || !metadata.has_control_flow()
            })
            || integer_destination(sites[2]) != Some(0)
            || integer_sources(sites[2]) != vec![link]
            || rendered_last_immediate_value(sites[2]) != Some(0)
            || sites[4].instruction_metadata().is_none_or(|metadata| {
                metadata.has_control_flow()
                    || metadata.reads_csr()
                    || metadata.writes_csr()
                    || metadata.touches_floating_point()
                    || metadata.touches_vector_registers()
            })
        {
            return Err(invalid(
                "V23 local-call skip/return/caller locations do not match the sealed single-callee layout",
            ));
        }

        if !allowed_link_temporaries.contains(&link)
            || !site_mnemonic(sites[3], "jal")
            || integer_destination(sites[3]) != Some(link)
            || rendered_last_immediate_value(sites[3]) != Some(-8)
            || sites[5].to_string() != format!("addi x{link}, x0, 0")
            || !matches!(link, 6..=31)
        {
            return Err(invalid(
                "V23 JAL/JALR link must use an extra registered TEMP and return/cleanup at its fixed sites",
            ));
        }

        // Reconstruct the sealed local CFG in bytes relative to the capsule.
        // The complete option scope disables compression/relaxation, and the
        // six-site check below requires six ordinary 32-bit instructions.
        // Thus these offsets describe the final typed stream independently of
        // where the linker places the enclosing fragment. The only link write
        // is the direct JAL's PC+4 value; JALR reads that same TEMP with zero
        // displacement, so its target set is the singleton caller consumer.
        let local_pc = |relative_site: usize| {
            relative_site
                .checked_mul(4)
                .and_then(|offset| u64::try_from(offset).ok())
                .ok_or_else(|| invalid("V23 local-call byte offset overflowed"))
        };
        let skip_pc = local_pc(0)?;
        let callee_pc = local_pc(1)?;
        let return_pc = local_pc(2)?;
        let call_pc = local_pc(3)?;
        let caller_consumer_pc = local_pc(4)?;
        let cleanup_pc = local_pc(5)?;
        let capsule_fallthrough_pc = local_pc(6)?;
        let skip_target = skip_pc
            .checked_add(12)
            .ok_or_else(|| invalid("V23 skip target overflowed"))?;
        let call_target = call_pc
            .checked_sub(8)
            .ok_or_else(|| invalid("V23 call target underflowed"))?;
        let call_return_address = call_pc
            .checked_add(4)
            .ok_or_else(|| invalid("V23 call return address overflowed"))?;
        let callee_end_pc = callee_pc
            .checked_add(4)
            .ok_or_else(|| invalid("V23 callee range overflowed"))?;
        let indirect_target_set = BTreeSet::from([call_return_address]);
        let caller_target_set = BTreeSet::from([caller_consumer_pc]);
        let ordinal_for_local_pc = |pc: u64| {
            if pc % 4 != 0 {
                return Err(invalid("V23 local control target is not instruction aligned"));
            }
            start
                .checked_add(usize::try_from(pc / 4).map_err(|_| {
                    invalid("V23 local control target ordinal is out of range")
                })?)
                .ok_or_else(|| invalid("V23 local control target ordinal overflowed"))
        };
        let skip_target_ordinal = ordinal_for_local_pc(skip_target)?;
        let callee_target_ordinal = ordinal_for_local_pc(call_target)?;
        let indirect_target_ordinals = indirect_target_set
            .iter()
            .copied()
            .map(ordinal_for_local_pc)
            .collect::<Result<BTreeSet<_>, _>>()?;
        let caller_target_ordinals = caller_target_set
            .iter()
            .copied()
            .map(ordinal_for_local_pc)
            .collect::<Result<BTreeSet<_>, _>>()?;
        if skip_target != call_pc
            || call_target != callee_pc
            || return_pc != callee_end_pc
            || call_return_address != caller_consumer_pc
            || cleanup_pc.checked_add(4) != Some(capsule_fallthrough_pc)
            || skip_target_ordinal != start + 3
            || callee_target_ordinal != start + 1
            || indirect_target_ordinals != caller_target_ordinals
            || indirect_target_ordinals.len() != 1
            || indirect_target_ordinals
                .iter()
                .any(|target| !(start..end).contains(target)
                    || *target < seal.body_start
                    || *target >= seal.end)
        {
            return Err(invalid(
                "V23 reconstructed skip/call/return target set escapes its callee, caller consumer, or sealed BODY",
            ));
        }

        // Every normal in-stream edge is now accounted for: entry skips to
        // the call, the direct call enters the one-instruction callee, and
        // its JALR returns to the consumer. The whole-stream control-flow
        // check below forbids any other branch/jump, so the consumer, TEMP
        // cleanup, and remaining sealed stream fall through to DONE.
        let expected_roles = [
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RandomBody,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RandomBody,
            FragmentInstructionRole::RequiredStep,
        ];
        if fragment.instruction_roles[hart][start..end] != expected_roles {
            return Err(invalid(
                "V23 local-call instructions have an unexpected normal/randomized lifecycle role",
            ));
        }
        let callee = sites[1];
        let consumer = sites[4];
        for instruction in [callee, consumer] {
            let mnemonic = instruction
                .instruction_metadata()
                .map(|metadata| metadata.mnemonic())
                .ok_or_else(|| invalid("V23 callee or consumer has no typed catalog identity"))?;
            if !eligible_opcodes.contains(mnemonic)
                || !is_randomized_gpr_alu(instruction, request)
                || !instruction.memory_operands().is_empty()
            {
                return Err(invalid(
                    "V23 callee and consumer must be request-supported, positive-weight single GPR ALU instructions",
                ));
            }
        }

        let ordinary = request.registers.ordinary();
        let producer_destination = integer_destination(callee).ok_or_else(|| {
            invalid("V23 callee producer does not write an ordinary GPR result")
        })?;
        let consumer_destination = integer_destination(consumer).ok_or_else(|| {
            invalid("V23 caller consumer does not write an ordinary GPR result")
        })?;
        let producer_sources = integer_sources(callee);
        let consumer_sources = integer_sources(consumer);
        if !ordinary.contains(&producer_destination)
            || !ordinary.contains(&consumer_destination)
            || producer_sources.is_empty()
            || producer_sources.iter().any(|register| !ordinary.contains(register))
            || !consumer_sources.contains(&producer_destination)
            || consumer_sources.iter().any(|register| !ordinary.contains(register))
        {
            return Err(invalid(
                "V23 callee result must flow through ordinary GPR data into the caller consumer",
            ));
        }

        let body_entry = states[hart]
            .get(seal.body_start)
            .ok_or_else(|| invalid("V23 local-call BODY entry has no abstract state"))?;
        let before_producer = states[hart]
            .get(start + 1)
            .ok_or_else(|| invalid("V23 callee producer has no abstract input state"))?;
        let after_producer = states[hart]
            .get(start + 2)
            .ok_or_else(|| invalid("V23 callee producer has no abstract output state"))?;
        let before_consumer = states[hart]
            .get(start + 4)
            .ok_or_else(|| invalid("V23 caller consumer has no abstract input state"))?;
        let after_capsule = states[hart]
            .get(end)
            .ok_or_else(|| invalid("V23 link cleanup is not followed by a sealed exit"))?;
        if body_entry.0[link as usize] != Value::Constant(0)
            || before_producer
                .knowledge(producer_sources[0])
                != RegisterKnowledge::DeterministicUnknown
            || after_producer.knowledge(producer_destination)
                != RegisterKnowledge::DeterministicUnknown
            || after_producer.version(producer_destination).version
                != before_producer.version(producer_destination).version + 1
            || before_consumer.version(producer_destination)
                != after_producer.version(producer_destination)
            || !consumer_sources.contains(&producer_destination)
            || after_capsule.0[link as usize] != Value::Constant(0)
        {
            return Err(invalid(
                "V23 local-call result version is not consumed exactly and link TEMP is not restored",
            ));
        }

        let mut expected_control_sites = BTreeSet::from([start, start + 2, start + 3]);
        if let Some(indirect_span) = fragment.scene_spans[hart]
            .iter()
            .find(|span| span.slot_id == REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID)
        {
            if indirect_span.end_ordinal.checked_sub(indirect_span.first_ordinal) != Some(9) {
                return Err(invalid("V31 indirect-call span has an invalid sealed length"));
            }
            expected_control_sites.extend([
                indirect_span.first_ordinal,
                indirect_span.first_ordinal + 2,
                indirect_span.first_ordinal + 5,
            ]);
        }
        // Only the sealed BODY belongs to this capsule's local-CFG contract.
        // READY/DONE protocol polls are separately certified fixed control
        // flow and can contain catalog-backed branches; scanning the complete
        // fragment incorrectly attributes those lifecycle branches to the
        // B0 randomized body.
        let body = code[hart]
            .get(seal.body_start..seal.body_end)
            .ok_or_else(|| invalid("V23 register-chain BODY bounds are invalid"))?;
        for (relative_ordinal, instruction) in body.iter().enumerate() {
            let ordinal = seal.body_start + relative_ordinal;
            if instruction
                .instruction_metadata()
                .is_some_and(|metadata| metadata.has_control_flow())
                && !expected_control_sites.contains(&ordinal)
            {
                return Err(invalid(
                    "V23 register-chain contains a control-flow instruction outside its single local call",
                ));
            }
        }

        let mut link_initializers = 0usize;
        for (ordinal, instruction) in code[hart].iter().enumerate() {
            for operand in instruction.register_operands().into_iter().filter(|operand| {
                operand.register.bank == RegisterBank::Integer
                    && operand.register.physical_number == link
            }) {
                let allowed = if ordinal < seal.body_start {
                    matches!(
                        instruction,
                        RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                            rd,
                            immediate,
                            ..
                        }) if rd.to_string() == format!("x{link}")
                            && immediate.as_i64() == 0
                            && operand.usage == RuntimeOperandUsage::Destination
                    )
                } else if ordinal == start + 2 {
                    operand.usage == RuntimeOperandUsage::Source
                } else if ordinal == start + 3 || ordinal == start + 5 {
                    operand.usage == RuntimeOperandUsage::Destination
                } else {
                    false
                };
                if !allowed {
                    return Err(invalid(
                        "V23 link TEMP leaks into ordinary data, an address, store data, or a non-capsule instruction",
                    ));
                }
                if ordinal < seal.body_start {
                    link_initializers += 1;
                }
            }
            if (start..end).contains(&ordinal)
                && (instruction
                    .instruction_metadata()
                    .is_none_or(|metadata| metadata.is_compressed_encoding())
                    || instruction
                    .register_operands()
                    .iter()
                    .any(|operand| {
                        operand.register.bank == RegisterBank::Integer
                            && operand.register.physical_number == 2
                    })
                    || !instruction.memory_operands().is_empty())
            {
                return Err(invalid(
                    "V23 local-call capsule must leave stack and data memory untouched",
                ));
            }
        }
        if link_initializers != 1
            || ![start + 3, start + 5].into_iter().all(|ordinal| {
                fragment.local_effects[hart].iter().any(|effect| {
                    effect.ordinal == ordinal
                        && effect.destination == Some(link)
                        && matches!(
                            effect.effect,
                            MultihartComparisonEffect::RecordOnlyRegister {
                                reason: riscv_instruction_types::MultihartRecordOnlyReason::ConfiguredRecordOnly
                            }
                        )
                })
            })
        {
            return Err(invalid(
                "V23 link JAL and cleanup writes must remain in the configured record-only TEMP set",
            ));
        }
    }
    Ok(())
}

/// Rebuild the V31 local-indirect-call CFG from final typed instruction
/// objects. The only computed target is AUIPC-PC minus eight, which must be
/// the single ALU callee in the same nine-site, fixed-width capsule.
fn validate_sealed_b0_local_indirect_call_capsule_v31(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let spans_by_hart = fragment
        .scene_spans
        .iter()
        .map(|spans| {
            spans
                .iter()
                .filter(|span| span.slot_id == REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let any_span = spans_by_hart.iter().any(|spans| !spans.is_empty());
    let descriptor_gate = spec.is_none_or(|spec| {
        spec.kind == FragmentKind::Reg
            && spec.variant == "register-chain"
            && spec.rng_scheme.uses_isolated_v31_behavior()
            && spec.body_length > 0
    });
    let request_gate = fragment.kind == FragmentKind::Reg
        && fragment.variant == "register-chain"
        && request.rng_scheme.uses_isolated_v31_behavior()
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
        && request.capabilities.local_indirect_call
        && request.execution_profile.admits_poll()
        && request.supports_instruction("jalr")
        && request.supports_instruction("auipc")
        && request.supports_instruction("addi");
    let operation_domain = v23_local_call_alu_domain(request, spec);
    let extra_temps = v23_local_call_link_temporaries(request);
    let emit_required = descriptor_gate
        && request_gate
        && !operation_domain.is_empty()
        // V23's direct local-call capsule is cumulative and consumes one of
        // these extra TEMPs whenever this same ALU domain is available.
        && extra_temps.len() >= 3;

    if !any_span {
        if spec.is_some() && emit_required {
            return Err(invalid(
                "eligible V31 register-chain omitted its sealed local indirect-call capsule",
            ));
        }
        return Ok(());
    }
    if !descriptor_gate
        || !request_gate
        || operation_domain.is_empty()
        || fragment.system.is_some()
        || code.len() != 2
        || states.len() != 2
        || spans_by_hart.len() != 2
    {
        return Err(invalid(
            "V31 indirect-call capsule is outside the capability-gated positive-budget B0 profile",
        ));
    }

    for hart in 0..2 {
        let [span] = spans_by_hart[hart].as_slice() else {
            return Err(invalid(format!(
                "V31 register-chain hart {hart} must contain exactly one indirect-call span"
            )));
        };
        let seal = &fragment.seals[hart];
        let start = span.first_ordinal;
        let end = span.end_ordinal;
        if end.checked_sub(start) != Some(9)
            || start < seal.body_start
            || end > seal.body_end
            || end > code[hart].len()
            || fragment.instruction_roles[hart].len() != code[hart].len()
        {
            return Err(invalid(format!(
                "V31 local indirect-call span for hart {hart} is not nine sites wholly inside BODY"
            )));
        }
        let raw_indices = fragment.code[hart]
            .iter()
            .enumerate()
            .filter_map(|(index, instruction)| {
                super::is_traceable(instruction).then_some(index)
            })
            .collect::<Vec<_>>();
        let raw_start = *raw_indices
            .get(start)
            .ok_or_else(|| invalid("V31 indirect-call span has no first raw instruction"))?;
        let raw_last = *raw_indices
            .get(end - 1)
            .ok_or_else(|| invalid("V31 indirect-call span has no last raw instruction"))?;
        if raw_last - raw_start + 1 != 9 {
            return Err(invalid(
                "V31 indirect-call instructions are not adjacent in the sealed source stream",
            ));
        }

        let sites = &code[hart][start..end];
        if !sites[0]
            .instruction_metadata()
            .is_some_and(|metadata| metadata.mnemonic() == "jal")
            || integer_destination(sites[0]) != Some(0)
            || rendered_last_immediate_value(sites[0]) != Some(12)
            || sites[1]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.has_control_flow())
            || sites[2]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.mnemonic() != "jalr")
            || sites[3]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.mnemonic() != "auipc")
            || sites[4]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.mnemonic() != "addi")
            || sites[5]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.mnemonic() != "jalr")
            || sites[6]
                .instruction_metadata()
                .is_none_or(|metadata| metadata.has_control_flow())
        {
            return Err(invalid(
                "V31 local indirect-call instruction sites do not match the fixed capsule layout",
            ));
        }
        let target = integer_destination(sites[3])
            .ok_or_else(|| invalid("V31 AUIPC has no unique target TEMP destination"))?;
        let link = integer_destination(sites[5])
            .ok_or_else(|| invalid("V31 JALR has no unique link TEMP destination"))?;
        if target == link
            || !extra_temps.contains(&target)
            || !extra_temps.contains(&link)
            || !matches!(target, 6..=31)
            || !matches!(link, 6..=31)
            || sites[2].to_string() != format!("jalr x0, 0(x{link})")
            || sites[3].to_string() != format!("auipc x{target}, 0")
            || sites[4].to_string() != format!("addi x{target}, x{target}, -8")
            || sites[5].to_string() != format!("jalr x{link}, 0(x{target})")
            || sites[7].to_string() != format!("addi x{target}, x0, 0")
            || sites[8].to_string() != format!("addi x{link}, x0, 0")
        {
            return Err(invalid(
                "V31 AUIPC/ADDI/JALR target and link registers must use distinct registered record-only TEMPs",
            ));
        }
        if sites.iter().any(|instruction| {
            instruction
                .instruction_metadata()
                .is_none_or(|metadata| metadata.is_compressed_encoding())
                || instruction
                    .register_operands()
                    .iter()
                    .any(|operand| {
                        operand.register.bank == RegisterBank::Integer
                            && operand.register.physical_number == 2
                    })
                || !instruction.memory_operands().is_empty()
        }) {
            return Err(invalid(
                "V31 local indirect-call capsule must be fixed-width and leave stack/data memory untouched",
            ));
        }

        // AUIPC at local site 3 uses its own PC; ADDI's -8 displacement
        // therefore names the sole callee at local site 1. JALR writes the
        // exact PC+4 of local site 6, and the callee's JALR consumes it.
        if sites[2].to_string() != format!("jalr x0, 0(x{link})")
            || integer_destination(sites[2]) != Some(0)
            || rendered_last_immediate_value(sites[0]) != Some(12)
            || rendered_last_immediate_value(sites[4]) != Some(-8)
            || rendered_last_immediate_value(sites[5]) != Some(0)
        {
            return Err(invalid(
                "V31 local CFG does not have a unique callee and caller continuation",
            ));
        }
        let expected_roles = [
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RandomBody,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RandomBody,
            FragmentInstructionRole::RequiredStep,
            FragmentInstructionRole::RequiredStep,
        ];
        if fragment.instruction_roles[hart][start..end] != expected_roles {
            return Err(invalid(
                "V31 local indirect-call instructions have unexpected lifecycle roles",
            ));
        }
        for instruction in [sites[1], sites[6]] {
            let mnemonic = instruction
                .instruction_metadata()
                .map(|metadata| metadata.mnemonic())
                .ok_or_else(|| invalid("V31 ALU callee/consumer has no typed catalog identity"))?;
            if !operation_domain.contains(mnemonic)
                || !is_randomized_gpr_alu(instruction, request)
                || !instruction.memory_operands().is_empty()
            {
                return Err(invalid(
                    "V31 callee and caller consumer must be supported deterministic GPR ALU operations",
                ));
            }
        }
        let callee_destination = integer_destination(sites[1])
            .ok_or_else(|| invalid("V31 callee does not write an ordinary GPR result"))?;
        let caller_destination = integer_destination(sites[6])
            .ok_or_else(|| invalid("V31 caller consumer does not write an ordinary GPR result"))?;
        let integer_sources = |instruction: &RiscvInstruction| {
            instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<Vec<_>>()
        };
        let ordinary = request.registers.ordinary();
        let callee_sources = integer_sources(sites[1]);
        let caller_sources = integer_sources(sites[6]);
        if !ordinary.contains(&callee_destination)
            || !ordinary.contains(&caller_destination)
            || callee_sources.is_empty()
            || callee_sources.iter().any(|register| !ordinary.contains(register))
            || !caller_sources.contains(&callee_destination)
            || caller_sources.iter().any(|register| !ordinary.contains(register))
        {
            return Err(invalid(
                "V31 callee result is not consumed by the ordinary caller-side operation",
            ));
        }

        let body_entry = states[hart]
            .get(seal.body_start)
            .ok_or_else(|| invalid("V31 local-call BODY entry has no abstract state"))?;
        let before_callee = states[hart]
            .get(start + 1)
            .ok_or_else(|| invalid("V31 callee has no abstract input state"))?;
        let after_callee = states[hart]
            .get(start + 2)
            .ok_or_else(|| invalid("V31 callee has no abstract output state"))?;
        let before_consumer = states[hart]
            .get(start + 6)
            .ok_or_else(|| invalid("V31 consumer has no abstract input state"))?;
        let after_capsule = states[hart]
            .get(end)
            .ok_or_else(|| invalid("V31 capsule cleanup is not followed by a sealed exit"))?;
        if body_entry.0[target as usize] != Value::Constant(0)
            || body_entry.0[link as usize] != Value::Constant(0)
            // V31 inherits randomized binary source ordering, so validate all
            // decoded inputs instead of assuming the chain value is rs1. The
            // emitter binds its chain value to one of these inputs, while the
            // slot transfer below requires every source to be deterministic.
            || callee_sources.iter().any(|source| {
                before_callee.knowledge(*source) != RegisterKnowledge::DeterministicUnknown
            })
            || after_callee.knowledge(callee_destination)
                != RegisterKnowledge::DeterministicUnknown
            || after_callee.version(callee_destination).version
                != before_callee.version(callee_destination).version + 1
            || before_consumer.version(callee_destination)
                != after_callee.version(callee_destination)
            || after_capsule.0[target as usize] != Value::Constant(0)
            || after_capsule.0[link as usize] != Value::Constant(0)
        {
            return Err(invalid(
                "V31 callee data version is not consumed or scratch TEMPs are not restored",
            ));
        }

        let mut initializers = BTreeMap::<u8, usize>::new();
        for (ordinal, instruction) in code[hart].iter().enumerate() {
            for operand in instruction.register_operands().into_iter().filter(|operand| {
                operand.register.bank == RegisterBank::Integer
                    && matches!(operand.register.physical_number, n if n == target || n == link)
            }) {
                let register = operand.register.physical_number;
                let allowed = if ordinal < seal.body_start {
                    match instruction {
                        RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                            rd,
                            immediate,
                            ..
                        }) if rd.to_string() == format!("x{register}")
                            && immediate.as_i64() == 0
                            && operand.usage == RuntimeOperandUsage::Destination =>
                        {
                            *initializers.entry(register).or_default() += 1;
                            true
                        }
                        _ => false,
                    }
                } else if (start..end).contains(&ordinal) {
                    let local = ordinal - start;
                    match register {
                        r if r == target => {
                            matches!((local, operand.usage),
                                (3, RuntimeOperandUsage::Destination)
                                    | (4, RuntimeOperandUsage::Source)
                                    | (4, RuntimeOperandUsage::Destination)
                                    | (5, RuntimeOperandUsage::Source)
                                    | (7, RuntimeOperandUsage::Destination))
                        }
                        r if r == link => {
                            matches!((local, operand.usage),
                                (2, RuntimeOperandUsage::Source)
                                    | (5, RuntimeOperandUsage::Destination)
                                    | (8, RuntimeOperandUsage::Destination))
                        }
                        _ => false,
                    }
                } else {
                    false
                };
                if !allowed {
                    return Err(invalid(
                        "V31 target/link TEMP escapes its sealed capsule or is used as ordinary data",
                    ));
                }
            }
            if (start..end).contains(&ordinal)
                && instruction
                    .instruction_metadata()
                    .is_some_and(|metadata| metadata.has_control_flow())
                && ![start, start + 2, start + 5].contains(&ordinal)
            {
                return Err(invalid(
                    "V31 register-chain contains control flow outside its indirect call capsule",
                ));
            }
        }
        if initializers.get(&target) != Some(&1)
            || initializers.get(&link) != Some(&1)
            || ![
                (start + 3, target),
                (start + 4, target),
                (start + 5, link),
                (start + 7, target),
                (start + 8, link),
            ]
                .into_iter()
                .all(|(ordinal, expected_destination)| {
                    fragment.local_effects[hart].iter().any(|effect| {
                        effect.ordinal == ordinal
                            && effect.destination == Some(expected_destination)
                            && matches!(
                                effect.effect,
                                MultihartComparisonEffect::RecordOnlyRegister {
                                    reason: riscv_instruction_types::MultihartRecordOnlyReason::ConfiguredRecordOnly
                                }
                            )
                    })
                })
        {
            return Err(invalid(
                "V31 target/link TEMP writes must be configured record-only events and restored",
            ));
        }

        let previous_v23_controls = fragment.scene_spans[hart]
            .iter()
            .find(|span| span.slot_id == REG_LOCAL_CALL_V23_SPAN_ID)
            .map(|span| [span.first_ordinal, span.first_ordinal + 2, span.first_ordinal + 3])
            .unwrap_or([usize::MAX; 3]);
        let permitted_controls = BTreeSet::from([
            start,
            start + 2,
            start + 5,
            previous_v23_controls[0],
            previous_v23_controls[1],
            previous_v23_controls[2],
        ]);
        // READY/DONE polls are fixed lifecycle protocol, validated against
        // their poll records by the protocol validators. They are outside
        // this B0 local-CFG contract, so only scan the sealed randomized BODY
        // when rejecting unaudited control-flow edges.
        let body = code[hart]
            .get(seal.body_start..seal.body_end)
            .ok_or_else(|| invalid("V31 register-chain BODY bounds are invalid"))?;
        for (relative_ordinal, instruction) in body.iter().enumerate() {
            let ordinal = seal.body_start + relative_ordinal;
            if instruction
                .instruction_metadata()
                .is_some_and(|metadata| metadata.has_control_flow())
                && !permitted_controls.contains(&ordinal)
            {
                return Err(invalid(
                    "V31 register-chain has a control-flow edge outside its audited local capsules",
                ));
            }
        }
    }
    Ok(())
}

/// Independently check the emitted integer-slot frame and dataflow contract.
/// Scene IR materialization provides serialized evidence, but this check is
/// deliberately based on the final traceable instruction stream, role table,
/// emitter span, and architectural operand decoder rather than on that
/// evidence object.
fn validate_emitted_integer_slot_contract(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let randomization_requested = request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0;
    let inline_core = matches!(
        fragment.variant.as_str(),
        "forward-diamond" | "bounded-loop"
    );
    for hart in 0..2 {
        let spans = fragment.scene_spans[hart]
            .iter()
            .filter(|span| span.slot_id == INTEGER_DATAFLOW_SPAN_ID)
            .collect::<Vec<_>>();
        if inline_core {
            if !spans.is_empty() {
                return Err(invalid(format!(
                    "hart {hart} moved an inline scenario slot into the post-core random span"
                )));
            }
            continue;
        }
        if spans.is_empty() {
            continue;
        }
        if !randomization_requested {
            return Err(invalid(format!(
                "hart {hart} emitted an integer random slot while randomization is disabled"
            )));
        }
        let [span] = spans.as_slice() else {
            return Err(invalid(format!(
                "hart {hart} must emit exactly one bounded integer dataflow span"
            )));
        };
        let seal = &fragment.seals[hart];
        if span.first_ordinal >= span.end_ordinal
            || span.first_ordinal < seal.body_start
            || span.end_ordinal > seal.body_end
            || span.end_ordinal > seal.end
        {
            return Err(invalid(format!(
                "hart {hart} integer dataflow span escapes BODY or crosses DONE"
            )));
        }

        let mut versions = [0u64; 32];
        let mut previous_output = None::<(u8, u64)>;
        let mut random_sites = 0usize;
        let mut first_random_site = true;
        let permitted_ordinary_registers = request.registers.ordinary();
        let slot_input_registers = [
            request.registers.value,
            request.registers.result,
            request.registers.accumulator,
        ];
        let slot_entry_needs_local_seed = states[hart]
            .get(span.first_ordinal)
            .is_some_and(|entry| {
                slot_input_registers.iter().all(|register| {
                    entry.knowledge(*register) != RegisterKnowledge::DeterministicUnknown
                })
            });
        let mut slot_input_seed = None;
        // A focused target may be deliberately sealed as RequiredStep inside
        // the common integer slot. Admit only the exact descriptor/request
        // opcode at a site owned by this span; Scene materialization separately
        // binds it to the concrete IntegerAlu TargetNode.
        let focused_required_target = spec
            .filter(|spec| {
                randomization_requested
                    && spec.body_length > 0
                    && spec.focused_alu_opcode.as_deref() == request.focus_alu_opcode.as_deref()
            })
            .and_then(|spec| spec.focused_alu_opcode.as_deref())
            .and_then(|mnemonic| {
                let matches = (span.first_ordinal..span.end_ordinal)
                    .filter(|ordinal| {
                        fragment.instruction_roles[hart].get(*ordinal)
                            == Some(&FragmentInstructionRole::RequiredStep)
                    })
                    .filter(|ordinal| {
                        code[hart]
                            .get(*ordinal)
                            .and_then(|instruction| {
                                validation_source_mnemonic(&instruction.to_string())
                            })
                            .is_some_and(|actual| actual.eq_ignore_ascii_case(mnemonic))
                    })
                    .collect::<Vec<_>>();
                let [target] = matches.as_slice() else {
                    return None;
                };
                Some(*target)
            });
        for ordinal in span.first_ordinal..span.end_ordinal {
            let instruction = code[hart]
                .get(ordinal)
                .copied()
                .ok_or_else(|| invalid(format!("hart {hart} slot ordinal {ordinal} is absent")))?;
            let role = fragment.instruction_roles[hart][ordinal];
            // The executable IntegerDataflow slot policy grants writes to
            // this fragment's four bound ordinary-GPR roles, not arbitrary
            // architectural GPRs. Rebuild the access set from the final
            // typed operands so a malformed emitter span cannot overwrite a
            // caller/protocol register outside its declared frame.
            for operand in instruction.register_operands() {
                if operand.register.bank != riscv_instruction_types::RegisterBank::Integer
                    || operand.register.physical_number == 0
                {
                    continue;
                }
                if !permitted_ordinary_registers.contains(&operand.register.physical_number) {
                    return Err(invalid(format!(
                        "hart {hart} integer slot site {ordinal} touches undeclared GPR x{} outside its ordinary-register permission",
                        operand.register.physical_number
                    )));
                }
            }
            let is_random_body = role == FragmentInstructionRole::RandomBody;
            let is_focused_required_target = role == FragmentInstructionRole::RequiredStep
                && focused_required_target == Some(ordinal);
            let is_required_slot_input_seed = role == FragmentInstructionRole::RequiredStep
                && ordinal == span.first_ordinal
                && slot_entry_needs_local_seed
                && request.focus_dataflow_relation
                    != Some(super::spec::DataflowRelationGoal::WidthStateTransition)
                && matches!(
                    instruction,
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { rd, .. })
                        if rd.physical_index() != 0
                            && slot_input_registers.contains(&rd.physical_index())
                            && states[hart].get(ordinal + 1).is_some_and(|after| {
                                after.knowledge(rd.physical_index())
                                    == RegisterKnowledge::DeterministicUnknown
                            })
                );
            if is_random_body || is_focused_required_target {
                if !is_randomized_gpr_alu(instruction, request) {
                    return Err(invalid(format!(
                        "hart {hart} integer slot site {ordinal} violates its ordinary-GPR/no-memory effect policy"
                    )));
                }
                let sources = instruction
                    .register_operands()
                    .into_iter()
                    .filter(|operand| {
                        operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                            && matches!(
                                operand.usage,
                                RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                            )
                            && operand.register.physical_number != 0
                    })
                    .map(|operand| operand.register.physical_number)
                    .chain(
                        integer_alu_reads_destination(instruction, request)
                            .then(|| integer_destination(instruction))
                            .flatten(),
                    )
                    .collect::<BTreeSet<_>>();
                let source_free_focused_constructor =
                    sources.is_empty() && is_source_free_focused_slot_target(instruction, request);
                if !source_free_focused_constructor
                    && sources.iter().any(|source| {
                        states[hart].get(ordinal).is_none_or(|state| {
                            state.knowledge(*source) != RegisterKnowledge::DeterministicUnknown
                        })
                    })
                {
                    return Err(invalid(format!(
                        "hart {hart} randomized slot site {ordinal} consumes a GPR input without deterministic value provenance"
                    )));
                }
                if let Some((previous_register, previous_version)) = previous_output {
                    if !sources.contains(&previous_register)
                        || versions[previous_register as usize] != previous_version
                    {
                        return Err(invalid(format!(
                            "hart {hart} randomized slot site {ordinal} does not consume the preceding GPR version"
                        )));
                    }
                } else if slot_input_seed
                    .is_some_and(|seed_register| !sources.contains(&seed_register))
                {
                    return Err(invalid(format!(
                        "hart {hart} first randomized slot site {ordinal} does not consume its required deterministic input seed"
                    )));
                } else if !sources.is_empty() {
                    // The first operation consumes a deterministic initialized
                    // input; there is no producer site in this local span.
                } else if !is_source_free_focused_slot_target(instruction, request) {
                    return Err(invalid(format!(
                        "hart {hart} integer slot has no initialized GPR input"
                    )));
                }
                if is_random_body {
                    first_random_site = false;
                    random_sites += 1;
                }
                let destination = integer_destination(instruction).ok_or_else(|| {
                    invalid(format!(
                        "hart {hart} randomized site {ordinal} has no GPR result"
                    ))
                })?;
                previous_output = Some((destination, versions[destination as usize] + 1));
            } else if is_required_slot_input_seed {
                let destination = integer_destination(instruction).ok_or_else(|| {
                    invalid(format!(
                        "hart {hart} deterministic slot input seed at site {ordinal} has no GPR destination"
                    ))
                })?;
                if slot_input_seed.replace(destination).is_some() {
                    return Err(invalid(format!(
                        "hart {hart} integer slot emits more than one deterministic input seed"
                    )));
                }
            } else if role == FragmentInstructionRole::RequiredStep
                && request.focus_dataflow_relation
                    == Some(super::spec::DataflowRelationGoal::WidthStateTransition)
                && matches!(
                    instruction,
                    RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { .. })
                )
            {
                // Width-state transition setup is part of the slot's declared
                // import construction; all other fixed/protocol instructions
                // remain outside this emitter span.
            } else {
                return Err(invalid(format!(
                    "hart {hart} integer slot contains undeclared required/protocol instruction at site {ordinal}"
                )));
            }

            for operand in instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Destination
                        && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                        && operand.register.physical_number != 0
                })
            {
                let register = operand.register.physical_number;
                versions[register as usize] = versions[register as usize].wrapping_add(1);
            }
        }
        if (randomization_requested && random_sites < 2)
            || random_sites == 0
            || previous_output.is_none()
            || first_random_site
        {
            return Err(invalid(format!(
                "hart {hart} integer slot emitted {random_sites} randomized sites; it must produce a compared result and preserve its planned producer/consumer chain"
            )));
        }
    }
    Ok(())
}

fn is_source_free_focused_slot_target(
    instruction: &RiscvInstruction,
    request: &FragmentProgramRequest,
) -> bool {
    let Some(mnemonic) = validation_source_mnemonic(&instruction.to_string()) else {
        return false;
    };
    if request.focus_alu_opcode.as_deref() != Some(mnemonic.as_str()) {
        return false;
    }
    let shape = super::spec::focused_integer_alu_shape(&mnemonic, request.xlen)
        .map(|shape| shape.dataflow)
        .or_else(|| {
            super::spec::randomized_focused_integer_alu_shape(&mnemonic, request.xlen)
                .map(|shape| shape.dataflow)
        });
    matches!(
        shape,
        Some(super::spec::IntegerAluShape::ImmediateOnly { .. })
    )
}

fn validation_source_mnemonic(instruction: &str) -> Option<String> {
    let text = instruction.trim();
    if text.is_empty()
        || text.starts_with('.')
        || text.ends_with(':')
        || text.starts_with('#')
        || text.starts_with("//")
        || text.starts_with(';')
    {
        return None;
    }
    text.split_whitespace().next().map(str::to_ascii_lowercase)
}

/// Read the final numeric operand from a sealed typed instruction's assembly
/// rendering. `MemoryAccessInstruction::offset_operand_value` intentionally
/// exposes memory displacements only; it does not describe JAL/JALR or ALU
/// immediates. Local-call capsules use this helper only after independently
/// checking the instruction mnemonic and register fields.
fn rendered_last_immediate_value(instruction: &RiscvInstruction) -> Option<i64> {
    let rendered = instruction.to_string();
    let operand = rendered.rsplit_once(',')?.1.trim();
    // JAL displacements render as `.+12` / `.-8`, JALR as `0(xN)`, and
    // ordinary I-immediates as bare signed numbers. Normalize formatting and
    // require the complete numeric operand to parse.
    let immediate = operand
        .split_once('(')
        .map(|(immediate, _)| immediate)
        .unwrap_or(operand)
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect::<String>();
    let immediate = immediate.strip_prefix('.').unwrap_or(&immediate);
    immediate.parse::<i64>().ok().or_else(|| {
        immediate
            .strip_prefix('+')
            .and_then(|unsigned| unsigned.parse::<i64>().ok())
    })
}

/// Admit AUIPC only at the fixed V31 register-chain indirect-call site. Its
/// value is the instruction PC plus the encoded upper immediate, so the
/// ordinary ALU profile cannot admit it independently of a sealed layout.
/// The dedicated V31 verifier later proves the complete fixed-width capsule,
/// including AUIPC's zero immediate and the matching -8 callee displacement.
fn is_sealed_v31_local_call_auipc(
    instruction: &RiscvInstruction,
    hart: usize,
    ordinal: usize,
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
) -> bool {
    if fragment.kind != FragmentKind::Reg
        || fragment.variant != "register-chain"
        || fragment.system.is_some()
        || !request.rng_scheme.uses_isolated_v31_behavior()
        || request.randomization != super::spec::FragmentRandomization::On
        || request.body_length_range.max == 0
        || !request.capabilities.local_indirect_call
        || !request.execution_profile.admits_poll()
        || !request.supports_instruction("auipc")
        || !request.supports_instruction("addi")
        || !request.supports_instruction("jalr")
        || v23_local_call_alu_domain(request, None).is_empty()
    {
        return false;
    }

    let Some(hart_spans) = fragment.scene_spans.get(hart) else {
        return false;
    };
    let spans = hart_spans
        .iter()
        .filter(|span| span.slot_id == REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID)
        .collect::<Vec<_>>();
    let [span] = spans.as_slice() else {
        return false;
    };
    let Some(destination) = integer_destination(instruction) else {
        return false;
    };
    let extra_temporaries = v23_local_call_link_temporaries(request);
    let Some(metadata) = instruction.instruction_metadata() else {
        return false;
    };

    metadata.mnemonic() == "auipc"
        && !metadata.is_compressed_encoding()
        && !metadata.has_control_flow()
        && !metadata.reads_csr()
        && !metadata.writes_csr()
        && !metadata.touches_floating_point()
        && !metadata.touches_vector_registers()
        && metadata.concurrency_semantics().is_none()
        && instruction.memory_operands().is_empty()
        && instruction.to_string() == format!("auipc x{destination}, 0")
        && matches!(destination, 6..=31)
        && extra_temporaries.contains(&destination)
        && span.end_ordinal.checked_sub(span.first_ordinal) == Some(9)
        && span.first_ordinal.checked_add(3) == Some(ordinal)
}

fn validate_instruction_domain(
    instruction: &RiscvInstruction,
    hart: usize,
    ordinal: usize,
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    if let RiscvInstruction::Pseudo(pseudo) = instruction {
        return match pseudo {
            PseudoInstruction::LoadImmediate { .. }
            | PseudoInstruction::Move { .. }
            | PseudoInstruction::BranchNotZero { .. }
            | PseudoInstruction::BranchNotEqual { .. }
            | PseudoInstruction::Nop => Ok(()),
            PseudoInstruction::ConditionalBranch { mnemonic, rs2, .. } => {
                let supported = request
                    .supported_conditional_branch_opcodes()
                    .iter()
                    .any(|candidate| candidate == mnemonic)
                    && request.conditional_branch_source_count(mnemonic)
                        == Some(1 + usize::from(rs2.is_some()));
                let poll_branch = mnemonic == "bne"
                    && rs2.is_some()
                    && fragment.polls.iter().any(|poll| {
                        poll.hart_id as usize == hart && poll.branch_ordinal == ordinal
                    });
                // The forward-diamond skeleton always has one conditional
                // split, even when coverage scheduling selected the variant
                // rather than a particular branch opcode. Its dedicated
                // validator below checks the closed CFG, supported operand
                // shape, and optional mandatory focused opcode. Admit the
                // candidate here so that validator can decide it from the
                // complete fragment instead of rejecting the fixed edge for
                // lacking an explicit opcode request.
                let focused_branch = fragment.kind == FragmentKind::Reg
                    && (request.focus_branch_opcode.as_deref() == Some(mnemonic.as_str())
                        && matches!(
                            fragment.variant.as_str(),
                            "dependent-branch" | "forward-diamond"
                        )
                        || fragment.variant == "forward-diamond");
                if supported && (poll_branch || focused_branch) {
                    Ok(())
                } else {
                    Err(invalid(
                        "conditional branch must be a supported focused scene branch or declared poll bne",
                    ))
                }
            }
            PseudoInstruction::Jump { .. }
                if (fragment.kind == FragmentKind::Reg
                    && fragment.variant == "forward-diamond")
                    || (fragment.kind == FragmentKind::OrderedShared
                        && fragment.variant == "control-dependency-cycle") =>
            {
                // The S11 publication diamond uses one fixed jump from its
                // fall-through store over the mutually exclusive alternate
                // store. Its dedicated LocalCFG validator below proves that
                // this edge is local, forward, terminating, and that both
                // arms publish exactly once before converging.
                Ok(())
            }
            PseudoInstruction::LoadLabelAddress { label, .. } if label == super::DATA_SYMBOL => {
                Ok(())
            }
            _ => Err(invalid(
                "unbound pseudo state or nonlocal control flow is outside the sealed profile",
            )),
        };
    }
    // The V35 forward-diamond carries one EBREAK only as an explicitly
    // sealed MUST_NOT_RETIRE node. validate_must_not_retire_paths runs before
    // instruction-domain validation and has already proved that an adjacent
    // `beq x0, x0` always skips this exact ordinal with no architectural
    // register or memory effect. Admit that unreachable marker so it is not
    // mistaken for an executable operation in the deterministic ALU profile.
    let certified_diamond_unretired_ebreak = fragment.kind == FragmentKind::Reg
        && fragment.variant == "forward-diamond"
        && instruction.to_string().trim() == "ebreak"
        && fragment
            .instruction_roles
            .get(hart)
            .and_then(|roles| roles.get(ordinal))
            == Some(&FragmentInstructionRole::MustNotRetire)
        && fragment.seals.get(hart).is_some_and(|seal| {
            seal.must_not_retire_paths
                .iter()
                .any(|path| path.instruction_ordinal == ordinal)
        });
    if certified_diamond_unretired_ebreak {
        return Ok(());
    }
    let metadata = instruction
        .instruction_metadata()
        .ok_or_else(|| invalid("instruction has no typed catalog identity"))?;
    if !request.supports_instruction(metadata.mnemonic()) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction `{}` is not supported by enabled extensions {:?}",
            metadata.mnemonic(),
            request.enabled_extensions
        )));
    }
    if metadata.mnemonic() == "auipc"
        && is_sealed_v31_local_call_auipc(instruction, hart, ordinal, fragment, request)
    {
        return Ok(());
    }
    if super::kinds::system::is_system_variant(&fragment.variant)
        && !metadata.is_compressed_encoding()
        && ((metadata.mnemonic() == "fence.i" && fragment.variant == "code-version-publish")
            || (metadata.mnemonic() == "sfence.vma" && fragment.variant != "code-version-publish")
            || (metadata.mnemonic() == "jalr" && fragment.variant == "code-version-publish"))
    {
        // Exact system replay above has checked every instruction, call and
        // restoration; arbitrary privilege or control instructions stay out.
        return Ok(());
    }
    if matches!(metadata.mnemonic(), "jal" | "jalr")
        && fragment.kind == FragmentKind::Reg
        && fragment.variant == "register-chain"
        && request.rng_scheme.uses_isolated_v23_behavior()
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
    {
        // V23's dedicated sealed-CFG verifier below admits only the exact
        // six-instruction local-call capsule and its configured TEMP link.
        // This narrow front-door exception does not authorize arbitrary jumps.
        return Ok(());
    }
    if metadata.has_control_flow() {
        return Err(invalid(
            "control flow must use the declared closed branch skeleton",
        ));
    }
    let vector_configuration_instruction = fragment.variant == "vector-frozen"
        && metadata.mnemonic().starts_with("vset");
    if metadata.touches_floating_point()
        || metadata.touches_vector_registers()
        || metadata.reads_csr()
        || metadata.writes_csr()
        || vector_configuration_instruction
    {
        let fp_state_admitted = request.capabilities.fp && request.execution_profile.admits_fp();
        let vector_state_admitted =
            request.capabilities.vector && request.execution_profile.admits_vector();
        let slot_admits_effects = match fragment.variant.as_str() {
            "fp-rounding" => fp_state_admitted && !metadata.touches_vector_registers(),
            "vector-frozen" => {
                vector_state_admitted
                    && (!metadata.touches_floating_point() || fp_state_admitted)
            }
            _ => false,
        };
        if slot_admits_effects {
            return Ok(()); // The complete typed extended-state projection is checked below.
        }
        return Err(invalid(
            "implicit state, counters and undeclared register banks are not ordinary inputs",
        ));
    }
    if let Some(semantics) = metadata.concurrency_semantics() {
        return match semantics.class {
            MemoryConcurrencyClass::PlainLoad
            | MemoryConcurrencyClass::AcquireLoad
            | MemoryConcurrencyClass::PlainStore
            | MemoryConcurrencyClass::ReleaseStore
            | MemoryConcurrencyClass::AtomicRmw
            | MemoryConcurrencyClass::CompareAndSwap
            | MemoryConcurrencyClass::LoadReserved
            | MemoryConcurrencyClass::StoreConditional => Ok(()),
            MemoryConcurrencyClass::MemoryFence if metadata.mnemonic() == "fence" => Ok(()),
            MemoryConcurrencyClass::CacheBlockOperation
                if fragment.variant == "cmo-preserve"
                    && request.capabilities.cache_block
                    && request.execution_profile.admits_cmo() =>
            {
                Ok(())
            }
            _ => Err(invalid(
                "unmodeled instruction-fetch, translation, cache or system effect",
            )),
        };
    }
    let mnemonic = metadata.mnemonic();
    if matches!(
        mnemonic,
        "add"
            | "sub"
            | "xor"
            | "or"
            | "and"
            | "sll"
            | "srl"
            | "sra"
            | "slt"
            | "sltu"
            | "addi"
            | "xori"
            | "ori"
            | "andi"
            | "slli"
            | "srli"
            | "srai"
            | "slti"
            | "sltiu"
    ) || request
        .alu_ops
        .iter()
        .any(|operation| operation == mnemonic)
    {
        return Ok(());
    }
    Err(invalid(format!(
        "{} instruction `{mnemonic}` lies outside the common deterministic ALU profile",
        fragment.variant
    )))
}

fn validate_repeated_sites(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    code: &[Vec<&RiscvInstruction>],
    labels: &[BTreeMap<&str, usize>],
) -> Result<(), FragmentValidationError> {
    let mut repeated = BTreeSet::new();
    for poll in &fragment.polls {
        let hart = poll.hart_id as usize;
        if hart >= 2
            || poll.width_bytes != 4
            || poll.published_value != 1
            || poll.destination_register != request.registers.poll
            || poll.load_ordinal.checked_add(1) != Some(poll.branch_ordinal)
            || poll.branch_ordinal >= code[hart].len()
            || !repeated.insert((hart, poll.load_ordinal))
            || !repeated.insert((hart, poll.branch_ordinal))
            || !matches_assembly(
                code[hart][poll.load_ordinal],
                request,
                &format!(
                    "lw x{}, 0(x{})",
                    request.registers.poll, request.registers.scratch
                ),
            )
        {
            return Err(invalid(
                "poll adapter admits only its exact TEMP load and immediate comparison branch",
            ));
        }
        let branch_matches = match code[hart][poll.branch_ordinal] {
            RiscvInstruction::Pseudo(PseudoInstruction::BranchNotEqual { rs1, rs2, label }) => {
                rs1.to_string() == format!("x{}", request.registers.poll)
                    && rs2.to_string() == format!("x{}", request.registers.counter)
                    && labels[hart].get(label.as_str()) == Some(&poll.load_ordinal)
            }
            RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch {
                mnemonic,
                rs1,
                rs2: Some(rs2),
                label,
            }) => {
                mnemonic == "bne"
                    && rs1.to_string() == format!("x{}", request.registers.poll)
                    && rs2.to_string() == format!("x{}", request.registers.counter)
                    && labels[hart].get(label.as_str()) == Some(&poll.load_ordinal)
            }
            _ => false,
        };
        if !branch_matches {
            return Err(invalid(
                "poll branch compares the wrong registers or has a nonlocal exit",
            ));
        }
    }
    if fragment.poll_sites
        != fragment
            .polls
            .iter()
            .map(|poll| super::effect::PollSite {
                hart: poll.hart_id,
                offset: poll.byte_offset,
                width_bytes: poll.width_bytes,
                published_value: poll.published_value,
            })
            .collect::<Vec<_>>()
    {
        return Err(invalid(
            "poll-site effects differ from the exact load/branch adapter records",
        ));
    }
    for retry in &fragment.retries {
        let hart = retry.hart_id as usize;
        let width_suffix = match (retry.width_bytes, request.xlen) {
            (4, _) => Some("w"),
            (8, riscv_instruction_types::XLen::X64) => Some("d"),
            _ => None,
        };
        let Some(width_suffix) = width_suffix else {
            return Err(invalid(
                "LR/SC adapter has an unsupported width for this XLEN",
            ));
        };
        if hart >= 2
            || fragment.variant != "lr-sc-retry"
            || !request.capabilities.lrsc
            || !request.execution_profile.admits_lrsc()
            || !request.lrsc_width_bytes_domain.contains(&retry.width_bytes)
            || !request.supports_lrsc_width(retry.width_bytes)
            || retry.old_register != request.registers.counter
            || retry.status_register != request.registers.scratch
            || !request
                .registers
                .ordinary()
                .contains(&retry.new_value_register)
            || retry.lr_ordinal.checked_add(1) != Some(retry.sc_ordinal)
            || retry.lr_ordinal.checked_add(2) != Some(retry.branch_ordinal)
            || retry.branch_ordinal.checked_add(1) != Some(retry.exit_ordinal)
            || retry.exit_ordinal >= code[hart].len()
            || retry.lr_ordinal < fragment.seals[hart].body_start
            || retry.exit_ordinal >= fragment.seals[hart].body_end
            || !(retry.lr_ordinal..=retry.branch_ordinal).all(|site| repeated.insert((hart, site)))
            || !matches_assembly(
                code[hart][retry.lr_ordinal],
                request,
                &format!(
                    "lr.{width_suffix} x{}, (x{})",
                    retry.old_register, request.registers.address,
                ),
            )
            || !matches_assembly(
                code[hart][retry.sc_ordinal],
                request,
                &format!(
                    "sc.{width_suffix} x{}, x{}, (x{})",
                    retry.status_register, retry.new_value_register, request.registers.address,
                ),
            )
        {
            return Err(invalid(
                "LR/SC adapter requires one supported W/D LR/SC pair, TEMP outputs and a fixed success unit",
            ));
        }
        let RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { rs, label }) =
            code[hart][retry.branch_ordinal]
        else {
            return Err(invalid("LR/SC retry branch has the wrong typed opcode"));
        };
        if rs.to_string() != format!("x{}", retry.status_register)
            || labels[hart].get(label.as_str()) != Some(&retry.lr_ordinal)
        {
            return Err(invalid(
                "LR/SC branch must retry on its own nonzero SC status",
            ));
        }
        if fragment.local_accesses[hart].iter().any(|access| {
            let range = local_access_envelope(access);
            access.ordinal >= fragment.seals[hart].body_start
                && access.ordinal < fragment.seals[hart].body_end
                && access.write
                && range.start < retry.byte_offset + u64::from(retry.width_bytes)
                && retry.byte_offset < range.end
                && !fragment.retries.iter().any(|unit| {
                    unit.hart_id as usize == hart
                        && unit.sc_ordinal == access.ordinal
                        && access.dynamic.is_none()
                        && unit.byte_offset == access.offset
                        && unit.width_bytes == access.width_bytes
                })
        }) {
            return Err(invalid(
                "a retry success unit has another mutable target writer",
            ));
        }
    }
    for hart in 0..2 {
        let mut focused_branch_count = 0;
        for (ordinal, instruction) in code[hart].iter().enumerate() {
            match instruction {
                RiscvInstruction::Pseudo(PseudoInstruction::BranchNotEqual { .. })
                    if !fragment.polls.iter().any(|poll| {
                        poll.hart_id as usize == hart && poll.branch_ordinal == ordinal
                    }) =>
                {
                    return Err(invalid("an undeclared loop branch cannot be collapsed"));
                }
                RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { .. })
                    if matches!(
                        fragment.variant.as_str(),
                        "forward-diamond" | "bounded-loop" | "control-dependency-cycle"
                    ) => {}
                RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { label, .. }) => {
                    if !fragment.retries.iter().any(|retry| {
                        retry.hart_id as usize == hart && retry.branch_ordinal == ordinal
                    }) && labels[hart].get(label.as_str()) != Some(&(ordinal + 1))
                    {
                        return Err(invalid(
                            "ordinary branches must keep a fixed local instruction path",
                        ));
                    }
                }
                RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch {
                    mnemonic,
                    label,
                    ..
                }) => {
                    let certified_diamond_mnr_guard = fragment.kind == FragmentKind::Reg
                        && fragment.variant == "forward-diamond"
                        && fragment.seals.get(hart).is_some_and(|seal| {
                            seal.must_not_retire_paths
                                .iter()
                                .any(|path| path.guard_ordinal == ordinal)
                        });
                    if certified_diamond_mnr_guard {
                        // Its exact beq x0,x0 target and adjacent unreachable
                        // site were independently checked against the sealed
                        // MUST_NOT_RETIRE record. It is a safety guard, not
                        // the focused random branch target for the diamond.
                        continue;
                    }
                    if fragment
                        .polls
                        .iter()
                        .any(|poll| poll.hart_id as usize == hart && poll.branch_ordinal == ordinal)
                    {
                        if mnemonic != "bne" {
                            return Err(invalid("poll adapter only permits a bne condition"));
                        }
                    } else {
                        if request.focus_branch_opcode.as_deref() != Some(mnemonic.as_str())
                            || !matches!(
                                fragment.variant.as_str(),
                                "dependent-branch" | "forward-diamond"
                            )
                        {
                            return Err(invalid(
                                "conditional branch is not bound to a focused closed REG scene",
                            ));
                        }
                        let target =
                            labels[hart].get(label.as_str()).copied().ok_or_else(|| {
                                invalid("focused conditional branch has an unresolved local target")
                            })?;
                        let expected_target = if fragment.variant == "forward-diamond" {
                            ordinal + 3
                        } else {
                            ordinal + 1
                        };
                        if target != expected_target {
                            return Err(invalid(
                                "focused conditional branch must target its fixed local forward label",
                            ));
                        }
                        focused_branch_count += 1;
                    }
                }
                _ => {}
            }
        }
        let has_focused_branch =
            request
                .focus_branch_opcode
                .as_deref()
                .is_some_and(|target| {
                    code[hart].iter().enumerate().any(|(ordinal, instruction)| {
                        if fragment.polls.iter().any(|poll| {
                            poll.hart_id as usize == hart && poll.branch_ordinal == ordinal
                        }) {
                            return false;
                        }
                        matches!(
                            instruction,
                            RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch {
                                mnemonic,
                                ..
                            }) if mnemonic == target
                        )
                    })
                });
        if has_focused_branch
            && fragment.kind == FragmentKind::Reg
            && matches!(
                fragment.variant.as_str(),
                "dependent-branch" | "forward-diamond"
            )
            && focused_branch_count != 1
        {
            return Err(invalid(
                "focused conditional branch must appear exactly once per hart",
            ));
        }
    }
    Ok(())
}

/// Admit one fixed-trip-count loop with an isolated counter and a pure GPR
/// dataflow body. The backedge is the only non-forward edge in this shape.
fn validate_bounded_loop(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    hart: usize,
    code: &[&RiscvInstruction],
    labels: &BTreeMap<&str, usize>,
) -> Result<(), FragmentValidationError> {
    let fail = || invalid("bounded-loop CFG, counter, or pure integer body is invalid");
    let seal = &fragment.seals[hart];
    let branches = code
        .iter()
        .enumerate()
        .filter_map(|(ordinal, instruction)| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { .. })
            )
            .then_some(ordinal)
        })
        .collect::<Vec<_>>();
    if branches.len() != 1
        || code.iter().any(|instruction| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::Jump { .. })
            )
        })
    {
        return Err(fail());
    }
    let branch = branches[0];
    let RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { rs, label }) = code[branch]
    else {
        return Err(fail());
    };
    let counter = rs
        .to_string()
        .strip_prefix('x')
        .and_then(|number| number.parse::<u8>().ok())
        .ok_or_else(fail)?;
    let loop_head = labels.get(label.as_str()).copied().ok_or_else(fail)?;
    if loop_head <= seal.body_start
        || branch <= loop_head + 1
        || branch + 1 != seal.body_end
        || loop_head - 1 != seal.body_start
    {
        return Err(invalid(format!(
            "bounded-loop ordinal layout is invalid: hart={hart}, body=[{}, {}), loop_head={loop_head}, branch={branch}, sites={}",
            seal.body_start,
            seal.body_end,
            code.len()
        )));
    }
    let roles = fragment.instruction_roles.get(hart).ok_or_else(fail)?;
    if roles.len() != code.len()
        || [seal.body_start, branch - 1, branch]
            .into_iter()
            .any(|ordinal| roles.get(ordinal) != Some(&FragmentInstructionRole::RequiredStep))
    {
        return Err(invalid(
            "bounded-loop exit counter initialization/decrement/branch must be non-skippable required steps",
        ));
    }
    let RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate { rd, immediate, .. }) =
        code[seal.body_start]
    else {
        return Err(invalid(
            "bounded-loop body does not start with its counter immediate",
        ));
    };
    if rd.to_string() != format!("x{counter}")
        || immediate.as_i64() != B0_BOUNDED_LOOP_TRIP_COUNT as i64
    {
        return Err(invalid(format!(
            "bounded-loop counter init mismatch: rd={rd}, counter=x{counter}, immediate={}",
            immediate.as_i64()
        )));
    }
    let RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { .. }) = code[branch] else {
        return Err(fail());
    };
    let decrement = code[branch - 1];
    if !matches_assembly(
        decrement,
        request,
        &format!("addi x{counter}, x{counter}, -1"),
    ) {
        return Err(invalid(format!(
            "bounded-loop decrement mismatch at {decrement}: expected addi x{counter}, x{counter}, -1"
        )));
    }
    let mut previous_destination = None;
    // Label ordinals point at the first instruction in the labeled block;
    // the label itself is not a traceable site.
    for instruction in &code[loop_head..branch - 1] {
        let metadata = instruction.instruction_metadata().ok_or_else(fail)?;
        if metadata.has_control_flow()
            || metadata.reads_csr()
            || metadata.writes_csr()
            || metadata.touches_floating_point()
            || metadata.touches_vector_registers()
            || !instruction.memory_operands().is_empty()
        {
            return Err(invalid(format!(
                "bounded-loop dataflow slot has forbidden effects: {instruction}"
            )));
        }
        let operands = instruction.register_operands();
        let destination = integer_destination(instruction).ok_or_else(fail)?;
        if destination == counter {
            return Err(invalid(format!(
                "bounded-loop dataflow writes counter x{counter}: {instruction}"
            )));
        }
        let mut sources = operands
            .iter()
            .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
            .map(|operand| {
                if operand.register.bank != riscv_instruction_types::RegisterBank::Integer {
                    return Err(fail());
                }
                Ok(operand.register.physical_number)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if integer_alu_reads_destination(instruction, request) {
            sources.push(destination);
        }
        if sources.contains(&counter)
            || previous_destination.is_some_and(|previous| !sources.contains(&previous))
            || operands.iter().any(|operand| {
                operand.register.bank != riscv_instruction_types::RegisterBank::Integer
            })
        {
            return Err(invalid(format!(
                "bounded-loop dataflow dependency/register contract failed after {:?}: {instruction}, sources={sources:?}, counter=x{counter}",
                previous_destination
            )));
        }
        previous_destination = Some(destination);
    }
    if previous_destination.is_none() {
        return Err(fail());
    }
    // The fixed initialization (3), decrement (-1), and backedge above define
    // an exact three-trip CFG, so the only normal exit state has counter == 0.
    // Keep that exit fact live through the remainder of the sealed stream:
    // a later protocol/restore instruction must not consume or rewrite the
    // loop-control register and thereby make the exit contract observable or
    // mutable outside the bounded loop.
    if code[seal.body_end..seal.end].iter().any(|instruction| {
        instruction.register_operands().iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number == counter
        })
    }) {
        return Err(invalid(
            "bounded-loop exit counter is read or rewritten after the sealed BODY",
        ));
    }
    let operation_count = branch
        .checked_sub(loop_head.saturating_add(1))
        .ok_or_else(fail)?;
    let dynamic_budget = b0_bounded_loop_instruction_budget(operation_count)
        .ok_or_else(|| invalid("bounded-loop expanded execution budget overflows"))?;
    let max_backedge_traversals = B0_BOUNDED_LOOP_TRIP_COUNT
        .checked_sub(1)
        .ok_or_else(|| invalid("bounded-loop trip count must be nonzero"))?;
    local_cfg_contract_from_stream(
        format!("b0.bounded-loop.h{hart}"),
        hart as u32,
        code,
        labels,
        roles,
        seal.body_start,
        seal.body_end,
        dynamic_budget,
        &[(branch, loop_head, max_backedge_traversals)],
        vec![
            SceneLocalCfgDominanceRequirement {
                dominator_node: seal.body_start,
                milestone_node: loop_head,
                milestone_kind: SceneLocalCfgMilestoneKind::LoopHeader,
            },
            SceneLocalCfgDominanceRequirement {
                dominator_node: branch,
                milestone_node: seal.body_end,
                milestone_kind: SceneLocalCfgMilestoneKind::LoopExit,
            },
        ],
    )
    .map_err(invalid)?;
    Ok(())
}

/// Return the only GPR destination when the typed runtime operand contract
/// describes exactly one register write. A forward diamond is deliberately
/// limited to this single-result form so its arm frame can be reconstructed
/// without relying on an instruction's self-reported slot metadata.
fn single_integer_destination(instruction: &RiscvInstruction) -> Option<u8> {
    let destinations = instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination)
        .collect::<Vec<_>>();
    let [destination] = destinations.as_slice() else {
        return None;
    };
    (destination.register.bank == riscv_instruction_types::RegisterBank::Integer)
        .then_some(destination.register.physical_number)
}

/// Check the GPR frame condition for one ordinary randomized ALU operation:
/// exactly its one typed destination gets a new deterministic version, while
/// every other architectural GPR keeps its version and determinism fact.
fn deterministic_single_gpr_definition(
    before: &RegisterValues,
    after: &RegisterValues,
    destination: u8,
) -> bool {
    if destination == 0 || destination >= 32 {
        return false;
    }
    (0..32u8).all(|register| {
        let before_version = before.version(register).version;
        let after_version = after.version(register).version;
        if register == destination {
            after_version == before_version.wrapping_add(1)
                && after.knowledge(register) == RegisterKnowledge::DeterministicUnknown
        } else {
            after_version == before_version
                && after.knowledge(register) == before.knowledge(register)
        }
    })
}

fn same_gpr_versions_and_knowledge(left: &RegisterValues, right: &RegisterValues) -> bool {
    (0..32u8).all(|register| {
        left.version(register).version == right.version(register).version
            && left.knowledge(register) == right.knowledge(register)
    })
}

/// Reconstruct one bounded diamond arm from its common entry state. Every
/// site is a pure deterministic GPR ALU operation with one same-register
/// destination; each continuation after the first must consume that preceding
/// destination version. Return the independently replayed arm exit.
fn forward_diamond_arm_export(
    instructions: &[&RiscvInstruction],
    input: &RegisterValues,
    expected_destination: u8,
    first_ordinal: usize,
    request: &FragmentProgramRequest,
) -> Option<RegisterValues> {
    if instructions.is_empty() || instructions.len() > 2 {
        return None;
    }
    let mut state = input.clone();
    for (offset, instruction) in instructions.iter().copied().enumerate() {
        if !is_randomized_gpr_alu(instruction, request)
            || single_integer_destination(instruction) != Some(expected_destination)
        {
            return None;
        }
        let mut inputs = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && matches!(
                        operand.usage,
                        RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                    )
            })
            .map(|operand| operand.register.physical_number)
            .collect::<BTreeSet<_>>();
        if integer_alu_reads_destination(instruction, request) {
            inputs.insert(expected_destination);
        }
        if inputs
            .iter()
            .any(|register| state.knowledge(*register) != RegisterKnowledge::DeterministicUnknown)
            || (offset > 0 && !inputs.contains(&expected_destination))
        {
            return None;
        }
        let before = state.clone();
        let ordinal = first_ordinal.checked_add(offset)?;
        state.advance_at(instruction, ordinal);
        if !deterministic_single_gpr_definition(&before, &state, expected_destination) {
            return None;
        }
    }
    Some(state)
}

/// Reconstruct the one-path register versions at the join and check every
/// post-join consumer against that versioned chain. The ordinary symbolic
/// stream is linear, so it has visited both textual arms by the time it
/// reaches the join. Subtract the duplicate arm's bounded export writes while
/// requiring every other GPR version and fact to match exactly.
fn forward_diamond_join_chain_valid(
    destination: u8,
    duplicate_arm_definitions: usize,
    join: usize,
    body_end: usize,
    arm_entry: &RegisterValues,
    states: &[RegisterValues],
    code: &[&RiscvInstruction],
    roles: &[FragmentInstructionRole],
    hart: usize,
    request: &FragmentProgramRequest,
) -> bool {
    if destination == 0 || destination >= 32 || join >= body_end {
        return false;
    }
    let mut path_versions: [u64; 32] = std::array::from_fn(|register| {
        arm_entry.version(register as u8).version
    });
    let mut path_knowledge: [RegisterKnowledge; 32] = std::array::from_fn(|register| {
        arm_entry.knowledge(register as u8)
    });
    path_versions[destination as usize] = path_versions[destination as usize]
        .wrapping_add(duplicate_arm_definitions as u64);
    path_knowledge[destination as usize] = RegisterKnowledge::DeterministicUnknown;

    let mut previous_destination = destination;
    for ordinal in join..body_end {
        let Some(state) = states.get(ordinal) else {
            return false;
        };
        // The symbolic linear replay has also visited the mutually exclusive
        // alternate arm. Remove that arm's bounded duplicate definitions so
        // each post-join consumer is checked against the selected path's
        // version, while preserving every other register version exactly.
        for register in 0..32usize {
            let replay_adjustment = if register == destination as usize {
                duplicate_arm_definitions as u64
            } else {
                0
            };
            let Some(expected_stream_version) =
                path_versions[register].checked_add(replay_adjustment)
            else {
                return false;
            };
            if state.version(register as u8).version != expected_stream_version
                || state.knowledge(register as u8) != path_knowledge[register]
            {
                return false;
            }
        }

        let Some(instruction) = code.get(ordinal).copied() else {
            return false;
        };
        match roles.get(ordinal) {
            Some(FragmentInstructionRole::RequiredStep)
                if instruction
                    .instruction_metadata()
                    .is_some_and(|metadata| metadata.has_control_flow()) =>
            {
                // The only post-join fixed control-flow site admitted by the
                // enclosing validator is the local guard for its terminal
                // MUST_NOT_RETIRE capsule.
                continue;
            }
            Some(FragmentInstructionRole::MustNotRetire)
                if instruction.to_string().trim() == "ebreak" =>
            {
                continue;
            }
            _ => {}
        }
        let Some(consumer_destination) = single_integer_destination(instruction) else {
            return false;
        };
        let reads_previous = instruction.register_operands().iter().any(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                && operand.register.physical_number == previous_destination
        }) || (consumer_destination == previous_destination
            && integer_alu_reads_destination(instruction, request));
        if !is_randomized_gpr_alu(instruction, request)
            || roles.get(ordinal) != Some(&FragmentInstructionRole::RandomBody)
            || !reads_previous
        {
            return false;
        }

        path_versions[consumer_destination as usize] = path_versions
            [consumer_destination as usize]
            .wrapping_add(1);
        path_knowledge[consumer_destination as usize] =
            RegisterKnowledge::DeterministicUnknown;
        previous_destination = consumer_destination;
    }
    true
}

/// Admit only a small, forward-only diamond with one or two source-ordered
/// instructions per arm. The first site in both arms is the planned target;
/// a second optional site may differ between arms, but both arms must define
/// the same single GPR export the same number of times. A deterministic
/// branch predicate selects one deterministic path on every correct CPU, and
/// the bounded path summaries must reach the same versioned GPR frame.
fn validate_forward_diamond(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
    code: &[&RiscvInstruction],
    labels: &BTreeMap<&str, usize>,
    states: &[RegisterValues],
) -> Result<(), FragmentValidationError> {
    let fail = || invalid("forward-diamond CFG or deterministic GPR merge is invalid");
    let seal = &fragment.seals[hart];
    let branches = code
        .iter()
        .enumerate()
        .filter_map(|(ordinal, instruction)| {
            if fragment
                .polls
                .iter()
                .any(|poll| poll.hart_id as usize == hart && poll.branch_ordinal == ordinal)
            {
                return None;
            }
            matches!(
                instruction,
                RiscvInstruction::Pseudo(
                    PseudoInstruction::BranchNotZero { .. }
                        | PseudoInstruction::ConditionalBranch { .. }
                )
            )
            .then_some(ordinal)
        })
        .collect::<Vec<_>>();
    let jumps = code
        .iter()
        .enumerate()
        .filter_map(|(ordinal, instruction)| {
            matches!(
                instruction,
                RiscvInstruction::Pseudo(PseudoInstruction::Jump { .. })
            )
            .then_some(ordinal)
        })
        .collect::<Vec<_>>();
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(fail)?;
    let mnr_sites = roles
        .iter()
        .enumerate()
        .filter_map(|(ordinal, role)| {
            (*role == FragmentInstructionRole::MustNotRetire).then_some(ordinal)
        })
        .collect::<Vec<_>>();
    if mnr_sites.len() > 1 {
        return Err(fail());
    }
    let randomization_active = spec.is_some_and(|spec| {
        request.randomization == super::spec::FragmentRandomization::On
            && request.body_length_range.max > 0
            && spec.body_length > 0
            && spec.rng_scheme.uses_isolated_v35_behavior()
    });
    if (request.randomization == super::spec::FragmentRandomization::Off
        || request.body_length_range.max == 0)
        && !mnr_sites.is_empty()
    {
        return Err(invalid(
            "randomization-off/zero-budget forward-diamond emitted a MUST_NOT_RETIRE capsule",
        ));
    }
    if spec.is_some() && randomization_active != !mnr_sites.is_empty() {
        return Err(invalid(
            "forward-diamond MUST_NOT_RETIRE capsule does not match its active randomization budget",
        ));
    }
    let mnr_site = mnr_sites.first().copied();
    let mnr_guard_branch = if let Some(mnr_site) = mnr_site {
        let seal = &fragment.seals[hart];
        let target_ordinal = mnr_site.checked_add(1).ok_or_else(fail)?;
        if mnr_site < seal.body_start
            || mnr_site + 1 != seal.body_end
            || code.get(mnr_site).map(|instruction| instruction.to_string().trim().to_owned())
                .as_deref()
                != Some("ebreak")
        {
            return Err(fail());
        }
        let guards = branches
            .iter()
            .copied()
            .filter(|ordinal| {
                matches!(
                    code.get(*ordinal).copied(),
                    Some(RiscvInstruction::Pseudo(
                        PseudoInstruction::ConditionalBranch {
                            mnemonic,
                            rs1,
                            rs2: Some(rs2),
                            label,
                        }
                    )) if mnemonic == "beq"
                        && rs1.physical_index() == 0
                        && rs2.physical_index() == 0
                        && labels.get(label.as_str()) == Some(&target_ordinal)
                )
            })
            .collect::<Vec<_>>();
        if guards.len() != 1
            || guards[0].checked_add(1) != Some(mnr_site)
            || roles.get(guards[0]) != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(invalid(
                "forward-diamond MUST_NOT_RETIRE site is not immediately guarded by a local always-taken beq x0,x0",
            ));
        }
        Some(guards[0])
    } else {
        None
    };
    if mnr_site.is_some_and(|ordinal| {
        roles.get(ordinal) != Some(&FragmentInstructionRole::MustNotRetire)
    }) {
        return Err(fail());
    }
    let diamond_branches = branches
        .iter()
        .copied()
        .filter(|ordinal| Some(*ordinal) != mnr_guard_branch)
        .collect::<Vec<_>>();
    if diamond_branches.len() != 1 || jumps.len() != 1 {
        return Err(fail());
    }
    let branch = diamond_branches[0];
    let jump = jumps[0];
    if branch < seal.body_start || jump <= branch + 1 || jump + 1 >= seal.body_end {
        return Err(fail());
    }
    if let Some(required_branch) = spec
        .and_then(|spec| spec.focused_branch_opcode.as_deref())
        .filter(|mnemonic| {
            request.focus_branch_opcode.as_deref() == Some(*mnemonic)
                && request.supports_instruction(mnemonic)
                && request.conditional_branch_source_count(mnemonic).is_some()
        })
    {
        let emitted_branch = match code[branch] {
            RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch { mnemonic, .. }) => {
                Some(mnemonic.as_str())
            }
            _ => None,
        };
        if emitted_branch != Some(required_branch) {
            return Err(invalid(
                "forward-diamond omitted its mandatory focused branch opcode",
            ));
        }
    }
    let RiscvInstruction::Pseudo(PseudoInstruction::Jump { label: join_label }) = code[jump] else {
        return Err(fail());
    };
    let label = match code[branch] {
        RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { label, .. })
        | RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch { label, .. }) => {
            label.as_str()
        }
        _ => return Err(fail()),
    };
    let alternate = labels.get(label).copied().ok_or_else(fail)?;
    let join = labels.get(join_label.as_str()).copied().ok_or_else(fail)?;
    let first_arm_len = jump.saturating_sub(branch + 1);
    let second_arm_len = join.saturating_sub(alternate);
    if !(1..=2).contains(&first_arm_len)
        || second_arm_len != first_arm_len
        || alternate != jump + 1
        || join != alternate + second_arm_len
        || join >= seal.body_end
        || join >= code.len()
    {
        return Err(fail());
    }
    // The pseudo branch and skip establish the expected two CFG edges, but
    // counting only those pseudo forms would miss a typed JAL/JALR (or other
    // catalog control transfer) inserted into an arm or the post-join export
    // chain. Such a transfer could leave one arm without defining the value
    // consumed at `join`, even when the named labels still look well formed.
    // Rebuild the complete BODY control-flow set from typed instruction
    // metadata and admit exactly the conditional split and arm-to-join skip.
    if (seal.body_start..seal.body_end).any(|ordinal| {
        code[ordinal]
            .instruction_metadata()
            .is_some_and(|metadata| metadata.has_control_flow())
            && ordinal != branch
            && ordinal != jump
            && Some(ordinal) != mnr_guard_branch
            && Some(ordinal) != mnr_site
    }) {
        return Err(invalid(
            "forward-diamond has an unmodeled control-flow edge that can bypass its join/export",
        ));
    }
    let branch_sources = code[branch]
        .register_operands()
        .into_iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .map(|operand| {
            if operand.register.bank != riscv_instruction_types::RegisterBank::Integer {
                return Err(fail());
            }
            Ok(operand.register.physical_number)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let branch_operands = code[branch].register_operands();
    let branch_effects_are_closed = code[branch].memory_operands().is_empty()
        && branch_operands.iter().all(|operand| {
            operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                && operand.usage == RuntimeOperandUsage::Source
        })
        && code[branch].instruction_metadata().is_none_or(|metadata| {
            !metadata.reads_csr()
                && !metadata.writes_csr()
                && !metadata.touches_floating_point()
                && !metadata.touches_vector_registers()
                && metadata.concurrency_semantics().is_none()
        });
    let focused_branch_is_supported = match code[branch] {
        RiscvInstruction::Pseudo(PseudoInstruction::ConditionalBranch { mnemonic, .. }) => {
            request.supports_instruction(mnemonic)
                && request.conditional_branch_source_count(mnemonic) == Some(branch_sources.len())
        }
        RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { .. }) => true,
        _ => false,
    };
    if branch_sources.is_empty()
        || !branch_effects_are_closed
        || !focused_branch_is_supported
        || branch_sources.iter().any(|register| {
            states.get(branch).is_none_or(|state| {
                state.knowledge(*register) != RegisterKnowledge::DeterministicUnknown
            })
        })
    {
        return Err(fail());
    }

    let first_arm = &code[branch + 1..jump];
    let second_arm = &code[alternate..join];
    if first_arm.len() != second_arm.len() {
        return Err(fail());
    }
    let first = *first_arm.first().ok_or_else(fail)?;
    let second = *second_arm.first().ok_or_else(fail)?;
    let first_target_mnemonic = first
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic())
        .ok_or_else(fail)?;
    let second_target_mnemonic = second
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic())
        .ok_or_else(fail)?;
    if let Some(required_target) = spec
        .and_then(|spec| spec.focused_alu_opcode.as_deref())
        .filter(|mnemonic| {
            request.focus_alu_opcode.as_deref() == Some(*mnemonic)
                && request.supports_instruction(mnemonic)
                && request
                    .alu_ops
                    .iter()
                    .any(|candidate| candidate.as_str() == *mnemonic)
                && super::spec::focused_integer_alu_shape(mnemonic, request.xlen).is_some()
        })
    {
        if first_target_mnemonic != required_target {
            return Err(invalid(
                "forward-diamond omitted its mandatory focused ALU target",
            ));
        }
    }
    if first_target_mnemonic != second_target_mnemonic
        || first_arm.iter().chain(second_arm.iter()).any(|instruction| {
            instruction.instruction_metadata().is_none_or(|metadata| {
                metadata.has_control_flow()
                    || metadata.reads_csr()
                    || metadata.writes_csr()
                    || metadata.touches_floating_point()
                    || metadata.touches_vector_registers()
                    || metadata.concurrency_semantics().is_some()
                    || !instruction.memory_operands().is_empty()
            })
        })
    {
        return Err(fail());
    }
    let destination = single_integer_destination(first).ok_or_else(fail)?;
    let first_arm_destinations = first_arm
        .iter()
        .chain(second_arm.iter())
        .map(|instruction| single_integer_destination(instruction).ok_or_else(fail))
        .collect::<Result<Vec<_>, _>>()?;
    if first_arm_destinations.iter().any(|register| *register != destination)
        || branch_sources.contains(&destination)
    {
        return Err(fail());
    }
    let first_explicit_sources = first
        .register_operands()
        .into_iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .map(|operand| {
            (operand.register.bank == riscv_instruction_types::RegisterBank::Integer)
                .then_some(operand.register.physical_number)
                .ok_or_else(fail)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let first_reads_destination = integer_alu_reads_destination(first, request);
    let mut sources = first_explicit_sources.clone();
    if first_reads_destination {
        sources.push(destination);
    }
    if !first_reads_destination && first_explicit_sources.contains(&destination) {
        return Err(fail());
    }

    let target_assembly = first.to_string();
    let target_mnemonic = target_assembly
        .split_whitespace()
        .next()
        .unwrap_or_default();
    let target_only =
        sources.is_empty() && request.focus_alu_opcode.as_deref() == Some(target_mnemonic);
    let expected_branch = seal.body_start + if target_only { 0 } else { 1 };
    if branch != expected_branch {
        return Err(invalid(
            "forward-diamond producer count does not match its focused-target mode",
        ));
    }

    // Reconstruct each path from the common branch-entry state. The first
    // target opcode is shared, but an optional bounded continuation may differ
    // between arms. Both path summaries must reach the same single-register
    // versioned frame before the common join.
    let branch_entry = states.get(branch).ok_or_else(fail)?;
    let arm_entry = states.get(branch + 1).ok_or_else(fail)?;
    let first_arm_exit = forward_diamond_arm_export(
        first_arm,
        arm_entry,
        destination,
        branch + 1,
        request,
    )
    .ok_or_else(fail)?;
    let second_arm_exit = forward_diamond_arm_export(
        second_arm,
        arm_entry,
        destination,
        alternate,
        request,
    )
    .ok_or_else(fail)?;
    let first_arm_linear_exit = states.get(jump).ok_or_else(fail)?;
    let alternate_linear_entry = states.get(alternate).ok_or_else(fail)?;
    if !same_gpr_versions_and_knowledge(branch_entry, arm_entry)
        || !same_gpr_versions_and_knowledge(first_arm_linear_exit, alternate_linear_entry)
        || !same_gpr_versions_and_knowledge(first_arm_linear_exit, &first_arm_exit)
        || !same_gpr_versions_and_knowledge(&first_arm_exit, &second_arm_exit)
        || first_arm_exit.knowledge(destination) != RegisterKnowledge::DeterministicUnknown
        || second_arm_exit.knowledge(destination) != RegisterKnowledge::DeterministicUnknown
    {
        return Err(fail());
    }
    // A deterministic branch predicate selects the same arm on every CPU
    // running this same hart stream. Therefore different pure-ALU results on
    // the unselected arm do not make the exported selected-path value
    // architecturally nondeterministic.
    let joined_export = if first_arm_exit.knowledge(destination)
        == second_arm_exit.knowledge(destination)
        && branch_sources.iter().all(|source| {
            arm_entry.knowledge(*source) == RegisterKnowledge::DeterministicUnknown
        })
    {
        RegisterKnowledge::DeterministicUnknown
    } else {
        RegisterKnowledge::ArchitecturallyNondeterministic
    };
    if joined_export != RegisterKnowledge::DeterministicUnknown
        || sources.iter().any(|source| {
            arm_entry.knowledge(*source) != RegisterKnowledge::DeterministicUnknown
        })
    {
        return Err(fail());
    }

    // Every non-control BODY instruction belongs to the declared slot and
    // has a deterministic input state. This also checks the producer and the
    // entire post-join export chain; inline scene slots do not pass through
    // the generic named-span validator.
    for ordinal in seal.body_start..seal.body_end {
        let instruction = code[ordinal];
        if ordinal == branch || ordinal == jump || Some(ordinal) == mnr_guard_branch {
            if fragment.instruction_roles[hart][ordinal]
                != FragmentInstructionRole::RequiredStep
            {
                return Err(fail());
            }
            continue;
        }
        if Some(ordinal) == mnr_site {
            if instruction.to_string().trim() != "ebreak"
                || fragment.instruction_roles[hart][ordinal]
                    != FragmentInstructionRole::MustNotRetire
            {
                return Err(fail());
            }
            continue;
        }
        if fragment.instruction_roles[hart][ordinal] != FragmentInstructionRole::RandomBody
            || !is_randomized_gpr_alu(instruction, request)
        {
            return Err(fail());
        }
        let mut inputs = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && matches!(
                        operand.usage,
                        RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                    )
            })
            .map(|operand| operand.register.physical_number)
            .collect::<BTreeSet<_>>();
        if integer_alu_reads_destination(instruction, request) {
            if let Some(destination) = integer_destination(instruction) {
                inputs.insert(destination);
            }
        }
        let alternate_state = if (alternate..join).contains(&ordinal) {
            // The alternate arm starts from the same branch-entry versions;
            // reconstruct its local prefix instead of inheriting the first
            // arm's sequential replay state.
            let mut path_state = arm_entry.clone();
            for prefix_ordinal in alternate..ordinal {
                path_state.advance_at(code[prefix_ordinal], prefix_ordinal);
            }
            Some(path_state)
        } else {
            None
        };
        let state = alternate_state
            .as_ref()
            .or_else(|| states.get(ordinal))
            .ok_or_else(fail)?;
        let source_free_constructor = is_source_free_focused_slot_target(instruction, request);
        if !source_free_constructor
            && inputs
                .iter()
                .any(|register| state.knowledge(*register) != RegisterKnowledge::DeterministicUnknown)
        {
            return Err(invalid(format!(
                "forward-diamond random site {ordinal} reads a GPR without deterministic input provenance"
            )));
        }
        let destination = single_integer_destination(instruction).ok_or_else(fail)?;
        if destination != integer_destination(instruction).ok_or_else(fail)? {
            return Err(fail());
        }
        let (before, after) = if let Some(before) = alternate_state {
            let mut after = before.clone();
            after.advance_at(instruction, ordinal);
            (before, after)
        } else {
            (
                states.get(ordinal).ok_or_else(fail)?.clone(),
                states.get(ordinal + 1).ok_or_else(fail)?.clone(),
            )
        };
        if !deterministic_single_gpr_definition(&before, &after, destination) {
            return Err(invalid(format!(
                "forward-diamond random site {ordinal} violates its single-destination GPR frame"
            )));
        }
    }
    // The budget counts instructions on one selected random path. Fixed
    // control scaffolding and a sealed MUST_NOT_RETIRE node do not consume
    // this budget; the static stream contains one additional mutually
    // exclusive arm's RandomBody instructions.
    let pre_branch_sites = (seal.body_start..branch)
        .filter(|ordinal| roles.get(*ordinal) == Some(&FragmentInstructionRole::RandomBody))
        .count();
    let post_join_sites = (join..seal.body_end)
        .filter(|ordinal| roles.get(*ordinal) == Some(&FragmentInstructionRole::RandomBody))
        .count();
    let arm_sites = first_arm.len();
    let static_random_sites = (seal.body_start..seal.body_end)
        .filter(|ordinal| roles.get(*ordinal) == Some(&FragmentInstructionRole::RandomBody))
        .count();
    let minimum_operations = if target_only { 2 } else { 3 };
    // The path's randomized ALU count follows the request's configured range;
    // raise only the lower bound needed by this topology. Do not impose the
    // former 16-operation ceiling here, so longer planned chains remain valid
    // while still being checked against the request's actual upper bound.
    let effective_min = (request.body_length_range.min as usize).max(minimum_operations);
    let effective_max = (request.body_length_range.max as usize).max(minimum_operations);
    let consumer_chain_valid = forward_diamond_join_chain_valid(
        destination,
        second_arm.len(),
        join,
        seal.body_end,
        arm_entry,
        states,
        code,
        roles,
        hart,
        request,
    );
    let complete_relation_valid = if target_only {
        let path_budget = pre_branch_sites
            .saturating_add(arm_sites)
            .saturating_add(post_join_sites);
        let request_budget_allows_path = effective_min <= effective_max
            && (effective_min..=effective_max).contains(&path_budget);
        pre_branch_sites == 0
            && static_random_sites == pre_branch_sites + 2 * arm_sites + post_join_sites
            && post_join_sites >= 1
            && consumer_chain_valid
            && request_budget_allows_path
    } else {
        let producer = code
            .get(branch.checked_sub(1).ok_or_else(fail)?)
            .ok_or_else(fail)?;
        let producer_destination = single_integer_destination(producer).ok_or_else(fail)?;
        let producer_state = states
            .get(branch.checked_sub(1).ok_or_else(fail)?)
            .ok_or_else(fail)?;
        let producer_inputs = producer
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && matches!(
                        operand.usage,
                        RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                    )
            })
            .map(|operand| operand.register.physical_number)
            .chain(
                integer_alu_reads_destination(producer, request)
                    .then_some(producer_destination),
            )
            .collect::<BTreeSet<_>>();
        let consumer = code.get(join).ok_or_else(fail)?;
        let consumer_metadata = consumer.instruction_metadata().ok_or_else(fail)?;
        let producer_is_plain_alu = is_randomized_gpr_alu(producer, request)
            && fragment.instruction_roles[hart][branch - 1]
                == FragmentInstructionRole::RandomBody
            && producer_inputs.iter().all(|register| {
                producer_state.knowledge(*register) == RegisterKnowledge::DeterministicUnknown
            });
        let consumer_destination = single_integer_destination(consumer);
        let consumer_reads_target = consumer.register_operands().iter().any(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                && operand.register.physical_number == destination
        }) || (consumer_destination == Some(destination)
            && integer_alu_reads_destination(consumer, request));
        let consumer_is_plain_alu = !consumer_metadata.has_control_flow()
            && !consumer_metadata.reads_csr()
            && !consumer_metadata.writes_csr()
            && !consumer_metadata.touches_floating_point()
            && !consumer_metadata.touches_vector_registers()
            && consumer.memory_operands().is_empty()
            && consumer.register_operands().iter().all(|operand| {
                operand.register.bank == riscv_instruction_types::RegisterBank::Integer
            });
        let path_budget = pre_branch_sites
            .saturating_add(arm_sites)
            .saturating_add(post_join_sites);
        let request_budget_allows_path = effective_min <= effective_max
            && (effective_min..=effective_max).contains(&path_budget);
        let static_sites_match_diamond = pre_branch_sites == 1
            && static_random_sites == pre_branch_sites + 2 * arm_sites + post_join_sites
            && static_random_sites == path_budget + arm_sites;
        static_sites_match_diamond
            && post_join_sites >= 1
            && producer_is_plain_alu
            && sources.contains(&producer_destination)
            && consumer_is_plain_alu
            && integer_destination(consumer).is_some()
            && consumer_reads_target
            && consumer_chain_valid
            && request_budget_allows_path
    };
    if request.randomization != super::spec::FragmentRandomization::On
        || request.body_length_range.max == 0
        || !complete_relation_valid
    {
        return Err(fail());
    }
    let local_cfg_budget = (request.body_length_range.max as usize)
        .saturating_add(
            (seal.body_start..seal.body_end)
                .filter(|ordinal| {
                    !matches!(
                        roles.get(*ordinal),
                        Some(FragmentInstructionRole::RandomBody
                            | FragmentInstructionRole::MustNotRetire)
                    )
                })
                .count(),
        )
        .max(1);
    local_cfg_contract_from_stream(
        format!("b0.forward-diamond.h{hart}"),
        hart as u32,
        code,
        labels,
        roles,
        seal.body_start,
        seal.body_end,
        local_cfg_budget,
        &[],
        vec![
            SceneLocalCfgDominanceRequirement {
                dominator_node: branch,
                milestone_node: join,
                milestone_kind: SceneLocalCfgMilestoneKind::JoinExport,
            },
            SceneLocalCfgDominanceRequirement {
                dominator_node: join,
                milestone_node: seal.body_end,
                milestone_kind: SceneLocalCfgMilestoneKind::Completion,
            },
        ],
    )
    .map_err(invalid)?;
    Ok(())
}

fn initial_byte_image(
    fragment: &PairFragment,
    code: &[Vec<&RiscvInstruction>],
) -> Result<BTreeMap<u64, u8>, FragmentValidationError> {
    let mut image = BTreeMap::new();
    for hart in 0..2 {
        let mut values = RegisterValues::new();
        for instruction in code[hart].iter().take(fragment.seals[hart].init_end) {
            if let Some(semantics) = instruction
                .instruction_metadata()
                .and_then(|metadata| metadata.concurrency_semantics())
            {
                if semantics.class == MemoryConcurrencyClass::PlainStore {
                    let offset = values
                        .memory_address(instruction)
                        .ok_or_else(|| invalid("initializer address is unresolved"))?;
                    let width = instruction
                        .memory_operands()
                        .first()
                        .and_then(|memory| match memory.access {
                            // The sealed memory validator also admits fixed
                            // 16-byte scalar FP transfers (e.g. RV32+Q fsq).
                            // They still have an exact architectural byte
                            // footprint even though this u64 image can only
                            // retain known values for the low eight bytes.
                            RuntimeMemoryAccess::Fixed {
                                bytes: bytes @ (1 | 2 | 4 | 8 | 16),
                            } => Some(bytes),
                            _ => None,
                        })
                        .ok_or_else(|| {
                            invalid("initializer has no fixed supported byte footprint")
                        })?;
                    if let Value::Constant(value) = data_value(instruction, &values) {
                        for byte in 0..width {
                            let address = offset + u64::from(byte);
                            if byte < 8 {
                                image.insert(address, (value >> (u32::from(byte) * 8)) as u8);
                            } else {
                                // A u64 symbolic value cannot describe the
                                // upper bytes of a wider scalar transfer.
                                // Keep the footprint exact but unknown there.
                                image.remove(&address);
                            }
                        }
                    } else {
                        for byte in 0..width {
                            image.remove(&(offset + u64::from(byte)));
                        }
                    }
                }
            }
            values.advance(instruction);
        }
    }
    Ok(image)
}

fn image_value(image: &BTreeMap<u64, u8>, offset: u64, width: u8) -> Option<u64> {
    if width == 0 || width > 8 {
        return None;
    }
    (0..width).try_fold(0u64, |value, byte| {
        Some(value | (u64::from(*image.get(&(offset + u64::from(byte)))?) << (u32::from(byte) * 8)))
    })
}

fn validate_sync_skeletons(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    code: &[Vec<&RiscvInstruction>],
    _states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let offset = |word| request.layout.control_base + u64::from(word) * CONTROL_WORD_STRIDE;
    for hart in 0..2 {
        let seal = &fragment.seals[hart];
        let points = &fragment.internal_joins[hart];
        let ready = points.first().ok_or_else(|| invalid("missing READY"))?;
        let done = points.last().ok_or_else(|| invalid("missing DONE"))?;
        if ready.kind != SyncKind::Full
            || ready.ordinal != seal.init_end
            || ready.end_ordinal != seal.body_start
            || ready.own_word != fragment.ready_words[hart]
            || ready.peer_word != fragment.ready_words[1 - hart]
            || done.kind != SyncKind::Full
            || done.ordinal != seal.body_end
            || done.end_ordinal != seal.end
            || done.own_word != fragment.done_words[hart]
            || done.peer_word != fragment.done_words[1 - hart]
        {
            return Err(invalid(
                "READY and DONE must be fresh complete rendezvous at the exact seal boundaries",
            ));
        }
        let mut identities = BTreeSet::new();
        for (point_index, point) in points.iter().enumerate() {
            if point.end_ordinal > code[hart].len()
                || point.end_ordinal == 0
                || point.ordinal > point.end_ordinal
                || !identities.insert((point.ordinal, point.end_ordinal))
            {
                return Err(invalid(
                    "synchronization records are duplicated or outside their actual instruction windows",
                ));
            }
            match point.kind {
                SyncKind::Full => {
                    let lifecycle_join = point_index == 0 || point_index + 1 == points.len();
                    let s08_warm_handoff_join = fragment.kind
                        == riscv_instruction_types::FragmentKind::OrderedShared
                        && fragment.variant == "warm-handoff"
                        && fragment.scene_spans.get(hart).is_some_and(|spans| {
                            spans.iter().filter(|span| {
                                span.slot_id == "warm-join"
                                    && span.first_ordinal == point.ordinal
                                    && span.end_ordinal == point.end_ordinal
                            }).count() == 1
                        });
                    let publish_poll_fence_allowed =
                        lifecycle_join || s08_warm_handoff_join;
                    if point.ordinal >= point.end_ordinal
                        || point.own_word == point.peer_word
                        || point.offset != offset(point.own_word)
                        || !matches_assembly(code[hart][point.ordinal], request, "fence rw, rw")
                        || !matches_assembly(
                            code[hart][point.end_ordinal - 1],
                            request,
                            "fence rw, rw",
                        )
                    {
                        return Err(invalid(
                            "full rendezvous lacks its two actual full fences or distinct flags",
                        ));
                    }
                    let accesses = fragment.local_accesses[hart]
                        .iter()
                        .filter(|access| {
                            point.ordinal <= access.ordinal && access.ordinal < point.end_ordinal
                        })
                        .collect::<Vec<_>>();
                    if accesses.len() != 2
                        || !accesses[0].write
                        || accesses[0].offset != point.offset
                        || accesses[0].width_bytes != 4
                        || !accesses[1].poll
                        || accesses[1].offset != offset(point.peer_word)
                        || accesses[1].ordinal <= accesses[0].ordinal
                        || accesses[1].ordinal + 3 != point.end_ordinal
                        || (publish_poll_fence_allowed
                            && !matches_assembly(
                                code[hart][accesses[0].ordinal + 1],
                                request,
                                "fence w, r",
                            ))
                    {
                        return Err(invalid(
                            "full rendezvous must publish its own flag, order publication before the peer poll when it is READY/DONE, then poll before the final fence",
                        ));
                    }
                    let publish_poll_fence = accesses[0].ordinal + 1;
                    for (ordinal, instruction) in code[hart]
                        .iter()
                        .enumerate()
                        .take(point.end_ordinal - 1)
                        .skip(point.ordinal + 1)
                    {
                        let is_memory_fence = instruction
                            .instruction_metadata()
                            .is_some_and(|metadata| {
                                metadata.concurrency_semantics().is_some_and(|semantics| {
                                    semantics.class == MemoryConcurrencyClass::MemoryFence
                                })
                            });
                    let is_publish_poll_fence = publish_poll_fence_allowed
                            && ordinal == publish_poll_fence
                            && matches_assembly(instruction, request, "fence w, r");
                        let has_undeclared_register_clobber =
                            !is_publish_poll_fence
                                && instruction.register_operands().iter().any(|operand| {
                                    operand.usage == RuntimeOperandUsage::Destination
                                        && !request
                                            .registers
                                            .temporaries()
                                            .contains(&operand.register.physical_number)
                                });
                        if (is_memory_fence && !is_publish_poll_fence)
                            || has_undeclared_register_clobber
                        {
                            return Err(invalid(format!(
                                "rendezvous site {ordinal} has an undeclared clobber or inserted ordering instruction"
                            )));
                        }
                    }
                    if fragment.internal_joins[1 - hart]
                        .iter()
                        .filter(|mate| {
                            mate.kind == SyncKind::Full
                                && mate.own_word == point.peer_word
                                && mate.peer_word == point.own_word
                        })
                        .count()
                        != 1
                    {
                        return Err(invalid("a full rendezvous is missing its unique peer half"));
                    }
                }
                SyncKind::Release => {
                    if point.ordinal != point.end_ordinal
                        || point.offset != offset(point.own_word)
                        || !fragment.local_accesses[hart].iter().any(|access| {
                            access.ordinal + 1 == point.end_ordinal
                                && access.offset == point.offset
                                && access.write
                                && access.width_bytes == 4
                        })
                    {
                        return Err(invalid(
                            "publication record is not tied to its actual final flag store",
                        ));
                    }
                    let fence = (0..point.end_ordinal - 1)
                        .rev()
                        .find(|site| {
                            code[hart][*site]
                                .instruction_metadata()
                                .is_some_and(|metadata| {
                                    metadata.concurrency_semantics().is_some_and(|semantics| {
                                        semantics.class == MemoryConcurrencyClass::MemoryFence
                                    })
                                })
                        })
                        .ok_or_else(|| invalid("publication has no actual release fence"))?;
                    if (!matches_assembly(code[hart][fence], request, "fence rw, w")
                        && !matches_assembly(code[hart][fence], request, "fence w, w"))
                        || fragment.local_accesses[hart].iter().any(|access| {
                            fence < access.ordinal && access.ordinal + 1 < point.end_ordinal
                        })
                    {
                        return Err(invalid(
                            "a release annotation cannot order accesses outside its real fence/store sequence",
                        ));
                    }
                }
                SyncKind::Acquire => {
                    if point.ordinal != point.end_ordinal
                        || point.end_ordinal < 3
                        || !matches_assembly(
                            code[hart][point.end_ordinal - 1],
                            request,
                            "fence r, rw",
                        )
                        || point.offset != offset(point.peer_word)
                        || !fragment.polls.iter().any(|poll| {
                            poll.hart_id as usize == hart
                                && poll.byte_offset == point.offset
                                && poll.branch_ordinal + 2 == point.end_ordinal
                        })
                    {
                        return Err(invalid(
                            "acquire annotation lacks the actual successful poll and local acquire fence",
                        ));
                    }
                }
            }
        }
        if points
            .windows(2)
            .any(|pair| pair[0].end_ordinal > pair[1].ordinal)
        {
            return Err(invalid(
                "synchronization windows overlap or reverse their local sequence",
            ));
        }
        for access in &fragment.local_accesses[hart] {
            if access.ordinal >= seal.body_end
                && local_access_is_data(access, request.layout.control_base)
            {
                return Err(invalid(
                    "test-data use or environment restoration occurs after DONE began",
                ));
            }
        }
    }
    let left = fragment.internal_joins[0]
        .iter()
        .filter(|point| point.kind == SyncKind::Full)
        .map(|point| (point.own_word, point.peer_word))
        .collect::<Vec<_>>();
    let right = fragment.internal_joins[1]
        .iter()
        .filter(|point| point.kind == SyncKind::Full)
        .map(|point| (point.peer_word, point.own_word))
        .collect::<Vec<_>>();
    if left != right {
        return Err(invalid(
            "the two harts encounter full rendezvous in different orders",
        ));
    }
    Ok(())
}

fn validate_initialized_reads(
    fragment: &PairFragment,
    layout: &FragmentLayout,
    initial_writes: &[ByteSet; 2],
) -> Result<(), FragmentValidationError> {
    let frozen = ByteRange::new(layout.shared_image_offset, layout.shared_image_size);
    for hart in 0..2 {
        let mut initialized = ByteSet::new();
        initialized.insert(frozen);
        for access in fragment.local_accesses[hart].iter().filter(|access| {
            local_access_is_data(access, layout.control_base)
                && access.ordinal < fragment.seals[hart].init_end
        }) {
            let range = local_access_envelope(access);
            if !access.write
                && (!contains(&initialized, range)
                    || initial_writes[1 - hart].overlaps(&ByteSet(vec![range])))
            {
                return Err(invalid(
                    "INIT reads a predecessor's mutable bytes or the peer's unfinished initialization",
                ));
            }
            if access.write {
                if access.dynamic.is_none_or(|dynamic| {
                    dynamic.domain.minimum_offset == dynamic.domain.maximum_offset
                }) {
                    initialized.insert(range);
                }
            }
        }
        let mut initialized = initial_writes[0].union(&initial_writes[1]);
        initialized.insert(frozen);
        initialized.insert(ByteRange::new(layout.control_base, layout.control_size));
        let seal = &fragment.seals[hart];
        for access in fragment.local_accesses[hart]
            .iter()
            .filter(|access| seal.body_start <= access.ordinal && access.ordinal < seal.body_end)
        {
            let range = local_access_envelope(access);
            if !access.write && !contains(&initialized, range) {
                return Err(invalid(
                    "BODY reads bytes not established by this instance or the immutable environment",
                ));
            }
            if access.write {
                if access.dynamic.is_none_or(|dynamic| {
                    dynamic.domain.minimum_offset == dynamic.domain.maximum_offset
                }) {
                    initialized.insert(range);
                }
            }
        }
    }
    Ok(())
}

fn validate_publication_progress(
    fragment: &PairFragment,
    layout: &FragmentLayout,
    word_writers: &BTreeMap<u64, (usize, usize)>,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let mut events = BTreeSet::new();
    let mut publications = Vec::new();
    for (offset, writer) in word_writers {
        let readers = fragment
            .polls
            .iter()
            .filter(|poll| poll.byte_offset == *offset)
            .collect::<Vec<_>>();
        if readers.len() != 1 || readers[0].hart_id as usize == writer.0 {
            return Err(invalid(
                "one-shot publication requires exactly one peer wait site",
            ));
        }
    }
    let image = initial_byte_image(fragment, code)?;
    for poll in &fragment.polls {
        let hart = poll.hart_id as usize;
        let writer = if poll.byte_offset >= layout.control_base {
            *word_writers
                .get(&poll.byte_offset)
                .ok_or_else(|| invalid("poll has no one-shot writer"))?
        } else {
            if fragment.kind != FragmentKind::OrderedShared
                || poll.load_ordinal < fragment.seals[hart].body_start
                || poll.branch_ordinal >= fragment.seals[hart].body_end
                || image_value(&image, poll.byte_offset, 4) != Some(0)
            {
                return Err(invalid(
                    "data polling requires its fixed zero-to-one litmus publication",
                ));
            }
            let writers = fragment
                .local_accesses
                .iter()
                .enumerate()
                .flat_map(|(owner, accesses)| {
                    accesses.iter().filter_map(move |access| {
                        (access.write
                            && access.ordinal >= fragment.seals[owner].body_start
                            && access.ordinal < fragment.seals[owner].body_end
                            && ByteRange::new(access.offset, u64::from(access.width_bytes))
                                .overlaps(&ByteRange::new(poll.byte_offset, 4)))
                        .then_some((owner, access))
                    })
                })
                .collect::<Vec<_>>();
            let valid_writer = |(owner, access): &(usize, &LocalAccess)| {
                *owner != hart
                    && access.offset == poll.byte_offset
                    && access.width_bytes == 4
                    && fragment
                        .instruction_roles
                        .get(*owner)
                        .and_then(|roles| roles.get(access.ordinal))
                        == Some(&FragmentInstructionRole::RequiredStep)
                    && code
                        .get(*owner)
                        .and_then(|instructions| instructions.get(access.ordinal))
                        .zip(states.get(*owner).and_then(|hart_states| hart_states.get(access.ordinal)))
                        .is_some_and(|(instruction, state)| {
                            data_value(instruction, state) == Value::Constant(1)
                        })
            };
            let s11_alternative_publications = fragment.kind == FragmentKind::OrderedShared
                && fragment.variant == "control-dependency-cycle";
            let valid_publication_set = if s11_alternative_publications {
                // S11's fixed LocalCFG proof has already established a forward
                // diamond whose two mutually exclusive arms each publish the
                // same zero-to-one value. The local memory skeleton therefore
                // contains two static writer sites, while every normal path
                // executes exactly one of them.
                writers.len() == 2 && writers.iter().all(valid_writer)
            } else {
                writers.len() == 1 && writers.iter().all(valid_writer)
            };
            if !valid_publication_set {
                return Err(invalid(
                    "a data poll must have one peer writer of exactly one and no second version",
                ));
            }
            // Treat S11's two path-exclusive stores as one logical publication
            // event in this progress graph. Their equivalent address/value
            // and exactly-one-per-path property were independently verified
            // above; ordinary write events remain fully observable elsewhere.
            (writers[0].0, writers[0].1.ordinal)
        };
        let reader = (hart, poll.load_ordinal);
        events.insert(writer);
        events.insert(reader);
        publications.push((writer, reader));
    }
    // Logical successful observations follow their publications. Combined
    // with both local streams, a cycle identifies a wait-before-publish
    // deadlock without relying on a lucky runner schedule.
    let events = events.into_iter().collect::<Vec<_>>();
    let indices = events
        .iter()
        .enumerate()
        .map(|(index, event)| (*event, index))
        .collect::<BTreeMap<_, _>>();
    let mut edges = vec![BTreeSet::new(); events.len()];
    for hart in 0..2 {
        let sites = events
            .iter()
            .enumerate()
            .filter_map(|(index, event)| (event.0 == hart).then_some(index))
            .collect::<Vec<_>>();
        for pair in sites.windows(2) {
            edges[pair[0]].insert(pair[1]);
        }
    }
    for (writer, reader) in publications {
        edges[indices[&writer]].insert(indices[&reader]);
    }
    let mut degree = vec![0usize; events.len()];
    for next in &edges {
        for node in next {
            degree[*node] += 1;
        }
    }
    let mut pending = degree
        .iter()
        .enumerate()
        .filter_map(|(index, value)| (*value == 0).then_some(index))
        .collect::<Vec<_>>();
    let mut seen = 0;
    while let Some(node) = pending.pop() {
        seen += 1;
        for next in &edges[node] {
            degree[*next] -= 1;
            if degree[*next] == 0 {
                pending.push(*next);
            }
        }
    }
    if seen != events.len() {
        return Err(invalid(
            "publication/wait dependencies contain a progress cycle",
        ));
    }
    Ok(())
}

/// Validate the concrete V9 FP fflags slot independently of the Scene/Slot
/// annotation. The named emitter span only identifies the proposed range;
/// decoded instructions, source value, dependencies, roles and cleanup are
/// checked against the final traceable stream.
fn validate_fp_fflags_dataflow_slot(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
    code: &[&RiscvInstruction],
) -> Result<bool, FragmentValidationError> {
    const SLOT_ID: &str = "fp-fflags-dataflow";
    let spans = fragment
        .scene_spans
        .get(hart)
        .ok_or_else(|| invalid("fp-rounding has no Scene/Slot span table"))?
        .iter()
        .filter(|span| span.slot_id == SLOT_ID)
        .collect::<Vec<_>>();
    let v9_request_gate = request.rng_scheme.uses_isolated_v9_behavior()
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
        && request.capabilities.fp
        && request.execution_profile.admits_fp()
        && !request.supported_fp_opcodes().is_empty()
        && ["csrrw", "csrrs", "add"]
            .iter()
            .all(|mnemonic| request.supports_instruction(mnemonic))
        && request
            .alu_ops
            .iter()
            .any(|mnemonic| mnemonic.eq_ignore_ascii_case("add"));
    let expected_gate = spec.map_or(v9_request_gate, |spec| {
        request.admits_fp_fflags_dataflow(spec)
    });
    if spans.is_empty() {
        if expected_gate {
            return Err(invalid(
                "eligible V9 fp-rounding instance omitted its required fflags dataflow slot",
            ));
        }
        return Ok(false);
    }
    if spans.len() != 1 || !expected_gate {
        return Err(invalid(
            "fflags dataflow slot is duplicated or not admitted by the V9 slot gate",
        ));
    }
    if request.randomization != super::spec::FragmentRandomization::On
        || request.body_length_range.max == 0
        || !request.capabilities.fp
        || !request.execution_profile.admits_fp()
        || request.supported_fp_opcodes().is_empty()
        || !request.supports_instruction("csrrw")
        || !request.supports_instruction("csrrs")
        || !request.supports_instruction("add")
        || !request
            .alu_ops
            .iter()
            .any(|mnemonic| mnemonic.eq_ignore_ascii_case("add"))
    {
        return Err(invalid(
            "fflags dataflow slot lacks its V9 FP/CSR/ADD request contract",
        ));
    }

    let span = spans[0];
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("fflags dataflow slot has no sealed hart boundaries"))?;
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("fflags dataflow slot has no instruction roles"))?;
    let registers = request.registers;
    let prewrite_observation = span
        .first_ordinal
        .checked_sub(1)
        .ok_or_else(|| invalid("fflags dataflow slot has no pre-write observation"))?;
    let source = span.first_ordinal;
    let csr_write = source + 1;
    let readback = csr_write + 1;
    let consumer = readback + 1;
    let source_value = match code.get(source).copied() {
        Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
            rd, immediate, ..
        })) if rd.to_string() == format!("x{}", registers.value) => immediate.as_i64(),
        _ => {
            return Err(invalid(
                "fflags dataflow producer is not its bounded GPR input",
            ));
        }
    };
    let expected_sites = [
        (
            prewrite_observation,
            format!("csrrs x{}, fflags, x0", registers.accumulator),
        ),
        (
            csr_write,
            format!("csrrw x{}, fflags, x{}", registers.data, registers.value),
        ),
        (readback, format!("csrrs x{}, fflags, x0", registers.result)),
        (
            consumer,
            format!(
                "add x{}, x{}, x{}",
                registers.accumulator, registers.result, registers.value
            ),
        ),
    ];
    if !(1..=31).contains(&source_value)
        || span.end_ordinal != consumer + 1
        || prewrite_observation < seal.body_start
        || span.first_ordinal < seal.body_start
        || span.end_ordinal > seal.body_end
        || seal.body_end > code.len()
        || expected_sites.iter().any(|(ordinal, assembly)| {
            code.get(*ordinal)
                .is_none_or(|instruction| !matches_assembly(instruction, request, assembly))
                || roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        })
        || roles.get(source) != Some(&FragmentInstructionRole::RequiredStep)
    {
        return Err(invalid(
            "fflags dataflow span does not contain the required observed input, CSR write/readback and ADD chain",
        ));
    }
    let cleanup_sites = (consumer + 1..seal.body_end)
        .filter(|ordinal| {
        code.get(*ordinal)
            .is_some_and(|instruction| matches_assembly(instruction, request, "csrrwi x0, fcsr, 0"))
            && roles.get(*ordinal) == Some(&FragmentInstructionRole::RequiredStep)
        })
        .collect::<Vec<_>>();
    let [cleanup_ordinal] = cleanup_sites.as_slice() else {
        return Err(invalid(
            "fflags dataflow chain has no unique required fcsr cleanup before DONE",
        ));
    };

    // Replay the modeled CSR aliases from the sealed instruction stream. The
    // ordinary FP body may leave fflags unknown, but the admitted CSRRW must
    // rebuild its value from the request-bounded GPR source while preserving
    // frm; fcsr must then reflect both field views, and the final fcsr write
    // must clear all three observable views before DONE.
    let mut csr_state = RegisterValues::new_with_xlen(request.xlen);
    for (ordinal, instruction) in code.iter().take(*cleanup_ordinal + 1).enumerate() {
        csr_state.advance_at(instruction, ordinal);
        if ordinal == csr_write {
            let frm = csr_state
                .exact_modeled_fp_csr_value("frm")
                .ok_or_else(|| invalid("fflags write lost the modeled frm field"))?;
            if frm > 4
                || csr_state.exact_modeled_fp_csr_value("fflags")
                    != Some(source_value as u8)
                || csr_state.exact_modeled_fp_csr_value("fcsr")
                    != Some((source_value as u8) | (frm << 5))
            {
                return Err(invalid(
                    "fflags write did not rebuild the fcsr alias from fflags and preserved frm",
                ));
            }
        }
        if ordinal == readback
            && (csr_state.0[registers.result as usize]
                != Value::Constant(source_value as u64)
                || csr_state.knowledge(registers.result)
                    != RegisterKnowledge::DeterministicUnknown)
        {
            return Err(invalid(
                "fflags CSR readback was not reconstructed from the written field value",
            ));
        }
        if ordinal == *cleanup_ordinal
            && (csr_state.exact_modeled_fp_csr_value("fflags") != Some(0)
                || csr_state.exact_modeled_fp_csr_value("frm") != Some(0)
                || csr_state.exact_modeled_fp_csr_value("fcsr") != Some(0))
        {
            return Err(invalid(
                "fcsr cleanup did not clear the modeled fflags/frm aliases before DONE",
            ));
        }
    }
    Ok(true)
}

/// Rebuild the scalar floating-point CSR aliases through the capsule's final
/// required `fcsr=0` restore. The ordered FP projection already constrains the
/// instruction family and operand forms; this check also proves that every
/// admitted arithmetic/CSR effect before DONE is closed by the actual alias
/// transfer, and that no later instruction can dirty the restored state.
fn validate_fp_done_restore_state(
    request: &FragmentProgramRequest,
    code: &[&RiscvInstruction],
    roles: &[FragmentInstructionRole],
    seal: &riscv_instruction_types::FragmentHartSealRecord,
    projected: &[(usize, &&RiscvInstruction)],
) -> Result<(), FragmentValidationError> {
    if seal.body_start > seal.body_end
        || seal.body_end > code.len()
        || roles.len() != code.len()
    {
        return Err(invalid(
            "FP DONE-state restoration has incomplete sealed instruction boundaries",
        ));
    }

    let cleanup_sites = projected
        .iter()
        .filter(|(ordinal, instruction)| {
            seal.body_start <= *ordinal
                && *ordinal < seal.body_end
                && matches_assembly(instruction, request, "csrrwi x0, fcsr, 0")
        })
        .map(|(ordinal, _)| *ordinal)
        .collect::<Vec<_>>();
    let [cleanup_ordinal] = cleanup_sites.as_slice() else {
        return Err(invalid(
            "FP rounding capsule has no unique in-BODY fcsr restore before DONE",
        ));
    };
    if roles.get(*cleanup_ordinal) != Some(&FragmentInstructionRole::RequiredStep) {
        return Err(invalid(
            "FP fcsr restore must be a required normal step before DONE",
        ));
    }

    let mut csr_state = RegisterValues::new_with_xlen(request.xlen);
    for (ordinal, instruction) in code.iter().take(*cleanup_ordinal + 1).enumerate() {
        csr_state.advance_at(instruction, ordinal);
    }
    if csr_state.exact_modeled_fp_csr_value("fflags") != Some(0)
        || csr_state.exact_modeled_fp_csr_value("frm") != Some(0)
        || csr_state.exact_modeled_fp_csr_value("fcsr") != Some(0)
    {
        return Err(invalid(
            "FP fcsr restore does not rebuild zero fflags/frm/fcsr alias state before DONE",
        ));
    }

    // FCLASS is the capsule's only FP instruction after cleanup and does not
    // accrue exception flags. Any other post-restore FP/CSR operation could
    // make the final architectural state differ from this reconstructed
    // baseline, so it is rejected even if its destination is later overwritten.
    let classification_forms = request
        .supported_fp_to_gpr_classification_opcodes()
        .into_iter()
        .collect::<BTreeSet<_>>();
    for (ordinal, instruction) in code.iter().enumerate().skip(*cleanup_ordinal + 1) {
        let metadata = instruction.instruction_metadata();
        let csr_effect = metadata.is_some_and(|metadata| {
            metadata.reads_csr() || metadata.writes_csr()
        }) || instruction
            .to_string()
            .split_whitespace()
            .next()
            .is_some_and(|mnemonic| mnemonic.starts_with("csr"));
        if csr_effect {
            return Err(invalid(
                "FP/CSR state is accessed after the capsule's DONE restore",
            ));
        }
        if metadata.is_some_and(|metadata| metadata.touches_floating_point()) {
            let mnemonic = metadata.map(|metadata| metadata.mnemonic());
            let is_pure_classification = mnemonic.is_some_and(|mnemonic| {
                classification_forms
                    .iter()
                    .any(|form| form.eq_ignore_ascii_case(mnemonic))
            });
            if !is_pure_classification
                || roles.get(ordinal) != Some(&FragmentInstructionRole::RequiredStep)
            {
                return Err(invalid(
                    "only required, flag-preserving FP classification may follow the fcsr restore",
                ));
            }
        }
    }
    Ok(())
}

/// Independently reconstruct the V14 binary32 GPR/FP/private-memory chain.
/// The FP store and load must refer to the same four private bytes, the load's
/// four byte-source records must identify that exact store, and the loaded
/// value must cross back to a GPR and feed one admitted ordinary ALU write.
fn validate_fp_private_memory_gpr_dataflow(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
    code: &[&RiscvInstruction],
    states: &[RegisterValues],
) -> Result<bool, FragmentValidationError> {
    let r = request.registers;
    let single_precision_target = ["fcvt.w.s", "fcvt.wu.s", "fcvt.l.s", "fcvt.lu.s"]
        .iter()
        .any(|mnemonic| {
            request.supports_instruction(mnemonic)
                && code.iter().any(|instruction| {
                    matches_assembly(
                        instruction,
                        request,
                        &format!("{mnemonic} x{}, f0, dyn", r.result),
                    )
                })
        });
    let descriptor_gate = spec.is_some_and(|spec| {
        request.admits_fp_private_memory_gpr_dataflow(spec)
    });
    let (private_base, private_size) = if spec.is_some_and(|spec| {
        spec.layout_policy == super::spec::LayoutPolicy::Exchangeable
    }) {
        request.layout.private_region((1 - hart) as u32)
    } else {
        request.layout.private_region(hart as u32)
    };
    let expected_gate = descriptor_gate
        && single_precision_target
        && private_size >= 8
        && private_base % 4 == 0;
    let store_text = format!("fsw f3, 0(x{})", r.address);
    let load_text = format!("flw f4, 0(x{})", r.address);
    let store_sites = code
        .iter()
        .enumerate()
        .filter_map(|(ordinal, instruction)| {
            matches_assembly(instruction, request, &store_text).then_some(ordinal)
        })
        .collect::<Vec<_>>();
    if store_sites.is_empty() {
        if expected_gate {
            return Err(invalid(
                "eligible V14 FP/private-memory/GPR chain is absent from the binary32 BODY",
            ));
        }
        return Ok(false);
    }
    if !expected_gate || store_sites.len() != 1 {
        return Err(invalid(
            "V14 FP private store is duplicated or outside its request, precision, and resource gate",
        ));
    }
    let store_ordinal = store_sites[0];
    let load_ordinal = store_ordinal + 1;
    let gpr_move_ordinal = load_ordinal + 1;
    let consumer_ordinal = gpr_move_ordinal + 1;
    if !code
        .get(load_ordinal)
        .is_some_and(|instruction| matches_assembly(instruction, request, &load_text))
        || !code.get(gpr_move_ordinal).is_some_and(|instruction| {
            matches_assembly(
                instruction,
                request,
                &format!("fmv.x.w x{}, f4", r.result),
            )
        })
    {
        return Err(invalid(
            "V14 FP private round trip must be an adjacent FSW/FLW/FMV.X.W sequence",
        ));
    }
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("V14 FP private chain has no sealed hart boundaries"))?;
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("V14 FP private chain has no instruction roles"))?;
    if fragment.local_accesses.len() != 2
        || states.len() != seal.end
        || store_ordinal < seal.body_start
        || consumer_ordinal >= seal.body_end
        || [store_ordinal, load_ordinal, gpr_move_ordinal]
            .iter()
            .any(|ordinal| roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep))
        || roles.get(consumer_ordinal) != Some(&FragmentInstructionRole::RandomBody)
    {
        return Err(invalid(
            "V14 FP private chain escapes BODY or uses an incorrect architectural event role",
        ));
    }
    let store_accesses = fragment.local_accesses[hart]
        .iter()
        .filter(|access| access.ordinal == store_ordinal)
        .collect::<Vec<_>>();
    let load_accesses = fragment.local_accesses[hart]
        .iter()
        .filter(|access| access.ordinal == load_ordinal)
        .collect::<Vec<_>>();
    let [store_access] = store_accesses.as_slice() else {
        return Err(invalid(
            "V14 FSW must have exactly one declared local memory event",
        ));
    };
    let [load_access] = load_accesses.as_slice() else {
        return Err(invalid(
            "V14 FLW must have exactly one declared local memory event",
        ));
    };
    if store_access.offset != private_base
        || load_access.offset != private_base
        || store_access.width_bytes != 4
        || load_access.width_bytes != 4
        || !store_access.write
        || load_access.write
        || store_access.poll
        || load_access.poll
        || store_access.dynamic.is_some()
        || load_access.dynamic.is_some()
    {
        return Err(invalid(
            "V14 FP round trip must use the aligned private word at the start of the hart window",
        ));
    }
    let latest_writer_before = |before: usize, bank: RegisterBank, register: u8| {
        (0..before).rev().find(|ordinal| {
            code.get(*ordinal).is_some_and(|instruction| {
                instruction.register_operands().iter().any(|operand| {
                    operand.usage == RuntimeOperandUsage::Destination
                        && operand.register.bank == bank
                        && operand.register.physical_number == register
                })
            })
        })
    };
    let fp_producer = latest_writer_before(store_ordinal, RegisterBank::FloatingPoint, 3)
        .ok_or_else(|| invalid("V14 FSW source has no FPR3 producer"))?;
    if !matches_assembly(
        code[fp_producer],
        request,
        &format!("fmv.w.x f3, x{}", r.value),
    )
        || code[store_ordinal]
            .register_operands()
            .iter()
            .all(|operand| {
                operand.register.bank != RegisterBank::FloatingPoint
                    || operand.register.physical_number != 3
                    || operand.usage != RuntimeOperandUsage::Source
            })
    {
        return Err(invalid(
            "V14 FSW must store the latest binary32 value produced by FMV.W.X",
        ));
    }
    let input_writer = latest_writer_before(fp_producer, RegisterBank::Integer, r.value)
        .ok_or_else(|| invalid("V14 FMV.W.X source has no GPR producer"))?;
    let input_bits = match code.get(input_writer).copied() {
        Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
            rd,
            immediate,
            ..
        })) if rd.to_string() == format!("x{}", r.value) => immediate.as_i64(),
        _ => -1,
    };
    if !FP_GPR_MOVE_INPUTS
        .iter()
        .any(|bits| i64::from(*bits) == input_bits)
        || code[fp_producer]
            .register_operands()
            .iter()
            .all(|operand| {
                operand.register.bank != RegisterBank::Integer
                    || operand.register.physical_number != r.value
                    || operand.usage != RuntimeOperandUsage::Source
            })
    {
        return Err(invalid(
            "V14 GPR-to-FP producer input is outside the finite binary32 domain",
        ));
    }
    if input_writer < seal.body_start
        || fp_producer < seal.body_start
        || [input_writer, fp_producer]
            .iter()
            .any(|ordinal| roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep))
    {
        return Err(invalid(
            "V14 FP input producer and GPR/FPR bridge must be required BODY steps",
        ));
    }
    for byte in 0..4 {
        let source = states[load_ordinal]
            .memory_byte_source(private_base + u64::from(byte))
            .ok_or_else(|| invalid("V14 FLW has incomplete byte-source evidence"))?;
        if source.store_site != Some(store_ordinal)
            || source.store_byte_index != byte
        {
            return Err(invalid(
                "V14 FLW does not read all four bytes from its exact immediately preceding FSW",
            ));
        }
    }
    let consumer = code
        .get(consumer_ordinal)
        .copied()
        .ok_or_else(|| invalid("V14 FMV.X.W has no ordinary ALU consumer"))?;
    let consumer_name = consumer
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic())
        .ok_or_else(|| invalid("V14 GPR consumer is not a catalogued ALU instruction"))?;
    let allowed_consumers = spec
        .map(|spec| request.fp_private_memory_gpr_consumers(spec))
        .unwrap_or_default();
    if !is_randomized_gpr_alu(consumer, request)
        || !allowed_consumers
            .iter()
            .any(|mnemonic| mnemonic.eq_ignore_ascii_case(consumer_name))
        || !consumer.register_operands().iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number == r.result
                && operand.usage == RuntimeOperandUsage::Source
        })
        || latest_writer_before(consumer_ordinal, RegisterBank::Integer, r.result)
            != Some(gpr_move_ordinal)
    {
        return Err(invalid(
            "V14 FP load result is not consumed by a request-weighted ordinary GPR ALU site",
        ));
    }
    Ok(true)
}

/// Independently validate the bounded V11 GPR/FPR bit-move chain. The input
/// is constrained to known finite binary32 encodings, the FP operation is a
/// supported sign-injection form (so it cannot create flags or depend on FRM),
/// and every cross-bank edge is rebound to the latest architectural register
/// version in the sealed stream.
fn validate_fp_gpr_bit_dataflow_slot(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
    code: &[&RiscvInstruction],
) -> Result<Option<String>, FragmentValidationError> {
    const SLOT_ID: &str = "fp-gpr-bit-dataflow";
    let spans = fragment
        .scene_spans
        .get(hart)
        .ok_or_else(|| invalid("fp-rounding has no Scene/Slot span table"))?
        .iter()
        .filter(|span| span.slot_id == SLOT_ID)
        .collect::<Vec<_>>();
    let request_gate = {
        let weighted = |mnemonic: &str| {
            request.alu_ops.iter().any(|candidate| {
                candidate.eq_ignore_ascii_case(mnemonic)
                    && request.supports_instruction(candidate)
            })
        };
        request.rng_scheme.uses_isolated_v11_behavior()
            && request.randomization == super::spec::FragmentRandomization::On
            && request.body_length_range.max > 0
            && request.capabilities.fp
            && request.execution_profile.admits_fp()
            && request
                .execution_profile
                .flen_bits
                .is_some_and(|flen| flen >= 32)
            && ["fmv.w.x", "fmv.x.w", "addi", "add"]
                .iter()
                .all(|mnemonic| request.supports_instruction(mnemonic))
            && !request.supported_fp_opcodes().is_empty()
            && !request.supported_fp_gpr_move_operations().is_empty()
            && weighted("addi")
            && weighted("add")
    };
    let expected_gate =
        spec.map_or(request_gate, |spec| request.admits_fp_gpr_move_dataflow(spec));
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("GPR/FPR bit-move slot has no sealed hart boundaries"))?;
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("GPR/FPR bit-move slot has no instruction roles"))?;
    if fragment.seals.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.scene_spans.len() != 2
        || code.len() != seal.end
        || roles.len() != seal.end
        || seal.body_start > seal.body_end
        || seal.body_end > seal.end
    {
        return Err(invalid(
            "GPR/FPR bit-move verifier requires a complete sealed two-hart instruction stream",
        ));
    }
    let registers = request.registers;
    let fp_operations = request.supported_fp_gpr_move_operations();
    let immediate_at = |ordinal: usize, destination: u8| {
        match code.get(ordinal).copied() {
            Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                rd, immediate, ..
            })) if rd.to_string() == format!("x{destination}") => Some(immediate.as_i64()),
            _ => None,
        }
    };
    // Locate the contract from the sealed instruction stream itself. The
    // emitter span is checked against this reconstructed range below; it is
    // not used as the source of the slot's location or dependencies.
    let last_start = seal.body_end.checked_sub(8);
    let discovered = last_start
        .filter(|last| *last >= seal.body_start)
        .into_iter()
        .flat_map(|last| seal.body_start..=last)
        .filter_map(|candidate| {
            let input = immediate_at(candidate, registers.value)?;
            if !FP_GPR_MOVE_INPUTS
                .iter()
                .any(|bits| i64::from(*bits) == input)
                || !matches_assembly(
                    code.get(candidate + 1)?,
                    request,
                    &format!("addi x{}, x{}, 0", registers.data, registers.value),
                )
                || !matches_assembly(
                    code.get(candidate + 2)?,
                    request,
                    &format!("fmv.w.x f3, x{}", registers.data),
                )
                || immediate_at(candidate + 3, registers.value) != Some(0x3f00_0000)
                || !matches_assembly(
                    code.get(candidate + 4)?,
                    request,
                    &format!("fmv.w.x f4, x{}", registers.value),
                )
                || !fp_operations.iter().any(|operation| {
                    code.get(candidate + 5).is_some_and(|instruction| {
                        matches_assembly(
                            instruction,
                            request,
                            &format!("{operation} f3, f3, f4"),
                        )
                    })
                })
                || !matches_assembly(
                    code.get(candidate + 6)?,
                    request,
                    &format!("fmv.x.w x{}, f3", registers.result),
                )
                || !matches_assembly(
                    code.get(candidate + 7)?,
                    request,
                    &format!("add x{}, x{}, x{}", registers.value, registers.result, registers.data),
                )
            {
                return None;
            }
            Some(candidate)
        })
        .collect::<Vec<_>>();
    if spans.is_empty() {
        if expected_gate || !discovered.is_empty() {
            return Err(invalid(
                "eligible V11 GPR/FPR chain is absent from its named Scene/Slot span",
            ));
        }
        return Ok(None);
    }
    if spans.len() != 1 || !expected_gate {
        return Err(invalid(
            "GPR/FPR bit-move slot is duplicated or outside the V11 capability gate",
        ));
    }
    if registers.value == registers.data
        || registers.value == registers.result
        || registers.data == registers.result
    {
        return Err(invalid(
            "GPR/FPR bit-move chain requires three distinct logical GPR roles",
        ));
    }
    let [discovered_first] = discovered.as_slice() else {
        return Err(invalid(
            "sealed instruction stream does not contain exactly one complete bounded GPR/FPR chain",
        ));
    };
    let span = spans[0];
    if span.first_ordinal != *discovered_first
        || span.end_ordinal != *discovered_first + 8
    {
        return Err(invalid(
            "named GPR/FPR Scene/Slot span differs from the independently reconstructed sealed range",
        ));
    }
    let first = span.first_ordinal;
    let seed_value = match code.get(first).copied() {
        Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
            rd, immediate, ..
        })) if rd.to_string() == format!("x{}", registers.value) => immediate.as_i64(),
        _ => {
            return Err(invalid(
                "GPR/FPR bit-move producer must start with its bounded GPR input",
            ));
        }
    };
    let Some(input_bits) = FP_GPR_MOVE_INPUTS
        .iter()
        .copied()
        .find(|bits| u64::from(*bits) == seed_value as u64)
    else {
        return Err(invalid(
            "GPR/FPR bit-move producer input is outside the finite binary32 domain",
        ));
    };
    let fp_operation_ordinal = first + 5;
    let fp_operation = request
        .supported_fp_gpr_move_operations()
        .into_iter()
        .find(|operation| {
            code.get(fp_operation_ordinal).is_some_and(|instruction| {
                matches_assembly(instruction, request, &format!("{operation} f3, f3, f4"))
            })
        })
        .ok_or_else(|| {
            invalid("GPR/FPR bridge operation is not a supported finite sign-injection form")
        })?;
    let sites = [
        (
            first + 1,
            format!("addi x{}, x{}, 0", registers.data, registers.value),
        ),
        (first + 2, format!("fmv.w.x f3, x{}", registers.data)),
        (first + 4, format!("fmv.w.x f4, x{}", registers.value)),
        (fp_operation_ordinal, format!("{fp_operation} f3, f3, f4")),
        (first + 6, format!("fmv.x.w x{}, f3", registers.result)),
        (
            first + 7,
            format!("add x{}, x{}, x{}", registers.value, registers.result, registers.data),
        ),
    ];
    let aux_value = match code.get(first + 3).copied() {
        Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
            rd, immediate, ..
        })) if rd.to_string() == format!("x{}", registers.value) => immediate.as_i64(),
        _ => -1,
    };
    if input_bits == 0
        || aux_value != 0x3f00_0000
        || span.end_ordinal != first + 8
        || first < seal.body_start
        || span.end_ordinal > seal.body_end
        || seal.body_end > code.len()
        || roles
            .get(first..first + 8)
            .is_none_or(|slot_roles| {
                slot_roles
                    .iter()
                    .any(|role| *role != FragmentInstructionRole::RequiredStep)
            })
        || sites.iter().any(|(ordinal, assembly)| {
            code.get(*ordinal)
                .is_none_or(|instruction| !matches_assembly(instruction, request, assembly))
                || roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        })
        || roles.get(first) != Some(&FragmentInstructionRole::RequiredStep)
    {
        return Err(invalid(
            "GPR/FPR bit-move span does not match its bounded producer, FP operation and ordinary consumer",
        ));
    }
    let latest_writer_before = |before: usize, bank, register: u8| {
        (0..before).rev().find(|ordinal| {
            code.get(*ordinal).is_some_and(|instruction| {
                instruction.register_operands().iter().any(|operand| {
                    operand.usage == RuntimeOperandUsage::Destination
                        && operand.register.bank == bank
                        && operand.register.physical_number == register
                })
            })
        })
    };
    let edge_uses_latest = |consumer: usize, bank, register: u8, producer: usize| {
        code.get(consumer).is_some_and(|instruction| {
            instruction.register_operands().iter().any(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && operand.register.bank == bank
                    && operand.register.physical_number == register
            })
        }) && latest_writer_before(consumer, bank, register) == Some(producer)
    };
    let source_version_edges = [
        // Ordinary GPR input -> ADDI producer -> FMV.W.X source.
        edge_uses_latest(first + 1, RegisterBank::Integer, registers.value, first),
        edge_uses_latest(first + 2, RegisterBank::Integer, registers.data, first + 1),
        // The exact auxiliary binary32 constant feeds the second FP source.
        edge_uses_latest(first + 4, RegisterBank::Integer, registers.value, first + 3),
        // Both FP source versions feed the sign-injection target.
        edge_uses_latest(fp_operation_ordinal, RegisterBank::FloatingPoint, 3, first + 2),
        edge_uses_latest(fp_operation_ordinal, RegisterBank::FloatingPoint, 4, first + 4),
        // The updated FPR value crosses back to a GPR and both GPR versions
        // are consumed by the ordinary ADD result.
        edge_uses_latest(first + 6, RegisterBank::FloatingPoint, 3, fp_operation_ordinal),
        edge_uses_latest(first + 7, RegisterBank::Integer, registers.result, first + 6),
        edge_uses_latest(first + 7, RegisterBank::Integer, registers.data, first + 1),
    ];
    if source_version_edges.iter().any(|valid| !valid) {
        return Err(invalid(
            "GPR/FPR bit-move chain source operands do not resolve to the latest sealed producer versions",
        ));
    }
    let fcsr_initializers = (0..first)
        .filter(|ordinal| {
            code.get(*ordinal).is_some_and(|instruction| {
                matches_assembly(instruction, request, "csrrwi x0, fcsr, 0")
            })
        })
        .collect::<Vec<_>>();
    let fcsr_restores = (span.end_ordinal..seal.body_end)
        .filter(|ordinal| {
            code.get(*ordinal).is_some_and(|instruction| {
                matches_assembly(instruction, request, "csrrwi x0, fcsr, 0")
            })
        })
        .collect::<Vec<_>>();
    let [fcsr_initialize] = fcsr_initializers.as_slice() else {
        return Err(invalid(
            "GPR/FPR bit-move chain has no unique in-BODY fcsr initialization",
        ));
    };
    let [fcsr_restore] = fcsr_restores.as_slice() else {
        return Err(invalid(
            "GPR/FPR bit-move chain has no unique in-BODY fcsr restoration before DONE",
        ));
    };
    if *fcsr_initialize >= seal.body_start
        || roles.get(*fcsr_initialize) != Some(&FragmentInstructionRole::RequiredStep)
        || roles.get(*fcsr_restore) != Some(&FragmentInstructionRole::RequiredStep)
    {
        return Err(invalid(
            "GPR/FPR bit-move fcsr boundaries are not protected required steps",
        ));
    }
    Ok(Some(fp_operation))
}

/// Return the exact stateful-instruction projection emitted by the V3 FP
/// capsule. V3 adds an optional private FP store/load round trip and closes
/// each adjacent FP operation pair through a GPR conversion and ALU producer.
/// The ordinary validator checks the intervening GPR instructions separately;
/// this projection keeps the FP/CSR sequence ordered and request-supported.
/// Check that V36 consumes the actual sealed S21 accrued-FFLAGS readback with
/// one request-supported GPR operation. The value remains deterministic-unknown:
/// this validates a dependency, not an FP result or exact flag-bit oracle.
fn validate_fp_accrued_flags_consumer_span(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
    code: &[&RiscvInstruction],
    states: &[RegisterValues],
) -> Result<(), FragmentValidationError> {
    let spans = fragment
        .scene_spans
        .get(hart)
        .ok_or_else(|| invalid("fp-rounding has no Scene/Slot span table"))?
        .iter()
        .filter(|span| span.slot_id == FP_ACCRUED_FLAGS_CONSUMER_SPAN_ID)
        .collect::<Vec<_>>();
    let enabled = spec.map_or(!spans.is_empty(), |spec| {
        request.admits_fp_accrued_flags_consumer(spec)
    });
    if spans.len() != usize::from(enabled) {
        return Err(invalid(
            "V36 S21 accrued-FFLAGS consumer span presence differs from its request gate",
        ));
    }
    if !enabled {
        return Ok(());
    }
    let [span] = spans.as_slice() else {
        return Err(invalid("V36 S21 accrued-FFLAGS consumer is not unique"));
    };
    let seal = &fragment.seals[hart];
    let roles = &fragment.instruction_roles[hart];
    let registers = request.registers;
    if span.end_ordinal.checked_sub(span.first_ordinal) != Some(1)
        || span.first_ordinal == 0
        || span.first_ordinal < seal.body_start
        || span.end_ordinal > seal.body_end
        || span.end_ordinal >= states.len()
        || roles.get(span.first_ordinal) != Some(&FragmentInstructionRole::RandomBody)
    {
        return Err(invalid(
            "V36 S21 accrued-FFLAGS consumer span is not one normal random BODY instruction",
        ));
    }
    let consumer_ordinal = span.first_ordinal;
    let flags_read_ordinal = consumer_ordinal - 1;
    if !matches_assembly(
        code[flags_read_ordinal],
        request,
        &format!("csrrs x{}, fflags, x0", registers.accumulator),
    ) || roles.get(flags_read_ordinal) != Some(&FragmentInstructionRole::RequiredStep)
    {
        return Err(invalid(
            "V36 S21 consumer is not immediately downstream of the actual FP FFLAGS readback",
        ));
    }
    let instruction = code[consumer_ordinal];
    let mnemonic = instruction
        .instruction_metadata()
        .map(|metadata| metadata.mnemonic())
        .ok_or_else(|| invalid("V36 S21 FFLAGS consumer has no decoded GPR ALU metadata"))?;
    let allowed = spec.map_or_else(
        || request.supports_instruction(mnemonic),
        |spec| {
            request
                .fp_private_memory_gpr_consumers(spec)
                .iter()
                .any(|candidate| candidate == mnemonic)
        },
    );
    let sources = instruction
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::Integer
        })
        .map(|operand| operand.register.physical_number)
        .collect::<Vec<_>>();
    if !allowed
        || !is_randomized_gpr_alu(instruction, request)
        || integer_destination(instruction) != Some(registers.result)
        || !sources.contains(&registers.accumulator)
        || states[consumer_ordinal].knowledge(registers.accumulator)
            != RegisterKnowledge::DeterministicUnknown
        || states[consumer_ordinal].knowledge(registers.value)
            == RegisterKnowledge::Uninitialized
        || states[consumer_ordinal + 1].knowledge(registers.result)
            != RegisterKnowledge::DeterministicUnknown
    {
        return Err(invalid(
            "V36 S21 GPR instruction does not consume the symbolic actual-FFLAGS readback version",
        ));
    }
    Ok(())
}

/// Check the optional V29 terminal FP target-consumer span against its sealed
/// range and role contract, and return the FP target ordinal for the ordered
/// extension-state projection below.
fn validate_fp_target_gpr_consumer_span(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
) -> Result<Option<usize>, FragmentValidationError> {
    const SLOT_ID: &str = "fp-target-gpr-consumer";
    let spans = fragment
        .scene_spans
        .get(hart)
        .ok_or_else(|| invalid("fp-rounding has no Scene/Slot span table"))?
        .iter()
        .filter(|span| span.slot_id == SLOT_ID)
        .collect::<Vec<_>>();
    let expected_gate = spec.map_or(!spans.is_empty(), |spec| {
        request.admits_fp_target_gpr_consumer(spec)
    });
    if spans.len() != usize::from(expected_gate) {
        return Err(invalid(
            "V29 FP target-consumer span presence does not match its request capability gate",
        ));
    }
    if !expected_gate {
        return Ok(None);
    }
    let span = spans[0];
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("V29 FP target-consumer span has no sealed hart record"))?;
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("V29 FP target-consumer span has no source roles"))?;
    if span.end_ordinal.checked_sub(span.first_ordinal) != Some(3)
        || span.first_ordinal < seal.body_start
        || span.end_ordinal > seal.body_end
        || roles.get(span.first_ordinal) != Some(&FragmentInstructionRole::RandomBody)
        || roles.get(span.first_ordinal + 1) != Some(&FragmentInstructionRole::RequiredStep)
        || roles.get(span.first_ordinal + 2) != Some(&FragmentInstructionRole::RandomBody)
    {
        return Err(invalid(
            "V29 FP target-consumer span must seal one randomized target, required conversion and randomized consumer",
        ));
    }
    Ok(Some(span.first_ordinal))
}

/// Rebuild the optional V30 S22 consumer tail from the sealed architectural
/// stream. Its first GPR ALU must consume the final scalar private-loadback;
/// each later operation must consume the immediately preceding accumulator
/// version. The named span also proves the tail starts after vector restore
/// and contains no memory or extension-state effects.
fn validate_vector_post_restore_gpr_consumer_span(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    hart: usize,
) -> Result<(), FragmentValidationError> {
    let spans = fragment
        .scene_spans
        .get(hart)
        .ok_or_else(|| invalid("vector-frozen has no Scene/Slot span table"))?
        .iter()
        .filter(|span| span.slot_id == VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID)
        .collect::<Vec<_>>();
    let budget = spec
        .filter(|spec| request.admits_vector_frozen_gpr_consumer_tail(spec))
        .map_or(0, |spec| spec.vector_frozen_gpr_consumer_body_budget);
    if spans.len() != usize::from(budget > 0) {
        return Err(invalid(
            "V30 vector post-restore GPR consumer span presence does not match its per-instance budget",
        ));
    }
    if budget == 0 {
        return Ok(());
    }

    let [span] = spans.as_slice() else {
        return Err(invalid(
            "V30 vector post-restore GPR consumer tail must have one unique span",
        ));
    };
    let seal = fragment
        .seals
        .get(hart)
        .ok_or_else(|| invalid("V30 vector GPR tail has no sealed hart record"))?;
    let roles = fragment
        .instruction_roles
        .get(hart)
        .ok_or_else(|| invalid("V30 vector GPR tail has no instruction-role stream"))?;
    let traceable = site_code(fragment, hart);
    if traceable.len() != seal.end
        || roles.len() != seal.end
        || span.end_ordinal.checked_sub(span.first_ordinal) != Some(budget)
        || span.first_ordinal <= seal.body_start
        || span.end_ordinal > seal.body_end
    {
        return Err(invalid(
            "V30 vector GPR tail does not match its exact per-instance budget inside BODY",
        ));
    }
    if !matches_assembly(
        traceable[span.first_ordinal - 1],
        request,
        "vsetivli x0, 0, 0",
    ) {
        return Err(invalid(
            "V30 vector GPR tail must start immediately after vector control restoration",
        ));
    }

    let result_register = request.registers.result;
    let accumulator_register = request.registers.accumulator;
    let (private_base, private_size) = request.layout.private_region(hart as u32);
    let private_end = private_base
        .checked_add(private_size)
        .ok_or_else(|| invalid("V30 vector private window overflows"))?;
    let result_offset = private_base
        .checked_add(4)
        .filter(|offset| offset.checked_add(4).is_some_and(|end| end <= private_end))
        .ok_or_else(|| invalid("V30 vector scalar result word is outside its private window"))?;
    let accesses = fragment
        .local_accesses
        .get(hart)
        .ok_or_else(|| invalid("V30 vector GPR tail has no local-access evidence"))?;
    if accesses.iter().any(|access| {
        span.first_ordinal <= access.ordinal && access.ordinal < span.end_ordinal
    }) {
        return Err(invalid(
            "V30 vector GPR consumer tail must not perform memory accesses",
        ));
    }
    let loadback = accesses
        .iter()
        .filter(|access| {
            !access.write
                && !access.poll
                && access.dynamic.is_none()
                && access.width_bytes == 4
                && access.offset == result_offset
                && access.ordinal < span.first_ordinal
                && access.ordinal >= seal.body_start
        })
        .filter(|access| {
            traceable
                .get(access.ordinal)
                .is_some_and(|instruction| integer_destination(instruction) == Some(result_register))
        })
        .max_by_key(|access| access.ordinal)
        .ok_or_else(|| {
            invalid("V30 vector GPR tail has no preceding scalar result loadback")
        })?;
    let latest_writer_before = |before: usize, register: u8| {
        traceable
            .iter()
            .take(before)
            .enumerate()
            .rev()
            .find_map(|(ordinal, instruction)| {
                (integer_destination(instruction) == Some(register)).then_some(ordinal)
            })
    };
    if latest_writer_before(span.first_ordinal, result_register) != Some(loadback.ordinal) {
        return Err(invalid(
            "V30 vector GPR tail does not consume the current scalar loadback version",
        ));
    }

    for index in 0..budget {
        let ordinal = span.first_ordinal + index;
        let instruction = traceable[ordinal];
        let descriptor = spec
            .ok_or_else(|| invalid("V30 vector GPR tail has no descriptor"))?;
        let metadata = instruction
            .instruction_metadata()
            .ok_or_else(|| invalid("V30 vector GPR tail instruction has no catalog metadata"))?;
        let mnemonic = metadata.mnemonic();
        if roles[ordinal] != FragmentInstructionRole::RandomBody
            || integer_alu_shape(mnemonic, request.xlen).is_none()
            || request
                .alu_ops
                .iter()
                .find(|candidate| candidate.as_str() == mnemonic)
                .is_none_or(|operation| {
                    !request.supports_instruction(operation)
                        || descriptor
                            .opcode_weights
                            .get(operation)
                            .copied()
                            .unwrap_or(1.0)
                            <= 0.0
                })
            || randomized_gpr_alu_rejection_reason(instruction, request).is_some()
            || integer_destination(instruction) != Some(accumulator_register)
        {
            return Err(invalid(format!(
                "V30 vector GPR tail ordinal {ordinal} is not a positive-weight ordinary GPR ALU write to the accumulator"
            )));
        }
        let required_source = if index == 0 {
            result_register
        } else {
            accumulator_register
        };
        let reads_required_source = instruction.register_operands().iter().any(|operand| {
            operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number == required_source
                && (operand.usage == RuntimeOperandUsage::Source
                    || (operand.usage == RuntimeOperandUsage::Destination
                        && integer_alu_reads_destination(instruction, request)))
        });
        let expected_writer = if index == 0 {
            loadback.ordinal
        } else {
            ordinal - 1
        };
        if !reads_required_source
            || latest_writer_before(ordinal, required_source) != Some(expected_writer)
        {
            return Err(invalid(format!(
                "V30 vector GPR tail ordinal {ordinal} does not consume its required prior GPR version"
            )));
        }
    }
    Ok(())
}

fn fp_rounding_v3_projection(
    request: &FragmentProgramRequest,
    projected: &[(usize, &&RiscvInstruction)],
    has_v9_fflags_chain: bool,
    fp_gpr_move_operation: Option<&str>,
    has_v14_fp_private_memory_gpr_chain: bool,
    fp_target_consumer_ordinal: Option<usize>,
) -> Result<(Vec<String>, usize), FragmentValidationError> {
    use super::spec::FragmentProgramRequest as Request;

    let r = request.registers;
    let conversions = [
        ("fcvt.w.h", ".h"),
        ("fcvt.wu.h", ".h"),
        ("fcvt.l.h", ".h"),
        ("fcvt.lu.h", ".h"),
        ("fcvt.w.s", ".s"),
        ("fcvt.wu.s", ".s"),
        ("fcvt.l.s", ".s"),
        ("fcvt.lu.s", ".s"),
        ("fcvt.w.d", ".d"),
        ("fcvt.wu.d", ".d"),
        ("fcvt.l.d", ".d"),
        ("fcvt.lu.d", ".d"),
        ("fcvt.w.q", ".q"),
        ("fcvt.wu.q", ".q"),
        ("fcvt.l.q", ".q"),
        ("fcvt.lu.q", ".q"),
    ];
    let Some((conversion_index, conversion, precision)) = projected
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, (_, instruction))| {
            conversions.iter().find_map(|(mnemonic, precision)| {
                (request.supports_instruction(mnemonic)
                    && matches_assembly(
                        instruction,
                        request,
                        &format!("{mnemonic} x{}, f0, dyn", r.result),
                    ))
                .then_some((index, *mnemonic, *precision))
            })
        })
    else {
        return Err(invalid(
            "V3 FP state sequence is missing its result conversion",
        ));
    };

    let Some(rounding_mode) = (0..=4).find(|mode| {
        projected.iter().any(|(_, instruction)| {
            matches_assembly(instruction, request, &format!("csrrwi x0, frm, {mode}"))
        })
    }) else {
        return Err(invalid(
            "V3 FP rounding mode must use one of the five architecturally valid static values",
        ));
    };

    let widening = match precision {
        ".h" => Some("fcvt.h.s"),
        ".d" => Some("fcvt.d.s"),
        ".q" => Some("fcvt.q.s"),
        _ => None,
    };
    let mut expected = vec![format!("fmv.w.x f0, x{}", r.value)];
    if let Some(widening) = widening {
        expected.push(if precision == ".h" {
            format!("{widening} f0, f0, rne")
        } else {
            format!("{widening} f0, f0")
        });
    }
    expected.push(format!("fmv.w.x f1, x{}", r.value));
    if let Some(widening) = widening {
        expected.push(if precision == ".h" {
            format!("{widening} f1, f1, rne")
        } else {
            format!("{widening} f1, f1")
        });
    }
    expected.push(format!("fmv.w.x f2, x{}", r.value));
    if let Some(widening) = widening {
        expected.push(if precision == ".h" {
            format!("{widening} f2, f2, rne")
        } else {
            format!("{widening} f2, f2")
        });
    }
    expected.push("csrrwi x0, fcsr, 0".to_string());
    append_zero_source_csr_forms(projected, request, "fcsr", r.result, &mut expected)?;
    expected.push(format!("csrrwi x0, frm, {rounding_mode}"));

    let (roundtrip_store, roundtrip_load) = match precision {
        ".h" => ("fsh", "flh"),
        ".s" => ("fsw", "flw"),
        ".d" => ("fsd", "fld"),
        ".q" => ("fsq", "flq"),
        _ => unreachable!("the conversion precision came from the finite list above"),
    };
    let memory_roundtrip = request.supports_instruction(roundtrip_store)
        && request.supports_instruction(roundtrip_load);
    if memory_roundtrip {
        expected.push(format!("{roundtrip_store} f0, 0(x{})", r.address));
    }
    let init_count = expected.len();
    if memory_roundtrip {
        expected.push(format!("{roundtrip_load} f0, 0(x{})", r.address));
    }
    if let Some(operation) = fp_gpr_move_operation {
        expected.extend([
            format!("fmv.w.x f3, x{}", r.data),
            format!("fmv.w.x f4, x{}", r.value),
            format!("{operation} f3, f3, f4"),
            format!("fmv.x.w x{}, f3", r.result),
        ]);
    }
    if has_v14_fp_private_memory_gpr_chain {
        expected.extend([
            format!("fmv.w.x f3, x{}", r.value),
            format!("fsw f3, 0(x{})", r.address),
            format!("flw f4, 0(x{})", r.address),
            format!("fmv.x.w x{}, f4", r.result),
        ]);
    }

    let integer_to_single = ["fcvt.s.w", "fcvt.s.wu"]
        .into_iter()
        .find(|mnemonic| request.supports_instruction(mnemonic));
    let admitted_arithmetic = request
        .supported_fp_opcodes()
        .into_iter()
        .filter(|operation| operation.ends_with(precision))
        .collect::<Vec<_>>();
    let mut cursor = expected.len();
    let mut arithmetic_count = 0usize;
    while cursor < conversion_index {
        let Some(instruction) = projected.get(cursor).map(|entry| entry.1) else {
            return Err(invalid("V3 FP arithmetic sequence is truncated"));
        };
        let Some(operation) = admitted_arithmetic.iter().find(|operation| {
            let assembly = Request::fp_arithmetic_assembly(operation);
            matches_assembly(instruction, request, &assembly)
        }) else {
            return Err(invalid(
                "V3 FP arithmetic must use an operation supported by this request and precision",
            ));
        };
        expected.push(Request::fp_arithmetic_assembly(operation));
        arithmetic_count += 1;
        cursor += 1;

        if fp_target_consumer_ordinal == Some(projected[cursor - 1].0) {
            let target_result_conversion = format!(
                "fcvt.w.{} x{}, f0, dyn",
                precision.trim_start_matches('.'),
                r.result
            );
            expected.push(target_result_conversion.clone());
            if !matches_assembly(
                projected
                    .get(cursor)
                    .ok_or_else(|| invalid("V29 FP target is missing its GPR conversion"))?
                    .1,
                request,
                &target_result_conversion,
            ) {
                return Err(invalid(
                    "V29 terminal FP target must be converted from its current f0 result",
                ));
            }
            cursor += 1;
        }

        if cursor < conversion_index {
            let Some(integer_to_single) = integer_to_single else {
                return Err(invalid(
                    "V3 FP-to-GPR dataflow has no request-supported single-precision conversion",
                ));
            };
            let integer_conversion = format!("{conversion} x{}, f0, dyn", r.result);
            expected.push(integer_conversion.clone());
            if !matches_assembly(projected[cursor].1, request, &integer_conversion) {
                return Err(invalid(
                    "V3 FP-to-GPR dataflow must convert the current f0 result",
                ));
            }
            cursor += 1;

            let single_conversion = format!("{integer_to_single} f1, x{}, dyn", r.accumulator);
            expected.push(single_conversion.clone());
            if !matches_assembly(
                projected
                    .get(cursor)
                    .ok_or_else(|| invalid("V3 FP-to-GPR dataflow is missing its consumer"))?
                    .1,
                request,
                &single_conversion,
            ) {
                return Err(invalid(
                    "V3 GPR-to-FP consumer must use the current ALU accumulator",
                ));
            }
            cursor += 1;
            if let Some(widening) = widening {
                expected.push(if precision == ".h" {
                    format!("{widening} f1, f1, rne")
                } else {
                    format!("{widening} f1, f1")
                });
                cursor += 1;
            }
        }
    }
    if arithmetic_count == 0
        || arithmetic_count > request.body_length_range.max as usize
        || arithmetic_count < request.body_length_range.min as usize
        || cursor != conversion_index
    {
        return Err(invalid(
            "V3 FP arithmetic count is outside the requested BODY budget",
        ));
    }
    expected.extend([
        format!("{conversion} x{}, f0, dyn", r.result),
        format!("csrrs x{}, frm, x0", r.value),
        format!("csrrs x{}, fflags, x0", r.accumulator),
    ]);
    if has_v9_fflags_chain {
        expected.extend([
            format!("csrrw x{}, fflags, x{}", r.data, r.value),
            format!("csrrs x{}, fflags, x0", r.result),
        ]);
    }
    expected.extend([
        format!(
            "{} f0, 0(x{})",
            if precision == ".q" {
                "fsq"
            } else if precision == ".d" {
                "fsd"
            } else {
                "fsw"
            },
            r.address
        ),
        "csrrwi x0, fcsr, 0".into(),
    ]);
    for (index, operation) in request
        .supported_fp_to_gpr_classification_opcodes()
        .iter()
        .enumerate()
    {
        let destination = if index == 0 { r.result } else { r.value };
        let assembly = Request::fp_to_gpr_classification_assembly(operation, destination, 0)
            .ok_or_else(|| invalid("catalog FP-to-GPR classification has no assembly binding"))?;
        expected.push(assembly);
    }
    Ok((expected, init_count))
}

fn request_admits_vector_private_memory_round_trip(
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
) -> bool {
    if let Some(spec) = spec {
        return request.admits_vector_private_memory_round_trip(spec);
    }
    request.rng_scheme.uses_isolated_v15_behavior()
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
        && request.capabilities.vector
        && request.execution_profile.admits_vector()
        && request.execution_profile.vlen_bits == Some(128)
        && request.layout.private_size >= 32
        && ["vse8.v", "vle8.v", "vadd.vv"]
            .iter()
            .all(|mnemonic| request.supports_instruction(mnemonic))
}

/// Rebuild the V15 full-register store/load relation from the sealed transfer
/// states. The local-access validator establishes the private address window;
/// this check independently ties every byte to one exact e8/m1 vector source
/// version and proves that the following vector consumer reads the loadback.
fn validate_vector_private_memory_round_trip_provenance(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    hart: usize,
    code: &[&RiscvInstruction],
    states: &[RegisterValues],
    target_site: usize,
    expected_source_register: u8,
) -> Result<(), FragmentValidationError> {
    let span = fragment
        .scene_spans
        .get(hart)
        .into_iter()
        .flatten()
        .filter(|span| span.slot_id == VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID)
        .collect::<Vec<_>>();
    let [span] = span.as_slice() else {
        return Err(invalid(
            "V15 vector provenance requires one unique sealed round-trip span",
        ));
    };
    if span.end_ordinal.checked_sub(span.first_ordinal) != Some(3)
        || span.end_ordinal > code.len()
        || span.end_ordinal > states.len()
        || target_site >= span.first_ordinal
    {
        return Err(invalid(
            "V15 vector provenance span does not enclose one store/load/consumer sequence after its target",
        ));
    }
    let store_ordinal = span.first_ordinal;
    let load_ordinal = store_ordinal + 1;
    let consumer_ordinal = load_ordinal + 1;
    let accesses = fragment
        .local_accesses
        .get(hart)
        .into_iter()
        .flatten()
        .filter(|access| span.first_ordinal <= access.ordinal && access.ordinal < span.end_ordinal)
        .collect::<Vec<_>>();
    if accesses.len() != 2 {
        return Err(invalid(
            "V15 vector provenance span must contain exactly two byte-range accesses",
        ));
    }
    let store_access = accesses
        .iter()
        .find(|access| access.ordinal == store_ordinal)
        .copied()
        .ok_or_else(|| invalid("V15 vector provenance store has no local-access record"))?;
    let load_access = accesses
        .iter()
        .find(|access| access.ordinal == load_ordinal)
        .copied()
        .ok_or_else(|| invalid("V15 vector provenance load has no local-access record"))?;
    let private_ranges = fragment
        .effects
        .resources
        .private_mem
        .get(hart)
        .ok_or_else(|| invalid("V15 vector provenance has no hart-private resource"))?;
    let private_access_is_owned = |offset: u64| {
        offset
            .checked_add(16)
            .is_some_and(|end| private_ranges.ranges.iter().any(|range| {
                range.start <= offset && end <= range.end
            }))
    };
    if store_access.offset != load_access.offset
        || store_access.width_bytes != 16
        || load_access.width_bytes != 16
        || !store_access.write
        || load_access.write
        || store_access.poll
        || load_access.poll
        || store_access.invariant
        || load_access.invariant
        || store_access.dynamic.is_some()
        || load_access.dynamic.is_some()
        || !private_access_is_owned(store_access.offset)
        || !fragment
            .instruction_roles
            .get(hart)
            .is_some_and(|roles| {
                (store_ordinal..span.end_ordinal).all(|ordinal| {
                    roles.get(ordinal) == Some(&FragmentInstructionRole::RequiredStep)
                })
            })
    {
        return Err(invalid(
            "V15 vector provenance access differs from the complete private 16-byte contract",
        ));
    }

    let store = code[store_ordinal];
    let load = code[load_ordinal];
    let consumer = code[consumer_ordinal];
    let unique_vector_register = |instruction: &RiscvInstruction,
                                  usage: RuntimeOperandUsage|
     -> Option<u8> {
        let registers = instruction
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == usage && operand.register.bank == RegisterBank::Vector
            })
            .map(|operand| operand.register.physical_number)
            .collect::<Vec<_>>();
        (registers.len() == 1).then(|| registers[0])
    };
    let address_is_exact = |instruction: &RiscvInstruction, state: &RegisterValues| {
        let memories = instruction.memory_operands();
        memories.len() == 1
            && memories[0].access == RuntimeMemoryAccess::Vector
            && memories[0].base_register.as_ref().is_some_and(|base| {
                base.register.bank == RegisterBank::Integer
                    && base.register.physical_number == request.registers.address
                    && state.memory_address(instruction) == Some(store_access.offset)
            })
            && memories[0].fixed_base.is_none()
            && memories[0].index_register.is_none()
            && memories[0].offset_value.unwrap_or(0) == 0
    };
    if store
        .instruction_metadata()
        .is_none_or(|metadata| metadata.mnemonic() != "vse8.v")
        || load
            .instruction_metadata()
            .is_none_or(|metadata| metadata.mnemonic() != "vle8.v")
        || unique_vector_register(store, RuntimeOperandUsage::Source)
            != Some(expected_source_register)
        || unique_vector_register(load, RuntimeOperandUsage::Destination) != Some(5)
        || !address_is_exact(store, &states[store_ordinal])
        || !address_is_exact(load, &states[load_ordinal])
        || consumer
            .instruction_metadata()
            .is_none_or(|metadata| metadata.mnemonic() != "vadd.vv")
        || !consumer.memory_operands().is_empty()
    {
        return Err(invalid(
            "V15 vector provenance instructions are not the exact e8 store/load and vector consumer",
        ));
    }

    let source_state = &states[store_ordinal];
    let source_version = source_state
        .vector_register_version(expected_source_register)
        .ok_or_else(|| invalid("V15 vector store source has no physical version"))?;
    if source_state.vector_full_register_knowledge(expected_source_register)
        != RegisterKnowledge::DeterministicUnknown
        || !source_state.vector_full_register_depends_on(expected_source_register, target_site)
    {
        return Err(invalid(
            "V15 vector store source is not a deterministic full-register result of the target chain",
        ));
    }

    let read_state = &states[consumer_ordinal];
    let read_sources = read_state.last_memory_read_sources();
    if read_sources.len() != 16 {
        return Err(invalid(
            "V15 vector loadback does not have sixteen reconstructed byte sources",
        ));
    }
    let mut store_version = None;
    for byte in 0..16u8 {
        let offset = store_access
            .offset
            .checked_add(u64::from(byte))
            .ok_or_else(|| invalid("V15 vector byte offset overflows"))?;
        let written = states[load_ordinal]
            .memory_byte_source(offset)
            .ok_or_else(|| invalid("V15 vector store is missing a written byte version"))?;
        let loaded = read_sources[usize::from(byte)];
        if written != loaded
            || written.byte_offset != offset
            || written.store_site != Some(store_ordinal)
            || written.store_byte_index != byte
            || written.vector_data_register != Some(expected_source_register)
            || written.vector_data_register_version != Some(source_version.version)
            || written.vector_data_register_count != Some(1)
            || written.vector_data_knowledge
                != Some(RegisterKnowledge::DeterministicUnknown)
            || !written.data_deterministic
            || !written.certain
            || store_version.is_some_and(|version| version != written.store_version)
        {
            return Err(invalid(
                "V15 vector byte does not read from the same complete deterministic store version",
            ));
        }
        store_version = Some(written.store_version);
    }

    if !read_state.vector_full_register_depends_on(5, store_ordinal)
        || !read_state.vector_full_register_depends_on(5, load_ordinal)
        || !read_state.vector_full_register_depends_on(5, target_site)
        || read_state.vector_full_register_knowledge(5)
            != RegisterKnowledge::DeterministicUnknown
    {
        return Err(invalid(
            "V15 vector loadback did not reconstruct a deterministic full-register version",
        ));
    }
    let consumer_sources = consumer
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::Vector
        })
        .map(|operand| operand.register.physical_number)
        .collect::<BTreeSet<_>>();
    let consumer_destinations = consumer
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == RegisterBank::Vector
        })
        .map(|operand| operand.register.physical_number)
        .collect::<Vec<_>>();
    let after_consumer = states
        .get(consumer_ordinal + 1)
        .ok_or_else(|| invalid("V15 vector consumer has no post-instruction state"))?;
    if consumer_sources != BTreeSet::from([1, 5])
        || consumer_destinations != [6]
        || read_state.vector_full_register_knowledge(1)
            != RegisterKnowledge::DeterministicUnknown
        || after_consumer.vector_full_register_knowledge(6)
            != RegisterKnowledge::DeterministicUnknown
        || !after_consumer.vector_full_register_depends_on(6, target_site)
        || !after_consumer.vector_full_register_depends_on(6, store_ordinal)
        || !after_consumer.vector_full_register_depends_on(6, load_ordinal)
        || !after_consumer.vector_full_register_depends_on(6, consumer_ordinal)
    {
        return Err(invalid(
            "V15 vector consumer does not carry the loadback and target versions into its ordinary result",
        ));
    }
    Ok(())
}

/// Independently validate the V36 S22 VCSR alias write/readback dataflow.
/// The sealed span must contain the nonzero VCSR write, both aliased field
/// reads, a VCSR readback and ordinary consumers. CSR facts are reconstructed
/// from symbolic states immediately following the actual typed instructions.
fn validate_s22_vector_csr_alias_dataflow(
    request: &FragmentProgramRequest,
    spec: Option<&FragmentSpec>,
    fragment: &PairFragment,
    hart: usize,
    code: &[&RiscvInstruction],
    states: &[RegisterValues],
) -> Result<usize, FragmentValidationError> {
    let enabled = spec.is_some_and(|spec| request.admits_vector_csr_alias_dataflow(spec));
    let spans = fragment.scene_spans[hart]
        .iter()
        .filter(|span| span.slot_id == VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID)
        .collect::<Vec<_>>();
    if !enabled {
        if !spans.is_empty() {
            return Err(invalid(
                "V36 S22 VCSR alias span is present without its request gate",
            ));
        }
        return Ok(0);
    }
    let [span] = spans.as_slice() else {
        return Err(invalid(
            "V36 S22 requires exactly one sealed VCSR alias dataflow span per hart",
        ));
    };
    let registers = request.registers;
    let seal = &fragment.seals[hart];
    if span.end_ordinal.saturating_sub(span.first_ordinal) != 6
        || span.first_ordinal < seal.body_start
        || span.end_ordinal > seal.body_end
        || span.end_ordinal > code.len()
        || span.end_ordinal >= states.len()
    {
        return Err(invalid(
            "V36 S22 VCSR alias span is not the complete six-step BODY capsule",
        ));
    }
    let first = span.first_ordinal;
    let write_text = code[first].to_string();
    let mut write_tokens = write_text.split_whitespace();
    if write_tokens.next() != Some("csrrwi") {
        return Err(invalid("V36 VCSR producer is not a CSRRWI"));
    }
    let write_operands = write_tokens.collect::<Vec<_>>().join(" ");
    let write_operands = write_operands
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    let immediate = if write_operands.len() == 3
        && write_operands[0] == format!("x{}", registers.result)
        && write_operands[1].eq_ignore_ascii_case("vcsr")
    {
        write_operands[2]
            .parse::<u8>()
            .ok()
            .filter(|value| *value <= 7)
    } else {
        None
    }
    .ok_or_else(|| invalid("V36 VCSR write operands or immediate are invalid"))?;
    if immediate & 0b001 == 0 || immediate & 0b110 == 0 {
        return Err(invalid(
            "V36 VCSR immediate must set both VXRM and VXSAT fields",
        ));
    }
    let expected = [
        format!("csrrwi x{}, vcsr, {immediate}", registers.result),
        format!("csrrs x{}, vxrm, x0", registers.value),
        format!("csrrs x{}, vxsat, x0", registers.data),
        format!("csrrs x{}, vcsr, x0", registers.accumulator),
        format!(
            "add x{}, x{}, x{}",
            registers.data, registers.value, registers.data
        ),
        format!(
            "add x{}, x{}, x{}",
            registers.result, registers.result, registers.accumulator
        ),
    ];
    for (offset, assembly) in expected.iter().enumerate() {
        let ordinal = first + offset;
        if !matches_assembly(code[ordinal], request, assembly)
            || fragment.instruction_roles[hart].get(ordinal)
                != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(invalid(
                "V36 VCSR alias span differs from its write/readback/consumer contract",
            ));
        }
    }

    let vxrm = (immediate >> 1) & 0b11;
    let vxsat = immediate & 1;
    if states[first].exact_modeled_vector_csr_value("vcsr") != Some(0)
        || states[first + 1].exact_modeled_vector_csr_value("vcsr") != Some(immediate)
        || states[first + 2].exact_modeled_vector_csr_value("vxrm") != Some(vxrm)
        || states[first + 3].exact_modeled_vector_csr_value("vxsat") != Some(vxsat)
        || states[first + 4].exact_modeled_vector_csr_value("vcsr") != Some(immediate)
        || states[first + 2].knowledge(registers.value) != RegisterKnowledge::DeterministicUnknown
        || states[first + 3].knowledge(registers.data) != RegisterKnowledge::DeterministicUnknown
        || states[first + 4].knowledge(registers.accumulator)
            != RegisterKnowledge::DeterministicUnknown
        || states[first + 5].knowledge(registers.data)
            != RegisterKnowledge::DeterministicUnknown
        || states[first + 6].knowledge(registers.result)
            != RegisterKnowledge::DeterministicUnknown
    {
        return Err(invalid(
            "V36 symbolic replay does not preserve VCSR aliases and consume each readback",
        ));
    }
    Ok(6)
}

/// Rebuild the vector capsule's DONE state from the sealed typed stream and
/// the complete observation profile. The V15 adapter deliberately returns to
/// the capsule's public zero-length e8,m1 baseline. Its state replay models
/// only supported VSET forms under the explicitly supplied VLEN/ELEN profile;
/// arbitrary shapes and privilege-state writes remain outside this contract.
fn validate_vector_done_restore_state(
    request: &FragmentProgramRequest,
    code: &[&RiscvInstruction],
    roles: &[FragmentInstructionRole],
    seal: &riscv_instruction_types::FragmentHartSealRecord,
    projected: &[(usize, &&RiscvInstruction)],
) -> Result<(), FragmentValidationError> {
    let profile = &request.execution_profile;
    if !request.capabilities.vector
        || !profile.admits_vector()
        || !profile.vector_state_available
        || !profile.vector_register_effects
        || !profile.csr_effects
        || profile.vlen_bits != Some(128)
    {
        return Err(invalid(
            "V15 DONE-state restoration requires the complete enabled VLEN=128 vector/CSR observation profile",
        ));
    }
    if seal.body_start > seal.body_end
        || seal.body_end > code.len()
        || roles.len() != code.len()
    {
        return Err(invalid(
            "V15 DONE-state restoration has incomplete sealed instruction boundaries",
        ));
    }

    let body_projection = projected
        .iter()
        .filter(|(ordinal, _)| seal.body_start <= *ordinal && *ordinal < seal.body_end)
        .map(|(ordinal, instruction)| (*ordinal, *instruction))
        .collect::<Vec<_>>();
    let restore = [
        "csrrwi x0, vstart, 0",
        "csrrwi x0, vxrm, 0",
        "csrrwi x0, vxsat, 0",
        "vsetivli x0, 0, 0",
    ];
    if body_projection.len() < restore.len() {
        return Err(invalid(
            "V15 sealed BODY has no complete vector-control restore suffix",
        ));
    }
    let restore_start = body_projection.len() - restore.len();
    let restore_projection = &body_projection[restore_start..];
    for ((ordinal, instruction), assembly) in restore_projection.iter().zip(restore) {
        if !matches_assembly(instruction, request, assembly)
            || roles.get(*ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(invalid(
                "V15 vector control restore must be the final required stateful sequence before DONE",
            ));
        }
    }
    let restore_ordinal = *restore_projection
        .last()
        .map(|(ordinal, _)| ordinal)
        .ok_or_else(|| invalid("V15 vector restore suffix is empty"))?;
    if restore_ordinal < seal.body_start || restore_ordinal >= seal.body_end {
        return Err(invalid(
            "V15 vector control restore occurs outside BODY or after its DONE boundary",
        ));
    }

    // Reconstruct the fields from the actual sealed operands. These writes
    // establish VSTART=0, VXRM=0 and VXSAT=0; VCSR aliases VXRM in bits 2:1
    // and VXSAT in bit 0. The final vsetivli immediate pair gives e8,m1 and
    // AVL=0, hence VL=0 for the admitted VLEN=128 profile.
    let csr_write_immediate = |instruction: &RiscvInstruction,
                               expected_target: &str|
     -> Result<u8, FragmentValidationError> {
        let rendered = instruction.to_string();
        let mut tokens = rendered.split_whitespace();
        if tokens.next() != Some("csrrwi") {
            return Err(invalid("V15 final vector CSR restore is not a CSRRWI"));
        }
        let operands = tokens.collect::<Vec<_>>().join(" ");
        let operands = operands.split(',').map(str::trim).collect::<Vec<_>>();
        if operands.len() != 3 || !operands[1].eq_ignore_ascii_case(expected_target) {
            return Err(invalid("V15 final vector CSR restore target is not canonical"));
        }
        operands[2]
            .parse::<u8>()
            .ok()
            .filter(|value| *value < 32)
            .ok_or_else(|| invalid("V15 final vector CSR restore immediate is unknown"))
    };
    let final_vstart = csr_write_immediate(restore_projection[0].1, "vstart")?;
    let final_vxrm = csr_write_immediate(restore_projection[1].1, "vxrm")?;
    let final_vxsat = csr_write_immediate(restore_projection[2].1, "vxsat")?;
    let final_vcsr = ((final_vxrm & 0b11) << 1) | (final_vxsat & 1);
    let final_configuration_text = restore_projection[3].1.to_string();
    let mut final_config = final_configuration_text.split_whitespace();
    if final_config.next() != Some("vsetivli") {
        return Err(invalid("V15 final vector configuration is not VSETIVLI"));
    }
    let config_operands = final_config.collect::<Vec<_>>().join(" ");
    let config_operands = config_operands
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    if config_operands.len() != 3 || config_operands[0] != "x0" {
        return Err(invalid("V15 final vector configuration operands are incomplete"));
    }
    let final_vl = config_operands[1]
        .parse::<u8>()
        .map_err(|_| invalid("V15 final vector AVL is unknown"))?;
    let final_vtype = config_operands[2]
        .parse::<u8>()
        .map_err(|_| invalid("V15 final VTYPE encoding is unknown"))?;
    if (final_vstart, final_vxrm, final_vxsat, final_vcsr, final_vtype, final_vl)
        != (0, 0, 0, 0, 0, 0)
    {
        return Err(invalid(
            "V15 DONE state differs from its public vector-control baseline",
        ));
    }

    // Replay the CSR alias group and the supported VSET state transitions from
    // the whole sealed stream, not only the final cleanup's textual operands.
    // VSTART is replayed as well: the first vector instruction must follow an
    // observed zero write, each admitted vector instruction must be a
    // required normal step (whose successful completion clears VSTART), and
    // the final restore must leave VSTART/VL/VTYPE at the public baseline.
    let mut vector_csr_state = RegisterValues::new_with_xlen(request.xlen);
    vector_csr_state.set_vector_implementation_profile(profile.vlen_bits, profile.elen_bits);
    for (ordinal, instruction) in code.iter().enumerate() {
        let metadata = instruction.instruction_metadata();
        let touches_vector = metadata.is_some_and(|metadata| metadata.touches_vector_registers());
        let changes_vector_configuration = instruction
            .to_string()
            .split_whitespace()
            .next()
            .is_some_and(|mnemonic| mnemonic.starts_with("vset"));
        let has_csr_effect = metadata.is_some_and(|metadata| {
            metadata.reads_csr() || metadata.writes_csr()
        }) || instruction
            .to_string()
            .split_whitespace()
            .next()
            .is_some_and(|mnemonic| mnemonic.starts_with("csr"));
        if (touches_vector || has_csr_effect || changes_vector_configuration)
            && roles.get(ordinal) != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(invalid(
                "V15 vector/CSR state transfer includes a non-required or non-normal instruction",
            ));
        }
        if touches_vector && !vector_csr_state.vector_start_is_exact_zero() {
            return Err(invalid(
                "V15 vector instruction is not preceded by an exact zero VSTART state",
            ));
        }
        vector_csr_state.advance_at(instruction, ordinal);
    }
    if !vector_csr_state.vector_start_is_exact_zero()
        || vector_csr_state.exact_modeled_vector_csr_value("vxrm") != Some(0)
        || vector_csr_state.exact_modeled_vector_csr_value("vxsat") != Some(0)
        || vector_csr_state.exact_modeled_vector_csr_value("vcsr") != Some(0)
        || !vector_csr_state.vector_configuration_is_exact(0, 0)
    {
        return Err(invalid(
            "V15 sealed CSR/vector effects do not rebuild the zero VSTART/VXRM/VXSAT/VCSR/VL/VTYPE baseline before DONE",
        ));
    }

    let has_vector_state_effect = code[seal.body_start..=restore_ordinal]
        .iter()
        .any(|instruction| {
            instruction
                .instruction_metadata()
                .is_some_and(|metadata| metadata.touches_vector_registers())
        });
    if !has_vector_state_effect {
        return Err(invalid(
            "V15 sealed stream has no decoded vector-state effect to justify the enabled VS profile",
        ));
    }

    // The provider-bound profile now starts this capsule with VS=Dirty, so
    // admitted vector operations cannot cause an unmodeled Off/Initial/Clean
    // -> Dirty transition. No instruction in this capsule may rewrite the
    // privilege status CSR that carries VS; rejecting status access and
    // privilege returns proves the same Dirty baseline still holds at DONE.
    // Reject unknown CSR spellings/effects instead of assuming they preserve
    // the vector status baseline.
    for instruction in code {
        let metadata = instruction.instruction_metadata();
        let is_csr = metadata.is_some_and(|metadata| {
            metadata.reads_csr() || metadata.writes_csr()
        }) || instruction.to_string().split_whitespace().next().is_some_and(|mnemonic| {
            mnemonic.starts_with("csr")
        });
        if is_csr {
            let rendered = instruction.to_string();
            let mut tokens = rendered.split_whitespace();
            let mnemonic = tokens.next().unwrap_or_default();
            let operands = tokens.collect::<Vec<_>>().join(" ");
            let target = operands.split(',').nth(1).map(str::trim).ok_or_else(|| {
                invalid("V15 sealed stream contains a CSR effect with an unknown target spelling")
            })?;
            let numeric_target = target
                .strip_prefix("0x")
                .and_then(|value| u16::from_str_radix(value, 16).ok())
                .or_else(|| target.parse::<u16>().ok());
            if matches!(target.to_ascii_lowercase().as_str(), "mstatus" | "sstatus" | "vsstatus")
                || matches!(numeric_target, Some(0x100 | 0x200 | 0x300))
            {
                return Err(invalid(
                    "V15 sealed stream must preserve the profile-enabled vector VS status through DONE",
                ));
            }
            if metadata.is_some_and(|metadata| metadata.writes_csr())
                && !matches!(
                    mnemonic,
                    "csrrw" | "csrrwi" | "csrrs" | "csrrsi" | "csrrc" | "csrrci"
                )
            {
                return Err(invalid(
                    "V15 sealed stream has an unmodelled CSR writer that could change vector enable state",
                ));
            }
        }
    }

    let privilege_transitions = ["mret", "sret", "uret", "dret", "mnret", "hret"];
    if code[seal.body_start..seal.body_end].iter().any(|instruction| {
        instruction
            .to_string()
            .split_whitespace()
            .next()
            .is_some_and(|mnemonic| privilege_transitions.contains(&mnemonic))
    }) {
        return Err(invalid(
            "V15 BODY cannot change privilege context after the vector-state profile gate",
        ));
    }
    if code[restore_ordinal + 1..seal.body_end]
        .iter()
        .any(|instruction| {
            instruction.instruction_metadata().is_some_and(|metadata| {
                metadata.touches_vector_registers()
                    || metadata.reads_csr()
                    || metadata.writes_csr()
            }) || instruction
                .to_string()
                .split_whitespace()
                .next()
                .is_some_and(|mnemonic| mnemonic.starts_with("vset"))
        })
    {
        return Err(invalid(
            "V15 vector or CSR state is accessed again after its DONE restore suffix",
        ));
    }
    Ok(())
}

/// Optional stateful instructions are accepted only as a complete fixed-state
/// sequence. Platform booleans alone do not authorize arbitrary CSRs, vector
/// tail policies or changes that survive the fragment's DONE boundary.
fn validate_extension_state(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    code: &[Vec<&RiscvInstruction>],
    states: &[Vec<RegisterValues>; 2],
    spec: Option<&FragmentSpec>,
) -> Result<(), FragmentValidationError> {
    let r = request.registers;
    for hart in 0..2 {
        let projected = code[hart]
            .iter()
            .enumerate()
            .filter(|(_, instruction)| {
                instruction.instruction_metadata().is_some_and(|metadata| {
                    metadata.touches_floating_point()
                        || metadata.touches_vector_registers()
                        || metadata.reads_csr()
                        || metadata.writes_csr()
                        || (fragment.variant == "vector-frozen"
                            && metadata.mnemonic().starts_with("vset"))
                })
            })
            .collect::<Vec<_>>();
        let (expected, init_count) = match fragment.variant.as_str() {
            "fp-rounding" => {
                validate_fp_accrued_flags_consumer_span(
                    fragment,
                    request,
                    spec,
                    hart,
                    code[hart].as_slice(),
                    &states[hart],
                )?;
                let randomized_request = request.randomization
                    == super::spec::FragmentRandomization::On
                    && request.body_length_range.max > 0;
                let has_randomized_fp_inputs = projected.iter().any(|(_, instruction)| {
                    matches_assembly(instruction, request, &format!("fmv.w.x f1, x{}", r.value))
                });
                let has_v9_fflags_chain =
                    validate_fp_fflags_dataflow_slot(fragment, request, spec, hart, &code[hart])?;
                let fp_gpr_move_operation = validate_fp_gpr_bit_dataflow_slot(
                    fragment,
                    request,
                    spec,
                    hart,
                    &code[hart],
                )?;
                let has_v14_fp_private_memory_gpr_chain =
                    validate_fp_private_memory_gpr_dataflow(
                        fragment,
                        request,
                        spec,
                        hart,
                        &code[hart],
                        &states[hart],
                    )?;
                let fp_target_consumer_ordinal =
                    validate_fp_target_gpr_consumer_span(fragment, request, spec, hart)?;
                if randomized_request
                    && request.rng_scheme.uses_isolated_v3_behavior()
                    && has_randomized_fp_inputs
                {
                    fp_rounding_v3_projection(
                        request,
                        &projected,
                        has_v9_fflags_chain,
                        fp_gpr_move_operation.as_deref(),
                        has_v14_fp_private_memory_gpr_chain,
                        fp_target_consumer_ordinal,
                    )?
                } else {
                    // Permit only the builder's finite operand/mode/mnemonic
                    // domain. The surrounding projection remains an exact ordered
                    // sequence, so this does not authorize arbitrary FP or CSR
                    // instructions.
                    let conversion_index = projected.iter().position(|(_, instruction)| {
                        [
                            "fcvt.w.h",
                            "fcvt.wu.h",
                            "fcvt.w.s",
                            "fcvt.wu.s",
                            "fcvt.w.d",
                            "fcvt.wu.d",
                            "fcvt.w.q",
                            "fcvt.wu.q",
                        ]
                        .into_iter()
                        .any(|mnemonic| {
                            matches_assembly(
                                instruction,
                                request,
                                &format!("{mnemonic} x{}, f0, dyn", r.result),
                            )
                        })
                    });
                    let Some(conversion_index) = conversion_index else {
                        return Err(invalid("FP state sequence is missing its conversion"));
                    };
                    let conversion_instruction = projected[conversion_index].1;
                    let double_precision = ["fcvt.w.d", "fcvt.wu.d"].into_iter().any(|mnemonic| {
                        matches_assembly(
                            conversion_instruction,
                            request,
                            &format!("{mnemonic} x{}, f0, dyn", r.result),
                        )
                    });
                    let quad_precision = ["fcvt.w.q", "fcvt.wu.q"].into_iter().any(|mnemonic| {
                        matches_assembly(
                            conversion_instruction,
                            request,
                            &format!("{mnemonic} x{}, f0, dyn", r.result),
                        )
                    });
                    let half_precision = ["fcvt.w.h", "fcvt.wu.h"].into_iter().any(|mnemonic| {
                        matches_assembly(
                            conversion_instruction,
                            request,
                            &format!("{mnemonic} x{}, f0, dyn", r.result),
                        )
                    });
                    let precision_suffix = if half_precision {
                        ".h"
                    } else if double_precision {
                        ".d"
                    } else if quad_precision {
                        ".q"
                    } else {
                        ".s"
                    };
                    // Half and double seeds each have one format conversion after
                    // fmv.w.x. Randomized bodies additionally seed f1/f2, so both
                    // use six projected FP setup effects before fcsr/frm and the
                    // arithmetic chain.
                    let init_prefix_count = if half_precision || double_precision || quad_precision
                    {
                        2
                    } else {
                        1
                    };
                    let arithmetic_prefix_count =
                        if half_precision || double_precision || quad_precision {
                            6
                        } else {
                            3
                        };
                    let fixed_conversion_index = init_prefix_count + 2;
                    let randomized_conversion_prefix = arithmetic_prefix_count + 2;
                    let randomized =
                        randomized_request && conversion_index > fixed_conversion_index;
                    let arithmetic_count = if randomized {
                        conversion_index.saturating_sub(randomized_conversion_prefix)
                    } else {
                        0
                    };
                    if (randomized && arithmetic_count == 0)
                        || (!randomized && conversion_index != fixed_conversion_index)
                        || (randomized
                            && conversion_index != randomized_conversion_prefix + arithmetic_count)
                        || (randomized
                            && (arithmetic_count < request.body_length_range.min as usize
                                || arithmetic_count > request.body_length_range.max as usize))
                    {
                        return Err(invalid(
                            "FP randomized arithmetic count is outside this request's BODY budget",
                        ));
                    }
                    let frm_index = if randomized {
                        randomized_conversion_prefix - 1
                    } else {
                        fixed_conversion_index - 1
                    };
                    let Some(frm_instruction) = projected.get(frm_index).map(|entry| entry.1)
                    else {
                        return Err(invalid("FP state sequence is missing its FRM assignment"));
                    };
                    let Some(rounding_mode) = (0..=4).find(|mode| {
                        matches_assembly(
                            frm_instruction,
                            request,
                            &format!("csrrwi x0, frm, {mode}"),
                        )
                    }) else {
                        return Err(invalid(
                            "FP rounding mode must be one of the five architecturally valid static modes",
                        ));
                    };
                    let conversion_mnemonics: &[&str] = if half_precision {
                        &["fcvt.w.h", "fcvt.wu.h"]
                    } else if double_precision {
                        &["fcvt.w.d", "fcvt.wu.d"]
                    } else if quad_precision {
                        &["fcvt.w.q", "fcvt.wu.q"]
                    } else {
                        &["fcvt.w.s", "fcvt.wu.s"]
                    };
                    let Some(conversion) = conversion_mnemonics.iter().copied().find(|mnemonic| {
                        matches_assembly(
                            conversion_instruction,
                            request,
                            &format!("{mnemonic} x{}, f0, dyn", r.result),
                        )
                    }) else {
                        return Err(invalid(
                            "FP conversion must be a request-supported signed or unsigned word conversion with dynamic rounding",
                        ));
                    };
                    let mut expected = vec![format!("fmv.w.x f0, x{}", r.value)];
                    if half_precision {
                        expected.push("fcvt.h.s f0, f0, rne".into());
                    } else if double_precision {
                        expected.push("fcvt.d.s f0, f0".into());
                    } else if quad_precision {
                        expected.push("fcvt.q.s f0, f0".into());
                    }
                    if randomized {
                        expected.push(format!("fmv.w.x f1, x{}", r.value));
                        if half_precision {
                            expected.push("fcvt.h.s f1, f1, rne".into());
                        } else if double_precision {
                            expected.push("fcvt.d.s f1, f1".into());
                        } else if quad_precision {
                            expected.push("fcvt.q.s f1, f1".into());
                        }
                        expected.push(format!("fmv.w.x f2, x{}", r.value));
                        if half_precision {
                            expected.push("fcvt.h.s f2, f2, rne".into());
                        } else if double_precision {
                            expected.push("fcvt.d.s f2, f2".into());
                        } else if quad_precision {
                            expected.push("fcvt.q.s f2, f2".into());
                        }
                    }
                    expected.extend([
                        "csrrwi x0, fcsr, 0".into(),
                        format!("csrrwi x0, frm, {rounding_mode}"),
                    ]);
                    if randomized {
                        let arithmetic_start = randomized_conversion_prefix;
                        let admitted_operations = request
                            .supported_fp_opcodes()
                            .into_iter()
                            .filter(|operation| operation.ends_with(precision_suffix))
                            .collect::<Vec<_>>();
                        for (_, instruction) in &projected[arithmetic_start..conversion_index] {
                            let Some(operation) = admitted_operations
                                .iter()
                                .map(String::as_str)
                                .find(|mnemonic| {
                                    matches_assembly(
                                        instruction,
                                        request,
                                &super::spec::FragmentProgramRequest::fp_arithmetic_assembly(
                                    mnemonic,
                                ),
                                    )
                                })
                            else {
                                return Err(invalid(
                                    "FP arithmetic must use admitted operations on f0 and f1",
                                ));
                            };
                            expected.push(
                                super::spec::FragmentProgramRequest::fp_arithmetic_assembly(
                                    operation,
                                ),
                            );
                        }
                    }
                    expected.extend([
                        format!("{conversion} x{}, f0, dyn", r.result),
                        format!("csrrs x{}, frm, x0", r.value),
                        format!("csrrs x{}, fflags, x0", r.accumulator),
                        format!(
                            "{} f0, 0(x{})",
                            if quad_precision {
                                "fsq"
                            } else if double_precision {
                                "fsd"
                            } else {
                                "fsw"
                            },
                            r.address
                        ),
                        "csrrwi x0, fcsr, 0".into(),
                    ]);
                    for (index, operation) in request
                        .supported_fp_to_gpr_classification_opcodes()
                        .iter()
                        .enumerate()
                    {
                        let destination = if index == 0 { r.result } else { r.value };
                        let assembly =
                            super::spec::FragmentProgramRequest::fp_to_gpr_classification_assembly(
                                operation,
                                destination,
                                0,
                            )
                            .ok_or_else(|| {
                                invalid("catalog FP-to-GPR classification has no assembly binding")
                            })?;
                        expected.push(assembly);
                    }
                    (
                        expected,
                        if randomized {
                            randomized_conversion_prefix
                        } else {
                            fixed_conversion_index
                        },
                    )
                }
            }
            "vector-frozen" => {
                let randomized_request = request.randomization
                    == super::spec::FragmentRandomization::On
                    && request.body_length_range.max > 0;
                let randomized_v3 =
                    randomized_request && request.rng_scheme.uses_isolated_v3_behavior();
                let vector_csr_alias_instructions = validate_s22_vector_csr_alias_dataflow(
                    request,
                    spec,
                    fragment,
                    hart,
                    code[hart].as_slice(),
                    &states[hart],
                )?;
                let requires_vector_result_consumer = spec.map_or(
                    randomized_request
                        && request.rng_scheme.uses_isolated_v12_behavior()
                        && request.capabilities.vector
                        && request.execution_profile.admits_vector(),
                    |spec| request.admits_vector_result_consumer(spec),
                );
                let requires_vector_private_memory_round_trip =
                    request_admits_vector_private_memory_round_trip(request, spec);
                let vector_round_trip_spans = fragment.scene_spans[hart]
                    .iter()
                    .filter(|span| span.slot_id == VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID)
                    .collect::<Vec<_>>();
                if requires_vector_private_memory_round_trip {
                    if vector_round_trip_spans.len() != 1 {
                        return Err(invalid(
                            "V15 vector capsule must emit exactly one private-memory round-trip span",
                        ));
                    }
                } else if !vector_round_trip_spans.is_empty() {
                    return Err(invalid(
                        "a V15 vector private-memory span is not admitted by this request",
                    ));
                }
                let consumer_spans = fragment.scene_spans[hart]
                    .iter()
                    .filter(|span| span.slot_id == "vector-result-consumer")
                    .collect::<Vec<_>>();
                let consumer_span = if requires_vector_result_consumer {
                    let [span] = consumer_spans.as_slice() else {
                        return Err(invalid(
                            "V12 vector capsule must emit exactly one result-consumer span",
                        ));
                    };
                    Some(*span)
                } else {
                    if !consumer_spans.is_empty() {
                        return Err(invalid(
                            "a vector result-consumer span is not admitted by this descriptor",
                        ));
                    }
                    None
                };
                let forms_per_csr = if randomized_v3 {
                    zero_source_csr_forms(request, "vstart", r.result).len()
                } else {
                    0
                };
                let inserted_csr_forms = forms_per_csr * 3;
                // The fixed prefix is eight state-initialization operations
                // (including the distinct v1 source and slide-safe v4 result)
                // and two BODY setup/load operations. After N budgeted target
                // operations, five fixed operations remain (scalar observation,
                // state clearing and baseline restore), plus the V12 consumer
                // and four V15 state/memory operations when admitted. V3 also inserts every request-supported
                // zero-source CSR form for each initialized vector-control CSR.
                let fixed_projection_length = 15
                    + inserted_csr_forms
                    + vector_csr_alias_instructions
                    + usize::from(requires_vector_result_consumer)
                    + 4 * usize::from(requires_vector_private_memory_round_trip);
                let operation_count = projected
                    .len()
                    .checked_sub(fixed_projection_length)
                    .ok_or_else(|| {
                        invalid("vector state sequence is missing its complete arithmetic body")
                    })?;
                if (randomized_request
                    && (operation_count == 0
                        || operation_count > request.body_length_range.max as usize
                        || (request.body_length_range.min > 0
                            && operation_count < request.body_length_range.min as usize)))
                    || (!randomized_request && operation_count != 1)
                {
                    return Err(invalid(
                        "vector arithmetic count is outside this request's BODY budget",
                    ));
                }
                let admitted_operations = request.supported_vector_opcodes();
                let mut operations = Vec::with_capacity(operation_count);
                let arithmetic_start =
                    10 + inserted_csr_forms + vector_csr_alias_instructions;
                for index in 0..operation_count {
                    let Some(instruction) =
                        projected.get(arithmetic_start + index).map(|entry| entry.1)
                    else {
                        return Err(invalid(
                            "vector state sequence is missing an admitted arithmetic operation",
                        ));
                    };
                    let (vector_destination, vector_data_source) =
                        super::spec::FragmentProgramRequest::vector_arithmetic_registers(index);
                    let Some(operation) = admitted_operations.iter().find(|operation| {
                        super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                            operation,
                            r.value,
                            request.xlen,
                            vector_destination,
                            vector_data_source,
                        )
                        .is_some_and(|assembly| matches_assembly(instruction, request, &assembly))
                    }) else {
                        return Err(invalid(
                            "vector arithmetic must use a request-supported integer operation",
                        ));
                    };
                    if index == 0 && !randomized_request && operation.as_str() != "vadd.vi" {
                        return Err(invalid(
                            "fixed vector capsules must retain their vadd.vi operation",
                        ));
                    }
                    operations.push(operation.clone());
                }
                let body_sew = operations
                    .first()
                    .and_then(|operation| request.vector_arithmetic_sew(operation))
                    .ok_or_else(|| invalid("vector body has no catalog SEW contract"))?;
                if operations
                    .iter()
                    .any(|operation| request.vector_arithmetic_sew(operation) != Some(body_sew))
                {
                    return Err(invalid(
                        "all vector arithmetic sites in this capsule must use one active SEW",
                    ));
                }
                let final_target_register = if operation_count % 2 == 1 { 3 } else { 4 };
                let consumer = if requires_vector_result_consumer {
                    let consumer_index = operation_count;
                    let (destination, data_source) =
                        super::spec::FragmentProgramRequest::vector_arithmetic_registers(
                            consumer_index,
                        );
                    if data_source != final_target_register {
                        return Err(invalid(
                            "V12 vector consumer must read the final target's complete destination register",
                        ));
                    }
                    let has_positive_scalar_producer = |operation: &str| {
                        request.supports_instruction(operation)
                            && request.alu_ops.iter().any(|candidate| candidate == operation)
                            && integer_alu_shape(operation, request.xlen).is_some_and(|shape| {
                                !matches!(shape, IntegerAluShape::ImmediateOnly { .. })
                            })
                            && spec.map_or(true, |spec| {
                                spec.opcode_weights
                                    .get(operation)
                                    .copied()
                                    .unwrap_or(1.0)
                                    > 0.0
                            })
                    };
                    let allow_scalar_source = request.alu_ops.iter().any(|operation| {
                        has_positive_scalar_producer(operation)
                    });
                    let admitted_consumers = request
                        .supported_vector_result_consumers(body_sew, allow_scalar_source);
                    let projected_consumer_index = arithmetic_start + operation_count;
                    let Some((consumer_operation, (consumer_ordinal, consumer_instruction))) =
                        admitted_consumers.iter().find_map(|operation| {
                            let assembly =
                                super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                                    operation,
                                    r.value,
                                    request.xlen,
                                    destination,
                                    data_source,
                                )?;
                            let (ordinal, instruction) =
                                projected.get(projected_consumer_index).copied()?;
                            matches_assembly(instruction, request, &assembly).then_some((
                                operation.clone(),
                                (ordinal, *instruction),
                            ))
                        })
                    else {
                        return Err(invalid(
                            "V12 vector BODY is missing a request-supported full-result consumer",
                        ));
                    };

                    let span = consumer_span.expect("required consumer span was checked above");
                    let Some(last_target_ordinal) = projected
                        .get(arithmetic_start + operation_count - 1)
                        .map(|entry| entry.0)
                    else {
                        return Err(invalid(
                            "V12 vector consumer has no preceding randomized target",
                        ));
                    };
                    let seal = &fragment.seals[hart];
                    if span.first_ordinal != last_target_ordinal + 1
                        || span.end_ordinal != consumer_ordinal + 1
                        || span.first_ordinal >= span.end_ordinal
                        || span.first_ordinal < seal.body_start
                        || span.end_ordinal > seal.body_end
                    {
                        return Err(invalid(
                            "V12 vector result-consumer span is outside the final target-to-extraction BODY window",
                        ));
                    }
                    if fragment.instruction_roles[hart]
                        .get(consumer_ordinal)
                        != Some(&FragmentInstructionRole::RequiredStep)
                        || (span.first_ordinal..span.end_ordinal).any(|ordinal| {
                            fragment.instruction_roles[hart].get(ordinal)
                                != Some(&FragmentInstructionRole::RequiredStep)
                        })
                    {
                        return Err(invalid(
                            "V12 vector result consumer and its scalar producer must remain required contract steps",
                        ));
                    }
                    let Some(span_instructions) =
                        code[hart].get(span.first_ordinal..span.end_ordinal)
                    else {
                        return Err(invalid(
                            "V12 vector result-consumer span exceeds the final instruction stream",
                        ));
                    };
                    let consumer_uses_scalar = consumer_operation.ends_with(".vx");
                    let expected_span_length = if consumer_uses_scalar { 2 } else { 1 };
                    if span_instructions.len() != expected_span_length
                        || span_instructions.last().copied() != Some(consumer_instruction)
                    {
                        return Err(invalid(
                            "V12 result-consumer span must contain only its vector consumer and optional scalar producer",
                        ));
                    }

                    let consumer_sources = consumer_instruction.register_operands();
                    let vector_source = consumer_sources.iter().find(|operand| {
                        operand.name == "vs2"
                            && operand.usage == RuntimeOperandUsage::Source
                            && operand.register.bank == RegisterBank::Vector
                    });
                    let vector_destination = consumer_sources.iter().find(|operand| {
                        operand.name == "vd"
                            && operand.usage == RuntimeOperandUsage::Destination
                            && operand.register.bank == RegisterBank::Vector
                    });
                    if vector_source.map(|operand| operand.register.physical_number)
                        != Some(final_target_register)
                        || vector_destination.map(|operand| operand.register.physical_number)
                            != Some(destination)
                    {
                        return Err(invalid(
                            "V12 vector consumer's decoded vs2/vd operands do not preserve the target-to-consumer dataflow",
                        ));
                    }

                    if consumer_uses_scalar {
                        let producer = span_instructions[0];
                        let producer_operation = producer
                            .instruction_metadata()
                            .map(|metadata| metadata.mnemonic());
                        let scalar_sources = consumer_sources
                            .iter()
                            .filter(|operand| {
                                operand.usage == RuntimeOperandUsage::Source
                                    && operand.register.bank == RegisterBank::Integer
                            })
                            .map(|operand| operand.register.physical_number)
                            .collect::<Vec<_>>();
                        let Some(scalar_register) = scalar_sources.first().copied() else {
                            return Err(invalid(
                                "V12 `.vx` consumer has no decoded scalar source register",
                            ));
                        };
                        let producer_shape = producer_operation
                            .and_then(|operation| integer_alu_shape(operation, request.xlen));
                        let producer_sources = producer
                            .register_operands()
                            .into_iter()
                            .filter(|operand| {
                                operand.usage == RuntimeOperandUsage::Source
                                    && operand.register.bank == RegisterBank::Integer
                            })
                            .map(|operand| operand.register.physical_number)
                            .collect::<Vec<_>>();
                        let producer_site = consumer_ordinal - 1;
                        let producer_state = states[hart].get(producer_site);
                        let consumer_state = states[hart].get(consumer_ordinal);
                        if scalar_sources.len() != 1
                            || scalar_register != r.value
                            || producer_operation.is_none_or(|operation| {
                                !has_positive_scalar_producer(operation)
                                    || !is_randomized_gpr_alu(producer, request)
                            })
                            || producer_shape.is_none_or(|shape| {
                                matches!(shape, IntegerAluShape::ImmediateOnly { .. })
                            })
                            || integer_destination(producer) != Some(scalar_register)
                            || !producer_sources.contains(&scalar_register)
                            || producer_state.is_none_or(|state| {
                                matches!(
                                    state.knowledge(scalar_register),
                                    RegisterKnowledge::Uninitialized
                                        | RegisterKnowledge::ArchitecturallyNondeterministic
                                )
                            })
                            || consumer_state.is_none_or(|state| {
                                state.knowledge(scalar_register)
                                    == RegisterKnowledge::Uninitialized
                                    || state.knowledge(scalar_register)
                                        == RegisterKnowledge::ArchitecturallyNondeterministic
                            })
                        {
                            return Err(invalid(
                                "V12 `.vx` consumer must read a deterministic result from one positive-weight request-supported base GPR producer",
                            ));
                        }
                    }
                    Some((consumer_operation, destination))
                } else {
                    None
                };
                let (body_vl, body_vtype, load_mnemonic) = match body_sew {
                    32 => (4, 16, "vle32.v"),
                    64 => (2, 24, "vle64.v"),
                    _ => return Err(invalid("vector body uses an unsupported active SEW")),
                };
                let mut expected = vec![
                    "csrrwi x0, vstart, 0".into(),
                    "csrrwi x0, vxrm, 0".into(),
                    "csrrwi x0, vxsat, 0".into(),
                ];
                if randomized_v3 {
                    for csr in ["vstart", "vxrm", "vxsat"] {
                        append_zero_source_csr_forms(
                            &projected,
                            request,
                            csr,
                            r.result,
                            &mut expected,
                        )?;
                    }
                }
                expected.extend([
                    format!("vsetvli x{}, x0, 0", r.result),
                    "vmv.v.i v2, 0".into(),
                    "vmv.v.i v3, 0".into(),
                    "vmv.v.i v4, 0".into(),
                    "vmv.v.i v1, 1".into(),
                    format!("vsetivli x{}, {body_vl}, {body_vtype}", r.result),
                    format!("{load_mnemonic} v2, (x{})", r.address),
                ]);
                for (index, operation) in operations.iter().enumerate() {
                    let (vector_destination, vector_data_source) =
                        super::spec::FragmentProgramRequest::vector_arithmetic_registers(index);
                    expected.push(
                        super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                            operation,
                            r.value,
                            request.xlen,
                            vector_destination,
                            vector_data_source,
                        )
                        .ok_or_else(|| {
                            invalid("vector catalog assembly template is unavailable")
                        })?,
                    );
                }
                let final_vector_register = if operation_count % 2 == 1 { 3 } else { 4 };
                let final_vector_register = consumer
                    .as_ref()
                    .map_or(final_vector_register, |(_, destination)| *destination);
                if let Some((operation, destination)) = consumer.as_ref() {
                    let (consumer_destination, consumer_data_source) =
                        super::spec::FragmentProgramRequest::vector_arithmetic_registers(
                            operation_count,
                        );
                    expected.push(
                        super::spec::FragmentProgramRequest::vector_arithmetic_assembly(
                            operation,
                            r.value,
                            request.xlen,
                            consumer_destination,
                            consumer_data_source,
                        )
                        .ok_or_else(|| {
                            invalid("V12 vector consumer catalog assembly template is unavailable")
                        })?,
                    );
                    if *destination != consumer_destination {
                        return Err(invalid(
                            "V12 vector consumer destination differs from its catalog-bound slot",
                        ));
                    }
                }
                expected.extend([
                    format!("vmv.x.s x{}, v{final_vector_register}", r.result),
                ]);
                if requires_vector_private_memory_round_trip {
                    expected.extend([
                        format!("vsetvli x{}, x0, 0", r.result),
                        format!("vse8.v v{final_vector_register}, (x{})", r.address),
                        format!("vle8.v v5, (x{})", r.address),
                        "vadd.vv v6, v5, v1".into(),
                    ]);
                    let target_site = projected
                        .get(arithmetic_start + operation_count - 1)
                        .map(|entry| entry.0)
                        .ok_or_else(|| {
                            invalid("V15 vector round trip has no preceding vector target")
                        })?;
                    validate_vector_private_memory_round_trip_provenance(
                        fragment,
                        request,
                        hart,
                        &code[hart],
                        &states[hart],
                        target_site,
                        final_vector_register,
                    )?;
                }
                expected.extend([
                    "csrrwi x0, vstart, 0".into(),
                    "csrrwi x0, vxrm, 0".into(),
                    "csrrwi x0, vxsat, 0".into(),
                    "vsetivli x0, 0, 0".into(),
                ]);
                (expected, 8 + inserted_csr_forms)
            }
            _ => (Vec::new(), 0),
        };
        if projected.len() != expected.len() {
            return Err(invalid(format!(
                "optional architectural state effects differ from their complete admitted sequence: variant={} hart={hart} projected_len={} expected_len={} init_count={init_count} init_end={} body_start={} body_end={}",
                fragment.variant,
                projected.len(),
                expected.len(),
                fragment.seals[hart].init_end,
                fragment.seals[hart].body_start,
                fragment.seals[hart].body_end,
            )));
        }
        for (index, ((ordinal, instruction), text)) in
            projected.iter().zip(expected.iter()).enumerate()
        {
            let assembly_matches = matches_assembly(instruction, request, text);
            let phase_matches = if index < init_count {
                *ordinal < fragment.seals[hart].init_end
            } else {
                *ordinal >= fragment.seals[hart].body_start
                    && *ordinal < fragment.seals[hart].body_end
            };
            if !assembly_matches || !phase_matches {
                return Err(invalid(format!(
                    "FP/Vector state sequence mismatch: variant={} hart={hart} index={index} ordinal={ordinal} actual={instruction} expected={text} assembly_matches={assembly_matches} phase_matches={phase_matches} init_count={init_count} init_end={} body_start={} body_end={}",
                    fragment.variant,
                    fragment.seals[hart].init_end,
                    fragment.seals[hart].body_start,
                    fragment.seals[hart].body_end,
                )));
            }
        }
        if fragment.variant == "fp-rounding" {
            validate_fp_done_restore_state(
                request,
                &code[hart],
                &fragment.instruction_roles[hart],
                &fragment.seals[hart],
                &projected,
            )?;
        }
        if fragment.variant == "fp-rounding" {
            let site = projected[0].0;
            const FRACTIONAL_INPUTS: [u64; 8] = [
                0x3fc0_0000,
                0x4020_0000,
                0x4050_0000,
                0x4090_0000,
                0x412c_0000,
                0x41f6_0000,
                0x42f7_0000,
                0x447a_6000,
            ];
            let input_is_admitted = matches!(
                states[hart][site].0[r.value as usize],
                Value::Constant(bits) if FRACTIONAL_INPUTS.contains(&bits)
            );
            if !input_is_admitted {
                return Err(invalid(
                    "FP initialization must establish one of the admitted finite fractional input bit patterns before writing f0",
                ));
            }
            if request.randomization == super::spec::FragmentRandomization::On
                && request.body_length_range.max > 0
            {
                const FP_ARITHMETIC_OPERAND: u64 = 0x3e80_0000; // exactly 0.25
                let second_input_site = projected.iter().find(|(_, instruction)| {
                    matches_assembly(instruction, request, &format!("fmv.w.x f1, x{}", r.value))
                });
                let arithmetic_input_is_admitted = second_input_site.is_some_and(|(site, _)| {
                    matches!(
                        states[hart][*site].0[r.value as usize],
                        Value::Constant(bits) if bits == FP_ARITHMETIC_OPERAND
                    )
                });
                if !arithmetic_input_is_admitted {
                    return Err(invalid(
                        "FP arithmetic must be seeded with the exact finite binary32 value 0.25",
                    ));
                }
                const FP_FUSED_OPERAND: u64 = 0x3f00_0000; // exactly 0.5
                let third_input_site = projected.iter().find(|(_, instruction)| {
                    matches_assembly(instruction, request, &format!("fmv.w.x f2, x{}", r.value))
                });
                let fused_input_is_admitted = third_input_site.is_some_and(|(site, _)| {
                    matches!(
                        states[hart][*site].0[r.value as usize],
                        Value::Constant(bits) if bits == FP_FUSED_OPERAND
                    )
                });
                if !fused_input_is_admitted {
                    return Err(invalid(
                        "FP fused arithmetic must be seeded with the exact finite binary32 value 0.5",
                    ));
                }
            }
        }
        if fragment.variant == "vector-frozen" {
            validate_vector_post_restore_gpr_consumer_span(
                fragment,
                request,
                spec,
                hart,
            )?;
            let randomized_request = request.randomization
                == super::spec::FragmentRandomization::On
                && request.body_length_range.max > 0;
            let randomized_v3 = request.randomization == super::spec::FragmentRandomization::On
                && request.body_length_range.max > 0
                && request.rng_scheme.uses_isolated_v3_behavior();
            let requires_vector_result_consumer = spec.map_or(
                randomized_request
                    && request.rng_scheme.uses_isolated_v12_behavior()
                    && request.capabilities.vector
                    && request.execution_profile.admits_vector(),
                |spec| request.admits_vector_result_consumer(spec),
            );
            let requires_vector_private_memory_round_trip =
                request_admits_vector_private_memory_round_trip(request, spec);
            if requires_vector_private_memory_round_trip {
                validate_vector_done_restore_state(
                    request,
                    &code[hart],
                    &fragment.instruction_roles[hart],
                    &fragment.seals[hart],
                    &projected,
                )?;
            }
            let inserted_csr_forms = if randomized_v3 {
                zero_source_csr_forms(request, "vstart", r.result).len() * 3
            } else {
                0
            };
            let arithmetic_start = 10 + inserted_csr_forms;
            let array_load_index = 9 + inserted_csr_forms;
            let operation_count = projected.len().saturating_sub(
                15 + inserted_csr_forms
                    + usize::from(requires_vector_result_consumer)
                    + 4 * usize::from(requires_vector_private_memory_round_trip),
            );
            for index in 0..operation_count {
                let arithmetic_site = projected[arithmetic_start + index].0;
                let uses_scalar = projected[arithmetic_start + index]
                    .1
                    .instruction_metadata()
                    .is_some_and(|metadata| metadata.mnemonic().ends_with(".vx"));
                if uses_scalar {
                    if request.rng_scheme.uses_isolated_v3_behavior()
                        && request.randomization == super::spec::FragmentRandomization::On
                        && request.body_length_range.max > 0
                    {
                        let scalar_was_initialized = states[hart][arithmetic_site]
                            .knowledge(r.value)
                            != super::symbolic::RegisterKnowledge::Uninitialized;
                        let scalar_producer =
                            code[hart][..arithmetic_site].iter().enumerate().rev().find(
                                |(ordinal, instruction)| {
                                    *ordinal >= fragment.seals[hart].body_start
                                        && integer_destination(instruction) == Some(r.value)
                                },
                            );
                        if !scalar_was_initialized
                            || scalar_producer.is_none_or(|(_, instruction)| {
                                randomized_gpr_alu_rejection_reason(instruction, request).is_some()
                            })
                        {
                            return Err(invalid(
                                "V3 vector .vx arithmetic must consume a live request-supported GPR ALU result",
                            ));
                        }
                    } else if !matches!(
                        states[hart][arithmetic_site].0[r.value as usize],
                        Value::Constant(3)
                    ) {
                        return Err(invalid(
                            "vector .vx arithmetic must consume the initialized scalar value 3",
                        ));
                    }
                }
            }
            let loads = fragment.local_accesses[hart]
                .iter()
                .filter(|access| access.ordinal == projected[array_load_index].0)
                .collect::<Vec<_>>();
            if loads.len() != 1
                || loads[0].write
                || loads[0].width_bytes != 16
                || loads[0].offset != request.layout.shared_rw_base
                || fragment
                    .local_accesses
                    .iter()
                    .enumerate()
                    .any(|(owner, accesses)| {
                        accesses.iter().any(|access| {
                            access.write
                                && access.ordinal >= fragment.seals[owner].body_start
                                && access.ordinal < fragment.seals[owner].body_end
                                && ByteRange::new(access.offset, u64::from(access.width_bytes))
                                    .overlaps(&ByteRange::new(request.layout.shared_rw_base, 16))
                        })
                    })
            {
                return Err(invalid(
                    "fixed VL vector input must be the complete frozen initialized four-word array",
                ));
            }
        }
    }
    if fragment.variant == "cmo-preserve" {
        let block_bytes = u64::from(
            request
                .execution_profile
                .cache_block_bytes
                .ok_or_else(|| invalid("CMO block size missing"))?,
        );
        let block = ByteRange::new(request.layout.shared_rw_base, block_bytes);
        let image = initial_byte_image(fragment, code)?;
        if block.start % block_bytes != 0
            || (block.start..block.end).any(|byte| !image.contains_key(&byte))
            || fragment.local_accesses[1].iter().any(|access| {
                access.write
                    && ByteRange::new(access.offset, u64::from(access.width_bytes)).overlaps(&block)
            })
        {
            return Err(invalid(
                "CMO operates on an incompletely initialized or concurrently written physical block",
            ));
        }
        for hart in 0..2 {
            let operations = code[hart]
                .iter()
                .enumerate()
                .filter(|(_, instruction)| {
                    instruction
                        .memory_operands()
                        .iter()
                        .any(|memory| memory.access == RuntimeMemoryAccess::CacheBlock)
                })
                .collect::<Vec<_>>();
            if operations.len() != if hart == 0 { 1 } else { 0 } {
                return Err(invalid(
                    "CMO shape lost its unique content-preserving operation",
                ));
            }
            if hart == 0 {
                let site = operations[0].0;
                let before = (0..site)
                    .rev()
                    .find(|ordinal| {
                        code[hart][*ordinal]
                            .instruction_metadata()
                            .is_some_and(|metadata| {
                                metadata.concurrency_semantics().is_some_and(|semantics| {
                                    semantics.class == MemoryConcurrencyClass::MemoryFence
                                })
                            })
                    })
                    .ok_or_else(|| invalid("CMO has no ordering fence before its operation"))?;
                if site < fragment.seals[0].body_start
                    || site + 1 >= fragment.seals[0].body_end
                    || !matches_assembly(code[0][before], request, "fence rw, rw")
                    || !matches_assembly(code[0][site + 1], request, "fence rw, rw")
                {
                    return Err(invalid(
                        "CMO's operation and two full fences must complete before publication and DONE",
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_kind_structure(
    fragment: &PairFragment,
    layout: &FragmentLayout,
) -> Result<(), FragmentValidationError> {
    let body = |hart: usize| {
        fragment.local_accesses[hart]
            .iter()
            .filter(|access| {
                local_access_is_data(access, layout.control_base)
                    && access.ordinal >= fragment.seals[hart].body_start
                    && access.ordinal < fragment.seals[hart].body_end
            })
            .collect::<Vec<_>>()
    };
    let init = |hart: usize| {
        fragment.local_accesses[hart]
            .iter()
            .filter(|access| {
                local_access_is_data(access, layout.control_base)
                    && access.ordinal < fragment.seals[hart].init_end
            })
            .collect::<Vec<_>>()
    };
    let within = |access: &&LocalAccess, range: ByteRange| {
        let envelope = local_access_envelope(access);
        range.start <= envelope.start && envelope.end <= range.end
    };
    let (image, image_size) = layout.shared_image_region();
    let image = ByteRange::new(image, image_size);
    let shared = fragment
        .effects
        .resources
        .shared_rw_mem
        .ranges
        .iter()
        .copied()
        .next();
    match fragment.kind {
        FragmentKind::Reg => {
            if fragment
                .local_accesses
                .iter()
                .flatten()
                .any(|access| local_access_is_data(access, layout.control_base))
            {
                return Err(invalid("REG shape may not access memory"));
            }
        }
        FragmentKind::PrivateMem => {
            for hart in 0..2 {
                if fragment.local_accesses[hart].iter().any(|access| {
                    let owned = &fragment.effects.resources.private_mem[hart].ranges;
                    let envelope = local_access_envelope(access);
                    local_access_is_data(access, layout.control_base)
                        && !owned
                            .iter()
                            .any(|range| range.start <= envelope.start && envelope.end <= range.end)
                }) {
                    return Err(invalid(
                        "PRIVATE_MEM access is outside the current hart's private byte set",
                    ));
                }
            }
        }
        FragmentKind::SharedRead => match fragment.variant.as_str() {
            "shared-stable-read" => {
                // The shared image is established during INIT. Only BODY is
                // required to treat that image as frozen and read-only.
                if (0..2).any(|hart| {
                    body(hart)
                        .iter()
                        .filter(|access| local_access_is_data(access, layout.control_base))
                        .any(|access| access.write || !within(access, image))
                }) {
                    return Err(invalid(
                        "shared-stable-read must read only the frozen image",
                    ));
                }
            }
            "shared-table-read" => {
                let area =
                    shared.ok_or_else(|| invalid("shared table has no mutable init allocation"))?;
                if (0..2).any(|hart| {
                    body(hart).iter().any(|access| {
                        let envelope = local_access_envelope(access);
                        let private = fragment.effects.resources.private_mem[hart]
                            .ranges
                            .iter()
                            .any(|owned| {
                                owned.start <= envelope.start && envelope.end <= owned.end
                            });
                        !private && (access.write || !within(access, area))
                    })
                }) || init(0)
                    .iter()
                    .filter(|access| access.write && within(access, area))
                    .count()
                    == 0
                    || init(1)
                        .iter()
                        .any(|access| access.write && within(access, area))
                {
                    return Err(invalid(
                        "shared-table-read must have one INIT writer and a frozen BODY established by READY",
                    ));
                }
            }
            "byte-lane-split" => {
                let area = shared
                    .ok_or_else(|| invalid("byte-lane split has no shared word allocation"))?;
                if fragment
                    .internal_joins
                    .iter()
                    .any(|points| points.len() < 3)
                    || (0..2).any(|hart| body(hart).iter().any(|access| !within(access, area)))
                    || (0..2).any(|hart| {
                        body(hart)
                            .iter()
                            .any(|access| access.write && access.width_bytes != 1)
                    })
                {
                    return Err(invalid(
                        "byte-lane split must use disjoint byte stores and an internal JOIN",
                    ));
                }
            }
            other => return Err(invalid(format!("unknown SHARED_READ variant `{other}`"))),
        },
        FragmentKind::StableUpdate => {
            let area = shared.ok_or_else(|| invalid("stable-update has no shared allocation"))?;
            for hart in 0..2 {
                if body(hart)
                    .iter()
                    .any(|access| !within(access, area) || (access.write && !access.invariant))
                {
                    return Err(FragmentValidationError::UnorderedSharedWrite(
                        "STABLE_UPDATE body must remain inside its allocation and every body store must be independently certified invariant".into()));
                }
                if init(hart)
                    .iter()
                    .any(|access| access.write && !within(access, area))
                {
                    return Err(invalid("STABLE_UPDATE initializer escapes its allocation"));
                }
            }
        }
        FragmentKind::OrderedShared => {
            if fragment.polls.is_empty() {
                return Err(invalid("ORDERED_SHARED must declare its exact wait sites"));
            }
        }
    }
    Ok(())
}

/// Verify each cross-hart data conflict is ordered by the actual full or
/// release/acquire event graph. Only fixed, canonical RVWMO litmus skeletons
/// can admit their specifically declared shared overlaps without an explicit
/// full fence; arbitrary fragments cannot opt themselves into that exception.
fn validate_cross_hart_memory_order(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    states: &[Vec<RegisterValues>; 2],
) -> Result<(), FragmentValidationError> {
    let layout = &request.layout;
    #[derive(Clone, Copy)]
    struct Node {
        hart: usize,
        access: LocalAccess,
    }
    let mut nodes = Vec::new();
    for hart in 0..2 {
        for access in &fragment.local_accesses[hart] {
            let range = local_access_envelope(access);
            if !local_access_is_data(access, layout.control_base) {
                continue;
            }
            let own = fragment.effects.resources.private_mem[hart]
                .ranges
                .iter()
                .any(|owned| owned.start <= range.start && range.end <= owned.end);
            let shared_table_dynamic = fragment.kind == FragmentKind::SharedRead
                && fragment.variant == "shared-table-read"
                && access.dynamic.is_some()
                && !access.write;
            if access.dynamic.is_some() && !own && !shared_table_dynamic {
                return Err(FragmentValidationError::ResourceViolation(format!(
                    "hart {hart} dynamic access envelope [{}, {}) is neither exclusively private nor an admitted frozen shared-table read",
                    range.start, range.end
                )));
            }
            let shared_candidate = fragment
                .effects
                .resources
                .shared_rw_mem
                .ranges
                .iter()
                .any(|resource| resource.start <= range.start && range.end <= resource.end);
            let frozen = ByteRange::new(layout.shared_image_offset, layout.shared_image_size);
            let shared_ro = access.dynamic.is_none()
                && !access.write
                && frozen.start <= range.start
                && range.end <= frozen.end;
            let shared = shared_candidate
                && (access.dynamic.is_none()
                    || (shared_table_dynamic
                        && fragment.effects.resources.shared_rw_mem.ranges.iter().any(
                            |resource| resource.start <= range.start && range.end <= resource.end,
                        )));
            if !own && !shared && !shared_ro {
                return Err(FragmentValidationError::ResourceViolation(format!(
                    "hart {hart} accesses [{}, {}) outside its declared resources",
                    range.start, range.end
                )));
            }
            if !own {
                nodes.push(Node {
                    hart,
                    access: *access,
                });
            }
        }
    }
    let mut edges = vec![Vec::<usize>::new(); nodes.len()];
    // Program order by itself is not a global RVWMO ordering edge. Only the
    // certified fence/publication windows below establish cross-hart order;
    // dependency litmus exceptions are verified separately.
    let mut per_hart = [Vec::<usize>::new(), Vec::<usize>::new()];
    for (index, node) in nodes.iter().enumerate() {
        per_hart[node.hart].push(index);
    }
    for sites in &mut per_hart {
        sites.sort_by_key(|index| {
            (
                nodes[*index].access.ordinal,
                nodes[*index].access.local_order,
            )
        });
    }

    // Each full rendezvous uses the same two word numbers reversed on the
    // peer. A missing partner is a deadlock-capable shell, never a certificate.
    for hart in 0..2 {
        let peer = 1 - hart;
        for point in fragment.internal_joins[hart]
            .iter()
            .filter(|point| point.kind == SyncKind::Full)
        {
            let mate = fragment.internal_joins[peer].iter().find(|candidate| {
                candidate.kind == SyncKind::Full
                    && candidate.own_word == point.peer_word
                    && candidate.peer_word == point.own_word
            });
            let Some(mate) = mate else {
                return Err(invalid("full rendezvous is missing its peer half"));
            };
            let before = nodes
                .iter()
                .enumerate()
                .filter_map(|(index, node)| {
                    let boundary = if node.hart == hart {
                        point.ordinal
                    } else {
                        mate.ordinal
                    };
                    (node.access.ordinal < boundary).then_some(index)
                })
                .collect::<Vec<_>>();
            let after = nodes
                .iter()
                .enumerate()
                .filter_map(|(index, node)| {
                    let boundary = if node.hart == hart {
                        point.end_ordinal
                    } else {
                        mate.end_ordinal
                    };
                    (node.access.ordinal >= boundary).then_some(index)
                })
                .collect::<Vec<_>>();
            for source in &before {
                edges[*source].extend(after.iter().copied());
            }
        }
    }

    // A release/acquire pair is identified by the exact fresh control address.
    // A rw,w release covers both reads and writes. A w,w publication covers
    // preceding writes only; it must not accidentally certify a reader's
    // earlier observation as ordered before the peer's later mutation.
    for publisher in 0..2 {
        let consumer = 1 - publisher;
        for release in fragment.internal_joins[publisher]
            .iter()
            .filter(|point| point.kind == SyncKind::Release)
        {
            if release.offset < layout.control_base {
                continue;
            }
            let matching = fragment.internal_joins[consumer]
                .iter()
                .filter(|point| point.kind == SyncKind::Acquire && point.offset == release.offset)
                .collect::<Vec<_>>();
            if matching.len() > 1 {
                return Err(invalid("one-shot release has multiple acquire consumers"));
            }
            let Some(acquire) = matching.first() else {
                continue;
            };
            let publisher_code = site_code(fragment, publisher);
            let fence = (0..release.ordinal - 1)
                .rev()
                .find(|site| {
                    publisher_code[*site]
                        .instruction_metadata()
                        .is_some_and(|metadata| {
                            metadata.concurrency_semantics().is_some_and(|semantics| {
                                semantics.class == MemoryConcurrencyClass::MemoryFence
                            })
                        })
                })
                .ok_or_else(|| invalid("publication lost its validated release fence"))?;
            let orders_reads = matches_assembly(publisher_code[fence], request, "fence rw, w");
            let before = per_hart[publisher]
                .iter()
                .copied()
                .filter(|node| {
                    nodes[*node].access.ordinal < release.ordinal
                        && (nodes[*node].access.write || orders_reads)
                })
                .collect::<Vec<_>>();
            let after = per_hart[consumer]
                .iter()
                .copied()
                .filter(|node| nodes[*node].access.ordinal >= acquire.end_ordinal)
                .collect::<Vec<_>>();
            for source in &before {
                edges[*source].extend(after.iter().copied());
            }
        }
    }

    let litmus = validate_fixed_litmus_shape(fragment, request, states)?;
    for (left, a) in nodes.iter().enumerate().filter(|(_, node)| node.hart == 0) {
        for (right, b) in nodes.iter().enumerate().filter(|(_, node)| node.hart == 1) {
            let ar = local_access_envelope(&a.access);
            let br = local_access_envelope(&b.access);
            if !ar.overlaps(&br) || (!a.access.write && !b.access.write) {
                continue;
            }
            // Image-preserving writes alone cannot change what a reader sees.
            // If either side can change bytes, however, the particular pair of
            // events must be ordered or be one of the exact litmus overlaps.
            let mutable =
                (a.access.write && !a.access.invariant) || (b.access.write && !b.access.invariant);
            if !mutable || reachable(&edges, left, right) || reachable(&edges, right, left) {
                continue;
            }
            if litmus.as_ref().is_some_and(|(name, domains)| {
                litmus_allows_overlap(name, &ar, &br, layout, domains)
            }) {
                continue;
            }
            return Err(FragmentValidationError::InternalConflict(format!(
                "{} has unordered cross-hart byte accesses [{}, {}) and [{}, {})",
                fragment.variant, ar.start, ar.end, br.start, br.end
            )));
        }
    }
    Ok(())
}

fn reachable(edges: &[Vec<usize>], from: usize, target: usize) -> bool {
    let mut seen = vec![false; edges.len()];
    let mut pending = vec![from];
    while let Some(node) = pending.pop() {
        if node == target {
            return true;
        }
        if seen[node] {
            continue;
        }
        seen[node] = true;
        pending.extend(edges[node].iter().copied());
    }
    false
}

/// Validate the relevant typed memory events and the actual register def/use
/// chains. Equal values and an opcode occurring elsewhere in the fragment do
/// not establish a PPO edge or a particular reads-from source.
fn validate_fixed_litmus_shape(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    states: &[Vec<RegisterValues>; 2],
) -> Result<Option<(&'static str, Vec<ByteRange>)>, FragmentValidationError> {
    let name = match fragment.variant.as_str() {
        "corr" => "corr",
        "data-dependency-cycle" => "data-dependency-cycle",
        "control-dependency-cycle" => "control-dependency-cycle",
        "ppo13" => "ppo13",
        "ppo12" => "ppo12",
        "control-amo" => "control-amo",
        _ => return Ok(None),
    };
    if fragment.kind != FragmentKind::OrderedShared {
        return Err(invalid(
            "a dependency-litmus name cannot certify another generator kind",
        ));
    }
    let layout = &request.layout;
    let code = [site_code(fragment, 0), site_code(fragment, 1)];
    let body = |hart: usize| {
        fragment.local_accesses[hart]
            .iter()
            .filter(|access| {
                fragment.seals[hart].body_start <= access.ordinal
                    && access.ordinal < fragment.seals[hart].body_end
            })
            .collect::<Vec<_>>()
    };
    let h0 = body(0);
    let h1 = body(1);
    fn at<'a>(items: &[&'a LocalAccess], offset: u64, write: bool) -> Vec<&'a LocalAccess> {
        items
            .iter()
            .filter(|access| access.offset == offset && access.write == write)
            .copied()
            .collect::<Vec<_>>()
    }
    let one = |items: &[&LocalAccess],
               offset: u64,
               write: bool|
     -> Result<LocalAccess, FragmentValidationError> {
        let sites = at(items, offset, write);
        if sites.len() != 1 || sites[0].width_bytes != 4 {
            return Err(invalid(
                "litmus object lost its unique full-word access identity",
            ));
        }
        Ok(*sites[0])
    };
    let class = |hart: usize, site: usize| {
        code[hart][site]
            .instruction_metadata()
            .and_then(|metadata| metadata.concurrency_semantics())
            .map(|semantics| semantics.class)
    };
    let plain_read = |hart: usize, access: LocalAccess| -> Result<(), FragmentValidationError> {
        let instruction = code[hart][access.ordinal];
        let destination = integer_destination(instruction);
        let memory_class = class(hart, access.ordinal);
        if memory_class != Some(MemoryConcurrencyClass::PlainLoad)
            || !destination.is_some_and(|rd| request.registers.ordinary().contains(&rd))
        {
            return Err(invalid(format!(
                "{name} h{hart} site {} (`{instruction:?}`) must be an ordinary typed scalar load to an ordinary register; class={memory_class:?}, rd={destination:?}",
                access.ordinal
            )));
        }
        Ok(())
    };
    let dependency = |hart: usize, site: usize, from: usize, operand: &str| {
        operand_number(code[hart][site], operand)
            .is_some_and(|register| states[hart][site].depends_on(register, from))
    };
    let address_dependency = |hart: usize, site: usize, from: usize| {
        code[hart][site]
            .memory_operands()
            .first()
            .and_then(|memory| memory.base_register.as_ref())
            .is_some_and(|base| states[hart][site].depends_on(base.register.physical_number, from))
    };
    let data_dependency = |hart: usize, site: usize, from: usize| {
        code[hart][site]
            .instruction_metadata()
            .and_then(|metadata| metadata.concurrency_semantics())
            .and_then(|semantics| semantics.data_operand.as_deref())
            .is_some_and(|operand| dependency(hart, site, from, operand))
    };
    let control_dependency = |hart: usize, from: usize, to: usize| {
        (from + 1..to).any(|site| {
            matches!(
                code[hart][site],
                RiscvInstruction::Pseudo(
                    PseudoInstruction::BranchNotZero { .. }
                        | PseudoInstruction::BranchNotEqual { .. }
                        | PseudoInstruction::ConditionalBranch { .. }
                )
            ) && code[hart][site].register_operands().iter().any(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && states[hart][site].depends_on(operand.register.physical_number, from)
            })
        })
    };
    let fences = |hart: usize, start: usize, end: usize| {
        (start..end)
            .filter(|site| {
                code[hart][*site]
                    .instruction_metadata()
                    .is_some_and(|metadata| {
                        metadata.concurrency_semantics().is_some_and(|semantics| {
                            semantics.class == MemoryConcurrencyClass::MemoryFence
                        })
                    })
            })
            .collect::<Vec<_>>()
    };
    let poll =
        |hart: usize,
         offset: u64|
         -> Result<&riscv_instruction_types::FragmentPollRecord, FragmentValidationError> {
            let polls = fragment
                .polls
                .iter()
                .filter(|poll| {
                    poll.hart_id as usize == hart
                        && poll.byte_offset == offset
                        && poll.load_ordinal >= fragment.seals[hart].body_start
                        && poll.branch_ordinal < fragment.seals[hart].body_end
                })
                .collect::<Vec<_>>();
            if polls.len() != 1 {
                return Err(invalid(
                    "litmus needs exactly one declared successful observation of its publication",
                ));
            }
            Ok(polls[0])
        };
    let base = layout.shared_rw_base;
    let x = base;
    let y = base + 8;
    let probe = base + 16;
    let image = initial_byte_image(fragment, &code)?;
    let mut domains = vec![ByteRange::new(x, 4), ByteRange::new(y, 4)];
    let mut permitted = vec![x, y];
    match name {
        "corr" => {
            // V27 chooses X from the two initialized, aligned candidate
            // words. Reconstruct that choice from the actual sealed H0 poll
            // access before checking its declared successful-observation
            // record; the latter must agree with this decoded access.
            let corr_poll_accesses = h0
                .iter()
                .filter(|access| {
                    access.poll
                        && !access.write
                        && access.width_bytes == 4
                        && matches!(access.offset, address if address == base || address == base + 4)
                })
                .collect::<Vec<_>>();
            if corr_poll_accesses.len() != 1 {
                return Err(invalid(
                    "CoRR needs exactly one successful poll of an initialized candidate word",
                ));
            }
            let x = corr_poll_accesses[0].offset;
            domains[0] = ByteRange::new(x, 4);
            permitted[0] = x;
            let observation = poll(0, x)?;
            let writer = one(&h1, x, true)?;
            let reads = at(&h0, x, false);
            if writer.invariant
                || class(1, writer.ordinal) != Some(MemoryConcurrencyClass::PlainStore)
                || data_value(code[1][writer.ordinal], &states[1][writer.ordinal])
                    != Value::Constant(1)
                || image_value(&image, x, 4) != Some(0)
                || !at(&h0, x, true).is_empty()
                || reads.len() < 3
                || reads.iter().any(|access| {
                    access.width_bytes != 4 || access.ordinal < observation.load_ordinal
                })
                || !fences(0, observation.load_ordinal, fragment.seals[0].body_end).is_empty()
            {
                return Err(invalid(
                    "CoRR needs one zero-to-one writer and unfenced, same-width post-observation reads",
                ));
            }
            for read in reads.iter().filter(|access| !access.poll) {
                plain_read(0, **read)?;
                if reads
                    .iter()
                    .filter(|earlier| earlier.ordinal < read.ordinal)
                    .any(|earlier| address_dependency(0, read.ordinal, earlier.ordinal))
                {
                    return Err(invalid(
                        "CoRR's independent address delay was replaced by a previous X-load dependency",
                    ));
                }
            }
            if h0.iter().any(|access| access.write || access.offset != x)
                || h1.iter().any(|access| {
                    !access.write || !matches!(access.offset,offset if offset==x || offset==y)
                })
            {
                return Err(invalid(
                    "CoRR contains an undeclared competing read or data version",
                ));
            }
        }
        "data-dependency-cycle" | "control-dependency-cycle" | "ppo13" => {
            let rx = one(&h0, x, false)?;
            let wy_sites = at(&h0, y, true);
            let expected_wy_count = if name == "control-dependency-cycle" { 2 } else { 1 };
            if wy_sites.len() != expected_wy_count
                || wy_sites.iter().any(|access| access.width_bytes != 4)
            {
                return Err(invalid(
                    "dependency cycle lost its expected full-word Y publication path",
                ));
            }
            let wy = *wy_sites[0];
            let wx = one(&h1, x, true)?;
            let observation = poll(1, y)?;
            plain_read(0, rx)?;
            if wy_sites.iter().any(|access| rx.ordinal >= access.ordinal)
                || observation.branch_ordinal >= wx.ordinal
                || image_value(&image, x, 4) != Some(0)
                || image_value(&image, y, 4) != Some(0)
                || wy_sites.iter().any(|access| {
                    class(0, access.ordinal) != Some(MemoryConcurrencyClass::PlainStore)
                        || data_value(code[0][access.ordinal], &states[0][access.ordinal])
                            != Value::Constant(1)
                        || !fences(0, rx.ordinal, access.ordinal).is_empty()
                })
                || class(1, wx.ordinal) != Some(MemoryConcurrencyClass::PlainStore)
                || data_value(code[1][wx.ordinal], &states[1][wx.ordinal]) != Value::Constant(1)
            {
                return Err(invalid(
                    "dependency cycle lost its zero inputs, constant publication paths or unfenced test window",
                ));
            }
            let consumer_fences = fences(1, observation.branch_ordinal + 1, wx.ordinal);
            if consumer_fences.len() != 1
                || !matches_assembly(code[1][consumer_fences[0]], request, "fence r, w")
            {
                return Err(invalid(
                    "cycle consumer must order its successful read before the X store using the actual r,w fence",
                ));
            }
            if name == "data-dependency-cycle" && !data_dependency(0, wy.ordinal, rx.ordinal) {
                return Err(invalid(
                    "S10 store data no longer syntactically depends on the ordinary X load",
                ));
            }
            if name == "control-dependency-cycle"
                && wy_sites.iter().any(|access| {
                    !control_dependency(0, rx.ordinal, access.ordinal)
                        || data_dependency(0, access.ordinal, rx.ordinal)
                        || address_dependency(0, access.ordinal, rx.ordinal)
                })
            {
                return Err(invalid(
                    "S11 lost a real branch-controlled publication path or introduced a data/address dependency that masks it",
                ));
            }
            if name == "control-dependency-cycle" {
                validate_s11_publication_local_cfg(
                    fragment,
                    request,
                    &code[0],
                    [wy_sites[0].ordinal, wy_sites[1].ordinal],
                )?;
            }
            if name == "ppo13" {
                let middle = one(&h0, probe, false)?;
                plain_read(0, middle)?;
                if !(rx.ordinal < middle.ordinal && middle.ordinal < wy.ordinal)
                    || image_value(&image, probe, 4) != Some(7)
                    || !address_dependency(0, middle.ordinal, rx.ordinal)
                    || data_dependency(0, wy.ordinal, rx.ordinal)
                    || address_dependency(0, wy.ordinal, rx.ordinal)
                    || data_dependency(0, wy.ordinal, middle.ordinal)
                    || address_dependency(0, wy.ordinal, middle.ordinal)
                    || control_dependency(0, rx.ordinal, wy.ordinal)
                {
                    return Err(invalid(
                        "PPO13 requires an address-dependent intermediate load followed by an independent store",
                    ));
                }
                domains.push(ByteRange::new(probe, 4));
                permitted.push(probe);
            }
            // S11 has two static Y-store events because its mutually exclusive
            // branch arms each contain a publication. The local CFG check
            // above proves that every normal path executes exactly one of
            // those stores; the sealed memory-event skeleton therefore has
            // three H0 events (one X load plus both Y stores). Other litmus
            // variants retain their original event counts.
            let expected_h0_events = match name {
                "control-dependency-cycle" | "ppo13" => 3,
                _ => 2,
            };
            if h0.len() != expected_h0_events || h1.len() != 2 {
                return Err(invalid(
                    "an extra memory event changes the protected dependency-cycle skeleton",
                ));
            }
        }
        "ppo12" | "control-amo" => {
            let z = y;
            let waits = fragment
                .polls
                .iter()
                .filter(|poll| {
                    poll.hart_id == 1
                        && poll.load_ordinal >= fragment.seals[1].body_start
                        && poll.branch_ordinal < fragment.seals[1].body_end
                })
                .collect::<Vec<_>>();
            if waits.len() != 1 || waits[0].byte_offset < layout.control_base {
                return Err(invalid(
                    "S13/S14 need their own fresh one-shot message object",
                ));
            }
            let observation = waits[0];
            let msg = observation.byte_offset;
            let wd = one(&h0, x, true)?;
            let wm = one(&h0, msg, true)?;
            let wz = one(&h1, z, true)?;
            let zloads = h1
                .iter()
                .copied()
                .filter(|access| {
                    access.offset == z
                        && !access.write
                        && access.width_bytes == 4
                        && class(1, access.ordinal) == Some(MemoryConcurrencyClass::PlainLoad)
                })
                .collect::<Vec<_>>();
            if zloads.len() != 1 {
                return Err(invalid(
                    "Z read-back must be one ordinary load, distinct from any AMO read half",
                ));
            }
            let rz = *zloads[0];
            let rd = one(&h1, x, false)?;
            plain_read(1, rz)?;
            plain_read(1, rd)?;
            if image_value(&image, x, 4) != Some(0)
                || image_value(&image, z, 4) != Some(0)
                || class(0, wd.ordinal) != Some(MemoryConcurrencyClass::PlainStore)
                || !matches!(data_value(code[0][wd.ordinal],&states[0][wd.ordinal]),Value::Constant(value) if value as u32!=0)
                || wd.ordinal >= wm.ordinal
                || observation.branch_ordinal >= wz.ordinal
                || wz.ordinal >= rz.ordinal
                || rz.ordinal >= rd.ordinal
                || !address_dependency(1, rd.ordinal, rz.ordinal)
                || !fences(1, observation.load_ordinal, rd.ordinal).is_empty()
            {
                return Err(invalid(
                    "S13/S14 lost their producer version or unfenced message/store/read-back/data-read ordering",
                ));
            }
            let producer_fences = fences(0, wd.ordinal + 1, wm.ordinal);
            if producer_fences.len() != 1
                || !matches_assembly(code[0][producer_fences[0]], request, "fence w, w")
            {
                return Err(invalid(
                    "S13/S14 producer must retain the specific w,w publication fence",
                ));
            }
            if name == "ppo12" {
                let readback_destination = integer_destination(code[1][rz.ordinal]);
                if class(1, wz.ordinal) != Some(MemoryConcurrencyClass::PlainStore)
                    || (!data_dependency(1, wz.ordinal, observation.load_ordinal)
                        && !address_dependency(1, wz.ordinal, observation.load_ordinal))
                    || data_value(code[1][wz.ordinal], &states[1][wz.ordinal]) != Value::Constant(1)
                    || address_dependency(1, rz.ordinal, observation.load_ordinal)
                    || !readback_destination
                        .is_some_and(|register| states[1][rd.ordinal].loaded_at(register).is_some())
                {
                    return Err(invalid(
                        "PPO12 needs a dependent store and read-back from that store, without a direct message/address bypass",
                    ));
                }
                if h0.len() != 2 || h1.len() != 4 {
                    return Err(invalid(
                        "an extra same-value store or competing Z access destroys PPO12 reads-from provenance",
                    ));
                }
            } else {
                let semantics = code[1][wz.ordinal]
                    .instruction_metadata()
                    .and_then(|metadata| metadata.concurrency_semantics())
                    .ok_or_else(|| invalid("missing AMO semantics"))?;
                if semantics.class != MemoryConcurrencyClass::AtomicRmw
                    || semantics.atomic_operation != Some(AtomicOperationKind::Swap)
                    || semantics.fixed_ordering
                        != Some(riscv_instruction_schema::MemoryOrdering::Relaxed)
                    || !control_dependency(1, observation.load_ordinal, wz.ordinal)
                    || data_dependency(1, wz.ordinal, observation.load_ordinal)
                    || address_dependency(1, wz.ordinal, observation.load_ordinal)
                    || data_value(code[1][wz.ordinal], &states[1][wz.ordinal]) != Value::Constant(1)
                    || h0.len() != 2
                    || h1.len() != 5
                {
                    return Err(invalid(
                        "S14 requires the unannotated control-dependent AMOSWAP and its exclusive read-back provenance",
                    ));
                }
                let zreads = at(&h1, z, false);
                if zreads.len() != 2 || !zreads.iter().any(|read| read.ordinal == wz.ordinal) {
                    return Err(invalid(
                        "AMO read and write effects must belong to the same architectural instruction",
                    ));
                }
            }
            domains.push(ByteRange::new(msg, 4));
            permitted.push(msg);
        }
        _ => unreachable!(),
    }
    if h0.iter().chain(h1.iter()).any(|access| {
        access.width_bytes != 4 || !permitted.contains(&access.offset) || access.invariant
    }) {
        return Err(invalid(
            "litmus name does not authorize extra bytes, altered widths or invariant overrides",
        ));
    }
    Ok(Some((name, domains)))
}

/// Bind S11's fixed two-arm Y publication to the shared finite LocalCFG
/// checker. The graph is reconstructed from final typed instructions and
/// sealed source ordinals; the additional path clause requires exactly one
/// of the two mutually exclusive publication stores on every normal path.
fn validate_s11_publication_local_cfg(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    traceable: &[&RiscvInstruction],
    publication_ordinals: [usize; 2],
) -> Result<(), FragmentValidationError> {
    let seal = fragment
        .seals
        .first()
        .ok_or_else(|| invalid("S11 has no sealed hart 0 stream for its local CFG"))?;
    let roles = fragment
        .instruction_roles
        .first()
        .ok_or_else(|| invalid("S11 has no hart 0 instruction-role stream for its local CFG"))?;
    if traceable.len() != roles.len()
        || seal.body_start >= seal.body_end
        || seal.body_end > traceable.len()
    {
        return Err(invalid(
            "S11 LocalCFG source ordinals, roles, or sealed BODY range are inconsistent",
        ));
    }

    let mut label_ordinals = BTreeMap::<String, usize>::new();
    let mut ordinal = 0usize;
    for instruction in &fragment.code[0] {
        if let RiscvInstruction::Pseudo(PseudoInstruction::Label { name }) = instruction {
            label_ordinals.insert(name.clone(), ordinal);
        } else if super::is_traceable(instruction) {
            ordinal = ordinal.saturating_add(1);
        }
    }
    if ordinal != traceable.len() {
        return Err(invalid(
            "S11 LocalCFG label ordinals do not match the sealed source stream",
        ));
    }
    let labels = label_ordinals
        .iter()
        .map(|(label, ordinal)| (label.as_str(), *ordinal))
        .collect::<BTreeMap<_, _>>();

    let mut publications = publication_ordinals;
    publications.sort_unstable();
    if publications[0] == publications[1]
        || publications[0] <= seal.body_start
        || publications[1] >= seal.body_end
    {
        return Err(invalid(
            "S11's two publication stores are not distinct sites inside the sealed BODY",
        ));
    }
    // `store_at` materializes the data-section address at the point of each
    // store. In S11 that means each arm is `lla address, data; addi address,
    // address, offset...; sw payload, 0(address)`. The fixed branch therefore
    // controls the complete fall-through address setup and publication; it is
    // not necessarily the source instruction immediately preceding the store.
    // Find the unique split before the first publication and validate both
    // address-setup sequences below instead of treating this as a two-store
    // adjacency check.
    let branch_candidates = (seal.body_start..publications[0])
        .filter(|site| {
            matches!(
                traceable.get(*site).copied(),
                Some(RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { .. }))
            )
        })
        .collect::<Vec<_>>();
    let [branch] = branch_candidates.as_slice() else {
        return Err(invalid(
            "S11 needs one fixed nonzero branch before its fall-through publication",
        ));
    };
    let Some(RiscvInstruction::Pseudo(PseudoInstruction::BranchNotZero { label, .. })) =
        traceable.get(*branch).copied()
    else {
        return Err(invalid("S11 publication split is not its fixed nonzero branch"));
    };
    let branch_target = labels
        .get(label.as_str())
        .copied()
        .ok_or_else(|| invalid("S11 publication branch target is unresolved"))?;
    let fallthrough_jump = publications[0]
        .checked_add(1)
        .ok_or_else(|| invalid("S11 fall-through publication ordinal overflows"))?;
    let alternate_arm_start = fallthrough_jump
        .checked_add(1)
        .ok_or_else(|| invalid("S11 alternate-arm ordinal overflows"))?;
    let Some(RiscvInstruction::Pseudo(PseudoInstruction::Jump { label: join_label })) =
        traceable.get(fallthrough_jump).copied()
    else {
        return Err(invalid(
            "S11 fall-through publication arm does not immediately jump over the alternate arm",
        ));
    };
    let join = labels
        .get(join_label.as_str())
        .copied()
        .ok_or_else(|| invalid("S11 publication arms have an unresolved join"))?;
    let expected_join = publications[1]
        .checked_add(1)
        .ok_or_else(|| invalid("S11 alternate publication ordinal overflows"))?;
    if [*branch, publications[0], fallthrough_jump, publications[1]]
        .into_iter()
        .any(|site| roles.get(site) != Some(&FragmentInstructionRole::RequiredStep))
    {
        return Err(invalid(
            "S11 fixed branch, publication stores, and arm-join jump must retain RequiredStep roles",
        ));
    }
    if branch_target != alternate_arm_start
        || branch_target >= publications[1]
        || join != expected_join
        || join > seal.body_end
    {
        return Err(invalid(
            "S11 branch target and two publication arms do not form the fixed forward diamond",
        ));
    }

    let store_base = |site: usize| {
        traceable
            .get(site)?
            .memory_operands()
            .first()?
            .base_register
            .as_ref()
            .map(|base| base.register.physical_number)
    };
    let Some(address_register) = store_base(publications[0]) else {
        return Err(invalid("S11 fall-through publication has no typed address base"));
    };
    if address_register != request.registers.address
        || store_base(publications[1]) != Some(address_register)
    {
        return Err(invalid(
            "S11 alternate publication does not use the same address register",
        ));
    }

    let address_setup_matches = |start: usize, publication: usize, expected_offset: u64| {
        let Some(setup) = traceable.get(start..publication) else {
            return false;
        };
        let Some(RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress { rd, label })) =
            setup.first().copied()
        else {
            return false;
        };
        if rd.physical_index() != address_register || label != super::emitter::DATA_SYMBOL {
            return false;
        }
        let Some(setup_roles) = roles.get(start..publication) else {
            return false;
        };
        if setup_roles
            .iter()
            .any(|role| *role != FragmentInstructionRole::RequiredStep)
        {
            return false;
        }

        let mut remaining = expected_offset;
        let mut saw_addi = false;
        for instruction in &setup[1..] {
            if s07_mnemonic(instruction) != Some("addi")
                || integer_destination(instruction) != Some(address_register)
                || s07_integer_sources(instruction) != BTreeSet::from([address_register])
                || !instruction.memory_operands().is_empty()
            {
                return false;
            }
            let delta = remaining.min(2047) as i64;
            if s07_last_assembly_immediate(instruction) != Some(delta) {
                return false;
            }
            remaining -= delta as u64;
            saw_addi = true;
        }
        saw_addi && remaining == 0
    };
    let Some(fallthrough_offset) = fragment.local_accesses[0]
        .iter()
        .find(|access| access.ordinal == publications[0] && access.write)
        .map(|access| access.offset)
    else {
        return Err(invalid("S11 fall-through publication has no local access record"));
    };
    let Some(alternate_offset) = fragment.local_accesses[0]
        .iter()
        .find(|access| access.ordinal == publications[1] && access.write)
        .map(|access| access.offset)
    else {
        return Err(invalid("S11 alternate publication has no local access record"));
    };
    if fallthrough_offset != alternate_offset
        || !address_setup_matches(*branch + 1, publications[0], fallthrough_offset)
        || !address_setup_matches(branch_target, publications[1], alternate_offset)
    {
        return Err(invalid(
            "S11 publication arms must use fixed data-section address setup for the same Y word",
        ));
    }

    let dynamic_budget = seal.body_end - seal.body_start;
    let contract = local_cfg_contract_from_stream(
        format!("s11.control-dependency-publication.h0.i{}", fragment.instance_id),
        0,
        traceable,
        &labels,
        roles,
        seal.body_start,
        seal.body_end,
        dynamic_budget,
        &[],
        vec![
            SceneLocalCfgDominanceRequirement {
                dominator_node: *branch,
                milestone_node: publications[0],
                milestone_kind: SceneLocalCfgMilestoneKind::Publication,
            },
            SceneLocalCfgDominanceRequirement {
                dominator_node: *branch,
                milestone_node: publications[1],
                milestone_kind: SceneLocalCfgMilestoneKind::Publication,
            },
            SceneLocalCfgDominanceRequirement {
                dominator_node: *branch,
                milestone_node: seal.body_end,
                milestone_kind: SceneLocalCfgMilestoneKind::Completion,
            },
        ],
    )
    .map_err(invalid)?;
    validate_s11_exactly_one_publication_per_path(&contract, publications).map_err(invalid)
}

/// The reusable LocalCFG checker proves finite paths and dominance. This
/// S11-specific path clause adds the litmus invariant that each completed
/// execution takes exactly one of its two branch-controlled Y stores.
fn validate_s11_exactly_one_publication_per_path(
    contract: &SceneLocalCfgContract,
    publication_ordinals: [usize; 2],
) -> Result<(), String> {
    if contract
        .edges
        .iter()
        .any(|edge| edge.kind == SceneLocalCfgEdgeKind::BoundedBackedge)
    {
        return Err("S11 publication diamond unexpectedly contains a bounded loop".into());
    }
    let publications = BTreeSet::from(publication_ordinals);
    let mut outgoing = BTreeMap::<usize, Vec<usize>>::new();
    for edge in &contract.edges {
        outgoing.entry(edge.from_node).or_default().push(edge.to_node);
    }

    fn count_paths(
        node: usize,
        previous_hits: usize,
        exit: usize,
        publications: &BTreeSet<usize>,
        outgoing: &BTreeMap<usize, Vec<usize>>,
        memo: &mut BTreeMap<(usize, usize), usize>,
        active: &mut BTreeSet<(usize, usize)>,
    ) -> Result<usize, String> {
        let hits = previous_hits + if publications.contains(&node) { 1 } else { 0 };
        if hits > 1 {
            return Err("an S11 normal path executes both mutually exclusive Y stores".into());
        }
        if node == exit {
            return if hits == 1 {
                Ok(1)
            } else {
                Err("an S11 normal path reaches completion without a Y publication".into())
            };
        }
        let key = (node, hits);
        if let Some(paths) = memo.get(&key) {
            return Ok(*paths);
        }
        if !active.insert(key) {
            return Err("S11 publication CFG contains a cycle".into());
        }
        let successors = outgoing
            .get(&node)
            .ok_or_else(|| "an S11 retiring CFG node has no successor".to_string())?;
        if successors.is_empty() {
            return Err("an S11 retiring CFG node has no successor".into());
        }
        let mut paths = 0usize;
        for successor in successors {
            paths = paths.saturating_add(count_paths(
                *successor,
                hits,
                exit,
                publications,
                outgoing,
                memo,
                active,
            )?);
        }
        active.remove(&key);
        memo.insert(key, paths);
        Ok(paths)
    }

    let paths = count_paths(
        contract.entry_node,
        0,
        contract.exit_node,
        &publications,
        &outgoing,
        &mut BTreeMap::new(),
        &mut BTreeSet::new(),
    )?;
    if paths == 0 {
        return Err("S11 LocalCFG has no normally completing publication path".into());
    }
    Ok(())
}

fn litmus_allows_overlap(
    name: &str,
    left: &ByteRange,
    right: &ByteRange,
    layout: &FragmentLayout,
    domains: &[ByteRange],
) -> bool {
    domains
        .iter()
        .any(|range| range.start <= left.start && left.end <= range.end)
        && domains
            .iter()
            .any(|range| range.start <= right.start && right.end <= range.end)
        && match name {
            "corr" => domains.first().is_some_and(|x| {
                x.start <= left.start
                    && left.end <= x.end
                    && x.start <= right.start
                    && right.end <= x.end
            }),
            "data-dependency-cycle" | "control-dependency-cycle" | "ppo13" => {
                left.start < layout.shared_rw_base + 12 && right.start < layout.shared_rw_base + 12
            }
            "ppo12" | "control-amo" => {
                left.start < layout.shared_rw_base + 20 && right.start < layout.shared_rw_base + 20
            }
            _ => false,
        }
}

fn certify_invariant(
    instruction: &RiscvInstruction,
    offset: u64,
    width: u8,
    values: &RegisterValues,
    image: &BTreeMap<u64, u8>,
    body_start: usize,
) -> Result<(), FragmentValidationError> {
    if width == 0 || width > 8 {
        return Err(invalid(
            "invariant operation has no scalar access-width semantics",
        ));
    }
    let semantics = instruction
        .instruction_metadata()
        .and_then(|metadata| metadata.concurrency_semantics())
        .ok_or_else(|| invalid("missing typed invariant operation semantics"))?;
    let value = |name: &str| {
        operand_number(instruction, name)
            .map(|register| values.0[register as usize])
            .unwrap_or(Value::Unknown)
    };
    let mask = if width == 8 {
        u64::MAX
    } else {
        (1u64 << (u32::from(width) * 8)) - 1
    };
    let known = image_value(image, offset, width);
    match semantics.class {
        MemoryConcurrencyClass::PlainStore => {
            if let Some(name) = semantics.data_operand.as_deref() {
                if let Some(register) = operand_number(instruction, name) {
                    if value(name) == (Value::Loaded { offset, width })
                        && values
                            .loaded_at(register)
                            .is_some_and(|site| site >= body_start)
                    {
                        return Ok(());
                    }
                }
                if let Value::Constant(input) = value(name) {
                    if known == Some(input & mask) {
                        return Ok(());
                    }
                }
            }
        }
        MemoryConcurrencyClass::AtomicRmw => {
            if let Some(name) = semantics.data_operand.as_deref() {
                if let Value::Constant(input) = value(name) {
                    let input = input & mask;
                    if let Some(old) = known {
                        let signed = |bits: u64| {
                            ((bits << (64 - u32::from(width) * 8)) as i64)
                                >> (64 - u32::from(width) * 8)
                        };
                        let new = match semantics.atomic_operation {
                            Some(AtomicOperationKind::Swap) => Some(input),
                            Some(AtomicOperationKind::Add) => Some(old.wrapping_add(input) & mask),
                            Some(AtomicOperationKind::Xor) => Some(old ^ input),
                            Some(AtomicOperationKind::And) => Some(old & input),
                            Some(AtomicOperationKind::Or) => Some(old | input),
                            Some(AtomicOperationKind::UnsignedMin) => Some(old.min(input)),
                            Some(AtomicOperationKind::UnsignedMax) => Some(old.max(input)),
                            Some(AtomicOperationKind::SignedMin) => {
                                Some(if signed(old) <= signed(input) {
                                    old
                                } else {
                                    input
                                })
                            }
                            Some(AtomicOperationKind::SignedMax) => {
                                Some(if signed(old) >= signed(input) {
                                    old
                                } else {
                                    input
                                })
                            }
                            _ => None,
                        };
                        if new == Some(old) {
                            return Ok(());
                        }
                    }
                }
            }
        }
        MemoryConcurrencyClass::CompareAndSwap => {
            let compare = semantics
                .compare_operand
                .as_deref()
                .map(value)
                .unwrap_or(Value::Unknown);
            let replacement = semantics
                .replacement_operand
                .as_deref()
                .map(value)
                .unwrap_or(Value::Unknown);
            if let (Value::Constant(compare), Value::Constant(replacement), Some(old)) =
                (compare, replacement, known)
            {
                if compare & mask == old && replacement & mask == old {
                    return Ok(());
                }
            }
        }
        _ => {}
    }
    Err(invalid(
        "an invariant tag is not justified by the actual opcode, INIT bytes and source provenance",
    ))
}

pub fn validate_fragment_program_manifest(
    record: &FragmentPlanRecord,
    harts: &[HartStream],
) -> Result<(), FragmentValidationError> {
    super::scene_ir::validate_fragment_scene_annotations().map_err(invalid)?;
    riscv_instruction_types::fragments::validate_fragment_plan_record(record, harts.len() as u32)
        .map_err(invalid)?;
    if harts.iter().map(hart_program_record).collect::<Vec<_>>() != record.hart_programs {
        return Err(invalid(
            "finalized testcase no longer matches the sealed instruction manifest",
        ));
    }
    let request: FragmentProgramRequest =
        serde_json::from_str(&record.generator_request).map_err(|e| invalid(e.to_string()))?;
    request.validate().map_err(invalid)?;
    if request.xlen != record.xlen
        || request.layout.control_base != record.control_base
        || record.control_word_stride != CONTROL_WORD_STRIDE
        || record.address_registers != vec![request.registers.address]
        || record.temp_registers != request.temp_registers.iter().collect::<Vec<_>>()
    {
        return Err(invalid(
            "persisted request, XLEN and control layout disagree",
        ));
    }
    let object = &record.objects[0];
    if object.virtual_address
        != request
            .execution_profile
            .system
            .as_ref()
            .map(|profile| profile.data_virtual_address)
        || object.physical_address
            != request
                .execution_profile
                .system
                .as_ref()
                .map(|profile| profile.data_physical_address)
    {
        return Err(invalid(
            "physical/virtual data object addresses differ from the bound system profile",
        ));
    }
    let mut expected: Vec<Vec<RiscvInstruction>> = vec![Vec::new(); 2];
    let mut expected_effects = Vec::new();
    let mut starts = [0usize; 2];
    for instance in &record.fragments {
        let spec: FragmentSpec =
            serde_json::from_str(&instance.descriptor_json).map_err(|e| invalid(e.to_string()))?;
        if spec.instance_id != instance.instance_id
            || spec.kind != instance.kind
            || spec.variant != instance.variant
            || spec.seed != instance.seed
            || spec.body_length != instance.body_length
            || spec.rounds != instance.rounds
            || spec.access_widths.is_empty()
        {
            return Err(invalid(
                "instance identity differs from its reconstructible descriptor",
            ));
        }
        // Historical sealed B0 loop instances predate the explicit loop
        // capability. Preserve deterministic replay only for an already
        // persisted pre-v53 bounded-loop instance; ordinary candidate
        // selection remains gated by the caller's capability bit. The loop
        // source is still rebuilt and checked against the fixed counter,
        // DATAFLOW, LocalCFG, and exit contracts below.
        let stored_scene_ir_version = instance
            .scene_ir_json
            .as_deref()
            .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
            .and_then(|scene| {
                scene
                    .get("scene_ir_schema_version")
                    .and_then(serde_json::Value::as_u64)
            })
            .unwrap_or(1);
        let mut legacy_loop_replay_request = request.clone();
        let instance_request = if instance.kind == FragmentKind::Reg
            && instance.variant == "bounded-loop"
            && !request.capabilities.fixed_bounded_loop
            && stored_scene_ir_version < 53
            && instance.scene_ir_json.is_some()
        {
            legacy_loop_replay_request.capabilities.fixed_bounded_loop = true;
            &legacy_loop_replay_request
        } else {
            &request
        };
        let shape = variant_shapes(instance.kind)
            .iter()
            .find(|shape| shape.name == instance.variant)
            .ok_or_else(|| invalid("unknown instance shape"))?;
        let shell: BTreeSet<_> = instance
            .ready_words
            .into_iter()
            .chain(instance.done_words)
            .collect();
        let control_words: Vec<_> = instance
            .control_words
            .iter()
            .copied()
            .filter(|word| !shell.contains(word))
            .collect();
        let expected_shared_rw_size = super::kinds::required_shared_bytes(shape, instance_request)
            .ok_or_else(|| invalid("instance shape has no shared-window requirement"))?
            .max(8);
        if control_words.len() != shape.control_words as usize
            || instance.shared_rw_base != request.layout.shared_rw_base
            || instance.shared_rw_size != expected_shared_rw_size
            || instance.private_bases.len() != 2
        {
            return Err(invalid(
                "instance resource allocation differs from its selected shape",
            ));
        }
        let mut private_bases = vec![
            request.layout.private_region(0).0,
            request.layout.private_region(1).0,
        ];
        if spec.layout_policy == super::spec::LayoutPolicy::Exchangeable {
            private_bases.swap(0, 1);
        }
        if private_bases != instance.private_bases
            || spec.access_widths != request.width_bytes_domain
        {
            return Err(invalid(
                "private ownership or access-width domain was altered",
            ));
        }
        let mut context = FragmentBuildContext {
            request: instance_request,
            spec: &spec,
            label_stem: format!(".Lfrag{}", instance.instance_id),
            registers: request.registers,
            private_bases: instance.private_bases.clone(),
            private_size: request.layout.private_size,
            shared_rw_base: instance.shared_rw_base,
            shared_rw_size: instance.shared_rw_size,
            control_words,
            ready_words: instance.ready_words,
            done_words: instance.done_words,
            control_base: record.control_base,
            rounds: spec.rounds,
            width_bytes: spec.access_widths[(spec.seed % spec.access_widths.len() as u64) as usize],
            stride_bytes: spec.stride_bytes,
            random_streams: std::cell::RefCell::new(Vec::new()),
        };
        let rebuilt = build_fragment(&mut context)?;
        validate_pair_fragment_with_spec(
            &rebuilt,
            instance_request,
            &instance_request.layout,
            &spec,
        )?;
        let expected_scene_ir =
            super::scene_ir::fragment_scene_annotation(instance.kind, &instance.variant)
                .ok_or_else(|| invalid("fragment shape has no Scene/Slot IR annotation"))
                .and_then(|annotation| {
                    let access_ordinals = rebuilt
                        .local_accesses
                        .iter()
                        .map(|accesses| {
                            accesses
                                .iter()
                                .filter(|access| !access.poll)
                                .map(|access| access.ordinal)
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>();
                    let instance_annotation =
                        super::scene_ir::scene_instance_annotation_with_dataflow_versions(
                            annotation,
                            instance_request,
                            &spec,
                            &rebuilt.code,
                            &rebuilt.seals,
                            &rebuilt.instruction_roles,
                            &access_ordinals,
                            &rebuilt.scene_spans,
                            &rebuilt.retries,
                            rebuilt.system.as_ref(),
                            &rebuilt.local_accesses,
                        )
                        .map_err(invalid)?;
                    serde_json::to_string(&instance_annotation)
                        .map_err(|error| invalid(error.to_string()))
                })?;
        let must_not_retire_is_declared = instance
            .instruction_roles
            .iter()
            .flatten()
            .any(|role| *role == FragmentInstructionRole::MustNotRetire);
        let scene_ir_matches = if must_not_retire_is_declared && instance.scene_ir_json.is_none() {
            false
        } else {
            instance.scene_ir_json.as_ref().is_none_or(|stored| {
            let (Ok(stored), Ok(mut expected)) = (
                serde_json::from_str::<serde_json::Value>(stored),
                serde_json::from_str::<serde_json::Value>(&expected_scene_ir),
            ) else {
                return false;
            };
            // Older schema-2 records persisted target ranges before random-slot
            // nodes carried explicit target references or FP/Vector target
            // families were materialized. Keep those records replayable while
            // requiring exact node bindings and target families in new records.
            if stored.get("materialized_nodes").is_none() {
                if let Some(expected) = expected.as_object_mut() {
                    expected.remove("materialized_nodes");
                    if let Some(support) = expected
                        .get_mut("slot_support")
                        .and_then(serde_json::Value::as_object_mut)
                        && let Some(families) = support
                            .get_mut("target_families")
                            .and_then(serde_json::Value::as_array_mut)
                    {
                        families.retain(|family| {
                            !matches!(
                                family.as_str(),
                                Some("FpArithmetic" | "VectorArithmetic" | "ConditionalBranch")
                            )
                        });
                    }
                    if let Some(targets) = expected
                        .get_mut("target_slots")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        targets.retain(|target| {
                            !matches!(
                                target.get("family").and_then(serde_json::Value::as_str),
                                Some("FpArithmetic" | "VectorArithmetic" | "ConditionalBranch")
                            )
                        });
                    }
                }
            }
            // Conditional-branch targets are Scene/Slot IR v3 additions.
            // Preserve v1/v2 replay against each stored schema's shape.
            let stored_scene_ir_version = stored
                .get("scene_ir_schema_version")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(1);
            if stored_scene_ir_version < 3 {
                if let Some(expected) = expected.as_object_mut() {
                    if stored_scene_ir_version == 1 {
                        expected.remove("scene_ir_schema_version");
                    } else {
                        expected["scene_ir_schema_version"] = serde_json::json!(2);
                    }
                    if let Some(families) = expected
                        .get_mut("slot_support")
                        .and_then(serde_json::Value::as_object_mut)
                        .and_then(|support| support.get_mut("target_families"))
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        families.retain(|family| family.as_str() != Some("ConditionalBranch"));
                    }
                    if let Some(targets) = expected
                        .get_mut("target_slots")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        targets.retain(|target| {
                            target.get("family").and_then(serde_json::Value::as_str)
                                != Some("ConditionalBranch")
                        });
                    }
                    if let Some(nodes) = expected
                        .get_mut("materialized_nodes")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        nodes.retain(|node| {
                            node.get("kind").and_then(serde_json::Value::as_str)
                                != Some("ConditionalBranchTargetSlot")
                        });
                    }
                }
            }
            // Scene/Slot IR v2 adds family-typed materialization nodes and an
            // explicit version field. Historical records without a version
            // (and explicit v1 records) used one generic random-slot node
            // carrying every exact target ID. Rebuild that old representation
            // for comparison rather than invalidating otherwise replayable
            // manifests. v2 and unknown future versions stay strict.
            let stored_scene_ir_is_v1 = match stored.get("scene_ir_schema_version") {
                None => true,
                Some(version) => version.as_u64() == Some(1),
            };
            if stored_scene_ir_is_v1 {
                if let Some(expected) = expected.as_object_mut() {
                    expected.remove("scene_ir_schema_version");
                }
                if stored.get("materialized_nodes").is_some() {
                    let target_ids = expected
                        .get("target_slots")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|target| {
                            target
                                .get("id")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned)
                        })
                        .collect::<Vec<_>>();
                    if let Some(nodes) = expected
                        .get_mut("materialized_nodes")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        nodes.retain(|node| {
                            !matches!(
                                node.get("kind").and_then(serde_json::Value::as_str),
                                Some(
                                    "IntegerAluTargetSlot"
                                        | "OrdinaryAmoTargetSlot"
                                        | "ScalarMemoryTargetSlot"
                                        | "FpArithmeticTargetSlot"
                                        | "VectorArithmeticTargetSlot"
                                )
                            )
                        });
                        if let Some(random_slot) = nodes.iter_mut().find(|node| {
                            node.get("kind").and_then(serde_json::Value::as_str)
                                == Some("RandomInstructionSlot")
                        }) {
                            random_slot["target_slot_ids"] = serde_json::json!(target_ids);
                            random_slot["slot_binding"] = if random_slot["target_slot_ids"]
                                .as_array()
                                .is_some_and(|ids| !ids.is_empty())
                            {
                                serde_json::json!("MaterializedTargets")
                            } else {
                                serde_json::json!("DescriptiveOnly")
                            };
                        }
                    }
                }
            }
            // Architectural operand evidence was added to concrete target
            // sites after schema-2 Scene/Slot manifests already existed. Keep
            // replaying those manifests while requiring exact site metadata
            // whenever a record contains it.
            let stored_has_site_operands = stored
                .get("target_slots")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|slots| {
                    slots.iter().any(|slot| {
                        slot.get("sites")
                            .and_then(serde_json::Value::as_array)
                            .is_some_and(|sites| !sites.is_empty())
                    })
                });
            // Scene/Slot IR v9 adds explicit source operands for catalog
            // results that read their tied destination. Remove only those
            // tagged implicit operands when reconstructing older manifests,
            // and remove their matching read entries from register_versions.
            // Capture this before older schema migrations can drop site data.
            if stored_scene_ir_version < 9 {
                let mut legacy_tied_reads = Vec::<(u64, u64, String, u64)>::new();
                if let Some(slots) = expected
                    .get_mut("target_slots")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for slot in slots {
                        let Some(hart_id) = slot.get("hart_id").and_then(serde_json::Value::as_u64)
                        else {
                            continue;
                        };
                        let Some(sites) = slot
                            .get_mut("sites")
                            .and_then(serde_json::Value::as_array_mut)
                        else {
                            continue;
                        };
                        for site in sites {
                            let Some(ordinal) =
                                site.get("ordinal").and_then(serde_json::Value::as_u64)
                            else {
                                continue;
                            };
                            let Some(sources) = site
                                .get_mut("source_registers")
                                .and_then(serde_json::Value::as_array_mut)
                            else {
                                continue;
                            };
                            sources.retain(|source| {
                                let is_tied_input = source
                                    .get("name")
                                    .and_then(serde_json::Value::as_str)
                                    .is_some_and(|name| name.ends_with("_tied_input"));
                                if is_tied_input {
                                    if let (Some(bank), Some(register_number)) = (
                                        source.get("bank").and_then(serde_json::Value::as_str),
                                        source
                                            .get("register_number")
                                            .and_then(serde_json::Value::as_u64),
                                    ) {
                                        legacy_tied_reads.push((
                                            hart_id,
                                            ordinal,
                                            bank.to_owned(),
                                            register_number,
                                        ));
                                    }
                                }
                                !is_tied_input
                            });
                        }
                    }
                }
                if let Some(register_versions) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                    .and_then(|manifest| manifest.get_mut("register_versions"))
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for (hart_id, ordinal, bank, register_number) in legacy_tied_reads {
                        if let Some(index) = register_versions.iter().position(|access| {
                            access.get("access").and_then(serde_json::Value::as_str) == Some("Read")
                                && access.get("bank").and_then(serde_json::Value::as_str)
                                    == Some(bank.as_str())
                                && access
                                    .get("register_number")
                                    .and_then(serde_json::Value::as_u64)
                                    == Some(register_number)
                                && access
                                    .get("site")
                                    .and_then(|site| site.get("hart_id"))
                                    .and_then(serde_json::Value::as_u64)
                                    == Some(hart_id)
                                && access
                                    .get("site")
                                    .and_then(|site| site.get("ordinal"))
                                    .and_then(serde_json::Value::as_u64)
                                    == Some(ordinal)
                        }) {
                            register_versions.remove(index);
                        }
                    }
                }
            }
            if !stored_has_site_operands
                && let Some(slots) = expected
                    .get_mut("target_slots")
                    .and_then(serde_json::Value::as_array_mut)
            {
                for slot in slots {
                    if let Some(slot) = slot.as_object_mut() {
                        slot.remove("sites");
                    }
                }
            }
            // Randomized source provenance was added after operand evidence.
            // Keep older site-bearing schema-2 manifests replayable, while
            // new records must match the emitter role for each exact site.
            let stored_has_site_roles = stored
                .get("target_slots")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|slots| {
                    slots.iter().any(|slot| {
                        slot.get("sites")
                            .and_then(serde_json::Value::as_array)
                            .is_some_and(|sites| {
                                sites
                                    .iter()
                                    .any(|site| site.get("instruction_role").is_some())
                            })
                    })
                });
            if !stored_has_site_roles
                && let Some(slots) = expected
                    .get_mut("target_slots")
                    .and_then(serde_json::Value::as_array_mut)
            {
                for slot in slots {
                    if let Some(sites) = slot
                        .as_object_mut()
                        .and_then(|slot| slot.get_mut("sites"))
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for site in sites {
                            if let Some(site) = site.as_object_mut() {
                                site.remove("instruction_role");
                            }
                        }
                    }
                }
            }
            // Executable slot plans were added after schema-2 Scene/Slot
            // annotations had already been persisted. Preserve replay for
            // those records, while requiring exact plan equality whenever a
            // manifest contains the new field (including an explicit empty
            // list).
            if stored.get("executable_slot_plans").is_none()
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("executable_slot_plans");
            }
            // Scene/Slot IR v7 records the bounded operation count for the
            // acquired peer-payload consumer. Older persisted plans contain
            // the same slot contract without that field; replay those records
            // against their original schema shape instead of rejecting them
            // solely because the current builder can now emit a longer chain.
            if stored_scene_ir_version < 7
                && let (Some(stored_plans), Some(expected_plans)) = (
                    stored
                        .get("executable_slot_plans")
                        .and_then(serde_json::Value::as_array),
                    expected
                        .get_mut("executable_slot_plans")
                        .and_then(serde_json::Value::as_array_mut),
                )
            {
                for expected_plan in expected_plans {
                    if expected_plan
                        .get("slot_kind")
                        .and_then(serde_json::Value::as_str)
                        != Some("PeerPayloadConsumer")
                    {
                        continue;
                    }
                    let stored_plan = stored_plans.iter().find(|plan| {
                        plan.get("slot_kind").and_then(serde_json::Value::as_str)
                            == Some("PeerPayloadConsumer")
                    });
                    let stored_contract_has_budget = stored_plan
                        .and_then(|plan| plan.get("contract"))
                        .and_then(serde_json::Value::as_object)
                        .is_some_and(|contract| contract.contains_key("operation_budget"));
                    if !stored_contract_has_budget
                        && let Some(contract) = expected_plan
                            .get_mut("contract")
                            .and_then(serde_json::Value::as_object_mut)
                    {
                        contract.remove("operation_budget");
                    }
                }
                if let Some(expected) = expected.as_object_mut() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                }
            }
            // Emitter-bound logical protocol stages were added without
            // changing the manifest schema. Older fixed-shape records remain
            // replayable; new records are checked byte-for-byte when the
            // stage field is present.
            if stored.get("logical_stages").is_none()
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("logical_stages");
            }
            // Per-instruction dataflow-role annotations were added after
            // schema-2 Scene/Slot manifests had already been persisted. Keep
            // those manifests replayable when the field is absent, while
            // requiring exact deterministic reconstruction whenever the
            // field is present (including an explicitly empty array).
            if stored.get("dataflow_sites").is_none()
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("dataflow_sites");
            }
            // Request-scoped exact-target slot contracts were added in
            // Scene/Slot IR schema 4. Older records remain replayable using
            // the schema they persisted; schema-4 records must carry and
            // exactly match the reconstructed manifest.
            if stored_scene_ir_version < 4
                && stored.get("slot_contract_manifest").is_none()
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("slot_contract_manifest");
                if stored_scene_ir_version == 1 {
                    expected.remove("scene_ir_schema_version");
                } else {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                }
            }
            // Schema-5 adds emitter-captured GPR before/after versions for the
            // common integer-dataflow slot. Schema-4 manifests remain
            // replayable when they predate that optional slot evidence.
            if stored_scene_ir_version == 4
                && stored
                    .get("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object)
                    .is_some_and(|manifest| !manifest.contains_key("integer_dataflow_versions"))
                && let Some(expected) = expected.as_object_mut()
            {
                expected["scene_ir_schema_version"] = serde_json::json!(4);
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    manifest.remove("integer_dataflow_versions");
                    manifest["manifest_schema_version"] = serde_json::json!(1);
                }
            }
            // Scene/Slot schema 8 adds typed input/output/effect protection
            // policies to every scene node and exact emitted boundaries for
            // the ordinary integer slot. Older persisted records remain
            // replayable against their original schema shape; schema-8
            // records must contain and match all of this evidence.
            if stored_scene_ir_version < 8
                && let Some(expected) = expected.as_object_mut()
            {
                if stored_scene_ir_version == 1 {
                    expected.remove("scene_ir_schema_version");
                } else {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                }
                if let Some(nodes) = expected
                    .get_mut("materialized_nodes")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for node in nodes {
                        if let Some(node) = node.as_object_mut() {
                            node.remove("slot_policy");
                            node.remove("protected_contracts");
                        }
                    }
                }
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    let has_versions = manifest
                        .get("integer_dataflow_versions")
                        .is_some_and(|versions| !versions.is_null());
                    manifest["manifest_schema_version"] =
                        serde_json::json!(if has_versions { 2 } else { 1 });
                    if let Some(versions) = manifest
                        .get_mut("integer_dataflow_versions")
                        .and_then(serde_json::Value::as_object_mut)
                    {
                        versions.remove("emissions");
                    }
                }
            }
            // Scene/Slot IR v9 adds request-bound catalog identity and exact
            // byte effects to materialized target sites. Older persisted
            // records remain replayable against their original site shape;
            // v9 records are compared with the complete reconstructed data.
            if stored_scene_ir_version < 9
                && let Some(expected) = expected.as_object_mut()
            {
                if stored_scene_ir_version == 1 {
                    expected.remove("scene_ir_schema_version");
                } else {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                }
                if let Some(slots) = expected
                    .get_mut("target_slots")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for site in slots
                        .iter_mut()
                        .filter_map(|slot| {
                            slot.get_mut("sites")
                                .and_then(serde_json::Value::as_array_mut)
                        })
                        .flatten()
                    {
                        if let Some(site) = site.as_object_mut() {
                            site.remove("catalog_identity");
                            site.remove("memory_accesses");
                        }
                    }
                }
                // Version 9 makes each write version unique when one
                // instruction emits multiple architectural writes by adding
                // the access's local order to its ID. Older manifests used
                // the shared per-instruction ID, so compare their original
                // representation when replaying pre-v9 records.
                if let Some(object_versions) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                    .and_then(|manifest| manifest.get_mut("object_versions"))
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for access in object_versions {
                        // Control effects were historically serialized as
                        // FragmentData. Reconstruct that legacy spelling for
                        // stored schemas before v9, where object identity was
                        // not split between payload and protocol controls.
                        if access.get("object").and_then(serde_json::Value::as_str)
                            == Some("ControlObject")
                        {
                            access["object"] = serde_json::json!("FragmentData");
                            if let Some(version_id) = access
                                .get("version_id")
                                .and_then(serde_json::Value::as_str)
                                .and_then(|version_id| version_id.strip_prefix("control-object:"))
                            {
                                access["version_id"] = serde_json::Value::String(format!(
                                    "fragment-data:{version_id}"
                                ));
                            }
                        }
                        let version_id = access
                            .get("version_id")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned);
                        let Some(version_id) = version_id else {
                            continue;
                        };
                        let Some((legacy_id, local_order)) = version_id.rsplit_once(":a") else {
                            continue;
                        };
                        if !legacy_id.starts_with("fragment-data:")
                            || local_order.parse::<u32>().is_err()
                        {
                            continue;
                        }
                        if let Some(version_id) = access.get_mut("version_id") {
                            *version_id = serde_json::Value::String(legacy_id.to_string());
                        }
                    }
                }
            }
            // Scene/Slot IR v10 adds executable plans for private-memory
            // operations and ordered protocols. Older persisted manifests
            // cannot contain these plans, so compare them using their stored
            // plan set while retaining every plan that existed in that schema.
            if stored_scene_ir_version < 10
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(plans) = expected
                    .get_mut("executable_slot_plans")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    plans.retain(|plan| {
                        !matches!(
                            plan.get("slot_kind").and_then(serde_json::Value::as_str),
                            Some("PrivateMemory" | "OrderedProtocol" | "WarmHandoffProducer")
                        )
                    });
                }
            }
            // Scene/Slot IR v11 adds a separate typed plan for warm-handoff's
            // pre-join producer chains. A v10 record can contain the protocol
            // and private-memory plans above, but cannot contain this producer
            // evidence yet.
            if stored_scene_ir_version < 11
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(plans) = expected
                    .get_mut("executable_slot_plans")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    plans.retain(|plan| {
                        plan.get("slot_kind").and_then(serde_json::Value::as_str)
                            != Some("WarmHandoffProducer")
                    });
                }
            }
            // Scene/Slot IR v12 adds per-byte static source candidates to
            // memory read versions. v11 and older manifests cannot contain
            // these fields or the corresponding nested manifest version.
            if stored_scene_ir_version < 12
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    if let Some(object_versions) = manifest
                        .get_mut("object_versions")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for access in object_versions {
                            if let Some(access) = access.as_object_mut() {
                                access.remove("read_sources");
                            }
                        }
                    }
                    let has_integer_versions = manifest
                        .get("integer_dataflow_versions")
                        .is_some_and(|versions| !versions.is_null());
                    manifest["manifest_schema_version"] =
                        serde_json::json!(if !has_integer_versions {
                            1
                        } else if stored_scene_ir_version < 9 {
                            2
                        } else {
                            3
                        });
                }
            }
            if stored_scene_ir_version < 12
                && let Some(expected) = expected.as_object_mut()
            {
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v13 records bounded dynamic-address metadata next
            // to exact byte effects. A v12 record has no dynamic-address
            // fields and retains manifest schema 4.
            if stored_scene_ir_version == 12
                && let Some(expected) = expected.as_object_mut()
            {
                expected["scene_ir_schema_version"] = serde_json::json!(12);
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    manifest["manifest_schema_version"] = serde_json::json!(4);
                }
            }
            // Scene/Slot IR v14 binds the post-core integer dataflow slot to
            // its exact per-hart emitter ranges. Older records did not carry
            // that executable node, so retain their original graph shape
            // while requiring range evidence for v14 and newer manifests.
            if stored_scene_ir_version < 14
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(nodes) = expected
                    .get_mut("materialized_nodes")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    nodes.retain(|node| {
                        node.get("kind").and_then(serde_json::Value::as_str)
                            != Some("IntegerDataflowSlot")
                    });
                    for node in nodes {
                        if node.get("kind").and_then(serde_json::Value::as_str)
                            == Some("FixedInstructions")
                            && let Some(exports) = node
                                .get_mut("exports")
                                .and_then(serde_json::Value::as_array_mut)
                        {
                            exports.retain(|export| {
                                export.as_str() != Some("initialized-ordinary-gpr")
                            });
                        }
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v22 adds exact emitter-owned logical span IDs,
            // source ordinal ranges, and per-role counts. Earlier records
            // did not persist this evidence; preserve their original shape
            // while requiring v22 records to match the independently
            // reconstructed span table.
            if stored_scene_ir_version < 22
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("emitter_spans");
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v38 adds reusable finite per-hart LocalCFG
            // contracts for B0 diamond/loop shapes and the V31 call capsule.
            // Earlier sealed records retain their original shape and are
            // replayed without requiring this newly reconstructed evidence.
            if stored_scene_ir_version < 38
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("local_control_flow_contracts");
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v48 persists S11's fixed publication diamond as a
            // LocalCFG with an exact-one-publication path obligation. Earlier
            // S11 records were independently checked during replay but did
            // not serialize this reusable contract, so retain their original
            // evidence shape during deterministic comparison.
            if stored_scene_ir_version < 48
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(contracts) = expected
                    .get_mut("local_control_flow_contracts")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    contracts.retain(|contract| {
                        !contract
                            .get("contract_id")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|contract_id| {
                                contract_id.starts_with(
                                    "s11.control-dependency-publication.",
                                )
                            })
                    });
                    if contracts.is_empty() {
                        expected.remove("local_control_flow_contracts");
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v49 persists each sealed MUST_NOT_RETIRE capsule
            // as a two-source-node LocalCFG whose statically-taken guard
            // reaches a virtual exit. Earlier records retain the established
            // emitter/role validation without this additive Scene evidence.
            if stored_scene_ir_version < 49
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(contracts) = expected
                    .get_mut("local_control_flow_contracts")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    contracts.retain(|contract| {
                        !contract
                            .get("contract_id")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|contract_id| {
                                contract_id.starts_with("must-not-retire.")
                            })
                    });
                    if contracts.is_empty() {
                        expected.remove("local_control_flow_contracts");
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v40 adds per-iteration B2 shared-table-read
            // spans. Older persisted B2 scenes remain exact replays without
            // requiring the new reducer-only evidence.
            if stored_scene_ir_version < 40
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(spans) = expected
                    .get_mut("emitter_spans")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    spans.retain(|span| {
                        !span
                            .get("slot_id")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|slot_id| {
                                slot_id.starts_with(SHARED_TABLE_READ_ITERATION_SPAN_PREFIX)
                            })
                    });
                    if spans.is_empty() {
                        expected.remove("emitter_spans");
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot IR v45 binds every materialized randomized handbook
            // span to both its detailed sealed policy and its Scene import /
            // export / effect / normal-exit permission. The v45 permission
            // taxonomy also distinguishes CSR and local-control effects.
            // Earlier records retain their exact historical permission table.
            if stored_scene_ir_version < 45
                && let (Some(expected_nodes), Some(stored_nodes)) = (
                    expected
                        .get_mut("materialized_nodes")
                        .and_then(serde_json::Value::as_array_mut),
                    stored
                        .get("materialized_nodes")
                        .and_then(serde_json::Value::as_array),
                )
            {
                for expected_node in expected_nodes {
                    let node_id = expected_node
                        .get("id")
                        .and_then(serde_json::Value::as_str);
                    let Some(stored_node) = stored_nodes.iter().find(|node| {
                        node.get("id").and_then(serde_json::Value::as_str) == node_id
                    }) else {
                        continue;
                    };
                    let old_permissions = stored_node
                        .get("slot_policy")
                        .and_then(serde_json::Value::as_object)
                        .and_then(|policy| policy.get("scenario_permissions"))
                        .cloned();
                    if let Some(policy) = expected_node
                        .get_mut("slot_policy")
                        .and_then(serde_json::Value::as_object_mut)
                    {
                        if let Some(old_permissions) = old_permissions {
                            policy.insert("scenario_permissions".into(), old_permissions);
                        } else {
                            policy.remove("scenario_permissions");
                        }
                    }
                }
            }
            // Scene/Slot v47 adds B2's INIT Producer permission. Retain the
            // v46 B2 permission table during deterministic replay so older
            // sealed records keep their original node-policy representation.
            if stored_scene_ir_version < 47
                && instance.kind == FragmentKind::SharedRead
                && instance.variant == "shared-table-read"
                && let Some(expected_nodes) = expected
                    .get_mut("materialized_nodes")
                    .and_then(serde_json::Value::as_array_mut)
            {
                for node in expected_nodes {
                    let Some(permissions) = node
                        .get_mut("slot_policy")
                        .and_then(serde_json::Value::as_object_mut)
                        .and_then(|policy| policy.get_mut("scenario_permissions"))
                        .and_then(serde_json::Value::as_array_mut)
                    else {
                        continue;
                    };
                    permissions.retain(|permission| {
                        permission.get("kind").and_then(serde_json::Value::as_str)
                            != Some("Producer")
                    });
                }
            }
            if stored_scene_ir_version < 47
                && let Some(expected) = expected.as_object_mut()
            {
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            if stored_scene_ir_version < 45
                && let Some(expected_manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
            {
                expected_manifest.remove("scenario_slot_emissions");
                if let Some(stored_manifest_version) = stored
                    .get("slot_contract_manifest")
                    .and_then(|manifest| manifest.get("manifest_schema_version"))
                    .cloned()
                {
                    expected_manifest.insert(
                        "manifest_schema_version".into(),
                        stored_manifest_version,
                    );
                }
            }
            // Scene/Slot v46 adds bindings for the randomized S18/S19
            // producer spans whose source ordinals intentionally remain
            // RequiredStep. A v45 replay predates those rows and exact
            // per-role ordinal vectors, so compare its original manifest
            // shape while retaining the new rows for current records.
            if stored_scene_ir_version < 46
                && let Some(expected_manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
            {
                if let Some(bindings) = expected_manifest
                    .get_mut("scenario_slot_emissions")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    bindings.retain(|binding| {
                        !matches!(
                            binding
                                .get("emitter_slot_id")
                                .and_then(serde_json::Value::as_str),
                            Some(S18_OLD_PAGE_PAYLOAD_SPAN_ID
                                | S18_NEW_PAGE_PAYLOAD_SPAN_ID
                                | S19_FAULT_VALUE_PRODUCER_SPAN_ID)
                        )
                    });
                    for binding in bindings {
                        if let Some(binding) = binding.as_object_mut() {
                            binding.remove("required_step_site_ordinals");
                        }
                    }
                }
                if let Some(stored_manifest_version) = stored
                    .get("slot_contract_manifest")
                    .and_then(|manifest| manifest.get("manifest_schema_version"))
                    .cloned()
                {
                    expected_manifest.insert(
                        "manifest_schema_version".into(),
                        stored_manifest_version,
                    );
                }
            }
            // Scene/Slot v47 adds B2's four RequiredStep table-initializer
            // producer bindings. Schema v46 has the S18/S19 role vectors but
            // predates these B2 owner spans and the Producer permission.
            if stored_scene_ir_version < 47
                && let Some(expected_manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
            {
                if let Some(bindings) = expected_manifest
                    .get_mut("scenario_slot_emissions")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    bindings.retain(|binding| {
                        !binding
                            .get("emitter_slot_id")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|slot_id| {
                                slot_id.starts_with(B2_TABLE_INIT_PRODUCER_SPAN_PREFIX)
                            })
                    });
                }
                if let Some(stored_manifest_version) = stored
                    .get("slot_contract_manifest")
                    .and_then(|manifest| manifest.get("manifest_schema_version"))
                    .cloned()
                {
                    expected_manifest.insert(
                        "manifest_schema_version".into(),
                        stored_manifest_version,
                    );
                }
            }
            // Scene/Slot IR v50 persists the complete GPR write set of the
            // terminal integer-dataflow slot. Older records already carry
            // per-site versions and the exact fixed-successor consumer, but
            // predate this explicit frame-condition summary.
            if stored_scene_ir_version < 50
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    if let Some(emissions) = manifest
                        .get_mut("integer_dataflow_versions")
                        .and_then(serde_json::Value::as_object_mut)
                        .and_then(|versions| versions.get_mut("emissions"))
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for emission in emissions {
                            if let Some(emission) = emission.as_object_mut() {
                                emission.remove("slot_written_registers");
                            }
                        }
                    }
                    if let Some(stored_manifest_version) = stored
                        .get("slot_contract_manifest")
                        .and_then(|manifest| manifest.get("manifest_schema_version"))
                        .cloned()
                    {
                        manifest.insert(
                            "manifest_schema_version".into(),
                            stored_manifest_version,
                        );
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot v52 adds a concrete typed-binding row to every
            // randomized scenario-slot emission. Older sealed records still
            // contain the same descriptive contract and site range, but do
            // not claim that register versions and byte-object effects were
            // persisted in that row. Rebuild the historical shape exactly;
            // current records remain strict and must match every typed fact.
            if stored_scene_ir_version < 52
                && let Some(expected) = expected.as_object_mut()
            {
                if let Some(manifest) = expected
                    .get_mut("slot_contract_manifest")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    if let Some(emissions) = manifest
                        .get_mut("scenario_slot_emissions")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for emission in emissions {
                            if let Some(emission) = emission.as_object_mut() {
                                emission.remove("typed_binding");
                            }
                        }
                    }
                    if let Some(stored_manifest_version) = stored
                        .get("slot_contract_manifest")
                        .and_then(|manifest| manifest.get("manifest_schema_version"))
                        .cloned()
                    {
                        manifest.insert(
                            "manifest_schema_version".into(),
                            stored_manifest_version,
                        );
                    }
                }
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            // Scene/Slot v53 adds explicit evidence for the independently
            // gated B0 fixed-bounded-loop capsule. Historical loop manifests
            // remain comparable in their original shape; v53 records must
            // match the reconstructed counter, DATAFLOW range, source
            // backedge, dynamic budget, and final-ELF binding requirement.
            if stored_scene_ir_version < 53
                && let Some(expected) = expected.as_object_mut()
            {
                expected.remove("bounded_loop_capsule");
                if stored.get("scene_ir_schema_version").is_some() {
                    expected["scene_ir_schema_version"] =
                        serde_json::json!(stored_scene_ir_version);
                } else {
                    expected.remove("scene_ir_schema_version");
                }
            }
            stored == expected
            })
        };
        if !scene_ir_matches {
            return Err(invalid(
                "persisted Scene/Slot target ordinals or node bindings differ from deterministic builder replay",
            ));
        }
        let expected_interleaving = if rebuilt.has_internal_join() {
            riscv_instruction_types::FragmentInterleaving::ProtocolOrdered
        } else {
            super::spec::interleaving_for_kind(rebuilt.kind)
        };
        let expected_shared_access = if rebuilt.has_internal_join() {
            riscv_instruction_types::FragmentSharedAccess::ClosedProtocol
        } else {
            match rebuilt.kind {
                FragmentKind::Reg | FragmentKind::PrivateMem => {
                    riscv_instruction_types::FragmentSharedAccess::None
                }
                FragmentKind::SharedRead => {
                    riscv_instruction_types::FragmentSharedAccess::StableRead
                }
                FragmentKind::StableUpdate => {
                    riscv_instruction_types::FragmentSharedAccess::InvariantUpdate
                }
                FragmentKind::OrderedShared => {
                    riscv_instruction_types::FragmentSharedAccess::ClosedProtocol
                }
            }
        };
        if instance.internal_join != rebuilt.has_internal_join()
            || instance.interleaving != expected_interleaving
            || instance.shared_access != expected_shared_access
            || instance.ready_words != rebuilt.ready_words
            || instance.done_words != rebuilt.done_words
            || instance.control_words != rebuilt.control_words
        {
            return Err(invalid(
                "persisted interleaving, shell or one-shot control contract was altered",
            ));
        }
        if rebuilt
            .code
            .iter()
            .map(|code| code.iter().map(ToString::to_string).collect::<Vec<_>>())
            .collect::<Vec<_>>()
            != instance.instruction_manifest
            || rebuilt.seals != instance.seals
            || rebuilt.instruction_roles != instance.instruction_roles
            || rebuilt.polls != instance.polls
            || rebuilt.retries != instance.retries
            || rebuilt.system != instance.system
            || instance
                .random_streams
                .as_ref()
                .is_some_and(|streams| Some(streams) != rebuilt.random_streams.as_ref())
            || rebuilt.traceable_counts != instance.traceable_instructions
        {
            return Err(invalid(
                "a protected skeleton, input initializer or poll was altered",
            ));
        }
        let actual: Vec<_> = rebuilt
            .local_accesses
            .iter()
            .enumerate()
            .flat_map(|(hart, accesses)| {
                accesses
                    .iter()
                    .filter(|access| access.dynamic.is_none())
                    .map(move |access| {
                        (
                            hart as u32,
                            access.local_order,
                            access.ordinal,
                            access.offset,
                            access.width_bytes,
                            access.write,
                            access.poll,
                            access.invariant,
                        )
                    })
            })
            .collect();
        let actual_dynamic: Vec<_> = rebuilt
            .local_accesses
            .iter()
            .enumerate()
            .flat_map(|(hart, accesses)| {
                accesses.iter().filter_map(move |access| {
                    access.dynamic.map(|dynamic| {
                        (
                            riscv_instruction_types::FRAGMENT_DYNAMIC_ACCESS_RECORD_VERSION,
                            hart as u32,
                            access.local_order,
                            access.ordinal,
                            super::DATA_SYMBOL.to_string(),
                            (
                                dynamic.base_register,
                                dynamic.displacement,
                                access.width_bytes,
                                access.write,
                                access.poll,
                                access.invariant,
                            ),
                            (
                                dynamic.domain.minimum_offset,
                                dynamic.domain.maximum_offset,
                                dynamic.domain.step_bytes,
                            ),
                            (dynamic.envelope.start, dynamic.envelope.end),
                        )
                    })
                })
            })
            .collect();
        let declared: Vec<_> = instance
            .accesses
            .iter()
            .map(|access| {
                (
                    access.hart_id,
                    access.local_order,
                    access.traceable_ordinal,
                    access.byte_offset,
                    access.width_bytes,
                    access.write,
                    access.poll,
                    access.invariant,
                )
            })
            .collect();
        let declared_dynamic: Vec<_> = instance
            .dynamic_accesses
            .iter()
            .map(|access| {
                (
                    access.record_version,
                    access.hart_id,
                    access.local_order,
                    access.traceable_ordinal,
                    access.object_id.clone(),
                    (
                        access.base_register,
                        access.displacement,
                        access.width_bytes,
                        access.write,
                        access.poll,
                        access.invariant,
                    ),
                    (
                        access.address_minimum_offset,
                        access.address_maximum_offset,
                        access.address_step_bytes,
                    ),
                    (access.ownership_start, access.ownership_end),
                )
            })
            .collect();
        if actual != declared || actual_dynamic != declared_dynamic {
            return Err(invalid(
                "persisted static/dynamic memory access records differ from the canonical typed stream",
            ));
        }
        for hart in 0..2 {
            let reads: Vec<_> = rebuilt.effects.memory_reads[hart]
                .iter()
                .map(|range| (super::DATA_SYMBOL.to_string(), range.start, range.end))
                .collect();
            let writes: Vec<_> = rebuilt.effects.memory_writes[hart]
                .iter()
                .map(|range| (super::DATA_SYMBOL.to_string(), range.start, range.end))
                .collect();
            if reads != instance.memory_reads[hart]
                || writes != instance.memory_writes[hart]
                || rebuilt.effects.normal_register_writes[hart]
                    .iter()
                    .collect::<Vec<_>>()
                    != instance.writable_registers[hart]
                || rebuilt.effects.address_register_writes[hart]
                    .iter()
                    .collect::<Vec<_>>()
                    != instance.address_registers[hart]
                || rebuilt.effects.temp_clobbers[hart]
                    .iter()
                    .collect::<Vec<_>>()
                    != instance.temp_registers[hart]
            {
                return Err(invalid(
                    "declared resource effects differ from emitted accesses",
                ));
            }
        }
        for hart in 0..2 {
            expected[hart].extend(rebuilt.code[hart].iter().cloned());
            expected_effects.extend(rebuilt.local_effects[hart].iter().map(|effect| {
                riscv_instruction_types::MultihartComparisonEffectRecord {
                    location: riscv_instruction_types::MultihartComparisonEffectLocation {
                        hart_id: hart as u32,
                        sequence_slot: 0,
                        phase: riscv_instruction_types::MultihartSequenceEffectPhase::Pre,
                        traceable_ordinal: starts[hart] + effect.ordinal,
                    },
                    destination_register: effect.destination,
                    effect: effect.effect.clone(),
                }
            }));
            starts[hart] += rebuilt.traceable_counts[hart];
        }
    }
    append_data_section(&record.initial_data, &mut expected[0]);
    super::composer::append_system_code_artifacts(&record.fragments, &mut expected[0]);
    for hart in 0..2 {
        if expected[hart] != harts[hart].pre_instructions {
            return Err(invalid(
                "instruction manifest contains unsealed executable padding or altered data",
            ));
        }
        let target = format!("addi x{}, x0, 1", request.registers.result);
        let mut cleanup =
            super::emitter::HartEmitter::new(hart as u32, request.xlen, request.registers);
        cleanup.set_permanent_temporaries(&request.temp_registers);
        for register in request
            .registers
            .ordinary()
            .into_iter()
            .chain(std::iter::once(request.registers.address))
            .chain(request.temp_registers.iter())
        {
            cleanup
                .li(register, 0, None)
                .map_err(|e| invalid(e.to_string()))?;
        }
        if harts[hart].instruction.to_string() != target
            || cleanup.instructions() != harts[hart].post_instructions
        {
            return Err(invalid(
                "completion witness or deterministic cleanup was changed",
            ));
        }
        expected_effects.push(riscv_instruction_types::MultihartComparisonEffectRecord {
            location: riscv_instruction_types::MultihartComparisonEffectLocation {
                hart_id: hart as u32,
                sequence_slot: 0,
                phase: riscv_instruction_types::MultihartSequenceEffectPhase::Target,
                traceable_ordinal: 0,
            },
            destination_register: Some(request.registers.result),
            effect: MultihartComparisonEffect::ComparableRegister,
        });
        let (_, local, _, _) = cleanup.into_fragment_parts();
        expected_effects.extend(local.into_iter().map(|effect| {
            riscv_instruction_types::MultihartComparisonEffectRecord {
                location: riscv_instruction_types::MultihartComparisonEffectLocation {
                    hart_id: hart as u32,
                    sequence_slot: 0,
                    phase: riscv_instruction_types::MultihartSequenceEffectPhase::Post,
                    traceable_ordinal: effect.ordinal,
                },
                destination_register: effect.destination,
                effect: effect.effect,
            }
        }));
    }
    if expected_effects != record.comparison_effects {
        return Err(invalid(
            "ordinary writes were relabeled or comparison effects were altered",
        ));
    }
    Ok(())
}

pub fn validate_composed_program(
    program: &super::composer::ComposedFragmentProgram,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    if program.data != program.record.initial_data
        || program.data.len() as u64 != request.layout.total_size
        || program.harts.len() != 2
        || program.traceable_counts.len() != 2
    {
        return Err(invalid("composed image and declared layout differ"));
    }
    validate_fragment_program_manifest(&program.record, &program.harts)?;
    for hart in 0..2 {
        let stream = &program.harts[hart];
        let counts = [
            stream
                .pre_instructions
                .iter()
                .filter(|i| super::is_traceable(i))
                .count(),
            1,
            stream
                .post_instructions
                .iter()
                .filter(|i| super::is_traceable(i))
                .count(),
        ];
        if counts.iter().sum::<usize>() != program.traceable_counts[hart] {
            return Err(invalid(
                "per-hart logical count drifted from the static stream",
            ));
        }
        for effect in program
            .comparison_effects
            .iter()
            .filter(|effect| effect.location.hart_id as usize == hart)
        {
            let index = match effect.location.phase {
                riscv_instruction_types::MultihartSequenceEffectPhase::Pre => 0,
                riscv_instruction_types::MultihartSequenceEffectPhase::Target => 1,
                riscv_instruction_types::MultihartSequenceEffectPhase::Post => 2,
            };
            if effect.location.traceable_ordinal >= counts[index] {
                return Err(invalid("comparison effect has no architectural site"));
            }
        }
    }
    Ok(())
}
