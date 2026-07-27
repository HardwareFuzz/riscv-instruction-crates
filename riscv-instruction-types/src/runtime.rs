use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::{
    AsmDecodeWithContext, AsmEncode, CsrSequenceOperand, FLen, InstructionSequence,
    IntegerRegister, IsaDecodeContext, LoadImmediatePurpose, PseudoInstruction, Random,
    RandomConfig, RandomGenerationError, RegisterBank, RegisterRenderStyle, ValidatedValue, XLen,
    XLenAddress, XLenImmediate,
};

pub trait RandomInstructionSequence {
    type Output;
    fn random_sequence_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<InstructionSequence<Self::Output>, RandomGenerationError>;
}

/// Runtime hints used when assembling a safe random instruction sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsrWriteSequenceSetup {
    pub csr: CsrSequenceOperand,
    /// Register source used by CSRRW/CSRRS/CSRRC, or `None` for immediate CSR
    /// forms. Immediate forms still need the same state-preservation capsule.
    pub rs1: Option<IntegerRegister>,
    /// Whether the conditional register/immediate source is currently zero.
    /// Swap forms report false because they cannot suppress their write.
    pub write_source_is_zero: bool,
}

/// Architectural action performed by a Zcmp stack-frame instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackFrameSequenceOperation {
    Push,
    Pop,
    PopReturn,
}

/// Concrete stack layout needed to execute a generated Zcmp stack-frame instruction safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackFrameSequenceSetup {
    pub operation: StackFrameSequenceOperation,
    pub register_count: u8,
    pub stack_adjustment: u32,
}

/// Privileged control-flow operation that needs an execution capsule to return to linear code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivilegedReturnSequenceOperation {
    Machine,
    Supervisor,
    ResumableNmi,
    Debug,
}

/// Potentially unbounded wait operation that needs a bounded execution capsule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivilegedWaitSequenceOperation {
    SupervisorTimeoutTrap,
}

/// Structured sequence-generation metadata for generated instructions and wrappers.
pub trait InstructionSequenceHints {
    fn sequence_memory_base_registers(&self) -> Vec<IntegerRegister> {
        Vec::new()
    }

    fn sequence_csr_write_setup(&self) -> Option<CsrWriteSequenceSetup> {
        None
    }

    /// Force a conditional CSR set/clear source to zero so a read-only CSR is
    /// accessed without attempting a write. Returns whether a source changed.
    fn sequence_disable_csr_write(&mut self) -> bool {
        false
    }

    fn sequence_pc_relative_register(&self) -> Option<IntegerRegister> {
        None
    }

    /// Name of the mutable register operand used as an indirect control-flow
    /// target. Fixed architectural target registers return `None`.
    fn sequence_pc_relative_register_operand_name(&self) -> Option<&'static str> {
        None
    }

    fn sequence_stack_frame_setup(&self) -> Option<StackFrameSequenceSetup> {
        None
    }

    fn sequence_privileged_return_setup(&self) -> Option<PrivilegedReturnSequenceOperation> {
        None
    }

    fn sequence_privileged_wait_setup(&self) -> Option<PrivilegedWaitSequenceOperation> {
        None
    }

    fn sequence_table_jump_index(&self) -> Option<u16> {
        None
    }

    fn sequence_touches_floating_point(&self) -> bool {
        false
    }
}

/// Access to pseudo-instruction state when a sequence is stored as a uniform instruction type.
pub trait InstructionSequenceItem {
    fn as_pseudo_instruction(&self) -> Option<&PseudoInstruction> {
        None
    }

    fn as_pseudo_instruction_mut(&mut self) -> Option<&mut PseudoInstruction> {
        None
    }

    fn is_pseudo_instruction(&self) -> bool {
        self.as_pseudo_instruction().is_some()
    }
}

/// Build a typed instruction sequence by injecting any required pseudo instructions around
/// the provided main instruction.
pub fn build_instruction_sequence<T, R>(
    mut main_instruction: T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<InstructionSequence<T>, RandomGenerationError>
where
    T: InstructionSequenceHints
        + From<PseudoInstruction>
        + InstructionSequenceItem
        + RuntimeOperandAccess
        + AsmDecodeWithContext,
    R: rand::Rng,
{
    let mut pre_instructions = Vec::new();

    for target_reg in main_instruction.sequence_memory_base_registers() {
        let address = XLenAddress::random_with_rng(rng, config)?;
        let immediate = XLenImmediate::from_address(address);

        if ValidatedValue::get(&target_reg) != 0 {
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: target_reg,
                immediate,
                purpose: LoadImmediatePurpose::BaseAddress,
            }));
        }
    }

    let mut csr_write_setup = main_instruction.sequence_csr_write_setup();
    if let Some(csr_setup) = csr_write_setup
        && csr_setup.csr.writable().is_none()
    {
        csr_setup.csr.validate_read_execution(config)?;
        if csr_setup
            .rs1
            .is_some_and(|rs1| ValidatedValue::get(&rs1) != 0)
            && config
                .register_operand_config
                .integer_register_number_range
                .0
                != 0
        {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                "a read-only CSR register form requires x0 in register_operand_config.integer_register_number_range",
            ));
        }
        main_instruction.sequence_disable_csr_write();
        csr_write_setup = main_instruction.sequence_csr_write_setup();
        if !csr_write_setup.is_some_and(|setup| setup.write_source_is_zero) {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                "a read-only CSR requires a zero register/immediate source, but the generated instruction could not suppress its write",
            ));
        }
    }
    if let Some(csr_setup) = csr_write_setup
        && let Some(writable_csr) = csr_setup.csr.writable()
        && let Some(rs1) = csr_setup.rs1
        && ValidatedValue::get(&rs1) != 0
    {
        let immediate = XLenImmediate::from_unsigned_bits_for(
            config.isa_profile,
            writable_csr.random_legal_value(rng, config),
        );
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: rs1,
            immediate,
            purpose: LoadImmediatePurpose::CsrValue,
        }));
    }

    let mut csr_write_post = append_csr_write_sequence_setup(
        &mut pre_instructions,
        &main_instruction,
        csr_write_setup,
        config,
    )?;

    let stack_frame_setup = main_instruction.sequence_stack_frame_setup();
    let mut pc_label = append_stack_frame_sequence_setup(
        &mut pre_instructions,
        &main_instruction,
        stack_frame_setup,
        rng,
        config,
    )?;
    let (table_jump_label, mut table_jump_post) = append_table_jump_sequence_setup(
        &mut pre_instructions,
        main_instruction.sequence_table_jump_index(),
        rng,
        config,
    )?;
    if table_jump_label.is_some() {
        if pc_label.is_some() {
            return Err(RandomGenerationError::new(
                "table jump sequence",
                "one instruction cannot use two independent continuation capsules",
            ));
        }
        pc_label = table_jump_label;
    }
    let (privileged_return_label, mut privileged_return_post) =
        append_privileged_return_sequence_setup(
            &mut pre_instructions,
            main_instruction.sequence_privileged_return_setup(),
            rng,
            config,
        )?;
    if privileged_return_label.is_some() {
        if pc_label.is_some() {
            return Err(RandomGenerationError::new(
                "privileged return sequence",
                "one instruction cannot use two independent continuation capsules",
            ));
        }
        pc_label = privileged_return_label;
    }
    let (used_privileged_wait, mut privileged_wait_post) = append_privileged_wait_sequence_setup(
        &mut pre_instructions,
        main_instruction.sequence_privileged_wait_setup(),
        rng,
        config,
    )?;
    if used_privileged_wait && pc_label.is_some() {
        return Err(RandomGenerationError::new(
            "privileged wait sequence",
            "one instruction cannot use a privileged wait capsule and another continuation capsule",
        ));
    }

    if stack_frame_setup
        .is_none_or(|setup| setup.operation != StackFrameSequenceOperation::PopReturn)
        && let Some(mut target_reg) = main_instruction.sequence_pc_relative_register()
    {
        if ValidatedValue::get(&target_reg) == 0 {
            let operand_name = main_instruction
                .sequence_pc_relative_register_operand_name()
                .ok_or_else(|| {
                    RandomGenerationError::new(
                        "indirect control-flow target",
                        "fixed target register x0 cannot be initialized to a continuation label",
                    )
                })?;
            target_reg = random_nonzero_integer_register(rng, config)?;
            main_instruction
                .set_register_operand(
                    operand_name,
                    RuntimeRegisterAssignment {
                        bank: RegisterBank::Integer,
                        number: ValidatedValue::get(&target_reg),
                        numbering: RegisterNumbering::Physical,
                    },
                )
                .map_err(|error| {
                    RandomGenerationError::new(
                        "indirect control-flow target",
                        format!("failed to rewrite `{operand_name}` away from x0: {error}"),
                    )
                })?;
        }

        let label = format!(".Lriscv_jalr_{:016x}", rng.random::<u64>());
        pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
            rd: target_reg,
            label: label.clone(),
        }));
        pc_label = Some(label);
    }

    if !pre_instructions.is_empty() {
        let mut seen = ::std::collections::HashSet::new();
        pre_instructions.retain(|instruction| match instruction.as_pseudo_instruction() {
            Some(PseudoInstruction::LoadImmediate { rd, .. })
            | Some(PseudoInstruction::LoadAddress { rd, .. })
            | Some(PseudoInstruction::LoadLabelAddress { rd, .. })
            | Some(PseudoInstruction::Move { rd, .. })
            | Some(PseudoInstruction::ReadFflags { rd }) => seen.insert(ValidatedValue::get(rd)),
            Some(
                PseudoInstruction::Label { .. }
                | PseudoInstruction::Align { .. }
                | PseudoInstruction::ZeroFill { .. }
                | PseudoInstruction::SymbolAddress { .. }
                | PseudoInstruction::Nop
                | PseudoInstruction::Jump { .. }
                | PseudoInstruction::JumpRegister { .. }
                | PseudoInstruction::Return
                | PseudoInstruction::Call { .. }
                | PseudoInstruction::Tail { .. },
            ) => true,
            None => true,
        });
    }

    let mut post_instructions = Vec::new();

    // A CSR restoration must be the first instruction after the generated CSR
    // operation. In particular, no unrelated helper may observe a temporary
    // mstatus/mie/PMP/translation configuration.
    post_instructions.append(&mut csr_write_post);

    if let Some(label) = pc_label {
        post_instructions.push(T::from(PseudoInstruction::Label { name: label }));
    }
    post_instructions.append(&mut privileged_return_post);
    post_instructions.append(&mut table_jump_post);
    post_instructions.append(&mut privileged_wait_post);

    if config.append_fflags_readback
        && config.isa_profile.supports_flen(FLen::F32)
        && main_instruction.sequence_touches_floating_point()
    {
        let target_reg = <IntegerRegister as Random>::random_with_rng(rng, config)?;
        post_instructions.push(T::from(PseudoInstruction::ReadFflags { rd: target_reg }));
    }

    let sequence = InstructionSequence {
        pre_instructions,
        instruction: main_instruction,
        post_instructions,
    };
    sequence.validate_for_profile(config.isa_profile)?;
    Ok(sequence)
}

fn append_csr_write_sequence_setup<T>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    setup: Option<CsrWriteSequenceSetup>,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext + RuntimeOperandAccess,
{
    let Some(setup) = setup else {
        return Ok(Vec::new());
    };
    setup.csr.validate_read_execution(config)?;
    let Some(writable_csr) = setup.csr.writable() else {
        return Ok(Vec::new());
    };
    writable_csr.validate_write_execution(config)?;

    let (scratch_min, scratch_max) = config.csr_execution_config.scratch_register_number_range;
    if scratch_min > scratch_max || scratch_max > 31 {
        return Err(RandomGenerationError::new(
            "CSR write sequence",
            format!(
                "invalid csr_execution_config.scratch_register_number_range {scratch_min}..={scratch_max}; expected architectural x0..x31"
            ),
        ));
    }
    let (operand_min, operand_max) = config.register_operand_config.integer_register_number_range;
    if operand_min > operand_max || operand_max > 31 {
        return Err(RandomGenerationError::new(
            "CSR write sequence",
            format!(
                "invalid integer operand register range {operand_min}..={operand_max}; expected architectural x0..x31"
            ),
        ));
    }
    if scratch_min <= operand_max && operand_min <= scratch_max {
        return Err(RandomGenerationError::new(
            "CSR write sequence",
            format!(
                "CSR scratch register range x{scratch_min}-x{scratch_max} overlaps generated integer operand range x{operand_min}-x{operand_max}; reserve at least three disjoint nonzero registers"
            ),
        ));
    }

    let used_registers = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Integer)
        .map(|operand| operand.register.physical_number)
        .collect::<std::collections::BTreeSet<_>>();
    let scratch = (scratch_min..=scratch_max)
        .filter(|number| *number != 0 && !used_registers.contains(number))
        .take(3)
        .map(|number| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    "CSR write sequence",
                    format!("invalid CSR scratch register x{number}: {error}"),
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if scratch.len() != 3 {
        return Err(RandomGenerationError::new(
            "CSR write sequence",
            format!(
                "CSR scratch register range x{scratch_min}-x{scratch_max} does not contain three nonzero registers unused by the generated instruction"
            ),
        ));
    }
    let saved_mstatus = scratch[0];
    let saved_mie = scratch[1];
    let saved_csr = scratch[2];

    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "CSR write sequence",
                format!("failed to build `{asm}`: {error}"),
            )
        })
    };
    let csr = writable_csr.encode_asm();

    // Save the exact incoming status while closing MIE atomically, then clear
    // every individually enabled machine interrupt. Even a generated mstatus
    // write that sets MIE cannot redirect control before the target CSR is
    // restored because mie remains zero for the entire critical section.
    pre_instructions.push(decode(&format!(
        "csrrci {}, mstatus, 8",
        saved_mstatus.encode_asm()
    ))?);
    pre_instructions.push(decode(&format!(
        "csrrw {}, mie, x0",
        saved_mie.encode_asm()
    ))?);
    pre_instructions.push(decode(&format!(
        "csrrs {}, {csr}, x0",
        saved_csr.encode_asm()
    ))?);

    Ok(vec![
        decode(&format!("csrrw x0, {csr}, {}", saved_csr.encode_asm()))?,
        decode(&format!("csrrw x0, mie, {}", saved_mie.encode_asm()))?,
        // Restore mstatus last. If MIE was originally set, all other CSR state
        // and the original mie mask are already back in place before an
        // interrupt can be taken.
        decode(&format!(
            "csrrw x0, mstatus, {}",
            saved_mstatus.encode_asm()
        ))?,
    ])
}

fn append_privileged_wait_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    setup: Option<PrivilegedWaitSequenceOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(bool, Vec<T>), RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(PrivilegedWaitSequenceOperation::SupervisorTimeoutTrap) = setup else {
        return Ok((false, Vec::new()));
    };
    if !config.wait_config.supervisor_tw_trap {
        return Err(RandomGenerationError::new(
            "privileged wait sequence",
            "wfi/wrs.nto require wait_config.supervisor_tw_trap=true because an M-mode wait has no architectural forward-progress bound",
        ));
    }

    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "privileged wait sequence",
                format!("failed to build `{asm}`: {error}"),
            )
        })
    };

    let saved_status = IntegerRegister::new(20).expect("x20 is an architectural integer register");
    let saved_mtvec = IntegerRegister::new(21).expect("x21 is an architectural integer register");
    let saved_medeleg = IntegerRegister::new(22).expect("x22 is an architectural integer register");
    let saved_mepc = IntegerRegister::new(23).expect("x23 is an architectural integer register");
    let saved_mcause = IntegerRegister::new(24).expect("x24 is an architectural integer register");
    let saved_mtval = IntegerRegister::new(25).expect("x25 is an architectural integer register");
    let controlled_status =
        IntegerRegister::new(26).expect("x26 is an architectural integer register");
    let wait_address = IntegerRegister::new(27).expect("x27 is an architectural integer register");
    let trap_address = IntegerRegister::new(28).expect("x28 is an architectural integer register");
    let suffix = rng.random::<u64>();
    let wait_label = format!(".Lriscv_wait_supervisor_{suffix:016x}");
    let trap_label = format!(".Lriscv_wait_trap_{suffix:016x}");
    let resume_label = format!(".Lriscv_wait_resume_{suffix:016x}");

    // Atomically save mstatus and close MIE before replacing trap state.
    pre_instructions.push(decode(&format!(
        "csrrci {}, mstatus, 8",
        saved_status.encode_asm()
    ))?);
    for (csr, saved) in [
        ("mtvec", saved_mtvec),
        ("medeleg", saved_medeleg),
        ("mepc", saved_mepc),
        ("mcause", saved_mcause),
        ("mtval", saved_mtval),
    ] {
        pre_instructions.push(decode(&format!("csrrs {}, {csr}, x0", saved.encode_asm()))?);
    }
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: wait_address,
        label: wait_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mepc, {}",
        wait_address.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: trap_address,
        label: trap_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mtvec, {}",
        trap_address.encode_asm()
    ))?);
    pre_instructions.push(decode("csrrw x0, medeleg, x0")?);
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: controlled_status,
        // TW=1, MPP=S and all interrupt-enable bits clear. MRET enters S-mode at the
        // real wait instruction. TW then gives the wait an architectural time bound.
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x20_0800),
        purpose: LoadImmediatePurpose::CsrValue,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mstatus, {}",
        controlled_status.encode_asm()
    ))?);
    pre_instructions.push(decode("mret")?);
    pre_instructions.push(T::from(PseudoInstruction::Label { name: wait_label }));

    let post_instructions = vec![
        // A conforming implementation may resume a wait for another permitted reason
        // before the TW timeout. ECALL handles that path; the timeout trap enters the
        // same private M-mode handler directly.
        decode("ecall")?,
        T::from(PseudoInstruction::Align { bytes: 4 }),
        T::from(PseudoInstruction::Label { name: trap_label }),
        T::from(PseudoInstruction::LoadLabelAddress {
            rd: wait_address,
            label: resume_label.clone(),
        }),
        decode(&format!("csrrw x0, mepc, {}", wait_address.encode_asm()))?,
        T::from(PseudoInstruction::LoadImmediate {
            rd: controlled_status,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x1800),
            purpose: LoadImmediatePurpose::CsrValue,
        }),
        decode(&format!(
            "csrrw x0, mstatus, {}",
            controlled_status.encode_asm()
        ))?,
        decode("mret")?,
        T::from(PseudoInstruction::Label { name: resume_label }),
        decode(&format!("csrrw x0, mtval, {}", saved_mtval.encode_asm()))?,
        decode(&format!("csrrw x0, mcause, {}", saved_mcause.encode_asm()))?,
        decode(&format!("csrrw x0, mepc, {}", saved_mepc.encode_asm()))?,
        decode(&format!(
            "csrrw x0, medeleg, {}",
            saved_medeleg.encode_asm()
        ))?,
        decode(&format!("csrrw x0, mtvec, {}", saved_mtvec.encode_asm()))?,
        decode(&format!("csrrw x0, mstatus, {}", saved_status.encode_asm()))?,
    ];
    Ok((true, post_instructions))
}

fn append_table_jump_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    index: Option<u16>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(Option<String>, Vec<T>), RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(index) = index else {
        return Ok((None, Vec::new()));
    };
    if !config.table_jump_config.jvt_writable {
        return Err(RandomGenerationError::new(
            "table jump sequence",
            "cm.jt/cm.jalt require table_jump_config.jvt_writable=true because the architecture permits a read-only or constrained JVT",
        ));
    }

    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "table jump sequence",
                format!("failed to build `{asm}`: {error}"),
            )
        })
    };
    let table_base = IntegerRegister::new(30).expect("x30 is an architectural integer register");
    let saved_jvt = IntegerRegister::new(31).expect("x31 is an architectural integer register");
    let suffix = rng.random::<u64>();
    let table_label = format!(".Lriscv_jvt_table_{suffix:016x}");
    let setup_label = format!(".Lriscv_jvt_setup_{suffix:016x}");
    let target_label = format!(".Lriscv_jvt_target_{suffix:016x}");
    let entry_bytes = u32::from(config.xlen_bits() / 8);
    let zero_fill_bytes = u32::from(index).checked_mul(entry_bytes).ok_or_else(|| {
        RandomGenerationError::new("table jump sequence", "jump-table entry offset overflowed")
    })?;

    pre_instructions.push(T::from(PseudoInstruction::Jump {
        label: setup_label.clone(),
    }));
    pre_instructions.push(T::from(PseudoInstruction::Align { bytes: 64 }));
    pre_instructions.push(T::from(PseudoInstruction::Label {
        name: table_label.clone(),
    }));
    if zero_fill_bytes != 0 {
        pre_instructions.push(T::from(PseudoInstruction::ZeroFill {
            bytes: zero_fill_bytes,
        }));
    }
    pre_instructions.push(T::from(PseudoInstruction::SymbolAddress {
        symbol: target_label.clone(),
        xlen: config.isa_profile.xlen,
    }));
    pre_instructions.push(T::from(PseudoInstruction::Label { name: setup_label }));
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: table_base,
        label: table_label,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw {}, jvt, {}",
        saved_jvt.encode_asm(),
        table_base.encode_asm()
    ))?);

    let post_instructions = vec![decode(&format!(
        "csrrw x0, jvt, {}",
        saved_jvt.encode_asm()
    ))?];
    Ok((Some(target_label), post_instructions))
}

fn append_privileged_return_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    setup: Option<PrivilegedReturnSequenceOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(Option<String>, Vec<T>), RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(setup) = setup else {
        return Ok((None, Vec::new()));
    };
    if setup == PrivilegedReturnSequenceOperation::Debug
        && !config.privileged_return_config.external_debug_mode
    {
        return Err(RandomGenerationError::new(
            "privileged return sequence",
            "dret requires privileged_return_config.external_debug_mode=true because only an external Debug Module can enter Debug Mode and redirect execution to the generated DRET",
        ));
    }
    if setup != PrivilegedReturnSequenceOperation::Debug
        && !config.privileged_return_config.machine_mode_csr_access
    {
        let instructions = match setup {
            PrivilegedReturnSequenceOperation::Machine => "mret",
            PrivilegedReturnSequenceOperation::Supervisor => "sret",
            PrivilegedReturnSequenceOperation::ResumableNmi => "mnret",
            PrivilegedReturnSequenceOperation::Debug => {
                unreachable!("Debug return does not use the machine-mode CSR execution contract")
            }
        };
        return Err(RandomGenerationError::new(
            "privileged return sequence",
            format!(
                "{instructions} requires privileged_return_config.machine_mode_csr_access=true because its execution capsule begins in M-mode and uses Zicsr trap-state accesses"
            ),
        ));
    }
    if setup == PrivilegedReturnSequenceOperation::ResumableNmi
        && !config
            .privileged_return_config
            .software_constructed_rnmi_context
    {
        return Err(RandomGenerationError::new(
            "privileged return sequence",
            "mnret requires privileged_return_config.software_constructed_rnmi_context=true because the caller must explicitly permit writes to the Smrnmi return-state CSRs and the sticky NMIE transition",
        ));
    }

    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "privileged return sequence",
                format!("failed to build `{asm}`: {error}"),
            )
        })
    };

    match setup {
        PrivilegedReturnSequenceOperation::Machine => {
            // Keep the capsule independent of the random operand register window. These four
            // temporaries are framework state: the operand-free MRET cannot alias any of them.
            let controlled_status =
                IntegerRegister::new(27).expect("x27 is an architectural integer register");
            let saved_status =
                IntegerRegister::new(28).expect("x28 is an architectural integer register");
            let saved_epc =
                IntegerRegister::new(29).expect("x29 is an architectural integer register");
            let target =
                IntegerRegister::new(30).expect("x30 is an architectural integer register");
            let label = format!(".Lriscv_mret_{:016x}", rng.random::<u64>());

            pre_instructions.push(decode(&format!(
                "csrrci {}, mstatus, 8",
                saved_status.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mepc, x0",
                saved_epc.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: target,
                label: label.clone(),
            }));
            pre_instructions.push(decode(&format!("csrrw x0, mepc, {}", target.encode_asm()))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: controlled_status,
                // MPP=M and MPIE=MIE=0 make MRET remain in M-mode without opening an
                // interrupt window. The original mstatus is restored at the continuation.
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x1800),
                purpose: LoadImmediatePurpose::CsrValue,
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mstatus, {}",
                controlled_status.encode_asm()
            ))?);

            let post_instructions = vec![
                decode(&format!("csrrw x0, mepc, {}", saved_epc.encode_asm()))?,
                decode(&format!("csrrw x0, mstatus, {}", saved_status.encode_asm()))?,
            ];
            Ok((Some(label), post_instructions))
        }
        PrivilegedReturnSequenceOperation::ResumableNmi => {
            // Smrnmi explicitly permits software to write MNPP and mnepc, and MNRET has no
            // normative precondition that NMIE must already be zero. Construct an M-to-M
            // return so the real instruction reaches a local continuation without requiring
            // an externally injected RNMI. The wrapper restores mnepc and all restorable
            // mnstatus fields. NMIE is intentionally different: MNRET sets this sticky bit,
            // and a saved zero cannot be written back by software. Preserving that transition
            // is part of exercising the architectural instruction rather than a wrapper leak.
            let controlled_status =
                IntegerRegister::new(27).expect("x27 is an architectural integer register");
            let saved_status =
                IntegerRegister::new(28).expect("x28 is an architectural integer register");
            let saved_epc =
                IntegerRegister::new(29).expect("x29 is an architectural integer register");
            let target =
                IntegerRegister::new(30).expect("x30 is an architectural integer register");
            let label = format!(".Lriscv_mnret_{:016x}", rng.random::<u64>());

            pre_instructions.push(decode(&format!(
                "csrrs {}, mnstatus, x0",
                saved_status.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mnepc, x0",
                saved_epc.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: target,
                label: label.clone(),
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mnepc, {}",
                target.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: controlled_status,
                // MNPP=M keeps the return in M-mode. Writing zero to NMIE preserves either
                // incoming value because NMIE is write-one/sticky once set.
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x1800),
                purpose: LoadImmediatePurpose::CsrValue,
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mnstatus, {}",
                controlled_status.encode_asm()
            ))?);

            let post_instructions = vec![
                decode(&format!("csrrw x0, mnepc, {}", saved_epc.encode_asm()))?,
                decode(&format!(
                    "csrrw x0, mnstatus, {}",
                    saved_status.encode_asm()
                ))?,
            ];
            Ok((Some(label), post_instructions))
        }
        PrivilegedReturnSequenceOperation::Debug => {
            // DRET cannot be made legal by writing dcsr/dpc from M-mode. Load the local
            // continuation in x30 and deliberately enter Debug Mode through the preceding
            // EBREAK. The external controller named by the explicit contract must configure
            // dcsr.ebreakm, execute `csrrw x31, dpc, x30; jalr x0, x31, 0` from its Program
            // Buffer, and thereby fetch this generated DRET from executable memory while the
            // hart is still in Debug Mode. DRET then returns through dpc to this label.
            let continuation =
                IntegerRegister::new(30).expect("x30 is an architectural integer register");
            let label = format!(".Lriscv_dret_{:016x}", rng.random::<u64>());

            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: continuation,
                label: label.clone(),
            }));
            pre_instructions.push(decode("ebreak")?);

            Ok((Some(label), Vec::new()))
        }
        PrivilegedReturnSequenceOperation::Supervisor => {
            // SRET can lower privilege to S-mode, but there is no ordinary instruction that
            // raises privilege again. Install a private direct-mode M trap target, execute the
            // real SRET into a local S-mode continuation, and use an S-mode ECALL to return to a
            // controlled M-mode continuation. Interrupts and exception delegation stay disabled
            // throughout the capsule, and all replaced architectural state is restored before
            // generated code resumes.
            let saved_status =
                IntegerRegister::new(20).expect("x20 is an architectural integer register");
            let saved_sepc =
                IntegerRegister::new(21).expect("x21 is an architectural integer register");
            let saved_mtvec =
                IntegerRegister::new(22).expect("x22 is an architectural integer register");
            let saved_medeleg =
                IntegerRegister::new(23).expect("x23 is an architectural integer register");
            let saved_mepc =
                IntegerRegister::new(24).expect("x24 is an architectural integer register");
            let saved_mcause =
                IntegerRegister::new(25).expect("x25 is an architectural integer register");
            let saved_mtval =
                IntegerRegister::new(26).expect("x26 is an architectural integer register");
            let controlled_status =
                IntegerRegister::new(27).expect("x27 is an architectural integer register");
            let address =
                IntegerRegister::new(28).expect("x28 is an architectural integer register");
            let trap_address =
                IntegerRegister::new(29).expect("x29 is an architectural integer register");
            let suffix = rng.random::<u64>();
            let supervisor_label = format!(".Lriscv_sret_supervisor_{suffix:016x}");
            let trap_label = format!(".Lriscv_sret_trap_{suffix:016x}");
            let resume_label = format!(".Lriscv_sret_resume_{suffix:016x}");

            // CSRR(C)I saves the exact incoming mstatus and closes the machine-interrupt
            // window atomically. SPP=S, SPIE=0 and SIE=0 then make SRET enter S-mode with
            // interrupts disabled. MPRV is also cleared by the controlled value.
            pre_instructions.push(decode(&format!(
                "csrrci {}, mstatus, 8",
                saved_status.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, sepc, x0",
                saved_sepc.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mtvec, x0",
                saved_mtvec.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, medeleg, x0",
                saved_medeleg.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mepc, x0",
                saved_mepc.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mcause, x0",
                saved_mcause.encode_asm()
            ))?);
            pre_instructions.push(decode(&format!(
                "csrrs {}, mtval, x0",
                saved_mtval.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: address,
                label: supervisor_label.clone(),
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, sepc, {}",
                address.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: trap_address,
                label: trap_label.clone(),
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mtvec, {}",
                trap_address.encode_asm()
            ))?);
            pre_instructions.push(decode("csrrw x0, medeleg, x0")?);
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: controlled_status,
                // SPP=S with all interrupt-enable bits clear.
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x100),
                purpose: LoadImmediatePurpose::CsrValue,
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mstatus, {}",
                controlled_status.encode_asm()
            ))?);

            let post_instructions = vec![
                // This ECALL is deliberately executed in S-mode. medeleg=0 routes it to the
                // private M-mode handler instead of the surrounding program's trap handler.
                decode("ecall")?,
                T::from(PseudoInstruction::Align { bytes: 4 }),
                T::from(PseudoInstruction::Label { name: trap_label }),
                T::from(PseudoInstruction::LoadLabelAddress {
                    rd: address,
                    label: resume_label.clone(),
                }),
                decode(&format!("csrrw x0, mepc, {}", address.encode_asm()))?,
                T::from(PseudoInstruction::LoadImmediate {
                    rd: controlled_status,
                    // MPP=M and MPIE=MIE=0 make the handler's MRET reach the local
                    // M-mode continuation without opening an interrupt window.
                    immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x1800),
                    purpose: LoadImmediatePurpose::CsrValue,
                }),
                decode(&format!(
                    "csrrw x0, mstatus, {}",
                    controlled_status.encode_asm()
                ))?,
                decode("mret")?,
                T::from(PseudoInstruction::Label { name: resume_label }),
                decode(&format!("csrrw x0, mtval, {}", saved_mtval.encode_asm()))?,
                decode(&format!("csrrw x0, mcause, {}", saved_mcause.encode_asm()))?,
                decode(&format!("csrrw x0, mepc, {}", saved_mepc.encode_asm()))?,
                decode(&format!("csrrw x0, sepc, {}", saved_sepc.encode_asm()))?,
                decode(&format!(
                    "csrrw x0, medeleg, {}",
                    saved_medeleg.encode_asm()
                ))?,
                decode(&format!("csrrw x0, mtvec, {}", saved_mtvec.encode_asm()))?,
                // Restore mstatus last so an originally enabled MIE cannot fire while the
                // capsule still owns mtvec or delegation state.
                decode(&format!("csrrw x0, mstatus, {}", saved_status.encode_asm()))?,
            ];
            Ok((Some(supervisor_label), post_instructions))
        }
    }
}

fn append_stack_frame_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    _main_instruction: &T,
    setup: Option<StackFrameSequenceSetup>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Option<String>, RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(setup) = setup else {
        return Ok(None);
    };

    let stack_pointer = stack_pointer_for_sequence(setup, rng, config)?;
    let sp = IntegerRegister::new(2).expect("x2 is an architectural integer register");
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: sp,
        immediate: XLenImmediate::from_address(stack_pointer),
        purpose: LoadImmediatePurpose::BaseAddress,
    }));

    if setup.operation != StackFrameSequenceOperation::PopReturn {
        return Ok(None);
    }

    let scratch = random_nonzero_integer_register_excluding(rng, config, &[2])?;
    let label = format!(".Lriscv_stack_return_{:016x}", rng.random::<u64>());
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: scratch,
        label: label.clone(),
    }));

    let word_bytes = u64::from(config.xlen_bits() / 8);
    let restored_bytes = u64::from(setup.register_count)
        .checked_mul(word_bytes)
        .ok_or_else(|| {
            RandomGenerationError::new("stack-frame sequence", "restored byte count overflowed")
        })?;
    let return_address_offset = u64::from(setup.stack_adjustment)
        .checked_sub(restored_bytes)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "stack-frame sequence",
                format!(
                    "stack adjustment {} is smaller than {} restored bytes",
                    setup.stack_adjustment, restored_bytes
                ),
            )
        })?;
    let return_address_offset = i64::try_from(return_address_offset).map_err(|_| {
        RandomGenerationError::new(
            "stack-frame sequence",
            "return-address stack offset exceeds i64",
        )
    })?;
    let store_mnemonic = match config.isa_profile.xlen {
        XLen::X32 => "sw",
        XLen::X64 => "sd",
    };
    let store_asm = format!(
        "{store_mnemonic} {}, {return_address_offset}({})",
        scratch.encode_asm(),
        sp.encode_asm()
    );
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let store = T::decode_asm_with_context(&store_asm, ctx).map_err(|error| {
        RandomGenerationError::new(
            "stack-frame sequence",
            format!("failed to build `{store_asm}`: {error}"),
        )
    })?;
    pre_instructions.push(store);

    Ok(Some(label))
}

fn stack_pointer_for_sequence<R: rand::Rng>(
    setup: StackFrameSequenceSetup,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<XLenAddress, RandomGenerationError> {
    let (memory_min, memory_max) = config.memory_access_config.memory_base_address_range;
    if memory_min > memory_max {
        return Err(RandomGenerationError::new(
            "stack-frame sequence",
            format!("invalid memory range {memory_min:#x}..={memory_max:#x}"),
        ));
    }

    let adjustment = u64::from(setup.stack_adjustment);
    let (candidate_min, candidate_max) = match setup.operation {
        StackFrameSequenceOperation::Push => (
            memory_min.checked_add(adjustment).ok_or_else(|| {
                RandomGenerationError::new(
                    "stack-frame sequence",
                    "minimum push stack pointer overflowed",
                )
            })?,
            memory_max,
        ),
        StackFrameSequenceOperation::Pop | StackFrameSequenceOperation::PopReturn => (
            memory_min,
            memory_max.checked_sub(adjustment).ok_or_else(|| {
                RandomGenerationError::new(
                    "stack-frame sequence",
                    format!(
                        "memory range {memory_min:#x}..={memory_max:#x} is too small for {}-byte pop frame",
                        setup.stack_adjustment
                    ),
                )
            })?,
        ),
    };

    const STACK_ALIGNMENT: u64 = 16;
    let first = candidate_min
        .div_ceil(STACK_ALIGNMENT)
        .checked_mul(STACK_ALIGNMENT)
        .ok_or_else(|| {
            RandomGenerationError::new("stack-frame sequence", "aligned stack minimum overflowed")
        })?;
    let last = (candidate_max / STACK_ALIGNMENT) * STACK_ALIGNMENT;
    if first > last {
        return Err(RandomGenerationError::new(
            "stack-frame sequence",
            format!(
                "memory range {memory_min:#x}..={memory_max:#x} contains no aligned stack pointer for a {}-byte frame",
                setup.stack_adjustment
            ),
        ));
    }

    let slot_count = (last - first) / STACK_ALIGNMENT;
    let value = if crate::should_prefer_edge_case(rng, config, true) {
        if rng.random::<bool>() { first } else { last }
    } else {
        first + rng.random_range(0..=slot_count) * STACK_ALIGNMENT
    };
    XLenAddress::from_u64_for(config.isa_profile, value)
}

fn random_nonzero_integer_register<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig,
) -> Result<IntegerRegister, RandomGenerationError> {
    let (configured_min, configured_max) =
        config.register_operand_config.integer_register_number_range;
    let min = configured_min.max(1);
    let max = configured_max.min(31);
    if min > max {
        return Err(RandomGenerationError::new(
            "indirect control-flow target",
            format!(
                "integer register range {configured_min}..={configured_max} contains no nonzero architectural register"
            ),
        ));
    }

    IntegerRegister::new(rng.random_range(min..=max)).map_err(|error| {
        RandomGenerationError::new(
            "indirect control-flow target",
            format!("failed to construct a nonzero target register: {error}"),
        )
    })
}

fn random_nonzero_integer_register_excluding<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig,
    excluded: &[u8],
) -> Result<IntegerRegister, RandomGenerationError> {
    let (configured_min, configured_max) =
        config.register_operand_config.integer_register_number_range;
    let candidates = (configured_min.max(1)..=configured_max.min(31))
        .filter(|number| !excluded.contains(number))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "stack-frame sequence",
            format!(
                "integer register range {configured_min}..={configured_max} contains no scratch register outside {excluded:?}"
            ),
        ));
    }
    let number = candidates[rng.random_range(0..candidates.len())];
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "stack-frame sequence",
            format!("failed to construct scratch register x{number}: {error}"),
        )
    })
}

/// Trait for types that have a memory-aware const generic parameter
pub trait MemoryAware {
    /// Returns true if this type is memory-aware (needs immediate range constraints)
    fn is_memory_aware() -> bool;
}

/// Trait implemented by instruction structs and enums that describe memory accesses.
///
/// Implementors can return the runtime value of their offset operand (if any).
pub trait MemoryAccessInstruction {
    /// Returns the offset operand value (in signed 64-bit form) when present.
    fn offset_operand_value(&self) -> Option<i64>;
}

/// Numbering space used when setting a register operand at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegisterNumbering {
    /// Use the register type's encoded/newtype-local number directly.
    Encoded,
    /// Use the architectural physical register number (for example `x18` / `f9` / `v3`).
    Physical,
}

/// Runtime role metadata for a register operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeRegisterRole {
    Plain,
    MemoryBase,
    SavedAlias,
}

/// Runtime usage metadata for an operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeOperandUsage {
    Destination,
    Source,
    MemoryBase,
    MemoryOffset,
    CsrAddress,
    Aggregate,
    SyntaxOnly,
}

/// Runtime description of a concrete architectural register value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegister {
    pub bank: RegisterBank,
    pub render_style: RegisterRenderStyle,
    pub encoded_number: u8,
    pub physical_number: u8,
}

impl Display for RuntimeRegister {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(
            &RegisterDisplayName {
                bank: self.bank,
                render_style: self.render_style,
                number: self.encoded_number,
            },
            f,
        )
    }
}

/// Small display wrapper used by runtime register metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterDisplayName {
    bank: RegisterBank,
    render_style: RegisterRenderStyle,
    number: u8,
}

impl Display for RegisterDisplayName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.render_style {
            RegisterRenderStyle::Integer => write!(f, "x{}", self.number),
            RegisterRenderStyle::FloatingPoint => write!(f, "f{}", self.number),
            RegisterRenderStyle::Vector => write!(f, "v{}", self.number),
            RegisterRenderStyle::SavedInteger => write!(f, "s{}", self.number),
        }
    }
}

/// Assignment request used when rewriting a register operand uniformly at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegisterAssignment {
    pub bank: RegisterBank,
    pub number: u8,
    pub numbering: RegisterNumbering,
}

/// Runtime description of a register operand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRegisterOperand {
    pub name: &'static str,
    pub usage: RuntimeOperandUsage,
    pub role: RuntimeRegisterRole,
    pub register: RuntimeRegister,
}

/// Runtime description of a memory operand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeMemoryOperand {
    pub index: usize,
    pub base_register_operand_name: Option<&'static str>,
    pub base_register: Option<RuntimeRegisterOperand>,
    pub fixed_base: Option<RuntimeMemoryBase>,
    pub offset_operand_name: Option<&'static str>,
    pub offset_value: Option<i64>,
}

impl RuntimeMemoryOperand {
    pub fn effective_address_from_base_value(&self, base_value: u64) -> Option<u64> {
        let offset = self.offset_value.unwrap_or(0);
        if offset >= 0 {
            base_value.checked_add(offset as u64)
        } else {
            base_value.checked_sub(offset.unsigned_abs())
        }
    }
}

/// Fixed memory base anchors that are encoded by the ISA form instead of an operand field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeMemoryBase {
    Register(RuntimeRegister),
    ProgramCounter,
}

/// Partial update for a memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RuntimeMemoryOperandPatch {
    pub base_register: Option<RuntimeRegisterAssignment>,
    pub offset_value: Option<i64>,
}

/// Errors produced while rewriting instruction operands through the uniform runtime API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperandAccessError {
    pub target: String,
    pub message: String,
}

impl OperandAccessError {
    pub fn new(target: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            message: message.into(),
        }
    }

    pub fn missing_register_operand(name: &str) -> Self {
        Self::new(
            format!("register operand `{name}`"),
            "instruction does not expose a register operand with this name",
        )
    }

    pub fn missing_memory_operand(index: usize) -> Self {
        Self::new(
            format!("memory operand #{index}"),
            "instruction does not expose a memory operand with this index",
        )
    }
}

impl Display for OperandAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.target, self.message)
    }
}

impl std::error::Error for OperandAccessError {}

/// Uniform runtime access to register and memory operands without hand-written enum matching.
pub trait RuntimeOperandAccess {
    fn register_operands(&self) -> Vec<RuntimeRegisterOperand> {
        Vec::new()
    }

    fn memory_operands(&self) -> Vec<RuntimeMemoryOperand> {
        Vec::new()
    }

    fn set_register_operand(
        &mut self,
        operand_name: &str,
        _register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::missing_register_operand(operand_name))
    }

    fn set_memory_operand(
        &mut self,
        index: usize,
        _patch: RuntimeMemoryOperandPatch,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::missing_memory_operand(index))
    }

    fn set_memory_base_register(
        &mut self,
        index: usize,
        register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        self.set_memory_operand(
            index,
            RuntimeMemoryOperandPatch {
                base_register: Some(register),
                offset_value: None,
            },
        )
    }

    fn set_memory_offset_value(
        &mut self,
        index: usize,
        offset_value: i64,
    ) -> Result<bool, OperandAccessError> {
        self.set_memory_operand(
            index,
            RuntimeMemoryOperandPatch {
                base_register: None,
                offset_value: Some(offset_value),
            },
        )
    }
}

/// Trait for mutating numeric operands while keeping register numbers stable.
pub trait NumericOperandMutation {
    /// Attempt to mutate one or more numeric operands in-place.
    /// Returns true if any operand was changed.
    fn mutate_numeric_operands<R: rand::Rng>(&mut self, rng: &mut R, config: &RandomConfig)
    -> bool;
}
