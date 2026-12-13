//! Typed CSR catalogs, selectors and execution-safety metadata.
//!
//! Readable and writable selectors are derived from the checked-in Unified DB
//! catalog. Selection respects privilege/domain configuration and keeps
//! implementation-dependent read results separate from comparable values.

use crate::{
    AsmDecode, AsmEncode, AsmParseError, CsrSelectionConfig, CsrValuePattern,
    NumericOperandMutation, Random, RandomConfig, RandomGenerationError,
};
use rand::Rng;
use rand::seq::IndexedRandom as _;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Standard CSR records embedded in this crate.
pub struct StandardCsrCatalog {
    /// Exact source revision.
    pub source: StandardCsrCatalogSource,
    /// Normalized CSR rows.
    pub csrs: Vec<StandardCsrCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Unified DB revision that produced a CSR catalog.
pub struct StandardCsrCatalogSource {
    /// Upstream repository URL.
    pub repository: String,
    /// Upstream branch.
    pub branch: String,
    /// Exact Git commit.
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// One normalized standard CSR definition.
pub struct StandardCsrCatalogEntry {
    /// Canonical CSR name.
    pub name: String,
    /// Twelve-bit architectural address.
    pub address: u16,
    /// Whether ordinary architectural writes are allowed.
    pub writable: bool,
    /// Defining privilege domain.
    pub privilege_mode: String,
    /// Upstream length expression.
    pub length: String,
    /// Extensions that define the CSR.
    pub defined_by_extensions: Vec<String>,
}

/// Return the lazily decoded checked-in CSR catalog.
pub fn checked_in_standard_csr_catalog() -> &'static StandardCsrCatalog {
    static CATALOG: OnceLock<StandardCsrCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/riscv_csrs.json"))
            .expect("parse checked-in Unified DB CSR catalog")
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CsrDomain {
    CatalogReadProbe,
    Machine,
    Pmp,
    Supervisor,
    Indirect,
    Hypervisor,
    VirtualSupervisor,
    Rnmi,
    Floating,
    Vector,
    Debug,
    TableJump,
}

/// How dangerous a temporary CSR value is to the surrounding linear program.
///
/// Every writable class is restored by the generic CSR capsule. The risk class
/// is retained as typed metadata so runners can report what had to be isolated
/// and can reject a future target that lacks an adequate capsule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CsrExecutionRisk {
    Passive,
    Status,
    IsaControl,
    TrapVector,
    ExceptionPc,
    Delegation,
    AddressTranslation,
    InterruptControl,
    Pmp,
    Debug,
    Rnmi,
    CounterControl,
    FloatingState,
    VectorState,
    TableJump,
    ShadowStack,
}

/// Architectural field behavior relevant to generated writes and readback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CsrBehavior {
    pub warl: bool,
    pub wlrl: bool,
    pub has_wpri_fields: bool,
    pub has_sticky_bits: bool,
    pub execution_risk: CsrExecutionRisk,
}

impl CsrDomain {
    fn enabled(self, cfg: &CsrSelectionConfig) -> bool {
        match self {
            Self::CatalogReadProbe => cfg.catalog_read_probes_enabled,
            Self::Machine => cfg.machine_csr_operands_enabled,
            Self::Pmp => cfg.pmp_csr_operands_enabled,
            Self::Supervisor => cfg.supervisor_csr_operands_enabled,
            Self::Indirect => cfg.indirect_csr_operands_enabled,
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
        CsrDomain::CatalogReadProbe,
        CsrDomain::Machine,
        CsrDomain::Pmp,
        CsrDomain::Supervisor,
        CsrDomain::Indirect,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
    Mcountinhibit,
    Mctrctl,
    Mcycle,
    Mcycleh,
    Minstret,
    Minstreth,
    Mcyclecfg,
    Mcyclecfgh,
    Minstretcfg,
    Minstretcfgh,
    /// Machine hardware-performance counter 3 through 31.  The counter
    /// index is kept typed rather than expanding this family into 29 nearly
    /// identical enum variants.
    Mhpmcounter(u8),
    /// RV32 high half of [`Self::Mhpmcounter`].
    Mhpmcounterh(u8),
    Menvcfg,
    Menvcfgh,
    Mtinst,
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
    Siselect,
    Vstart,
    Vxrm,
    Vxsat,
    Vcsr,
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
    Ssp,
    /// Numeric CSR retained when decoding an already-emitted instruction with
    /// an implementation-defined CSR address. Appending this decode-only
    /// variant preserves the bincode discriminants of all existing standard
    /// writable CSR values. It is not included in the random selector because
    /// its architectural effects are not described by the standard catalog.
    Catalog(u16),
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
    WritableCsr::Mcountinhibit,
    WritableCsr::Mctrctl,
    WritableCsr::Mcycle,
    WritableCsr::Mcycleh,
    WritableCsr::Minstret,
    WritableCsr::Minstreth,
    WritableCsr::Mcyclecfg,
    WritableCsr::Mcyclecfgh,
    WritableCsr::Minstretcfg,
    WritableCsr::Minstretcfgh,
    WritableCsr::Menvcfg,
    WritableCsr::Menvcfgh,
    WritableCsr::Mtinst,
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
    WritableCsr::Siselect,
    WritableCsr::Vstart,
    WritableCsr::Vxrm,
    WritableCsr::Vxsat,
    WritableCsr::Vcsr,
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
    WritableCsr::Ssp,
];

const HPM_COUNTER_INDICES: std::ops::RangeInclusive<u8> = 3..=31;

impl WritableCsr {
    fn all_values() -> Vec<Self> {
        let mut values = WRITABLE_CSRS.to_vec();
        values.extend(HPM_COUNTER_INDICES.clone().map(Self::Mhpmcounter));
        values.extend(HPM_COUNTER_INDICES.clone().map(Self::Mhpmcounterh));
        values
    }

    fn parse_hpm_counter_name(name: &str) -> Option<Self> {
        let parse_index = |suffix: &str| {
            suffix
                .parse::<u8>()
                .ok()
                .filter(|index| HPM_COUNTER_INDICES.contains(index))
        };
        name.strip_prefix("mhpmcounter").and_then(|suffix| {
            suffix
                .strip_suffix('h')
                .and_then(parse_index)
                .map(Self::Mhpmcounterh)
                .or_else(|| parse_index(suffix).map(Self::Mhpmcounter))
        })
    }

    fn domain(self) -> CsrDomain {
        match self {
            Self::Catalog(_) => CsrDomain::CatalogReadProbe,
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
            | Self::Mcountinhibit
            | Self::Mctrctl
            | Self::Mcycle
            | Self::Mcycleh
            | Self::Minstret
            | Self::Minstreth
            | Self::Mcyclecfg
            | Self::Mcyclecfgh
            | Self::Minstretcfg
            | Self::Minstretcfgh
            | Self::Mhpmcounter(_)
            | Self::Mhpmcounterh(_)
            | Self::Menvcfg
            | Self::Menvcfgh
            | Self::Mtinst
            | Self::Mtval2
            | Self::Medeleg
            | Self::Mideleg => CsrDomain::Machine,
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
            Self::Scounteren
            | Self::Sstatus
            | Self::Sie
            | Self::Sip
            | Self::Stvec
            | Self::Sscratch
            | Self::Sepc
            | Self::Scause
            | Self::Stval
            | Self::Satp
            | Self::Ssp => CsrDomain::Supervisor,
            Self::Siselect => CsrDomain::Indirect,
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
            Self::Vstart | Self::Vxrm | Self::Vxsat | Self::Vcsr => CsrDomain::Vector,
            Self::Fflags | Self::Frm | Self::Fcsr => CsrDomain::Floating,
            Self::Dcsr | Self::Dpc | Self::Dscratch0 | Self::Dscratch1 => CsrDomain::Debug,
            Self::Jvt => CsrDomain::TableJump,
        }
    }

    pub fn execution_risk(self) -> CsrExecutionRisk {
        match self {
            // A numeric custom CSR has unknown implementation effects. Keep it
            // out of generic execution/capsules unless a provider-specific
            // contract handles it explicitly.
            Self::Catalog(_) => CsrExecutionRisk::IsaControl,
            Self::Mstatus | Self::Sstatus | Self::Hstatus | Self::Vsstatus => {
                CsrExecutionRisk::Status
            }
            Self::Misa => CsrExecutionRisk::IsaControl,
            Self::Mtvec | Self::Stvec | Self::Vstvec => CsrExecutionRisk::TrapVector,
            Self::Mepc | Self::Sepc | Self::Vsepc => CsrExecutionRisk::ExceptionPc,
            Self::Medeleg | Self::Mideleg | Self::Hedeleg | Self::Hideleg => {
                CsrExecutionRisk::Delegation
            }
            Self::Satp | Self::Hgatp | Self::Vsatp => CsrExecutionRisk::AddressTranslation,
            Self::Mie
            | Self::Mip
            | Self::Sie
            | Self::Sip
            | Self::Hie
            | Self::Hip
            | Self::Hvip
            | Self::Hgeie
            | Self::Vsie
            | Self::Vsip => CsrExecutionRisk::InterruptControl,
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
            | Self::Pmpaddr15 => CsrExecutionRisk::Pmp,
            Self::Dcsr | Self::Dpc | Self::Dscratch0 | Self::Dscratch1 => CsrExecutionRisk::Debug,
            Self::Mnstatus | Self::Mnscratch | Self::Mnepc | Self::Mncause => {
                CsrExecutionRisk::Rnmi
            }
            Self::Mcounteren
            | Self::Mcountinhibit
            | Self::Mcycle
            | Self::Mcycleh
            | Self::Minstret
            | Self::Minstreth
            | Self::Mcyclecfg
            | Self::Mcyclecfgh
            | Self::Minstretcfg
            | Self::Minstretcfgh
            | Self::Mhpmcounter(_)
            | Self::Mhpmcounterh(_)
            | Self::Scounteren
            | Self::Hcounteren => CsrExecutionRisk::CounterControl,
            Self::Fflags | Self::Frm | Self::Fcsr => CsrExecutionRisk::FloatingState,
            Self::Vstart | Self::Vxrm | Self::Vxsat | Self::Vcsr => CsrExecutionRisk::VectorState,
            Self::Jvt => CsrExecutionRisk::TableJump,
            Self::Ssp => CsrExecutionRisk::ShadowStack,
            _ => CsrExecutionRisk::Passive,
        }
    }

    pub fn behavior(self) -> CsrBehavior {
        let wlrl = matches!(
            self,
            Self::Mcause | Self::Scause | Self::Vscause | Self::Mncause
        );
        let has_sticky_bits = matches!(self, Self::Vxsat | Self::Vcsr | Self::Mnstatus);
        let warl = !matches!(
            self,
            Self::Mscratch
                | Self::Mtval
                | Self::Mtinst
                | Self::Mtval2
                | Self::Mcycle
                | Self::Mcycleh
                | Self::Minstret
                | Self::Minstreth
                | Self::Mcyclecfg
                | Self::Mcyclecfgh
                | Self::Minstretcfg
                | Self::Minstretcfgh
                | Self::Mhpmcounter(_)
                | Self::Mhpmcounterh(_)
                | Self::Sscratch
                | Self::Stval
                | Self::Dscratch0
                | Self::Dscratch1
                | Self::Htval
                | Self::Htinst
                | Self::Htimedelta
                | Self::Htimedeltah
                | Self::Vsscratch
                | Self::Vstval
                | Self::Mnscratch
        );
        CsrBehavior {
            warl,
            wlrl,
            has_wpri_fields: warl,
            has_sticky_bits,
            execution_risk: self.execution_risk(),
        }
    }

    /// Whether a linear save/write/readback/restore capsule may use this CSR
    /// without an additional execution-environment contract.  The unsafe set
    /// is intentionally driven by typed `CsrExecutionRisk`, not by a mnemonic
    /// blacklist: all of these states can redirect decoding, trap entry, or
    /// later address translation before a generic restore sequence gets a
    /// chance to run.
    ///
    /// `execution_control_writes` intentionally does *not* override this
    /// decision. It records that a caller wants a control-CSR experiment, but
    /// generic generation has no way to infer the corresponding handler,
    /// page-table, Debug Module, PMP allow-list, or RNMI environment. A future
    /// typed capsule must consume that opt-in explicitly; accepting the CSR
    /// here would turn the opt-in into an unsafe random-address write.
    fn is_allowed_in_generic_execution(self, _config: &RandomConfig) -> bool {
        !matches!(
            self.execution_risk(),
            CsrExecutionRisk::IsaControl
                | CsrExecutionRisk::TrapVector
                | CsrExecutionRisk::ExceptionPc
                | CsrExecutionRisk::Delegation
                | CsrExecutionRisk::AddressTranslation
                | CsrExecutionRisk::Pmp
                | CsrExecutionRisk::Debug
                | CsrExecutionRisk::Rnmi
                | CsrExecutionRisk::TableJump
                | CsrExecutionRisk::ShadowStack
        )
    }

    /// Parse a CSR name (lowercase assembly mnemonic) back into a writable CSR variant.
    pub fn from_name(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let needle = name.trim().to_ascii_lowercase();
        if let Some(address) = needle
            .strip_prefix("0x")
            .and_then(|value| u16::from_str_radix(value, 16).ok())
            .filter(|address| *address <= 0x0fff)
        {
            return Some(Self::Catalog(address));
        }
        Self::parse_hpm_counter_name(&needle).or_else(|| {
            WRITABLE_CSRS
                .iter()
                .copied()
                .find(|csr| csr.encode_asm() == needle)
        })
    }

    pub fn address(self) -> Option<u16> {
        if let Self::Catalog(address) = self {
            return Some(address);
        }
        let name = self.encode_asm();
        checked_in_standard_csr_catalog()
            .csrs
            .iter()
            .find(|csr| csr.name == name)
            .map(|csr| csr.address)
    }

    pub fn catalog_entry(self) -> Option<&'static StandardCsrCatalogEntry> {
        let name = self.encode_asm();
        checked_in_standard_csr_catalog()
            .csrs
            .iter()
            .find(|csr| csr.name == name)
    }

    /// True when this CSR's defining extension is present in the enabled set,
    /// or when no extension gate is configured.
    ///
    /// The gate admits a CSR when any of its `defined_by_extensions` names is
    /// enabled (so `mideleg` = `['S', 'Sm']` passes with either S or Sm). A CSR
    /// missing from the catalog is not gated — it is unreachable through a
    /// closed domain anyway (e.g. `hgeip` requires the H domain).
    fn extension_gate_satisfied(self, cfg: &CsrSelectionConfig) -> bool {
        let enabled = &cfg.enabled_defining_extensions;
        if enabled.is_empty() {
            return true;
        }

        // HPM counters are architecturally defined by Zihpm. Keep an explicit
        // typed-sampler guard so catalog metadata cannot broaden generation
        // to profiles that omit this extension.
        if matches!(self, Self::Mhpmcounter(_) | Self::Mhpmcounterh(_)) {
            return enabled.iter().any(|name| name == "Zihpm");
        }
        self.catalog_entry()
            .map(|entry| {
                entry
                    .defined_by_extensions
                    .iter()
                    .any(|name| enabled.contains(name))
            })
            .unwrap_or(true)
    }

    fn is_enabled(&self, cfg: &CsrSelectionConfig) -> bool {
        self.domain().enabled(cfg)
    }

    fn is_available_for_profile(self, config: &RandomConfig) -> bool {
        match self {
            // RV32 exposes the high half of split XLEN-wide CSRs and all four
            // 32-bit pmpcfg CSRs. RV64 uses the even pmpcfg CSRs and does not
            // expose the split high-half aliases.
            Self::Mcycleh
            | Self::Minstreth
            | Self::Mcyclecfgh
            | Self::Minstretcfgh
            | Self::Mhpmcounterh(_)
            | Self::Menvcfgh
            | Self::Pmpcfg1
            | Self::Pmpcfg3
            | Self::Henvcfgh
            | Self::Htimedeltah => config.is_rv32(),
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
        if !self.is_allowed_in_generic_execution(config) {
            let requirement = if config.csr_execution_config.execution_control_writes {
                "execution_control_writes=true was requested, but generic generation still requires"
            } else {
                "requires"
            };
            return Err(RandomGenerationError::new(
                "CSR write sequence",
                format!(
                    "{} has {:?} execution risk; {requirement} a typed dedicated execution capsule and will not emit this write",
                    self.encode_asm(),
                    self.execution_risk(),
                ),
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
    fn enabled_values(config: &RandomConfig) -> Vec<Self> {
        Self::all_values()
            .into_iter()
            .filter(|csr| csr.is_enabled(&config.csr_selection_config))
            .filter(|csr| {
                config
                    .csr_selection_config
                    .csr_name_supported(&csr.encode_asm())
            })
            .filter(|csr| csr.extension_gate_satisfied(&config.csr_selection_config))
            .filter(|csr| csr.is_available_for_profile(config))
            .filter(|csr| csr.is_allowed_in_generic_execution(config))
            .collect()
    }

    pub fn enabled_count(config: &RandomConfig) -> usize {
        Self::enabled_values(config).len()
    }

    pub fn random_enabled<R: Rng>(rng: &mut R, config: &RandomConfig) -> Option<Self> {
        let choices = Self::enabled_values(config);
        (!choices.is_empty()).then(|| {
            choices[crate::choose_generation_candidate_index(
                rng,
                config,
                choices.len(),
                "writable-csr-address",
            )]
        })
    }

    /// Generate a random legal value for the current CSR variant.
    pub fn random_legal_value<R: Rng + ?Sized>(&self, rng: &mut R, config: &RandomConfig) -> u64 {
        match self {
            // Catalog values are decode-only and never selected for random
            // generation. Zero is the conservative placeholder if a caller
            // nevertheless asks for a value without a provider contract.
            Self::Catalog(_) => 0,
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
            // Only CY (bit 0), IR (bit 2), and implemented HPM bits 3..31
            // are writable.  Setting them merely pauses the corresponding
            // counters; it cannot redirect the current instruction stream.
            Self::Mcountinhibit => random_masked(rng, MCOUNTINHIBIT_MASK),
            // Smctr's standard recording controls.  CUSTOM[63:60] is
            // deliberately omitted: it is implementation-defined WARL state
            // and zero is the only portable standard behavior.
            Self::Mctrctl => random_masked(rng, MCTRCTL_STANDARD_MASK),
            Self::Mcyclecfg | Self::Minstretcfg => random_masked(
                rng,
                if config.is_rv64() {
                    COUNTER_FILTER_MASK
                } else {
                    0
                },
            ),
            Self::Mcyclecfgh | Self::Minstretcfgh => {
                random_masked(rng, COUNTER_FILTER_HIGH_HALF_MASK)
            }
            // `mcycle`/`minstret` are RW-RH 64-bit counters.  RV32 accesses
            // their low/high aliases separately; `value_for_pattern` below
            // naturally truncates the generated source to XLEN for an RV32
            // low-half access.
            Self::Mcycle
            | Self::Mcycleh
            | Self::Minstret
            | Self::Minstreth
            | Self::Mhpmcounter(_)
            | Self::Mhpmcounterh(_) => rng.random::<u64>() & xlen_mask(config),
            Self::Menvcfg => random_menvcfg(rng, config),
            Self::Menvcfgh => random_envcfg_high_half(rng),
            Self::Mtinst | Self::Mtval2 => rng.random::<u64>(),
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
            // `siselect` is architecturally XLEN-wide, but only 0..=0xfff is
            // the standard selector window guaranteed by Sscsrind.  Custom
            // MSB-set selector values and unallocated standard selectors are
            // intentionally outside the generic safe domain.
            Self::Siselect => rng.random_range(0..=INDIRECT_STANDARD_SELECTOR_MASK),
            Self::Vstart => random_vstart(rng),
            Self::Vxrm => random_vxrm(rng),
            Self::Vxsat => random_vxsat(rng),
            Self::Vcsr => random_vcsr(rng),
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
            Self::Henvcfg => random_henvcfg(rng, config),
            Self::Henvcfgh => random_envcfg_high_half(rng),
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
            Self::Ssp => rng.random::<u64>() & if config.is_rv32() { !0x3 } else { !0x7 },
        }
    }

    /// Generate one typed directed value for this CSR. Safe patterns are
    /// normalized through the CSR's writable field model; the coercion pattern
    /// deliberately selects an unsupported/reserved encoding but still avoids
    /// irreversible state such as PMP L.
    pub fn value_for_pattern<R: Rng>(
        self,
        pattern: CsrValuePattern,
        rng: &mut R,
        config: &RandomConfig,
    ) -> u64 {
        if pattern == CsrValuePattern::SeededLegal {
            return self.random_legal_value(rng, config) & xlen_mask(config);
        }
        if pattern == CsrValuePattern::WarlCoercionProbe {
            return self.warl_coercion_value(config) & xlen_mask(config);
        }

        let mask = self.writable_mask(config) & xlen_mask(config);
        let raw = match pattern {
            CsrValuePattern::Zero => 0,
            CsrValuePattern::AllWritableBits => mask,
            CsrValuePattern::WalkingOne => {
                let bit = crate::choose_generation_candidate_index(
                    rng,
                    config,
                    usize::from(config.xlen_bits()),
                    "csr-walking-one-bit",
                );
                1u64 << bit
            }
            CsrValuePattern::WalkingZero => {
                let bit = crate::choose_generation_candidate_index(
                    rng,
                    config,
                    usize::from(config.xlen_bits()),
                    "csr-walking-zero-bit",
                );
                mask & !(1u64 << bit)
            }
            CsrValuePattern::AlternatingBitsLow => 0x5555_5555_5555_5555,
            CsrValuePattern::AlternatingBitsHigh => 0xaaaa_aaaa_aaaa_aaaa,
            CsrValuePattern::LeastFieldBoundary => mask & mask.wrapping_neg(),
            CsrValuePattern::GreatestFieldBoundary => (mask != 0)
                .then(|| 1u64 << (63 - mask.leading_zeros()))
                .unwrap_or(0),
            CsrValuePattern::XlenMostSignificantBit => 1u64 << (config.xlen_bits() - 1),
            CsrValuePattern::SeededLegal | CsrValuePattern::WarlCoercionProbe => unreachable!(),
        };
        self.normalize_safe_value(raw & mask, config)
    }

    fn writable_mask(self, config: &RandomConfig) -> u64 {
        let full = xlen_mask(config);
        match self {
            Self::Catalog(_) => 0,
            Self::Mstatus => {
                SIMPLE_MSTATUS_MASK
                    | (1 << 8)
                    | (0b11 << 11)
                    | (0b11 << 13)
                    | (0b11 << 15)
                    | if config.is_rv64() { 0b1111 << 32 } else { 0 }
            }
            // Smrnmi mnstatus is not an alias of mstatus.  Its software
            // writable control fields are MNPP, optional MNPELP/MNPV, and the
            // write-one-sticky NMIE bit. The generic safe domain intentionally
            // excludes NMIE: setting it cannot be undone by a restore write.
            Self::Mnstatus => (0b11 << 11) | (1 << 9) | (1 << 7),
            Self::Misa => {
                let mxl = if config.is_rv32() {
                    0b11 << 30
                } else {
                    0b11 << 62
                };
                mxl | ((1 << 26) - 1)
            }
            Self::Mtvec | Self::Stvec | Self::Vstvec => full,
            Self::Medeleg => MEDELEG_MASK,
            Self::Mideleg => MIDELEG_MASK,
            Self::Hedeleg => HEDELEG_MASK,
            Self::Hideleg => HIDELEG_MASK,
            Self::Mie | Self::Mip => INTERRUPT_MASK,
            Self::Mcounteren | Self::Scounteren | Self::Hcounteren => HPM_MASK,
            Self::Mcountinhibit => MCOUNTINHIBIT_MASK,
            Self::Mctrctl => MCTRCTL_STANDARD_MASK,
            Self::Mcyclecfg | Self::Minstretcfg => {
                if config.is_rv64() {
                    COUNTER_FILTER_MASK
                } else {
                    0
                }
            }
            Self::Mcyclecfgh | Self::Minstretcfgh => COUNTER_FILTER_HIGH_HALF_MASK,
            Self::Siselect => INDIRECT_STANDARD_SELECTOR_MASK,
            Self::Menvcfg => envcfg_mask_for(config),
            Self::Menvcfgh => ENVCFG_HIGH_HALF_MASK,
            Self::Pmpcfg0 | Self::Pmpcfg1 | Self::Pmpcfg2 | Self::Pmpcfg3 => {
                if config.is_rv32() {
                    0x7f7f_7f7f
                } else {
                    0x7f7f_7f7f_7f7f_7f7f
                }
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
            | Self::Pmpaddr15 => {
                if config.is_rv32() {
                    u64::from(u32::MAX)
                } else {
                    (1u64 << 54) - 1
                }
            }
            Self::Sstatus | Self::Vsstatus => SSTATUS_VISIBLE_MASK,
            Self::Sie | Self::Sip | Self::Vsie | Self::Vsip => SUPERVISOR_INTERRUPT_MASK,
            Self::Vstart => 0x7ff,
            Self::Vxrm => 0b11,
            Self::Vxsat => 1,
            Self::Vcsr => 0b111,
            Self::Fflags => 0x1f,
            Self::Frm => 0b111,
            Self::Fcsr => 0xff,
            Self::Dcsr => DCSR_WRITABLE_MASK,
            Self::Hstatus => HSTATUS_VISIBLE_MASK,
            Self::Hie | Self::Hip | Self::Hvip | Self::Hgeie => HYPERVISOR_INTERRUPT_MASK,
            Self::Hvictl => 0xffff,
            Self::Henvcfg => envcfg_mask_for(config),
            Self::Henvcfgh => ENVCFG_HIGH_HALF_MASK,
            Self::Jvt => full & !0x3f,
            _ => full,
        }
    }

    fn normalize_safe_value(self, raw: u64, config: &RandomConfig) -> u64 {
        match self {
            Self::Mstatus => normalize_mstatus(raw, config),
            Self::Misa => normalize_misa(raw, config),
            Self::Mtvec | Self::Stvec | Self::Vstvec => (raw & !0b11) | (raw & 1),
            Self::Mepc | Self::Sepc | Self::Vsepc | Self::Dpc | Self::Mnepc => raw & !0b11,
            Self::Mcause | Self::Scause | Self::Vscause | Self::Mncause => {
                normalize_cause(raw, config)
            }
            Self::Pmpcfg0 | Self::Pmpcfg1 | Self::Pmpcfg2 | Self::Pmpcfg3 => {
                normalize_pmpcfg(raw, config)
            }
            Self::Menvcfg | Self::Henvcfg => normalize_envcfg(raw, config),
            Self::Menvcfgh | Self::Henvcfgh => raw & ENVCFG_HIGH_HALF_MASK,
            Self::Satp | Self::Vsatp => normalize_satp(raw, config),
            Self::Vstart => raw & 0x7ff,
            Self::Vxrm => raw & 0b11,
            Self::Vxsat => raw & 1,
            Self::Vcsr => raw & 0b111,
            Self::Fflags => raw & 0x1f,
            Self::Frm => raw % 5,
            Self::Fcsr => ((raw >> 5) % 5) << 5 | (raw & 0x1f),
            Self::Dcsr => normalize_dcsr(raw),
            Self::Hstatus => normalize_hstatus(raw, config),
            Self::Hgatp => normalize_hgatp(raw, config),
            Self::Mnstatus => normalize_mnstatus(raw),
            Self::Jvt => raw & !0x3f,
            _ => raw & self.writable_mask(config),
        }
    }

    fn warl_coercion_value(self, config: &RandomConfig) -> u64 {
        let full = xlen_mask(config);
        match self {
            Self::Mstatus | Self::Sstatus | Self::Vsstatus | Self::Mnstatus => 0b10 << 11,
            Self::Misa => {
                if config.is_rv32() {
                    1u64 << 30
                } else {
                    2u64 << 62
                }
            }
            Self::Mtvec | Self::Stvec | Self::Vstvec => 0b10,
            Self::Satp | Self::Vsatp | Self::Hgatp => {
                if config.is_rv32() {
                    0b11 << 30
                } else {
                    0xf << 60
                }
            }
            Self::Frm => 0b101,
            Self::Fcsr => 0b101 << 5,
            Self::Pmpcfg0 | Self::Pmpcfg1 | Self::Pmpcfg2 | Self::Pmpcfg3 => 0b10,
            Self::Jvt => 1,
            _ => {
                let reserved = full & !self.writable_mask(config);
                if reserved != 0 { reserved } else { full }
            }
        }
    }
}

impl_filtered_csr_selector!(
    WritableCsr,
    "no writable CSR enabled for current extension filter"
);

impl AsmEncode for WritableCsr {
    fn encode_asm(&self) -> String {
        match self {
            Self::Catalog(address) => return format!("0x{address:03x}"),
            Self::Mhpmcounter(index) => return format!("mhpmcounter{index}"),
            Self::Mhpmcounterh(index) => return format!("mhpmcounter{index}h"),
            _ => {}
        }
        let mut name = format!("{:?}", self);
        name.make_ascii_lowercase();
        name
    }
}

/// CSR addresses that may be selected for a read when their domain capability
/// is explicitly enabled. Optional counters/vector/debug addresses remain
/// gated by the exact execution configuration and may still be reported as an
/// implementation capability gap by an external runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ReadableCsr {
    /// Pure-read-only probe selected from the checked-in Unified DB CSR
    /// catalog. The numeric address is rendered directly so GNU support for a
    /// newer symbolic name is not required.
    Catalog(u16),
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
    Mcountinhibit,
    Mctrctl,
    Mcycle,
    Mcycleh,
    Minstret,
    Minstreth,
    Mcyclecfg,
    Mcyclecfgh,
    Minstretcfg,
    Minstretcfgh,
    /// Machine hardware-performance counter 3 through 31.
    Mhpmcounter(u8),
    /// RV32 high half of [`Self::Mhpmcounter`].
    Mhpmcounterh(u8),
    Menvcfg,
    Menvcfgh,
    Mtinst,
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
    Siselect,
    Vtype,
    Vstart,
    Vxrm,
    Vxsat,
    Vcsr,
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
    ReadableCsr::Mcountinhibit,
    ReadableCsr::Mctrctl,
    ReadableCsr::Mcycle,
    ReadableCsr::Mcycleh,
    ReadableCsr::Minstret,
    ReadableCsr::Minstreth,
    ReadableCsr::Mcyclecfg,
    ReadableCsr::Mcyclecfgh,
    ReadableCsr::Minstretcfg,
    ReadableCsr::Minstretcfgh,
    ReadableCsr::Menvcfg,
    ReadableCsr::Menvcfgh,
    ReadableCsr::Mtinst,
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
    ReadableCsr::Siselect,
    ReadableCsr::Vtype,
    ReadableCsr::Vstart,
    ReadableCsr::Vxrm,
    ReadableCsr::Vxsat,
    ReadableCsr::Vcsr,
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
    fn all_values() -> Vec<Self> {
        let mut values = READABLE_CSRS.to_vec();
        values.extend(HPM_COUNTER_INDICES.clone().map(Self::Mhpmcounter));
        values.extend(HPM_COUNTER_INDICES.clone().map(Self::Mhpmcounterh));
        values
    }

    fn parse_hpm_counter_name(name: &str) -> Option<Self> {
        let parse_index = |suffix: &str| {
            suffix
                .parse::<u8>()
                .ok()
                .filter(|index| HPM_COUNTER_INDICES.contains(index))
        };
        name.strip_prefix("mhpmcounter").and_then(|suffix| {
            suffix
                .strip_suffix('h')
                .and_then(parse_index)
                .map(Self::Mhpmcounterh)
                .or_else(|| parse_index(suffix).map(Self::Mhpmcounter))
        })
    }

    /// Parse a CSR name (lowercase assembly mnemonic) back into a readable CSR variant.
    pub fn from_name(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let needle = name.trim().to_ascii_lowercase();
        if let Some(csr) = Self::from_builtin_name(&needle) {
            return Some(csr);
        }
        let numeric = needle
            .strip_prefix("0x")
            .and_then(|value| u16::from_str_radix(value, 16).ok())
            .or_else(|| needle.parse::<u16>().ok())
            .filter(|address| *address <= 0x0fff);
        if let Some(address) = numeric
            && checked_in_standard_csr_catalog()
                .csrs
                .iter()
                .any(|csr| csr.address == address)
        {
            return Some(Self::Catalog(address));
        }
        checked_in_standard_csr_catalog()
            .csrs
            .iter()
            .find(|csr| csr.name.eq_ignore_ascii_case(&needle))
            .map(|csr| Self::Catalog(csr.address))
    }

    fn from_builtin_name(name: &str) -> Option<Self> {
        Self::parse_hpm_counter_name(name).or_else(|| {
            READABLE_CSRS
                .iter()
                .copied()
                .find(|csr| csr.encode_asm() == name)
        })
    }

    pub fn catalog_entry(self) -> Option<&'static StandardCsrCatalogEntry> {
        match self {
            Self::Catalog(address) => checked_in_standard_csr_catalog()
                .csrs
                .iter()
                .find(|csr| csr.address == address),
            _ => {
                let name = self.encode_asm();
                checked_in_standard_csr_catalog()
                    .csrs
                    .iter()
                    .find(|csr| csr.name == name)
            }
        }
    }

    /// True when this CSR's defining extension is present in the enabled set,
    /// or when no extension gate is configured. See the `WritableCsr`
    /// counterpart for the full policy.
    fn extension_gate_satisfied(self, cfg: &CsrSelectionConfig) -> bool {
        let enabled = &cfg.enabled_defining_extensions;
        if enabled.is_empty() {
            return true;
        }

        // See the writable-CSR gate above: HPM counters are defined by Zihpm,
        // and the typed sampler keeps that architectural requirement explicit.
        if matches!(self, Self::Mhpmcounter(_) | Self::Mhpmcounterh(_)) {
            return enabled.iter().any(|name| name == "Zihpm");
        }
        self.catalog_entry()
            .map(|entry| {
                entry
                    .defined_by_extensions
                    .iter()
                    .any(|name| enabled.contains(name))
            })
            .unwrap_or(true)
    }

    pub fn address(self) -> Option<u16> {
        self.catalog_entry().map(|csr| csr.address)
    }

    pub fn canonical_name(self) -> String {
        self.catalog_entry()
            .map(|csr| csr.name.clone())
            .unwrap_or_else(|| self.encode_asm())
    }

    fn domain(self) -> CsrDomain {
        match self {
            Self::Catalog(_) => CsrDomain::CatalogReadProbe,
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
            | Self::Mcountinhibit
            | Self::Mctrctl
            | Self::Mcycle
            | Self::Mcycleh
            | Self::Minstret
            | Self::Minstreth
            | Self::Mcyclecfg
            | Self::Mcyclecfgh
            | Self::Minstretcfg
            | Self::Minstretcfgh
            | Self::Mhpmcounter(_)
            | Self::Mhpmcounterh(_)
            | Self::Menvcfg
            | Self::Menvcfgh
            | Self::Mtinst
            | Self::Mtval2
            | Self::Medeleg
            | Self::Mideleg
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
            Self::Scounteren
            | Self::Satp
            | Self::Sstatus
            | Self::Sie
            | Self::Sip
            | Self::Stvec
            | Self::Sscratch
            | Self::Sepc
            | Self::Scause
            | Self::Stval => CsrDomain::Supervisor,
            Self::Siselect => CsrDomain::Indirect,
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
            Self::Vtype
            | Self::Vstart
            | Self::Vxrm
            | Self::Vxsat
            | Self::Vcsr
            | Self::Vl
            | Self::Vlenb => CsrDomain::Vector,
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
            Self::Catalog(_) => true,
            Self::Mcycleh
            | Self::Minstreth
            | Self::Mcyclecfgh
            | Self::Minstretcfgh
            | Self::Mhpmcounterh(_)
            | Self::Menvcfgh
            | Self::Pmpcfg1
            | Self::Pmpcfg3
            | Self::Henvcfgh
            | Self::Htimedeltah => config.is_rv32(),
            _ => true,
        }
    }

    /// Return the writable view of this address when the architecture permits
    /// software writes. Read-only counters, IDs, vector state descriptors, and
    /// pending-interrupt views return `None`.
    pub fn as_writable(self) -> Option<WritableCsr> {
        match self {
            Self::Catalog(_) => None,
            _ => WritableCsr::from_name(&self.encode_asm()),
        }
    }

    pub fn is_architecturally_read_only(self) -> bool {
        match self {
            Self::Catalog(_) => self
                .catalog_entry()
                .map(|entry| !entry.writable)
                .unwrap_or(true),
            _ => self.as_writable().is_none(),
        }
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
    fn enabled_values(config: &RandomConfig) -> Vec<Self> {
        // CSRRS/CSRRC pure reads use fixed architectural x0. This constant
        // source is available independently of the ordinary writable-register
        // range.
        let source_zero_is_available = true;
        if config.csr_selection_config.catalog_read_probes_enabled {
            if !source_zero_is_available {
                return Vec::new();
            }
            return checked_in_standard_csr_catalog()
                .csrs
                .iter()
                .map(|csr| Self::Catalog(csr.address))
                .collect();
        }
        Self::all_values()
            .into_iter()
            .filter(|csr| csr.is_enabled(&config.csr_selection_config))
            .filter(|csr| {
                config
                    .csr_selection_config
                    .csr_name_supported(&csr.encode_asm())
            })
            .filter(|csr| csr.extension_gate_satisfied(&config.csr_selection_config))
            .filter(|csr| csr.is_available_for_profile(config))
            // Set/clear instructions select a ReadableCsr because a zero
            // source can turn the operation into a pure read.  Do not admit
            // an execution-control writable CSR into the generic domain and
            // hope that a later random source happens to be x0: the same
            // selected address can otherwise become a write and invalidate
            // the exit path.  Catalog numeric read probes above remain the
            // explicit all-address pure-read domain.
            .filter(|csr| {
                csr.as_writable()
                    .is_none_or(|writable| writable.is_allowed_in_generic_execution(config))
            })
            .filter(|csr| csr.as_writable().is_some() || source_zero_is_available)
            .collect()
    }

    pub fn enabled_count(config: &RandomConfig) -> usize {
        Self::enabled_values(config).len()
    }

    pub fn random_enabled<R: Rng>(rng: &mut R, config: &RandomConfig) -> Option<Self> {
        let choices = Self::enabled_values(config);
        (!choices.is_empty()).then(|| {
            choices[crate::choose_generation_candidate_index(
                rng,
                config,
                choices.len(),
                "readable-csr-address",
            )]
        })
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

/// Whether the raw value returned by a CSR read is a portable equality input.
///
/// `RecordOnly` is intentionally conservative. It covers capability IDs,
/// counters and counter controls, pending-event views, WARL/WLRL or sticky
/// state, dynamic vector capacity/state, and numeric Unified-DB probes: a
/// conforming CPU may legitimately return a different value. An effective
/// write or unseeded pure read is also record-only regardless of address; use
/// [`CsrSequenceOperand::access_result_portability`] for that access-specific
/// decision. Such a result is still useful trace evidence, but it must not be
/// fed into the ordinary differential-result comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CsrReadResultPortability {
    ComparableWhenSeeded,
    RecordOnly,
}

impl CsrSequenceOperand {
    /// Classify the CSR address itself for a pure read after an exact common
    /// seed has been installed. Access-specific rules are provided by
    /// [`Self::access_result_portability`].
    pub fn read_result_portability(self) -> CsrReadResultPortability {
        let Some(writable) = self.writable() else {
            // Read-only state includes counters/timers, implementation IDs,
            // vector capacity/current configuration, pending-event views and
            // numeric catalog probes. There is no generic way to install an
            // identical value before reading it.
            return CsrReadResultPortability::RecordOnly;
        };
        let behavior = writable.behavior();
        if behavior.warl
            || behavior.wlrl
            || behavior.has_sticky_bits
            || behavior.execution_risk == CsrExecutionRisk::CounterControl
        {
            // A legal attempted seed can still read back differently when two
            // conforming implementations expose different writable fields,
            // supported interrupt/counter sources, privilege modes or sticky
            // state. Keep those results out of the equality domain.
            CsrReadResultPortability::RecordOnly
        } else {
            CsrReadResultPortability::ComparableWhenSeeded
        }
    }

    /// Classify the actual `rd` value of one generated CSR access.
    ///
    /// Every effective write returns the incoming ambient CSR value, and an
    /// unseeded pure read observes ambient state as well. Both are record-only
    /// even for exact-storage CSRs such as `mscratch`. Ordinary comparison is
    /// permitted only for an address classified as seed-comparable when the
    /// sequence really installed that exact common seed.
    pub fn access_result_portability(
        self,
        write_attempted: bool,
        exact_common_seed_installed: bool,
    ) -> CsrReadResultPortability {
        if write_attempted
            || !exact_common_seed_installed
            || self.read_result_portability() == CsrReadResultPortability::RecordOnly
        {
            CsrReadResultPortability::RecordOnly
        } else {
            CsrReadResultPortability::ComparableWhenSeeded
        }
    }

    /// A pure-read seed is safe only when the address has the existing typed
    /// generic save/write/restore contract.  Read-only and control-risk CSR
    /// values intentionally remain record-only rather than inventing a write.
    pub fn pure_read_seedable(self, config: &RandomConfig) -> Option<WritableCsr> {
        if self.read_result_portability() != CsrReadResultPortability::ComparableWhenSeeded {
            return None;
        }
        let writable = self.writable()?;
        writable.validate_write_execution(config).ok()?;
        Some(writable)
    }
    pub fn writable(self) -> Option<WritableCsr> {
        match self {
            Self::Writable(csr) => Some(csr),
            Self::Readable(csr) => csr.as_writable(),
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::Writable(csr) => csr.encode_asm(),
            Self::Readable(csr) => csr.canonical_name(),
        }
    }

    pub fn address(self) -> Option<u16> {
        match self {
            Self::Writable(csr) => csr.address(),
            Self::Readable(csr) => csr.address(),
        }
    }

    pub fn is_architecturally_read_only(self) -> bool {
        matches!(self, Self::Readable(csr) if csr.is_architecturally_read_only())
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
        if let Self::Catalog(address) = self {
            return format!("0x{address:03x}");
        }
        match self {
            Self::Mhpmcounter(index) => return format!("mhpmcounter{index}"),
            Self::Mhpmcounterh(index) => return format!("mhpmcounter{index}h"),
            _ => {}
        }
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
// These are the fields that software may request to write, not a contiguous
// "all low exception codes" range.  In particular, MEDELEG.EM (11) is
// read-only zero, bit 14 is reserved, and the newer guest/virtual-instruction
// causes live at bits 20 through 23.  MIDELEG likewise exposes only the
// supervisor-deliverable interrupt classes; its virtual and machine classes
// are read-only.  Implementations remain free to make individual RW fields
// read-only zero, so a capsule must record the readback rather than assert
// that every bit survives a write.
//
// Source: frozen Unified DB 2182be2,
// spec/std/isa/csr/{medeleg,mideleg}.yaml.
const MEDELEG_MASK: u64 = (1 << 0)
    | (1 << 1)
    | (1 << 2)
    | (1 << 3)
    | (1 << 4)
    | (1 << 5)
    | (1 << 6)
    | (1 << 7)
    | (1 << 8)
    | (1 << 9)
    | (1 << 10)
    | (1 << 12)
    | (1 << 13)
    | (1 << 15)
    | (1 << 20)
    | (1 << 21)
    | (1 << 22)
    | (1 << 23);
const MIDELEG_MASK: u64 = (1 << 1) | (1 << 5) | (1 << 9) | (1 << 13);
// Sscsrind guarantees that standard selector values 0 through 0xfff can be
// written to siselect.  That guarantee deliberately does not imply that a
// following sireg* access has defined semantics for every selector.
const INDIRECT_STANDARD_SELECTOR_MASK: u64 = 0x0fff;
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
// `mcountinhibit` has no field at bit 1.  CY (0), IR (2), and each
// implementation-provided HPM counter field (3..31) are WARL.  A bit for an
// unimplemented HPM counter reads as zero, which is an expected capability
// result rather than a reason to generate the reserved bit 1.
const MCOUNTINHIBIT_MASK: u64 = 0xffff_fffd;
// Smctr defines standard transfer-recording controls at these positions.
// CUSTOM[63:60] is intentionally excluded because its semantics are
// implementation-defined; optional standard controls may legally read zero.
const MCTRCTL_STANDARD_MASK: u64 = (1 << 0)
    | (1 << 1)
    | (1 << 2)
    | (1 << 7)
    | (1 << 8)
    | (1 << 9)
    | (1 << 11)
    | (1 << 12)
    | (1 << 33)
    | (1 << 34)
    | (1 << 35)
    | (1 << 36)
    | (1 << 37)
    | (1 << 40)
    | (1 << 41)
    | (1 << 42)
    | (1 << 43)
    | (1 << 44)
    | (1 << 45)
    | (1 << 46)
    | (1 << 47);
// Smcntrpmf counter configuration has five independent privilege-mode
// inhibit bits.  Bit 63 is hardwired zero and bits 57:0 are WPRI; on RV32
// the same five fields are reached only through the `*cfgh` high-half alias.
const COUNTER_FILTER_MASK: u64 = 0b1_1111 << 58;
const COUNTER_FILTER_HIGH_HALF_MASK: u64 = 0b1_1111 << 26;
const SUPERVISOR_INTERRUPT_MASK: u64 = (1 << 9) | (1 << 5) | (1 << 1);
const SSTATUS_VISIBLE_MASK: u64 =
    (1 << 1) | (1 << 5) | (1 << 6) | (1 << 8) | (0b11 << 13) | (0b11 << 15) | (0b11 << 32);
// Environment-configuration fields ratified in the frozen UDB: STCE,
// PBMTE, ADUE, CBZE, CBCFE, CBIE, SSE, and FIOM.  The high three fields
// occupy bits 31:29 of the RV32 *cfgh aliases, not bits 63:61 of their
// 32-bit CSR write value.
const ENVCFG_LOW_MASK: u64 = (1 << 7) | (1 << 6) | (0b11 << 4) | (1 << 3) | (1 << 0);
const ENVCFG_HIGH_MASK: u64 = (1 << 63) | (1 << 62) | (1 << 61);
const ENVCFG_HIGH_HALF_MASK: u64 = 0b111 << 29;
// HEDELEG deliberately is not MEDELEG: exceptions that are only meaningful
// for VS/VU execution are hard-wired zero in the Hypervisor delegation CSR.
// HIDELEG controls the corresponding virtual interrupt classes, rather than
// the host supervisor classes accepted by MIDELEG.
//
// Sources: frozen Unified DB 2182be2, csr/hedeleg.yaml; ratified H extension
// interrupt delegation layout for hideleg (the frozen DB catalog does not yet
// expose a standalone hideleg YAML record).
const HEDELEG_MASK: u64 = (1 << 0)
    | (1 << 1)
    | (1 << 2)
    | (1 << 3)
    | (1 << 4)
    | (1 << 5)
    | (1 << 6)
    | (1 << 7)
    | (1 << 8)
    | (1 << 12)
    | (1 << 13)
    | (1 << 15);
const HIDELEG_MASK: u64 = (1 << 2) | (1 << 6) | (1 << 10) | (1 << 13);
const HYPERVISOR_INTERRUPT_MASK: u64 = INTERRUPT_MASK;
const HSTATUS_VISIBLE_MASK: u64 = (0b11 << 32) | (1 << 9) | (1 << 8) | (1 << 6) | (1 << 5);
// dcsr.DEBUGVER, EXTCAUSE, CAUSE, and NMIP are status fields written by
// hardware. This mask contains only externally-debugger-writable controls.
const DCSR_WRITABLE_MASK: u64 = (1 << 19)
    | (1 << 18)
    | (1 << 17)
    | (1 << 16)
    | (1 << 15)
    | (1 << 13)
    | (1 << 12)
    | (1 << 11)
    | (1 << 10)
    | (1 << 9)
    | (1 << 5)
    | (1 << 4)
    | (1 << 2)
    | 0b11;

fn xlen_mask(config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        u64::from(u32::MAX)
    } else {
        u64::MAX
    }
}

fn envcfg_mask_for(config: &RandomConfig) -> u64 {
    ENVCFG_LOW_MASK
        | if config.is_rv64() {
            ENVCFG_HIGH_MASK
        } else {
            0
        }
}

fn normalize_mstatus(raw: u64, config: &RandomConfig) -> u64 {
    let mut value = raw & SIMPLE_MSTATUS_MASK;
    value |= raw & (1 << 8);
    let mpp = match (raw >> 11) & 0b11 {
        0b10 => 0b11,
        legal => legal,
    };
    value |= mpp << 11;
    value |= raw & ((0b11 << 13) | (0b11 << 15));
    if config.is_rv64() {
        let legal_xlen = |encoded: u64| match encoded & 0b11 {
            0 | 3 => 2,
            legal => legal,
        };
        value |= legal_xlen(raw >> 32) << 32;
        value |= legal_xlen(raw >> 34) << 34;
    }
    value & xlen_mask(config)
}

fn normalize_misa(raw: u64, config: &RandomConfig) -> u64 {
    let isa_bit = |letter: char| -> u64 { 1u64 << (letter as u32 - 'A' as u32) };
    let mut value = if config.is_rv32() {
        1u64 << 30
    } else {
        2u64 << 62
    };
    value |= isa_bit('I');
    for extension in ['M', 'A', 'C', 'F', 'D', 'S', 'U', 'V'] {
        if raw & isa_bit(extension) != 0 {
            value |= isa_bit(extension);
        }
    }
    if value & isa_bit('D') != 0 {
        value |= isa_bit('F');
    }
    if value & isa_bit('V') != 0 {
        value |= isa_bit('F') | isa_bit('D');
    }
    if value & isa_bit('S') != 0 {
        value |= isa_bit('U');
    }
    value & xlen_mask(config)
}

fn normalize_pmpcfg(raw: u64, config: &RandomConfig) -> u64 {
    let entry_count = if config.is_rv32() { 4 } else { 8 };
    let mut value = 0u64;
    for index in 0..entry_count {
        let source = ((raw >> (index * 8)) & 0x7f) as u8;
        let r = source & 1;
        let w = ((source >> 1) & 1) & r;
        let x = (source >> 2) & 1;
        // NA4 (A=2) is reserved whenever the implementation's PMP
        // granularity exceeds four bytes. The generic typed model has no
        // target-specific granularity contract, so normalize it to NAPOT
        // rather than emitting an encoding that many legal harts reject.
        let a = match (source >> 3) & 0b11 {
            0b10 => 0b11,
            legal => legal,
        };
        value |= u64::from(r | (w << 1) | (x << 2) | (a << 3)) << (index * 8);
    }
    value
}

fn normalize_envcfg(raw: u64, config: &RandomConfig) -> u64 {
    let mut value = raw & envcfg_mask_for(config);
    // CBIE=2 is reserved.  Values 0 (disabled), 1 (flush), and 3
    // (invalidate) are the only standard encodings; implementations may
    // still WARL-coerce 3 according to their CBO capability.
    if (value >> 4) & 0b11 == 0b10 {
        value = (value & !(0b11 << 4)) | (0b11 << 4);
    }
    value
}

fn normalize_satp(raw: u64, config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        let mode = (raw >> 31) & 1;
        if mode == 0 {
            // The privileged ISA defines the complete Bare encoding as zero:
            // ASID and PPN must both be zero, otherwise the write is ignored.
            return 0;
        }
        let asid = (raw >> 22) & 0x1ff;
        let ppn = raw & ((1u64 << 22) - 1);
        (mode << 31) | (asid << 22) | ppn
    } else {
        let requested_mode = (raw >> 60) & 0xf;
        let mode = match requested_mode {
            8..=10 => requested_mode,
            _ => 0,
        };
        if mode == 0 {
            // See the RV64 satp field rules above: Bare is MODE=ASID=PPN=0,
            // rather than a mode bit combined with arbitrary dormant fields.
            return 0;
        }
        let asid = (raw >> 44) & 0xffff;
        let ppn = raw & ((1u64 << 44) - 1);
        (mode << 60) | (asid << 44) | ppn
    }
}

fn normalize_hgatp(raw: u64, config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        let mode = (raw >> 31) & 1;
        if mode == 0 {
            // hgatp Bare likewise requires VMID=PPN=0.
            return 0;
        }
        let vmid = (raw >> 22) & 0x7f;
        // Every paged hgatp mode is x4, so the two low PPN bits are zero.
        let ppn = raw & ((1u64 << 22) - 1) & !0b11;
        (mode << 31) | (vmid << 22) | ppn
    } else {
        let requested_mode = (raw >> 60) & 0xf;
        let mode = match requested_mode {
            8..=10 => requested_mode,
            _ => 0,
        };
        if mode == 0 {
            return 0;
        }
        let vmid = (raw >> 44) & 0x3fff;
        let ppn = raw & ((1u64 << 44) - 1) & !0b11;
        (mode << 60) | (vmid << 44) | ppn
    }
}

fn normalize_cause(raw: u64, config: &RandomConfig) -> u64 {
    let interrupt_bit = u32::from(config.xlen_bits() - 1);
    (raw & (1u64 << interrupt_bit)) | (raw & 0x1f)
}

fn normalize_hstatus(raw: u64, config: &RandomConfig) -> u64 {
    let base = raw & (HSTATUS_VISIBLE_MASK & !(0b11 << 32));
    if config.is_rv32() {
        base
    } else {
        // hstatus.VSXL uses a different encoding from mstatus.{S,U}XL:
        // 0=RV32 and 1=RV64. Values with bit 1 set are reserved.
        let vsxl = match (raw >> 32) & 0b11 {
            0 | 1 => (raw >> 32) & 1,
            _ => 1,
        };
        base | (vsxl << 32)
    }
}

fn normalize_dcsr(raw: u64) -> u64 {
    let mut value = raw & DCSR_WRITABLE_MASK;
    // Privilege encoding 2 is reserved. Keep only U/S/M as a resume
    // candidate without fabricating a DCSR CAUSE or DEBUGVER status value.
    if value & 0b11 == 0b10 {
        value = (value & !0b11) | 0b11;
    }
    value
}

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
        if mode == 0 {
            return 0;
        }
        let asid = (rng.random::<u16>() as u64) & 0x1ff;
        let ppn = rng.random::<u64>() & ((1u64 << 22) - 1);
        (mode << 31) | (asid << 22) | ppn
    } else {
        let mode = pick(rng, &[0u64, 8, 9, 10]);
        if mode == 0 {
            return 0;
        }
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

/// `vcsr` is the architectural alias combining `vxrm` in bits 2:1 and
/// `vxsat` in bit 0. Generating it as one value is important: emitting a
/// full-width random source would deliberately write reserved bits, while
/// emitting only `vxrm` would never test the alias's saturation flag.
fn random_vcsr<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    (random_vxrm(rng) << 1) | random_vxsat(rng)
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

fn random_menvcfg<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    normalize_envcfg(rng.random::<u64>(), config)
}

fn random_henvcfg<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    normalize_envcfg(rng.random::<u64>(), config)
}

fn random_envcfg_high_half<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    rng.random::<u64>() & ENVCFG_HIGH_HALF_MASK
}

fn random_pmpcfg_entry<R: Rng + ?Sized>(rng: &mut R) -> u8 {
    let r = rng.random::<bool>() as u8;
    // W=1 with R=0 is a reserved encoding when Smepmp is absent. Preserve a
    // stable architectural interpretation while still covering every A/X bit.
    let w = (rng.random::<bool>() as u8) & r;
    let x = rng.random::<bool>() as u8;
    // NA4 requires a declared four-byte PMP granularity. It is deliberately
    // left to a future platform-specific PMP capsule instead of being mixed
    // into the generic no-platform-contract value domain.
    let a = pick(rng, &[0b00u8, 0b01, 0b11]);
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
        let vsxl = pick(rng, &[0u64, 1]) << 32;
        vsxl | base
    }
}

fn random_hgatp<R: Rng + ?Sized>(rng: &mut R, config: &RandomConfig) -> u64 {
    if config.is_rv32() {
        let mode = rng.random::<bool>() as u64;
        if mode == 0 {
            return 0;
        }
        let vmid = rng.random::<u64>() & 0x7f;
        let ppn = rng.random::<u64>() & ((1u64 << 22) - 1) & !0b11;
        (mode << 31) | (vmid << 22) | ppn
    } else {
        let mode = pick(rng, &[0u64, 8, 9, 10]);
        if mode == 0 {
            return 0;
        }
        let vmid = rng.random::<u64>() & 0x3fff;
        let ppn = rng.random::<u64>() & ((1u64 << 44) - 1) & !0b11;
        (mode << 60) | (vmid << 44) | ppn
    }
}

fn random_hvictl<R: Rng + ?Sized>(rng: &mut R) -> u64 {
    random_masked(rng, 0xFFFF)
}

fn normalize_mnstatus(raw: u64) -> u64 {
    let mnpp = match (raw >> 11) & 0b11 {
        0b10 => 0b11,
        legal => legal,
    };
    // MNIE is deliberately clear. It is write-one sticky once software has
    // enabled it and therefore cannot take part in save/write/restore.
    (mnpp << 11) | (raw & ((1 << 9) | (1 << 7)))
}

fn random_mnstatus<R: Rng + ?Sized>(rng: &mut R, _config: &RandomConfig) -> u64 {
    let mnpp = pick(rng, &[0u64, 1, 3]) << 11;
    mnpp | ((rng.random::<bool>() as u64) << 9) | ((rng.random::<bool>() as u64) << 7)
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
    let mut value = rng.random::<u64>() & DCSR_WRITABLE_MASK;
    // PRV=2 is reserved; supported privilege availability is determined by
    // the external Debug Module contract, not by random reserved encodings.
    value = (value & !0b11) | pick(rng, &[0u64, 1, 3]);
    value
}

