//! Thin bridge from sealed fragment slots to the checked-in instruction
//! library's catalog and typed random sequence generator.
//!
//! This adapter deliberately returns the complete typed sequence. Slot users
//! must reject setup/observation helpers unless they have a matching local
//! contract; it never decodes rendered assembly or silently discards helpers.

use std::fmt::Display;
use std::sync::OnceLock;

use enum_iterator::{Sequence, all};
use riscv_instruction_types::{
    AsmEncode, IsaProfile, RandomConfig, RegisterBank, RegisterNumbering, RegisterSegments,
    RuntimeOperandAccess, RuntimeOperandUsage, RuntimeRegisterAssignment, XLen,
};

use crate::catalog_audit::{
    InstructionCatalogDirectory, InstructionCatalogEncodingStatus,
    build_instruction_catalog_directory,
};
use crate::instruction_policy::{
    InstructionPolicyEncodingFieldMapStatus, encoding_field_map_status,
};
use crate::sequence_generator::{
    ExtensionSequenceSource, GenerationOrder, GenerationPlan,
    generate_sequences_with_rng_filtered,
};
use crate::{RV32Extensions, RV64Extensions, RiscvInstruction};

use super::super::FragmentBuildContext;
use super::super::rng::SplitMix64;
use super::super::validate::FragmentValidationError;

/// Generate one exact library-owned instruction sequence using only a caller
/// supplied, already enabled primary extension and one exact integer GPR.
///
/// The catalog directory is enumerated from the checked-in normalized source;
/// extension ownership is then selected from the exact XLEN form. The normal
/// sequence generator receives the existing extension set and a singleton
/// operand domain. Any helper sequence is returned to the caller for explicit
/// review rather than being dropped here.
pub(super) fn generate_for_integer_register(
    context: &FragmentBuildContext<'_>,
    rng: &mut SplitMix64,
    mnemonic: &str,
    register: u8,
) -> Result<riscv_instruction_types::InstructionSequence<RiscvInstruction>, FragmentValidationError>
{
    let directory = instruction_directory()?;
    let base = match context.request.xlen {
        XLen::X32 => riscv_instruction_schema::ISABase::RV32,
        XLen::X64 => riscv_instruction_schema::ISABase::RV64,
    };
    let matching_records = directory
        .records
        .iter()
        .filter(|record| {
            record.instruction.name.eq_ignore_ascii_case(mnemonic)
                && record.forms.iter().any(|form| form.isa_base == base)
        })
        .collect::<Vec<_>>();
    let record = match matching_records.as_slice() {
        [record] => *record,
        [] => {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "instruction library catalog does not enumerate `{mnemonic}` for {base:?}"
            )));
        }
        _ => {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "instruction library catalog has multiple source rows for `{mnemonic}` on {base:?}; exact typed generation is ambiguous"
            )));
        }
    };
    let form = record
        .forms
        .iter()
        .find(|form| form.isa_base == base)
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "instruction library catalog has no {base:?} form for `{mnemonic}`"
            ))
        })?;
    let (field_map_status, field_map_reason) =
        encoding_field_map_status(&record.instruction, base);
    if field_map_status != InstructionPolicyEncodingFieldMapStatus::Complete {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library typed binding rejects `{mnemonic}` because its exact {base:?} encoding field map is {field_map_status:?}: {field_map_reason}"
        )));
    }
    if form.encoding_status != InstructionCatalogEncodingStatus::Available {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction library catalog form `{mnemonic}` for {base:?} has encoding status {:?}",
            form.encoding_status
        )));
    }
    // Apply the request's exact per-XLEN required-extension check and its
    // catalog-defined aggregate-extension equivalences (for example
    // A→Zaamo/Zalrsc and M→Zmmul). Checking only the primary owner would let
    // this adapter ask the generator for a form whose companion extensions
    // are absent from the selected profile.
    if !context.request.supports_instruction(mnemonic) {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library form `{mnemonic}` is not supported by the request's exact {base:?} extension profile (primary `{}`, required [{}])",
            form.primary_extension,
            form.required_extensions.join(", ")
        )));
    }

    let mut config = RandomConfig::default();
    config.isa_profile = match context.request.xlen {
        XLen::X32 => IsaProfile::rv32(),
        XLen::X64 => IsaProfile::rv64(),
    };
    config.register_operand_config.integer_register_number_ranges =
        RegisterSegments::single(register, register);

    // RandomConfig also proves the record-only range remains separate from
    // ordinary operands and memory-base registers. Choose one unleased number
    // that satisfies those same rules; the generated ALU target never uses it.
    let ordinary = context.registers.ordinary();
    let memory_bases = &config.memory_access_config.memory_base_register_number_ranges;
    let record_only = (5..32)
        .find(|candidate| !ordinary.contains(candidate) && !memory_bases.contains(*candidate))
        .ok_or_else(|| {
            FragmentValidationError::ResourceViolation(
                "instruction adapter cannot reserve a disjoint record-only GPR".into(),
            )
        })?;
    config
        .register_operand_config
        .record_only_integer_register_number_ranges =
        RegisterSegments::single(record_only, record_only);

    match context.request.xlen {
        XLen::X32 => generate_for_extension::<RV32Extensions>(
            context,
            rng,
            &config,
            &form.primary_extension,
            mnemonic,
        ),
        XLen::X64 => generate_for_extension::<RV64Extensions>(
            context,
            rng,
            &config,
            &form.primary_extension,
            mnemonic,
        ),
    }
}

/// Generate an exact library-owned ALU sequence and bind its typed ordinary
/// register operands to the caller's live-in/live-out versions. The sequence
/// generator is still responsible for selecting a legal encoding and numeric
/// operands; this adapter only performs the structured register assignment
/// exposed by `RuntimeOperandAccess` and then re-reads the operands to verify
/// the result. Sequences with helper instructions are intentionally returned
/// intact so a slot can reject them instead of silently dropping effects.
pub(super) fn generate_for_integer_operands(
    context: &FragmentBuildContext<'_>,
    rng: &mut SplitMix64,
    mnemonic: &str,
    destination: u8,
    sources: &[u8],
) -> Result<riscv_instruction_types::InstructionSequence<RiscvInstruction>, FragmentValidationError>
{
    if destination == 0 || sources.iter().any(|register| *register == 0) {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "typed instruction-library binding for `{mnemonic}` cannot use x0 as an ordinary dataflow value"
        )));
    }
    let placeholder = context.registers.ordinary()[0];
    let mut sequence = generate_for_integer_register(context, rng, mnemonic, placeholder)?;
    let original = sequence.instruction.register_operands();
    let mut destination_operands = Vec::new();
    let mut source_operands = Vec::new();
    for operand in &original {
        if operand.register.bank != RegisterBank::Integer
            || operand.register.physical_number != placeholder
            || operand.role != riscv_instruction_types::RuntimeRegisterRole::Plain
        {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "instruction-library sequence `{mnemonic}` returned an operand outside its typed ordinary-GPR placeholder domain"
            )));
        }
        match operand.usage {
            RuntimeOperandUsage::Destination => destination_operands.push(operand),
            RuntimeOperandUsage::Source => source_operands.push(operand),
            usage => {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "instruction-library sequence `{mnemonic}` has unmodeled register operand usage {usage:?}"
                )));
            }
        }
    }
    if destination_operands.len() != 1 || source_operands.len() != sources.len() {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "instruction-library sequence `{mnemonic}` exposes {} destinations and {} sources, but its slot binds one destination and {} sources",
            destination_operands.len(),
            source_operands.len(),
            sources.len()
        )));
    }

    let assignment = |number| RuntimeRegisterAssignment {
        bank: RegisterBank::Integer,
        number,
        numbering: RegisterNumbering::Physical,
    };
    sequence
        .instruction
        .set_register_operand(destination_operands[0].name, assignment(destination))
        .map_err(|error| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "instruction-library destination binding for `{mnemonic}` failed: {error}"
            ))
        })?;
    for (operand, register) in source_operands.iter().zip(sources.iter().copied()) {
        sequence
            .instruction
            .set_register_operand(operand.name, assignment(register))
            .map_err(|error| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "instruction-library source binding for `{mnemonic}` failed: {error}"
                ))
            })?;
    }

    let rebound = sequence.instruction.register_operands();
    let mut rebound_destinations = rebound
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Destination);
    let rebound_destination = rebound_destinations.next().ok_or_else(|| {
        FragmentValidationError::ResourceViolation(format!(
            "typed binding removed the destination operand from `{mnemonic}`"
        ))
    })?;
    if rebound_destinations.next().is_some()
        || rebound_destination.register.bank != RegisterBank::Integer
        || rebound_destination.register.physical_number != destination
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "typed binding did not retain the requested x{destination} destination for `{mnemonic}`"
        )));
    }
    let rebound_sources: Vec<_> = rebound
        .iter()
        .filter(|operand| operand.usage == RuntimeOperandUsage::Source)
        .collect();
    if rebound_sources.len() != sources.len()
        || rebound_sources
            .iter()
            .zip(sources)
            .any(|(operand, expected)| {
                operand.register.bank != RegisterBank::Integer
                    || operand.register.physical_number != *expected
            })
    {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "typed binding did not preserve the requested ordered source versions for `{mnemonic}`"
        )));
    }
    Ok(sequence)
}

fn generate_for_extension<E>(
    context: &FragmentBuildContext<'_>,
    rng: &mut SplitMix64,
    config: &RandomConfig,
    primary_extension: &str,
    mnemonic: &str,
) -> Result<riscv_instruction_types::InstructionSequence<RiscvInstruction>, FragmentValidationError>
where
    E: ExtensionSequenceSource<Instruction = RiscvInstruction>
        + Sequence
        + Copy
        + Display
        + std::fmt::Debug,
{
    let extensions = all::<E>().collect::<Vec<_>>();
    let target = extensions
        .iter()
        .copied()
        .find(|extension| extension.to_string() == primary_extension)
        .ok_or_else(|| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "no generated extension enum owns `{mnemonic}` in `{primary_extension}`"
            ))
        })?;
    let enabled = extensions
        .into_iter()
        .filter(|extension| {
            let name = extension.to_string();
            name != primary_extension && context.request.enabled_extensions.contains(&name)
        })
        .collect::<Vec<_>>();
    let plan = GenerationPlan::new([(target, 0)])
        .with_enabled_extensions(enabled)
        .with_required_instructions([(target, mnemonic)])
        .with_order(GenerationOrder::Sequential);

    let mut generator_rng = SplitMixAdapter(rng);
    let mut sequences = generate_sequences_with_rng_filtered(
        &mut generator_rng,
        &plan,
        config,
        &|candidate| candidate.eq_ignore_ascii_case(mnemonic),
    )
    .map_err(|error| {
        FragmentValidationError::CapabilityUnavailable(format!(
            "instruction library could not generate exact `{mnemonic}` for the sealed slot: {error}"
        ))
    })?;
    if sequences.len() != 1 {
        return Err(FragmentValidationError::ResourceViolation(format!(
            "instruction library returned {} sequences for exact target `{mnemonic}`",
            sequences.len()
        )));
    }
    Ok(sequences.remove(0))
}

fn instruction_directory() -> Result<&'static InstructionCatalogDirectory, FragmentValidationError> {
    static DIRECTORY: OnceLock<Result<InstructionCatalogDirectory, String>> = OnceLock::new();
    DIRECTORY
        .get_or_init(build_instruction_catalog_directory)
        .as_ref()
        .map_err(|error| {
            FragmentValidationError::CapabilityUnavailable(format!(
                "instruction library catalog enumeration failed: {error}"
            ))
        })
}

/// RngCore adapter that keeps library sampling inside the fragment's stable
/// SplitMix64 substream instead of creating a process-global/thread RNG.
struct SplitMixAdapter<'a>(&'a mut SplitMix64);

impl rand::RngCore for SplitMixAdapter<'_> {
    fn next_u32(&mut self) -> u32 {
        self.0.next_u64() as u32
    }

    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }

    fn fill_bytes(&mut self, destination: &mut [u8]) {
        for chunk in destination.chunks_mut(8) {
            let bytes = self.0.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}

/// Keep the sequence's helpers visible to adapter call sites in diagnostics.
pub(super) fn sequence_description(
    sequence: &riscv_instruction_types::InstructionSequence<RiscvInstruction>,
) -> String {
    format!(
        "pre={} target={} post={}",
        sequence.pre_instructions.len(),
        sequence.instruction.encode_asm(),
        sequence.post_instructions.len()
    )
}

