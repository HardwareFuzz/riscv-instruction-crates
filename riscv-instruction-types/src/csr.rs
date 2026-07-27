use crate::{
    AsmDecode, AsmEncode, AsmParseError, CsrSelectionConfig, NumericOperandMutation, Random,
    RandomConfig, RandomGenerationError,
};
use rand::Rng;
use rand::seq::IndexedRandom as _;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CsrDomain {
    Machine,
    Pmp,
    Supervisor,
    Hypervisor,
    VirtualSupervisor,
    Rnmi,
    Floating,
    Vector,
    Debug,
    TableJump,
}

impl CsrDomain {
    fn enabled(self, cfg: &CsrSelectionConfig) -> bool {
        match self {
            Self::Machine => cfg.machine_csr_operands_enabled,
            Self::Pmp => cfg.pmp_csr_operands_enabled,
            Self::Supervisor => cfg.supervisor_csr_operands_enabled,
            Self::Hypervisor => cfg.hypervisor_csr_operands_enabled,
            Self::VirtualSupervisor => cfg.virtual_supervisor_csr_operands_enabled,
            Self::Rnmi => cfg.rnmi_csr_operands_enabled,
            Self::Floating => cfg.floating_csr_operands_enabled,
            Self::Vector => cfg.vector_csr_operands_enabled,
            Self::Debug => cfg.debug_csr_operands_enabled,
            Self::TableJump => cfg.table_jump_csr_operands_enabled,
        }
    }
}

fn validate_enabled_csr_domains(
    config: &RandomConfig,
    target: &'static str,
) -> Result<(), RandomGenerationError> {
    let selected = &config.csr_selection_config;
    let execution = &config.csr_execution_config;
    let any_non_debug_domain = [
        CsrDomain::Machine,
        CsrDomain::Pmp,
        CsrDomain::Supervisor,
        CsrDomain::Hypervisor,
        CsrDomain::VirtualSupervisor,
        CsrDomain::Rnmi,
        CsrDomain::Floating,
        CsrDomain::Vector,
        CsrDomain::TableJump,
    ]
    .into_iter()
    .any(|domain| domain.enabled(selected));

    if any_non_debug_domain && !execution.machine_mode_access {
        return Err(RandomGenerationError::new(
            target,
            "enabled non-Debug CSR operands require csr_execution_config.machine_mode_access=true",
        ));
    }
    if selected.debug_csr_operands_enabled && !execution.debug_mode_access {
        return Err(RandomGenerationError::new(
            target,
            "debug CSR operands require csr_execution_config.debug_mode_access=true; DRET-only external debug support is not sufficient",
        ));
    }
    if selected.floating_csr_operands_enabled && !execution.floating_state_enabled {
        return Err(RandomGenerationError::new(
            target,
            "floating CSR operands require csr_execution_config.floating_state_enabled=true",
        ));
    }
    if selected.vector_csr_operands_enabled && !execution.vector_state_enabled {
        return Err(RandomGenerationError::new(
            target,
            "vector CSR operands require csr_execution_config.vector_state_enabled=true",
        ));
    }
    if selected.pmp_csr_operands_enabled && !execution.pmp_entries_unlocked {
        return Err(RandomGenerationError::new(
            target,
            "PMP CSR operands require csr_execution_config.pmp_entries_unlocked=true",
        ));
    }
    if selected.table_jump_csr_operands_enabled && !config.table_jump_config.jvt_writable {
        return Err(RandomGenerationError::new(
            target,
            "JVT CSR operands require table_jump_config.jvt_writable=true",
        ));
    }
    Ok(())
}

// Readable/Writable CSR selectors share the same “pick one allowed CSR from config”
// random/mutation behavior; only the enum type and empty-set message differ.
macro_rules! impl_filtered_csr_selector {
    ($type_name:ident, $empty_message:literal) => {
        impl Random for $type_name {
            type Output = Self;

            fn random_with_rng<R: Rng>(
                rng: &mut R,
                config: &RandomConfig,
            ) -> Result<Self::Output, RandomGenerationError> {
                config.validate()?;
                validate_enabled_csr_domains(config, stringify!($type_name))?;
                Self::random_enabled(rng, config).ok_or_else(|| {
                    RandomGenerationError::new(stringify!($type_name), $empty_message)
                })
            }
        }

        impl NumericOperandMutation for $type_name {
            fn mutate_numeric_operands<R: Rng>(
                &mut self,
                rng: &mut R,
                config: &RandomConfig,
            ) -> bool {
                if validate_enabled_csr_domains(config, stringify!($type_name)).is_err() {
                    return false;
                }
                if let Some(next) = Self::random_enabled(rng, config) {
                    let changed = next != *self;
                    *self = next;
                    return changed;
                }
                false
            }
        }
    };
}

/// Writable CSRs that the generator can legally target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WritableCsr {
    Mstatus,
    Misa,
    Mtvec,
    Medeleg,
    Mideleg,
    Mie,
    Mip,
    Mscratch,
    Mepc,
    Mcause,
    Mtval,
    Mcounteren,
    Menvcfg,
    Menvcfgh,
    Mtval2,
    Pmpcfg0,
    Pmpcfg1,
    Pmpcfg2,
    Pmpcfg3,
    Pmpaddr0,
    Pmpaddr1,
    Pmpaddr2,
    Pmpaddr3,
    Pmpaddr4,
    Pmpaddr5,
    Pmpaddr6,
    Pmpaddr7,
    Pmpaddr8,
    Pmpaddr9,
    Pmpaddr10,
    Pmpaddr11,
    Pmpaddr12,
    Pmpaddr13,
    Pmpaddr14,
    Pmpaddr15,
    Scounteren,
    Sstatus,
    Sie,
    Sip,
    Stvec,
    Sscratch,
    Sepc,
    Scause,
    Stval,
    Satp,
    Vstart,
    Vxrm,
    Vxsat,
    Fflags,
    Frm,
    Fcsr,
    Dcsr,
    Dpc,
    Dscratch0,
    Dscratch1,
    Hstatus,
    Hedeleg,
    Hideleg,
    Hie,
    Hip,
    Hvip,
    Hgeie,
    Hvictl,
    Htval,
    Htinst,
    Hgatp,
    Henvcfg,
    Henvcfgh,
    Hcounteren,
    Htimedelta,
    Htimedeltah,
    Vsstatus,
    Vsie,
    Vsip,
    Vstvec,
    Vsscratch,
    Vsepc,
    Vscause,
    Vstval,
    Vsatp,
    Mnstatus,
    Mnscratch,
    Mnepc,
    Mncause,
    Jvt,
}

const WRITABLE_CSRS: &[WritableCsr] = &[
    WritableCsr::Mstatus,
    WritableCsr::Misa,
    WritableCsr::Mtvec,
    WritableCsr::Medeleg,
    WritableCsr::Mideleg,
    WritableCsr::Mie,
    WritableCsr::Mip,
    WritableCsr::Mscratch,
    WritableCsr::Mepc,
    WritableCsr::Mcause,
    WritableCsr::Mtval,
    WritableCsr::Mcounteren,
    WritableCsr::Menvcfg,
    WritableCsr::Menvcfgh,
    WritableCsr::Mtval2,
    WritableCsr::Pmpcfg0,
    WritableCsr::Pmpcfg1,
    WritableCsr::Pmpcfg2,
    WritableCsr::Pmpcfg3,
    WritableCsr::Pmpaddr0,
    WritableCsr::Pmpaddr1,
    WritableCsr::Pmpaddr2,
    WritableCsr::Pmpaddr3,
    WritableCsr::Pmpaddr4,
    WritableCsr::Pmpaddr5,
    WritableCsr::Pmpaddr6,
    WritableCsr::Pmpaddr7,
    WritableCsr::Pmpaddr8,
    WritableCsr::Pmpaddr9,
    WritableCsr::Pmpaddr10,
    WritableCsr::Pmpaddr11,
    WritableCsr::Pmpaddr12,
    WritableCsr::Pmpaddr13,
    WritableCsr::Pmpaddr14,
    WritableCsr::Pmpaddr15,
    WritableCsr::Scounteren,
    WritableCsr::Sstatus,
    WritableCsr::Sie,
    WritableCsr::Sip,
    WritableCsr::Stvec,
    WritableCsr::Sscratch,
    WritableCsr::Sepc,
    WritableCsr::Scause,
    WritableCsr::Stval,
    WritableCsr::Satp,
    WritableCsr::Vstart,
    WritableCsr::Vxrm,
    WritableCsr::Vxsat,
    WritableCsr::Fflags,
    WritableCsr::Frm,
    WritableCsr::Fcsr,
    WritableCsr::Dcsr,
    WritableCsr::Dpc,
    WritableCsr::Dscratch0,
    WritableCsr::Dscratch1,
    WritableCsr::Hstatus,
    WritableCsr::Hedeleg,
    WritableCsr::Hideleg,
    WritableCsr::Hie,
    WritableCsr::Hip,
    WritableCsr::Hvip,
    WritableCsr::Hgeie,
    WritableCsr::Hvictl,
    WritableCsr::Htval,
    WritableCsr::Htinst,
    WritableCsr::Hgatp,
    WritableCsr::Henvcfg,
    WritableCsr::Henvcfgh,
    WritableCsr::Hcounteren,
    WritableCsr::Htimedelta,
    WritableCsr::Htimedeltah,
    WritableCsr::Vsstatus,
    WritableCsr::Vsie,
    WritableCsr::Vsip,
    WritableCsr::Vstvec,
    WritableCsr::Vsscratch,
    WritableCsr::Vsepc,
    WritableCsr::Vscause,
    WritableCsr::Vstval,
    WritableCsr::Vsatp,
    WritableCsr::Mnstatus,
    WritableCsr::Mnscratch,
    WritableCsr::Mnepc,
    WritableCsr::Mncause,
    WritableCsr::Jvt,
];

impl WritableCsr {
    fn domain(self) -> CsrDomain {
        match self {
            Self::Mstatus
            | Self::Misa
            | Self::Mtvec
            | Self::Mie
            | Self::Mip
            | Self::Mscratch
            | Self::Mepc
            | Self::Mcause
            | Self::Mtval
            | Self::Mcounteren
            | Self::Menvcfg
            | Self::Menvcfgh
            | Self::Mtval2 => CsrDomain::Machine,
            Self::Pmpcfg0
            | Self::Pmpcfg1
            | Self::Pmpcfg2
            | Self::Pmpcfg3
            | Self::Pmpaddr0
            | Self::Pmpaddr1
            | Self::Pmpaddr2
            | Self::Pmpaddr3
            | Self::Pmpaddr4
            | Self::Pmpaddr5
            | Self::Pmpaddr6
            | Self::Pmpaddr7
            | Self::Pmpaddr8
            | Self::Pmpaddr9
            | Self::Pmpaddr10
            | Self::Pmpaddr11
            | Self::Pmpaddr12
            | Self::Pmpaddr13
            | Self::Pmpaddr14
            | Self::Pmpaddr15 => CsrDomain::Pmp,
            Self::Medeleg
            | Self::Mideleg
            | Self::Scounteren
            | Self::Sstatus
            | Self::Sie
            | Self::Sip
            | Self::Stvec
            | Self::Sscratch
            | Self::Sepc
            | Self::Scause
            | Self::Stval
            | Self::Satp => CsrDomain::Supervisor,
            Self::Hstatus
            | Self::Hedeleg
            | Self::Hideleg
            | Self::Hie
            | Self::Hip
            | Self::Hvip
            | Self::Hgeie
            | Self::Hvictl
            | Self::Htval
            | Self::Htinst
            | Self::Hgatp
            | Self::Henvcfg
            | Self::Henvcfgh
            | Self::Hcounteren
            | Self::Htimedelta
            | Self::Htimedeltah => CsrDomain::Hypervisor,
            Self::Vsstatus
            | Self::Vsie
            | Self::Vsip
            | Self::Vstvec
            | Self::Vsscratch
            | Self::Vsepc
            | Self::Vscause
            | Self::Vstval
            | Self::Vsatp => CsrDomain::VirtualSupervisor,
            Self::Mnstatus | Self::Mnscratch | Self::Mnepc | Self::Mncause => CsrDomain::Rnmi,
            Self::Vstart | Self::Vxrm | Self::Vxsat => CsrDomain::Vector,
            Self::Fflags | Self::Frm | Self::Fcsr => CsrDomain::Floating,
            Self::Dcsr | Self::Dpc | Self::Dscratch0 | Self::Dscratch1 => CsrDomain::Debug,
            Self::Jvt => CsrDomain::TableJump,
        }
    }

    /// Parse a CSR name (lowercase assembly mnemonic) back into a writable CSR variant.
    pub fn from_name(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let needle = name.trim().to_ascii_lowercase();
        WRITABLE_CSRS
            .iter()
            .copied()
            .find(|csr| csr.encode_asm() == needle)
    }

    fn is_enabled(&self, cfg: &CsrSelectionConfig) -> bool {
        self.domain().enabled(cfg)
    }

    fn is_available_for_profile(self, config: &RandomConfig) -> bool {
        match self {
            // RV32 exposes the high half of split XLEN-wide CSRs and all four
            // 32-bit pmpcfg CSRs. RV64 uses the even pmpcfg CSRs and does not
            // expose the split high-half aliases.
            Self::Menvcfgh | Self::Pmpcfg1 | Self::Pmpcfg3 | Self::Henvcfgh | Self::Htimedeltah => {
                config.is_rv32()
            }
            _ => true,
        }
    }

    pub(crate) fn validate_write_execution(
        self,
        config: &RandomConfig,
    ) -> Result<(), RandomGenerationError> {
        let execution = &config.csr_execution_config;
        if !self.is_available_for_profile(config) {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                format!(
                    "{} is not available for RV{}",
                    self.encode_asm(),
                    config.xlen_bits()
                ),
            ));
        }
        if !execution.linearize_writes {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                "writable CSR instructions require csr_execution_config.linearize_writes=true",
            ));
        }
        match self.domain() {
            CsrDomain::Debug if !execution.debug_mode_access => {
                return Err(RandomGenerationError::new(
                    "CSR write sequence",
                    format!(
                        "{} requires csr_execution_config.debug_mode_access=true",
                        self.encode_asm()
                    ),
                ));
            }
            CsrDomain::Debug => {}
            _ if !execution.machine_mode_access => {
                return Err(RandomGenerationError::new(
                    "CSR write sequence",
                    format!(
                        "{} requires csr_execution_config.machine_mode_access=true",
                        self.encode_asm()
                    ),
                ));
            }
            _ => {}
        }
        if self.domain() == CsrDomain::Floating && !execution.floating_state_enabled {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                format!(
                    "{} requires csr_execution_config.floating_state_enabled=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::Vector && !execution.vector_state_enabled {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                format!(
                    "{} requires csr_execution_config.vector_state_enabled=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::Pmp && !execution.pmp_entries_unlocked {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                format!(
                    "{} requires csr_execution_config.pmp_entries_unlocked=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::TableJump && !config.table_jump_config.jvt_writable {
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                "jvt requires table_jump_config.jvt_writable=true",
            ));
        }
        Ok(())
    }

    /// Randomly pick one writable CSR variant allowed by the provided extensions.
    pub fn random_enabled<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> Option<Self> {
        let choices: Vec<_> = WRITABLE_CSRS
            .iter()
            .copied()
            .filter(|csr| csr.is_enabled(&config.csr_selection_config))
            .filter(|csr| csr.is_available_for_profile(config))
            .collect();
        choices.choose(rng).copied()
    }

    /// Generate a random legal value for the current CSR variant.
    pub fn random_legal_value<R: Rng + ?Sized>(&self, rng: &mut R, config: &RandomConfig) -> u64 {
        match self {
            Self::Mstatus => random_mstatus(rng, config),
            Self::Misa => random_misa(rng, config),
            Self::Mtvec => random_mtvec(rng),
            Self::Medeleg => random_masked(rng, MEDELEG_MASK),
            Self::Mideleg => random_masked(rng, MIDELEG_MASK),
            Self::Mie | Self::Mip => random_masked(rng, INTERRUPT_MASK),
            Self::Mscratch => rng.random::<u64>(),
            Self::Mepc => random_epc(rng),
            Self::Mcause => random_cause(rng, config),
            Self::Mtval => rng.random::<u64>(),
            Self::Mcounteren => random_masked(rng, HPM_MASK),
            Self::Menvcfg | Self::Menvcfgh => random_menvcfg(rng),
            Self::Mtval2 => rng.random::<u64>(),
            Self::Pmpcfg0 | Self::Pmpcfg1 | Self::Pmpcfg2 | Self::Pmpcfg3 => {
                random_pmpcfg(rng, config)
            }
            Self::Pmpaddr0
            | Self::Pmpaddr1
            | Self::Pmpaddr2
            | Self::Pmpaddr3
            | Self::Pmpaddr4
            | Self::Pmpaddr5
            | Self::Pmpaddr6
            | Self::Pmpaddr7
            | Self::Pmpaddr8
            | Self::Pmpaddr9
            | Self::Pmpaddr10
            | Self::Pmpaddr11
            | Self::Pmpaddr12
            | Self::Pmpaddr13
            | Self::Pmpaddr14
            | Self::Pmpaddr15 => random_pmpaddr(rng, config),
            Self::Scounteren => random_masked(rng, HPM_MASK),
            Self::Sstatus => random_sstatus(rng, config),
            Self::Sie | Self::Sip => random_masked(rng, SUPERVISOR_INTERRUPT_MASK),
            Self::Stvec => random_mtvec(rng),
            Self::Sscratch => rng.random::<u64>(),
            Self::Sepc => random_epc(rng),
            Self::Scause => random_cause(rng, config),
            Self::Stval => rng.random::<u64>(),
            Self::Satp => random_satp(rng, config),
            Self::Vstart => random_vstart(rng),
            Self::Vxrm => random_vxrm(rng),
            Self::Vxsat => random_vxsat(rng),
            Self::Fflags => random_fflags(rng),
            Self::Frm => random_frm(rng),
            Self::Fcsr => random_fcsr(rng),
            Self::Dcsr => random_dcsr(rng),
            Self::Dpc => random_epc(rng),
            Self::Dscratch0 | Self::Dscratch1 => rng.random::<u64>(),
            Self::Hstatus => random_hstatus(rng, config),
            Self::Hedeleg => random_masked(rng, HEDELEG_MASK),
            Self::Hideleg => random_masked(rng, HIDELEG_MASK),
            Self::Hie | Self::Hip | Self::Hvip | Self::Hgeie => {
                random_masked(rng, HYPERVISOR_INTERRUPT_MASK)
            }
            Self::Hvictl => random_hvictl(rng),
            Self::Htval | Self::Htinst => rng.random::<u64>(),
            Self::Hgatp => random_hgatp(rng, config),
            Self::Henvcfg | Self::Henvcfgh => random_henvcfg(rng),
            Self::Hcounteren => random_masked(rng, HPM_MASK),
            Self::Htimedelta | Self::Htimedeltah => rng.random::<u64>(),
            Self::Vsstatus => random_sstatus(rng, config),
            Self::Vsie | Self::Vsip => random_masked(rng, SUPERVISOR_INTERRUPT_MASK),
            Self::Vstvec => random_mtvec(rng),
            Self::Vsscratch => rng.random::<u64>(),
            Self::Vsepc => random_epc(rng),
            Self::Vscause => random_cause(rng, config),
            Self::Vstval => rng.random::<u64>(),
            Self::Vsatp => random_satp(rng, config),
            Self::Mnstatus => random_mnstatus(rng, config),
            Self::Mnscratch => rng.random::<u64>(),
            Self::Mnepc => random_epc(rng),
            Self::Mncause => random_cause(rng, config),
            Self::Jvt => rng.random::<u64>() & !0x3f,
        }
    }
}

impl_filtered_csr_selector!(
    WritableCsr,
    "no writable CSR enabled for current extension filter"
);

impl AsmEncode for WritableCsr {
    fn encode_asm(&self) -> String {
        let mut name = format!("{:?}", self);
        name.make_ascii_lowercase();
        name
    }
}

/// CSRs that must exist per the privileged specification and are always readable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadableCsr {
    Mstatus,
    Misa,
    Mtvec,
    Medeleg,
    Mideleg,
    Mie,
    Mip,
    Mscratch,
    Mepc,
    Mcause,
    Mtval,
    Mcounteren,
    Menvcfg,
    Menvcfgh,
    Mtval2,
    Pmpcfg0,
    Pmpcfg1,
    Pmpcfg2,
    Pmpcfg3,
    Pmpaddr0,
    Pmpaddr1,
    Pmpaddr2,
    Pmpaddr3,
    Pmpaddr4,
    Pmpaddr5,
    Pmpaddr6,
    Pmpaddr7,
    Pmpaddr8,
    Pmpaddr9,
    Pmpaddr10,
    Pmpaddr11,
    Pmpaddr12,
    Pmpaddr13,
    Pmpaddr14,
    Pmpaddr15,
    Scounteren,
    Satp,
    Vtype,
    Vstart,
    Vxrm,
    Vxsat,
    Fflags,
    Frm,
    Fcsr,
    Dcsr,
    Dpc,
    Dscratch0,
    Dscratch1,
    Cycle,
    Instret,
    Time,
    Mhartid,
    Mvendorid,
    Marchid,
    Mimpid,
    Sstatus,
    Sie,
    Sip,
    Stvec,
    Sscratch,
    Sepc,
    Scause,
    Stval,
    Hstatus,
    Hedeleg,
    Hideleg,
    Hie,
    Hip,
    Hvip,
    Hgeie,
    Hgeip,
    Hvictl,
    Htval,
    Htinst,
    Hgatp,
    Henvcfg,
    Henvcfgh,
    Hcounteren,
    Htimedelta,
    Htimedeltah,
    Vsstatus,
    Vsie,
    Vsip,
    Vstvec,
    Vsscratch,
    Vsepc,
    Vscause,
    Vstval,
    Vsatp,
    Mnstatus,
    Mnscratch,
    Mnepc,
    Mncause,
    Vl,
    Vlenb,
    Jvt,
}

const READABLE_CSRS: &[ReadableCsr] = &[
    ReadableCsr::Mstatus,
    ReadableCsr::Misa,
    ReadableCsr::Mtvec,
    ReadableCsr::Medeleg,
    ReadableCsr::Mideleg,
    ReadableCsr::Mie,
    ReadableCsr::Mip,
    ReadableCsr::Mscratch,
    ReadableCsr::Mepc,
    ReadableCsr::Mcause,
    ReadableCsr::Mtval,
    ReadableCsr::Mcounteren,
    ReadableCsr::Menvcfg,
    ReadableCsr::Menvcfgh,
    ReadableCsr::Mtval2,
    ReadableCsr::Pmpcfg0,
    ReadableCsr::Pmpcfg1,
    ReadableCsr::Pmpcfg2,
    ReadableCsr::Pmpcfg3,
    ReadableCsr::Pmpaddr0,
    ReadableCsr::Pmpaddr1,
    ReadableCsr::Pmpaddr2,
    ReadableCsr::Pmpaddr3,
    ReadableCsr::Pmpaddr4,
    ReadableCsr::Pmpaddr5,
    ReadableCsr::Pmpaddr6,
    ReadableCsr::Pmpaddr7,
    ReadableCsr::Pmpaddr8,
    ReadableCsr::Pmpaddr9,
    ReadableCsr::Pmpaddr10,
    ReadableCsr::Pmpaddr11,
    ReadableCsr::Pmpaddr12,
    ReadableCsr::Pmpaddr13,
    ReadableCsr::Pmpaddr14,
    ReadableCsr::Pmpaddr15,
    ReadableCsr::Scounteren,
    ReadableCsr::Satp,
    ReadableCsr::Vtype,
    ReadableCsr::Vstart,
    ReadableCsr::Vxrm,
    ReadableCsr::Vxsat,
    ReadableCsr::Fflags,
    ReadableCsr::Frm,
    ReadableCsr::Fcsr,
    ReadableCsr::Dcsr,
    ReadableCsr::Dpc,
    ReadableCsr::Dscratch0,
    ReadableCsr::Dscratch1,
    ReadableCsr::Cycle,
    ReadableCsr::Instret,
    ReadableCsr::Time,
    ReadableCsr::Mhartid,
    ReadableCsr::Mvendorid,
    ReadableCsr::Marchid,
    ReadableCsr::Mimpid,
    ReadableCsr::Sstatus,
    ReadableCsr::Sie,
    ReadableCsr::Sip,
    ReadableCsr::Stvec,
    ReadableCsr::Sscratch,
    ReadableCsr::Sepc,
    ReadableCsr::Scause,
    ReadableCsr::Stval,
    ReadableCsr::Hstatus,
    ReadableCsr::Hedeleg,
    ReadableCsr::Hideleg,
    ReadableCsr::Hie,
    ReadableCsr::Hip,
    ReadableCsr::Hvip,
    ReadableCsr::Hgeie,
    ReadableCsr::Hgeip,
    ReadableCsr::Hvictl,
    ReadableCsr::Htval,
    ReadableCsr::Htinst,
    ReadableCsr::Hgatp,
    ReadableCsr::Henvcfg,
    ReadableCsr::Henvcfgh,
    ReadableCsr::Hcounteren,
    ReadableCsr::Htimedelta,
    ReadableCsr::Htimedeltah,
    ReadableCsr::Vsstatus,
    ReadableCsr::Vsie,
    ReadableCsr::Vsip,
    ReadableCsr::Vstvec,
    ReadableCsr::Vsscratch,
    ReadableCsr::Vsepc,
    ReadableCsr::Vscause,
    ReadableCsr::Vstval,
    ReadableCsr::Vsatp,
    ReadableCsr::Mnstatus,
    ReadableCsr::Mnscratch,
    ReadableCsr::Mnepc,
    ReadableCsr::Mncause,
    ReadableCsr::Vl,
    ReadableCsr::Vlenb,
    ReadableCsr::Jvt,
];

impl ReadableCsr {
    /// Parse a CSR name (lowercase assembly mnemonic) back into a readable CSR variant.
    pub fn from_name(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let needle = name.trim().to_ascii_lowercase();
        READABLE_CSRS
            .iter()
            .copied()
            .find(|csr| csr.encode_asm() == needle)
    }

    fn domain(self) -> CsrDomain {
        match self {
            Self::Mstatus
            | Self::Misa
            | Self::Mtvec
            | Self::Mie
            | Self::Mip
            | Self::Mscratch
            | Self::Mepc
            | Self::Mcause
            | Self::Mtval
            | Self::Mcounteren
            | Self::Menvcfg
            | Self::Menvcfgh
            | Self::Mtval2
            | Self::Cycle
            | Self::Instret
            | Self::Time
            | Self::Mhartid
            | Self::Mvendorid
            | Self::Marchid
            | Self::Mimpid => CsrDomain::Machine,
            Self::Pmpcfg0
            | Self::Pmpcfg1
            | Self::Pmpcfg2
            | Self::Pmpcfg3
            | Self::Pmpaddr0
            | Self::Pmpaddr1
            | Self::Pmpaddr2
            | Self::Pmpaddr3
            | Self::Pmpaddr4
            | Self::Pmpaddr5
            | Self::Pmpaddr6
            | Self::Pmpaddr7
            | Self::Pmpaddr8
            | Self::Pmpaddr9
            | Self::Pmpaddr10
            | Self::Pmpaddr11
            | Self::Pmpaddr12
            | Self::Pmpaddr13
            | Self::Pmpaddr14
            | Self::Pmpaddr15 => CsrDomain::Pmp,
            Self::Medeleg
            | Self::Mideleg
            | Self::Scounteren
            | Self::Satp
            | Self::Sstatus
            | Self::Sie
            | Self::Sip
            | Self::Stvec
            | Self::Sscratch
            | Self::Sepc
            | Self::Scause
            | Self::Stval => CsrDomain::Supervisor,
            Self::Hstatus
            | Self::Hedeleg
            | Self::Hideleg
            | Self::Hie
            | Self::Hip
            | Self::Hvip
            | Self::Hgeie
            | Self::Hgeip
            | Self::Hvictl
            | Self::Htval
            | Self::Htinst
            | Self::Hgatp
            | Self::Henvcfg
            | Self::Henvcfgh
            | Self::Hcounteren
            | Self::Htimedelta
            | Self::Htimedeltah => CsrDomain::Hypervisor,
            Self::Vsstatus
            | Self::Vsie
            | Self::Vsip
            | Self::Vstvec
            | Self::Vsscratch
            | Self::Vsepc
            | Self::Vscause
            | Self::Vstval
            | Self::Vsatp => CsrDomain::VirtualSupervisor,
            Self::Mnstatus | Self::Mnscratch | Self::Mnepc | Self::Mncause => CsrDomain::Rnmi,
            Self::Vtype | Self::Vstart | Self::Vxrm | Self::Vxsat | Self::Vl | Self::Vlenb => {
                CsrDomain::Vector
            }
            Self::Fflags | Self::Frm | Self::Fcsr => CsrDomain::Floating,
            Self::Dcsr | Self::Dpc | Self::Dscratch0 | Self::Dscratch1 => CsrDomain::Debug,
            Self::Jvt => CsrDomain::TableJump,
        }
    }

    fn is_enabled(&self, cfg: &CsrSelectionConfig) -> bool {
        self.domain().enabled(cfg)
    }

    fn is_available_for_profile(self, config: &RandomConfig) -> bool {
        match self {
            Self::Menvcfgh | Self::Pmpcfg1 | Self::Pmpcfg3 | Self::Henvcfgh | Self::Htimedeltah => {
                config.is_rv32()
            }
            _ => true,
        }
    }

    /// Return the writable view of this address when the architecture permits
    /// software writes. Read-only counters, IDs, vector state descriptors, and
    /// pending-interrupt views return `None`.
    pub fn as_writable(self) -> Option<WritableCsr> {
        WritableCsr::from_name(&self.encode_asm())
    }

    pub(crate) fn validate_read_execution(
        self,
        config: &RandomConfig,
    ) -> Result<(), RandomGenerationError> {
        let execution = &config.csr_execution_config;
        if !self.is_available_for_profile(config) {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                format!(
                    "{} is not available for RV{}",
                    self.encode_asm(),
                    config.xlen_bits()
                ),
            ));
        }
        match self.domain() {
            CsrDomain::Debug if !execution.debug_mode_access => {
                return Err(RandomGenerationError::new(
                    "CSR read sequence",
                    format!(
                        "{} requires csr_execution_config.debug_mode_access=true",
                        self.encode_asm()
                    ),
                ));
            }
            CsrDomain::Debug => {}
            _ if !execution.machine_mode_access => {
                return Err(RandomGenerationError::new(
                    "CSR read sequence",
                    format!(
                        "{} requires csr_execution_config.machine_mode_access=true",
                        self.encode_asm()
                    ),
                ));
            }
            _ => {}
        }
        if self.domain() == CsrDomain::Floating && !execution.floating_state_enabled {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                format!(
                    "{} requires csr_execution_config.floating_state_enabled=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::Vector && !execution.vector_state_enabled {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                format!(
                    "{} requires csr_execution_config.vector_state_enabled=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::Pmp && !execution.pmp_entries_unlocked {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                format!(
                    "{} requires csr_execution_config.pmp_entries_unlocked=true",
                    self.encode_asm()
                ),
            ));
        }
        if self.domain() == CsrDomain::TableJump && !config.table_jump_config.jvt_writable {
            return Err(RandomGenerationError::new(
                "CSR read sequence",
                "jvt requires table_jump_config.jvt_writable=true",
            ));
        }
        Ok(())
    }

    /// Randomly pick one readable CSR variant allowed by the provided configuration.
    pub fn random_enabled<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> Option<Self> {
        let (integer_min, integer_max) =
            config.register_operand_config.integer_register_number_range;
        let source_zero_is_available = integer_min == 0 && integer_min <= integer_max;
        let choices: Vec<_> = READABLE_CSRS
            .iter()
            .copied()
            .filter(|csr| csr.is_enabled(&config.csr_selection_config))
            .filter(|csr| csr.is_available_for_profile(config))
            .filter(|csr| csr.as_writable().is_some() || source_zero_is_available)
            .collect();
        choices.choose(rng).copied()
    }
}

/// CSR operand carried by sequence-generation hints.
///
/// Swap instructions expose a statically writable operand. Set/clear
/// instructions expose a readable operand because a zero source suppresses the
/// write and permits architectural read-only CSRs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CsrSequenceOperand {
    Writable(WritableCsr),
    Readable(ReadableCsr),
}

impl CsrSequenceOperand {
    pub(crate) fn writable(self) -> Option<WritableCsr> {
        match self {
            Self::Writable(csr) => Some(csr),
            Self::Readable(csr) => csr.as_writable(),
        }
    }

    pub(crate) fn validate_read_execution(
        self,
        config: &RandomConfig,
    ) -> Result<(), RandomGenerationError> {
        match self {
            Self::Writable(csr) => ReadableCsr::from_name(&csr.encode_asm())
                .expect("every writable CSR must also be readable")
                .validate_read_execution(config),
            Self::Readable(csr) => csr.validate_read_execution(config),
        }
    }
}

impl From<WritableCsr> for CsrSequenceOperand {
    fn from(value: WritableCsr) -> Self {
        Self::Writable(value)
    }
}

impl From<ReadableCsr> for CsrSequenceOperand {
    fn from(value: ReadableCsr) -> Self {
        Self::Readable(value)
    }
}

impl_filtered_csr_selector!(
    ReadableCsr,
    "no readable CSR enabled for current extension filter"
);

impl AsmEncode for ReadableCsr {
    fn encode_asm(&self) -> String {
        let mut name = format!("{:?}", self);
        name.make_ascii_lowercase();
        name
    }
}

impl AsmDecode for WritableCsr {
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        Self::from_name(input).ok_or_else(|| {
            AsmParseError::invalid_operand(
                "WritableCsr",
                format!("unknown writable CSR `{}`", input.trim()),
            )
        })
    }
}

impl std::fmt::Display for WritableCsr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl std::str::FromStr for WritableCsr {
    type Err = AsmParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::decode_asm(s)
    }
}

impl AsmDecode for ReadableCsr {
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        Self::from_name(input).ok_or_else(|| {
            AsmParseError::invalid_operand(
                "ReadableCsr",
                format!("unknown readable CSR `{}`", input.trim()),
            )
        })
    }
}

impl std::fmt::Display for ReadableCsr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl std::str::FromStr for ReadableCsr {
    type Err = AsmParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::decode_asm(s)
    }
}

const SIMPLE_MSTATUS_MASK: u64 = (1 << 0)
    | (1 << 1)
    | (1 << 3)
    | (1 << 4)
    | (1 << 5)
    | (1 << 7)
    | (1 << 17)
    | (1 << 18)
    | (1 << 19)
    | (1 << 20)
    | (1 << 21)
    | (1 << 22);
const MEDELEG_MASK: u64 = 0xFFFF;
const MIDELEG_MASK: u64 = (1 << 9) | (1 << 8) | (1 << 5) | (1 << 4) | (1 << 1) | (1 << 0);
const INTERRUPT_MASK: u64 = (1 << 11)
    | (1 << 9)
    | (1 << 7)
    | (1 << 5)
    | (1 << 3)
    | (1 << 1)
    | (1 << 8)
    | (1 << 4)
    | (1 << 0);
const HPM_MASK: u64 = 0xFFFF_FFFF;
const SUPERVISOR_INTERRUPT_MASK: u64 = (1 << 9) | (1 << 5) | (1 << 1);
const SSTATUS_VISIBLE_MASK: u64 =
    (1 << 1) | (1 << 5) | (1 << 6) | (1 << 8) | (0b11 << 13) | (0b11 << 15) | (0b11 << 32);
const MENV_CFG_MASK: u64 = 0xFFFF;
const HENVCFG_MASK: u64 = 0xFFFF;
const HEDELEG_MASK: u64 = MEDELEG_MASK;
const HIDELEG_MASK: u64 = MIDELEG_MASK;
const HYPERVISOR_INTERRUPT_MASK: u64 = INTERRUPT_MASK;
const HSTATUS_VISIBLE_MASK: u64 = (0b11 << 32) | (1 << 9) | (1 << 8) | (1 << 6) | (1 << 5);

fn random_masked<R: Rng + ?Sized>(rng: &mut R, mask: u64) -> u64 {
    rng.random::<u64>() & mask
}

fn pick<'a, R: Rng + ?Sized, T: Copy>(rng: &mut R, values: &'a [T]) -> T {
    *values.choose(rng).expect("non-empty value list")
}

fn random_mstatus<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let mut value = rng.random::<u64>() & SIMPLE_MSTATUS_MASK;
    // SPP (bit 8)
    value |= (rng.random::<bool>() as u64) << 8;
    // MPP (bits 12-11)
    let mpp = match rng.random_range(0..=2) {
        0 => 0b00,
        1 => 0b01,
        _ => 0b11,
    } as u64;
    value |= mpp << 11;
    // FS bits 14-13
    let fs = pick(rng, &[0b00u64, 0b01, 0b10, 0b11]);
    value |= fs << 13;
    // XS bits 16-15
    let xs = pick(rng, &[0b00u64, 0b01, 0b10, 0b11]);
    value |= xs << 15;
    if config.is_rv64() {
        // UXL/SXL only exist when XLEN is wider than 32 bits.
        let uxl = pick(rng, &[0b01u64, 0b10]);
        value |= uxl << 32;
        let sxl = pick(rng, &[0b01u64, 0b10]);
        value |= sxl << 34;
    }
    value
}

fn random_misa<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let mut value = if config.is_rv32() {
        1u64 << 30
    } else {
        2u64 << 62
    };
    // A writable MISA must retain a base ISA. Use I so the following Zicsr
    // restoration instruction remains decodable on either XLEN.
    let isa_bit = |letter: char| -> u64 { 1u64 << (letter as u32 - 'A' as u32) };
    value |= isa_bit('I');
    // Independent optional extensions.
    for &ext in &['M', 'A', 'C'] {
        if rng.random::<bool>() {
            value |= isa_bit(ext);
        }
    }
    let floating = rng.random::<bool>();
    if floating {
        value |= isa_bit('F');
        if rng.random::<bool>() {
            value |= isa_bit('D');
        }
    }
    let supervisor = rng.random::<bool>();
    if supervisor {
        value |= isa_bit('S') | isa_bit('U');
    } else if rng.random::<bool>() {
        value |= isa_bit('U');
    }
    // The application V extension includes scalar F and D support. Keep the
    // temporary MISA value internally consistent rather than relying on a WARL
    // implementation to repair a dependency-invalid combination.
    if floating && value & isa_bit('D') != 0 && rng.random::<bool>() {
        value |= isa_bit('V');
    }
    value
}

fn random_mtvec<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    let mode = rng.random_range(0..=1) as u64;
    let base = (rng.random_range(0..(1 << 18)) as u64) << 2; // 4-byte aligned
    base | mode
}

fn random_satp<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        let mode = rng.random::<bool>() as u64;
        let asid = (rng.random::<u16>() as u64) & 0x1ff;
        let ppn = rng.random::<u64>() & ((1u64 << 22) - 1);
        (mode << 31) | (asid << 22) | ppn
    } else {
        let mode = pick(rng, &[0u64, 8, 9, 10]);
        let asid = rng.random::<u16>() as u64;
        let ppn = rng.random::<u64>() & ((1u64 << 44) - 1);
        (mode << 60) | (asid << 44) | ppn
    }
}

fn random_vstart<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    const MAX_VSTART: u64 = 1 << 11; // assumes VLMAX up to 2048 elements
    rng.random_range(0..MAX_VSTART)
}

fn random_vxrm<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    pick(rng, &[0u64, 1, 2, 3])
}

fn random_vxsat<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    rng.random::<bool>() as u64
}

fn random_fflags<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    (rng.random::<u8>() as u64) & 0x1F
}

fn random_frm<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    pick(rng, &[0u64, 1, 2, 3, 4])
}

fn random_fcsr<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    let frm = random_frm(rng);
    let fflags = random_fflags(rng);
    (frm << 5) | fflags
}

fn random_menvcfg<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    random_masked(rng, MENV_CFG_MASK)
}

fn random_henvcfg<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    random_masked(rng, HENVCFG_MASK)
}

fn random_pmpcfg_entry<R: Rng + ?Sized>(rng: &mut R) -> u8 {
    let r = rng.random::<bool>() as u8;
    // W=1 with R=0 is a reserved encoding when Smepmp is absent. Preserve a
    // stable architectural interpretation while still covering every A/X bit.
    let w = (rng.random::<bool>() as u8) & r;
    let x = rng.random::<bool>() as u8;
    let a = pick(rng, &[0b00u8, 0b01, 0b10, 0b11]);
    // Never set L: it is sticky until reset and cannot participate in a
    // save/execute/restore capsule.
    r | (w << 1) | (x << 2) | ((a & 0b11) << 3)
}

fn random_pmpcfg<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let mut value = 0u64;
    let entry_count = if config.is_rv32() { 4 } else { 8 };
    for idx in 0..entry_count {
        value |= (random_pmpcfg_entry(rng) as u64) << (idx * 8);
    }
    value
}

fn random_pmpaddr<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let mask = if config.is_rv32() {
        u32::MAX as u64
    } else {
        (1u64 << 54) - 1
    };
    rng.random::<u64>() & mask
}

fn random_hstatus<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let base = random_masked(rng, HSTATUS_VISIBLE_MASK & !(0b11 << 32));
    if config.is_rv32() {
        base
    } else {
        let vsxl = pick(rng, &[0b01u64, 0b10]) << 32;
        vsxl | base
    }
}

fn random_hgatp<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        let mode = rng.random::<bool>() as u64;
        let vmid = rng.random::<u64>() & 0x7f;
        let ppn = rng.random::<u64>() & ((1u64 << 22) - 1);
        (mode << 31) | (vmid << 22) | ppn
    } else {
        let mode = pick(rng, &[0u64, 8, 9, 10]);
        let vmid = rng.random::<u64>() & 0x3fff;
        let ppn = rng.random::<u64>() & ((1u64 << 44) - 1);
        (mode << 60) | (vmid << 44) | ppn
    }
}

fn random_hvictl<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    random_masked(rng, 0xFFFF)
}

fn random_mnstatus<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    random_mstatus(rng, config)
}

fn random_epc<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    let value = rng.random::<u64>();
    value & !0b11
}

fn random_cause<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    let interrupt = rng.random::<bool>() as u64;
    let code = rng.random_range(0..=31u8) as u64;
    let interrupt_bit = u32::from(config.xlen_bits() - 1);
    (interrupt << interrupt_bit) | code
}

fn random_sstatus<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    random_mstatus(rng, config) & SSTATUS_VISIBLE_MASK
}

fn random_dcsr<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    let mut value = 0u64;
    // xdebugver = 1.0 (4)
    value |= 4u64 << 28;
    // cause field bits 8:6
    let cause = pick(rng, &[1u64, 2, 3, 4, 5, 7]);
    value |= cause << 6;
    // step/stop bits
    if rng.random::<bool>() {
        value |= 1 << 2; // step
    }
    if rng.random::<bool>() {
        value |= 1 << 3; // nmip latch (writable alias)
    }
    if rng.random::<bool>() {
        value |= 1 << 4; // mprven
    }
    if rng.random::<bool>() {
        value |= 1 << 9; // stoptime
    }
    if rng.random::<bool>() {
        value |= 1 << 10; // stopcount
    }
    if rng.random::<bool>() {
        value |= 1 << 11; // stepie
    }
    if rng.random::<bool>() {
        value |= 1 << 12; // ebreaku
    }
    if rng.random::<bool>() {
        value |= 1 << 13; // ebreaks
    }
    if rng.random::<bool>() {
        value |= 1 << 15; // ebreakm
    }
    if rng.random::<bool>() {
        value |= 1 << 16; // ebreakvu
    }
    if rng.random::<bool>() {
        value |= 1 << 17; // ebreakvs
    }
    if rng.random::<bool>() {
        value |= 1 << 19; // cetrig
    }
    // extcause bits (26:24)
    let extcause = rng.random_range(0..=4) as u64;
    value |= extcause << 24;
    value
}
