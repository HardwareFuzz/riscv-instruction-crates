//! Explicitly bound alias, executable-slot and Sv39 system fragments.
//!
//! The existing runner establishes the public privilege, root and handler.
//! Every mutation and restoration is an ordinary typed instruction. Exact
//! skeleton replay supplements the ordinary physical-effects validation.

use riscv_instruction_types::{
    AsmDecodeWithContext, FRAGMENT_CODE_SLOT_MAX_BYTES, FRAGMENT_CODE_SLOT_MIN_BYTES,
    FragmentCodeCallRecord, FragmentCodeVersionMode, FragmentCodeVersionRecord,
    FragmentEnvironmentRestoreRecord, FragmentExpectedTrapRecord, FragmentSystemAccessRecord,
    FragmentInstructionRole, FragmentSystemRecord, IsaDecodeContext, RegisterBank, RuntimeMemoryAccess,
    RuntimeOperandAccess, RuntimeOperandUsage, XLen,
};

use crate::RiscvInstruction;
use crate::fragments::emitter::{
    FragmentRegisters, HartEmitter, S04_STATIC_ALIAS_CONSUMER_SPAN_PREFIX,
};
use crate::fragments::profile::{
    FragmentCodeSlotProfile, FragmentPrivilege, FragmentSystemProfile,
};
use crate::fragments::spec::{
    FragmentCapabilities, FragmentProgramRequest, FragmentRandomization, FragmentSpec,
    IntegerAluShape, LayoutPolicy, integer_alu_shape,
};
use crate::fragments::symbolic::{RegisterKnowledge, RegisterValues, Value};
use crate::fragments::{ByteSet, FragmentValidationError, PairFragment};
use crate::march_util::InstructionMetadataLookup;

use super::super::rng::SplitMix64;
use super::reg::{
    AluOperationCycle, AluSlotContract, emit_operation, emit_operation_in_slot_with_role,
    has_positive_weight_operation_for_slot,
};
use super::{FragmentBuildContext, VariantShape, emit_error, emitter_for, finish_fragment};

const RNG_SLOT_SYSTEM_ALU_PRELUDE: u64 = 0x5359_5354_5052_454c;
const RNG_SLOT_SYSTEM_ALU_POSTLOAD: u64 = 0x5359_5354_504f_5354;
const RNG_SLOT_SYSTEM_ALU_RECOVERY: u64 = 0x5359_5354_5245_434f;
const RNG_SLOT_SYSTEM_CODE_INPUT_FALLBACK: u64 = 0x5359_5354_434f_4445;
const RNG_SLOT_SYSTEM_S18_PAGE_PAYLOAD: u64 = 0x5359_5354_5032_3050;
const RNG_SLOT_SYSTEM_S19_FAULT_VALUE: u64 = 0x5359_5354_4633_3356;
pub(crate) const S18_OLD_PAGE_PAYLOAD_SPAN_ID: &str = "scene.s18-leaf-pte.old-page-payload";
pub(crate) const S18_NEW_PAGE_PAYLOAD_SPAN_ID: &str = "scene.s18-leaf-pte.new-page-payload";
const S18_PAGE_PAYLOAD_OPERATIONS: &[&str] = &["add", "addi", "andi", "ori", "xori", "slli"];
const SYSTEM_TEST_ALU_PRELUDE_SPAN_ID: &str = "scene.system-test.alu-prelude";
const S18_OLD_PAGE_POSTLOAD_SPAN_ID: &str = "scene.system-test.s18.old-page-postload-consumer";
const S18_NEW_PAGE_POSTLOAD_SPAN_ID: &str = "scene.system-test.s18.new-page-postload-consumer";
const S18_RESTORED_PAGE_POSTLOAD_SPAN_ID: &str =
    "scene.system-test.s18.restored-page-postload-consumer";
pub(crate) const S19_RESTORED_PAGE_POSTLOAD_SPAN_ID: &str =
    "scene.system-test.s19.restored-page-postload-consumer";
pub(crate) const EXPECTED_PAGE_FAULT_RECOVERY_SPAN_ID: &str =
    "scene.expected-page-fault.post-recovery-consumer";
pub(crate) const S19_FAULT_VALUE_PRODUCER_SPAN_ID: &str =
    "scene.expected-page-fault.fault-value-producer";
pub(crate) const S19_FAULT_VALUE_OPERATIONS: &[&str] = &["addi", "ori", "xori"];
pub(crate) const STATIC_VA_ALIAS_ITERATION_SPAN_PREFIX: &str =
    "scene.static-va-alias.iteration";
pub(super) fn valid_code_slot_size(size_bytes: u32) -> bool {
    (FRAGMENT_CODE_SLOT_MIN_BYTES..=FRAGMENT_CODE_SLOT_MAX_BYTES).contains(&size_bytes)
        && size_bytes % 4 == 0
}

pub(super) const VARIANTS: &[VariantShape] = &[
    VariantShape {
        name: "static-va-alias",
        requires: FragmentCapabilities {
            translation: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 8,
        control_words: 0,
        internal_join: false,
    },
    VariantShape {
        name: "code-version-publish",
        requires: FragmentCapabilities {
            code_patch: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 8,
        control_words: 5,
        internal_join: true,
    },
    VariantShape {
        name: "leaf-pte-publish",
        requires: FragmentCapabilities {
            translation: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 12_288,
        control_words: 4,
        internal_join: true,
    },
    VariantShape {
        name: "expected-page-fault",
        requires: FragmentCapabilities {
            translation: true,
            ..FragmentCapabilities::none()
        },
        shared_bytes: 12_288,
        control_words: 2,
        internal_join: true,
    },
];

fn invalid(message: impl Into<String>) -> FragmentValidationError {
    FragmentValidationError::ResourceViolation(message.into())
}

/// Bind typed code to the actual ordinary destination and permanent TEMP link.
/// The existing assembler encodes these instructions; this library never
/// reconstructs an ISA instruction word from bit positions.
pub fn code_patch_version_instructions(
    registers: FragmentRegisters,
    old_immediate: i16,
    new_immediate: i16,
    xlen: XLen,
) -> Result<[Vec<RiscvInstruction>; 2], FragmentValidationError> {
    code_patch_version_instructions_for_size(registers, old_immediate, new_immediate, 8, xlen)
}

/// Build baseline and alternate code images for a fixed, word-aligned slot.
/// The legacy eight-byte image remains byte-for-byte unchanged. Larger slots
/// keep the immediate result operation and pad before the one fixed return so
/// non-random requests preserve the same result and return address.
pub fn code_patch_version_instructions_for_size(
    registers: FragmentRegisters,
    old_immediate: i16,
    new_immediate: i16,
    size_bytes: u32,
    xlen: XLen,
) -> Result<[Vec<RiscvInstruction>; 2], FragmentValidationError> {
    if !(-2048..=2047).contains(&old_immediate)
        || !(-2048..=2047).contains(&new_immediate)
        || old_immediate == new_immediate
        || !valid_code_slot_size(size_bytes)
        || registers.result == registers.scratch
        || registers.result == 0
        || registers.scratch == 0
    {
        return Err(invalid(
            "code versions need a bounded word-aligned slot, distinct legal immediates and distinct result/link registers",
        ));
    }
    let decode = if xlen == XLen::X64 {
        IsaDecodeContext::RV64
    } else {
        IsaDecodeContext::RV32
    };
    let words = (size_bytes / 4) as usize;
    let version = |value| {
        std::iter::once(format!("addi x{}, x0, {value}", registers.result))
            .chain(std::iter::repeat("addi x0, x0, 0".to_string()).take(words - 2))
            .chain(std::iter::once(format!(
                "jalr x0, 0(x{})",
                registers.scratch
            )))
            .map(|text| {
                RiscvInstruction::decode_asm_with_context(&text, decode)
                    .map_err(|error| invalid(error.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()
    };
    Ok([version(old_immediate)?, version(new_immediate)?])
}

/// Build two fixed-width S17 code programs for a positive-budget request.
/// Each version fills the attested slot with a bounded chain of supported
/// binary ALU instructions and the same permanent JALR return at the slot's
/// fixed end. Every ALU instruction writes the ordinary result register; each
/// operation after the first consumes the preceding result version. At least
/// two ALU operations are required so a single replacement instruction in the
/// legacy 8-byte slot is not reported as a randomized code program.
pub fn randomized_code_patch_version_instructions(
    request: &FragmentProgramRequest,
    seed: u64,
) -> Result<Option<[Vec<RiscvInstruction>; 2]>, FragmentValidationError> {
    let registers = request.registers;
    let slot_size = request
        .execution_profile
        .system
        .as_ref()
        .and_then(|profile| profile.code_slot.as_ref())
        .map(|slot| slot.size_bytes)
        .ok_or_else(|| invalid("random code versions require a bound executable slot"))?;
    if !valid_code_slot_size(slot_size) {
        return Err(invalid(
            "random code versions require a bounded word-aligned executable slot",
        ));
    }
    if registers.result == 0
        || registers.value == 0
        || registers.accumulator == 0
        || registers.scratch == 0
        || registers.result == registers.value
        || registers.result == registers.accumulator
        || registers.value == registers.accumulator
        || registers.result == registers.scratch
        || registers.value == registers.scratch
        || registers.accumulator == registers.scratch
    {
        return Err(invalid(
            "random code versions need distinct ordinary input/output and TEMP return registers",
        ));
    }
    let operations = requested_random_code_operations(request);
    if operations.is_empty() {
        return Ok(None);
    }

    let mut rng = SplitMix64::new(seed ^ 0x5331_375f_434f_4445);
    let slot_body_words = (slot_size / 4) as usize - 1;
    let minimum_body_words = (request.body_length_range.min as usize).max(2);
    let maximum_body_words = slot_body_words.min(request.body_length_range.max as usize);
    if minimum_body_words > maximum_body_words {
        return Ok(None);
    }
    let body_words = rng.range(minimum_body_words as u64, maximum_body_words as u64) as usize;
    let decode = if request.xlen == XLen::X64 {
        IsaDecodeContext::RV64
    } else {
        IsaDecodeContext::RV32
    };
    let mut make_version = |reverse_first: bool| {
        let mut instructions = Vec::with_capacity(slot_body_words + 1);
        for step in 0..body_words {
            let operation = &operations[rng.index(operations.len())];
            let (mut left, mut right) = if step == 0 {
                (registers.value, registers.accumulator)
            } else {
                let other = if rng.index(2) == 0 {
                    registers.value
                } else {
                    registers.accumulator
                };
                (registers.result, other)
            };
            let reverse = if step == 0 && reverse_first {
                true
            } else {
                rng.index(2) != 0
            };
            if reverse {
                std::mem::swap(&mut left, &mut right);
            }
            instructions.push(format!(
                "{operation} x{}, x{left}, x{right}",
                registers.result
            ));
        }
        instructions.extend(
            std::iter::repeat("addi x0, x0, 0".to_string()).take(slot_body_words - body_words),
        );
        instructions.push(format!("jalr x0, 0(x{})", registers.scratch));
        instructions
    };
    let old_sources = make_version(false);
    let mut new_sources = make_version(false);
    if old_sources == new_sources {
        new_sources = make_version(true);
    }
    if old_sources == new_sources {
        // The seeded streams can still collide after the first retry (for
        // example, if it selects the same first-operand order). The slot
        // profile requires distinct encoded versions, so force a legal
        // operand-order variation instead of returning two identical code
        // images and failing later during profile validation.
        let first = new_sources
            .first_mut()
            .ok_or_else(|| invalid("random code version has no ALU body"))?;
        let (mnemonic, operands) = first.split_once(' ').ok_or_else(|| {
            invalid("random code version has an ALU instruction without operands")
        })?;
        let mut operands = operands.split(", ");
        let destination = operands
            .next()
            .ok_or_else(|| invalid("random code version has an incomplete ALU instruction"))?;
        let left = operands
            .next()
            .ok_or_else(|| invalid("random code version has an incomplete ALU instruction"))?;
        let right = operands
            .next()
            .ok_or_else(|| invalid("random code version has an incomplete ALU instruction"))?;
        if operands.next().is_some() {
            return Err(invalid(
                "random code version has an invalid binary ALU operand list",
            ));
        }
        *first = format!("{mnemonic} {destination}, {right}, {left}");
    }
    let decode_sources = |sources: Vec<String>| {
        sources
            .into_iter()
            .map(|text| {
                RiscvInstruction::decode_asm_with_context(&text, decode)
                    .map_err(|error| invalid(error.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let old = decode_sources(old_sources)?;
    let new = decode_sources(new_sources)?;
    Ok(Some([old, new]))
}

fn requested_random_code_operations(request: &FragmentProgramRequest) -> Vec<String> {
    let mut operations = request
        .alu_ops
        .iter()
        .filter(|operation| {
            request.supports_instruction(operation)
                && matches!(
                    integer_alu_shape(operation, request.xlen),
                    Some(IntegerAluShape::Binary)
                )
        })
        .cloned()
        .collect::<Vec<_>>();
    operations.sort();
    operations.dedup();
    operations
}

/// Explain why a positive randomized S17 request cannot produce a valid code
/// artifact. Callers must reject the candidate with this reason instead of
/// silently substituting the fixed legacy capsule.
pub fn random_code_patch_fallback_reason(
    request: &FragmentProgramRequest,
    slot_size: u32,
) -> Option<String> {
    if request.randomization != FragmentRandomization::On || request.body_length_range.max == 0 {
        return None;
    }
    if requested_random_code_operations(request).is_empty() {
        return Some("no-request-supported-binary-alu-operation".into());
    }
    if !valid_code_slot_size(slot_size) {
        return Some(format!("invalid-code-slot-size-{slot_size}"));
    }
    let slot_capacity = (slot_size / 4) as usize - 1;
    let required_minimum = (request.body_length_range.min as usize).max(2);
    let request_maximum = (request.body_length_range.max as usize).min(slot_capacity);
    (required_minimum > request_maximum).then(|| {
        format!(
            "requested-random-alu-count-{}..={} cannot satisfy the two-instruction minimum within slot capacity {}",
            request.body_length_range.min, request.body_length_range.max, slot_capacity
        )
    })
}

fn validate_random_code_patch_artifact(
    request: &FragmentProgramRequest,
    instructions: &[String],
) -> Result<usize, String> {
    let registers = request.registers;
    let slot_size = request
        .execution_profile
        .system
        .as_ref()
        .and_then(|profile| profile.code_slot.as_ref())
        .map(|slot| slot.size_bytes)
        .ok_or_else(|| "random code artifact has no bound code-slot capacity".to_string())?;
    if !valid_code_slot_size(slot_size) || instructions.len() != (slot_size / 4) as usize {
        return Err(
            "random code artifact length must exactly fill its bounded fixed code slot".into(),
        );
    }
    let return_instruction = instructions
        .last()
        .ok_or_else(|| "random code artifact is empty".to_string())?;
    if return_instruction != &format!("jalr x0, 0(x{})", registers.scratch) {
        return Err("random code artifact must end with the fixed TEMP JALR return".into());
    }
    let slot_body_words = instructions.len() - 1;
    let active_body_words = instructions[..slot_body_words]
        .iter()
        .position(|instruction| instruction.as_str() == "addi x0, x0, 0")
        .unwrap_or(slot_body_words);
    if active_body_words < 2
        || active_body_words < request.body_length_range.min as usize
        || active_body_words > request.body_length_range.max as usize
        || instructions[active_body_words..slot_body_words]
            .iter()
            .any(|instruction| instruction.as_str() != "addi x0, x0, 0")
    {
        return Err(
            "random code artifact violates the requested ALU-count range or fixed-slot NOP padding"
                .into(),
        );
    }
    for (index, body) in instructions[..active_body_words].iter().enumerate() {
        let Some((mnemonic, operands)) = body.split_once(' ') else {
            return Err("random code artifact has an ALU instruction without operands".into());
        };
        let allowed = if index == 0 {
            [
                format!(
                    "x{}, x{}, x{}",
                    registers.result, registers.value, registers.accumulator
                ),
                format!(
                    "x{}, x{}, x{}",
                    registers.result, registers.accumulator, registers.value
                ),
            ]
            .into_iter()
            .collect::<Vec<_>>()
        } else {
            [registers.value, registers.accumulator]
                .into_iter()
                .flat_map(|other| {
                    [
                        format!("x{}, x{}, x{other}", registers.result, registers.result),
                        format!("x{}, x{other}, x{}", registers.result, registers.result),
                    ]
                })
                .collect::<Vec<_>>()
        };
        if !request
            .alu_ops
            .iter()
            .any(|operation| operation == mnemonic)
            || !request.supports_instruction(mnemonic)
            || !matches!(
                integer_alu_shape(mnemonic, request.xlen),
                Some(IntegerAluShape::Binary)
            )
            || !allowed.iter().any(|form| form == operands)
        {
            return Err(
                "random code artifact must be a requested binary ALU chain to the result register"
                    .into(),
            );
        }
    }
    let decode = if request.xlen == XLen::X64 {
        IsaDecodeContext::RV64
    } else {
        IsaDecodeContext::RV32
    };
    for source in instructions {
        let decoded = RiscvInstruction::decode_asm_with_context(source, decode)
            .map_err(|error| format!("random code artifact is not typed assembly: {error}"))?;
        if decoded.to_string() != *source {
            return Err("random code artifact source is not canonical typed assembly".into());
        }
    }
    Ok(active_body_words)
}

fn sv39_address(address: u64) -> bool {
    matches!(address >> 38, 0 | 0x03ff_ffff)
}

/// Check the entire non-empty byte range, not only its first virtual address.
/// Sv39 has two canonical regions separated by a large noncanonical hole; a
/// range whose endpoints happen to be canonical is valid only when both stay
/// in the same canonical region.
fn sv39_range(start: u64, bytes: u64) -> bool {
    let Some(end) = start.checked_add(bytes) else {
        return false;
    };
    bytes != 0
        && end > start
        && sv39_address(start)
        && sv39_address(end - 1)
        && (start >> 38) == ((end - 1) >> 38)
}

fn within(start: u64, bytes: u64, base: u64, size: u64) -> bool {
    start >= base
        && start
            .checked_add(bytes)
            .is_some_and(|end| base.checked_add(size).is_some_and(|limit| end <= limit))
}

/// Validate supplied facts even if a focused program does not select every
/// optional system shape. Invalid facts cannot be serialized for later replay.
pub(crate) fn validate_profile(request: &FragmentProgramRequest) -> Result<(), String> {
    let Some(profile) = &request.execution_profile.system else {
        if request.capabilities.code_patch || request.capabilities.translation {
            return Err("system capabilities require a replayable bound platform profile".into());
        }
        return Ok(());
    };
    let layout = request.layout;
    if request.xlen != XLen::X64
        || layout.total_size == 0
        || layout.total_size > 65_536
        || layout
            .shared_rw_base
            .checked_add(layout.shared_rw_size)
            .is_none_or(|end| end > layout.total_size)
        || !request.execution_profile.architectural_byte_effects
        || !profile.stable_control_path
        || !profile.implicit_memory_writes_disabled
        || profile.data_virtual_address % 4096 != 0
        || profile.data_physical_address % 4096 != 0
        || profile
            .data_virtual_address
            .checked_add(layout.total_size)
            .is_none()
        || profile
            .data_physical_address
            .checked_add(layout.total_size)
            .is_none_or(|end| end > (1u64 << 56))
    {
        return Err("system profile needs bounded RV64 coherent physical data, stable control/handler paths and no implicit memory writes".into());
    }
    if profile.entry_privilege == FragmentPrivilege::Supervisor {
        if !sv39_range(profile.data_virtual_address, layout.total_size)
            || profile
                .fixed_satp
                .is_none_or(|satp| satp >> 60 != 8 || satp & ((1u64 << 44) - 1) == 0)
        {
            return Err("the system S-mode entry must bind one valid, immutable Sv39 root".into());
        }
        let root = (profile.fixed_satp.unwrap() & ((1u64 << 44) - 1)) << 12;
        if root < profile.data_physical_address + layout.total_size
            && profile.data_physical_address < root + 4096
        {
            return Err(
                "the immutable Sv39 root must be outside the initialized data object".into(),
            );
        }
    } else if profile.fixed_satp.is_some()
        || profile.data_virtual_address != profile.data_physical_address
    {
        return Err("M-mode code-slot profile must bind identity-addressed data without an active Sv39 translation".into());
    }
    let outside_direct_map = |address, bytes| {
        !within(
            address,
            bytes,
            profile.data_virtual_address,
            layout.total_size,
        ) && address.checked_add(bytes).is_some_and(|end| {
            end <= profile.data_virtual_address
                || address >= profile.data_virtual_address + layout.total_size
        })
    };
    if let Some(alias) = &profile.static_alias {
        if profile.entry_privilege != FragmentPrivilege::Supervisor
            || !alias.mappings_preestablished
            || !alias.accessed_dirty_preinitialized
            || alias.width_bytes != 4
            || alias.byte_offset % 4 != 0
            || !within(alias.byte_offset, 4, layout.shared_rw_base, 8)
            || alias.virtual_addresses[0] == alias.virtual_addresses[1]
            || alias.virtual_addresses.iter().any(|address| {
                !sv39_range(*address, 4)
                    || !outside_direct_map(*address, 4)
                    || address % 4096 != (profile.data_physical_address + alias.byte_offset) % 4096
            })
        {
            return Err("static aliases must bind two distinct stable S-mode VAs to one aligned authorized physical word with A/D preset".into());
        }
    }
    if let Some(slot) = &profile.code_slot {
        if !slot.executable
            || !slot.writable
            || !valid_code_slot_size(slot.size_bytes)
            || slot.byte_offset % 4 != 0
            || !within(
                slot.byte_offset,
                u64::from(slot.size_bytes),
                layout.shared_rw_base,
                layout.shared_rw_size,
            )
            || slot.versions.len() != 2
        {
            return Err("code patching needs one disjoint writable/executable 8-to-64-byte word-aligned slot and two equal-size assembler artifacts".into());
        }
        let typed = code_patch_version_instructions_for_size(
            request.registers,
            slot.old_immediate,
            slot.new_immediate,
            slot.size_bytes,
            request.xlen,
        )
        .map_err(|error| error.to_string())?;
        let fixed_sources = typed
            .iter()
            .map(|instructions| {
                instructions
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let fixed_artifacts = slot
            .versions
            .iter()
            .zip(&fixed_sources)
            .all(|(artifact, expected)| &artifact.instructions == expected);
        let randomized_request =
            request.randomization == FragmentRandomization::On && request.body_length_range.max > 0;
        if !fixed_artifacts {
            if !randomized_request {
                return Err(
                    "zero-budget code artifacts must retain the original fixed addi/JALR versions"
                        .into(),
                );
            }
            for artifact in &slot.versions {
                validate_random_code_patch_artifact(request, &artifact.instructions)?;
            }
        } else if randomized_request
            && random_code_patch_fallback_reason(request, slot.size_bytes).is_none()
        {
            return Err(
                "a satisfiable randomized S17 request must provide its requested ALU code versions"
                    .into(),
            );
        }
        for artifact in &slot.versions {
            if artifact.bytes.len() != slot.size_bytes as usize
                || artifact.instructions.len() != (slot.size_bytes / 4) as usize
                || artifact.toolchain_fingerprint.trim().is_empty()
            {
                return Err("code artifacts must fill the complete fixed slot with assembler-produced words and retain their toolchain identity".into());
            }
        }
        if slot.versions[0].bytes == slot.versions[1].bytes {
            return Err("distinct code versions cannot carry identical encoded bytes".into());
        }
    }
    if let Some(vm) = &profile.sv39 {
        if profile.entry_privilege != FragmentPrivilege::Supervisor
            || request.execution_profile.page_bytes != Some(4096)
            || layout.shared_rw_base % 4096 != 0
            || layout.shared_rw_size < 12_288
            || vm.old_page_offset != layout.shared_rw_base
            || vm.new_page_offset != layout.shared_rw_base + 4096
            || vm.leaf_pte_offset % 8 != 0
            || !within(vm.leaf_pte_offset, 8, layout.shared_rw_base + 8192, 4096)
            || vm.test_virtual_address % 4096 != 0
            || !sv39_range(vm.test_virtual_address, 4096)
            || !outside_direct_map(vm.test_virtual_address, 4096)
        {
            return Err("Sv39 mutation needs two whole reserved pages, a separate stable PTE page and an isolated 4KiB test VA under the fixed S-mode root".into());
        }
        match (vm.parent_pte_offset, vm.next_table_physical_address, vm.fault_virtual_address) {
            (Some(parent), Some(next), Some(fault_va)) if vm.lower_tables_preestablished
                && fault_va != vm.test_virtual_address && fault_va % 4096 == 0
                && sv39_range(fault_va, 4096) && outside_direct_map(fault_va, 4096)
                && parent % 8 == 0
                && parent != vm.leaf_pte_offset
                && within(parent, 8, layout.shared_rw_base + 8192, 4096)
                && next % 4096 == 0 && next > 0 && next < (1u64 << 56)
                && (next + 4096 <= profile.data_physical_address || next >= profile.data_physical_address + layout.total_size) => {},
            (None, None, None) if !vm.lower_tables_preestablished => {},
            _ => return Err("the expected-fault parent needs a disjoint preestablished immutable lower table outside the initialized object".into()),
        }
    }
    if let Some(handler) = &profile.expected_trap {
        if !handler.skip_four_byte_load
            || !handler.preserves_destination
            || !handler.preserves_all_gprs
            || !handler.architectural_handler_writes
            || !handler.exact_cause_and_tval
            || profile
                .sv39
                .as_ref()
                .is_none_or(|vm| vm.parent_pte_offset.is_none())
        {
            return Err("expected load faults require exact existing-handler cause/tval, preserved GPR/TEMP values, four-byte skip and observable handler writes".into());
        }
    }
    if request.capabilities.code_patch && profile.code_slot.is_none() {
        return Err("code_patch capability has no executable slot/artifact binding".into());
    }
    if request.capabilities.translation && profile.static_alias.is_none() && profile.sv39.is_none()
    {
        return Err("translation capability has no static-alias or fixed-root PTE binding".into());
    }
    Ok(())
}

pub(crate) fn admits_variant(name: &str, request: &FragmentProgramRequest) -> bool {
    let Some(profile) = &request.execution_profile.system else {
        return false;
    };
    if validate_profile(request).is_err() {
        return false;
    }
    match name {
        "static-va-alias" => profile.static_alias.is_some(),
        "code-version-publish" => profile.code_slot.is_some(),
        "leaf-pte-publish" => profile.sv39.is_some(),
        // Preserve the fixed stream exactly. Positive-budget S19 requires the
        // intersection-derived provider capability; the runtime independently
        // binds the handler's final-ELF writes and checks their raw events and
        // persistence through DONE before it can attest this capability.
        "expected-page-fault" => {
            let random_body_requested = request.randomization == FragmentRandomization::On
                && request.body_length_range.max > 0;
            (!random_body_requested || profile.trap_csr_baseline_observable)
                && profile
                    .sv39
                    .as_ref()
                    .is_some_and(|vm| vm.parent_pte_offset.is_some())
                && profile.expected_trap.is_some()
        }
        _ => false,
    }
}

pub(crate) fn is_system_variant(name: &str) -> bool {
    VARIANTS.iter().any(|shape| shape.name == name)
}

fn record(
    context: &FragmentBuildContext<'_>,
) -> Result<FragmentSystemRecord, FragmentValidationError> {
    Ok(FragmentSystemRecord {
        descriptor_json: serde_json::to_string(context.spec)
            .map_err(|error| invalid(error.to_string()))?,
        ..Default::default()
    })
}

fn store_constant(
    emitter: &mut HartEmitter,
    offset: u64,
    width: u8,
    value: u64,
) -> Result<usize, FragmentValidationError> {
    emitter
        .li(emitter.registers.value, value, None)
        .map_err(emit_error)?;
    emitter
        .store_at(emitter.registers.value, width, offset)
        .map_err(emit_error)?;
    Ok(emitter.traceable_count() - 1)
}

/// Request-supported operations for the S18 INIT page-data producer. Keep
/// this domain to deterministic scalar forms that the sealed value replay
/// below can independently evaluate from typed instruction operands.
fn s18_page_payload_operations(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> Vec<(&'static str, f64)> {
    S18_PAGE_PAYLOAD_OPERATIONS
        .iter()
        .filter_map(|operation| {
            if !request.supports_instruction(operation)
                || !request
                    .alu_ops
                    .iter()
                    .any(|requested| requested.eq_ignore_ascii_case(operation))
            {
                return None;
            }
            if !integer_alu_shape(operation, request.xlen)
                .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
            {
                return None;
            }
            let weight = spec
                .opcode_weights
                .iter()
                .find(|(requested, _)| requested.eq_ignore_ascii_case(operation))
                .map_or(1.0, |(_, weight)| *weight);
            (weight > 0.0).then_some((*operation, weight))
        })
        .collect()
}

pub(crate) fn s18_page_payload_producer_enabled(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> bool {
    spec.rng_scheme.uses_isolated_v20_or_later_behavior()
        && request.randomization == FragmentRandomization::On
        && request.body_length_range.max > 0
        && spec.body_length > 0
        && !s18_page_payload_operations(request, spec).is_empty()
}

/// Initialize one mapped data page. For the V20 descriptor, an actual
/// request-supported ALU instruction computes the ordinary store payload;
/// the translated load and its existing post-load recurrence consume that
/// exact initialized page version later in the capsule.
fn store_s18_translation_page_payload(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    offset: u64,
    fixed_value: u64,
    page_index: u32,
) -> Result<(), FragmentValidationError> {
    if !s18_page_payload_producer_enabled(context.request, context.spec) {
        store_constant(emitter, offset, 8, fixed_value)?;
        return Ok(());
    }

    let span_id = match page_index {
        0 => S18_OLD_PAGE_PAYLOAD_SPAN_ID,
        1 => S18_NEW_PAGE_PAYLOAD_SPAN_ID,
        _ => return Err(invalid("S18 page payload producer index is out of range")),
    };
    let domain = RNG_SLOT_SYSTEM_S18_PAGE_PAYLOAD ^ u64::from(page_index);
    let mut rng = context.rng_for_slot_compatible(
        emitter.hart,
        domain,
        page_index,
        domain ^ u64::from(emitter.hart),
    );
    let operations = s18_page_payload_operations(context.request, context.spec);
    emitter.with_scene_span_rng(span_id, &mut rng, |emitter, rng| {
        let registers = emitter.registers;
        emitter
            .li(registers.value, rng.constant(), None)
            .map_err(emit_error)?;
        emitter
            .li(registers.accumulator, rng.constant(), None)
            .map_err(emit_error)?;
        for _ in 0..context.spec.body_length.min(4) {
            let operation = choose_s18_page_payload_operation(&operations, rng);
            super::reg::emit_operation_in_slot_with_role(
                emitter,
                rng,
                operation,
                registers.value,
                registers.value,
                registers.accumulator,
                AluSlotContract::LeftInput,
                FragmentInstructionRole::RequiredStep,
            )?;
        }
        emitter
            .store_at(registers.value, 8, offset)
            .map_err(emit_error)
    })
}

fn choose_s18_page_payload_operation(
    operations: &[(&'static str, f64)],
    rng: &mut SplitMix64,
) -> &'static str {
    let maximum_weight = operations
        .iter()
        .map(|(_, weight)| *weight)
        .fold(0.0f64, f64::max);
    let total_weight: f64 = operations
        .iter()
        .map(|(_, weight)| *weight / maximum_weight)
        .sum();
    let mut choice = ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total_weight;
    operations
        .iter()
        .find_map(|(operation, weight)| {
            let normalized = *weight / maximum_weight;
            if choice < normalized {
                Some(*operation)
            } else {
                choice -= normalized;
                None
            }
        })
        .unwrap_or(operations.last().expect("nonempty S18 ALU domain").0)
}

fn absolute_access(
    emitter: &mut HartEmitter,
    system: &mut FragmentSystemRecord,
    address: u64,
    offset: u64,
    width: u8,
    destination: u8,
    write: bool,
    trap: bool,
) -> Result<usize, FragmentValidationError> {
    emitter
        .li(emitter.registers.address, address, None)
        .map_err(emit_error)?;
    let ordinal = emitter.traceable_count();
    if write {
        if trap {
            return Err(invalid(
                "expected-trap access currently requires a skipped load, not a store",
            ));
        }
        emitter
            .store(destination, width, offset)
            .map_err(emit_error)?;
    } else if trap {
        emitter
            .load_expected_trap(destination, width, false, offset)
            .map_err(emit_error)?;
    } else {
        emitter
            .load(destination, width, false, offset, false)
            .map_err(emit_error)?;
    }
    system.access_bindings.push(FragmentSystemAccessRecord {
        hart_id: emitter.hart,
        instruction_ordinal: ordinal,
        virtual_address: address,
        byte_offset: offset,
        width_bytes: width,
        expected_trap: trap,
    });
    Ok(ordinal)
}

fn fence_i(emitter: &mut HartEmitter) -> Result<usize, FragmentValidationError> {
    let ordinal = emitter.traceable_count();
    emitter.helper("fence.i").map_err(emit_error)?;
    Ok(ordinal)
}

fn sfence_all(emitter: &mut HartEmitter) -> Result<usize, FragmentValidationError> {
    let ordinal = emitter.traceable_count();
    emitter.helper("sfence.vma x0, x0").map_err(emit_error)?;
    Ok(ordinal)
}

fn publish(
    emitter: &mut HartEmitter,
    context: &FragmentBuildContext<'_>,
    index: usize,
) -> Result<(), FragmentValidationError> {
    let word = context.control_words[index];
    emitter
        .publish_flag(context.control_offset(word), word, u32::MAX)
        .map_err(emit_error)
}

fn wait(
    emitter: &mut HartEmitter,
    context: &FragmentBuildContext<'_>,
    index: usize,
    label: &str,
) -> Result<(), FragmentValidationError> {
    let word = context.control_words[index];
    emitter
        .wait_flag(
            context.control_offset(word),
            u32::MAX,
            word,
            &format!("{}_h{}_{}", context.label_stem, emitter.hart, label),
        )
        .map_err(emit_error)
}

fn restore(
    system: &mut FragmentSystemRecord,
    hart: u32,
    ordinal: usize,
    operation: &str,
    offset: Option<u64>,
    value: Option<u64>,
) {
    system.restoration.push(FragmentEnvironmentRestoreRecord {
        hart_id: hart,
        instruction_ordinal: ordinal,
        operation: operation.into(),
        byte_offset: offset,
        value,
    });
}

/// Add ordinary request-supported ALU work before a protected system
/// sequence. The two local GPRs are explicitly initialized, and the slot
/// never accesses the code/data/control objects or changes a system state.
/// Its own RNG stream keeps these optional instructions independent of the
/// protected protocol's seed choices.
fn emit_system_alu_prelude(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<bool, FragmentValidationError> {
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        return Ok(false);
    }

    let mut rng = context.rng_for_slot_compatible(
        emitter.hart,
        RNG_SLOT_SYSTEM_ALU_PRELUDE,
        0,
        RNG_SLOT_SYSTEM_ALU_PRELUDE ^ u64::from(emitter.hart),
    );
    let operations: Vec<(&str, f64)> = context
        .request
        .alu_ops
        .iter()
        .filter_map(|operation| {
            if !context.request.supports_instruction(operation) {
                return None;
            }
            match integer_alu_shape(operation, context.request.xlen) {
                Some(IntegerAluShape::ImmediateOnly { .. }) | None => return None,
                Some(_) => {}
            }
            let weight = context
                .spec
                .opcode_weights
                .get(operation)
                .copied()
                .unwrap_or(1.0);
            (weight > 0.0).then_some((operation.as_str(), weight))
        })
        .collect();
    if operations.is_empty() {
        // Source-free constructors such as LUI cannot form this recurrence;
        // an optional prelude must not make an otherwise valid system shape
        // unavailable when the request has no other ALU operation.
        return Ok(false);
    }

    emitter.with_scene_span(SYSTEM_TEST_ALU_PRELUDE_SPAN_ID, |emitter| {
        let registers = emitter.registers;
        emitter
            .li(registers.value, rng.constant(), None)
            .map_err(emit_error)?;
        emitter
            .li(registers.accumulator, rng.constant(), None)
            .map_err(emit_error)?;
        let maximum_weight = operations
            .iter()
            .map(|(_, weight)| *weight)
            .fold(0.0f64, f64::max);
        let total_weight: f64 = operations
            .iter()
            .map(|(_, weight)| *weight / maximum_weight)
            .sum();

        for step in 0..context.spec.body_length {
            let mut choice = ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total_weight;
            let operation = operations
                .iter()
                .find_map(|(operation, weight)| {
                    let normalized = *weight / maximum_weight;
                    if choice < normalized {
                        Some(*operation)
                    } else {
                        choice -= normalized;
                        None
                    }
                })
                .unwrap_or(operations.last().expect("nonempty ALU operation set").0);
            let destination = if step % 2 == 0 {
                registers.value
            } else {
                registers.accumulator
            };
            emit_operation(
                emitter,
                &mut rng,
                operation,
                destination,
                registers.value,
                registers.accumulator,
                step % 3 == 2,
            )?;
        }
        Ok::<(), FragmentValidationError>(())
    })?;
    Ok(true)
}

/// Pick a request-supported, non-trapping scalar ALU form whose deterministic
/// result can be reconstructed from the final sealed instruction. The S19
/// producer intentionally has no data dependence on the handler or on
/// external state: the selected immediate form reads x0 only.
fn s19_fault_value_producer_operations(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> Vec<(&'static str, f64)> {
    S19_FAULT_VALUE_OPERATIONS
        .iter()
        .filter_map(|operation| {
            if !request.supports_instruction(operation)
                || !request
                    .alu_ops
                    .iter()
                    .any(|requested| requested.eq_ignore_ascii_case(operation))
                || integer_alu_shape(operation, request.xlen).is_none()
            {
                return None;
            }
            let weight = spec
                .opcode_weights
                .iter()
                .find(|(requested, _)| requested.eq_ignore_ascii_case(operation))
                .map_or(1.0, |(_, weight)| *weight);
            (weight > 0.0).then_some((*operation, weight))
        })
        .collect()
}

fn emit_s19_fault_value_producer(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<Option<usize>, FragmentValidationError> {
    let request = context.request;
    let spec = context.spec;
    if !spec.rng_scheme.uses_isolated_v33_behavior()
        || !context.randomization_enabled()
        || spec.body_length == 0
    {
        return Ok(None);
    }
    let operations = s19_fault_value_producer_operations(request, spec);
    if operations.is_empty() {
        return Ok(None);
    }

    let mut rng = context.rng_for_slot_compatible(
        emitter.hart,
        RNG_SLOT_SYSTEM_S19_FAULT_VALUE,
        0,
        RNG_SLOT_SYSTEM_S19_FAULT_VALUE ^ u64::from(emitter.hart),
    );
    let maximum_weight = operations
        .iter()
        .map(|(_, weight)| *weight)
        .fold(0.0f64, f64::max);
    let total_weight = operations
        .iter()
        .map(|(_, weight)| *weight / maximum_weight)
        .sum::<f64>();
    let mut choice = ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total_weight;
    let operation = operations
        .iter()
        .find_map(|(operation, weight)| {
            let normalized = *weight / maximum_weight;
            if choice < normalized {
                Some(*operation)
            } else {
                choice -= normalized;
                None
            }
        })
        .unwrap_or(operations.last().expect("nonempty S19 producer domain").0);
    let destination = emitter.registers.result;
    emitter.with_scene_span_rng(S19_FAULT_VALUE_PRODUCER_SPAN_ID, &mut rng, |emitter, rng| {
        emit_operation_in_slot_with_role(
            emitter,
            rng,
            operation,
            destination,
            0,
            0,
            AluSlotContract::LeftInput,
            FragmentInstructionRole::RequiredStep,
        )
    })?;
    Ok(emitter.traceable_count().checked_sub(1))
}

fn initialize_random_code_slot_inputs(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
) -> Result<(), FragmentValidationError> {
    let mut rng = context.rng_for_slot_compatible(
        emitter.hart,
        RNG_SLOT_SYSTEM_CODE_INPUT_FALLBACK,
        0,
        RNG_SLOT_SYSTEM_CODE_INPUT_FALLBACK ^ u64::from(emitter.hart),
    );
    emitter
        .li(emitter.registers.value, rng.constant(), None)
        .map_err(emit_error)?;
    emitter
        .li(emitter.registers.accumulator, rng.constant(), None)
        .map_err(emit_error)
}

/// Consume an ordinary load result in a request-sized GPR chain. The first
/// operation reads that load result; every later in-place update reads the
/// accumulator version produced by its predecessor. The chain performs no
/// further memory or system access.
fn emit_system_postload_alu_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    loaded_value: u8,
    span_id: &'static str,
) -> Result<(), FragmentValidationError> {
    emitter.with_scene_span(span_id, |emitter| {
        emit_system_consuming_alu_slot(
            context,
            emitter,
            loaded_value,
            RNG_SLOT_SYSTEM_ALU_POSTLOAD,
        )
    })
}

/// Consume the deterministic ordinary recovery value after the expected page
/// fault has resumed. This has its own seed domain, so adding recovery work
/// does not perturb the existing post-load consumer stream.
fn emit_system_recovery_alu_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    recovered_value: u8,
) -> Result<(), FragmentValidationError> {
    // This consumer changes the sealed H1 instruction stream. Keep every
    // descriptor written before the S19 recovery-chain feature on its exact
    // historical image, even when replayed with randomization enabled.
    if !context.spec.rng_scheme.uses_isolated_v24_behavior() {
        return Ok(());
    }
    emit_system_consuming_alu_slot(
        context,
        emitter,
        recovered_value,
        RNG_SLOT_SYSTEM_ALU_RECOVERY,
    )
}

/// Consume one previously established ordinary GPR value in a request-sized
/// recurrence. Each output remains an ordinary compared register write; the
/// slot has no memory, control-flow, or system-state effects.
fn emit_system_consuming_alu_slot(
    context: &FragmentBuildContext<'_>,
    emitter: &mut HartEmitter,
    loaded_value: u8,
    rng_domain: u64,
) -> Result<(), FragmentValidationError> {
    if !context.randomization_enabled() || context.spec.body_length == 0 {
        return Ok(());
    }

    let mut rng = context.rng_for_slot_compatible(
        emitter.hart,
        rng_domain,
        0,
        rng_domain ^ u64::from(emitter.hart),
    );
    let operations: Vec<(&str, f64)> = context
        .request
        .alu_ops
        .iter()
        .filter_map(|operation| {
            if !context.request.supports_instruction(operation) {
                return None;
            }
            match integer_alu_shape(operation, context.request.xlen) {
                Some(IntegerAluShape::ImmediateOnly { .. }) | None => return None,
                Some(_) => {}
            }
            let weight = context
                .spec
                .opcode_weights
                .get(operation)
                .copied()
                .unwrap_or(1.0);
            (weight > 0.0).then_some((operation.as_str(), weight))
        })
        .collect();
    if operations.is_empty() {
        return Ok(());
    }
    let registers = emitter.registers;
    let maximum_weight = operations
        .iter()
        .map(|(_, weight)| *weight)
        .fold(0.0f64, f64::max);
    let total_weight: f64 = operations
        .iter()
        .map(|(_, weight)| *weight / maximum_weight)
        .sum();
    for step in 0..context.spec.body_length {
        let mut choice = ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total_weight;
        let operation = operations
            .iter()
            .find_map(|(operation, weight)| {
                let normalized = *weight / maximum_weight;
                if choice < normalized {
                    Some(*operation)
                } else {
                    choice -= normalized;
                    None
                }
            })
            .unwrap_or(operations.last().expect("nonempty ALU operation set").0);
        let left = if step == 0 {
            loaded_value
        } else {
            registers.accumulator
        };
        emit_operation(
            emitter,
            &mut rng,
            operation,
            registers.accumulator,
            left,
            registers.accumulator,
            false,
        )?;
    }
    Ok(())
}

pub(super) fn build(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    if !admits_variant(&context.spec.variant, context.request) {
        let reason = if context.spec.variant == "expected-page-fault"
            && context.request.randomization == FragmentRandomization::On
            && context.request.body_length_range.max > 0
        {
            "randomized S19 expected-page-fault is disabled: the shared system profile does not establish and restore a common trap-CSR baseline before DONE"
        } else {
            "system shape lacks its explicit replayable platform contract"
        };
        return Err(FragmentValidationError::CapabilityUnavailable(
            reason.into(),
        ));
    }
    match context.spec.variant.as_str() {
        "static-va-alias" => static_alias(context),
        "code-version-publish" => code_patch(context),
        "leaf-pte-publish" => leaf_pte(context),
        "expected-page-fault" => expected_fault(context),
        _ => Err(invalid("unknown system shape")),
    }
}

fn static_alias(
    context: &FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    let profile = context.request.execution_profile.system.as_ref().unwrap();
    let alias = profile.static_alias.as_ref().unwrap();
    let mut system = record(context)?;
    let mut emitters = Vec::new();
    for hart in 0..2 {
        let mut emitter = emitter_for(hart, context);
        let r = emitter.registers;
        // New alias-dataflow randomization is introduced only in V3 so
        // persisted LegacyV1 and IsolatedV2 descriptors keep exact output.
        let randomized_body = context.randomization_enabled()
            && context.spec.rng_scheme.uses_isolated_v3_behavior()
            && has_positive_weight_operation_for_slot(context, AluSlotContract::LeftInput);
        let mut operation_rng = context.rng_for_slot_compatible(
            hart,
            0x5359_5354_414c_4941,
            0,
            0x5359_5354_414c_4941 ^ hart as u64,
        );
        let mut operations = if randomized_body {
            Some(AluOperationCycle::new(context, &mut operation_rng)?)
        } else {
            None
        };
        if hart == 0 {
            store_constant(&mut emitter, alias.byte_offset, 4, 0)?;
        }
        if operations.is_some() {
            emitter
                .li(r.accumulator, operation_rng.constant(), None)
                .map_err(emit_error)?;
            emitter
                .li(r.value, operation_rng.constant(), None)
                .map_err(emit_error)?;
        }
        super::ready(&mut emitter, context)?;
        // The platform-established translations are unchanged throughout.
        sfence_all(&mut emitter)?;
        for step in 0..context.core_body_iterations() {
            if hart == 0 {
                if let Some(operations) = operations.as_mut() {
                    emitter.with_scene_span_named(
                        format!("{STATIC_VA_ALIAS_ITERATION_SPAN_PREFIX}.{step}"),
                        |emitter| {
                            let operation = operations.next(&mut operation_rng);
                            emit_operation(
                                emitter,
                                &mut operation_rng,
                                &operation,
                                r.value,
                                r.accumulator,
                                r.value,
                                false,
                            )?;
                            absolute_access(
                                emitter,
                                &mut system,
                                alias.virtual_addresses[0],
                                alias.byte_offset,
                                4,
                                r.value,
                                true,
                                false,
                            )?;
                            let operation = operations.next(&mut operation_rng);
                            emit_operation(
                                emitter,
                                &mut operation_rng,
                                &operation,
                                r.accumulator,
                                r.value,
                                r.accumulator,
                                false,
                            )?;
                            absolute_access(
                                emitter,
                                &mut system,
                                alias.virtual_addresses[1],
                                alias.byte_offset,
                                4,
                                r.accumulator,
                                true,
                                false,
                            )?;
                            absolute_access(
                                emitter,
                                &mut system,
                                alias.virtual_addresses[0],
                                alias.byte_offset,
                                4,
                                r.result,
                                false,
                                false,
                            )?;
                            let operation = operations.next(&mut operation_rng);
                            emitter.with_scene_span_named(
                                format!("{S04_STATIC_ALIAS_CONSUMER_SPAN_PREFIX}{step}"),
                                |emitter| {
                                    emit_operation(
                                        emitter,
                                        &mut operation_rng,
                                        &operation,
                                        r.accumulator,
                                        r.result,
                                        r.accumulator,
                                        false,
                                    )
                                },
                            )?;
                            Ok::<(), FragmentValidationError>(())
                        },
                    )?;
                } else {
                    emitter
                        .li(r.value, 11 + step as u64, None)
                        .map_err(emit_error)?;
                    absolute_access(
                        &mut emitter,
                        &mut system,
                        alias.virtual_addresses[0],
                        alias.byte_offset,
                        4,
                        r.value,
                        true,
                        false,
                    )?;
                    emitter
                        .li(r.value, 22 + step as u64, None)
                        .map_err(emit_error)?;
                    absolute_access(
                        &mut emitter,
                        &mut system,
                        alias.virtual_addresses[1],
                        alias.byte_offset,
                        4,
                        r.value,
                        true,
                        false,
                    )?;
                    absolute_access(
                        &mut emitter,
                        &mut system,
                        alias.virtual_addresses[0],
                        alias.byte_offset,
                        4,
                        r.result,
                        false,
                        false,
                    )?;
                    emitter
                        .alu_imm("addi", r.accumulator, r.result, 1)
                        .map_err(emit_error)?;
                }
            } else {
                if let Some(operations) = operations.as_mut() {
                    let operation = operations.next(&mut operation_rng);
                    emit_operation(
                        &mut emitter,
                        &mut operation_rng,
                        &operation,
                        r.accumulator,
                        r.accumulator,
                        r.value,
                        false,
                    )?;
                } else {
                    emitter
                        .alu_imm("addi", r.accumulator, r.accumulator, 3)
                        .map_err(emit_error)?;
                }
            }
        }
        emitters.push(emitter);
    }
    let mut pair = finish_fragment(
        context,
        "static-va-alias",
        emitters,
        Vec::new(),
        ByteSet::new(),
    )?;
    pair.system = Some(system);
    Ok(pair)
}

fn install(
    emitter: &mut HartEmitter,
    slot: &FragmentCodeSlotProfile,
    version: usize,
) -> Result<Vec<usize>, FragmentValidationError> {
    slot.versions[version]
        .bytes
        .chunks_exact(4)
        .enumerate()
        .map(|(index, bytes)| {
            let value =
                u32::from_le_bytes(bytes.try_into().expect("validated four-byte artifact word"));
            store_constant(
                emitter,
                slot.byte_offset + index as u64 * 4,
                4,
                u64::from(value),
            )
        })
        .collect()
}

fn call_slot(
    emitter: &mut HartEmitter,
    slot: &FragmentCodeSlotProfile,
) -> Result<FragmentCodeCallRecord, FragmentValidationError> {
    let r = emitter.registers;
    emitter
        .data_address_at(slot.byte_offset)
        .map_err(emit_error)?;
    let call = emitter.traceable_count();
    emitter
        .architectural_instruction(&format!("jalr x{}, 0(x{})", r.scratch, r.address))
        .map_err(emit_error)?;
    emitter.invalidate_dynamic_result(r.result);
    let resume = emitter.traceable_count();
    emitter
        .alu_imm("addi", r.accumulator, r.result, 1)
        .map_err(emit_error)?;
    Ok(FragmentCodeCallRecord {
        hart_id: emitter.hart,
        call_ordinal: call,
        resume_ordinal: resume,
        return_register: r.scratch,
        result_register: r.result,
    })
}

fn code_patch(context: &FragmentBuildContext<'_>) -> Result<PairFragment, FragmentValidationError> {
    let slot = context
        .request
        .execution_profile
        .system
        .as_ref()
        .unwrap()
        .code_slot
        .as_ref()
        .unwrap();
    let mut system = record(context)?;
    let mut h0 = emitter_for(0, context);
    let mut h1 = emitter_for(1, context);
    let first = install(&mut h0, slot, 0)?;
    super::ready(&mut h0, context)?;
    super::ready(&mut h1, context)?;
    emit_system_alu_prelude(context, &mut h0)?;
    let h1_prelude_initialized_inputs = emit_system_alu_prelude(context, &mut h1)?;
    let randomized_code_artifact = slot.versions.len() == 2
        && slot.versions.iter().all(|artifact| {
            validate_random_code_patch_artifact(context.request, &artifact.instructions).is_ok()
        });
    let code_randomization_fallback_reason =
        random_code_patch_fallback_reason(context.request, slot.size_bytes);
    let randomization_planned = context.request.randomization == FragmentRandomization::On
        && context.request.body_length_range.max > 0;
    if randomization_planned {
        if let Some(reason) = &code_randomization_fallback_reason {
            return Err(invalid(format!(
                "S17 randomized code candidate rejected: {reason}"
            )));
        }
        if !randomized_code_artifact {
            return Err(invalid(
                "S17 randomized code candidate rejected: positive-budget request has no pair of emitted artifacts satisfying the requested ALU count, supported opcode, and fixed-slot contracts",
            ));
        }
    }
    if randomization_planned && randomized_code_artifact && !h1_prelude_initialized_inputs {
        initialize_random_code_slot_inputs(context, &mut h1)?;
    }
    // Both calls leave the slot before the producer receives its handoff.
    publish(&mut h0, context, 0)?;
    wait(&mut h1, context, 0, "old")?;
    let old_fence = fence_i(&mut h1)?;
    let old_call = call_slot(&mut h1, slot)?;
    publish(&mut h1, context, 1)?;
    wait(&mut h0, context, 1, "quiet")?;
    let second = install(&mut h0, slot, 1)?;
    publish(&mut h0, context, 2)?;
    wait(&mut h1, context, 2, "new")?;
    let new_fence = fence_i(&mut h1)?;
    let new_call = call_slot(&mut h1, slot)?;
    publish(&mut h1, context, 3)?;
    wait(&mut h0, context, 3, "consumed")?;
    let baseline = install(&mut h0, slot, 0)?;
    publish(&mut h0, context, 4)?;
    let local_restore = fence_i(&mut h0)?;
    wait(&mut h1, context, 4, "restored")?;
    let peer_restore = fence_i(&mut h1)?;
    for (version, artifact_index, stores, fence, calls, restores) in [
        (0, 0, first, old_fence, vec![old_call], false),
        (1, 1, second, new_fence, vec![new_call], false),
        (2, 0, baseline, peer_restore, Vec::new(), true),
    ] {
        let artifact = &slot.versions[artifact_index];
        let (mode, random_alu_instruction_count, randomization_fallback_reason) =
            match validate_random_code_patch_artifact(context.request, &artifact.instructions) {
                Ok(count) => (FragmentCodeVersionMode::Random, count, None),
                Err(_) => (
                    FragmentCodeVersionMode::Fixed,
                    0,
                    code_randomization_fallback_reason.clone(),
                ),
            };
        system.code_versions.push(FragmentCodeVersionRecord {
            version,
            mode,
            random_alu_instruction_count,
            randomization_planned,
            randomization_emitted: mode == FragmentCodeVersionMode::Random,
            randomization_fallback_reason,
            slot_offset: slot.byte_offset,
            size_bytes: slot.size_bytes,
            instructions: artifact.instructions.clone(),
            bytes: artifact.bytes.clone(),
            toolchain_fingerprint: artifact.toolchain_fingerprint.clone(),
            artifact_symbol: format!(
                "riscv_fragment_{}_code_v{artifact_index}",
                context.spec.instance_id
            ),
            installation_hart: 0,
            installation_ordinals: stores,
            execution_hart: 1,
            fence_i_ordinal: fence,
            calls,
            restores_baseline: restores,
        });
    }
    for site in &system.code_versions[2].installation_ordinals.clone() {
        let access = h0
            .accesses()
            .iter()
            .find(|access| access.ordinal == *site && access.write)
            .unwrap();
        restore(
            &mut system,
            0,
            *site,
            "code-baseline-store",
            Some(access.offset),
            None,
        );
    }
    restore(&mut system, 0, local_restore, "fence.i", None, None);
    restore(&mut system, 1, peer_restore, "fence.i", None, None);
    let mut pair = finish_fragment(
        context,
        "code-version-publish",
        vec![h0, h1],
        Vec::new(),
        ByteSet::new(),
    )?;
    pair.system = Some(system);
    Ok(pair)
}

fn pte_for(profile: &FragmentSystemProfile, page_offset: u64) -> u64 {
    (((profile.data_physical_address + page_offset) >> 12) << 10) | 0xc7
}

fn leaf_pte(context: &FragmentBuildContext<'_>) -> Result<PairFragment, FragmentValidationError> {
    let profile = context.request.execution_profile.system.as_ref().unwrap();
    let vm = profile.sv39.as_ref().unwrap();
    let old = pte_for(profile, vm.old_page_offset);
    let new = pte_for(profile, vm.new_page_offset);
    let mut system = record(context)?;
    let mut h0 = emitter_for(0, context);
    let mut h1 = emitter_for(1, context);
    let r = h1.registers;
    store_s18_translation_page_payload(context, &mut h0, vm.old_page_offset, 11, 0)?;
    store_s18_translation_page_payload(context, &mut h0, vm.new_page_offset, 22, 1)?;
    store_constant(&mut h0, vm.leaf_pte_offset, 8, old)?;
    super::ready(&mut h0, context)?;
    super::ready(&mut h1, context)?;
    emit_system_alu_prelude(context, &mut h0)?;
    emit_system_alu_prelude(context, &mut h1)?;
    sfence_all(&mut h0)?;
    sfence_all(&mut h1)?;
    absolute_access(
        &mut h1,
        &mut system,
        vm.test_virtual_address,
        vm.old_page_offset,
        8,
        r.result,
        false,
        false,
    )?;
    emit_system_postload_alu_slot(
        context,
        &mut h1,
        r.result,
        S18_OLD_PAGE_POSTLOAD_SPAN_ID,
    )?;
    publish(&mut h1, context, 0)?;
    wait(&mut h0, context, 0, "quiet")?;
    store_constant(&mut h0, vm.leaf_pte_offset, 8, new)?;
    publish(&mut h0, context, 1)?;
    wait(&mut h1, context, 1, "new")?;
    h1.li(r.address, vm.test_virtual_address, None)
        .map_err(emit_error)?;
    h1.helper(&format!("sfence.vma x{}, x0", r.address))
        .map_err(emit_error)?;
    absolute_access(
        &mut h1,
        &mut system,
        vm.test_virtual_address,
        vm.new_page_offset,
        8,
        r.accumulator,
        false,
        false,
    )?;
    emit_system_postload_alu_slot(
        context,
        &mut h1,
        r.accumulator,
        S18_NEW_PAGE_POSTLOAD_SPAN_ID,
    )?;
    publish(&mut h1, context, 2)?;
    wait(&mut h0, context, 2, "consumed")?;
    let restored = store_constant(&mut h0, vm.leaf_pte_offset, 8, old)?;
    restore(
        &mut system,
        0,
        restored,
        "leaf-pte-baseline-store",
        Some(vm.leaf_pte_offset),
        Some(old),
    );
    publish(&mut h0, context, 3)?;
    let local = sfence_all(&mut h0)?;
    wait(&mut h1, context, 3, "restored")?;
    let peer = sfence_all(&mut h1)?;
    restore(&mut system, 0, local, "sfence.vma-all", None, None);
    restore(&mut system, 1, peer, "sfence.vma-all", None, None);
    absolute_access(
        &mut h1,
        &mut system,
        vm.test_virtual_address,
        vm.old_page_offset,
        8,
        r.value,
        false,
        false,
    )?;
    emit_system_postload_alu_slot(
        context,
        &mut h1,
        r.value,
        S18_RESTORED_PAGE_POSTLOAD_SPAN_ID,
    )?;
    let mut pair = finish_fragment(
        context,
        "leaf-pte-publish",
        vec![h0, h1],
        Vec::new(),
        ByteSet::new(),
    )?;
    pair.system = Some(system);
    Ok(pair)
}

fn expected_fault(
    context: &FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    let profile = context.request.execution_profile.system.as_ref().unwrap();
    let vm = profile.sv39.as_ref().unwrap();
    let parent = vm.parent_pte_offset.unwrap();
    let good = ((vm.next_table_physical_address.unwrap() >> 12) << 10) | 1;
    // Exercise both architecturally reserved non-leaf status bits without
    // changing the fixed EXPECTED_TRAP contract. The canonical builder is
    // replayed from this descriptor seed by `validate_pair`, so this is a
    // reproducible input-domain choice rather than a caller-supplied bypass.
    // A=1 and D=1 are both invalid on a non-leaf PTE and must fault before
    // the target load can update its destination.
    let reserved_nonleaf_bit =
        if context.randomization_enabled() && context.spec.rng_scheme.uses_isolated_v3_behavior() {
            let mut pte_rng =
                context.rng_for_slot_compatible(0, 0x5359_5354_5054_4542, 0, 0x5359_5354_5054_4542);
            if pte_rng.next_u64() & 1 == 0 {
                0x40 // A
            } else {
                0x80 // D
            }
        } else {
            0x40
        };
    let bad = good | reserved_nonleaf_bit;
    let mut system = record(context)?;
    let mut h0 = emitter_for(0, context);
    let mut h1 = emitter_for(1, context);
    let r = h1.registers;
    store_constant(&mut h0, vm.old_page_offset, 8, 11)?;
    store_constant(&mut h0, parent, 8, bad)?;
    super::ready(&mut h0, context)?;
    super::ready(&mut h1, context)?;
    emit_system_alu_prelude(context, &mut h0)?;
    emit_system_alu_prelude(context, &mut h1)?;
    sfence_all(&mut h0)?;
    sfence_all(&mut h1)?;
    let value_producer_ordinal = match emit_s19_fault_value_producer(context, &mut h1)? {
        Some(ordinal) => Some(ordinal),
        None => {
            h1.li(r.result, (-77i64) as u64, None)
                .map_err(emit_error)?;
            None
        }
    };
    let mut pre_fault_values = RegisterValues::new_with_xlen(context.request.xlen);
    for (ordinal, instruction) in h1
        .instructions()
        .iter()
        .filter(|instruction| crate::fragments::is_traceable(instruction))
        .enumerate()
    {
        pre_fault_values.advance_at(instruction, ordinal);
    }
    let Value::Constant(preserved_value) = pre_fault_values.0[r.result as usize] else {
        return Err(invalid(
            "S19 expected-fault destination has no exact sealed pre-fault value",
        ));
    };
    let fault = absolute_access(
        &mut h1,
        &mut system,
        vm.fault_virtual_address.unwrap(),
        vm.old_page_offset,
        8,
        r.result,
        false,
        true,
    )?;
    h1.mark_expected_trap(fault, r.result, preserved_value)
        .map_err(emit_error)?;
    let post = h1.traceable_count();
    h1.alu_imm("addi", r.accumulator, r.result, 200)
        .map_err(emit_error)?;
    let post_value = match context.request.xlen {
        XLen::X32 => u64::from((preserved_value as u32).wrapping_add(200)),
        XLen::X64 => preserved_value.wrapping_add(200),
    };
    system.expected_traps.push(FragmentExpectedTrapRecord {
        hart_id: 1,
        instruction_ordinal: fault,
        cause: 13,
        tval: vm.fault_virtual_address.unwrap(),
        instruction_bytes: 4,
        destination_register: r.result,
        old_value: preserved_value as i64,
        value_producer_ordinal,
        resume_ordinal: post,
        post_ordinal: post,
        post_register: r.accumulator,
        post_value: post_value as i64,
    });
    // The fixed addi above is the handler-resume witness recorded by the
    // trap contract. Keep that exact post point intact, then consume its
    // deterministic result through an optional normal GPR RandomBody chain
    // before this hart publishes that recovery completed.
    h1.with_scene_span(EXPECTED_PAGE_FAULT_RECOVERY_SPAN_ID, |emitter| {
        emit_system_recovery_alu_slot(context, emitter, r.accumulator)
    })?;
    publish(&mut h1, context, 0)?;
    wait(&mut h0, context, 0, "handled")?;
    let restored = store_constant(&mut h0, parent, 8, good)?;
    restore(
        &mut system,
        0,
        restored,
        "parent-pte-baseline-store",
        Some(parent),
        Some(good),
    );
    publish(&mut h0, context, 1)?;
    let local = sfence_all(&mut h0)?;
    wait(&mut h1, context, 1, "restored")?;
    let peer = sfence_all(&mut h1)?;
    restore(&mut system, 0, local, "sfence.vma-all", None, None);
    restore(&mut system, 1, peer, "sfence.vma-all", None, None);
    absolute_access(
        &mut h1,
        &mut system,
        vm.fault_virtual_address.unwrap(),
        vm.old_page_offset,
        8,
        r.value,
        false,
        false,
    )?;
    emit_system_postload_alu_slot(
        context,
        &mut h1,
        r.value,
        S19_RESTORED_PAGE_POSTLOAD_SPAN_ID,
    )?;
    let mut pair = finish_fragment(
        context,
        "expected-page-fault",
        vec![h0, h1],
        Vec::new(),
        ByteSet::new(),
    )?;
    pair.system = Some(system);
    Ok(pair)
}

/// Exact canonical replay rejects missing fences, wrong invalidation ranges,
/// concurrent code overwrite, forged alias footprints or moved restoration.
/// It never uses a DUT value to manufacture a certificate.
pub(crate) fn validate_pair(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    if !is_system_variant(&fragment.variant) {
        if fragment.system.is_some() {
            return Err(invalid(
                "non-system fragment carries undeclared system identities",
            ));
        }
        return Ok(());
    }
    let system = fragment
        .system
        .as_ref()
        .ok_or_else(|| invalid("system fragment lacks its replayable manifest"))?;
    let spec: FragmentSpec = serde_json::from_str(&system.descriptor_json)
        .map_err(|error| invalid(error.to_string()))?;
    if spec.instance_id != fragment.instance_id
        || spec.kind != fragment.kind
        || spec.variant != fragment.variant
    {
        return Err(invalid(
            "system descriptor differs from its fragment identity",
        ));
    }
    let shell: std::collections::BTreeSet<_> = fragment
        .ready_words
        .into_iter()
        .chain(fragment.done_words)
        .collect();
    let mut bases = vec![
        request.layout.private_region(0).0,
        request.layout.private_region(1).0,
    ];
    if spec.layout_policy == LayoutPolicy::Exchangeable {
        bases.swap(0, 1);
    }
    let shape = VARIANTS
        .iter()
        .find(|shape| shape.name == spec.variant)
        .unwrap();
    let mut context = FragmentBuildContext {
        request,
        spec: &spec,
        label_stem: format!(".Lfrag{}", spec.instance_id),
        registers: request.registers,
        private_bases: bases,
        private_size: request.layout.private_size,
        shared_rw_base: request.layout.shared_rw_base,
        shared_rw_size: super::required_shared_bytes(shape, request)
            .ok_or_else(|| invalid("system shape has no shared-window requirement"))?
            .max(8),
        control_words: fragment
            .control_words
            .iter()
            .filter(|word| !shell.contains(word))
            .copied()
            .collect(),
        ready_words: fragment.ready_words,
        done_words: fragment.done_words,
        control_base: request.layout.control_base,
        rounds: spec.rounds,
        width_bytes: spec
            .access_widths
            .get((spec.seed % spec.access_widths.len().max(1) as u64) as usize)
            .copied()
            .unwrap_or(0),
        stride_bytes: spec.stride_bytes,
        random_streams: std::cell::RefCell::new(Vec::new()),
    };
    context.validate()?;
    let expected = build(&mut context)?;
    if *fragment != expected {
        return Err(invalid(
            "system code, full physical effects, version identities, trap continuation or restoration differ from the admitted skeleton",
        ));
    }
    validate_sealed_s18_page_payload_chain(fragment, request, &spec)?;
    validate_sealed_s17_randomized_code_dataflow(fragment, request, &spec)?;
    validate_sealed_environment_restoration(fragment, request)?;
    Ok(())
}

/// The S17 installed-code producer/consumer contract is a V22 addition to the
/// sealed replay path. Later isolated schemes inherit it. Persisted older
/// descriptors continue to use their historical validation behavior, while
/// V22+ only claims the randomized relation when code-patch capability and a
/// positive, constructible code budget are both present.
fn s17_randomized_code_dataflow_enabled(
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> bool {
    if !spec.rng_scheme.uses_isolated_v22_or_later_behavior()
        || !request.capabilities.code_patch
        || request.randomization != FragmentRandomization::On
        || request.body_length_range.max == 0
    {
        return false;
    }
    request
        .execution_profile
        .system
        .as_ref()
        .and_then(|profile| profile.code_slot.as_ref())
        .is_some_and(|slot| {
            random_code_patch_fallback_reason(request, slot.size_bytes).is_none()
        })
}

/// Independently reconstruct the S17 producer -> installed randomized code ->
/// ordinary consumer relation from the sealed source stream and the actual
/// assembler artifact bytes. The code body itself is dormant in source PC
/// ranges, so its typed source is checked as an explicit binary GPR chain and
/// every installed word is replayed from the live store-source version.
fn validate_sealed_s17_randomized_code_dataflow(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> Result<(), FragmentValidationError> {
    if fragment.variant != "code-version-publish"
        || !spec.rng_scheme.uses_isolated_v22_or_later_behavior()
    {
        return Ok(());
    }
    let system = fragment
        .system
        .as_ref()
        .ok_or_else(|| invalid("S17 V22 replay has no sealed code-version record"))?;
    let code_versions = request
        .execution_profile
        .system
        .as_ref()
        .and_then(|profile| profile.code_slot.as_ref())
        .ok_or_else(|| invalid("S17 V22 replay has no bound executable slot"))?;
    let enabled = s17_randomized_code_dataflow_enabled(request, spec);
    let has_random_evidence = system.code_versions.iter().any(|version| {
        version.mode == FragmentCodeVersionMode::Random
            || version.random_alu_instruction_count != 0
            || version.randomization_planned
            || version.randomization_emitted
    });
    if !enabled {
        if has_random_evidence {
            return Err(invalid(
                "S17 V22 off/zero-budget/unsupported code capsule carries randomized-code evidence",
            ));
        }
        return Ok(());
    }

    if fragment.code.len() != 2
        || fragment.seals.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.local_accesses.len() != 2
    {
        return Err(invalid(
            "S17 V22 replay needs two complete sealed source streams",
        ));
    }
    if code_versions.versions.len() != 2
        || code_versions.versions[0].bytes.len() != code_versions.size_bytes as usize
        || code_versions.versions[1].bytes.len() != code_versions.size_bytes as usize
        || code_versions.versions[0].bytes == code_versions.versions[1].bytes
        || !valid_code_slot_size(code_versions.size_bytes)
    {
        return Err(invalid(
            "S17 V22 randomized artifacts do not describe two distinct complete fixed-size versions",
        ));
    }
    let records = &system.code_versions;
    if records.len() != 3 {
        return Err(invalid(
            "S17 V22 sealed stream must record old, new, and restored code versions",
        ));
    }
    let record_for = |version| {
        let matches = records
            .iter()
            .filter(|record| record.version == version)
            .collect::<Vec<_>>();
        if matches.len() == 1 {
            Some(matches[0])
        } else {
            None
        }
    };
    let old = record_for(0).ok_or_else(|| invalid("S17 V22 old version record is not unique"))?;
    let new = record_for(1).ok_or_else(|| invalid("S17 V22 new version record is not unique"))?;
    let baseline =
        record_for(2).ok_or_else(|| invalid("S17 V22 baseline record is not unique"))?;
    let expected_records = [
        (old, 0usize, false),
        (new, 1usize, false),
        (baseline, 0usize, true),
    ];
    for (record, artifact_index, restores_baseline) in expected_records {
        let artifact = &code_versions.versions[artifact_index];
        let random_count = validate_random_code_patch_artifact(request, &artifact.instructions)
            .map_err(invalid)?;
        if record.mode != FragmentCodeVersionMode::Random
            || record.random_alu_instruction_count != random_count
            || !record.randomization_planned
            || !record.randomization_emitted
            || record.randomization_fallback_reason.is_some()
            || record.slot_offset != code_versions.byte_offset
            || record.size_bytes != code_versions.size_bytes
            || record.instructions != artifact.instructions
            || record.bytes != artifact.bytes
            || record.toolchain_fingerprint != artifact.toolchain_fingerprint
            || record.installation_hart != 0
            || record.execution_hart != 1
            || record.restores_baseline != restores_baseline
            || record.artifact_symbol
                != format!(
                    "riscv_fragment_{}_code_v{artifact_index}",
                    spec.instance_id
                )
        {
            return Err(invalid(
                "S17 V22 code-version record differs from its request-bound randomized artifact",
            ));
        }
    }
    if old.calls.len() != 1
        || new.calls.len() != 1
        || !baseline.calls.is_empty()
        || baseline.installation_ordinals.len() != (code_versions.size_bytes / 4) as usize
    {
        return Err(invalid(
            "S17 V22 code versions do not have the fixed two-call and baseline-restore shape",
        ));
    }

    let traceable: [Vec<_>; 2] = std::array::from_fn(|hart| {
        fragment.code[hart]
            .iter()
            .filter(|instruction| crate::fragments::is_traceable(instruction))
            .collect()
    });
    if (0..2).any(|hart| {
        traceable[hart].len() != fragment.seals[hart].end
            || fragment.instruction_roles[hart].len() != fragment.seals[hart].end
            || fragment.seals[hart].init_end > fragment.seals[hart].body_start
            || fragment.seals[hart].body_start > fragment.seals[hart].body_end
            || fragment.seals[hart].body_end > fragment.seals[hart].end
    }) {
        return Err(invalid("S17 V22 replay has invalid sealed instruction boundaries"));
    }

    let registers = request.registers;
    let slot_end = code_versions
        .byte_offset
        .checked_add(u64::from(code_versions.size_bytes))
        .ok_or_else(|| invalid("S17 V22 executable slot range overflows"))?;
    let mut expected_install_stores = std::collections::BTreeMap::<usize, (u64, u32)>::new();
    for (record, artifact_index) in [(old, 0usize), (new, 1usize), (baseline, 0usize)] {
        let artifact = &code_versions.versions[artifact_index];
        let word_count = artifact.bytes.len() / 4;
        if artifact.bytes.len() % 4 != 0
            || record.installation_ordinals.len() != word_count
            || record.installation_ordinals.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(invalid(
                "S17 V22 installation ordinals do not cover each artifact word in order",
            ));
        }
        for (index, ordinal) in record.installation_ordinals.iter().copied().enumerate() {
            let start = index
                .checked_mul(4)
                .ok_or_else(|| invalid("S17 V22 artifact word index overflows"))?;
            let bytes = artifact
                .bytes
                .get(start..start + 4)
                .ok_or_else(|| invalid("S17 V22 artifact word escapes its byte image"))?;
            let word = u32::from_le_bytes(
                bytes
                    .try_into()
                    .map_err(|_| invalid("S17 V22 artifact word has an invalid width"))?,
            );
            let offset = code_versions
                .byte_offset
                .checked_add(start as u64)
                .ok_or_else(|| invalid("S17 V22 artifact address overflows"))?;
            if expected_install_stores
                .insert(ordinal, (offset, word))
                .is_some()
            {
                return Err(invalid(
                    "S17 V22 code-version installation ordinals overlap",
                ));
            }
        }
    }
    if old.installation_ordinals.last().copied()
        >= new.installation_ordinals.first().copied()
        || new.installation_ordinals.last().copied()
            >= baseline.installation_ordinals.first().copied()
        || old.installation_ordinals.last().is_none()
        || new.installation_ordinals.last().is_none()
        || baseline.installation_ordinals.last().is_none()
        || old.installation_ordinals.last().copied().unwrap_or(usize::MAX)
            >= fragment.seals[0].init_end
        || baseline.installation_ordinals.last().copied().unwrap_or(usize::MAX)
            >= fragment.seals[0].body_end
    {
        return Err(invalid(
            "S17 V22 old/new/baseline installations are not sealed in protocol order",
        ));
    }

    for hart in 0..2 {
        for access in fragment.local_accesses[hart]
            .iter()
            .filter(|access| access.write && !access.poll)
        {
            if access.dynamic.is_some() {
                return Err(invalid(
                    "S17 V22 cannot prove a dynamic store disjoint from executable code bytes",
                ));
            }
            let access_end = access
                .offset
                .checked_add(u64::from(access.width_bytes))
                .ok_or_else(|| invalid("S17 V22 architectural store range overflows"))?;
            if access.offset < slot_end && code_versions.byte_offset < access_end {
                if hart != 0 || !expected_install_stores.contains_key(&access.ordinal) {
                    return Err(invalid(
                        "S17 V22 executable bytes have an undeclared architectural writer",
                    ));
                }
            }
        }
    }

    let mut install_state = RegisterValues::new();
    for (ordinal, instruction) in traceable[0].iter().copied().enumerate() {
        if let Some((expected_offset, expected_word)) = expected_install_stores.get(&ordinal) {
            let matching_accesses = fragment.local_accesses[0]
                .iter()
                .filter(|access| access.ordinal == ordinal)
                .collect::<Vec<_>>();
            let sources = instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<Vec<_>>();
            let [data_register] = sources.as_slice() else {
                return Err(invalid("S17 V22 installed word has no unique GPR source"));
            };
            if instruction_mnemonic(instruction) != "sw"
                || instruction.memory_operands().len() != 1
                || instruction.memory_operands()[0].access
                    != (RuntimeMemoryAccess::Fixed { bytes: 4 })
                || matching_accesses.len() != 1
                || matching_accesses[0].offset != *expected_offset
                || matching_accesses[0].width_bytes != 4
                || !matching_accesses[0].write
                || matching_accesses[0].poll
                || matching_accesses[0].dynamic.is_some()
                || install_state.memory_address(instruction) != Some(*expected_offset)
                || install_state.knowledge(*data_register)
                    != RegisterKnowledge::DeterministicUnknown
                || !matches!(
                    install_state.0[*data_register as usize],
                    Value::Constant(value) if value as u32 == *expected_word
                )
                || fragment.instruction_roles[0][ordinal]
                    != FragmentInstructionRole::RequiredStep
            {
                return Err(invalid(
                    "S17 V22 installed code word differs from the artifact's live store source or physical byte range",
                ));
            }
        }
        install_state.advance_at(instruction, ordinal);
    }

    let decode = if request.xlen == XLen::X64 {
        IsaDecodeContext::RV64
    } else {
        IsaDecodeContext::RV32
    };
    for (artifact_index, record) in [(0usize, old), (1usize, new)] {
        let artifact = &code_versions.versions[artifact_index];
        let active_count = validate_random_code_patch_artifact(request, &artifact.instructions)
            .map_err(invalid)?;
        let typed = artifact
            .instructions
            .iter()
            .map(|source| {
                RiscvInstruction::decode_asm_with_context(source, decode)
                    .map_err(|error| invalid(error.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (step, instruction) in typed.iter().take(active_count).enumerate() {
            let destinations = instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Destination
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<Vec<_>>();
            let sources = instruction
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<std::collections::BTreeSet<_>>();
            let has_required_inputs = if step == 0 {
                sources == [registers.value, registers.accumulator]
                    .into_iter()
                    .collect()
            } else {
                sources.contains(&registers.result)
                    && (sources.contains(&registers.value)
                        || sources.contains(&registers.accumulator))
            };
            if destinations != [registers.result]
                || !has_required_inputs
                || !instruction.memory_operands().is_empty()
                || instruction.instruction_metadata().is_none_or(|metadata| {
                    metadata.has_control_flow()
                        || metadata.reads_csr()
                        || metadata.writes_csr()
                        || metadata.touches_floating_point()
                        || metadata.touches_vector_registers()
                })
            {
                return Err(invalid(format!(
                    "S17 V22 artifact {artifact_index} step {step} breaks its binary GPR producer chain"
                )));
            }
        }
        if typed
            .last()
            .is_none_or(|instruction| {
                instruction.to_string() != format!("jalr x0, 0(x{})", registers.scratch)
            })
        {
            return Err(invalid(
                "S17 V22 randomized code does not end with its fixed permanent-register return",
            ));
        }
        if record.random_alu_instruction_count != active_count {
            return Err(invalid(
                "S17 V22 code manifest reports a different randomized ALU body length",
            ));
        }
    }

    let calls = [(&old.calls[0], old), (&new.calls[0], new)];
    let mut execution_state = RegisterValues::new();
    let mut latest_writer = [None::<usize>; 32];
    let mut call_index = 0usize;
    let mut initial_value_writer = None;
    for ordinal in 0..traceable[1].len() {
        if call_index < calls.len() && calls[call_index].0.call_ordinal == ordinal {
            let (call, record) = calls[call_index];
            let instruction = traceable[1][ordinal];
            let active_index = call_index;
            let value_writer = latest_writer[registers.value as usize];
            let accumulator_writer = latest_writer[registers.accumulator as usize];
            let producer_versions_match = if active_index == 0 {
                initial_value_writer = value_writer;
                value_writer.is_some() && accumulator_writer.is_some()
            } else {
                value_writer == initial_value_writer
                    && accumulator_writer == Some(calls[0].0.resume_ordinal)
            };
            if call.hart_id != 1
                || call.return_register != registers.scratch
                || call.result_register != registers.result
                || call.resume_ordinal != ordinal + 1
                || record.execution_hart != 1
                || record.fence_i_ordinal >= ordinal
                || instruction_mnemonic(instruction) != "jalr"
                || instruction.to_string()
                    != format!("jalr x{}, 0(x{})", registers.scratch, registers.address)
                || execution_state.0[registers.address as usize]
                    != Value::Address(code_versions.byte_offset)
                || execution_state.knowledge(registers.value)
                    != RegisterKnowledge::DeterministicUnknown
                || execution_state.knowledge(registers.accumulator)
                    != RegisterKnowledge::DeterministicUnknown
                || !producer_versions_match
            {
                return Err(invalid(
                    "S17 V22 code call is not preceded by its deterministic input producer, fence, and bound slot address",
                ));
            }
            let artifact = &code_versions.versions[active_index];
            let code_count = validate_random_code_patch_artifact(request, &artifact.instructions)
                .map_err(invalid)?;
            let typed = artifact
                .instructions
                .iter()
                .map(|source| RiscvInstruction::decode_asm_with_context(source, decode))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| invalid(error.to_string()))?;
            if typed
                .iter()
                .take(code_count)
                .any(|instruction| instruction.register_operands().iter().any(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                        && execution_state.knowledge(operand.register.physical_number)
                            != RegisterKnowledge::DeterministicUnknown
                        && operand.register.physical_number != registers.result
                }))
            {
                return Err(invalid(
                    "S17 V22 code body consumes an uninitialized or nondeterministic producer register",
                ));
            }
            if fragment.instruction_roles[1][ordinal]
                != FragmentInstructionRole::RequiredStep
            {
                return Err(invalid("S17 V22 installed-code call is not a required normal step"));
            }
            if record.fence_i_ordinal >= ordinal
                || instruction_mnemonic(traceable[1][record.fence_i_ordinal]) != "fence.i"
                || fragment.instruction_roles[1][record.fence_i_ordinal]
                    != FragmentInstructionRole::RequiredStep
            {
                return Err(invalid(
                    "S17 V22 call is not preceded by its required local instruction-fetch synchronization",
                ));
            }
            let consumer = traceable[1]
                .get(call.resume_ordinal)
                .ok_or_else(|| invalid("S17 V22 code call has no ordinary result consumer"))?;
            if consumer.to_string()
                != format!(
                    "addi x{}, x{}, 1",
                    registers.accumulator, registers.result
                )
                || fragment.instruction_roles[1][call.resume_ordinal]
                    != FragmentInstructionRole::RequiredStep
            {
                return Err(invalid(
                    "S17 V22 installed-code result is not consumed by the fixed ordinary GPR continuation",
                ));
            }
            execution_state.advance_at(instruction, ordinal);
            execution_state.mark_deterministic_unknown(registers.result);
            latest_writer[registers.result as usize] = Some(ordinal);
            let consumer_sources = consumer
                .register_operands()
                .into_iter()
                .filter(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .collect::<Vec<_>>();
            if consumer_sources.as_slice() != [registers.result]
                || latest_writer[registers.result as usize] != Some(ordinal)
            {
                return Err(invalid(
                    "S17 V22 continuation does not consume the exact installed-code result version",
                ));
            }
            call_index += 1;
            continue;
        }
        let instruction = traceable[1][ordinal];
        for operand in instruction.register_operands().into_iter().filter(|operand| {
            operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == RegisterBank::Integer
        }) {
            if operand.register.physical_number != 0 {
                latest_writer[operand.register.physical_number as usize] = Some(ordinal);
            }
        }
        execution_state.advance_at(instruction, ordinal);
    }
    if call_index != calls.len()
        || latest_writer[registers.accumulator as usize]
            != new.calls.first().map(|call| call.resume_ordinal)
    {
        return Err(invalid(
            "S17 V22 sealed code execution missed a result-consumer phase",
        ));
    }
    Ok(())
}

/// Independently replay the final typed S18 stream to prove that V20's
/// ordinary INIT producer writes both mapped backing pages, that the sealed
/// leaf PTE versions map the translated loads to those exact pages, and that
/// every resulting load version reaches its existing GPR consumer.
fn validate_sealed_s18_page_payload_chain(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    spec: &FragmentSpec,
) -> Result<(), FragmentValidationError> {
    if fragment.variant != "leaf-pte-publish" {
        return Ok(());
    }
    let enabled = s18_page_payload_producer_enabled(request, spec);
    let span_ids = [
        S18_OLD_PAGE_PAYLOAD_SPAN_ID,
        S18_NEW_PAGE_PAYLOAD_SPAN_ID,
    ];
    if fragment.scene_spans.len() != 2 {
        return Err(invalid(
            "S18 page-payload replay requires two sealed per-hart span tables",
        ));
    }
    let found_spans = fragment.scene_spans[0]
        .iter()
        .filter(|span| span_ids.contains(&span.slot_id.as_str()))
        .collect::<Vec<_>>();
    if !enabled {
        if !found_spans.is_empty() {
            return Err(invalid(
                "S18 off/zero-budget/unsupported descriptor emitted V20 page-payload producer evidence",
            ));
        }
        return Ok(());
    }
    if fragment.code.len() != 2
        || fragment.seals.len() != 2
        || fragment.scene_spans.len() != 2
        || fragment.instruction_roles.len() != 2
        || fragment.local_accesses.len() != 2
        || found_spans.len() != 2
    {
        return Err(invalid(
            "S18 V20 page-payload evidence lacks two complete sealed hart streams or producer spans",
        ));
    }
    let system_profile = request
        .execution_profile
        .system
        .as_ref()
        .ok_or_else(|| invalid("S18 V20 payload replay has no system profile"))?;
    let vm = system_profile
        .sv39
        .as_ref()
        .ok_or_else(|| invalid("S18 V20 payload replay has no Sv39 profile"))?;
    let registers = request.registers;
    let old_pte = pte_for(system_profile, vm.old_page_offset);
    let new_pte = pte_for(system_profile, vm.new_page_offset);
    let expected_payloads = [
        (S18_OLD_PAGE_PAYLOAD_SPAN_ID, vm.old_page_offset),
        (S18_NEW_PAGE_PAYLOAD_SPAN_ID, vm.new_page_offset),
    ];
    let traceable: [Vec<_>; 2] = std::array::from_fn(|hart| {
        fragment.code[hart]
            .iter()
            .filter(|instruction| crate::fragments::is_traceable(instruction))
            .collect()
    });
    if (0..2).any(|hart| {
        traceable[hart].len() != fragment.seals[hart].end
            || fragment.instruction_roles[hart].len() != fragment.seals[hart].end
            || fragment.seals[hart].init_end > fragment.seals[hart].body_start
            || fragment.seals[hart].body_start > fragment.seals[hart].body_end
            || fragment.seals[hart].body_end > fragment.seals[hart].end
    }) {
        return Err(invalid("S18 V20 payload replay has invalid sealed instruction boundaries"));
    }

    let candidates = s18_page_payload_operations(request, spec)
        .into_iter()
        .map(|(operation, _)| operation)
        .collect::<std::collections::BTreeSet<_>>();
    let mut payload_by_offset = std::collections::BTreeMap::<u64, u64>::new();
    for (span_id, byte_offset) in expected_payloads {
        let mut h0_values = RegisterValues::new();
        let mut h0_latest_writer = [None::<usize>; 32];
        let spans = fragment.scene_spans[0]
            .iter()
            .filter(|span| span.slot_id == span_id)
            .collect::<Vec<_>>();
        let [span] = spans.as_slice() else {
            return Err(invalid(format!(
                "S18 V20 expected one `{span_id}` INIT producer span"
            )));
        };
        let store_ordinal = span
            .end_ordinal
            .checked_sub(1)
            .ok_or_else(|| invalid("S18 V20 page-payload span is empty"))?;
        let seal = &fragment.seals[0];
        if span.first_ordinal >= store_ordinal
            || store_ordinal >= seal.init_end
            || span.end_ordinal > seal.init_end
            || span.end_ordinal > seal.end
        {
            return Err(invalid(
                "S18 V20 page-payload producer is outside INIT or lacks its terminal store",
            ));
        }
        let page_stores = fragment.local_accesses[0]
            .iter()
            .filter(|access| {
                access.offset == byte_offset
                    && access.width_bytes == 8
                    && access.write
                    && !access.poll
                    && access.dynamic.is_none()
            })
            .collect::<Vec<_>>();
        if page_stores.len() != 1 || page_stores[0].ordinal != store_ordinal {
            return Err(invalid(
                "S18 V20 mapped page does not retain one unique INIT producer store through its translated read",
            ));
        }
        let payload_end = byte_offset
            .checked_add(8)
            .ok_or_else(|| invalid("S18 V20 page-payload range overflows"))?;
        for hart in 0..2 {
            for access in fragment.local_accesses[hart]
                .iter()
                .filter(|access| access.write && !access.poll)
            {
                if access.dynamic.is_some() {
                    return Err(invalid(
                        "S18 V20 cannot prove a dynamic write disjoint from mapped page payload",
                    ));
                }
                let access_end = access
                    .offset
                    .checked_add(u64::from(access.width_bytes))
                    .ok_or_else(|| invalid("S18 V20 write range overflows"))?;
                if access.offset < payload_end && byte_offset < access_end {
                    let is_payload_store = hart == 0
                        && access.ordinal == store_ordinal
                        && access.offset == byte_offset
                        && access.width_bytes == 8;
                    if !is_payload_store {
                        return Err(invalid(
                            "S18 V20 mapped page payload has another overlapping architectural writer",
                        ));
                    }
                }
            }
        }
        for ordinal in span.first_ordinal..span.end_ordinal {
            if fragment.instruction_roles[0][ordinal] != FragmentInstructionRole::RequiredStep {
                return Err(invalid(
                    "S18 V20 INIT page-payload instructions are not required normal steps",
                ));
            }
        }
        let store = traceable[0]
            .get(store_ordinal)
            .ok_or_else(|| invalid("S18 V20 page-payload store is outside the typed stream"))?;
        let memory = store.memory_operands();
        let [memory] = memory.as_slice() else {
            return Err(invalid(
                "S18 V20 page-payload terminal instruction is not one store",
            ));
        };
        if instruction_mnemonic(store) != "sd"
            || memory.access != (RuntimeMemoryAccess::Fixed { bytes: 8 })
            || memory.index_register.is_some()
            || memory.fixed_base.is_some()
        {
            return Err(invalid(
                "S18 V20 page-payload store differs from the sealed page object or width",
            ));
        }
        let matching_accesses = fragment.local_accesses[0]
            .iter()
            .filter(|access| access.ordinal == store_ordinal)
            .collect::<Vec<_>>();
        if matching_accesses.len() != 1
            || matching_accesses[0].offset != byte_offset
            || matching_accesses[0].width_bytes != 8
            || !matching_accesses[0].write
            || matching_accesses[0].poll
            || matching_accesses[0].dynamic.is_some()
        {
            return Err(invalid(
                "S18 V20 page-payload store differs from its final typed physical access",
            ));
        }

        let mut producer_ordinals = Vec::new();
        let mut store_payload = None;
        for ordinal in 0..traceable[0].len() {
            let instruction = traceable[0][ordinal];
            if ordinal == store_ordinal {
                let data_sources = instruction
                    .register_operands()
                    .into_iter()
                    .filter(|operand| {
                        operand.usage == RuntimeOperandUsage::Source
                            && operand.register.bank == RegisterBank::Integer
                    })
                    .map(|operand| operand.register.physical_number)
                    .collect::<Vec<_>>();
                let [data_register] = data_sources.as_slice() else {
                    return Err(invalid(
                        "S18 V20 page-payload store has no unique GPR data version",
                    ));
                };
                if *data_register != registers.value
                    || h0_latest_writer[*data_register as usize] != producer_ordinals.last().copied()
                    || h0_values.memory_address(store) != Some(byte_offset)
                    || h0_values.knowledge(*data_register)
                        != RegisterKnowledge::DeterministicUnknown
                {
                    return Err(invalid(
                        "S18 V20 page-payload store does not consume the ALU producer's live GPR version",
                    ));
                }
                if let Value::Constant(value) = h0_values.0[*data_register as usize] {
                    store_payload = Some(value);
                }
            }
            if ordinal >= span.first_ordinal && ordinal < span.end_ordinal {
                let mnemonic = instruction_mnemonic(instruction);
                let destinations = instruction
                    .register_operands()
                    .into_iter()
                    .filter(|operand| {
                        operand.usage == RuntimeOperandUsage::Destination
                            && operand.register.bank == RegisterBank::Integer
                    })
                    .map(|operand| operand.register.physical_number)
                    .collect::<Vec<_>>();
                if destinations.contains(&registers.value)
                    && candidates.contains(mnemonic.as_str())
                {
                    let sources = instruction
                        .register_operands()
                        .into_iter()
                        .filter(|operand| {
                            operand.usage == RuntimeOperandUsage::Source
                                && operand.register.bank == RegisterBank::Integer
                        })
                        .map(|operand| operand.register.physical_number)
                        .collect::<std::collections::BTreeSet<_>>();
                    let previous_value_version = producer_ordinals.last().copied();
                    producer_ordinals.push(ordinal);
                    if !sources.contains(&registers.value)
                        || previous_value_version.is_some_and(|previous| {
                            h0_latest_writer[registers.value as usize] != Some(previous)
                        })
                        || sources.iter().any(|register| {
                            h0_values.knowledge(*register)
                                != RegisterKnowledge::DeterministicUnknown
                        })
                    {
                        return Err(invalid(
                            "S18 V20 ALU producer reads an uninitialized or uncertified GPR input",
                        ));
                    }
                }
            }
            if ordinal == store_ordinal {
                break;
            }
            for operand in instruction.register_operands().into_iter().filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            }) {
                if operand.register.physical_number != 0 {
                    h0_latest_writer[operand.register.physical_number as usize] = Some(ordinal);
                }
            }
            h0_values.advance_at(instruction, ordinal);
        }
        let expected_producer_count = spec.body_length.min(4);
        if producer_ordinals.len() != expected_producer_count {
            return Err(invalid(
                "S18 V20 page-payload span does not contain the request-sized ALU producer chain",
            ));
        }
        if h0_latest_writer[registers.value as usize] != producer_ordinals.last().copied()
            || store_payload.is_none()
        {
            return Err(invalid(
                "S18 V20 page-payload producer output is not an exact deterministic store value",
            ));
        }
        payload_by_offset.insert(
            byte_offset,
            store_payload.expect("checked deterministic S18 payload"),
        );
    }

    // Reconstruct the two transient mappings and the restored baseline from
    // the actual stores' live source versions. This makes the VA-to-payload
    // link independent of the manifest's access-binding claims.
    let expected_pte_writes = [
        (vm.leaf_pte_offset, old_pte),
        (vm.leaf_pte_offset, new_pte),
        (vm.leaf_pte_offset, old_pte),
    ];
    let mut pte_writes = fragment.local_accesses[0]
        .iter()
        .filter(|access| {
            access.offset == vm.leaf_pte_offset
                && access.width_bytes == 8
                && access.write
                && !access.poll
                && access.dynamic.is_none()
        })
        .collect::<Vec<_>>();
    pte_writes.sort_by_key(|access| access.ordinal);
    if pte_writes.len() != expected_pte_writes.len() {
        return Err(invalid("S18 V20 sealed stream has an unexpected leaf-PTE write count"));
    }
    let mut values = RegisterValues::new();
    let mut store_index = 0usize;
    for (ordinal, instruction) in traceable[0].iter().copied().enumerate() {
        if let Some(access) = pte_writes.iter().find(|access| access.ordinal == ordinal) {
            let expected_value = expected_pte_writes[store_index].1;
            let data = instruction
                .register_operands()
                .into_iter()
                .find(|operand| {
                    operand.usage == RuntimeOperandUsage::Source
                        && operand.register.bank == RegisterBank::Integer
                })
                .map(|operand| operand.register.physical_number)
                .ok_or_else(|| invalid("S18 leaf-PTE store has no GPR data source"))?;
            if instruction_mnemonic(instruction) != "sd"
                || !instruction.memory_operands().iter().any(|memory| {
                    memory.access == (RuntimeMemoryAccess::Fixed { bytes: 8 })
                        && values.memory_address(instruction) == Some(access.offset)
                })
                || values.knowledge(data) != RegisterKnowledge::DeterministicUnknown
                || values.0[data as usize] != Value::Constant(expected_value)
            {
                return Err(invalid(
                    "S18 leaf-PTE mapping version differs from the independently rebuilt Sv39 physical-page target",
                ));
            }
            store_index += 1;
        }
        values.advance_at(instruction, ordinal);
    }
    if store_index != expected_pte_writes.len() {
        return Err(invalid(
            "S18 V20 sealed PTE replay missed a required mapping version",
        ));
    }

    let expected_load_offsets = [vm.old_page_offset, vm.new_page_offset, vm.old_page_offset];
    let mut translated_loads = fragment
        .system
        .as_ref()
        .into_iter()
        .flat_map(|system| &system.access_bindings)
        .filter(|binding| {
            binding.hart_id == 1
                && !binding.expected_trap
                && (binding.byte_offset == vm.old_page_offset
                    || binding.byte_offset == vm.new_page_offset)
        })
        .collect::<Vec<_>>();
    translated_loads.sort_by_key(|binding| binding.instruction_ordinal);
    if translated_loads.len() != expected_load_offsets.len() {
        return Err(invalid(
            "S18 V20 needs exactly three sealed translated payload loads",
        ));
    }
    for (index, (binding, expected_offset)) in translated_loads
        .iter()
        .zip(expected_load_offsets)
        .enumerate()
    {
        if binding.byte_offset != expected_offset
            || binding.virtual_address != vm.test_virtual_address
            || binding.instruction_ordinal < fragment.seals[1].body_start
            || binding.instruction_ordinal >= fragment.seals[1].body_end
        {
            return Err(invalid(
                "S18 translated load does not use the page version published for its protocol phase",
            ));
        }
        let ordinal = binding.instruction_ordinal;
        let load = traceable[1]
            .get(ordinal)
            .ok_or_else(|| invalid("S18 translated load is outside the final typed stream"))?;
        let memories = load.memory_operands();
        let [memory] = memories.as_slice() else {
            return Err(invalid("S18 translated payload load has no unique memory operand"));
        };
        let base = memory
            .base_register
            .as_ref()
            .filter(|base| base.register.bank == RegisterBank::Integer)
            .map(|base| base.register.physical_number)
            .ok_or_else(|| invalid("S18 translated load has no integer VA base"))?;
        let load_destination = load
            .register_operands()
            .into_iter()
            .find(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            })
            .map(|operand| operand.register.physical_number)
            .ok_or_else(|| invalid("S18 translated load has no GPR destination"))?;
        let matching_access = fragment.local_accesses[1]
            .iter()
            .filter(|access| access.ordinal == ordinal)
            .collect::<Vec<_>>();
        if instruction_mnemonic(load) != "ld"
            || memory.access != (RuntimeMemoryAccess::Fixed { bytes: 8 })
            || memory.offset_value != Some(0)
            || memory.index_register.is_some()
            || memory.fixed_base.is_some()
            || fragment.instruction_roles[1][ordinal] != FragmentInstructionRole::RequiredStep
            || matching_access.len() != 1
            || matching_access[0].offset != expected_offset
            || matching_access[0].width_bytes != 8
            || matching_access[0].write
            || matching_access[0].poll
            || matching_access[0].dynamic.is_some()
        {
            return Err(invalid(
                "S18 translated load differs from its sealed page-data byte version",
            ));
        }
        let mut load_state = RegisterValues::new();
        let mut latest_writer = [None::<usize>; 32];
        for prior in 0..ordinal {
            let instruction = traceable[1][prior];
            for operand in instruction.register_operands().into_iter().filter(|operand| {
                operand.usage == RuntimeOperandUsage::Destination
                    && operand.register.bank == RegisterBank::Integer
            }) {
                if operand.register.physical_number != 0 {
                    latest_writer[operand.register.physical_number as usize] = Some(prior);
                }
            }
            load_state.advance_at(instruction, prior);
        }
        if load_state.0[base as usize] != Value::Constant(binding.virtual_address) {
            return Err(invalid(
                "S18 final typed stream does not establish the bound translation VA in its load base",
            ));
        }
        if payload_by_offset.get(&expected_offset).is_none() {
            return Err(invalid(
                "S18 translated load has no deterministic INIT producer for its physical page",
            ));
        }
        let consumer_ordinal = ordinal + 1;
        latest_writer[load_destination as usize] = Some(ordinal);
        load_state.advance_at(load, ordinal);
        let consumer = traceable[1]
            .get(consumer_ordinal)
            .ok_or_else(|| invalid("S18 translated load has no following GPR consumer"))?;
        let consumer_sources = consumer
            .register_operands()
            .into_iter()
            .filter(|operand| {
                operand.usage == RuntimeOperandUsage::Source
                    && operand.register.bank == RegisterBank::Integer
            })
            .map(|operand| operand.register.physical_number)
            .collect::<std::collections::BTreeSet<_>>();
        let consumes_load_version = consumer_sources.iter().any(|source| {
            *source == load_destination && latest_writer[*source as usize] == Some(ordinal)
        });
        let consumer_mnemonic = instruction_mnemonic(consumer);
        if fragment.instruction_roles[1][consumer_ordinal] != FragmentInstructionRole::RandomBody
            || !request.alu_ops.iter().any(|operation| {
                operation == &consumer_mnemonic
                    && request.supports_instruction(operation)
                    && spec.opcode_weights.get(operation).copied().unwrap_or(1.0) > 0.0
                    && integer_alu_shape(operation, request.xlen).is_some_and(|shape| {
                        !matches!(shape, IntegerAluShape::ImmediateOnly { .. })
                    })
            })
            || !consumes_load_version
        {
            return Err(invalid(format!(
                "S18 translated payload load {index} is not consumed from its exact GPR version by the following ordinary ALU"
            )));
        }
    }
    Ok(())
}

fn instruction_mnemonic(instruction: &RiscvInstruction) -> String {
    instruction
        .to_string()
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

/// Reconstruct the declared environment restores from the sealed typed
/// instruction streams.  The builder's restoration table is useful evidence,
/// but it is not sufficient by itself: a record must point at the actual
/// store/fence, and PTE/code bytes must be the values encoded by the
/// instruction's live source register.
fn validate_sealed_environment_restoration(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    let system = fragment
        .system
        .as_ref()
        .ok_or_else(|| invalid("sealed system restore check lacks a system manifest"))?;
    let mut restore_keys = std::collections::BTreeSet::new();
    let mut pte_store_count = 0usize;
    let mut code_store_count = 0usize;
    let mut sfence_count = 0usize;
    let mut fence_i_count = 0usize;
    let mut sfence_by_hart = [0usize; 2];
    let mut fence_i_by_hart = [0usize; 2];

    for restore in &system.restoration {
        let hart = restore.hart_id as usize;
        if hart >= 2 {
            return Err(invalid(
                "system restore record refers to a hart outside the sealed pair",
            ));
        }
        let seal = fragment
            .seals
            .get(hart)
            .ok_or_else(|| invalid("system restore record has no matching hart seal"))?;
        let role = fragment
            .instruction_roles
            .get(hart)
            .and_then(|roles| roles.get(restore.instruction_ordinal));
        if !restore_keys.insert((restore.hart_id, restore.instruction_ordinal))
            || restore.instruction_ordinal < seal.body_start
            || restore.instruction_ordinal >= seal.body_end
            || role != Some(&FragmentInstructionRole::RequiredStep)
        {
            return Err(invalid(
                "system restore record is duplicated, outside the sealed BODY, or is not a required normal step",
            ));
        }
    }

    for hart in 0..2 {
        let mut values = RegisterValues::new();
        let instructions: Vec<_> = fragment.code[hart]
            .iter()
            .filter(|instruction| crate::fragments::is_traceable(instruction))
            .collect();
        for (ordinal, instruction) in instructions.into_iter().enumerate() {
            let restore = system.restoration.iter().find(|restore| {
                restore.hart_id as usize == hart && restore.instruction_ordinal == ordinal
            });
            let Some(restore) = restore else {
                values.advance_at(instruction, ordinal);
                continue;
            };
            let rendered = instruction.to_string();
            let mnemonic = rendered.split_whitespace().next().unwrap_or("");

            match restore.operation.as_str() {
            "leaf-pte-baseline-store" | "parent-pte-baseline-store" | "code-baseline-store" => {
                let expected = expected_sealed_restore_store(fragment, request, restore)?;
                let memory = instruction.memory_operands();
                let [memory] = memory.as_slice() else {
                    return Err(invalid(
                        "system restore store is not one typed architectural memory operation",
                    ));
                };
                if memory.access != (RuntimeMemoryAccess::Fixed {
                    bytes: u16::from(expected.width_bytes),
                })
                    || memory.index_register.is_some()
                    || memory.fixed_base.is_some()
                {
                    return Err(invalid(
                        "system restore store has an unexpected width or address form",
                    ));
                }
                let expected_mnemonic = match expected.width_bytes {
                    4 => "sw",
                    8 if request.xlen == XLen::X64 => "sd",
                    _ => return Err(invalid("system restore width is unsupported")),
                };
                if mnemonic != expected_mnemonic
                    || memory
                        .base_register
                        .as_ref()
                        .is_none_or(|base| base.register.bank != RegisterBank::Integer)
                    || values.memory_address(instruction) != Some(expected.byte_offset)
                {
                    return Err(invalid(
                        "system restore store's final typed address differs from its bound object",
                    ));
                }
                let matching_accesses: Vec<_> = fragment.local_accesses[hart]
                    .iter()
                    .filter(|access| access.ordinal == restore.instruction_ordinal)
                    .collect();
                if matching_accesses.len() != 1
                    || matching_accesses[0].offset != expected.byte_offset
                    || matching_accesses[0].width_bytes != expected.width_bytes
                    || !matching_accesses[0].write
                    || matching_accesses[0].poll
                    || matching_accesses[0].dynamic.is_some()
                {
                    return Err(invalid(
                        "system restore store differs from the sealed physical access effect",
                    ));
                }
                let data_registers: Vec<_> = instruction
                    .register_operands()
                    .into_iter()
                    .filter(|operand| {
                        operand.usage == RuntimeOperandUsage::Source
                            && operand.register.bank == RegisterBank::Integer
                    })
                    .map(|operand| operand.register.physical_number)
                    .collect();
                let [data_register] = data_registers.as_slice() else {
                    return Err(invalid(
                        "system restore store has no unique integer data source",
                    ));
                };
                if values.knowledge(*data_register) != RegisterKnowledge::DeterministicUnknown
                    || values.0[*data_register as usize]
                        != Value::Constant(expected.value)
                {
                    return Err(invalid(
                        "system restore store does not write its independently reconstructed baseline value",
                    ));
                }
                match restore.operation.as_str() {
                    "code-baseline-store" => code_store_count += 1,
                    _ => pte_store_count += 1,
                }
            }
            "sfence.vma-all" => {
                if rendered.trim() != "sfence.vma x0, x0"
                    || !instruction.memory_operands().is_empty()
                    || !fragment.local_accesses[hart]
                        .iter()
                        .all(|access| access.ordinal != restore.instruction_ordinal)
                    || restore.byte_offset.is_some()
                    || restore.value.is_some()
                {
                    return Err(invalid(
                        "translation restore record does not point to an actual all-address sfence.vma",
                    ));
                }
                sfence_count += 1;
                sfence_by_hart[hart] += 1;
            }
            "fence.i" => {
                if rendered.trim() != "fence.i"
                    || !instruction.memory_operands().is_empty()
                    || !fragment.local_accesses[hart]
                        .iter()
                        .all(|access| access.ordinal != restore.instruction_ordinal)
                    || restore.byte_offset.is_some()
                    || restore.value.is_some()
                    || (system.code_versions.iter().any(|version| {
                        version.restores_baseline && version.execution_hart == restore.hart_id
                    }) && !system.code_versions.iter().any(|version| {
                        version.restores_baseline
                            && version.execution_hart == restore.hart_id
                            && version.fence_i_ordinal == restore.instruction_ordinal
                    }))
                {
                    return Err(invalid(
                        "code restore record does not point to the baseline fence.i on its execution hart",
                    ));
                }
                fence_i_count += 1;
                fence_i_by_hart[hart] += 1;
            }
            operation => {
                return Err(invalid(format!(
                    "unknown sealed environment restore operation `{operation}`"
                )));
            }
            }
            values.advance_at(instruction, ordinal);
        }
    }

    let (expected_counts, expected_sfence_by_hart, expected_fence_i_by_hart) = match fragment.variant.as_str() {
        "code-version-publish" => {
            let baseline_versions = system
                .code_versions
                .iter()
                .filter(|version| version.restores_baseline)
                .collect::<Vec<_>>();
            let [baseline] = baseline_versions.as_slice() else {
                return Err(invalid("code capsule has no unique baseline version"));
            };
            let code_words = baseline.bytes.len() / 4;
            if baseline.bytes.len() % 4 != 0 || baseline.installation_ordinals.len() != code_words {
                return Err(invalid("code baseline installation does not cover complete words"));
            }
            ((0, code_words, 0, 2), [0, 0], [1, 1])
        }
        "leaf-pte-publish" | "expected-page-fault" => {
            ((1, 0, 2, 0), [1, 1], [0, 0])
        }
        _ => ((0, 0, 0, 0), [0, 0], [0, 0]),
    };
    if (pte_store_count, code_store_count, sfence_count, fence_i_count) != expected_counts
        || sfence_by_hart != expected_sfence_by_hart
        || fence_i_by_hart != expected_fence_i_by_hart
    {
        return Err(invalid(
            "sealed system restore operations do not match the capsule's required baseline effects",
        ));
    }
    Ok(())
}

struct ExpectedRestoreStore {
    byte_offset: u64,
    width_bytes: u8,
    value: u64,
}

fn expected_sealed_restore_store(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
    restore: &FragmentEnvironmentRestoreRecord,
) -> Result<ExpectedRestoreStore, FragmentValidationError> {
    let (byte_offset, width_bytes, value) = match restore.operation.as_str() {
        "leaf-pte-baseline-store" => {
            let profile = request
                .execution_profile
                .system
                .as_ref()
                .ok_or_else(|| invalid("leaf PTE restore lacks a system profile"))?;
            let vm = profile
                .sv39
                .as_ref()
                .ok_or_else(|| invalid("leaf PTE restore lacks an Sv39 profile"))?;
            (
                vm.leaf_pte_offset,
                8,
                pte_for(profile, vm.old_page_offset),
            )
        }
        "parent-pte-baseline-store" => {
            let profile = request
                .execution_profile
                .system
                .as_ref()
                .ok_or_else(|| invalid("parent PTE restore lacks a system profile"))?;
            let vm = profile
                .sv39
                .as_ref()
                .ok_or_else(|| invalid("parent PTE restore lacks an Sv39 profile"))?;
            let parent = vm
                .parent_pte_offset
                .ok_or_else(|| invalid("parent PTE restore offset is unbound"))?;
            let table = vm
                .next_table_physical_address
                .ok_or_else(|| invalid("parent PTE restore table is unbound"))?;
            (parent, 8, ((table >> 12) << 10) | 1)
        }
        "code-baseline-store" => {
            let baseline: Vec<_> = fragment
                .system
                .as_ref()
                .into_iter()
                .flat_map(|system| &system.code_versions)
                .filter(|version| version.restores_baseline)
                .collect();
            let [baseline] = baseline.as_slice() else {
                return Err(invalid("code restore has no unique baseline artifact"));
            };
            if restore.hart_id != baseline.installation_hart {
                return Err(invalid("code baseline bytes are restored by the wrong hart"));
            }
            let index = baseline
                .installation_ordinals
                .iter()
                .position(|ordinal| *ordinal == restore.instruction_ordinal)
                .ok_or_else(|| invalid("code restore site is absent from baseline installation"))?;
            let start = index
                .checked_mul(4)
                .ok_or_else(|| invalid("code baseline byte index overflows"))?;
            let word = baseline
                .bytes
                .get(start..start + 4)
                .ok_or_else(|| invalid("code baseline restore escapes its artifact bytes"))?;
            let value = u64::from(u32::from_le_bytes(
                word.try_into()
                    .map_err(|_| invalid("code baseline word has an invalid width"))?,
            ));
            (
                baseline
                    .slot_offset
                    .checked_add(start as u64)
                    .ok_or_else(|| invalid("code baseline address overflows"))?,
                4,
                value,
            )
        }
        _ => return Err(invalid("restore operation is not a memory store")),
    };
    let recorded_value_matches = match restore.operation.as_str() {
        // The code-artifact manifest binds the expected bytes; its legacy
        // restore row intentionally leaves `value` empty because each word
        // is separately present in the code-version artifact.
        "code-baseline-store" => restore.value.is_none(),
        _ => restore.value == Some(value),
    };
    if restore.byte_offset != Some(byte_offset) || !recorded_value_matches {
        return Err(invalid(
            "restore record differs from the profile-bound baseline bytes",
        ));
    }
    Ok(ExpectedRestoreStore {
        byte_offset,
        width_bytes,
        value,
    })
}

/// Resolve only a declared actual VA whose full typed access matches the
/// canonical physical binding. Undeclared absolute addresses remain illegal.
pub(crate) fn resolve_access(
    fragment: &PairFragment,
    hart: usize,
    ordinal: usize,
    instruction: &RiscvInstruction,
    values: &RegisterValues,
) -> Option<u64> {
    if let Some(offset) = values.memory_address(instruction) {
        return Some(offset);
    }
    let binding = fragment
        .system
        .as_ref()?
        .access_bindings
        .iter()
        .find(|binding| {
            binding.hart_id as usize == hart && binding.instruction_ordinal == ordinal
        })?;
    let operands = instruction.memory_operands();
    let memory = operands.first()?;
    if operands.len() != 1 || memory.index_register.is_some() || memory.fixed_base.is_some() {
        return None;
    }
    let register = memory.base_register.as_ref()?.register.physical_number;
    let Value::Constant(base) = values.0[register as usize] else {
        return None;
    };
    if memory.effective_address_from_base_value(base)? != binding.virtual_address {
        return None;
    }
    Some(binding.byte_offset)
}
