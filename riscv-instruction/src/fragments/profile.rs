//! Explicit platform and observation contracts, separate from ISA bits.

use serde::{Deserialize, Serialize};

pub(crate) const MIN_CMO_BLOCK_BYTES: u32 = 16;
pub(crate) const MAX_CMO_BLOCK_BYTES: u32 = 256;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FragmentExecutionProfile {
    pub architectural_byte_effects: bool,
    pub contiguous_private_pages: bool,
    pub page_bytes: Option<u32>,
    pub interrupts_disabled: bool,
    /// The handler must not store cycle/time/instret or other uncontrolled
    /// counters into the architectural trace. Such stores remain observable;
    /// setting this flag never grants an exemption for them.
    pub handler_logs_uncontrolled_counters: bool,
    pub lrsc_eventuality: bool,
    /// Common execution-profile guarantee, supplied explicitly for every
    /// provider participating in a differential run: each constrained S15
    /// LR/SC retry unit succeeds within this many one-based attempts. ISA
    /// eventuality alone does not provide a numeric bound, so omission keeps
    /// S15 unavailable for finite-LocalCFG admission.
    pub lrsc_success_guaranteed_within_attempts: Option<u16>,
    pub retry_trace_identity: bool,
    pub cache_block_bytes: Option<u32>,
    pub cmo_legal: bool,
    pub flen_bits: Option<u16>,
    pub fp_state_available: bool,
    pub fp_register_effects: bool,
    /// The provider establishes FS=Dirty at fragment entry. This avoids an
    /// untracked Clean/Initial-to-Dirty privilege-status transition from the
    /// first FP instruction; the fragment capsule restores fcsr but does not
    /// implement a general mstatus/sstatus FS restoration contract.
    pub fp_status_dirty_at_entry: bool,
    pub csr_effects: bool,
    pub vlen_bits: Option<u32>,
    pub elen_bits: Option<u16>,
    pub vector_state_available: bool,
    pub vector_register_effects: bool,
    /// The provider establishes the common VS=Dirty entry baseline. This is
    /// required because the fragment capsule has no general privilege-status
    /// transfer model and must not cause an unobserved VS status transition.
    pub vector_status_dirty_at_entry: bool,
    pub system: Option<FragmentSystemProfile>,
}

impl FragmentExecutionProfile {
    /// Even a base fragment contains a variable-length READY and DONE poll.
    /// An asynchronous handler cannot save a transient wait state without
    /// exposing legal scheduling differences as ordinary memory writes.
    pub fn admits_poll(&self) -> bool {
        self.interrupts_disabled && !self.handler_logs_uncontrolled_counters
    }

    pub fn admits_lrsc(&self) -> bool {
        self.architectural_byte_effects
            && self.admits_poll()
            && self.lrsc_eventuality
            && self
                .lrsc_success_guaranteed_within_attempts
                .is_some_and(|attempts| (1..=256).contains(&attempts))
            && self.retry_trace_identity
    }

    /// Return the explicit common-provider successful-attempt bound, if it is
    /// well formed. This is a platform fact; it must never be inferred from
    /// architectural LR/SC eventuality or fragment BODY length.
    pub fn lrsc_success_attempt_bound(&self) -> Option<u16> {
        self.lrsc_success_guaranteed_within_attempts
            .filter(|attempts| (1..=256).contains(attempts))
    }
    pub fn admits_cmo(&self) -> bool {
        self.architectural_byte_effects
            && self.admits_poll()
            && self.cmo_legal
            && self.cache_block_bytes.is_some_and(|bytes| {
                bytes.is_power_of_two()
                    && (MIN_CMO_BLOCK_BYTES..=MAX_CMO_BLOCK_BYTES).contains(&bytes)
            })
    }
    pub fn admits_fp(&self) -> bool {
        self.admits_poll()
            && self.fp_state_available
            && self.fp_register_effects
            && self.fp_status_dirty_at_entry
            && self.csr_effects
            // FLEN is the width of the architectural FP register state, not
            // the maximum arithmetic format a fragment may observe. Q extends
            // that state to 128 bits; lower-precision operations remain valid
            // at that width as well.
            && matches!(self.flen_bits, Some(32 | 64 | 128))
    }
    pub fn admits_vector(&self) -> bool {
        self.admits_poll()
            && self.vector_state_available
            && self.vector_register_effects
            && self.vector_status_dirty_at_entry
            && self.csr_effects
            && self
                .vlen_bits
                .is_some_and(|bits| bits.is_power_of_two() && (128..=4096).contains(&bits))
            && self.elen_bits.is_some_and(|bits| {
                bits.is_power_of_two()
                    && bits >= 32
                    && u32::from(bits) <= self.vlen_bits.unwrap_or(0)
            })
    }
}

/// Required privilege at the existing runner's entry hook. Generators never
/// implement a second privilege switch or exception handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FragmentPrivilege {
    Machine,
    Supervisor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentStaticAliasProfile {
    pub virtual_addresses: [u64; 2],
    pub byte_offset: u64,
    pub width_bytes: u8,
    pub mappings_preestablished: bool,
    pub accessed_dirty_preinitialized: bool,
}

/// Bytes from the existing assembler, retained with the exact typed assembly.
/// They must be independently disassembled and checked by the runner before
/// admitting a code-patch program. DUT writes never supply expected bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentCodeEncoding {
    pub instructions: Vec<String>,
    pub bytes: Vec<u8>,
    pub toolchain_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentCodeSlotProfile {
    pub byte_offset: u64,
    pub size_bytes: u32,
    pub executable: bool,
    pub writable: bool,
    pub old_immediate: i16,
    pub new_immediate: i16,
    /// Exactly two equal-size assembler artifacts for this fixed slot. Each
    /// has a permanent TEMP-register return at the same final word; the
    /// baseline is version zero. Supported slots are 8 to 64 bytes, aligned
    /// to the four-byte instruction words installed by the fragment.
    pub versions: Vec<FragmentCodeEncoding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentSv39Profile {
    pub test_virtual_address: u64,
    pub old_page_offset: u64,
    pub new_page_offset: u64,
    pub leaf_pte_offset: u64,
    /// Independent subtree used by the non-leaf permission-fault scenario.
    #[serde(default)]
    pub fault_virtual_address: Option<u64>,
    pub parent_pte_offset: Option<u64>,
    pub next_table_physical_address: Option<u64>,
    /// Existing tables below the test parent map the old page with A/D set;
    /// they are outside the initialized fragment object and stay immutable.
    pub lower_tables_preestablished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentExpectedTrapProfile {
    pub skip_four_byte_load: bool,
    pub preserves_destination: bool,
    pub preserves_all_gprs: bool,
    pub architectural_handler_writes: bool,
    pub exact_cause_and_tval: bool,
}

/// Concrete, replayable platform facts. Address normalization supplements
/// actual-address checking; providers must execute exactly these bindings.
/// The existing entry hook supplies the stated privilege and fixed satp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentSystemProfile {
    pub data_virtual_address: u64,
    pub data_physical_address: u64,
    pub entry_privilege: FragmentPrivilege,
    pub fixed_satp: Option<u64>,
    pub stable_control_path: bool,
    pub implicit_memory_writes_disabled: bool,
    #[serde(default)]
    pub static_alias: Option<FragmentStaticAliasProfile>,
    #[serde(default)]
    pub code_slot: Option<FragmentCodeSlotProfile>,
    #[serde(default)]
    pub sv39: Option<FragmentSv39Profile>,
    #[serde(default)]
    pub expected_trap: Option<FragmentExpectedTrapProfile>,
    /// Provider intersection declares complete raw CSR-write observations
    /// and a handler shape that establishes the post-recovery
    /// `mepc/mcause/mtval` baseline. Final-ELF and raw-trace checks still bind
    /// the concrete handler for each run. It is overwritten from provider
    /// metadata when profiles are bound; callers cannot grant this capability.
    #[serde(default)]
    pub trap_csr_baseline_observable: bool,
}
