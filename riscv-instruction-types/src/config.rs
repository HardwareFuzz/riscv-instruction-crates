//! Serializable policy for value, state, control-flow and concurrency generation.
//!
//! This module is the configuration reference for instruction and sequence
//! generation. Configuration is deliberately more explicit than a typical
//! fuzzer-options structure: a field can describe an operand domain, a desired
//! test scenario, or a fact about the execution platform. Those three kinds of
//! input have different effects and must not be treated as interchangeable.
//!
//! # Configuration model
//!
//! | Kind | Examples | What it changes |
//! | --- | --- | --- |
//! | Architectural profile | [`IsaProfile`], [`VectorExecutionConfig::vlen_bits`] | Rejects instructions or values that the selected XLEN, FLEN, VLEN, or ELEN cannot execute. It never adds an ISA extension. |
//! | Operand domain | [`RegisterOperandConfig`], [`MemoryAccessConfig`], [`CsrSelectionConfig`] | Restricts values that may appear in the main instruction's encoded operand slots. |
//! | Directed scenario | [`ScalarIntegerExecutionConfig`], [`AtomicExecutionConfig`], [`ControlFlowExecutionConfig`] | Requests a concrete relationship such as divide-by-zero, register aliasing, a taken branch, or a CAS mismatch. |
//! | Runtime-state contract | [`FloatingPointExecutionConfig`], [`VectorExecutionConfig`], [`CsrExecutionConfig`] | Authorizes setup/capture/restore instructions around the target and describes state that the harness makes available. |
//! | Platform capability | [`TableJumpConfig`], [`PrivilegedReturnConfig`], [`WaitConfig`] | States a fact that cannot be inferred from an opcode, such as writable JVT state, M-mode CSR access, or a bounded wait strategy. |
//! | Cross-hart policy | [`MultihartSequenceConfig`] and its optional family configs | Selects real shared-address topologies, finite rendezvous protocols, scheduling domains, and platform contracts. |
//!
//! [`RandomConfig`] is the top-level single-hart configuration. Batch target
//! selection is intentionally separate and lives in
//! `riscv_instruction::GenerationPlan`; selecting an extension does not fill in
//! the runtime contracts needed to execute every instruction in that extension.
//! Multi-hart planning takes a [`MultihartSequenceConfig`] in addition to the
//! per-instruction [`RandomConfig`].
//!
//! # How fields map to an instruction
//!
//! For `lw x10, 16(x8)`:
//!
//! - [`RegisterOperandConfig::integer_register_number_ranges`] controls `x10`;
//! - [`MemoryAccessConfig::memory_base_register_number_ranges`] controls `x8`;
//! - [`MemoryAccessConfig::memory_offset_immediate_range`] controls `16`;
//! - [`MemoryAccessConfig::memory_base_address_range`] controls the address
//!   loaded into `x8` by a generated setup instruction;
//! - [`MemoryAccessConfig::address_patterns`] decides whether the complete
//!   access is placed in the interior, on a cache/page edge, or across a
//!   deliberately misaligned boundary.
//!
//! For `csrrw x10, mstatus, x11`, [`CsrSelectionConfig`] controls whether
//! `mstatus` may occupy the CSR operand slot, while [`CsrExecutionConfig`]
//! controls whether the access may run, whether writes are saved/restored, and
//! whether the post-write value is captured. Merely enabling the CSR name does
//! not grant privilege or make a destructive write safe.
//!
//! For `fadd.s f0, f1, f2`, [`RegisterOperandConfig`] selects the physical
//! `f` registers. [`FloatingPointExecutionConfig`] selects exact input bit
//! patterns, NaN-boxing states, rounding modes, and `fflags` state, and causes
//! the generator to emit the required save/initialize/capture/restore capsule.
//!
//! # Defaults, empty domains, and errors
//!
//! [`Default`] is a safe serialization baseline, not a promise that every
//! instruction family can execute. In particular:
//!
//! - an empty scenario vector normally disables that directed family or makes
//!   a request for that family fail;
//! - `false` platform-capability fields mean “the caller has not supplied this
//!   contract”, not “try a weaker substitute”;
//! - `None` for a scratch-memory range means the associated staging capsule is
//!   unavailable;
//! - probabilities are inclusive values in `0.0..=1.0` (`0.0` never selects
//!   the feature and `1.0` always selects it when eligible);
//! - range tuples are inclusive on both ends;
//! - duplicate strategy values are rejected where they would bias a coverage
//!   denominator;
//! - incompatible settings return [`RandomGenerationError`]. The generator
//!   does not clamp a value, widen a range, add an extension, delete a target,
//!   or silently choose an unconfigured scenario.
//!
//! Call [`RandomConfig::validate`] before a long run to catch global structural
//! errors. Instruction-specific requirements are also checked when that
//! instruction is requested, because a scalar-only configuration need not
//! provide vector, privileged, or multi-hart capabilities it never uses.
//!
//! ```
//! use riscv_instruction_types::{
//!     GenerationSelectionMode, IsaProfile, RandomConfig, XLen,
//! };
//!
//! let mut config = RandomConfig {
//!     isa_profile: IsaProfile::new(XLen::X64, None),
//!     edge_case_probability: 1.0,
//!     ..RandomConfig::default()
//! };
//! config.generation_coverage_config.selection_mode =
//!     GenerationSelectionMode::CoverageCycle;
//! config.generation_coverage_config.cycle_index = 7;
//!
//! // This checks global ranges, probabilities, duplicates, and architectural
//! // widths. A requested instruction may still require a family-specific
//! // runtime contract that this scalar baseline intentionally leaves disabled.
//! config.validate()?;
//! # Ok::<(), riscv_instruction_types::RandomGenerationError>(())
//! ```
//!
//! # Memory configuration example
//!
//! ```
//! use riscv_instruction_types::{
//!     MemoryAccessConfig, MemoryAddressPattern, RandomConfig,
//!     RegisterOperandConfig,
//! };
//!
//! let config = RandomConfig {
//!     register_operand_config: RegisterOperandConfig {
//!         integer_register_number_ranges: (8, 16).into(),
//!         record_only_integer_register_number_ranges: (17, 31).into(),
//!         ..RegisterOperandConfig::default()
//!     },
//!     memory_access_config: MemoryAccessConfig {
//!         memory_base_address_range: (0x8000_0000, 0x8000_ffff),
//!         memory_offset_immediate_range: (-128, 127),
//!         memory_base_register_number_ranges: (5, 6).into(),
//!         address_patterns: vec![
//!             MemoryAddressPattern::AlignedInterior,
//!             MemoryAddressPattern::CacheLineEdge,
//!             MemoryAddressPattern::PageEdge,
//!         ],
//!         cache_block_size_bytes: Some(64),
//!     },
//!     ..RandomConfig::default()
//! };
//!
//! config.validate()?;
//! # Ok::<(), riscv_instruction_types::RandomGenerationError>(())
//! ```
//!
//! This configuration permits naturally aligned interior/edge accesses whose
//! complete byte footprint remains in `0x8000_0000..=0x8000_ffff`. It does not
//! request misalignment tests. `cache_block_size_bytes` enables exact CBO and
//! same-cache-line calculations; it does not change ordinary load/store width.
//!
//! # CSR configuration example
//!
//! ```
//! use riscv_instruction_types::{
//!     CsrExecutionConfig, CsrSelectionConfig, RandomConfig,
//! };
//!
//! let config = RandomConfig {
//!     csr_selection_config: CsrSelectionConfig {
//!         machine_csr_operands_enabled: true,
//!         floating_csr_operands_enabled: true,
//!         ..CsrSelectionConfig::default()
//!     },
//!     csr_execution_config: CsrExecutionConfig {
//!         machine_mode_access: true,
//!         floating_state_enabled: true,
//!         linearize_writes: true,
//!         capture_write_readback: true,
//!         ..CsrExecutionConfig::default()
//!     },
//!     ..RandomConfig::default()
//! };
//!
//! config.validate()?;
//! # Ok::<(), riscv_instruction_types::RandomGenerationError>(())
//! ```
//!
//! The first structure widens the candidate CSR-name domain. The second says
//! that generated code may execute the selected accesses in M-mode, that FP
//! state is enabled, and that writable state must be restored. PMP, Debug,
//! vector, supervisor, translation-control, and intentional WARL-coercion
//! testing remain disabled.
//!
//! # Serialization and replay
//!
//! Configuration types derive Serde traits so a failing policy can be stored
//! alongside the RNG seed. Deserializing a configuration does not validate it;
//! call [`RandomConfig::validate`] or [`MultihartSequenceConfig::validate`]
//! after loading untrusted or hand-edited data.
#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

use crate::{
    MultihartBackoffStrategy, MultihartLaunchOrder, MultihartScheduleShape, RandomGenerationError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Architectural integer register width.
pub enum XLen {
    /// 32-bit integer ISA base.
    X32,
    /// 64-bit integer ISA base.
    X64,
}

impl XLen {
    /// Return the width in bits.
    pub const fn bits(self) -> u8 {
        match self {
            Self::X32 => 32,
            Self::X64 => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
/// Architectural floating-point register width available to a generated program.
pub enum FLen {
    /// 32-bit floating-point registers.
    F32,
    /// 64-bit floating-point registers.
    F64,
    /// 128-bit floating-point registers.
    F128,
}

impl FLen {
    /// Return the width in bits.
    pub const fn bits(self) -> u8 {
        match self {
            Self::F32 => 32,
            Self::F64 => 64,
            Self::F128 => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Exact XLEN/FLEN execution profile used to validate typed sequences.
pub struct IsaProfile {
    /// Integer ISA width.
    pub xlen: XLen,
    /// Available floating-point width, or `None` when FP state is unavailable.
    pub flen: Option<FLen>,
}

impl IsaProfile {
    /// Construct an exact ISA profile.
    pub const fn new(xlen: XLen, flen: Option<FLen>) -> Self {
        Self { xlen, flen }
    }

    /// Construct an RV32 profile without floating-point state.
    pub const fn rv32() -> Self {
        Self::new(XLen::X32, None)
    }

    /// Construct an RV64 profile without floating-point state.
    pub const fn rv64() -> Self {
        Self::new(XLen::X64, None)
    }

    /// Return this profile's XLEN in bits.
    pub const fn xlen_bits(self) -> u8 {
        self.xlen.bits()
    }

    /// Test whether the profile supplies at least the requested FLEN.
    pub const fn supports_flen(self, required: FLen) -> bool {
        match self.flen {
            Some(flen) => flen.bits() >= required.bits(),
            None => false,
        }
    }
}

/// Selection policy used by semantic candidate domains during random sequence generation.
///
/// `CoverageCycle` is deliberately deterministic: for a fixed `cycle_index`, every candidate
/// domain chooses a stable member, and advancing the index walks every member of each domain
/// before repeating.  This lets catalog sweeps guarantee value-class coverage without replacing
/// the ordinary seeded-random mode used by long fuzz campaigns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum GenerationSelectionMode {
    /// Seeded stochastic selection within each legal domain.
    #[default]
    Random,
    /// Deterministic cycling through semantic-domain members.
    CoverageCycle,
}

/// Global scheduling coordinates for semantic value, register-relationship, and state domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GenerationCoverageConfig {
    /// Selection algorithm applied to every semantic candidate domain.
    ///
    /// [`GenerationSelectionMode::Random`] consumes the caller's RNG.
    /// [`GenerationSelectionMode::CoverageCycle`] instead maps
    /// [`cycle_index`](Self::cycle_index) to a stable member, which is useful
    /// for finite catalog sweeps where rare value classes must not be missed.
    #[serde(default)]
    pub selection_mode: GenerationSelectionMode,
    /// Zero-based coverage-cycle index. It is ignored in [`GenerationSelectionMode::Random`].
    #[serde(default)]
    pub cycle_index: u64,
}

/// An inclusive union of register-number sub-ranges for one operand role.
///
/// Every role (ordinary integer operands, record-only results, floating-point
/// operands, vector operands, memory bases) may be split into several disjoint
/// segments. Splitting lets a role include a compressed-register band
/// (x8-x15, the 3-bit RVC encodable numbers) alongside its ordinary band when
/// an instruction's operand encoding requires it. Stack-relative compressed
/// results such as `c.addi4spn` are kept observable and are normalized by the
/// diff layer with an x2 pre-state witness; they are not made record-only by
/// this allocator configuration.
///
/// TOML/JSON accept either a single segment `[lo, hi]` or a list of segments
/// `[[lo, hi], ...]`; the single form is the backward-compatible spelling of
/// the legacy per-role range. Values serialize as the list form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegisterSegments(Vec<(u8, u8)>);

impl RegisterSegments {
    /// A single-segment domain from `min` to `max` inclusive.
    pub fn single(min: u8, max: u8) -> Self {
        Self(vec![(min, max)])
    }

    /// Directly wrap a segment list (used by the serde implementation).
    pub fn from_segments(segments: Vec<(u8, u8)>) -> Self {
        Self(segments)
    }

    /// The ordered segments as a slice.
    pub fn as_slice(&self) -> &[(u8, u8)] {
        &self.0
    }

    /// Number of segments in the domain.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the domain has no segments at all.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Total count of distinct register numbers covered by all segments.
    pub fn total_count(&self) -> usize {
        self.0
            .iter()
            .map(|(lo, hi)| usize::from(*hi) + 1 - usize::from(*lo))
            .sum()
    }

    /// The smallest covered register number, if any segment is nonempty.
    pub fn min(&self) -> Option<u8> {
        self.0.iter().map(|(lo, _)| *lo).min()
    }

    /// The largest covered register number, if any segment is nonempty.
    pub fn max(&self) -> Option<u8> {
        self.0.iter().map(|(_, hi)| *hi).max()
    }

    /// Whether `number` lies inside at least one segment.
    pub fn contains(&self, number: u8) -> bool {
        self.0.iter().any(|(lo, hi)| *lo <= number && number <= *hi)
    }

    /// Iterate over every register number covered by the segments, in segment
    /// order.
    pub fn numbers(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.iter().flat_map(|(lo, hi)| *lo..=*hi)
    }

    /// Sample one covered register number uniformly across all segments.
    ///
    /// `None` when the domain is empty.
    pub fn sample<R: rand::Rng + ?Sized>(&self, rng: &mut R) -> Option<u8> {
        let total = self.total_count();
        if total == 0 {
            return None;
        }
        let mut index = rng.random_range(0..total);
        for (lo, hi) in &self.0 {
            let width = usize::from(*hi) + 1 - usize::from(*lo);
            if index < width {
                return Some(*lo + index as u8);
            }
            index -= width;
        }
        unreachable!("index {index} exceeded total {total}")
    }

    /// Validate that the domain is nonempty, every segment is ordered, stays
    /// within architectural register numbers 0..=31, and segments are pairwise
    /// disjoint.
    fn validate(&self, field: &str) -> Result<(), RandomGenerationError> {
        if self.0.is_empty() {
            return Err(invalid_config(format!(
                "{field} must contain at least one segment"
            )));
        }
        let mut seen = [false; 32];
        for (index, (lo, hi)) in self.0.iter().enumerate() {
            if lo > hi {
                return Err(invalid_config(format!(
                    "{field} segment #{index} must be ordered, got {lo}..={hi}"
                )));
            }
            if *hi > 31 {
                return Err(invalid_config(format!(
                    "{field} segment #{index} must stay within architectural register numbers 0..=31, got {lo}..={hi}"
                )));
            }
            for number in *lo..=*hi {
                if seen[usize::from(number)] {
                    return Err(invalid_config(format!(
                        "{field} segments must be pairwise disjoint, duplicate register x{number}"
                    )));
                }
                seen[usize::from(number)] = true;
            }
        }
        Ok(())
    }
}

impl Default for RegisterSegments {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl From<(u8, u8)> for RegisterSegments {
    fn from(range: (u8, u8)) -> Self {
        Self::single(range.0, range.1)
    }
}

impl<'de> Deserialize<'de> for RegisterSegments {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Single([u8; 2]),
            Multi(Vec<[u8; 2]>),
        }
        let repr = Repr::deserialize(deserializer)?;
        let segments = match repr {
            Repr::Single([lo, hi]) => vec![(lo, hi)],
            Repr::Multi(segments) => segments
                .into_iter()
                .map(|[lo, hi]| (lo, hi))
                .collect::<Vec<_>>(),
        };
        Ok(RegisterSegments::from_segments(segments))
    }
}

/// Constrains which architectural register numbers may appear in operand
/// positions of the main instruction.
///
/// Read this in terms of a full instruction, not an abstract operand name.
/// For example:
/// - in `add x10, x11, x12`, these settings constrain `x10`, `x11`, and `x12`
/// - in `fadd.s f0, f1, f2`, they constrain `f0`, `f1`, and `f2`
/// - in `vadd.vv v8, v9, v10`, they constrain `v8`, `v9`, and `v10`
///
/// Helper bookkeeping registers are leased from the integer operand range for
/// one instruction capsule. The record-only result range is a disjoint
/// integer-register role. Configuration validation rejects overlap with that
/// exclusive range instead of treating the ordinary range as an envelope with
/// a hidden hole. Ordinary operands and memory bases may overlap when an
/// encoding requires it, notably compressed loads/stores whose operands are
/// both restricted to x8-x15.
///
/// Every role below accepts multiple disjoint segments; each segment may cover
/// compressed-encodable registers (x8-x15). The legacy single-range field name
/// (`integer_register_number_range` etc.) remains accepted as an alias and
/// deserializes to a one-segment domain, so existing configs keep working.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterOperandConfig {
    /// Inclusive register-number segments allowed in integer register operand
    /// slots.
    ///
    /// Example: in `add x10, x11, x12`, these segments control the numbers that
    /// may appear in place of `x10`, `x11`, and `x12`. In `lw x10, 16(x8)`, they
    /// control the destination register `x10` but not the memory-base register
    /// `x8` when that base uses a memory-specific register wrapper.
    #[serde(alias = "integer_register_number_range")]
    pub integer_register_number_ranges: RegisterSegments,
    /// Integer-register segments used only for values whose raw bits may
    /// legitimately differ across executions or conforming CPUs.
    ///
    /// Ordinary instruction operands, general-purpose dependency feedback, and
    /// ordinary memory bases must never use this role. A typed setup capsule
    /// may use a record-only register as its private address only for that
    /// capsule's own source initialization or protocol memory accesses; the
    /// address must not escape into later ordinary generated execution. A
    /// harness may record writes to the interval for diagnostics, but those
    /// values are excluded from the ordinary equality verdict. Private
    /// protocol capsules may use these registers for synchronization
    /// addresses, polling values, and counters. A generated capsule may also
    /// consume a value locally when required by its contract, such as CSR
    /// restore, a generated local label address, or call/return through a
    /// PC-derived link. Dynamic CSR reads, provider-relative source addresses,
    /// PC-relative address materialization (`auipc`/`lla`), mutable jump links,
    /// and private rendezvous helpers use this isolation contract.
    ///
    /// A segment may cover compressed-encodable registers (x8-x15) when a
    /// private protocol needs such an encoding. `c.addi4spn` remains an
    /// observable architectural result and is normalized by the diff layer
    /// only after validating its x2 pre-state and exact destination value.
    #[serde(
        default = "RegisterOperandConfig::default_record_only_integer_register_number_ranges",
        alias = "record_only_integer_register_number_range"
    )]
    pub record_only_integer_register_number_ranges: RegisterSegments,
    /// Inclusive floating-point register-number segments allowed in
    /// floating-point register operand slots.
    ///
    /// Example: in `fadd.s f0, f1, f2`, these segments control the numbers that
    /// may appear in the `f0`, `f1`, and `f2` positions.
    #[serde(alias = "floating_point_register_number_range")]
    pub floating_point_register_number_ranges: RegisterSegments,
    /// Inclusive vector register-number segments allowed in vector register
    /// operand slots.
    ///
    /// Example: in `vadd.vv v8, v9, v10`, these segments control the numbers that
    /// may appear in the `v8`, `v9`, and `v10` positions.
    #[serde(alias = "vector_register_number_range")]
    pub vector_register_number_ranges: RegisterSegments,
}

impl RegisterOperandConfig {
    fn default_record_only_integer_register_number_ranges() -> RegisterSegments {
        RegisterSegments::single(17, 31)
    }

    /// Return whether `number` belongs to the exclusive record-only result
    /// segments.
    ///
    /// A `true` result means the harness may capture the register value for
    /// diagnostics, but generated dependencies and differential comparisons
    /// must not consume it as a deterministic architectural value.
    pub fn integer_register_is_record_only(&self, number: u8) -> bool {
        self.record_only_integer_register_number_ranges
            .contains(number)
    }
}

impl Default for RegisterOperandConfig {
    fn default() -> Self {
        Self {
            integer_register_number_ranges: RegisterSegments::single(8, 16),
            record_only_integer_register_number_ranges:
                Self::default_record_only_integer_register_number_ranges(),
            floating_point_register_number_ranges: RegisterSegments::single(0, 31),
            vector_register_number_ranges: RegisterSegments::single(0, 31),
        }
    }
}

/// Controls the memory-specific parts of random generation.
///
/// Read this against a full memory instruction such as `lw x10, 16(x8)`:
/// - `x8` is the memory base register
/// - `16` is the memory offset immediate
/// - before the `lw`, sequence generation may inject `li x8, <addr>` to make
///   the base register usable
///
/// The fields below map those operands to an executable-address contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MemoryAddressPattern {
    /// Any naturally aligned effective address whose complete footprint fits.
    AlignedInterior,
    /// The first naturally aligned effective address in the configured window.
    AlignedLowest,
    /// The last naturally aligned effective address in the configured window.
    AlignedHighest,
    /// A naturally aligned access beginning at or ending immediately before a
    /// 64-byte cache-line boundary, without leaving the configured window.
    CacheLineEdge,
    /// A naturally aligned access beginning at or ending immediately before a
    /// 4-KiB page boundary, without leaving the configured window.
    PageEdge,
    /// A deliberately non-naturally-aligned effective address whose complete
    /// footprint remains in the configured window.
    MisalignedInterior,
    /// A deliberately misaligned access split across a 64-byte cache line.
    CacheLineSplit,
    /// A deliberately misaligned access split across a 4-KiB page boundary.
    PageSplit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Address, displacement and base-register policy for memory targets.
pub struct MemoryAccessConfig {
    /// Inclusive range of base address values that may be loaded into the
    /// memory base register during sequence setup.
    ///
    /// Example: if the main instruction is `lw x10, 16(x8)`, sequence
    /// generation may inject `li x8, 0x8000_0040` first. This field controls
    /// the allowed range for that injected address value. Safe scalar setup
    /// additionally requires the effective address and every byte in the
    /// architectural footprint to remain inside the same inclusive range.
    pub memory_base_address_range: (u64, u64),
    /// Inclusive range of memory offset immediates used by memory-aware
    /// immediate operand types.
    ///
    /// Example: in `lw x10, 16(x8)`, this field controls the `16`. In
    /// `sw x9, -32(x18)`, it controls the `-32`. It does not automatically
    /// constrain unrelated ALU immediates such as the `123` in
    /// `addi x10, x11, 123`.
    pub memory_offset_immediate_range: (i64, i64),
    /// Inclusive integer register-number segments allowed in the memory base
    /// register position.
    ///
    /// Example: in `lw x10, 16(x8)`, these segments control which `xN` may
    /// appear in the `x8` position when the operand type is a memory-base
    /// register wrapper such as `BaseAddressRegister`. A segment may cover
    /// compressed-encodable registers (x8-x15) so compressed loads/stores can
    /// use a memory base in their 3-bit RVC field.
    #[serde(alias = "memory_base_register_number_range")]
    pub memory_base_register_number_ranges: RegisterSegments,
    /// Explicit safe-address strategies available to scalar, atomic, cache
    /// block, and prefetch instructions. Empty is rejected at the point a
    /// non-vector memory instruction is generated.
    #[serde(default)]
    pub address_patterns: Vec<MemoryAddressPattern>,
    /// Concrete cache-block size used by CBO instructions. The ISA extension
    /// does not by itself determine this platform property, so `None` is
    /// rejected when a CBO instruction is generated.
    #[serde(default)]
    pub cache_block_size_bytes: Option<u32>,
}

/// Directed architectural outcome for a generated store-conditional instruction.
///
/// These are execution capsules rather than preferences. Once selected, sequence generation
/// must construct the requested architectural relationship or return an error; it never emits
/// an unpaired SC and guesses which outcome the implementation will choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreConditionalScenario {
    /// Retry the generated SC in a constrained LR/SC loop until it succeeds.
    ///
    /// The loop contains only an LR, the generated SC, and a backward conditional branch, so it
    /// satisfies the Zalrsc constrained-loop instruction and size rules. Forward progress still
    /// depends on the execution-environment capabilities declared in [`LrScExecutionConfig`].
    ConstrainedLoopEventuallySucceeds,
    /// Execute an LR and a helper SC before the generated SC. The helper SC invalidates the
    /// hart's reservation regardless of its own result, so the generated SC must fail because an
    /// intervening SC occurred after the latest LR.
    ForcedFailureByInterveningSc,
}

/// Execution-environment contract and directed outcomes for Zalrsc instructions.
///
/// LR targets always receive a post-target SC that invalidates the reservation before the next
/// logical sequence. SC targets require a nonempty `store_conditional_scenarios` domain. The
/// capability booleans below are not inferred from Zalrsc or from a memory address range.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LrScExecutionConfig {
    /// Legal outcome capsules for generated SC instructions. Empty is an explicit opt-out and
    /// causes SC sequence generation to return an error.
    #[serde(default)]
    pub store_conditional_scenarios: Vec<StoreConditionalScenario>,
    /// The configured target-memory region has the Zalrsc LR/SC eventuality property.
    #[serde(default)]
    pub eventuality_region: bool,
    /// No other hart or device writes the generated target's reservation set while its
    /// constrained success loop executes.
    #[serde(default)]
    pub reservation_set_has_no_external_writers: bool,
    /// Trap/interrupt handling cannot execute an LR between the forced-failure capsule's helper
    /// SC and generated SC. Ordinary handlers that do not issue LR satisfy this contract.
    #[serde(default)]
    pub trap_handlers_preserve_forced_failure: bool,
    /// Explicit maximum number of SC attempts in a constrained-success loop.
    ///
    /// `ConstrainedLoopEventuallySucceeds` still requires the architectural
    /// eventuality contract, but a test program also needs a numeric execution
    /// bound. Counter exhaustion reaches a typed protocol-timeout witness; it
    /// is never accepted as another legal SC outcome. Legacy serialized
    /// configurations deserialize this field as `None` and are rejected when
    /// they request the constrained-success scenario.
    #[serde(default)]
    pub constrained_loop_retry_budget: Option<u32>,
}

/// Platform-visible shape used by an LR reservation set.
///
/// This is an execution-environment property rather than an instruction
/// operand.  Keeping it beside the generated sequence configuration lets a
/// multi-hart planner distinguish a guaranteed same-address invalidation from
/// a profile-specific different-address invalidation.  `Unknown` is never a
/// wildcard: a strategy that needs a known reservation region must reject it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LrScReservationSetStrategy {
    /// Reservation-set extent is unknown; different-address invalidation
    /// scenarios are unavailable.
    #[default]
    Unknown,
    /// Only the bytes touched by the LR are assumed to belong to the
    /// reservation set. Same-address writers remain usable.
    ExactAccess,
    /// The platform guarantees a naturally aligned 64-byte reservation set.
    NaturallyAligned64Bytes,
    /// The platform guarantees a naturally aligned 128-byte reservation set.
    NaturallyAligned128Bytes,
}

impl LrScReservationSetStrategy {
    /// Return the configured reservation-region size.
    ///
    /// `None` represents [`Unknown`](Self::Unknown). `Some(0)` represents
    /// [`ExactAccess`](Self::ExactAccess), whose actual byte size comes from
    /// the selected LR width rather than a fixed platform region.
    pub const fn region_bytes(self) -> Option<u16> {
        match self {
            Self::Unknown => None,
            Self::ExactAccess => Some(0),
            Self::NaturallyAligned64Bytes => Some(64),
            Self::NaturallyAligned128Bytes => Some(128),
        }
    }
}

/// Deliberate relationship between a victim LR/SC pair and a write performed
/// by another hart between the LR and SC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrossHartLrScScenario {
    /// A peer plain store to the exact LR address invalidates the reservation.
    ExternalStoreForcesFailure,
    /// A peer AMO to the exact LR address invalidates the reservation.
    ExternalAmoForcesFailure,
    /// A peer successful SC to the exact LR address invalidates the reservation.
    ExternalStoreConditionalForcesFailure,
    /// A peer plain store uses a different address inside the declared
    /// reservation region and forces failure.
    ExternalStoreWithinReservationSetForcesFailure,
    /// A peer AMO uses a different address inside the declared reservation
    /// region and forces failure.
    ExternalAmoWithinReservationSetForcesFailure,
    /// A peer successful SC uses a different address inside the declared
    /// reservation region and forces failure.
    ExternalStoreConditionalWithinReservationSetForcesFailure,
    /// RV64 victim and writer use overlapping but different access widths.
    ExternalMixedWidthStoreForcesFailure,
    /// RV64 victim and AMO writer use overlapping but different access widths.
    ExternalMixedWidthAmoForcesFailure,
    /// A peer performs exactly one same-address store, publishes completion,
    /// and stops touching the reservation set before the victim begins a
    /// locally bounded LR/SC retry phase.
    ExternalStoreThenFiniteRetry,
    /// The peer only participates in the bounded handshake and never writes
    /// the reservation set.  The victim still uses a finite LR/SC retry phase.
    NoExternalWriterFiniteRetry,
}

impl CrossHartLrScScenario {
    /// Whether a synchronized peer write is guaranteed to invalidate the
    /// victim's reservation before its first SC attempt.  In these cases the
    /// post-protocol target bytes are exact even though the raw SC status is
    /// still a schedule record.
    pub const fn forces_victim_sc_failure(self) -> bool {
        matches!(
            self,
            Self::ExternalStoreForcesFailure
                | Self::ExternalAmoForcesFailure
                | Self::ExternalStoreConditionalForcesFailure
                | Self::ExternalStoreWithinReservationSetForcesFailure
                | Self::ExternalAmoWithinReservationSetForcesFailure
                | Self::ExternalStoreConditionalWithinReservationSetForcesFailure
                | Self::ExternalMixedWidthStoreForcesFailure
                | Self::ExternalMixedWidthAmoForcesFailure
        )
    }

    /// Same-address invalidation scenarios that do not require a declared
    /// 64-byte or 128-byte reservation-set shape.
    pub const ALL_SAME_ADDRESS: [Self; 3] = [
        Self::ExternalStoreForcesFailure,
        Self::ExternalAmoForcesFailure,
        Self::ExternalStoreConditionalForcesFailure,
    ];

    /// Different-address scenarios that require a profile-shaped reservation
    /// set via [`LrScReservationSetStrategy`].
    pub const ALL_PROFILE_SHAPED: [Self; 3] = [
        Self::ExternalStoreWithinReservationSetForcesFailure,
        Self::ExternalAmoWithinReservationSetForcesFailure,
        Self::ExternalStoreConditionalWithinReservationSetForcesFailure,
    ];

    /// Mixed-width and finite-progress scenarios.
    pub const ALL_PROGRESS_AND_WIDTH: [Self; 4] = [
        Self::ExternalMixedWidthStoreForcesFailure,
        Self::ExternalMixedWidthAmoForcesFailure,
        Self::ExternalStoreThenFiniteRetry,
        Self::NoExternalWriterFiniteRetry,
    ];

    /// Whether the peer target must be an atomic read-modify-write operation.
    pub const fn uses_amo_writer(self) -> bool {
        matches!(
            self,
            Self::ExternalAmoForcesFailure
                | Self::ExternalAmoWithinReservationSetForcesFailure
                | Self::ExternalMixedWidthAmoForcesFailure
        )
    }

    /// Whether the peer target must itself be a store-conditional instruction.
    pub const fn uses_store_conditional_writer(self) -> bool {
        matches!(
            self,
            Self::ExternalStoreConditionalForcesFailure
                | Self::ExternalStoreConditionalWithinReservationSetForcesFailure
        )
    }

    /// Whether peer and victim addresses differ while remaining in one
    /// declared reservation region.
    pub const fn writes_different_address_within_reservation_set(self) -> bool {
        matches!(
            self,
            Self::ExternalStoreWithinReservationSetForcesFailure
                | Self::ExternalAmoWithinReservationSetForcesFailure
                | Self::ExternalStoreConditionalWithinReservationSetForcesFailure
        )
    }

    /// Whether victim and writer deliberately use overlapping accesses of
    /// different widths.
    pub const fn uses_mixed_width_writer(self) -> bool {
        matches!(
            self,
            Self::ExternalMixedWidthStoreForcesFailure | Self::ExternalMixedWidthAmoForcesFailure
        )
    }

    /// Whether the scenario contains a peer write to the reservation set.
    pub const fn has_reservation_set_writer(self) -> bool {
        !matches!(self, Self::NoExternalWriterFiniteRetry)
    }

    /// Whether the victim enters a locally bounded retry phase after the
    /// peer-interaction phase.
    pub const fn uses_finite_victim_retry(self) -> bool {
        matches!(
            self,
            Self::ExternalStoreThenFiniteRetry | Self::NoExternalWriterFiniteRetry
        )
    }

    /// Whether the protocol guarantees that the peer stops modifying the
    /// reservation set before the victim's retry phase.
    pub const fn writer_stops_before_victim_retry(self) -> bool {
        self.uses_finite_victim_retry()
    }
}

/// Physical-address relationship selected for a pair of generated memory
/// sequences.  These names describe actual shared-memory topology; matching
/// `xN` register numbers in different harts is intentionally not called an
/// interaction because architectural register files are hart-local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartAddressTopology {
    /// Both targets use the same effective byte address.
    SameAddress,
    /// The two fixed-width footprints overlap, but begin at different byte
    /// addresses.  This is useful for mixed-width and byte-lane hazards.
    PartialOverlap,
    /// Targets use non-overlapping addresses in one configured cache block.
    SameCacheLine,
    /// Targets use addresses in different configured cache blocks.
    DifferentCacheLine,
}

impl MultihartAddressTopology {
    /// Complete built-in pairwise address-topology domain.
    pub const ALL: [Self; 4] = [
        Self::SameAddress,
        Self::PartialOverlap,
        Self::SameCacheLine,
        Self::DifferentCacheLine,
    ];

    /// Whether the two fixed byte footprints share at least one byte.
    pub const fn shares_bytes(self) -> bool {
        matches!(self, Self::SameAddress | Self::PartialOverlap)
    }
}

/// Typed relationship requested between the two target instruction families
/// of a coupled memory pair.  These scenarios control sampling only; they do
/// not claim an ordering or a particular observed result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartMemoryInteractionScenario {
    /// Pair two ordinary loads; no writer or value-publication claim is made.
    PlainLoadLoad,
    /// Pair two ordinary stores to create writer contention.
    PlainStoreStore,
    /// Pair one ordinary load with one ordinary store.
    PlainLoadStore,
    /// Pair two AMO/CAS targets.
    AtomicAtomic,
    /// Pair an AMO/CAS target with an ordinary load.
    AtomicWithPlainLoad,
    /// Pair an AMO/CAS target with an ordinary store.
    AtomicWithPlainStore,
    /// A compare-and-swap target paired with a plain load.  This is kept
    /// separate from `AtomicWithPlainLoad` so a caller can request a CAS
    /// observation without silently broadening the domain to every AMO.
    CasWithPlainLoad,
    /// A compare-and-swap target paired with a plain store.  CAS-specific
    /// contention is useful for exercising compare/replace failure paths and
    /// must not be represented only as the broader AMO class.
    CasWithPlainStore,
    /// Pair an acquire-capable observer with a release-capable publisher while
    /// preserving both exact typed targets.
    AcquireRelease,
    /// Pair a prefetch target with an ordinary store to the configured
    /// address topology; no cache-effect oracle is implied.
    PrefetchWithStore,
    /// Accept any realizable fixed-footprint memory pair. This is an explicit
    /// broad domain member, not an automatic fallback.
    AnyMemory,
}

impl MultihartMemoryInteractionScenario {
    /// Complete built-in pairwise memory-interaction domain.
    pub const ALL: [Self; 11] = [
        Self::PlainLoadLoad,
        Self::PlainStoreStore,
        Self::PlainLoadStore,
        Self::AtomicAtomic,
        Self::AtomicWithPlainLoad,
        Self::AtomicWithPlainStore,
        Self::CasWithPlainLoad,
        Self::CasWithPlainStore,
        Self::AcquireRelease,
        Self::PrefetchWithStore,
        Self::AnyMemory,
    ];
}

/// Address relationship shared by every member of an N-hart contention group.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum MultihartHotspotTopology {
    /// Every member accesses the same effective address.
    #[default]
    SameAddress,
    /// Members use different starting addresses whose fixed footprints still
    /// overlap.  A realization is rejected when the configured widths and
    /// alignment cannot produce a real overlap; the generator never changes
    /// a width or silently falls back to `SameAddress`.
    PartialOverlap,
    /// Every member has a distinct, non-overlapping footprint in the same
    /// configured cache block.  This deliberately targets N-way false sharing.
    SameCacheLine,
    /// Members are placed in different configured cache blocks.  This is an
    /// explicit disjoint control for N-way groups, not an implicit fallback
    /// when a same-line group is unavailable.
    DifferentCacheLine,
}

impl MultihartHotspotTopology {
    /// Complete built-in N-hart hotspot address-topology domain.
    pub const ALL: [Self; 4] = [
        Self::SameAddress,
        Self::PartialOverlap,
        Self::SameCacheLine,
        Self::DifferentCacheLine,
    ];
}

/// N-hart relationships for a shared contention group.  Every participating
/// hart contributes one distinct original typed target; no target slot is
/// duplicated to manufacture a larger group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartHotspotScenario {
    /// Every member is a plain scalar store.
    ManyPlainWriters,
    /// Every member is a plain scalar store, all members start at the same
    /// effective address, and the group contains at least two distinct access
    /// widths.  This creates an N-hart overlapping byte-lane hotspot without
    /// weakening natural-alignment constraints or inventing a result oracle.
    MixedWidthPlainWriters,
    /// Every member is an AMO RMW or compare-and-swap target.
    ManyAtomicWriters,
    /// Every member is a compare-and-swap target.  This is intentionally
    /// narrower than `ManyAtomicWriters`: CAS has a compare/failure path that
    /// can be missed when the planner treats all AMOs as interchangeable.
    ManyCasWriters,
    /// Every member is an AMO/CAS writer and the group must contain at least
    /// one ordinary AMO RMW and one compare-and-swap target.  This keeps the
    /// two atomic result paths in the same N-way contention domain.
    MixedAtomicAndCasWriters,
    /// Every member is an ordinary AMO RMW (not CAS), and the realized group
    /// must contain at least two distinct typed AMO opcodes.  This keeps an
    /// N-way group from accidentally becoming a repeated single-op test while
    /// preserving each opcode and its ordering bits.
    AmoOperationMix,
    /// Every member is a CAS target, and the realized group must contain at
    /// least two distinct typed CAS opcodes.  Compare results are record-only;
    /// bounded epochs never depend on one CAS winning.
    CasOutcomePressure,
    /// Members are writers and include at least one plain store and one
    /// AMO/compare-and-swap target.
    MixedAtomicAndPlainWriters,
    /// Same as `MixedAtomicAndPlainWriters`, but all members start at one
    /// effective address and the group must contain at least two distinct
    /// fixed access widths.  This targets mixed-size atomic/plain byte-lane
    /// interference while retaining every original typed opcode.
    MixedWidthAtomicAndPlainWriters,
    /// Exactly one store/release-store publisher and every other member is a
    /// plain/acquire load observer.
    OnePublisherManyReaders,
    /// Every member is a plain/acquire load observer.  Unlike
    /// `OnePublisherManyReaders`, this deliberately removes the writer so a
    /// run can isolate read-side queueing, shared-line ownership and
    /// load-to-load forwarding pressure without making any value publication
    /// assumption.
    ManyPlainReaders,
    /// Every member is a plain/acquire load observer and the realized group
    /// must contain at least two fixed access widths.  This isolates mixed
    /// byte-lane read pressure from publisher/reader scenarios.
    MixedWidthPlainReaders,
    /// One publisher, one AMO/CAS RMW, and one or more readers on one shared
    /// object.  This models a finite release-sequence-shaped handoff while
    /// leaving the observed value as record-only.
    ReleaseSequence,
    /// One publisher, at least two AMO/CAS RMW members, and at least one
    /// reader.  This is a finite N-way relay-shaped pressure group; it does
    /// not claim a particular release-sequence observation.
    ReleaseSequenceRelay,
    /// Explicit catch-all for any fixed-footprint memory target.
    AnyMemory,
}

/// Cross-hart protocol in which an original non-temporal locality hint remains
/// immediately adjacent to the original explicit memory target it modifies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartNonTemporalHintScenario {
    /// One hart executes `original NTL; original plain load` while another
    /// hart executes an original plain store to the same effective address.
    HintedLoadWithPlainStore,
    /// One hart executes `original NTL; original plain store` while another
    /// hart executes an original plain load from the same effective address.
    HintedStoreWithPlainLoad,
}

impl CrossHartNonTemporalHintScenario {
    /// Complete non-temporal-hint protocol domain.
    pub const ALL: [Self; 2] = [
        Self::HintedLoadWithPlainStore,
        Self::HintedStoreWithPlainLoad,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded cross-hart non-temporal-hint pairs.
///
/// Presence enables the family; [`pair_count`](Self::pair_count) must be
/// nonzero and [`scenarios`](Self::scenarios) must be nonempty and unique.
pub struct CrossHartNonTemporalHintConfig {
    /// Exact number of independent two-hart protocol pairs to construct.
    pub pair_count: usize,
    /// Allowed hint/memory relationships. Every value is a hard domain member;
    /// duplicates are rejected instead of weighting that scenario twice.
    pub scenarios: Vec<CrossHartNonTemporalHintScenario>,
}

impl CrossHartNonTemporalHintConfig {
    /// Validate pair count and the unique nonempty scenario domain.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartNonTemporalHintConfig",
                "pair_count must be nonzero when cross_hart_non_temporal_hint_config is present",
            ));
        }
        validate_unique_nonempty_domain(
            "CrossHartNonTemporalHintConfig",
            "scenarios",
            &self.scenarios,
        )
    }
}

/// Cross-hart instruction-fetch protocol centered on two original typed
/// `FENCE.I` targets.  The writer patches one naturally aligned instruction
/// word, executes its target, and publishes a handoff.  The executor performs
/// a finite poll, executes its own target, then fetches the safe code slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartInstructionFetchScenario {
    /// A writer patches shared executable text and an executor performs its
    /// original `FENCE.I` before fetching the finite safe code slot.
    PortableRemoteFenceI,
}

impl CrossHartInstructionFetchScenario {
    /// Complete instruction-fetch protocol domain.
    pub const ALL: [Self; 1] = [Self::PortableRemoteFenceI];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded cross-hart writable-code plus `FENCE.I` protocols.
pub struct CrossHartInstructionFetchConfig {
    /// Exact number of independent two-hart protocol pairs to construct.
    pub pair_count: usize,
    /// Allowed instruction-fetch scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartInstructionFetchScenario>,
    /// Explicit harness/platform contract.  The generated code slot is in the
    /// inline program text, must be writable and executable, and must name the
    /// same physical bytes for every participating hart.  A false value is a
    /// structured configuration error rather than permission to fall back to
    /// a no-op FENCE.I sequence.
    pub writable_executable_shared_text: bool,
}

impl CrossHartInstructionFetchConfig {
    /// Validate the scenario domain and require an explicit writable,
    /// executable, physically shared text contract.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartInstructionFetchConfig",
                "pair_count must be nonzero when cross_hart_instruction_fetch_config is present",
            ));
        }
        validate_unique_nonempty_domain(
            "CrossHartInstructionFetchConfig",
            "scenarios",
            &self.scenarios,
        )?;
        if !self.writable_executable_shared_text {
            return Err(RandomGenerationError::new(
                "CrossHartInstructionFetchConfig",
                "writable_executable_shared_text must be explicitly true; the generator will not assume a writable/executable shared code region",
            ));
        }
        Ok(())
    }
}

/// Cross-hart protocol in which one hart replaces the selected XLEN-wide JVT
/// entry used by an original typed `cm.jt`/`cm.jalt` on another hart.  Both
/// the initial and replacement entries name closed local trampolines, so
/// either architecturally permitted observation reaches the same exact
/// continuation and cannot turn the random stream into an unbounded jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartTableJumpScenario {
    /// A peer replaces the selected JVT entry while both old and new entries
    /// lead to finite local continuations.
    PeerRewritesSelectedEntry,
}

impl CrossHartTableJumpScenario {
    /// Complete cross-hart table-jump protocol domain.
    pub const ALL: [Self; 1] = [Self::PeerRewritesSelectedEntry];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded cross-hart JVT-entry rewrite protocols.
pub struct CrossHartTableJumpConfig {
    /// Exact number of independent two-hart protocol pairs to construct.
    pub pair_count: usize,
    /// Allowed table-jump scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartTableJumpScenario>,
    /// Explicit harness/platform contract for the inline, 64-byte-aligned JVT
    /// object.  It is shared by all harts, writable by the peer's original
    /// typed store, and readable through the executor's instruction-fetch
    /// path.  The generator never assumes these text-mapping properties.
    pub writable_shared_text: bool,
}

impl CrossHartTableJumpConfig {
    /// Validate the scenario domain and the writable shared JVT contract.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartTableJumpConfig",
                "pair_count must be nonzero when cross_hart_table_jump_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartTableJumpConfig", "scenarios", &self.scenarios)?;
        if !self.writable_shared_text {
            return Err(RandomGenerationError::new(
                "CrossHartTableJumpConfig",
                "writable_shared_text must be explicitly true; the generator will not assume that an inline JVT object is shared and writable",
            ));
        }
        Ok(())
    }
}

/// Multi-hart shadow-stack state scenarios.  These intentionally model `ssp`
/// and the backing shadow-stack object as hart-private state; they do not
/// manufacture a shared-memory race where the architecture defines none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartShadowStackScenario {
    /// Each participating hart executes one original typed SSPUSH/SSPOPCHK
    /// against a distinct one-entry shadow stack and restores its own `ssp`.
    PrivatePushPopIsolation,
    /// Each hart executes an original typed SSRDP after installing a distinct
    /// nonzero private `ssp` value.
    PrivateSspReadIsolation,
    /// Each hart executes an original typed SSAMOSWAP.W/D against a distinct,
    /// naturally aligned private shadow-stack location.
    PrivateAtomicSwapIsolation,
}

impl CrossHartShadowStackScenario {
    /// Complete hart-private shadow-stack scenario domain.
    pub const ALL: [Self; 3] = [
        Self::PrivatePushPopIsolation,
        Self::PrivateSspReadIsolation,
        Self::PrivateAtomicSwapIsolation,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables hart-private shadow-stack isolation capsules.
///
/// Although this is a cross-hart family, the architectural `ssp` state and
/// backing objects remain private. The booleans are explicit harness facts;
/// setting this config does not cause the generator to assume privilege,
/// paging, or writable shadow-stack memory.
pub struct CrossHartShadowStackConfig {
    /// Exact number of two-hart isolation pairs to construct.
    pub pair_count: usize,
    /// Allowed shadow-stack isolation scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartShadowStackScenario>,
    /// The harness starts in M-mode and permits temporary direct-mode trap,
    /// `mstatus`, `menvcfg`, `mepc`, and `ssp` CSR programming.  Every value is
    /// restored before the random stream continues.
    pub machine_mode_csr_access: bool,
    /// The platform permits a finite MRET-to-S-mode capsule and an S-mode ECALL
    /// back to the capsule's private M-mode trap continuation.
    pub supervisor_mode_execution: bool,
    /// `menvcfg.SSE` is writable and effective for S-mode on the selected
    /// execution target.
    pub supervisor_sse_writable: bool,
    /// The inline, naturally aligned per-hart objects are writable through
    /// shadow-stack accesses and are never aliased by another generated hart.
    pub writable_private_shadow_stack: bool,
    /// The platform supports the generated Sv32/Sv39 page-table capsule used
    /// to give the private backing page the architectural shadow-stack PTE
    /// encoding (`R=0,W=1,X=0`).
    pub paged_supervisor_shadow_stack_access: bool,
    /// The program image and all generated page-table pages can be addressed
    /// through one identity-mapped root leaf while the capsule is active.
    pub identity_mapped_program_region: bool,
    /// Exact virtual-address displacement used to alias the private physical
    /// backing page through a distinct root-table entry.  RV32 requires 4 MiB
    /// and RV64 requires 1 GiB; the generator rejects every other value rather
    /// than changing it or falling back to a fault-only target.
    pub virtual_alias_offset_bytes: u64,
}

impl CrossHartShadowStackConfig {
    /// Validate the scenario domain, privilege/paging opt-ins, writable private
    /// storage, and the page-aligned nonzero virtual-alias displacement.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartShadowStackConfig",
                "pair_count must be nonzero when cross_hart_shadow_stack_config is present",
            ));
        }
        validate_unique_nonempty_domain(
            "CrossHartShadowStackConfig",
            "scenarios",
            &self.scenarios,
        )?;
        if !self.writable_private_shadow_stack {
            return Err(RandomGenerationError::new(
                "CrossHartShadowStackConfig",
                "writable_private_shadow_stack must be explicitly true; the generator will not infer a writable shadow-stack memory contract",
            ));
        }
        for (field, enabled) in [
            ("machine_mode_csr_access", self.machine_mode_csr_access),
            ("supervisor_mode_execution", self.supervisor_mode_execution),
            ("supervisor_sse_writable", self.supervisor_sse_writable),
            (
                "paged_supervisor_shadow_stack_access",
                self.paged_supervisor_shadow_stack_access,
            ),
            (
                "identity_mapped_program_region",
                self.identity_mapped_program_region,
            ),
        ] {
            if !enabled {
                return Err(RandomGenerationError::new(
                    "CrossHartShadowStackConfig",
                    format!(
                        "{field} must be explicitly true; the generator will not infer a shadow-stack privilege or memory contract"
                    ),
                ));
            }
        }
        if self.virtual_alias_offset_bytes == 0 || self.virtual_alias_offset_bytes % 4096 != 0 {
            return Err(RandomGenerationError::new(
                "CrossHartShadowStackConfig",
                "virtual_alias_offset_bytes must be a nonzero 4096-byte multiple",
            ));
        }
        Ok(())
    }
}

/// Stateful cross-hart protocol centered on an original typed memory fence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartFenceScenario {
    /// Publisher executes `store data; original fence; store flag`; a second
    /// hart performs a finite flag poll and then its original typed load.
    StoreFenceStoreObserved,
    /// Publisher executes `load data; original fence; load data`, then uses a
    /// separate finite publication store so the observer cannot wait forever.
    LoadFenceLoadObserved,
    /// Publisher executes `store data; original fence; load data`, followed by
    /// the explicit publication store used by the bounded handshake.
    StoreFenceLoadObserved,
    /// Publisher executes `load data; original fence; store data`, followed by
    /// the explicit publication store used by the bounded handshake.
    LoadFenceStoreObserved,
}

impl CrossHartFenceScenario {
    /// Complete cross-hart memory-fence protocol domain.
    pub const ALL: [Self; 4] = [
        Self::StoreFenceStoreObserved,
        Self::LoadFenceLoadObserved,
        Self::StoreFenceLoadObserved,
        Self::LoadFenceStoreObserved,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded publisher/observer protocols around original typed fences.
pub struct CrossHartFenceConfig {
    /// Exact number of independent two-hart fence pairs to construct.
    pub pair_count: usize,
    /// Allowed load/store ordering shapes; must be nonempty and unique.
    pub scenarios: Vec<CrossHartFenceScenario>,
}

impl CrossHartFenceConfig {
    /// Validate the pair count and unique nonempty scenario domain.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartFenceConfig",
                "pair_count must be nonzero when cross_hart_fence_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartFenceConfig", "scenarios", &self.scenarios)
    }
}

/// One architectural translation-fence/invalidation opcode family.  Keeping
/// this typed prevents a planner from replacing an unavailable H/Svinval
/// target with the easier `sfence.vma` instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartTranslationFenceTarget {
    /// Supervisor address-translation fence.
    SfenceVma,
    /// Hypervisor guest-physical translation fence.
    HfenceGvma,
    /// Hypervisor virtual-address translation fence.
    HfenceVvma,
    /// Supervisor invalidation instruction.
    SinvalVma,
    /// Hypervisor guest-physical invalidation instruction.
    HinvalGvma,
    /// Hypervisor virtual-address invalidation instruction.
    HinvalVvma,
    /// First operand-free Svinval split-invalidation instruction.
    SfenceWInval,
    /// Second operand-free Svinval split-invalidation instruction.
    SfenceInvalIr,
}

impl CrossHartTranslationFenceTarget {
    /// Complete inactive-PTE translation target domain.
    pub const ALL: [Self; 8] = [
        Self::SfenceVma,
        Self::HfenceGvma,
        Self::HfenceVvma,
        Self::SinvalVma,
        Self::HinvalGvma,
        Self::HinvalVvma,
        Self::SfenceWInval,
        Self::SfenceInvalIr,
    ];

    /// Whether this opcode has address/identifier source operands and therefore
    /// consumes [`CrossHartTranslationFenceConfig::scopes`].
    pub const fn has_scope_operands(self) -> bool {
        !matches!(self, Self::SfenceWInval | Self::SfenceInvalIr)
    }

    /// Whether execution requires the Hypervisor extension and an H context.
    pub const fn requires_hypervisor(self) -> bool {
        matches!(
            self,
            Self::HfenceGvma | Self::HfenceVvma | Self::HinvalGvma | Self::HinvalVvma
        )
    }

    /// Whether execution requires the Svinval instruction family.
    pub const fn requires_svinval(self) -> bool {
        matches!(
            self,
            Self::SinvalVma
                | Self::HinvalGvma
                | Self::HinvalVvma
                | Self::SfenceWInval
                | Self::SfenceInvalIr
        )
    }

    /// Whether the address operand is encoded as a guest-physical address
    /// divided by four.  The HFENCE.GVMA/HINVAL.GVMA instructions use GPA>>2
    /// in `rs1`; their VVMA and host VMA counterparts use the virtual address
    /// directly.  Keeping this distinction on the typed target prevents a
    /// generic ``address`` scope from silently emitting the wrong unit.
    pub const fn address_operand_is_gpa_shifted(self) -> bool {
        matches!(self, Self::HfenceGvma | Self::HinvalGvma)
    }
}

/// Which translation-cache scope is encoded by the two source-register
/// operands.  `AddressAndIdentifier` uses distinct nonzero registers; the
/// register numbers and exact values remain in the generated plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartTranslationFenceScope {
    /// Use zero address and zero identifier operands to select global scope.
    Global,
    /// Use a nonzero address and zero identifier.
    Address,
    /// Use zero address and a nonzero ASID/VMID identifier.
    Identifier,
    /// Use distinct nonzero address and identifier operands.
    AddressAndIdentifier,
}

impl CrossHartTranslationFenceScope {
    /// Complete operand-scope domain.
    pub const ALL: [Self; 4] = [
        Self::Global,
        Self::Address,
        Self::Identifier,
        Self::AddressAndIdentifier,
    ];

    /// Whether the scope requires a nonzero identifier source operand.
    pub const fn uses_identifier_operand(self) -> bool {
        matches!(self, Self::Identifier | Self::AddressAndIdentifier)
    }
}

/// Temporal relationship between a peer's typed XLEN-wide PTE-shaped store
/// and the local translation target.  Both paths have finite fallthroughs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartTranslationFenceScenario {
    /// Complete the peer's PTE-shaped store before the local invalidation.
    RemotePteWriteBeforeInvalidation,
    /// Allow the bounded peer PTE-shaped store to overlap the local
    /// invalidation window.
    ConcurrentRemotePteWrite,
}

impl CrossHartTranslationFenceScenario {
    /// Complete inactive-PTE timing domain.
    pub const ALL: [Self; 2] = [
        Self::RemotePteWriteBeforeInvalidation,
        Self::ConcurrentRemotePteWrite,
    ];
}

/// The first implementation deliberately does not install the synthetic PTE
/// into SATP/VSATP/HGATP.  It executes all original typed targets and stresses
/// the peer-store ordering/continuation path without claiming a remote TLB
/// shootdown or translation-result oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossHartTranslationExecutionContext {
    /// Execute in M-mode against typed but inactive PTE metadata. This tests
    /// ordering and finite continuation, not translation-result visibility.
    MachineModeInactivePteMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Configures bounded peer-PTE-store plus translation-invalidation pairs.
///
/// This family does not install the synthetic PTE. Use
/// [`CrossHartActiveSatpConfig`] when the test must activate page tables and
/// observe accesses before and after the remap.
pub struct CrossHartTranslationFenceConfig {
    /// Exact number of independent two-hart pairs.
    ///
    /// It must be an exact multiple of every configured target/scenario domain
    /// so coverage is not silently uneven.
    pub pair_count: usize,
    /// Peer-store timing relationships; must be nonempty and unique.
    pub scenarios: Vec<CrossHartTranslationFenceScenario>,
    /// Exact translation opcodes the pairs must preserve.
    pub targets: Vec<CrossHartTranslationFenceTarget>,
    /// Operand scopes for targets that encode address/identifier operands.
    /// Must be empty when every target is operand-free.
    pub scopes: Vec<CrossHartTranslationFenceScope>,
    /// Execution context that states whether the PTE metadata is active.
    pub execution_context: CrossHartTranslationExecutionContext,
}

impl CrossHartTranslationFenceConfig {
    /// Validate nonempty unique domains and exact denominator coverage.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartTranslationFenceConfig",
                "pair_count must be nonzero when cross_hart_translation_fence_config is present",
            ));
        }
        validate_unique_nonempty_domain(
            "CrossHartTranslationFenceConfig",
            "scenarios",
            &self.scenarios,
        )?;
        validate_unique_nonempty_domain(
            "CrossHartTranslationFenceConfig",
            "targets",
            &self.targets,
        )?;
        let scoped_targets_per_cycle = self
            .targets
            .iter()
            .filter(|target| target.has_scope_operands())
            .count();
        if scoped_targets_per_cycle == 0 {
            if !self.scopes.is_empty() {
                return Err(RandomGenerationError::new(
                    "CrossHartTranslationFenceConfig",
                    "scopes must be empty when every configured target is operand-free",
                ));
            }
        } else {
            validate_unique_nonempty_domain(
                "CrossHartTranslationFenceConfig",
                "scopes",
                &self.scopes,
            )?;
        }
        for (field, denominator) in [
            ("scenarios", self.scenarios.len()),
            ("targets", self.targets.len()),
        ] {
            if self.pair_count % denominator != 0 {
                return Err(RandomGenerationError::new(
                    "CrossHartTranslationFenceConfig",
                    format!(
                        "pair_count {} must be an exact multiple of {field} count {denominator}; the generator will not omit or unevenly weight a configured domain",
                        self.pair_count
                    ),
                ));
            }
        }
        let scoped_target_count = self.pair_count / self.targets.len() * scoped_targets_per_cycle;
        if scoped_target_count != 0 && scoped_target_count % self.scopes.len() != 0 {
            return Err(RandomGenerationError::new(
                "CrossHartTranslationFenceConfig",
                format!(
                    "the configured pair/target domain yields {scoped_target_count} operand-bearing targets, which must be an exact multiple of scope count {}; no scope may be silently omitted",
                    self.scopes.len()
                ),
            ));
        }
        Ok(())
    }
}

/// Translation targets that can invalidate an active SATP context without
/// requiring a VS-stage or G-stage platform.  Hypervisor targets remain a
/// separate future family so an unavailable H context is never replaced by
/// the easier supervisor target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartActiveSatpTarget {
    /// Active host-stage `SFENCE.VMA` target.
    SfenceVma,
    /// Active host-stage `SINVAL.VMA` target.
    SinvalVma,
    /// Active operand-free `SFENCE.W.INVAL` target.
    SfenceWInval,
    /// Active operand-free `SFENCE.INVAL.IR` target.
    SfenceInvalIr,
    /// Active VS-stage `HFENCE.VVMA` target.
    HfenceVvma,
    /// Active VS-stage `HINVAL.VVMA` target.
    HinvalVvma,
    /// Active G-stage `HFENCE.GVMA` target.
    HfenceGvma,
    /// Active G-stage `HINVAL.GVMA` target.
    HinvalGvma,
    /// Update a VS-stage leaf while both VSATP and HGATP are active, then use
    /// `HFENCE.VVMA`.
    TwoStageHfenceVvma,
    /// Update a VS-stage leaf while both stages are active, then use
    /// `HINVAL.VVMA`.
    TwoStageHinvalVvma,
    /// Update a G-stage leaf while both stages are active, then use
    /// `HFENCE.GVMA`.
    TwoStageHfenceGvma,
    /// Update a G-stage leaf while both stages are active, then use
    /// `HINVAL.GVMA`.
    TwoStageHinvalGvma,
}

impl CrossHartActiveSatpTarget {
    /// Active host-SATP targets.  Kept as the compatibility/default domain so
    /// adding H targets never changes an existing configured denominator.
    pub const ALL: [Self; 4] = [
        Self::SfenceVma,
        Self::SinvalVma,
        Self::SfenceWInval,
        Self::SfenceInvalIr,
    ];

    /// Active VS-stage targets.  Callers must request this domain explicitly;
    /// the generator never substitutes a host-stage invalidation.
    pub const VS_STAGE_ALL: [Self; 2] = [Self::HfenceVvma, Self::HinvalVvma];

    /// Active G-stage targets using an Sv32x4/Sv39x4 HGATP context.
    pub const G_STAGE_ALL: [Self; 2] = [Self::HfenceGvma, Self::HinvalGvma];

    /// Two-stage targets that update the VS-stage leaf while both VSATP and
    /// HGATP are active.  Separate enum values keep this execution contract
    /// explicit without changing existing single-stage denominators.
    pub const TWO_STAGE_VS_ALL: [Self; 2] = [Self::TwoStageHfenceVvma, Self::TwoStageHinvalVvma];

    /// Two-stage targets that update the G-stage leaf while both VSATP and
    /// HGATP are active.
    pub const TWO_STAGE_G_ALL: [Self; 2] = [Self::TwoStageHfenceGvma, Self::TwoStageHinvalGvma];

    /// Whether the target encodes address/identifier source operands.
    pub const fn has_scope_operands(self) -> bool {
        matches!(
            self,
            Self::SfenceVma
                | Self::SinvalVma
                | Self::HfenceVvma
                | Self::HinvalVvma
                | Self::HfenceGvma
                | Self::HinvalGvma
                | Self::TwoStageHfenceVvma
                | Self::TwoStageHinvalVvma
                | Self::TwoStageHfenceGvma
                | Self::TwoStageHinvalGvma
        )
    }

    /// Whether the target requires the Svinval instruction family.
    pub const fn requires_svinval(self) -> bool {
        matches!(
            self,
            Self::SinvalVma
                | Self::SfenceWInval
                | Self::SfenceInvalIr
                | Self::HinvalVvma
                | Self::HinvalGvma
                | Self::TwoStageHinvalVvma
                | Self::TwoStageHinvalGvma
        )
    }

    /// Whether the target requires Hypervisor translation state.
    pub const fn requires_hypervisor(self) -> bool {
        matches!(
            self,
            Self::HfenceVvma
                | Self::HinvalVvma
                | Self::HfenceGvma
                | Self::HinvalGvma
                | Self::TwoStageHfenceVvma
                | Self::TwoStageHinvalVvma
                | Self::TwoStageHfenceGvma
                | Self::TwoStageHinvalGvma
        )
    }

    /// Return the page-table stage activated by this target.
    pub const fn translation_stage(self) -> CrossHartActiveTranslationStage {
        match self {
            Self::HfenceVvma | Self::HinvalVvma => CrossHartActiveTranslationStage::VsStage,
            Self::HfenceGvma | Self::HinvalGvma => CrossHartActiveTranslationStage::GStage,
            Self::TwoStageHfenceVvma | Self::TwoStageHinvalVvma => {
                CrossHartActiveTranslationStage::TwoStageVsStage
            }
            Self::TwoStageHfenceGvma | Self::TwoStageHinvalGvma => {
                CrossHartActiveTranslationStage::TwoStageGStage
            }
            Self::SfenceVma | Self::SinvalVma | Self::SfenceWInval | Self::SfenceInvalIr => {
                CrossHartActiveTranslationStage::HostSatp
            }
        }
    }

    /// Return the underlying architectural invalidation opcode, discarding the
    /// active/two-stage execution-context distinction.
    pub const fn as_translation_fence_target(self) -> CrossHartTranslationFenceTarget {
        match self {
            Self::SfenceVma => CrossHartTranslationFenceTarget::SfenceVma,
            Self::SinvalVma => CrossHartTranslationFenceTarget::SinvalVma,
            Self::SfenceWInval => CrossHartTranslationFenceTarget::SfenceWInval,
            Self::SfenceInvalIr => CrossHartTranslationFenceTarget::SfenceInvalIr,
            Self::HfenceVvma => CrossHartTranslationFenceTarget::HfenceVvma,
            Self::HinvalVvma => CrossHartTranslationFenceTarget::HinvalVvma,
            Self::HfenceGvma => CrossHartTranslationFenceTarget::HfenceGvma,
            Self::HinvalGvma => CrossHartTranslationFenceTarget::HinvalGvma,
            Self::TwoStageHfenceVvma => CrossHartTranslationFenceTarget::HfenceVvma,
            Self::TwoStageHinvalVvma => CrossHartTranslationFenceTarget::HinvalVvma,
            Self::TwoStageHfenceGvma => CrossHartTranslationFenceTarget::HfenceGvma,
            Self::TwoStageHinvalGvma => CrossHartTranslationFenceTarget::HinvalGvma,
        }
    }

    /// Whether VSATP and HGATP are both active for this target.
    pub const fn uses_two_stage_translation(self) -> bool {
        matches!(
            self,
            Self::TwoStageHfenceVvma
                | Self::TwoStageHinvalVvma
                | Self::TwoStageHfenceGvma
                | Self::TwoStageHinvalGvma
        )
    }
}

/// Translation context activated by a cross-hart page-table update capsule.
/// Each stage retains its own target domain and serialized page-table contract.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum CrossHartActiveTranslationStage {
    /// Host supervisor translation selected through SATP.
    #[default]
    HostSatp,
    /// Guest VS-stage translation selected through VSATP.
    VsStage,
    /// Guest-physical G-stage translation selected through HGATP.
    GStage,
    /// Two-stage translation with the updated leaf in VS-stage page tables.
    TwoStageVsStage,
    /// Two-stage translation with the updated leaf in G-stage page tables.
    TwoStageGStage,
}

impl CrossHartActiveTranslationStage {
    /// Whether the updated leaf belongs to VS-stage page tables.
    pub const fn is_vs_stage_target(self) -> bool {
        matches!(self, Self::VsStage | Self::TwoStageVsStage)
    }

    /// Whether the updated leaf belongs to G-stage page tables.
    pub const fn is_g_stage_target(self) -> bool {
        matches!(self, Self::GStage | Self::TwoStageGStage)
    }

    /// Whether the capsule enters virtualized execution instead of host S-mode.
    pub const fn uses_virtualized_execution(self) -> bool {
        !matches!(self, Self::HostSatp)
    }

    /// Whether translation passes through both VS and G stages.
    pub const fn uses_two_stage_translation(self) -> bool {
        matches!(self, Self::TwoStageVsStage | Self::TwoStageGStage)
    }

    /// Whether the stage consumes an ASID domain.
    pub const fn uses_asid(self) -> bool {
        !matches!(self, Self::GStage)
    }

    /// Whether the stage consumes a VMID domain.
    pub const fn uses_vmid(self) -> bool {
        matches!(
            self,
            Self::GStage | Self::TwoStageVsStage | Self::TwoStageGStage
        )
    }
}

/// Ordered active-translation update domains.  The initial family changes a
/// valid leaf PTE to a different valid leaf PTE; invalid/permission/A/D
/// transitions require their own explicit exception and platform contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartActiveSatpScenario {
    /// Replace one valid readable leaf with another valid readable leaf that
    /// maps a different physical page.
    ValidToValidRemap,
    /// Replace a valid readable leaf with an invalid entry; the post-update
    /// observation is expected to page fault and resume.
    ValidToInvalid,
    /// Replace an invalid entry with a valid readable leaf; the pre-update
    /// observation is expected to page fault and resume.
    InvalidToValid,
    /// Remove read permission while retaining execute permission; the second
    /// data load is expected to fault.
    ReadableExecutableToExecuteOnly,
    /// Add read permission to an execute-only mapping; the first data load is
    /// expected to fault.
    ExecuteOnlyToReadableExecutable,
    /// Recycle one ASID/VMID while changing the corresponding SATP/VSATP/
    /// HGATP root.  The first load uses root A, a peer materializes root B's
    /// leaf, and the observing hart installs root B with the same identifier
    /// before executing its original identifier-scoped invalidation target.
    IdentifierReuseRootReassociation,
}

/// Whether the active leaf mapping carries PTE.G.  This is a separate axis
/// from the invalidation instruction's operand scope: an identifier-specific
/// fence deliberately excludes an already-cached global mapping.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum CrossHartActivePteGlobality {
    /// Clear PTE.G so identifier-scoped invalidation applies normally.
    #[default]
    NonGlobal,
    /// Set PTE.G; identifier-specific invalidation deliberately does not order
    /// an already cached global mapping.
    Global,
}

impl CrossHartActivePteGlobality {
    /// Complete PTE globality domain.
    pub const ALL: [Self; 2] = [Self::NonGlobal, Self::Global];

    /// Return the PTE flag bits contributed by this setting.
    pub const fn pte_flag_bits(self) -> u16 {
        match self {
            Self::NonGlobal => 0,
            Self::Global => 1 << 5,
        }
    }

    /// Whether PTE.G is set.
    pub const fn is_global(self) -> bool {
        matches!(self, Self::Global)
    }
}

fn default_cross_hart_active_pte_globalities() -> Vec<CrossHartActivePteGlobality> {
    vec![CrossHartActivePteGlobality::NonGlobal]
}

fn default_cross_hart_active_asid_values() -> Vec<u16> {
    vec![1]
}

fn default_cross_hart_active_vmid_values() -> Vec<u16> {
    vec![1]
}

/// Explicit platform contract for delivering a machine software interrupt to
/// the hart that owns an active translation context.  The generator never
/// guesses a CLINT/ACLINT layout: callers must provide the writable MMIO base
/// and per-hart stride, and must guarantee that MSIE starts disabled so the
/// bounded capsule can restore that bit without another saved CSR register.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CrossHartRemoteShootdownIpiConfig {
    /// Physical base address of hart 0's machine-software-interrupt MMIO word.
    pub machine_software_interrupt_mmio_base_address: u64,
    /// Byte distance between consecutive harts' interrupt words; must be a
    /// nonzero multiple of four.
    pub machine_software_interrupt_hart_stride_bytes: u32,
    /// Value written to assert the interrupt. The supported portable contract
    /// requires exactly `1`.
    pub machine_software_interrupt_value: u32,
    /// Explicitly confirms that the generated harts may write this MMIO region.
    pub writable_machine_software_interrupt_mmio: bool,
    /// Confirms that MSIE begins clear so the capsule can restore it exactly
    /// without reserving another saved-state register.
    pub machine_software_interrupt_initially_disabled: bool,
}

impl CrossHartRemoteShootdownIpiConfig {
    /// Validate the concrete MMIO layout and interrupt-state contract.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.machine_software_interrupt_hart_stride_bytes < 4
            || !self
                .machine_software_interrupt_hart_stride_bytes
                .is_multiple_of(4)
        {
            return Err(RandomGenerationError::new(
                "CrossHartRemoteShootdownIpiConfig",
                "machine_software_interrupt_hart_stride_bytes must be a nonzero multiple of four",
            ));
        }
        if self.machine_software_interrupt_value != 1 {
            return Err(RandomGenerationError::new(
                "CrossHartRemoteShootdownIpiConfig",
                "machine_software_interrupt_value must be exactly one; the generator will not substitute a platform-specific assertion value",
            ));
        }
        if !self.writable_machine_software_interrupt_mmio {
            return Err(RandomGenerationError::new(
                "CrossHartRemoteShootdownIpiConfig",
                "writable_machine_software_interrupt_mmio must be explicitly true",
            ));
        }
        if !self.machine_software_interrupt_initially_disabled {
            return Err(RandomGenerationError::new(
                "CrossHartRemoteShootdownIpiConfig",
                "machine_software_interrupt_initially_disabled must be explicitly true so MSIE restoration is exact",
            ));
        }
        Ok(())
    }
}

impl CrossHartActiveSatpScenario {
    /// Complete active translation-transition domain.
    pub const ALL: [Self; 6] = [
        Self::ValidToValidRemap,
        Self::ValidToInvalid,
        Self::InvalidToValid,
        Self::ReadableExecutableToExecuteOnly,
        Self::ExecuteOnlyToReadableExecutable,
        Self::IdentifierReuseRootReassociation,
    ];

    /// Return the initial leaf's architectural PTE flag bits.
    pub const fn initial_leaf_pte_flag_bits(self) -> u16 {
        match self {
            Self::ValidToValidRemap
            | Self::ValidToInvalid
            | Self::IdentifierReuseRootReassociation => 0xc7,
            Self::InvalidToValid => 0,
            Self::ReadableExecutableToExecuteOnly => 0xcb,
            Self::ExecuteOnlyToReadableExecutable => 0xc9,
        }
    }

    /// Return the replacement leaf's architectural PTE flag bits.
    pub const fn replacement_leaf_pte_flag_bits(self) -> u16 {
        match self {
            Self::ValidToValidRemap
            | Self::InvalidToValid
            | Self::IdentifierReuseRootReassociation => 0xc7,
            Self::ValidToInvalid => 0,
            Self::ReadableExecutableToExecuteOnly => 0xc9,
            Self::ExecuteOnlyToReadableExecutable => 0xcb,
        }
    }

    /// Whether the first load is intentionally trapped and resumed.
    pub const fn first_load_expects_page_fault(self) -> bool {
        matches!(
            self,
            Self::InvalidToValid | Self::ExecuteOnlyToReadableExecutable
        )
    }

    /// Whether the post-update load is intentionally trapped and resumed.
    pub const fn second_load_expects_page_fault(self) -> bool {
        matches!(
            self,
            Self::ValidToInvalid | Self::ReadableExecutableToExecuteOnly
        )
    }

    /// Whether the scenario changes permissions while reusing the same
    /// physical page.
    pub const fn is_permission_transition(self) -> bool {
        matches!(
            self,
            Self::ReadableExecutableToExecuteOnly | Self::ExecuteOnlyToReadableExecutable
        )
    }

    /// Whether both leaf states refer to the same physical page.
    pub const fn replacement_reuses_initial_physical_page(self) -> bool {
        self.is_permission_transition()
    }

    /// Whether the same ASID/VMID is installed with a different page-table root.
    pub const fn reuses_identifier_with_distinct_root(self) -> bool {
        matches!(self, Self::IdentifierReuseRootReassociation)
    }
}

/// Active Sv32/Sv39 peer-PTE-update protocols.  Every platform property is a
/// required opt-in: the instruction generator never assumes writable shared
/// page tables, M-mode CSR access, or an identity-mapped executable region.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CrossHartActiveSatpConfig {
    /// Exact number of independent two-hart active-remap pairs. It must divide
    /// evenly across configured scenario, target, and globality domains.
    pub pair_count: usize,
    /// PTE transition scenarios to exercise; must be nonempty and unique.
    pub scenarios: Vec<CrossHartActiveSatpScenario>,
    /// Host, VS, G, or two-stage invalidation targets to preserve exactly.
    pub targets: Vec<CrossHartActiveSatpTarget>,
    /// Operand scopes for targets that encode address/identifier operands;
    /// must be empty when all selected targets are operand-free.
    pub scopes: Vec<CrossHartTranslationFenceScope>,
    /// Confirms that the capsule starts in M-mode and may program trap and
    /// translation CSRs temporarily.
    pub machine_mode_csr_access: bool,
    /// Confirms that a finite entry into S/VS execution and return through the
    /// private M-mode trap continuation is supported.
    pub supervisor_mode_execution: bool,
    /// Confirms that all synthetic page-table pages are shared and writable by
    /// the peer updater.
    pub writable_shared_page_tables: bool,
    /// Confirms that the program and generated tables remain addressable under
    /// the temporary root mapping.
    pub identity_mapped_program_region: bool,
    /// PTE.G states to cover. Identifier-specific scenarios may require the
    /// singleton non-global domain.
    #[serde(default = "default_cross_hart_active_pte_globalities")]
    pub pte_globalities: Vec<CrossHartActivePteGlobality>,
    /// Explicit ASID values used by every configured host/VS translation
    /// stage.  RV32 accepts 9 bits and RV64 accepts 16 bits; the generator
    /// rejects out-of-width values instead of truncating them.
    #[serde(default = "default_cross_hart_active_asid_values")]
    pub asid_values: Vec<u16>,
    /// Explicit VMID values used by every configured G translation stage.
    /// RV32 accepts 7 bits and RV64 accepts 14 bits; the generator rejects
    /// out-of-width values instead of truncating them.
    #[serde(default = "default_cross_hart_active_vmid_values")]
    pub vmid_values: Vec<u16>,
    /// Optional concrete MSIP transport. `None` uses the ordinary bounded
    /// shared-memory handoff and makes no remote-interrupt claim.
    #[serde(default)]
    pub remote_shootdown_ipi: Option<CrossHartRemoteShootdownIpiConfig>,
    /// RV32 requires exactly 4 MiB and RV64 exactly 1 GiB so the synthetic
    /// alias uses another root-table entry while preserving its page offset.
    pub virtual_alias_offset_bytes: u64,
}

impl CrossHartActiveSatpConfig {
    /// Validate domain coverage, stage-specific ASID/VMID widths, page-table
    /// platform opt-ins, IPI transport, and virtual-alias alignment.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartActiveSatpConfig",
                "pair_count must be nonzero when cross_hart_active_satp_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartActiveSatpConfig", "scenarios", &self.scenarios)?;
        validate_unique_nonempty_domain("CrossHartActiveSatpConfig", "targets", &self.targets)?;
        validate_unique_nonempty_domain(
            "CrossHartActiveSatpConfig",
            "pte_globalities",
            &self.pte_globalities,
        )?;
        validate_unique_nonempty_domain(
            "CrossHartActiveSatpConfig",
            "asid_values",
            &self.asid_values,
        )?;
        validate_unique_nonempty_domain(
            "CrossHartActiveSatpConfig",
            "vmid_values",
            &self.vmid_values,
        )?;
        if let Some(remote_ipi) = &self.remote_shootdown_ipi {
            remote_ipi.validate()?;
        }
        let identifier_reuse_root_reassociation = self
            .scenarios
            .contains(&CrossHartActiveSatpScenario::IdentifierReuseRootReassociation);
        if identifier_reuse_root_reassociation {
            if self.scenarios.as_slice()
                != [CrossHartActiveSatpScenario::IdentifierReuseRootReassociation]
            {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "IdentifierReuseRootReassociation must be the only configured scenario so its root-recycle contract cannot be mixed with in-place PTE transitions",
                ));
            }
            if self
                .targets
                .iter()
                .any(|target| !target.has_scope_operands())
            {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "IdentifierReuseRootReassociation requires operand-bearing SFENCE/HFENCE/SINVAL/HINVAL targets; operand-free split-invalidation opcodes cannot encode the recycled ASID/VMID",
                ));
            }
            if self.scopes.as_slice() != [CrossHartTranslationFenceScope::Identifier] {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "IdentifierReuseRootReassociation requires exactly scopes=[Identifier], which emits x0 as the root/non-leaf address operand and carries the identifier value in a nonzero GPR",
                ));
            }
            if self.pte_globalities.as_slice() != [CrossHartActivePteGlobality::NonGlobal] {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "IdentifierReuseRootReassociation requires exactly pte_globalities=[NonGlobal]; identifier-specific invalidation does not order global mappings",
                ));
            }
            if self.remote_shootdown_ipi.is_some() {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "IdentifierReuseRootReassociation is hart-local and requires remote_shootdown_ipi=None; ASID/VMID root reassociation is not an inter-hart IPI transport claim",
                ));
            }
        }
        let scoped_targets_per_cycle = self
            .targets
            .iter()
            .filter(|target| target.has_scope_operands())
            .count();
        if scoped_targets_per_cycle == 0 {
            if !self.scopes.is_empty() {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    "scopes must be empty when every configured active target is operand-free",
                ));
            }
        } else {
            validate_unique_nonempty_domain("CrossHartActiveSatpConfig", "scopes", &self.scopes)?;
        }
        for (field, denominator) in [
            ("scenarios", self.scenarios.len()),
            ("targets", self.targets.len()),
            ("pte_globalities", self.pte_globalities.len()),
        ] {
            if self.pair_count % denominator != 0 {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    format!(
                        "pair_count {} must be an exact multiple of {field} count {denominator}; no active translation domain may be omitted or unevenly weighted",
                        self.pair_count
                    ),
                ));
            }
        }
        let scoped_target_count = self.pair_count / self.targets.len() * scoped_targets_per_cycle;
        if scoped_target_count != 0 && scoped_target_count % self.scopes.len() != 0 {
            return Err(RandomGenerationError::new(
                "CrossHartActiveSatpConfig",
                format!(
                    "the configured pair/target domain yields {scoped_target_count} operand-bearing active targets, which must be an exact multiple of scope count {}; no scope may be silently omitted",
                    self.scopes.len()
                ),
            ));
        }
        for (field, relevant_targets, values) in [
            (
                "asid_values",
                self.targets
                    .iter()
                    .filter(|target| target.translation_stage().uses_asid())
                    .count(),
                self.asid_values.len(),
            ),
            (
                "vmid_values",
                self.targets
                    .iter()
                    .filter(|target| target.translation_stage().uses_vmid())
                    .count(),
                self.vmid_values.len(),
            ),
        ] {
            let relevant_pair_count = self.pair_count / self.targets.len() * relevant_targets;
            if relevant_pair_count != 0 && relevant_pair_count % values != 0 {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    format!(
                        "the configured pair/target domain yields {relevant_pair_count} active translations using {field}, which must be an exact multiple of value count {values}; no identifier value may be silently omitted"
                    ),
                ));
            }
        }
        for (field, enabled) in [
            ("machine_mode_csr_access", self.machine_mode_csr_access),
            ("supervisor_mode_execution", self.supervisor_mode_execution),
            (
                "writable_shared_page_tables",
                self.writable_shared_page_tables,
            ),
            (
                "identity_mapped_program_region",
                self.identity_mapped_program_region,
            ),
        ] {
            if !enabled {
                return Err(RandomGenerationError::new(
                    "CrossHartActiveSatpConfig",
                    format!(
                        "{field} must be explicitly true; the generator will not infer an active translation platform contract"
                    ),
                ));
            }
        }
        if self.virtual_alias_offset_bytes == 0 || self.virtual_alias_offset_bytes % 4096 != 0 {
            return Err(RandomGenerationError::new(
                "CrossHartActiveSatpConfig",
                "virtual_alias_offset_bytes must be a nonzero 4096-byte multiple",
            ));
        }
        Ok(())
    }
}

/// Stateful cross-hart protocol centered on an original typed Zawrs target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartZawrsScenario {
    /// Victim establishes an LR.W reservation and executes its original
    /// WRS.STO while another hart performs an original typed plain store.
    ShortTimeoutExternalStore,
    /// Victim executes WRS.STO without first establishing a reservation.  A
    /// peer store is retained, but forward progress depends only on the
    /// architecturally bounded WRS.STO/spurious-return behavior.
    NoReservationShortTimeout,
    /// Victim deliberately consumes its LR.W reservation with SC.W before
    /// executing the original WRS.STO target.
    ReservationAlreadyInvalidated,
    /// Victim establishes LR.W, publishes a ready flag, and the writer uses a
    /// finite poll before performing the original typed store.  WRS.STO may
    /// still return spuriously; the protocol never treats its return as proof
    /// that the peer store caused the wakeup.
    ExternalStoreAfterReady,
}

impl CrossHartZawrsScenario {
    /// Complete bounded Zawrs scenario domain.
    pub const ALL: [Self; 4] = [
        Self::ShortTimeoutExternalStore,
        Self::NoReservationShortTimeout,
        Self::ReservationAlreadyInvalidated,
        Self::ExternalStoreAfterReady,
    ];

    /// Whether the victim issues LR.W before its original wait target.
    pub const fn establishes_reservation(self) -> bool {
        !matches!(self, Self::NoReservationShortTimeout)
    }

    /// Whether a helper SC.W consumes the reservation before the wait target.
    pub const fn invalidates_reservation_before_wait(self) -> bool {
        matches!(self, Self::ReservationAlreadyInvalidated)
    }

    /// Whether the victim publishes readiness before the peer store.
    pub const fn uses_ready_handshake(self) -> bool {
        matches!(self, Self::ExternalStoreAfterReady)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded two-hart Zawrs reservation/wakeup protocols.
pub struct CrossHartZawrsConfig {
    /// Exact number of independent victim/writer pairs.
    pub pair_count: usize,
    /// Allowed reservation and writer-timing scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartZawrsScenario>,
}

/// Stateful cross-hart cache-block operation protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartCmoScenario {
    /// Preserve an original CBO target and an original typed load whose
    /// effective address lies in the same configured cache block.
    SameBlockObserver,
    /// Preserve an original CBO target and an original typed plain store
    /// whose effective address lies in the same configured cache block.
    SameBlockWriter,
}

impl CrossHartCmoScenario {
    /// Complete same-cache-block CMO interaction domain.
    pub const ALL: [Self; 2] = [Self::SameBlockObserver, Self::SameBlockWriter];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded cache-block-operation/peer-access protocols.
///
/// Realization additionally requires
/// [`MemoryAccessConfig::cache_block_size_bytes`]; the generator cannot infer
/// a platform cache-block size from the CMO opcode.
pub struct CrossHartCmoConfig {
    /// Exact number of independent CMO/peer-access pairs.
    pub pair_count: usize,
    /// Allowed observer/writer scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartCmoScenario>,
}

impl CrossHartCmoConfig {
    /// Validate pair count and the unique nonempty scenario domain.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartCmoConfig",
                "pair_count must be nonzero when cross_hart_cmo_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartCmoConfig", "scenarios", &self.scenarios)
    }
}

/// Cross-hart interaction centered on one original typed vector-memory
/// instruction and one original typed byte access from another hart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartVectorMemoryScenario {
    /// The vector target loads while the peer performs a plain byte store at
    /// an address touched by an active vector element.
    VectorLoadWithPlainStore,
    /// The vector target stores while the peer performs a plain byte load at
    /// an address touched by an active vector element.
    VectorStoreWithPlainLoad,
}

impl CrossHartVectorMemoryScenario {
    /// Complete vector-memory/byte-access interaction domain.
    pub const ALL: [Self; 2] = [
        Self::VectorLoadWithPlainStore,
        Self::VectorStoreWithPlainLoad,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded vector-memory/peer-byte-access protocols.
///
/// This is not a replacement for [`VectorExecutionConfig`]; the per-target
/// vector-state contract must still provide a legal VLEN/ELEN/SEW/LMUL and
/// scratch-memory setup.
pub struct CrossHartVectorMemoryConfig {
    /// Exact number of independent vector/scalar pairs.
    pub pair_count: usize,
    /// Allowed load/store direction scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartVectorMemoryScenario>,
    /// Explicit active VL values used by the family adapter.  The selected
    /// value is filtered against the original typed target's legal VL; no
    /// value is clamped or silently replaced.
    #[serde(default = "CrossHartVectorMemoryConfig::default_active_vl_values")]
    pub active_vl_values: Vec<u32>,
}

impl CrossHartVectorMemoryConfig {
    fn default_active_vl_values() -> Vec<u32> {
        vec![1, 2, 3, 4, 7, 8]
    }

    /// Validate pair count, unique scenario/VL domains, and the supported
    /// explicit active-VL range `1..=31`.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartVectorMemoryConfig",
                "pair_count must be nonzero when cross_hart_vector_memory_config is present",
            ));
        }
        validate_unique_nonempty_domain(
            "CrossHartVectorMemoryConfig",
            "scenarios",
            &self.scenarios,
        )?;
        validate_unique_nonempty_domain(
            "CrossHartVectorMemoryConfig",
            "active_vl_values",
            &self.active_vl_values,
        )?;
        if self
            .active_vl_values
            .iter()
            .any(|value| *value == 0 || *value > 31)
        {
            return Err(RandomGenerationError::new(
                "CrossHartVectorMemoryConfig",
                "active_vl_values must contain only values in 1..=31",
            ));
        }
        Ok(())
    }
}

/// Cross-hart interaction centered on an original typed Zcmp stack-frame
/// instruction whose implicit byte footprint is known exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossHartStackFrameScenario {
    /// CM.PUSH writes a register frame while another hart performs an original
    /// typed byte load from one stored byte.
    PushWithPlainByteLoad,
    /// CM.POP reads a register frame while another hart performs an original
    /// typed byte store to one loaded byte. Pop-return forms are excluded.
    PopWithPlainByteStore,
}

impl CrossHartStackFrameScenario {
    /// Complete Zcmp stack-frame interaction domain.
    pub const ALL: [Self; 2] = [Self::PushWithPlainByteLoad, Self::PopWithPlainByteStore];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
/// Enables bounded Zcmp implicit-stack-footprint/peer-byte-access protocols.
pub struct CrossHartStackFrameConfig {
    /// Exact number of independent stack-frame/peer-access pairs.
    pub pair_count: usize,
    /// Allowed push/pop direction scenarios; must be nonempty and unique.
    pub scenarios: Vec<CrossHartStackFrameScenario>,
}

impl CrossHartStackFrameConfig {
    /// Validate pair count and the unique nonempty scenario domain.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartStackFrameConfig",
                "pair_count must be nonzero when cross_hart_stack_frame_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartStackFrameConfig", "scenarios", &self.scenarios)
    }
}

impl CrossHartZawrsConfig {
    /// Validate pair count and the unique nonempty scenario domain.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.pair_count == 0 {
            return Err(RandomGenerationError::new(
                "CrossHartZawrsConfig",
                "pair_count must be nonzero when cross_hart_zawrs_config is present",
            ));
        }
        validate_unique_nonempty_domain("CrossHartZawrsConfig", "scenarios", &self.scenarios)
    }
}

fn validate_unique_nonempty_domain<T>(
    target: &'static str,
    name: &'static str,
    values: &[T],
) -> Result<(), RandomGenerationError>
where
    T: Copy + Eq + std::hash::Hash + std::fmt::Debug,
{
    if values.is_empty() {
        return Err(RandomGenerationError::new(
            target,
            format!("{name} must not be empty"),
        ));
    }
    let mut unique = std::collections::HashSet::new();
    if let Some(duplicate) = values.iter().copied().find(|value| !unique.insert(*value)) {
        return Err(RandomGenerationError::new(
            target,
            format!("{name} contains duplicate {duplicate:?}"),
        ));
    }
    Ok(())
}

impl MultihartHotspotScenario {
    /// Complete built-in N-hart hotspot scenario domain.
    pub const ALL: [Self; 15] = [
        Self::ManyPlainWriters,
        Self::MixedWidthPlainWriters,
        Self::ManyAtomicWriters,
        Self::ManyCasWriters,
        Self::MixedAtomicAndCasWriters,
        Self::AmoOperationMix,
        Self::CasOutcomePressure,
        Self::MixedAtomicAndPlainWriters,
        Self::MixedWidthAtomicAndPlainWriters,
        Self::OnePublisherManyReaders,
        Self::ManyPlainReaders,
        Self::MixedWidthPlainReaders,
        Self::ReleaseSequence,
        Self::ReleaseSequenceRelay,
        Self::AnyMemory,
    ];
}

/// Optional N-hart shared-memory contention strategy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MultihartHotspotConfig {
    /// Number of independent hotspot groups to construct.
    pub group_count: usize,
    /// Inclusive number of distinct participating harts per group.  The full
    /// configured domain must fit the requested program; it is never clamped.
    pub participant_hart_count_range: (u32, u32),
    /// Typed access-class relationships available to each group.
    pub scenarios: Vec<MultihartHotspotScenario>,
    /// Address relationships available to each group.  The default preserves
    /// the original same-address-only behavior for persisted configurations.
    #[serde(default = "MultihartHotspotConfig::default_topologies")]
    pub topologies: Vec<MultihartHotspotTopology>,
    /// Fraction of realized groups receiving an N-way bounded launch
    /// rendezvous in the high-level executable-program entrypoint.
    pub rendezvous_ratio: f64,
    /// Inclusive number of dynamic executions of each original typed target
    /// after a selected group's bounded launch rendezvous.  Repeating the
    /// static target increases contention without cloning, replacing, or
    /// deleting its typed instruction record.
    #[serde(default = "MultihartHotspotConfig::default_target_epoch_count_range")]
    pub target_epoch_count_range: (u32, u32),
}

impl MultihartHotspotConfig {
    /// Hard upper bound for bounded repeated execution of each original target.
    pub const MAX_TARGET_EPOCH_COUNT: u32 = 1_024;

    fn default_topologies() -> Vec<MultihartHotspotTopology> {
        vec![MultihartHotspotTopology::SameAddress]
    }

    fn default_target_epoch_count_range() -> (u32, u32) {
        (1, 1)
    }

    /// Validate group counts, participant range, unique scenario/topology
    /// domains, rendezvous probability, and bounded epoch counts.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if self.group_count == 0 {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                "group_count must be nonzero when hotspot_config is present",
            ));
        }
        let (minimum, maximum) = self.participant_hart_count_range;
        if minimum < 3 || minimum > maximum || maximum > MultihartSequenceConfig::MAX_HART_COUNT {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                format!(
                    "participant_hart_count_range must be within 3..={} and nonempty, got {minimum}..={maximum}",
                    MultihartSequenceConfig::MAX_HART_COUNT
                ),
            ));
        }
        if self.scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                "scenarios must not be empty",
            ));
        }
        if self
            .scenarios
            .contains(&MultihartHotspotScenario::ReleaseSequenceRelay)
            && minimum < 4
        {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                "ReleaseSequenceRelay requires participant_hart_count_range minimum >= 4 (publisher + at least two RMW members + reader)",
            ));
        }
        if self.topologies.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                "topologies must not be empty",
            ));
        }
        let mut unique_topologies = std::collections::HashSet::new();
        if let Some(duplicate) = self
            .topologies
            .iter()
            .copied()
            .find(|topology| !unique_topologies.insert(*topology))
        {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                format!("topologies contains duplicate {duplicate:?}"),
            ));
        }
        let mut unique = std::collections::HashSet::new();
        if let Some(duplicate) = self
            .scenarios
            .iter()
            .copied()
            .find(|scenario| !unique.insert(*scenario))
        {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                format!("scenarios contains duplicate {duplicate:?}"),
            ));
        }
        if !self.rendezvous_ratio.is_finite() || !(0.0..=1.0).contains(&self.rendezvous_ratio) {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                format!(
                    "rendezvous_ratio must be finite and in [0, 1], got {}",
                    self.rendezvous_ratio
                ),
            ));
        }
        let (epoch_minimum, epoch_maximum) = self.target_epoch_count_range;
        if epoch_minimum == 0
            || epoch_minimum > epoch_maximum
            || epoch_maximum > Self::MAX_TARGET_EPOCH_COUNT
        {
            return Err(RandomGenerationError::new(
                "MultihartHotspotConfig",
                format!(
                    "target_epoch_count_range must be nonempty and within 1..={}, got {epoch_minimum}..={epoch_maximum}",
                    Self::MAX_TARGET_EPOCH_COUNT
                ),
            ));
        }
        Ok(())
    }
}

/// Semantic family recorded for a coupled pair.  It controls planning and
/// reporting only; it is not an oracle that claims a particular interleaving
/// or memory-model result must occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MultihartInteractionKind {
    /// Pair ordinary fixed-footprint loads/stores.
    PlainMemory,
    /// Pair atomic read-modify-write targets.
    AtomicContention,
    /// Pair one atomic target with one ordinary memory target.
    AtomicWithPlainMemory,
    /// Deliberately invalidate another hart's LR reservation.
    ReservationInvalidation,
    /// Exercise a bounded reservation-wait protocol.
    ReservationWait,
    /// Pair a page-table update with a translation invalidation target.
    TranslationInvalidation,
    /// Correlate register numbers only; no memory sharing is implied because
    /// architectural register files are hart-local.
    CorrelatedHartLocalRegisters,
}

/// Pair graph used to distribute interactions across an N-hart program.
/// Connected variants cover every hart when `hart_count >= 2`; the explicit
/// `DisjointPairs` control domain is the only intentional exception and
/// requires an even hart count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MultihartInteractionGraph {
    /// `(0,1), (1,2), ..., (N-1,0)` with duplicate undirected edges removed.
    Ring,
    /// Hart 0 interacts with every other hart.
    Star,
    /// Every unordered hart pair may receive interactions.
    AllPairs,
    /// Split harts into two deterministic partitions and connect every hart
    /// in the left partition to every hart in the right partition.  This
    /// creates a repeatable fan-in/fan-out pressure shape without paying the
    /// full all-pairs cost, and remains connected for every hart count >= 2.
    Bipartite,
    /// A seeded random spanning tree; connected but cheaper than all-pairs.
    RandomConnected,
    /// A deterministic heap-shaped parent/child tree.  Hart zero is the
    /// root and each hart `n > 0` is connected to `(n - 1) / 2`.
    Tree,
    /// Two deterministic clusters, each internally connected as a chain,
    /// joined by exactly one bridge edge.  This keeps local traffic and
    /// inter-cluster traffic distinguishable in the typed plan.
    TwoClusterBridge,
    /// A deterministic two-dimensional grid.  Rows and columns are chosen
    /// from the hart count and incomplete final rows are allowed; every
    /// existing hart remains connected through its nearest valid neighbours.
    Mesh,
    /// A deterministic line: `(0,1), (1,2), ...`.  Unlike a ring it has two
    /// endpoints, which makes finite producer/consumer chains and edge-hart
    /// pressure explicit.  This extended topology is opt-in so historical
    /// default graph sampling remains reproducible.
    Path,
    /// A deterministic partition into independent two-hart pairs:
    /// `(0,1), (2,3), ...`.  This is intentionally not a connected graph;
    /// it is an explicit disjoint-control topology for comparing independent
    /// pair lifecycles with shared-hotspot scenarios.  It is valid only for
    /// an even hart count and is opt-in so the historical graph domain and
    /// seeds remain unchanged.
    DisjointPairs,
}

impl MultihartInteractionGraph {
    /// Historical/default graph domain.  New topologies are exposed through
    /// `EXTENDED` and can be selected explicitly without perturbing old seeds.
    pub const ALL: [Self; 8] = [
        Self::Ring,
        Self::Star,
        Self::AllPairs,
        Self::Bipartite,
        Self::RandomConnected,
        Self::Tree,
        Self::TwoClusterBridge,
        Self::Mesh,
    ];

    /// Extended opt-in domain including [`Path`](Self::Path) and the
    /// disconnected [`DisjointPairs`](Self::DisjointPairs) control topology.
    pub const EXTENDED: [Self; 10] = [
        Self::Ring,
        Self::Star,
        Self::AllPairs,
        Self::Bipartite,
        Self::RandomConnected,
        Self::Tree,
        Self::TwoClusterBridge,
        Self::Mesh,
        Self::Path,
        Self::DisjointPairs,
    ];

    /// Whether this topology is valid only for an even number of harts.
    pub const fn requires_even_hart_count(self) -> bool {
        matches!(self, Self::DisjointPairs)
    }
}

/// Execution constraints supplied by the harness before a complete random
/// instruction stream is generated.  These are capabilities/requirements of
/// the selected execution targets, not permission to repair an already
/// generated opcode or silently change an operand domain.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionStreamGenerationConstraints {
    /// If present, every relocatable memory target in the generated stream is
    /// placed at an effective address aligned to this many bytes before any
    /// multi-hart address relation is selected.  Atomic targets are naturally
    /// aligned even when this field is `None`.
    pub required_memory_alignment_bytes: Option<u16>,
    /// When enabled, rewrite a relocatable memory target whose address base
    /// register is also an ordinary source/destination of that target.  The
    /// original generator could legally encode such an alias, but its
    /// `BaseAddress` setup then overwrote the data value with a provider-
    /// relative address.  That is especially harmful in multi-hart
    /// differential runs where the two providers use different relocation
    /// bases.  A fresh configured memory-base register is selected instead;
    /// if none is available generation fails rather than silently changing the
    /// target's data contract.
    #[serde(default)]
    pub avoid_memory_base_data_aliases: bool,
}

impl InstructionStreamGenerationConstraints {
    /// Validate alignment constraints independently of a selected instruction stream.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        if let Some(bytes) = self.required_memory_alignment_bytes
            && (bytes == 0 || !bytes.is_power_of_two())
        {
            return Err(RandomGenerationError::new(
                "InstructionStreamGenerationConstraints",
                format!(
                    "required_memory_alignment_bytes must be a nonzero power of two, got {bytes}"
                ),
            ));
        }
        Ok(())
    }
}

/// Typed, finite schedule domain for multi-hart generation.  Values are kept
/// as an explicit domain instead of being hidden in a renderer so a failed
/// combination can be reported without silently clamping it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultihartSchedulePerturbationConfig {
    /// Candidate pseudo-instruction delays inserted before a hart's first
    /// original target. Values are exact counts and may include zero.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_delay_counts")]
    pub pre_target_delay_counts: Vec<u32>,
    /// Candidate delays inserted between repeated target epochs.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_delay_counts")]
    pub between_target_delay_counts: Vec<u32>,
    /// Candidate delays inserted after the last target and before completion.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_delay_counts")]
    pub post_target_delay_counts: Vec<u32>,
    /// Orders in which harts are released into the generated finite schedule.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_launch_orders")]
    pub launch_orders: Vec<MultihartLaunchOrder>,
    /// Delay-growth algorithms used by bounded polling/backoff capsules.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_backoff_strategies")]
    pub backoff_strategies: Vec<MultihartBackoffStrategy>,
    /// Positive numbers of times each original target is executed.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_epoch_counts")]
    pub epoch_counts: Vec<u32>,
    /// Cross-hart timing shapes. The selected shape is serialized into the
    /// resulting plan so the run can be replayed.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_shapes")]
    pub shapes: Vec<MultihartScheduleShape>,
    /// Optional completion-owner domain.  An empty domain preserves the
    /// historical hart-0 owner; a non-empty domain is selected exactly and
    /// persisted in the realized schedule.
    #[serde(default)]
    pub completion_owner_harts: Vec<u32>,
    /// Per-hart safety ceiling for the total number of materialized delay
    /// pseudo-instructions. A selected combination over this ceiling fails;
    /// it is not truncated.
    #[serde(default = "MultihartSchedulePerturbationConfig::default_max_total_delay")]
    pub max_total_delay_instructions_per_hart: u32,
}

impl MultihartSchedulePerturbationConfig {
    /// Hard upper bound for a configured target epoch count.
    pub const MAX_EPOCH_COUNT: u32 = 1024;
    fn default_delay_counts() -> Vec<u32> {
        vec![
            0, 1, 3, 7, 15, 31, 63, 127, 255, 511, 1023, 2047, 4095, 8191,
        ]
    }

    fn default_launch_orders() -> Vec<MultihartLaunchOrder> {
        vec![
            MultihartLaunchOrder::HartIdAscending,
            MultihartLaunchOrder::HartIdDescending,
            MultihartLaunchOrder::SeededPermutation,
        ]
    }

    fn default_backoff_strategies() -> Vec<MultihartBackoffStrategy> {
        vec![
            MultihartBackoffStrategy::None,
            MultihartBackoffStrategy::Fixed,
            MultihartBackoffStrategy::Linear,
            MultihartBackoffStrategy::BoundedExponential,
            MultihartBackoffStrategy::SeededTable,
        ]
    }

    fn default_epoch_counts() -> Vec<u32> {
        vec![1, 2, 4, 8]
    }

    fn default_shapes() -> Vec<MultihartScheduleShape> {
        vec![
            MultihartScheduleShape::Synchronized,
            MultihartScheduleShape::AscendingSkew,
            MultihartScheduleShape::DescendingSkew,
            MultihartScheduleShape::AlternatingEdges,
            MultihartScheduleShape::BurstByHart,
            MultihartScheduleShape::Wavefront,
            MultihartScheduleShape::Convoy,
            MultihartScheduleShape::BarrierSkew,
            MultihartScheduleShape::ClusterFirst,
            MultihartScheduleShape::SeededJitter,
        ]
    }

    /// Complete opt-in schedule domain.  `Default` intentionally preserves
    /// the historical ten-shape domain so old seeds remain reproducible.
    pub fn extended_shapes() -> Vec<MultihartScheduleShape> {
        let mut shapes = Self::default_shapes();
        shapes.extend([
            MultihartScheduleShape::RoundRobin,
            MultihartScheduleShape::PairwisePingPong,
            MultihartScheduleShape::ProducerFirst,
            MultihartScheduleShape::ConsumerFirst,
            MultihartScheduleShape::LateJoin,
            MultihartScheduleShape::EarlyExit,
            MultihartScheduleShape::OwnerRotation,
            MultihartScheduleShape::BoundedShuffle,
            MultihartScheduleShape::EpochStagger,
            MultihartScheduleShape::FanOutFanIn,
            MultihartScheduleShape::RelayWave,
        ]);
        shapes
    }

    const fn default_max_total_delay() -> u32 {
        // The schedule domain still accepts larger explicit delays, but the
        // default must keep schedule padding practical for small dual-hart
        // instruction memories after every selected delay becomes a real nop
        // stream.  512 per hart bounds the default padding to 4 KiB total for
        // two harts, reducing the chance that it consumes the image before the
        // testcase and execution wrapper. Larger budgets remain opt-in.
        512
    }

    fn validate_domain(
        field: &'static str,
        values: &[u32],
        allow_zero: bool,
    ) -> Result<(), RandomGenerationError> {
        if values.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                format!("{field} must not be empty"),
            ));
        }
        if values.windows(2).any(|window| window[0] >= window[1]) {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                format!("{field} must be strictly increasing and deduplicated"),
            ));
        }
        if !allow_zero && values.contains(&0) {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                format!("{field} contains zero where a positive value is required"),
            ));
        }
        Ok(())
    }

    /// Validate sorted/deduplicated domains, positive epoch limits, completion
    /// owners, and the total-delay safety ceiling.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        Self::validate_domain(
            "pre_target_delay_counts",
            &self.pre_target_delay_counts,
            true,
        )?;
        Self::validate_domain(
            "between_target_delay_counts",
            &self.between_target_delay_counts,
            true,
        )?;
        Self::validate_domain(
            "post_target_delay_counts",
            &self.post_target_delay_counts,
            true,
        )?;
        Self::validate_domain("epoch_counts", &self.epoch_counts, false)?;
        if self.shapes.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "shapes must not be empty",
            ));
        }
        let mut shapes = std::collections::HashSet::new();
        if self
            .shapes
            .iter()
            .copied()
            .any(|shape| !shapes.insert(shape))
        {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "shapes contains a duplicate",
            ));
        }
        if let Some(epoch_count) = self
            .epoch_counts
            .iter()
            .copied()
            .find(|count| *count > Self::MAX_EPOCH_COUNT)
        {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                format!(
                    "epoch_counts value {epoch_count} exceeds MAX_EPOCH_COUNT {}",
                    Self::MAX_EPOCH_COUNT
                ),
            ));
        }
        if self.max_total_delay_instructions_per_hart == 0 {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "max_total_delay_instructions_per_hart must be nonzero",
            ));
        }
        let mut owners = std::collections::HashSet::new();
        if self
            .completion_owner_harts
            .iter()
            .copied()
            .any(|owner| owner >= MultihartSequenceConfig::MAX_HART_COUNT || !owners.insert(owner))
        {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "completion_owner_harts must contain unique hart IDs in 0..64",
            ));
        }
        if self.launch_orders.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "launch_orders must not be empty",
            ));
        }
        if self.backoff_strategies.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "backoff_strategies must not be empty",
            ));
        }
        let mut launch_orders = std::collections::HashSet::new();
        if self
            .launch_orders
            .iter()
            .copied()
            .any(|order| !launch_orders.insert(order))
        {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "launch_orders contains a duplicate",
            ));
        }
        let mut strategies = std::collections::HashSet::new();
        if self
            .backoff_strategies
            .iter()
            .copied()
            .any(|strategy| !strategies.insert(strategy))
        {
            return Err(RandomGenerationError::new(
                "MultihartSchedulePerturbationConfig",
                "backoff_strategies contains a duplicate",
            ));
        }
        Ok(())
    }
}

impl Default for MultihartSchedulePerturbationConfig {
    fn default() -> Self {
        Self {
            pre_target_delay_counts: Self::default_delay_counts(),
            between_target_delay_counts: Self::default_delay_counts(),
            post_target_delay_counts: Self::default_delay_counts(),
            launch_orders: Self::default_launch_orders(),
            backoff_strategies: Self::default_backoff_strategies(),
            epoch_counts: Self::default_epoch_counts(),
            shapes: Self::default_shapes(),
            completion_owner_harts: Vec::new(),
            max_total_delay_instructions_per_hart: Self::default_max_total_delay(),
        }
    }
}

/// Provider-neutral random strategy for N-hart instruction streams.
///
/// Explicit proof parameters used to derive bounded LR/SC peer-progress
/// polling from the generated hart streams.  A configured LR/SC protocol must
/// carry this contract; the generator never guesses a larger timeout after a
/// countdown has proved too small.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum MultihartLrScHandshakeMode {
    /// Use ordinary loads/stores for the request and acknowledgement flags.
    /// This is the default for providers with coherent ordinary accesses.
    #[default]
    Plain,
    /// Use acquire AMO loads and release AMO stores for the request and
    /// acknowledgement flags.  This is needed by providers whose private
    /// caches do not make ordinary flag accesses visible across harts.
    Atomic,
}

/// Explicit proof parameters used to derive bounded LR/SC peer-progress
/// polling from the generated hart streams.  A configured LR/SC protocol must
/// carry this contract; the generator never guesses a larger timeout after a
/// countdown has proved too small.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MultihartLrScProgressConfig {
    /// Poll iterations allowed per traceable instruction of proven peer skew.
    pub max_poll_iterations_per_peer_traceable_instruction: u32,
    /// Positive fixed allowance added after scaling the proven skew.
    pub fixed_poll_iteration_margin: u32,
    /// Absolute cap for each LR/SC request/acknowledgement polling loop.
    pub poll_budget_hard_limit: u32,
    /// Absolute cap for the execution provider's final peer-completion wait.
    pub final_wait_budget_hard_limit: u64,
    /// Memory operation used for the bounded request/acknowledgement control
    /// flags.  The LR/SC target operation itself is unchanged.
    #[serde(default)]
    pub handshake_mode: MultihartLrScHandshakeMode,
}

impl MultihartLrScProgressConfig {
    /// Validate the explicit scale, margins, and hard limits.
    pub fn validate(self, baseline_poll_maximum: u32) -> Result<(), RandomGenerationError> {
        if self.max_poll_iterations_per_peer_traceable_instruction == 0 {
            return Err(RandomGenerationError::new(
                "MultihartLrScProgressConfig",
                "max_poll_iterations_per_peer_traceable_instruction must be positive",
            ));
        }
        if self.fixed_poll_iteration_margin == 0 {
            return Err(RandomGenerationError::new(
                "MultihartLrScProgressConfig",
                "fixed_poll_iteration_margin must be positive",
            ));
        }
        if self.poll_budget_hard_limit == 0 || self.poll_budget_hard_limit < baseline_poll_maximum {
            return Err(RandomGenerationError::new(
                "MultihartLrScProgressConfig",
                format!(
                    "poll_budget_hard_limit {} must cover positive baseline maximum {baseline_poll_maximum}",
                    self.poll_budget_hard_limit
                ),
            ));
        }
        if self.final_wait_budget_hard_limit == 0 {
            return Err(RandomGenerationError::new(
                "MultihartLrScProgressConfig",
                "final_wait_budget_hard_limit must be positive",
            ));
        }
        Ok(())
    }
}

/// Provider-neutral random strategy for N-hart instruction streams.
///
/// The instruction crate owns these choices because they determine which
/// typed instructions are generated, how their operands are coupled, and
/// which slots must remain intact.  A simulator/DUT harness should only map
/// the resulting shared/private objects into its template and enforce a
/// wall-clock/instruction timeout.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MultihartSequenceConfig {
    /// Fraction of eligible stream slots considered for a cross-hart
    /// interaction. `0.0` leaves all target slots independent; `1.0` attempts
    /// interaction for every eligible slot without changing ineligible targets.
    #[serde(default = "MultihartSequenceConfig::default_interaction_slot_ratio")]
    pub interaction_slot_ratio: f64,
    /// Optional exact number of generic cross-hart memory pairs to realize.
    /// When present this overrides `interaction_slot_ratio`.  The generator
    /// must realize exactly this many pairs or return a structured error; it
    /// never clamps the request to the available candidate count.
    #[serde(default)]
    pub exact_interaction_pair_count: Option<usize>,
    /// Within realized memory interactions, the fraction that prefers
    /// byte-sharing topologies over same/different-cache-line controls.
    #[serde(default = "MultihartSequenceConfig::default_shared_address_ratio")]
    pub shared_address_ratio: f64,
    /// Inclusive number of original instructions grouped into an independent
    /// block between interaction blocks.
    #[serde(default = "MultihartSequenceConfig::default_independent_block_len_range")]
    pub independent_block_len_range: (usize, usize),
    /// Inclusive number of original instructions grouped into one interaction block.
    #[serde(default = "MultihartSequenceConfig::default_interaction_block_len_range")]
    pub interaction_block_len_range: (usize, usize),
    /// Prefer streams concentrated on one realizable interaction family.
    /// `false` broadens sampling order; it does not enable an unconfigured family.
    #[serde(default = "MultihartSequenceConfig::default_prefer_focused_sequences")]
    pub prefer_focused_sequences: bool,
    /// Topologies form a real generation domain.  Empty is rejected whenever
    /// `interaction_slot_ratio` is nonzero.
    #[serde(default = "MultihartSequenceConfig::default_address_topologies")]
    pub address_topologies: Vec<MultihartAddressTopology>,
    /// Connected hart-pair graph strategies available to each generated
    /// program.  One is selected with the testcase RNG and recorded in the
    /// resulting plan. Empty is rejected for every multi-hart program.
    #[serde(default = "MultihartSequenceConfig::default_interaction_graphs")]
    pub interaction_graphs: Vec<MultihartInteractionGraph>,
    /// Typed memory-family relationships available to the pair planner.  The
    /// planner selects only scenarios that the already generated exact opcode
    /// streams can realize; it never substitutes a scenario outside this
    /// domain.  `AnyMemory` is an explicit catch-all, not an implicit fallback.
    #[serde(default = "MultihartSequenceConfig::default_memory_interaction_scenarios")]
    pub memory_interaction_scenarios: Vec<MultihartMemoryInteractionScenario>,
    /// Prefer store/store and atomic-writer relationships before read-only
    /// relationships when several configured scenarios are realizable.  This
    /// affects sampling order only and never enables an unconfigured scenario.
    #[serde(default = "MultihartSequenceConfig::default_prefer_writer_pressure")]
    pub prefer_writer_pressure: bool,
    /// Whether ordinary target-memory bytes are private to each hart at
    /// execution time.  When false, generated addresses in those streams
    /// refer to one shared memory window, so a peer store may change a load
    /// result between legal hart interleavings.  The harness supplies this
    /// mapping contract; the instruction generator uses it only to classify
    /// affected result registers for differential comparison.
    #[serde(default)]
    pub private_memory_per_hart: bool,
    /// Inclusive logical byte range reserved for private protocol objects.
    ///
    /// The ordinary memory-base range controls values loaded into a target's
    /// base register and may be narrowed by the testcase engine to focus
    /// random sampling.  Stateful protocols such as the fence handshake need
    /// a separate word that remains inside the complete testcase memory
    /// window.  The engine supplies this range after it knows `mem_size`;
    /// direct instruction-crate callers may leave it unset, in which case
    /// protocol builders retain their historical base-range behavior.
    #[serde(default)]
    pub protocol_memory_address_range: Option<(u64, u64)>,
    /// Optional N-hart same-address hotspot generation.  `None` disables it;
    /// a present but invalid or unrealizable request returns a structured
    /// error instead of shrinking the group or reusing a target slot.
    #[serde(default)]
    pub hotspot_config: Option<MultihartHotspotConfig>,
    /// Optional NTL+explicit-memory capsules paired with a plain access on a
    /// different hart.  The adapter preserves both original typed targets and
    /// proves that no executable instruction separates the hint from the
    /// local memory target.
    #[serde(default)]
    pub cross_hart_non_temporal_hint_config: Option<CrossHartNonTemporalHintConfig>,
    /// Optional bounded remote code-update protocols.  Each pair consumes two
    /// distinct original typed FENCE.I targets and requires the explicit
    /// writable/executable shared-text platform contract above.
    #[serde(default)]
    pub cross_hart_instruction_fetch_config: Option<CrossHartInstructionFetchConfig>,
    /// Optional bounded peer-JVT-entry rewrite protocols.  The original typed
    /// table jump and original typed XLEN-wide integer store are both retained.
    /// The adapter additionally requires exact Zicsr and Zifencei helper
    /// capabilities and the writable shared-text contract above.
    #[serde(default)]
    pub cross_hart_table_jump_config: Option<CrossHartTableJumpConfig>,
    /// Optional hart-private shadow-stack state isolation protocols.  Every
    /// original typed target is retained; helper push/pop operations only
    /// close its finite execution capsule and are serialized separately.
    #[serde(default)]
    pub cross_hart_shadow_stack_config: Option<CrossHartShadowStackConfig>,
    /// Optional stateful protocols that preserve an original typed `fence` or
    /// `fence.tso` target between publisher stores and pair it with an original
    /// typed load on another hart.
    #[serde(default)]
    pub cross_hart_fence_config: Option<CrossHartFenceConfig>,
    /// Optional bounded peer-PTE-write protocols covering every configured
    /// SFENCE/HFENCE/SINVAL target and operand scope.  The current execution
    /// context is explicitly inactive metadata, not an active shootdown.
    #[serde(default)]
    pub cross_hart_translation_fence_config: Option<CrossHartTranslationFenceConfig>,
    /// Optional active Sv32/Sv39 remap protocols.  This is separate from the
    /// inactive-PTE metadata matrix because it temporarily installs SATP and
    /// executes two supervisor-mode observations around a peer PTE store.
    #[serde(default)]
    pub cross_hart_active_satp_config: Option<CrossHartActiveSatpConfig>,
    /// Optional bounded WRS.STO protocols.  The family additionally requires
    /// explicit Zawrs and Zalrsc capabilities; neither extension is inferred.
    #[serde(default)]
    pub cross_hart_zawrs_config: Option<CrossHartZawrsConfig>,
    /// Optional stateful CBO/observer pairs.  Same-block planning requires an
    /// explicit cache-block-size platform contract.
    #[serde(default)]
    pub cross_hart_cmo_config: Option<CrossHartCmoConfig>,
    /// Optional vector-memory/byte-access pairs.  Only original unmasked
    /// vector targets are eligible; the explicit family adapter preserves the
    /// opcode/register operands and VTYPE while selecting VL=1, vstart=0, and
    /// a zero first index for indexed forms.
    #[serde(default)]
    pub cross_hart_vector_memory_config: Option<CrossHartVectorMemoryConfig>,
    /// Optional exact implicit-footprint Zcmp push/pop pairs.  Pop-return,
    /// table-jump, and implicit shadow-stack state require different execution
    /// contracts and are not substituted into this domain.
    #[serde(default)]
    pub cross_hart_stack_frame_config: Option<CrossHartStackFrameConfig>,
    /// Optional correlation of hart-local operand register numbers.  This can
    /// expose symmetric per-hart datapath bugs but is reported separately from
    /// shared-state interaction.
    #[serde(default = "MultihartSequenceConfig::default_correlated_register_slot_ratio")]
    pub correlated_register_slot_ratio: f64,
    /// Fraction of realized cross-hart memory pairs wrapped in a bounded
    /// two-sided rendezvous immediately before both targets.  The rendezvous
    /// raises the probability that the targets overlap in time without making
    /// either hart's forward progress depend on the other hart being present.
    #[serde(default = "MultihartSequenceConfig::default_coupled_target_rendezvous_ratio")]
    pub coupled_target_rendezvous_ratio: f64,
    #[serde(default)]
    /// Directed reservation-invalidation/progress scenarios. This and
    /// [`cross_hart_lr_sc_pair_count`](Self::cross_hart_lr_sc_pair_count) must
    /// either both be disabled or both be enabled.
    pub cross_hart_lr_sc_scenarios: Vec<CrossHartLrScScenario>,
    #[serde(default)]
    /// Exact number of LR/SC victim/writer pairs to construct.
    pub cross_hart_lr_sc_pair_count: usize,
    #[serde(default)]
    /// Platform reservation-set shape. Required for configured
    /// different-address-within-reservation-set scenarios.
    pub lr_sc_reservation_set_strategy: Option<LrScReservationSetStrategy>,
    /// Every generated polling/retry loop carries a local countdown from this
    /// inclusive domain.  Reaching zero exits the protocol capsule; it never
    /// creates an intentional infinite loop.
    #[serde(default = "MultihartSequenceConfig::default_poll_budget_range")]
    pub poll_budget_range: (u32, u32),
    /// Proof parameters for dynamically sizing LR/SC peer polling and the
    /// provider's final completion wait.  This is required whenever LR/SC
    /// pairs are enabled.  `None` preserves deserialization of legacy configs
    /// that did not request LR/SC protocols.
    #[serde(default)]
    pub lr_sc_progress_contract: Option<MultihartLrScProgressConfig>,
    /// Explicit finite launch/delay/epoch domain.  The selected values are
    /// copied into `MultihartSequencePlan::schedule` for replay.
    #[serde(default)]
    pub schedule_perturbation: MultihartSchedulePerturbationConfig,
}

impl MultihartSequenceConfig {
    /// Maximum supported hart count for one generated program.
    pub const MAX_HART_COUNT: u32 = 64;

    const fn default_interaction_slot_ratio() -> f64 {
        0.35
    }

    const fn default_shared_address_ratio() -> f64 {
        0.70
    }

    const fn default_independent_block_len_range() -> (usize, usize) {
        (4, 16)
    }

    const fn default_interaction_block_len_range() -> (usize, usize) {
        (2, 8)
    }

    const fn default_prefer_focused_sequences() -> bool {
        true
    }

    fn default_address_topologies() -> Vec<MultihartAddressTopology> {
        MultihartAddressTopology::ALL.to_vec()
    }

    fn default_interaction_graphs() -> Vec<MultihartInteractionGraph> {
        MultihartInteractionGraph::ALL.to_vec()
    }

    /// Opt-in graph domain for stress sweeps that need a disconnected
    /// control topology.  The ordinary `Default` configuration deliberately
    /// remains historical and connected.
    pub fn extended_interaction_graphs() -> Vec<MultihartInteractionGraph> {
        MultihartInteractionGraph::EXTENDED.to_vec()
    }

    fn default_memory_interaction_scenarios() -> Vec<MultihartMemoryInteractionScenario> {
        MultihartMemoryInteractionScenario::ALL.to_vec()
    }

    const fn default_prefer_writer_pressure() -> bool {
        true
    }

    const fn default_correlated_register_slot_ratio() -> f64 {
        0.10
    }

    const fn default_coupled_target_rendezvous_ratio() -> f64 {
        0.50
    }

    const fn default_poll_budget_range() -> (u32, u32) {
        (256, 4096)
    }

    /// Validate global probability/range domains and every enabled optional
    /// cross-hart family independently of a concrete hart count.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        for (field, value) in [
            ("interaction_slot_ratio", self.interaction_slot_ratio),
            ("shared_address_ratio", self.shared_address_ratio),
            (
                "correlated_register_slot_ratio",
                self.correlated_register_slot_ratio,
            ),
            (
                "coupled_target_rendezvous_ratio",
                self.coupled_target_rendezvous_ratio,
            ),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(RandomGenerationError::new(
                    "MultihartSequenceConfig",
                    format!("{field} must be finite and in [0, 1], got {value}"),
                ));
            }
        }
        if let Some((minimum, maximum)) = self.protocol_memory_address_range {
            if minimum > maximum {
                return Err(RandomGenerationError::new(
                    "MultihartSequenceConfig",
                    format!(
                        "protocol_memory_address_range must be ordered, got {minimum:#x}..={maximum:#x}"
                    ),
                ));
            }
        }
        for (field, (minimum, maximum)) in [
            (
                "independent_block_len_range",
                self.independent_block_len_range,
            ),
            (
                "interaction_block_len_range",
                self.interaction_block_len_range,
            ),
        ] {
            if minimum == 0 || minimum > maximum {
                return Err(RandomGenerationError::new(
                    "MultihartSequenceConfig",
                    format!(
                        "{field} must be a nonempty positive inclusive range, got {minimum}..={maximum}"
                    ),
                ));
            }
        }
        let memory_interactions_enabled = self
            .exact_interaction_pair_count
            .map_or(self.interaction_slot_ratio > 0.0, |count| count > 0);
        if memory_interactions_enabled && self.address_topologies.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "address_topologies is empty while generic memory interactions are enabled",
            ));
        }
        if self.interaction_graphs.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "interaction_graphs must contain at least one connected N-hart graph",
            ));
        }
        if memory_interactions_enabled && self.memory_interaction_scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "memory_interaction_scenarios is empty while generic memory interactions are enabled",
            ));
        }
        if let Some(hotspot) = &self.hotspot_config {
            hotspot.validate()?;
        }
        if let Some(non_temporal_hint) = &self.cross_hart_non_temporal_hint_config {
            non_temporal_hint.validate()?;
        }
        if let Some(instruction_fetch) = &self.cross_hart_instruction_fetch_config {
            instruction_fetch.validate()?;
        }
        if let Some(table_jump) = &self.cross_hart_table_jump_config {
            table_jump.validate()?;
        }
        if let Some(shadow_stack) = &self.cross_hart_shadow_stack_config {
            shadow_stack.validate()?;
        }
        if let Some(fence) = &self.cross_hart_fence_config {
            fence.validate()?;
        }
        if let Some(translation_fence) = &self.cross_hart_translation_fence_config {
            translation_fence.validate()?;
        }
        if let Some(active_satp) = &self.cross_hart_active_satp_config {
            active_satp.validate()?;
        }
        if let Some(zawrs) = &self.cross_hart_zawrs_config {
            zawrs.validate()?;
        }
        if let Some(cmo) = &self.cross_hart_cmo_config {
            cmo.validate()?;
        }
        if let Some(vector_memory) = &self.cross_hart_vector_memory_config {
            vector_memory.validate()?;
        }
        if let Some(stack_frame) = &self.cross_hart_stack_frame_config {
            stack_frame.validate()?;
        }
        let mut unique_graphs = std::collections::HashSet::new();
        if let Some(duplicate) = self
            .interaction_graphs
            .iter()
            .copied()
            .find(|graph| !unique_graphs.insert(*graph))
        {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!("interaction_graphs contains duplicate {duplicate:?}"),
            ));
        }
        let mut unique_topologies = std::collections::HashSet::new();
        if let Some(duplicate) = self
            .address_topologies
            .iter()
            .copied()
            .find(|topology| !unique_topologies.insert(*topology))
        {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!("address_topologies contains duplicate {duplicate:?}"),
            ));
        }
        let mut unique_scenarios = std::collections::HashSet::new();
        if let Some(duplicate) = self
            .memory_interaction_scenarios
            .iter()
            .copied()
            .find(|scenario| !unique_scenarios.insert(*scenario))
        {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!("memory_interaction_scenarios contains duplicate {duplicate:?}"),
            ));
        }
        if self.poll_budget_range.0 == 0 || self.poll_budget_range.0 > self.poll_budget_range.1 {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!(
                    "poll_budget_range must be a nonempty positive inclusive range, got {}..={} ",
                    self.poll_budget_range.0, self.poll_budget_range.1
                ),
            ));
        }
        self.schedule_perturbation.validate()?;
        if (self.cross_hart_lr_sc_pair_count == 0) != self.cross_hart_lr_sc_scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "cross_hart_lr_sc_pair_count and cross_hart_lr_sc_scenarios must either both be enabled or both be empty",
            ));
        }
        if self.cross_hart_lr_sc_pair_count != 0 && self.lr_sc_progress_contract.is_none() {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "cross-hart LR/SC protocols require an explicit lr_sc_progress_contract",
            ));
        }
        if let Some(progress) = self.lr_sc_progress_contract {
            progress.validate(self.poll_budget_range.1)?;
        }
        if self
            .cross_hart_lr_sc_scenarios
            .iter()
            .any(|scenario| scenario.writes_different_address_within_reservation_set())
            && !matches!(
                self.lr_sc_reservation_set_strategy,
                Some(LrScReservationSetStrategy::NaturallyAligned64Bytes)
                    | Some(LrScReservationSetStrategy::NaturallyAligned128Bytes)
            )
        {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                "different-address reservation scenarios require an explicit naturally aligned 64-byte or 128-byte reservation-set strategy",
            ));
        }
        Ok(())
    }

    /// Validate a concrete program hart count against the global `2..=64`
    /// limit and configured N-hart hotspot participant domains.
    pub fn validate_hart_count(&self, hart_count: u32) -> Result<(), RandomGenerationError> {
        if !(2..=Self::MAX_HART_COUNT).contains(&hart_count) {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!(
                    "hart_count must be in 2..={}, got {hart_count}",
                    Self::MAX_HART_COUNT
                ),
            ));
        }
        if hart_count % 2 != 0
            && self
                .interaction_graphs
                .iter()
                .any(|graph| graph.requires_even_hart_count())
        {
            return Err(RandomGenerationError::new(
                "MultihartSequenceConfig",
                format!(
                    "interaction_graphs contains an even-hart-only topology, but hart_count is {hart_count}; remove DisjointPairs or use an even hart count"
                ),
            ));
        }
        if let Some(hotspot) = &self.hotspot_config {
            let (_, maximum) = hotspot.participant_hart_count_range;
            if maximum > hart_count {
                return Err(RandomGenerationError::new(
                    "MultihartSequenceConfig",
                    format!(
                        "hotspot participant_hart_count_range {:?} exceeds hart_count {hart_count}; the configured domain is not clamped",
                        hotspot.participant_hart_count_range
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Default for MultihartSequenceConfig {
    fn default() -> Self {
        Self {
            interaction_slot_ratio: Self::default_interaction_slot_ratio(),
            exact_interaction_pair_count: None,
            shared_address_ratio: Self::default_shared_address_ratio(),
            independent_block_len_range: Self::default_independent_block_len_range(),
            interaction_block_len_range: Self::default_interaction_block_len_range(),
            prefer_focused_sequences: Self::default_prefer_focused_sequences(),
            address_topologies: Self::default_address_topologies(),
            interaction_graphs: Self::default_interaction_graphs(),
            memory_interaction_scenarios: Self::default_memory_interaction_scenarios(),
            prefer_writer_pressure: Self::default_prefer_writer_pressure(),
            private_memory_per_hart: false,
            protocol_memory_address_range: None,
            hotspot_config: None,
            cross_hart_non_temporal_hint_config: None,
            cross_hart_instruction_fetch_config: None,
            cross_hart_table_jump_config: None,
            cross_hart_shadow_stack_config: None,
            cross_hart_fence_config: None,
            cross_hart_translation_fence_config: None,
            cross_hart_active_satp_config: None,
            cross_hart_zawrs_config: None,
            cross_hart_cmo_config: None,
            cross_hart_vector_memory_config: None,
            cross_hart_stack_frame_config: None,
            correlated_register_slot_ratio: Self::default_correlated_register_slot_ratio(),
            coupled_target_rendezvous_ratio: Self::default_coupled_target_rendezvous_ratio(),
            cross_hart_lr_sc_scenarios: Vec::new(),
            cross_hart_lr_sc_pair_count: 0,
            lr_sc_reservation_set_strategy: None,
            poll_budget_range: Self::default_poll_budget_range(),
            lr_sc_progress_contract: None,
            schedule_perturbation: MultihartSchedulePerturbationConfig::default(),
        }
    }
}

/// Directed value relationships for AMO/CAS family generation.  These describe
/// a relationship between the initial memory value and typed source operands;
/// they are not anonymous constants and are filtered against the concrete
/// operation/width before selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AtomicValueScenario {
    /// Initialize memory/source so the operation exercises its zero identity.
    ZeroIdentity,
    /// Use an all-one operand/memory pattern at the selected operation width.
    AllOnes,
    /// Select values whose unsigned arithmetic wraps across the width boundary.
    UnsignedWraparound,
    /// Select a long run of low bits that propagates carry through the datapath.
    LongCarryPropagation,
    /// Compare or combine signed minimum with zero.
    SignedMinimumVsZero,
    /// Compare or combine signed maximum with negative one.
    SignedMaximumVsNegativeOne,
    /// Select high-bit values whose signed and unsigned ordering disagree.
    SignedUnsignedOrderDisagreement,
    /// Use equal typed source and initial-memory values.
    EqualOperands,
    /// Use bitwise complementary source and memory values.
    ComplementaryBits,
    /// Use non-symmetric byte sentinels to expose lane/endianness mistakes.
    ByteLaneSentinel,
    /// Configure CAS compare data to match the initial memory exactly.
    CasMatch,
    /// Configure a CAS mismatch differing in a low-order bit.
    CasMismatchLowBit,
    /// Configure a CAS mismatch differing in a high-order bit.
    CasMismatchHighBit,
    /// Use a reproducible, full-width high-entropy value.
    SeededHighEntropy,
    /// On RV64 word operations, use unrelated upper 32-bit noise that must not
    /// affect the architectural low-word result.
    Rv64WordHighBitsNoise,
}

impl AtomicValueScenario {
    /// Complete built-in AMO/CAS value-scenario domain.
    pub const ALL: [Self; 15] = [
        Self::ZeroIdentity,
        Self::AllOnes,
        Self::UnsignedWraparound,
        Self::LongCarryPropagation,
        Self::SignedMinimumVsZero,
        Self::SignedMaximumVsNegativeOne,
        Self::SignedUnsignedOrderDisagreement,
        Self::EqualOperands,
        Self::ComplementaryBits,
        Self::ByteLaneSentinel,
        Self::CasMatch,
        Self::CasMismatchLowBit,
        Self::CasMismatchHighBit,
        Self::SeededHighEntropy,
        Self::Rv64WordHighBitsNoise,
    ];
}

/// Register aliasing relationship applied to one generated AMO/CAS target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AtomicRegisterRelationship {
    /// Destination, data, and address operands use distinct nonzero registers.
    AllDistinct,
    /// Destination aliases the data source while address remains distinct.
    DestinationAliasesData,
    /// Destination aliases the address source while data remains distinct.
    DestinationAliasesAddress,
    /// Data aliases the address source while destination remains distinct.
    DataAliasesAddress,
    /// Discard the architectural result through `x0` when the opcode permits it.
    DestinationIsZero,
    /// Use `x0` as the data source when the opcode permits it.
    DataIsZero,
    /// Allocate the lowest legal configured registers for the target roles.
    LowestConfiguredRegisters,
    /// Allocate the highest legal configured registers for the target roles.
    HighestConfiguredRegisters,
}

impl AtomicRegisterRelationship {
    /// Complete built-in AMO/CAS register-relationship domain.
    pub const ALL: [Self; 8] = [
        Self::AllDistinct,
        Self::DestinationAliasesData,
        Self::DestinationAliasesAddress,
        Self::DataAliasesAddress,
        Self::DestinationIsZero,
        Self::DataIsZero,
        Self::LowestConfiguredRegisters,
        Self::HighestConfiguredRegisters,
    ];
}

/// Directed value and register domains for AMO/CAS execution capsules.
///
/// Each selected scenario is filtered against the concrete operation and
/// width. If none of the configured values is compatible, generation fails
/// instead of falling back to unrelated random operands.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtomicExecutionConfig {
    /// Initial-memory/source value relationships available to atomic targets.
    #[serde(default = "AtomicExecutionConfig::default_value_scenarios")]
    pub value_scenarios: Vec<AtomicValueScenario>,
    /// Physical integer-register relationships available to atomic targets.
    #[serde(default = "AtomicExecutionConfig::default_register_relationships")]
    pub register_relationships: Vec<AtomicRegisterRelationship>,
}

impl AtomicExecutionConfig {
    fn default_value_scenarios() -> Vec<AtomicValueScenario> {
        AtomicValueScenario::ALL.to_vec()
    }

    fn default_register_relationships() -> Vec<AtomicRegisterRelationship> {
        AtomicRegisterRelationship::ALL.to_vec()
    }
}

impl Default for AtomicExecutionConfig {
    fn default() -> Self {
        Self {
            value_scenarios: Self::default_value_scenarios(),
            register_relationships: Self::default_register_relationships(),
        }
    }
}

/// Platform contract required to execute Zcmt table-jump instructions safely.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TableJumpConfig {
    /// Whether software can program `jvt.BASE` and `jvt.MODE` on the target and an
    /// aligned address in the generated executable text is preserved by JVT's WARL
    /// transformation.
    ///
    /// The architecture permits an implementation to make JVT read-only. Sequence
    /// generation therefore refuses to emit `cm.jt`/`cm.jalt` unless this capability
    /// is explicitly enabled by the caller.
    #[serde(default = "TableJumpConfig::default_jvt_writable")]
    pub jvt_writable: bool,
}

impl TableJumpConfig {
    const fn default_jvt_writable() -> bool {
        false
    }
}

impl Default for TableJumpConfig {
    fn default() -> Self {
        Self {
            jvt_writable: Self::default_jvt_writable(),
        }
    }
}

/// Execution-environment contract required by privileged-return capsules.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PrivilegedReturnConfig {
    /// Whether generated code begins in M-mode and can execute Zicsr accesses to the
    /// machine/supervisor trap-state CSRs used by the MRET and SRET capsules.
    ///
    /// MRET and SRET do not formally imply Zicsr, and a generic instruction generator
    /// cannot infer the caller's initial privilege mode. Sequence generation therefore
    /// refuses to build these capsules unless the caller explicitly supplies this contract.
    #[serde(default = "PrivilegedReturnConfig::default_machine_mode_csr_access")]
    pub machine_mode_csr_access: bool,
    /// Whether generated code may construct a software-defined RNMI return context by
    /// reading/writing `mnstatus` and `mnepc` before executing MNRET.
    ///
    /// Smrnmi makes `mnstatus.MNPP` and `mnepc` software-writable, so a real external
    /// RNMI is not required to exercise MNRET. The capsule deliberately preserves the
    /// architectural sticky behavior of `mnstatus.NMIE`: if it was zero on entry, MNRET
    /// sets it to one and software cannot restore zero. This contract must only be enabled
    /// when the caller explicitly selected Smrnmi and Zicsr and execution begins in M-mode.
    #[serde(default = "PrivilegedReturnConfig::default_software_constructed_rnmi_context")]
    pub software_constructed_rnmi_context: bool,
    /// Whether an external Debug Module controller is available to execute DRET in genuine
    /// Debug Mode.
    ///
    /// The DRET capsule places an EBREAK immediately before the generated DRET and loads its
    /// local continuation in `x30`. A conforming controller must enable `dcsr.ebreakm`, detect
    /// that debug entry, atomically exchange `dpc` with `x30`, and redirect Debug Mode execution
    /// to the generated DRET. Ordinary M-mode execution cannot satisfy this contract because
    /// DRET and the debug CSRs are legal only in Debug Mode.
    #[serde(default = "PrivilegedReturnConfig::default_external_debug_mode")]
    pub external_debug_mode: bool,
}

impl PrivilegedReturnConfig {
    const fn default_machine_mode_csr_access() -> bool {
        false
    }

    const fn default_software_constructed_rnmi_context() -> bool {
        false
    }

    const fn default_external_debug_mode() -> bool {
        false
    }
}

impl Default for PrivilegedReturnConfig {
    fn default() -> Self {
        Self {
            machine_mode_csr_access: Self::default_machine_mode_csr_access(),
            software_constructed_rnmi_context: Self::default_software_constructed_rnmi_context(),
            external_debug_mode: Self::default_external_debug_mode(),
        }
    }
}

/// Execution-environment contract for instructions that may otherwise wait forever.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WaitConfig {
    /// Permit WFI and WRS.NTO capsules to enter S-mode with `mstatus.TW=1`.
    ///
    /// Under the privileged architecture, WFI and WRS.NTO executed below M-mode with
    /// TW set must either complete for an allowed reason or raise an Illegal Instruction
    /// exception after an implementation-specific bounded interval. Enabling this contract
    /// asserts that generated code begins in M-mode and that Sm, S, U, and Zicsr are all
    /// explicitly available. It is a runtime strategy, not an implied ISA dependency.
    #[serde(default = "WaitConfig::default_supervisor_tw_trap")]
    pub supervisor_tw_trap: bool,
    /// Whether PMP entry zero is implemented, unlocked, and may be borrowed by
    /// the bounded S-mode wait capsule.
    ///
    /// The capsule saves `pmpcfg0`/`pmpaddr0`, installs a temporary all-address
    /// NAPOT RWX mapping so the S-mode wait instruction can be fetched on
    /// platforms whose reset PMP policy denies unmatched accesses, and restores
    /// the exact prior values after returning to M-mode.  This is deliberately
    /// independent from `csr_execution_config.pmp_entries_unlocked`: enabling a
    /// private execution capsule must not expose PMP CSRs to ordinary random CSR
    /// generation.
    #[serde(default = "WaitConfig::default_supervisor_pmp_entry0_unlocked")]
    pub supervisor_pmp_entry0_unlocked: bool,
}

impl WaitConfig {
    const fn default_supervisor_tw_trap() -> bool {
        false
    }

    const fn default_supervisor_pmp_entry0_unlocked() -> bool {
        false
    }
}

impl Default for WaitConfig {
    fn default() -> Self {
        Self {
            supervisor_tw_trap: Self::default_supervisor_tw_trap(),
            supervisor_pmp_entry0_unlocked: Self::default_supervisor_pmp_entry0_unlocked(),
        }
    }
}

impl Default for MemoryAccessConfig {
    fn default() -> Self {
        Self {
            memory_base_address_range: (0x10000000, 0x20000000), // 默认内存地址范围
            memory_offset_immediate_range: (-1000, 1000),        // 默认访存偏移范围
            // Keep address bases outside both default operand/result domains.
            memory_base_register_number_ranges: RegisterSegments::single(5, 6),
            address_patterns: Vec::new(),
            cache_block_size_bytes: None,
        }
    }
}

/// Filters which CSR operands may be chosen during random generation.
///
/// Read this against a full CSR instruction such as `csrrw x10, mstatus, x11`.
/// These toggles decide which CSR names may appear in the `mstatus` position.
/// They do not control the separate floating-point status capture/restore
/// capsule, which is configured by `FloatingPointExecutionConfig`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsrSelectionConfig {
    /// Permit pure-read probes over every CSR address in the checked-in
    /// Unified DB CSR catalog. These entries are never selected for a write;
    /// unimplemented or inaccessible CSRs are expected to trap and resume.
    #[serde(default = "CsrSelectionConfig::default_catalog_read_probes_enabled")]
    pub catalog_read_probes_enabled: bool,
    /// Allow machine-level CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, mstatus, x11`.
    ///
    /// When this is enabled, names such as `mstatus`, `misa`, `mtvec`,
    /// `mepc`, and `mcause` may be chosen in place of `mstatus`.
    #[serde(default = "CsrSelectionConfig::default_machine_csr_operands_enabled")]
    pub machine_csr_operands_enabled: bool,
    /// Allow PMP configuration/address CSR operands.
    ///
    /// PMP is an optional privileged-architecture facility and its entries can
    /// be irreversibly locked until reset. It is therefore selected separately
    /// from ordinary machine CSRs and additionally requires
    /// `CsrExecutionConfig::pmp_entries_unlocked`.
    #[serde(default = "CsrSelectionConfig::default_pmp_csr_operands_enabled")]
    pub pmp_csr_operands_enabled: bool,
    /// Allow supervisor-level CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, satp, x11`.
    ///
    /// Typical examples include `satp`, `sstatus`, `sie`, `sip`, `stvec`, and
    /// `sepc`.
    #[serde(default = "CsrSelectionConfig::default_supervisor_csr_operands_enabled")]
    pub supervisor_csr_operands_enabled: bool,
    /// Allow the `Sscsrind` supervisor indirect-register selector (`siselect`)
    /// in generic CSR operand positions.
    ///
    /// This is deliberately separate from the broad Supervisor domain.  A
    /// caller enabling it asserts that the exact assembled ISA contains
    /// `Sscsrind`; only the selector itself is admitted.  Its `sireg*` data
    /// aliases remain excluded because their meaning depends on the selected,
    /// implementation-specific indirect register.
    #[serde(default = "CsrSelectionConfig::default_indirect_csr_operands_enabled")]
    pub indirect_csr_operands_enabled: bool,
    /// Allow hypervisor HS-level CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, hstatus, x11`.
    ///
    /// Typical examples include `hstatus`, `hedeleg`, `hideleg`, `hgatp`, and
    /// `henvcfg`.
    #[serde(default = "CsrSelectionConfig::default_hypervisor_csr_operands_enabled")]
    pub hypervisor_csr_operands_enabled: bool,
    /// Allow virtual supervisor CSR operands in the CSR slot of instructions
    /// such as `csrrw x10, vsstatus, x11`.
    ///
    /// Typical examples include `vsstatus`, `vsie`, `vsepc`, and `vsatp`.
    #[serde(default = "CsrSelectionConfig::default_virtual_supervisor_csr_operands_enabled")]
    pub virtual_supervisor_csr_operands_enabled: bool,
    /// Allow RNMI / Smrnmi CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, mnstatus, x11`.
    ///
    /// Typical examples include `mnstatus`, `mnscratch`, `mnepc`, and
    /// `mncause`.
    #[serde(default = "CsrSelectionConfig::default_rnmi_csr_operands_enabled")]
    pub rnmi_csr_operands_enabled: bool,
    /// Allow floating-point CSR operands in the CSR slot of instructions such
    /// as `csrrw x10, fflags, x11`.
    ///
    /// Typical examples include `fflags`, `frm`, and `fcsr`.
    #[serde(default = "CsrSelectionConfig::default_floating_csr_operands_enabled")]
    pub floating_csr_operands_enabled: bool,
    /// Allow vector CSR operands in the CSR slot of instructions such as
    /// `csrrw x10, vtype, x11`.
    ///
    /// Typical examples include `vtype`, `vl`, `vstart`, `vxrm`, `vxsat`, and
    /// `vlenb`.
    #[serde(default = "CsrSelectionConfig::default_vector_csr_operands_enabled")]
    pub vector_csr_operands_enabled: bool,
    /// Allow debug CSR operands in the CSR slot of instructions such as
    /// `csrrw x10, dcsr, x11`.
    ///
    /// Typical examples include `dcsr`, `dpc`, `dscratch0`, and `dscratch1`.
    #[serde(default = "CsrSelectionConfig::default_debug_csr_operands_enabled")]
    pub debug_csr_operands_enabled: bool,
    /// Allow the Zcmt `jvt` CSR in generic CSR operand positions.
    #[serde(default = "CsrSelectionConfig::default_table_jump_csr_operands_enabled")]
    pub table_jump_csr_operands_enabled: bool,
    /// Names of ISA extensions whose CSR definitions the sampler may admit.
    ///
    /// A domain-enabled CSR is selected only when at least one of its
    /// `defined_by_extensions` names appears here. An empty set disables the
    /// gate entirely (every domain-enabled CSR is admissible), preserving the
    /// legacy behavior of callers that do not derive this set. The names use
    /// the PascalCase extension spelling from the checked-in CSR catalog, e.g.
    /// `"Sm"`, `"S"`, `"Zicntr"`, `"Zihpm"`.
    #[serde(default = "CsrSelectionConfig::default_enabled_defining_extensions")]
    pub enabled_defining_extensions: Vec<String>,
    /// CSR assembly names that the selected provider does not implement even
    /// though the architectural domain and defining extension are present.
    /// Names are compared case-insensitively and use canonical assembly
    /// spelling. This keeps the generic domain enabled for the rest of the
    /// machine CSR surface.
    #[serde(default)]
    pub unsupported_csr_names: Vec<String>,
}

impl CsrSelectionConfig {
    const fn default_catalog_read_probes_enabled() -> bool {
        false
    }

    const fn default_machine_csr_operands_enabled() -> bool {
        false
    }

    const fn default_pmp_csr_operands_enabled() -> bool {
        false
    }

    const fn default_supervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_indirect_csr_operands_enabled() -> bool {
        false
    }

    const fn default_hypervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_virtual_supervisor_csr_operands_enabled() -> bool {
        false
    }

    const fn default_rnmi_csr_operands_enabled() -> bool {
        false
    }

    const fn default_floating_csr_operands_enabled() -> bool {
        false
    }

    const fn default_vector_csr_operands_enabled() -> bool {
        false
    }

    const fn default_debug_csr_operands_enabled() -> bool {
        false
    }

    const fn default_table_jump_csr_operands_enabled() -> bool {
        false
    }

    const fn default_enabled_defining_extensions() -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn csr_name_supported(&self, name: &str) -> bool {
        !self
            .unsupported_csr_names
            .iter()
            .any(|unsupported| unsupported.eq_ignore_ascii_case(name))
    }
}

impl Default for CsrSelectionConfig {
    fn default() -> Self {
        Self {
            catalog_read_probes_enabled: Self::default_catalog_read_probes_enabled(),
            machine_csr_operands_enabled: Self::default_machine_csr_operands_enabled(),
            pmp_csr_operands_enabled: Self::default_pmp_csr_operands_enabled(),
            supervisor_csr_operands_enabled: Self::default_supervisor_csr_operands_enabled(),
            indirect_csr_operands_enabled: Self::default_indirect_csr_operands_enabled(),
            hypervisor_csr_operands_enabled: Self::default_hypervisor_csr_operands_enabled(),
            virtual_supervisor_csr_operands_enabled:
                Self::default_virtual_supervisor_csr_operands_enabled(),
            rnmi_csr_operands_enabled: Self::default_rnmi_csr_operands_enabled(),
            floating_csr_operands_enabled: Self::default_floating_csr_operands_enabled(),
            vector_csr_operands_enabled: Self::default_vector_csr_operands_enabled(),
            debug_csr_operands_enabled: Self::default_debug_csr_operands_enabled(),
            table_jump_csr_operands_enabled: Self::default_table_jump_csr_operands_enabled(),
            enabled_defining_extensions: Self::default_enabled_defining_extensions(),
            unsupported_csr_names: Vec::new(),
        }
    }
}

/// Execution-environment contract for generic Zicsr instruction sequences.
///
/// Selecting a CSR name and being able to execute an access to it are separate
/// concerns. `CsrSelectionConfig` describes the former. This structure makes
/// the latter explicit so sequence generation never assumes a privilege mode,
/// enabled extension state, writable PMP reset state, or disposable scratch
/// registers on the caller's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CsrAccessScenario {
    /// CSRRS/CSRRC and their immediate forms use a zero source, making the
    /// instruction a pure architectural read. Swap forms are not compatible
    /// with this scenario because CSRRW/CSRRWI always attempt a write.
    PureRead,
    /// Exercise the instruction's architectural write behavior. Set/clear
    /// forms receive a nonzero source; swap forms may still deliberately write
    /// zero when the selected value pattern requests it.
    Write,
}

impl CsrAccessScenario {
    /// Complete generic CSR access-mode domain.
    pub const ALL: [Self; 2] = [Self::PureRead, Self::Write];
}

/// Directed source-value classes for generic CSR writes.
///
/// These are interpreted through the selected CSR's typed field model. For
/// example, `ALL_WRITABLE_BITS` never sets the irreversible PMP L bit, and a
/// MISA value always retains a base ISA so the restoration instruction remains
/// decodable. `WARL_COERCION_PROBE` is kept out of the default domain and must
/// be explicitly authorized because its purpose is to present a reserved or
/// unsupported field encoding and observe the architectural readback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CsrValuePattern {
    /// Write zero to every writable field.
    Zero,
    /// Set every modeled writable bit while preserving reserved and
    /// irreversible bits such as PMP.L.
    AllWritableBits,
    /// Set one legal writable bit at a time.
    WalkingOne,
    /// Clear one legal writable bit from an otherwise set legal value.
    WalkingZero,
    /// Use a legal alternating `0x55...`-shaped writable-bit pattern.
    AlternatingBitsLow,
    /// Use a legal alternating `0xaa...`-shaped writable-bit pattern.
    AlternatingBitsHigh,
    /// Select the lowest legal boundary of a typed CSR field.
    LeastFieldBoundary,
    /// Select the greatest legal boundary of a typed CSR field.
    GreatestFieldBoundary,
    /// Exercise the most significant writable XLEN bit when modeled as legal.
    XlenMostSignificantBit,
    /// Produce a seeded reproducible value from the modeled legal field domain.
    SeededLegal,
    /// Intentionally present a reserved or unsupported field encoding and
    /// capture the WARL-coerced readback. Requires
    /// [`CsrExecutionConfig::intentional_warl_coercion`].
    WarlCoercionProbe,
}

impl CsrValuePattern {
    /// All value patterns, including intentional WARL-coercion probes.
    pub const ALL: [Self; 11] = [
        Self::Zero,
        Self::AllWritableBits,
        Self::WalkingOne,
        Self::WalkingZero,
        Self::AlternatingBitsLow,
        Self::AlternatingBitsHigh,
        Self::LeastFieldBoundary,
        Self::GreatestFieldBoundary,
        Self::XlenMostSignificantBit,
        Self::SeededLegal,
        Self::WarlCoercionProbe,
    ];

    /// Default legal-value domain, excluding intentional coercion probes.
    pub const SAFE: [Self; 10] = [
        Self::Zero,
        Self::AllWritableBits,
        Self::WalkingOne,
        Self::WalkingZero,
        Self::AlternatingBitsLow,
        Self::AlternatingBitsHigh,
        Self::LeastFieldBoundary,
        Self::GreatestFieldBoundary,
        Self::XlenMostSignificantBit,
        Self::SeededLegal,
    ];
}

/// Runtime authorization and state-restoration policy for generated CSR accesses.
///
/// Use this together with [`CsrSelectionConfig`]: selection chooses the CSR
/// operand name; execution policy decides whether the selected access is legal
/// in the harness and how writable state is recovered. Enabling a candidate
/// domain without its required execution capability produces a structured
/// error when that candidate is requested.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsrExecutionConfig {
    /// Generated code starts in M-mode and may use `mstatus`/`mie` to close the
    /// asynchronous-interrupt window around a CSR write.
    #[serde(default = "CsrExecutionConfig::default_machine_mode_access")]
    pub machine_mode_access: bool,
    /// `mstatus.MIE` and every bit of `mie` are zero when a generic CSR
    /// capsule begins.
    ///
    /// The default execution harness establishes this state before generated
    /// instructions run. Declaring it lets CSR capsules close the interrupt
    /// window with `rd=x0`, so implementation-dependent `mstatus`/`mie` values
    /// never escape into ordinary comparable registers. Callers that cannot
    /// provide this invariant must set this to `false` and reserve at least
    /// three record-only integer registers: one for the target CSR and two for
    /// the incoming `mstatus` and `mie` values.
    #[serde(default = "CsrExecutionConfig::default_machine_interrupts_initially_disabled")]
    pub machine_interrupts_initially_disabled: bool,
    /// Generic CSR instructions are executed in Debug Mode, rather than merely
    /// on a target that implements the external debug architecture.
    ///
    /// This is deliberately distinct from
    /// `PrivilegedReturnConfig::external_debug_mode`: a controller that enters
    /// Debug Mode only for a DRET capsule does not make arbitrary surrounding
    /// Zicsr instructions legal Debug-Mode accesses.
    #[serde(default = "CsrExecutionConfig::default_debug_mode_access")]
    pub debug_mode_access: bool,
    /// Floating-point architectural state is enabled (for example, `mstatus.FS`
    /// is not Off) while generic floating-point CSR accesses execute.
    #[serde(default = "CsrExecutionConfig::default_floating_state_enabled")]
    pub floating_state_enabled: bool,
    /// Vector architectural state is enabled (for example, `mstatus.VS` is not
    /// Off) while generic vector CSR accesses execute.
    #[serde(default = "CsrExecutionConfig::default_vector_state_enabled")]
    pub vector_state_enabled: bool,
    /// Permit sequence generation to save a writable CSR, execute the generated
    /// instruction, and restore the CSR before continuing.
    ///
    /// When false, any generated writable CSR access is rejected instead of
    /// being emitted without a recovery strategy.
    #[serde(default = "CsrExecutionConfig::default_linearize_writes")]
    pub linearize_writes: bool,
    /// The selected PMP entries begin unlocked, so writes with `L=0` actually
    /// exercise their WARL state and remain restorable within the sequence.
    #[serde(default = "CsrExecutionConfig::default_pmp_entries_unlocked")]
    pub pmp_entries_unlocked: bool,
    /// Request testing of CSR state that can redirect later execution: ISA
    /// enablement (`misa`), trap vectors, exception PCs, delegation, page
    /// translation roots, PMP, Debug/RNMI state, and jump-table bases.
    ///
    /// Saving and restoring such a CSR is not by itself enough to make an
    /// arbitrary value safe: an intervening synchronous trap could use the
    /// temporary trap vector, a translation write could affect following
    /// instruction/data accesses, and `misa` can change decode availability.
    /// These CSRs therefore require a dedicated capsule with valid handler,
    /// address-space, and post-write execution contracts. This opt-in is not
    /// a generic bypass: until a typed capsule consumes it, generation returns
    /// a structured error for an explicit control-CSR target and never adds
    /// the target to the generic random candidate set. Generic catalog
    /// generation defaults to `false` so an exit-only run cannot accidentally
    /// manufacture a control-flow failure merely by selecting a random CSR.
    #[serde(default = "CsrExecutionConfig::default_execution_control_writes")]
    pub execution_control_writes: bool,
    /// Access modes selected for set/clear CSR instructions. Read-only CSR
    /// addresses require `PURE_READ`; a caller that omits it receives a
    /// structured generation error instead of a substituted CSR address.
    #[serde(default = "CsrExecutionConfig::default_access_scenarios")]
    pub access_scenarios: Vec<CsrAccessScenario>,
    /// Directed source-value classes for writable CSR accesses.
    #[serde(default = "CsrExecutionConfig::default_write_value_patterns")]
    pub write_value_patterns: Vec<CsrValuePattern>,
    /// Explicitly permit `WARL_COERCION_PROBE` values. This is separate from
    /// selecting the pattern so serialized configurations cannot accidentally
    /// turn a normal legal-value run into an intentional coercion run.
    #[serde(default = "CsrExecutionConfig::default_intentional_warl_coercion")]
    pub intentional_warl_coercion: bool,
    /// Atomically capture the post-target CSR value while restoring the saved
    /// ambient value. Every CSR write returns its incoming ambient value, so
    /// both that result and the post-write readback remain in the target's
    /// dedicated record-only destination. The same register is the private
    /// restore carrier for that CSR. The capture provides Spike/DUT readback
    /// evidence for WARL/WLRL/sticky behavior without extending the hazardous
    /// state window.
    #[serde(default = "CsrExecutionConfig::default_capture_write_readback")]
    pub capture_write_readback: bool,
    /// Before a pure read of a writable, non-dynamic CSR, install one typed
    /// legal value and restore the incoming state after the target.  This lets
    /// every CPU begin the read from the same architectural CSR state.
    #[serde(default = "CsrExecutionConfig::default_seed_comparable_pure_reads")]
    pub seed_comparable_pure_reads: bool,
}

impl CsrExecutionConfig {
    const fn default_machine_mode_access() -> bool {
        false
    }

    const fn default_machine_interrupts_initially_disabled() -> bool {
        true
    }

    const fn default_debug_mode_access() -> bool {
        false
    }

    const fn default_floating_state_enabled() -> bool {
        false
    }

    const fn default_vector_state_enabled() -> bool {
        false
    }

    const fn default_linearize_writes() -> bool {
        false
    }

    const fn default_pmp_entries_unlocked() -> bool {
        false
    }

    const fn default_execution_control_writes() -> bool {
        false
    }

    fn default_access_scenarios() -> Vec<CsrAccessScenario> {
        CsrAccessScenario::ALL.to_vec()
    }

    fn default_write_value_patterns() -> Vec<CsrValuePattern> {
        CsrValuePattern::SAFE.to_vec()
    }

    const fn default_intentional_warl_coercion() -> bool {
        false
    }

    const fn default_capture_write_readback() -> bool {
        true
    }

    const fn default_seed_comparable_pure_reads() -> bool {
        false
    }
}

impl Default for CsrExecutionConfig {
    fn default() -> Self {
        Self {
            machine_mode_access: Self::default_machine_mode_access(),
            machine_interrupts_initially_disabled:
                Self::default_machine_interrupts_initially_disabled(),
            debug_mode_access: Self::default_debug_mode_access(),
            floating_state_enabled: Self::default_floating_state_enabled(),
            vector_state_enabled: Self::default_vector_state_enabled(),
            linearize_writes: Self::default_linearize_writes(),
            pmp_entries_unlocked: Self::default_pmp_entries_unlocked(),
            execution_control_writes: Self::default_execution_control_writes(),
            access_scenarios: Self::default_access_scenarios(),
            write_value_patterns: Self::default_write_value_patterns(),
            intentional_warl_coercion: Self::default_intentional_warl_coercion(),
            capture_write_readback: Self::default_capture_write_readback(),
            seed_comparable_pure_reads: Self::default_seed_comparable_pure_reads(),
        }
    }
}

/// Generic scalar integer raw-value classes used by typed numeric samplers.
///
/// Family adapters can replace these independent values with correlated operands, while generic
/// instructions still receive reproducible architectural boundaries instead of depending on
/// astronomically unlikely uniform-random hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScalarIntegerValuePattern {
    /// All bits clear.
    Zero,
    /// Numeric value one.
    One,
    /// Two's-complement negative one at the operand width.
    NegativeOne,
    /// Every bit set; equivalent to negative one for signed consumers and the
    /// unsigned maximum for unsigned consumers.
    AllOnes,
    /// Most-negative two's-complement value.
    SignedMinimum,
    /// Most-positive two's-complement value.
    SignedMaximum,
    /// Values immediately adjacent to signed minimum and maximum.
    SignedBoundaryNeighbors,
    /// Only bit zero is set.
    LeastSignificantOne,
    /// Only the highest operand bit is set.
    MostSignificantOne,
    /// Alternating bits beginning with bit zero set.
    AlternatingBitsLow,
    /// Alternating bits beginning with bit one set.
    AlternatingBitsHigh,
    /// A small number of separated one bits.
    SparseBits,
    /// Mostly one bits with a small number of separated zeros.
    DenseBits,
    /// Values immediately below, at, and above powers of two that fit the operand domain.
    PowerOfTwoNeighborhood,
    /// Small positive and negative magnitudes that expose short carry, borrow, and sign paths.
    SmallSignedMagnitudes,
    /// Values around 7/8-bit and 8/9-bit boundaries, including 0x7f, 0x80, 0xff, and 0x100.
    ByteBoundaryNeighborhood,
    /// Values around 15/16-bit and 16/17-bit boundaries.
    HalfwordBoundaryNeighborhood,
    /// Values around 31/32-bit and, on RV64, 32/33-bit boundaries.
    WordBoundaryNeighborhood,
    /// Negative byte, halfword, and word values sign-extended across the architectural width.
    SignExtendedNarrow,
    /// Byte, halfword, and word sign-bit/all-one values kept zero-extended.
    ZeroExtendedNarrow,
    /// Long internal runs of ones or zeros that force multi-stage carry/borrow propagation.
    CarryPropagation,
    /// Exactly one set bit, with the position selected from the complete operand width.
    WalkingOne,
    /// Exactly one clear bit, with the position selected from the complete operand width.
    WalkingZero,
    /// Non-symmetric byte/lane sentinels that expose endian, shuffle, and truncation mistakes.
    ByteLaneSentinel,
    /// A full-width reproducible random bit pattern.
    SeededHighEntropy,
    /// RV64 value with meaningful low-word sign boundaries and unrelated nonzero upper bits.
    Rv64LowWordWithHighWordNoise,
}

impl ScalarIntegerValuePattern {
    /// Complete built-in generic scalar integer value domain.
    pub const ALL: [Self; 26] = [
        Self::Zero,
        Self::One,
        Self::NegativeOne,
        Self::AllOnes,
        Self::SignedMinimum,
        Self::SignedMaximum,
        Self::SignedBoundaryNeighbors,
        Self::LeastSignificantOne,
        Self::MostSignificantOne,
        Self::AlternatingBitsLow,
        Self::AlternatingBitsHigh,
        Self::SparseBits,
        Self::DenseBits,
        Self::PowerOfTwoNeighborhood,
        Self::SmallSignedMagnitudes,
        Self::ByteBoundaryNeighborhood,
        Self::HalfwordBoundaryNeighborhood,
        Self::WordBoundaryNeighborhood,
        Self::SignExtendedNarrow,
        Self::ZeroExtendedNarrow,
        Self::CarryPropagation,
        Self::WalkingOne,
        Self::WalkingZero,
        Self::ByteLaneSentinel,
        Self::SeededHighEntropy,
        Self::Rv64LowWordWithHighWordNoise,
    ];

    /// Stable machine-readable name shared by generated reports and configuration files.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "ZERO",
            Self::One => "ONE",
            Self::NegativeOne => "NEGATIVE_ONE",
            Self::AllOnes => "ALL_ONES",
            Self::SignedMinimum => "SIGNED_MINIMUM",
            Self::SignedMaximum => "SIGNED_MAXIMUM",
            Self::SignedBoundaryNeighbors => "SIGNED_BOUNDARY_NEIGHBORS",
            Self::LeastSignificantOne => "LEAST_SIGNIFICANT_ONE",
            Self::MostSignificantOne => "MOST_SIGNIFICANT_ONE",
            Self::AlternatingBitsLow => "ALTERNATING_BITS_LOW",
            Self::AlternatingBitsHigh => "ALTERNATING_BITS_HIGH",
            Self::SparseBits => "SPARSE_BITS",
            Self::DenseBits => "DENSE_BITS",
            Self::PowerOfTwoNeighborhood => "POWER_OF_TWO_NEIGHBORHOOD",
            Self::SmallSignedMagnitudes => "SMALL_SIGNED_MAGNITUDES",
            Self::ByteBoundaryNeighborhood => "BYTE_BOUNDARY_NEIGHBORHOOD",
            Self::HalfwordBoundaryNeighborhood => "HALFWORD_BOUNDARY_NEIGHBORHOOD",
            Self::WordBoundaryNeighborhood => "WORD_BOUNDARY_NEIGHBORHOOD",
            Self::SignExtendedNarrow => "SIGN_EXTENDED_NARROW",
            Self::ZeroExtendedNarrow => "ZERO_EXTENDED_NARROW",
            Self::CarryPropagation => "CARRY_PROPAGATION",
            Self::WalkingOne => "WALKING_ONE",
            Self::WalkingZero => "WALKING_ZERO",
            Self::ByteLaneSentinel => "BYTE_LANE_SENTINEL",
            Self::SeededHighEntropy => "SEEDED_HIGH_ENTROPY",
            Self::Rv64LowWordWithHighWordNoise => "RV64_LOW_WORD_WITH_HIGH_WORD_NOISE",
        }
    }
}

/// Directed operand relationships for scalar integer divide and remainder instructions.
///
/// These scenarios describe architectural input values, not expected exceptions: RISC-V
/// division by zero and signed overflow have defined non-trapping results. A configured scenario
/// that is incompatible with the selected instruction is rejected when no other compatible
/// scenario remains; sequence generation never substitutes an ordinary random pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerDivisionScenario {
    /// `0 / 3`: zero dividend with a nonzero divisor.
    ZeroDividend,
    /// A high-entropy nonzero dividend divided by zero.
    ZeroDivisor,
    /// Both operands are the same nonzero value and deliberately use one physical source register.
    EqualNonzero,
    /// `2 / 3`: quotient zero with a nonzero remainder.
    DividendLessThanDivisor,
    /// A nontrivial dividend divided by one, exercising the exact identity path.
    UnitDivisor,
    /// A signed non-minimum dividend divided by -1 without taking the overflow special case.
    NegativeOneDivisor,
    /// A nontrivial exact multiple whose quotient is neither zero nor one.
    ExactMultiple,
    /// A nontrivial division whose architectural remainder is small and nonzero.
    NonzeroRemainder,
    /// Signed operands with opposite signs and a nontrivial quotient/remainder.
    OppositeSigns,
    /// Signed `INT_MIN / -1`, the architecturally defined overflow case.
    SignedOverflow,
    /// Signed `INT_MAX / INT_MIN`, exercising opposite signed extremes.
    SignedExtremes,
    /// Unsigned `UINT_MAX / 2^(N-1)`, exercising the top unsigned range.
    UnsignedExtremes,
    /// Alternating-bit dividend divided by three.
    AlternatingBits,
    /// RV64 word operations with nontrivial upper 32 bits that the instruction must ignore.
    WordHighBitsNoise,
}

/// Directed operand relationships for scalar integer add/subtract instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerAddSubScenario {
    /// `value op 0`, exercising the additive/subtractive identity.
    ZeroIdentity,
    /// Both sources use one physical register containing the same nonzero value.
    EqualNonzero,
    /// `UINT_MAX + 1`, producing an unsigned carry out and a wrapped zero result.
    UnsignedCarryOut,
    /// `0 - 1`, producing an unsigned borrow and a wrapped maximum result.
    UnsignedBorrow,
    /// A near-boundary operation that produces neither carry nor borrow.
    NoCarryOrBorrow,
    /// Propagate a carry through a long internal run of low-order ones without wrapping XLEN.
    LongCarryPropagation,
    /// Propagate a borrow through a long internal run of low-order zeros without wrapping XLEN.
    LongBorrowPropagation,
    /// Combine opposite signed extrema to produce all ones through distinct add/sub datapaths.
    SignBitTransition,
    /// Select operands that cancel exactly to zero.
    CancellationToZero,
    /// Positive signed overflow (`INT_MAX + 1` or `INT_MAX - (-1)`).
    SignedPositiveOverflow,
    /// Negative signed overflow (`INT_MIN + (-1)` or `INT_MIN - 1`).
    SignedNegativeOverflow,
    /// Alternating-bit sources whose sum is all ones.
    AlternatingBits,
    /// RV64 W operation with unrelated upper halves that must not affect the low-word result.
    WordHighBitsNoise,
}

/// Directed operand relationships for scalar signed/unsigned less-than instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerComparisonScenario {
    /// Equal nonzero operands deliberately alias one physical source register.
    EqualNonzero,
    /// `0 < 1`, true under both signed and unsigned interpretations.
    LowAscending,
    /// `1 < 0`, false under both signed and unsigned interpretations.
    LowDescending,
    /// `INT_MIN < 0`: true signed, false unsigned.
    SignBitVsZero,
    /// `0 < INT_MIN`: false signed, true unsigned.
    ZeroVsSignBit,
    /// `INT_MAX < INT_MIN`: false signed, true unsigned.
    SignedMaxVsSignedMin,
    /// `INT_MIN < INT_MAX`: true signed, false unsigned.
    SignedMinVsSignedMax,
    /// Alternating high-bit-set versus high-bit-clear sources.
    AlternatingBits,
}

/// Directed operands for low-half, high-half, and RV64 word multiplication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerMultiplyScenario {
    /// One zero source and one high-entropy source.
    ZeroProduct,
    /// Multiplication by one.
    OneIdentity,
    /// Equal nonzero operands deliberately alias one physical source register.
    EqualNonzero,
    /// `2^(N-1) * 2`, forcing information across the low/high-half boundary.
    PowerOfTwoCrossTerm,
    /// Signed `INT_MIN * -1`, whose full mathematical result is `2^(N-1)`.
    SignedMinTimesNegativeOne,
    /// Signed `INT_MIN * INT_MIN`, producing a single high-half bit.
    SignedMinSquared,
    /// Signed `-1` multiplied by unsigned `UINT_MAX` for MULHSU.
    SignedNegativeTimesUnsignedMax,
    /// Unsigned `UINT_MAX * UINT_MAX`, whose high half is `UINT_MAX - 1`.
    UnsignedMaxSquared,
    /// Alternating-bit sources for dense cross terms.
    AlternatingBits,
    /// RV64 MULW with unrelated upper halves that must not affect the low-word product.
    WordHighBitsNoise,
}

/// Directed operands for register-register shifts, rotates, and Zbs
/// single-bit operations with a register-provided index.
///
/// RISC-V masks a register shift amount to five bits for 32-bit operations and
/// six bits for 64-bit operations. The scenarios at and above the architectural
/// operand width deliberately verify that masking rule; they are not invalid
/// inputs and must not be clamped by the generator before reaching the target
/// instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerShiftScenario {
    /// Amount/index zero. Shifts and rotates preserve a dense input; Zbs
    /// operations use an operation-specific source that exposes bit zero.
    ZeroAmountIdentity,
    /// Amount/index one with an operation-specific source exposing the boundary.
    OneBitBoundary,
    /// Use `XLEN-1` or 31 for a word operation, the largest effective amount.
    MaximumEffectiveAmount,
    /// Use an amount equal to the operand width; hardware must mask it to zero.
    MaskedWidthAmount,
    /// Use width plus one; hardware must mask it to one.
    MaskedWidthPlusOne,
    /// Use an all-ones XLEN value as the amount, masking to the maximum amount.
    AllOnesAmount,
    /// Both sources deliberately alias one physical register containing three.
    EqualNonzero,
    /// RV64 word operation with nontrivial upper halves in both data and amount.
    WordHighBitsNoise,
}

/// Directed source-value and encoded-index scenarios for instructions whose
/// catalog operand kind is `ShiftAmount`.
///
/// Unlike register shifts, an immediate shift amount cannot encode the
/// architectural width or width plus one. The boundary domain is therefore
/// zero through `width-1`; compressed encodings that reserve zero reject the
/// zero scenario instead of substituting one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerShamtScenario {
    /// Encoded shamt zero with a dense source value; reserved compressed forms reject it.
    ZeroAmountIdentity,
    /// Encoded shamt one with both the source sign bit and bit zero set.
    OneBitBoundary,
    /// Encoded shamt equal to half the operation width.
    MidpointAmount,
    /// Largest encodable/effective amount, `width-1`.
    MaximumAmount,
    /// Dense alternating source bits with a nontrivial non-boundary amount.
    AlternatingBits,
    /// RV64 W and SLLI.UW source with unrelated upper 32-bit noise.
    WordHighBitsNoise,
}

/// Exact source/destination relationship for immediate shifts, rotates, and
/// single-bit-index operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerShamtRegisterScenario {
    /// Source and destination use different nonzero physical registers.
    DistinctSourceDestination,
    /// Destination overwrites the same physical register read as the source.
    SourceAliasesDestination,
}

/// Directed value relationships for plain two-source logical, address-generation,
/// min/max, carry-less multiply, and conditional-zero instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerBitManipScenario {
    /// Operation-specific zero boundary or identity/annihilator case.
    ZeroBoundary,
    /// Operation-specific all-ones boundary or identity/annihilator case.
    OnesBoundary,
    /// Distinct dense alternating inputs.
    AlternatingBits,
    /// Both sources contain three, permitting explicit physical source aliasing.
    EqualNonzero,
    /// Signed minimum versus signed maximum; only signed min/max operations accept it.
    SignedExtremes,
    /// Unsigned maximum versus zero; only unsigned min/max operations accept it.
    UnsignedExtremes,
    /// A carry-less product with nonzero terms on both sides of the XLEN split.
    CarrylessCrossHalf,
    /// Conditional-zero predicate source is exactly zero.
    ConditionalZero,
    /// Conditional-zero predicate source is nonzero.
    ConditionalNonzero,
    /// RV64 `.uw` source has unrelated upper 32-bit noise.
    WordHighBitsNoise,
}

/// Exact physical-register relationship for directed two-source integer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerBitManipRegisterScenario {
    /// `xs1`, `xs2`, and `xd` are three distinct nonzero registers.
    AllDistinct,
    /// `xd` overwrites the same physical register read as `xs1`.
    DestinationAliasesSource1,
    /// `xd` overwrites the same physical register read as `xs2`.
    DestinationAliasesSource2,
    /// Equal-valued sources share one register while `xd` remains distinct.
    SourcesAliasDestinationDistinct,
    /// Equal-valued `xs1`, `xs2`, and `xd` all use one physical register.
    AllAlias,
    /// A zero-valued `xs1` is the architectural `x0`; other operands are distinct.
    Source1IsZeroRegister,
    /// A zero-valued `xs2` is the architectural `x0`; other operands are distinct.
    Source2IsZeroRegister,
}

/// Directed source values for unary Zbb/Zbkb count, extension, and permutation operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerUnaryBitManipScenario {
    /// All source bits are zero. Count operations return their operand width.
    Zero,
    /// All source bits are one. Count and permutation results exercise their opposite boundary.
    AllOnes,
    /// Only source bit zero is set.
    LeastSignificantOne,
    /// Only the most-significant bit of the architectural operand width is set.
    MostSignificantOne,
    /// Dense alternating source bits expose misplaced lanes and permutation direction errors.
    AlternatingBits,
    /// A mix of zero and nonzero, sparse and dense bytes for byte-granular operations.
    SparseBytes,
    /// The selected byte/halfword has its largest nonnegative signed value with noisy upper bits.
    PositiveExtensionBoundary,
    /// The selected byte/halfword is the smallest negative signed value with noisy upper bits.
    NegativeExtensionBoundary,
    /// RV64 word-count operations receive unrelated nonzero upper 32-bit data.
    WordHighBitsNoise,
    /// RV32 zip/unzip receive distinct low/high halves and odd/even bit streams.
    InterleaveHalves,
}

/// Exact source/destination relationship for unary integer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerUnaryBitManipRegisterScenario {
    /// Source and destination use different nonzero physical registers.
    DistinctSourceDestination,
    /// Destination overwrites the physical register read as the source.
    SourceAliasesDestination,
    /// The zero-valued source is architectural `x0`; destination remains nonzero.
    SourceIsZeroRegister,
}

/// Directed source relationships for scalar cryptographic building blocks, hashes, and ciphers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerCryptoScenario {
    /// All source bits clear.
    Zero,
    /// All source bits set.
    AllOnes,
    /// Dense alternating source bits.
    AlternatingBits,
    /// Only source bit zero set.
    LeastSignificantOne,
    /// Only the architectural most-significant source bit set.
    MostSignificantOne,
    /// Equal nonzero binary sources, enabling source and all-register alias cases.
    EqualNonzero,
    /// Distinct low halfwords with unrelated upper bits for PACK/PACKW.
    PackHalfwordBoundaries,
    /// Distinct low bytes with unrelated upper bits for PACKH.
    PackByteBoundaries,
    /// Every XPERM control element selects the same-position source element.
    XpermIdentity,
    /// XPERM control elements select source elements in reverse order.
    XpermReverse,
    /// XPERM control elements are outside the source element vector and must yield zero.
    XpermOutOfRange,
    /// A non-symmetric known bit pattern for SHA-2 and SM3 transforms.
    HashKnownPattern,
    /// RV64 operations with 32-bit semantics receive unrelated upper source bits.
    WordHighBitsNoise,
    /// RV32 SHA-512 paired-word helpers receive distinct low/high word patterns.
    Sha512CrossWord,
    /// A non-symmetric state/key pattern for AES and SM4 transforms.
    CipherKnownPattern,
    /// Every byte-select position observes a distinct source byte.
    ByteSelectDistinct,
    /// AES key-schedule inputs carry distinct low/high words and bytes.
    AesKeyScheduleKnownPattern,
}

/// Exact physical-register relationship for unary and binary scalar crypto operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerCryptoRegisterScenario {
    /// Unary source and destination are distinct nonzero registers.
    UnaryDistinctSourceDestination,
    /// Unary destination overwrites its source register.
    UnarySourceAliasesDestination,
    /// Unary source is architectural `x0`; destination remains nonzero.
    UnarySourceIsZeroRegister,
    /// Binary destination and both sources are distinct nonzero registers.
    BinaryAllDistinct,
    /// Binary destination aliases source 1 while source 2 remains distinct.
    BinaryDestinationAliasesSource1,
    /// Binary destination aliases source 2 while source 1 remains distinct.
    BinaryDestinationAliasesSource2,
    /// Both binary sources alias each other and the destination is distinct.
    BinarySourcesAliasDestinationDistinct,
    /// Binary destination and both sources use one nonzero register.
    BinaryAllAlias,
    /// Binary source 1 is architectural `x0`; other operands remain distinct.
    BinarySource1IsZeroRegister,
    /// Binary source 2 is architectural `x0`; other operands remain distinct.
    BinarySource2IsZeroRegister,
}

/// Directed execution strategies for scalar integer instructions.
///
/// An empty scenario list preserves unconstrained register initialization. This is an explicit
/// opt-out from directed arithmetic setup, not an implied fallback used after an invalid list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalarIntegerExecutionConfig {
    /// Generic full-width value classes used by integer-register initialization, memory data,
    /// and typed integer/immediate samplers when `edge_case_probability` selects the directed
    /// lane. Family adapters below may replace these independent values with correlated operands.
    #[serde(default = "ScalarIntegerExecutionConfig::default_generic_value_patterns")]
    pub generic_value_patterns: Vec<ScalarIntegerValuePattern>,
    #[serde(default)]
    /// Directed dividend/divisor relationships. Empty disables the directed
    /// divide/remainder family.
    pub division_scenarios: Vec<IntegerDivisionScenario>,
    #[serde(default)]
    /// Directed source relationships for add/subtract operations.
    pub add_sub_scenarios: Vec<IntegerAddSubScenario>,
    #[serde(default)]
    /// Directed equality and signed/unsigned ordering boundaries.
    pub comparison_scenarios: Vec<IntegerComparisonScenario>,
    #[serde(default)]
    /// Directed low/high-half multiplication relationships.
    pub multiply_scenarios: Vec<IntegerMultiplyScenario>,
    #[serde(default)]
    /// Directed register-provided shift/rotate/bit-index scenarios.
    pub shift_scenarios: Vec<IntegerShiftScenario>,
    #[serde(default)]
    /// Directed encoded shift-immediate values.
    pub shamt_scenarios: Vec<IntegerShamtScenario>,
    #[serde(default)]
    /// Source/destination aliasing relationships for shift-immediate targets.
    pub shamt_register_scenarios: Vec<IntegerShamtRegisterScenario>,
    #[serde(default)]
    /// Directed binary bit-manipulation value relationships.
    pub bitmanip_scenarios: Vec<IntegerBitManipScenario>,
    #[serde(default)]
    /// Register aliasing relationships for binary bit-manipulation targets.
    pub bitmanip_register_scenarios: Vec<IntegerBitManipRegisterScenario>,
    #[serde(default)]
    /// Directed unary bit-manipulation source values.
    pub unary_bitmanip_scenarios: Vec<IntegerUnaryBitManipScenario>,
    #[serde(default)]
    /// Source/destination aliasing for unary bit-manipulation targets.
    pub unary_bitmanip_register_scenarios: Vec<IntegerUnaryBitManipRegisterScenario>,
    #[serde(default)]
    /// Directed scalar-crypto source relationships and known patterns.
    pub crypto_scenarios: Vec<IntegerCryptoScenario>,
    #[serde(default)]
    /// Unary/binary register aliasing relationships for scalar crypto.
    pub crypto_register_scenarios: Vec<IntegerCryptoRegisterScenario>,
    /// Exact `bs` encodings for AES32 and SM4 byte-select operations.
    #[serde(default)]
    pub crypto_byte_select_values: Vec<u8>,
    /// Exact `rnum` encodings for AES64KS1I. Values 11..=15 are reserved.
    #[serde(default)]
    pub aes_key_schedule_round_numbers: Vec<u8>,
}

impl ScalarIntegerExecutionConfig {
    fn default_generic_value_patterns() -> Vec<ScalarIntegerValuePattern> {
        ScalarIntegerValuePattern::ALL.to_vec()
    }

    /// Complete directed value/relationship profile used by execution fuzzers and catalog
    /// coverage sweeps. Individual instruction adapters filter this profile to compatible cases;
    /// an empty compatible set is reported instead of silently falling back to ordinary random
    /// operands.
    pub fn comprehensive_directed() -> Self {
        Self {
            generic_value_patterns: Self::default_generic_value_patterns(),
            division_scenarios: vec![
                IntegerDivisionScenario::ZeroDividend,
                IntegerDivisionScenario::ZeroDivisor,
                IntegerDivisionScenario::EqualNonzero,
                IntegerDivisionScenario::DividendLessThanDivisor,
                IntegerDivisionScenario::UnitDivisor,
                IntegerDivisionScenario::NegativeOneDivisor,
                IntegerDivisionScenario::ExactMultiple,
                IntegerDivisionScenario::NonzeroRemainder,
                IntegerDivisionScenario::OppositeSigns,
                IntegerDivisionScenario::SignedOverflow,
                IntegerDivisionScenario::SignedExtremes,
                IntegerDivisionScenario::UnsignedExtremes,
                IntegerDivisionScenario::AlternatingBits,
                IntegerDivisionScenario::WordHighBitsNoise,
            ],
            add_sub_scenarios: vec![
                IntegerAddSubScenario::ZeroIdentity,
                IntegerAddSubScenario::EqualNonzero,
                IntegerAddSubScenario::UnsignedCarryOut,
                IntegerAddSubScenario::UnsignedBorrow,
                IntegerAddSubScenario::NoCarryOrBorrow,
                IntegerAddSubScenario::LongCarryPropagation,
                IntegerAddSubScenario::LongBorrowPropagation,
                IntegerAddSubScenario::SignBitTransition,
                IntegerAddSubScenario::CancellationToZero,
                IntegerAddSubScenario::SignedPositiveOverflow,
                IntegerAddSubScenario::SignedNegativeOverflow,
                IntegerAddSubScenario::AlternatingBits,
                IntegerAddSubScenario::WordHighBitsNoise,
            ],
            comparison_scenarios: vec![
                IntegerComparisonScenario::EqualNonzero,
                IntegerComparisonScenario::LowAscending,
                IntegerComparisonScenario::LowDescending,
                IntegerComparisonScenario::SignBitVsZero,
                IntegerComparisonScenario::ZeroVsSignBit,
                IntegerComparisonScenario::SignedMaxVsSignedMin,
                IntegerComparisonScenario::SignedMinVsSignedMax,
                IntegerComparisonScenario::AlternatingBits,
            ],
            multiply_scenarios: vec![
                IntegerMultiplyScenario::ZeroProduct,
                IntegerMultiplyScenario::OneIdentity,
                IntegerMultiplyScenario::EqualNonzero,
                IntegerMultiplyScenario::PowerOfTwoCrossTerm,
                IntegerMultiplyScenario::SignedMinTimesNegativeOne,
                IntegerMultiplyScenario::SignedMinSquared,
                IntegerMultiplyScenario::SignedNegativeTimesUnsignedMax,
                IntegerMultiplyScenario::UnsignedMaxSquared,
                IntegerMultiplyScenario::AlternatingBits,
                IntegerMultiplyScenario::WordHighBitsNoise,
            ],
            shift_scenarios: vec![
                IntegerShiftScenario::ZeroAmountIdentity,
                IntegerShiftScenario::OneBitBoundary,
                IntegerShiftScenario::MaximumEffectiveAmount,
                IntegerShiftScenario::MaskedWidthAmount,
                IntegerShiftScenario::MaskedWidthPlusOne,
                IntegerShiftScenario::AllOnesAmount,
                IntegerShiftScenario::EqualNonzero,
                IntegerShiftScenario::WordHighBitsNoise,
            ],
            shamt_scenarios: vec![
                IntegerShamtScenario::ZeroAmountIdentity,
                IntegerShamtScenario::OneBitBoundary,
                IntegerShamtScenario::MidpointAmount,
                IntegerShamtScenario::MaximumAmount,
                IntegerShamtScenario::AlternatingBits,
                IntegerShamtScenario::WordHighBitsNoise,
            ],
            shamt_register_scenarios: vec![
                IntegerShamtRegisterScenario::DistinctSourceDestination,
                IntegerShamtRegisterScenario::SourceAliasesDestination,
            ],
            bitmanip_scenarios: vec![
                IntegerBitManipScenario::ZeroBoundary,
                IntegerBitManipScenario::OnesBoundary,
                IntegerBitManipScenario::AlternatingBits,
                IntegerBitManipScenario::EqualNonzero,
                IntegerBitManipScenario::SignedExtremes,
                IntegerBitManipScenario::UnsignedExtremes,
                IntegerBitManipScenario::CarrylessCrossHalf,
                IntegerBitManipScenario::ConditionalZero,
                IntegerBitManipScenario::ConditionalNonzero,
                IntegerBitManipScenario::WordHighBitsNoise,
            ],
            bitmanip_register_scenarios: vec![
                IntegerBitManipRegisterScenario::AllDistinct,
                IntegerBitManipRegisterScenario::DestinationAliasesSource1,
                IntegerBitManipRegisterScenario::DestinationAliasesSource2,
                IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct,
                IntegerBitManipRegisterScenario::AllAlias,
                IntegerBitManipRegisterScenario::Source1IsZeroRegister,
                IntegerBitManipRegisterScenario::Source2IsZeroRegister,
            ],
            unary_bitmanip_scenarios: vec![
                IntegerUnaryBitManipScenario::Zero,
                IntegerUnaryBitManipScenario::AllOnes,
                IntegerUnaryBitManipScenario::LeastSignificantOne,
                IntegerUnaryBitManipScenario::MostSignificantOne,
                IntegerUnaryBitManipScenario::AlternatingBits,
                IntegerUnaryBitManipScenario::SparseBytes,
                IntegerUnaryBitManipScenario::PositiveExtensionBoundary,
                IntegerUnaryBitManipScenario::NegativeExtensionBoundary,
                IntegerUnaryBitManipScenario::WordHighBitsNoise,
                IntegerUnaryBitManipScenario::InterleaveHalves,
            ],
            unary_bitmanip_register_scenarios: vec![
                IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination,
                IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination,
                IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister,
            ],
            crypto_scenarios: vec![
                IntegerCryptoScenario::Zero,
                IntegerCryptoScenario::AllOnes,
                IntegerCryptoScenario::AlternatingBits,
                IntegerCryptoScenario::LeastSignificantOne,
                IntegerCryptoScenario::MostSignificantOne,
                IntegerCryptoScenario::EqualNonzero,
                IntegerCryptoScenario::PackHalfwordBoundaries,
                IntegerCryptoScenario::PackByteBoundaries,
                IntegerCryptoScenario::XpermIdentity,
                IntegerCryptoScenario::XpermReverse,
                IntegerCryptoScenario::XpermOutOfRange,
                IntegerCryptoScenario::HashKnownPattern,
                IntegerCryptoScenario::WordHighBitsNoise,
                IntegerCryptoScenario::Sha512CrossWord,
                IntegerCryptoScenario::CipherKnownPattern,
                IntegerCryptoScenario::ByteSelectDistinct,
                IntegerCryptoScenario::AesKeyScheduleKnownPattern,
            ],
            crypto_register_scenarios: vec![
                IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination,
                IntegerCryptoRegisterScenario::UnarySourceAliasesDestination,
                IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister,
                IntegerCryptoRegisterScenario::BinaryAllDistinct,
                IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource1,
                IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource2,
                IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct,
                IntegerCryptoRegisterScenario::BinaryAllAlias,
                IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister,
                IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister,
            ],
            crypto_byte_select_values: vec![0, 1, 2, 3],
            aes_key_schedule_round_numbers: (0..=10).collect(),
        }
    }
}

impl Default for ScalarIntegerExecutionConfig {
    fn default() -> Self {
        Self {
            generic_value_patterns: Self::default_generic_value_patterns(),
            division_scenarios: Vec::new(),
            add_sub_scenarios: Vec::new(),
            comparison_scenarios: Vec::new(),
            multiply_scenarios: Vec::new(),
            shift_scenarios: Vec::new(),
            shamt_scenarios: Vec::new(),
            shamt_register_scenarios: Vec::new(),
            bitmanip_scenarios: Vec::new(),
            bitmanip_register_scenarios: Vec::new(),
            unary_bitmanip_scenarios: Vec::new(),
            unary_bitmanip_register_scenarios: Vec::new(),
            crypto_scenarios: Vec::new(),
            crypto_register_scenarios: Vec::new(),
            crypto_byte_select_values: Vec::new(),
            aes_key_schedule_round_numbers: Vec::new(),
        }
    }
}

/// A true register dependency enforced between adjacent generated scalar instructions.
///
/// The names describe the architectural access order of the two instructions. They are not
/// probabilities or hints: when a dependency-chain strategy selects one of these patterns, the
/// generator must rewrite operands so the relation is present in the resulting instruction
/// stream, or return an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegisterDependencyPattern {
    /// The earlier instruction writes the register read by the later instruction.
    Raw,
    /// The earlier instruction reads the register written by the later instruction.
    War,
    /// Both instructions write the same register.
    Waw,
    /// The later instruction both reads and overwrites the earlier result.
    ResultFeedback,
}

/// Cross-instruction dependency-chain strategy for one explicitly selected register bank.
///
/// An empty `patterns` list together with `chain_ratio = 0` is the explicit opt-out. Supplying
/// only one half of that disabled state is rejected: a nonzero ratio without a pattern has no
/// legal domain, while patterns with a zero ratio would claim a strategy that can never run.
/// Chain construction is deliberately handled after individual instruction capsules have been
/// generated, and may only use instructions carrying explicit dependency-safe metadata. Scalar
/// integer and vector chains have separate fields in [`RandomConfig`], so enabling one never
/// silently enables or substitutes the other.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterDependencyConfig {
    /// Dependency relations from which each constructed chain may choose.
    #[serde(default)]
    pub patterns: Vec<RegisterDependencyPattern>,
    /// Target fraction of eligible instruction slots assigned to dependency chains.
    #[serde(default)]
    pub chain_ratio: f64,
    /// Inclusive number of instructions in one dependency chain.
    #[serde(default = "RegisterDependencyConfig::default_chain_length_range")]
    pub chain_length_range: (usize, usize),
}

impl RegisterDependencyConfig {
    const fn default_chain_length_range() -> (usize, usize) {
        (2, 2)
    }

    /// Whether the policy has both a nonempty pattern domain and a positive
    /// target ratio. Half-enabled states are rejected by
    /// [`RandomConfig::validate`].
    pub fn is_enabled(&self) -> bool {
        !self.patterns.is_empty() && self.chain_ratio > 0.0
    }
}

impl Default for RegisterDependencyConfig {
    fn default() -> Self {
        Self {
            patterns: Vec::new(),
            chain_ratio: 0.0,
            chain_length_range: Self::default_chain_length_range(),
        }
    }
}

/// Directed raw-value class for one scalar floating-point source before NaN-boxing is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarFloatingPointValuePattern {
    /// Positive zero (`+0`).
    PositiveZero,
    /// Negative zero (`-0`).
    NegativeZero,
    /// Exact positive one.
    PositiveOne,
    /// Exact negative one.
    NegativeOne,
    /// Positive infinity.
    PositiveInfinity,
    /// Negative infinity.
    NegativeInfinity,
    /// Smallest positive subnormal value.
    MinSubnormal,
    /// Smallest-magnitude negative subnormal value.
    NegativeMinSubnormal,
    /// Greatest positive subnormal value.
    MaxSubnormal,
    /// Greatest-magnitude negative subnormal value.
    NegativeMaxSubnormal,
    /// Smallest positive normal value.
    MinNormal,
    /// Smallest-magnitude negative normal value.
    NegativeMinNormal,
    /// Greatest finite positive value.
    MaxFinite,
    /// Greatest-magnitude finite negative value.
    NegativeMaxFinite,
    /// Exact positive one half.
    PositiveHalf,
    /// Exact negative one half.
    NegativeHalf,
    /// Exact positive two.
    PositiveTwo,
    /// Exact negative two.
    NegativeTwo,
    /// Largest representable value below +1.0.
    PositiveOneBelow,
    /// Smallest representable value above +1.0.
    PositiveOneAbove,
    /// Negative value adjacent to -1.0 in the direction of zero.
    NegativeOneTowardZero,
    /// Negative value adjacent to -1.0 away from zero.
    NegativeOneAwayFromZero,
    /// Quiet NaN with sign and payload selected from their explicit domains.
    QuietNan,
    /// Signaling NaN with a nonzero payload selected from the explicit domain.
    SignalingNan,
    /// Reproducible unconstrained raw bits at the operand width.
    RandomBits,
}

impl ScalarFloatingPointValuePattern {
    /// Whether this value class needs the separately configured NaN payload and sign domains.
    pub const fn is_nan(self) -> bool {
        matches!(self, Self::QuietNan | Self::SignalingNan)
    }
}

/// Payload bits below the quiet/signaling discriminator for a directed NaN source.
///
/// The quiet bit itself is selected by [`ScalarFloatingPointValuePattern::QuietNan`] versus
/// [`ScalarFloatingPointValuePattern::SignalingNan`]. These strategies cover every remaining
/// fraction bit without conflating payload diversity with NaN class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarFloatingPointNanPayloadPattern {
    /// Smallest valid encoding: zero lower payload for qNaN, bit zero for sNaN.
    Minimum,
    /// Set every payload bit below the quiet/signaling discriminator.
    Maximum,
    /// Use an alternating payload containing both zero and one bits.
    Alternating,
    /// Randomize the payload; signaling NaNs are forced to remain nonzero.
    Random,
}

/// Sign bit used for a directed quiet or signaling NaN source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarFloatingPointNanSign {
    /// Clear the NaN sign bit.
    Positive,
    /// Set the NaN sign bit.
    Negative,
}

/// NaN-boxing state used when a scalar floating-point source is placed in an `f` register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarFloatingPointBoxingPattern {
    /// Use the architectural narrow transfer so every bit above the operand width is one.
    Valid,
    /// Deliberately clear every bit above the operand width.
    InvalidUpperZero,
    /// Deliberately use an alternating upper-bit pattern containing both zeros and ones.
    InvalidUpperAlternating,
    /// Deliberately randomize the upper bits while forcing at least one zero.
    InvalidUpperRandom,
}

/// Runtime strategy for scalar floating-point instruction state that is not encoded directly in
/// the instruction word.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FloatingPointExecutionConfig {
    /// Legal 5-bit `fflags` values installed immediately before each generated instruction that
    /// touches floating-point architectural state.
    ///
    /// The sequence saves the ambient `fflags`, writes one configured value, executes the target,
    /// and then atomically captures the resulting sticky flags while restoring the ambient value.
    /// Empty is an explicit missing contract: a floating-point sequence returns an error instead
    /// of inheriting flags from a previous instruction or appending an unscoped late readback.
    #[serde(default)]
    pub fflags_initial_values: Vec<u8>,
    /// Legal concrete `frm` encodings available whenever generated floating-point execution
    /// reads the dynamic rounding mode.
    ///
    /// Encodings 0..=4 correspond to RNE, RTZ, RDN, RUP, and RMM. This covers scalar instructions
    /// whose encoded `rm` is `dyn` and every vector floating-point instruction, because the vector
    /// ISA implicitly reads `frm` even for operations mathematically unaffected by rounding. Empty
    /// is an explicit missing contract and causes such a sequence to fail instead of rewriting the
    /// instruction or trusting ambient CSR state.
    #[serde(default)]
    pub dynamic_rounding_modes: Vec<u8>,
    /// Raw-value classes used to initialize fixed-format scalar sources and vector-scalar
    /// `f` sources after their `VectorSew` format is resolved. Empty is an explicit opt-out and
    /// causes a sequence with such a source to fail.
    #[serde(default)]
    pub source_value_patterns: Vec<ScalarFloatingPointValuePattern>,
    /// Payload strategies used when `source_value_patterns` selects quiet or signaling NaN.
    ///
    /// This must be nonempty whenever either directed NaN value class is configured. Keeping the
    /// domain separate ensures payloads are not silently fixed to a single encoding.
    #[serde(default)]
    pub source_nan_payload_patterns: Vec<ScalarFloatingPointNanPayloadPattern>,
    /// NaN sign choices used when `source_value_patterns` selects quiet or signaling NaN.
    ///
    /// This must be nonempty whenever either directed NaN value class is configured.
    #[serde(default)]
    pub source_nan_signs: Vec<ScalarFloatingPointNanSign>,
    /// NaN-boxing states available for scalar `f`-register sources.
    ///
    /// Invalid patterns are legal only when the operand format is narrower than the configured
    /// FLEN. They use a full-FLEN transfer to preserve deliberately malformed upper bits; a
    /// consuming floating-point operation must then substitute the format's canonical quiet NaN.
    /// If no configured pattern is legal for a requested source, generation returns an error.
    #[serde(default)]
    pub source_boxing_patterns: Vec<ScalarFloatingPointBoxingPattern>,
    /// Inclusive 16-byte-or-larger memory window reserved for source construction.
    ///
    /// The generator writes raw integer chunks here and then uses FLH/FLW/FLD/FLQ. Valid patterns
    /// use the architectural narrow transfer to create the correct NaN-box; invalid patterns use
    /// a full-FLEN transfer to preserve deliberately malformed upper bits. Valid BF16 uses an
    /// explicitly boxed 32-bit payload with SW/FLW, avoiding a false Zfhmin dependency. This range
    /// must be 16-byte aligned, disjoint from ordinary generated memory accesses, and paired with
    /// nonempty value and boxing pattern lists. Directed NaN values additionally require nonempty
    /// payload and sign domains.
    #[serde(default)]
    pub source_scratch_memory_address_range: Option<(u64, u64)>,
}

/// Directed source-value relationships for conditional branch instructions.
///
/// Every scenario supports every standard and compressed conditional branch
/// while preserving the outcome selected by
/// [`ControlFlowExecutionConfig::conditional_branch_taken_probability`]. The
/// generator never substitutes another scenario when the configured domain is
/// empty or malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConditionalBranchOperandScenario {
    /// Small zero/one/all-ones values used by the original bounded capsule.
    SmallConstants,
    /// `INT_MIN` and `INT_MAX`, stressing the signed comparison boundary.
    SignedExtremes,
    /// Zero and `UINT_MAX`, whose signed and unsigned orderings differ.
    UnsignedExtremes,
    /// Dense alternating-bit values with opposite top bits.
    AlternatingBits,
    /// Seeded high-entropy XLEN-wide values arranged to produce the requested outcome.
    RandomHighEntropy,
}

/// PC-target shape for conditional branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConditionalBranchControlFlowScenario {
    /// Existing forward capsule with independently selected taken/not-taken outcome.
    ForwardOutcome,
    /// A taken negative-offset branch redirects once to a backward trampoline,
    /// which then jumps forward to the common continuation.
    BackwardRedirectOnce,
    /// Re-execute the original taken branch through a negative offset for an
    /// explicitly bounded number of iterations, then leave through a separate
    /// loop counter and the common continuation.
    BackwardLoopCounted,
    /// Re-execute the original branch through a negative offset, mutate its
    /// own source relationship on the final iteration, and exit because the
    /// original opcode changes from taken to not-taken.
    BackwardLoopOperandExit,
}

/// Exact link/target register relationships for JALR, C.JR, and C.JALR.
///
/// The generator selects only scenarios that the requested opcode and configured
/// register domain can represent. If none are representable, generation fails;
/// it never widens the register domain or substitutes a different opcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndirectJumpRegisterScenario {
    /// Discard the link through x0 and use a distinct, nonzero target register.
    DiscardLinkDistinctTarget,
    /// Write the link to the architectural return-address register x1 and use
    /// a distinct target register.
    ReturnAddressLinkDistinctTarget,
    /// Write the link to a configured nonzero register other than x1 while
    /// keeping the target distinct.
    AlternateLinkDistinctTarget,
    /// Use the same nonzero register as target source and link destination,
    /// exercising architectural source-read-before-destination-write behavior.
    LinkAliasesTarget,
}

/// Continuation topology for JALR, C.JR, and C.JALR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndirectJumpControlFlowScenario {
    /// Load a local executable continuation into the target register and
    /// redirect there without raising an exception.
    LocalContinuation,
    /// Redirect once to a local target placed before the original instruction;
    /// that target immediately jumps forward to the unique continuation.
    /// This covers a negative PC displacement without constructing a loop.
    LocalBackwardTrampoline,
    /// Add one to a local executable target address before JALR/C.JR/C.JALR.
    /// Architectural bit-zero clearing still lands on the exact local
    /// continuation, so the behavior is covered without a misalignment trap.
    LocalContinuationWithClearedLowBit,
}

/// Explicit exception-only topology for indirect jumps.
///
/// This is intentionally not a member of [`IndirectJumpControlFlowScenario`]:
/// normal random control flow must terminate through a closed local capsule
/// and must never select a trap-resume path as a safety fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntentionalInstructionFetchFaultScenario {
    /// Redirect to the configured inaccessible even address, capture the
    /// instruction-access fault in a private M-mode handler, and resume at the
    /// unique local continuation.
    InstructionAccessFaultAndResume,
}

/// Exact link-destination strategies for JAL, C.J, and C.JAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DirectJumpLinkScenario {
    /// Discard the architectural link through x0.
    DiscardLink,
    /// Write the architectural link to the return-address register x1.
    ReturnAddressLink,
    /// Use the lowest configured nonzero link register other than x1.
    LowestAlternateLink,
    /// Use the highest configured nonzero link register other than x1.
    HighestAlternateLink,
    /// Seeded random selection from configured nonzero registers other than x1.
    RandomAlternateLink,
}

/// Continuation topology for unconditional direct jumps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DirectJumpControlFlowScenario {
    /// Jump over a real fallthrough sentinel and reconverge immediately.
    SkipFallthroughSentinel,
    /// Enter a local callee, return through the architectural link register,
    /// then jump from the return site to the common continuation.
    CallAndReturn,
    /// Enter an outer callee, save its architectural link in a distinct
    /// configured scratch register, overwrite the same link with an inner
    /// call, then restore it after the inner return and use it for the outer
    /// return.
    NestedCallAndReturn,
}

/// Operand-outcome strategy for conditional control-flow instructions.
///
/// Direct branches are emitted inside a bounded local capsule whose taken path
/// skips a fallthrough sentinel and whose not-taken path executes it. This
/// probability selects which architectural outcome the generated source
/// operands must produce; it does not weaken the branch into a jump to the
/// sequential next PC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlFlowExecutionConfig {
    /// Probability that a conditional branch is constructed to be taken.
    #[serde(default = "ControlFlowExecutionConfig::default_conditional_branch_taken_probability")]
    pub conditional_branch_taken_probability: f64,
    /// Nonempty domain of exact source-value relationships used by conditional branches.
    #[serde(default = "ControlFlowExecutionConfig::default_conditional_branch_operand_scenarios")]
    pub conditional_branch_operand_scenarios: Vec<ConditionalBranchOperandScenario>,
    /// Nonempty domain of forward and negative-offset branch target shapes.
    #[serde(
        default = "ControlFlowExecutionConfig::default_conditional_branch_control_flow_scenarios"
    )]
    pub conditional_branch_control_flow_scenarios: Vec<ConditionalBranchControlFlowScenario>,
    /// Inclusive iteration-count domain for `BackwardLoopCounted`.
    /// Counts below two are not loops; the bounded upper limit keeps generated
    /// programs below practical execution ceilings without silently clamping.
    #[serde(
        default = "ControlFlowExecutionConfig::default_conditional_branch_loop_iteration_count_range"
    )]
    pub conditional_branch_loop_iteration_count_range: (u16, u16),
    /// Nonempty domain of exact indirect-jump link/target relationships.
    #[serde(default = "ControlFlowExecutionConfig::default_indirect_jump_register_scenarios")]
    pub indirect_jump_register_scenarios: Vec<IndirectJumpRegisterScenario>,
    /// Nonempty domain of normal, exception-free indirect-jump continuation
    /// topologies. Intentional fetch faults live exclusively in
    /// `InstructionFetchFaultConfig::scenarios`.
    #[serde(default = "ControlFlowExecutionConfig::default_indirect_jump_control_flow_scenarios")]
    pub indirect_jump_control_flow_scenarios: Vec<IndirectJumpControlFlowScenario>,
    /// Nonempty domain of direct-jump link destinations.
    #[serde(default = "ControlFlowExecutionConfig::default_direct_jump_link_scenarios")]
    pub direct_jump_link_scenarios: Vec<DirectJumpLinkScenario>,
    /// Nonempty domain of unconditional direct-jump continuation topologies.
    #[serde(default = "ControlFlowExecutionConfig::default_direct_jump_control_flow_scenarios")]
    pub direct_jump_control_flow_scenarios: Vec<DirectJumpControlFlowScenario>,
}

impl ControlFlowExecutionConfig {
    /// Largest accepted explicit iteration count for one generated conditional-branch loop.
    pub const MAX_CONDITIONAL_BRANCH_LOOP_ITERATIONS: u16 = 256;

    const fn default_conditional_branch_taken_probability() -> f64 {
        0.5
    }

    fn default_conditional_branch_operand_scenarios() -> Vec<ConditionalBranchOperandScenario> {
        vec![
            ConditionalBranchOperandScenario::SmallConstants,
            ConditionalBranchOperandScenario::SignedExtremes,
            ConditionalBranchOperandScenario::UnsignedExtremes,
            ConditionalBranchOperandScenario::AlternatingBits,
            ConditionalBranchOperandScenario::RandomHighEntropy,
        ]
    }

    fn default_conditional_branch_control_flow_scenarios()
    -> Vec<ConditionalBranchControlFlowScenario> {
        vec![
            ConditionalBranchControlFlowScenario::ForwardOutcome,
            ConditionalBranchControlFlowScenario::BackwardRedirectOnce,
        ]
    }

    const fn default_conditional_branch_loop_iteration_count_range() -> (u16, u16) {
        (2, 8)
    }

    fn default_indirect_jump_register_scenarios() -> Vec<IndirectJumpRegisterScenario> {
        vec![
            IndirectJumpRegisterScenario::DiscardLinkDistinctTarget,
            IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget,
            IndirectJumpRegisterScenario::AlternateLinkDistinctTarget,
            IndirectJumpRegisterScenario::LinkAliasesTarget,
        ]
    }

    fn default_indirect_jump_control_flow_scenarios() -> Vec<IndirectJumpControlFlowScenario> {
        vec![
            IndirectJumpControlFlowScenario::LocalContinuation,
            IndirectJumpControlFlowScenario::LocalBackwardTrampoline,
            IndirectJumpControlFlowScenario::LocalContinuationWithClearedLowBit,
        ]
    }

    fn default_direct_jump_link_scenarios() -> Vec<DirectJumpLinkScenario> {
        vec![
            DirectJumpLinkScenario::DiscardLink,
            DirectJumpLinkScenario::ReturnAddressLink,
            DirectJumpLinkScenario::LowestAlternateLink,
            DirectJumpLinkScenario::HighestAlternateLink,
            DirectJumpLinkScenario::RandomAlternateLink,
        ]
    }

    fn default_direct_jump_control_flow_scenarios() -> Vec<DirectJumpControlFlowScenario> {
        vec![
            DirectJumpControlFlowScenario::SkipFallthroughSentinel,
            DirectJumpControlFlowScenario::CallAndReturn,
            DirectJumpControlFlowScenario::NestedCallAndReturn,
        ]
    }
}

impl Default for ControlFlowExecutionConfig {
    fn default() -> Self {
        Self {
            conditional_branch_taken_probability:
                Self::default_conditional_branch_taken_probability(),
            conditional_branch_operand_scenarios:
                Self::default_conditional_branch_operand_scenarios(),
            conditional_branch_control_flow_scenarios:
                Self::default_conditional_branch_control_flow_scenarios(),
            conditional_branch_loop_iteration_count_range:
                Self::default_conditional_branch_loop_iteration_count_range(),
            indirect_jump_register_scenarios: Self::default_indirect_jump_register_scenarios(),
            indirect_jump_control_flow_scenarios:
                Self::default_indirect_jump_control_flow_scenarios(),
            direct_jump_link_scenarios: Self::default_direct_jump_link_scenarios(),
            direct_jump_control_flow_scenarios: Self::default_direct_jump_control_flow_scenarios(),
        }
    }
}

/// Execution-environment contract for intentional instruction-access-fault
/// control-flow capsules.
///
/// The target address and M-mode CSR capability are platform facts, not ISA
/// dependencies that a generator may infer. They therefore default to absent
/// and must be supplied explicitly whenever
/// [`IntentionalInstructionFetchFaultScenario::InstructionAccessFaultAndResume`]
/// is explicitly selected below. Normal indirect-jump scenarios and these
/// exception scenarios are mutually exclusive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFetchFaultConfig {
    /// Explicit exception-only scenario domain. Empty means that normal local
    /// indirect-jump capsules are used and this entire configuration is inert.
    #[serde(default)]
    pub scenarios: Vec<IntentionalInstructionFetchFaultScenario>,
    /// Generated code begins in M-mode, has Zicsr available, and may save,
    /// replace, and restore `mstatus`, `mtvec`, `mepc`, `mcause`, and `mtval`.
    #[serde(default)]
    pub machine_mode_csr_access: bool,
    /// Even address that the execution platform guarantees will raise an
    /// instruction access fault when selected by JALR/C.JR/C.JALR.
    ///
    /// `None` means no such platform contract exists. The generator never
    /// invents an inaccessible address from an ordinary memory range.
    #[serde(default)]
    pub inaccessible_target_address: Option<u64>,
}

impl Default for InstructionFetchFaultConfig {
    fn default() -> Self {
        Self {
            scenarios: Vec::new(),
            machine_mode_csr_access: false,
            inaccessible_target_address: None,
        }
    }
}

/// Encodable vector register-group multiplier.
///
/// The enum deliberately excludes `VLMUL=0b100`, which is reserved by the
/// ratified vector architecture. Fractional values use their architectural
/// two's-complement encodings (`mf2=111`, `mf4=110`, `mf8=101`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorLmul {
    /// Fractional LMUL 1/8 (`vlmul=101`).
    Mf8,
    /// Fractional LMUL 1/4 (`vlmul=110`).
    Mf4,
    /// Fractional LMUL 1/2 (`vlmul=111`).
    Mf2,
    /// Unit LMUL (`vlmul=000`).
    M1,
    /// LMUL 2 (`vlmul=001`).
    M2,
    /// LMUL 4 (`vlmul=010`).
    M4,
    /// LMUL 8 (`vlmul=011`).
    M8,
}

impl VectorLmul {
    /// Return the architectural three-bit VLMUL encoding.
    pub const fn encoding(self) -> u8 {
        match self {
            Self::M1 => 0b000,
            Self::M2 => 0b001,
            Self::M4 => 0b010,
            Self::M8 => 0b011,
            Self::Mf8 => 0b101,
            Self::Mf4 => 0b110,
            Self::Mf2 => 0b111,
        }
    }

    /// Return LMUL as an exact `(numerator, denominator)` ratio.
    pub const fn ratio(self) -> (u16, u16) {
        match self {
            Self::Mf8 => (1, 8),
            Self::Mf4 => (1, 4),
            Self::Mf2 => (1, 2),
            Self::M1 => (1, 1),
            Self::M2 => (2, 1),
            Self::M4 => (4, 1),
            Self::M8 => (8, 1),
        }
    }

    /// Return the canonical assembly mnemonic (`mf8` through `m8`).
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::Mf8 => "mf8",
            Self::Mf4 => "mf4",
            Self::Mf2 => "mf2",
            Self::M1 => "m1",
            Self::M2 => "m2",
            Self::M4 => "m4",
            Self::M8 => "m8",
        }
    }
}

/// Initialization pattern for architectural vector mask register `v0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorMaskPattern {
    /// Every active element executes.
    AllActive,
    /// No active element executes.
    AllInactive,
    /// Repeated positive immediate `10`, producing sparse alternating runs.
    SparseAlternating,
    /// Repeated negative immediate `-6`, producing dense alternating runs.
    DenseAlternating,
}

impl VectorMaskPattern {
    /// Immediate used by the setup `vmv.v.i` instruction.
    pub const fn vmv_immediate(self) -> i8 {
        match self {
            Self::AllActive => -1,
            Self::AllInactive => 0,
            Self::SparseAlternating => 10,
            Self::DenseAlternating => -6,
        }
    }

    /// Raw byte repeated across a whole physical vector register when the
    /// register is an explicit mask operand rather than implicit `v0`.
    pub const fn raw_byte(self) -> u8 {
        self.vmv_immediate() as u8
    }
}

/// Raw element patterns used to initialize every explicitly encoded vector
/// register operand before its generated target executes.
///
/// These are storage patterns, not expected-result claims. Arithmetic
/// relationship strategies may later pair a pattern with a particular shift,
/// narrowing width, or second source; this domain makes the source state
/// concrete and reproducible without silently inheriting a previous target's
/// vector-register contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorOperandValuePattern {
    /// Fill every element with zero.
    Zero,
    /// Fill every element with one.
    One,
    /// Fill every element with all ones at the active EEW.
    AllOnes,
    /// Fill every element with the signed minimum at its EEW.
    SignedMinimum,
    /// Fill every element with the signed maximum at its EEW.
    SignedMaximum,
    /// Low-bit-first alternating pattern.
    AlternatingBitsLow,
    /// High-bit-first alternating pattern.
    AlternatingBitsHigh,
    /// Fill each active lane with its increasing lane index.
    LaneIndex,
    /// Fill lanes with indices in reverse active-lane order.
    ReverseLaneIndex,
    /// Cycle a single one bit through the active element width.
    WalkingOne,
    /// Cycle a single zero bit through an otherwise all-one element.
    WalkingZero,
    /// Cycle lanes through small signed magnitudes such as -2, -1, 0, 1, and 2.
    SmallSignedCycle,
    /// Distinct byte sentinels repeated/truncated to the active element width.
    ByteLaneSentinel,
    /// Long low-order runs of ones followed by a clear upper region.
    CarryPropagation,
    /// Sets a high data bit and bit zero. The low one is an exact discarded
    /// half-bit when a paired fixed-point strategy selects a one-bit shift.
    RoundingTie,
    /// Value immediately below the generic fixed-point tie pattern.
    RoundingTieMinusOne,
    /// Value immediately above the generic fixed-point tie pattern.
    RoundingTiePlusOne,
    /// Reproducible high-entropy bits independently generated per element.
    RandomBits,
}

/// Explicit relationship requested between encoded vector register groups of
/// one generated instruction.
///
/// Each non-disjoint strategy requires the named architectural relationship to
/// be realizable for the selected instruction and EEW/EMUL context. The
/// generator never substitutes `Disjoint` when the configured relationship
/// domain has no legal member for a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorRegisterGroupRelationship {
    /// Every encoded vector operand occupies a distinct physical group.
    Disjoint,
    /// Two source operands with the same EEW and group shape use the same
    /// physical group.
    SourcesAlias,
    /// Two same-EEW source groups with different shapes, or different aligned
    /// starts, share at least one physical register without being identical.
    SourcesOverlap,
    /// Every encoded vector operand has the same EEW/group shape and uses the
    /// same physical group. Opcode-specific destination restrictions still
    /// apply.
    AllOperandsAlias,
    /// A destination and source use the same group when EEW is equal. For an
    /// instruction with the dedicated reduction rule, the scalar destination
    /// may occupy any register in the selected source group.
    DestinationAliasesSource,
    /// A narrower destination begins at the lowest-numbered register of a
    /// wider source, as required by the base vector overlap rule.
    DestinationOverlapsLowSource,
    /// A wider destination and narrower source end at the same
    /// highest-numbered register, with source EMUL at least one.
    DestinationOverlapsHighSource,
    /// The encoded destination group begins at architectural `v0`. Regular data destinations
    /// may use `v0` only when the instruction is unmasked; a destination that also overlaps the
    /// source mask is legal only for mask results and scalar reduction results, subject to more
    /// specific opcode restrictions.
    DestinationIsV0,
}

/// Explicit restart position strategy for a generated vector instruction.
///
/// Strategies that require a nonzero active element are rejected when the
/// selected VL or instruction semantics do not permit them; they are never
/// silently replaced with `Zero`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorStartStrategy {
    /// Set `vstart=0`; process every active element.
    Zero,
    /// Set `vstart=1`; skip only element zero.
    FirstNonzero,
    /// Start at a nonzero element near the middle of the active range.
    MiddleActive,
    /// Start at the last active element so exactly one active element remains.
    LastActive,
}

/// Safe, deterministic index-vector patterns for indexed memory operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorIndexPattern {
    /// One active element with offset zero. This preserves the former minimal
    /// addressing capsule without treating it as an implicit fallback.
    SingleElementZero,
    /// Offsets `0, element_span, 2*element_span, ...`.
    ElementStride,
    /// The same offsets in reverse element order.
    ReverseElementStride,
}

/// Safe, deterministic stride patterns for strided vector memory operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VectorStridePattern {
    /// One active element with a zero byte stride.
    SingleElementZero,
    /// Positive stride equal to one complete element/segment span.
    PositiveElementStride,
    /// Negative stride equal to one complete element/segment span.
    NegativeElementStride,
}

/// Explicit execution-environment and strategy contract for vector instructions.
///
/// Merely selecting `V`, `Zve*`, `Zv*`, or `Zvl*` does not tell a standalone
/// instruction generator the target's concrete VLEN/ELEN or which runtime
/// vector state has been enabled. Empty lists and zero widths are therefore
/// intentional defaults: requesting vector generation without filling this
/// contract returns an error instead of silently choosing a different ISA.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorExecutionConfig {
    /// `mstatus.VS` (or the current privilege level's equivalent state gate)
    /// is not Off when generated vector instructions execute.
    #[serde(default = "VectorExecutionConfig::default_state_enabled")]
    pub state_enabled: bool,
    /// Concrete architectural VLEN in bits.
    #[serde(default = "VectorExecutionConfig::default_vlen_bits")]
    pub vlen_bits: u32,
    /// Maximum supported vector element width in bits.
    #[serde(default = "VectorExecutionConfig::default_elen_bits")]
    pub elen_bits: u16,
    /// SEW values the caller permits sequence generation to select.
    #[serde(default)]
    pub sew_bits: Vec<u16>,
    /// IEEE floating-point SEW values that the selected vector extensions and
    /// runtime floating state actually support. This is separate from
    /// `sew_bits`: ELEN alone does not imply Zvfh, F, or D vector operations.
    #[serde(default)]
    pub floating_sew_bits: Vec<u16>,
    /// LMUL values the caller permits sequence generation to select.
    #[serde(default)]
    pub lmul_values: Vec<VectorLmul>,
    /// Inclusive AVL/VL scenario range. Per-instruction legality may narrow it
    /// further (for example vector crypto element-group multiples).
    #[serde(default = "VectorExecutionConfig::default_active_element_count_range")]
    pub active_element_count_range: (u32, u32),
    /// Restart positions available for ordinary vector instructions. Empty is
    /// an explicit missing contract and is rejected when such an instruction
    /// is generated.
    #[serde(default)]
    pub vstart_strategies: Vec<VectorStartStrategy>,
    /// Legal fixed-point rounding modes (`vxrm`, encodings 0..=3) available to
    /// averaging, scaling-shift, fractional-multiply, and narrowing-clip
    /// instructions. Empty is rejected only for instructions that read VXRM.
    #[serde(default)]
    pub vxrm_values: Vec<u8>,
    /// Initial sticky saturation states available to instructions that can set
    /// `vxsat`. Empty is rejected only for such instructions.
    #[serde(default)]
    pub vxsat_values: Vec<bool>,
    /// Read `vxsat` into an explicitly reserved CSR scratch register after a
    /// saturating instruction, making its sticky outcome architecturally
    /// observable to differential execution.
    #[serde(default = "VectorExecutionConfig::default_append_vxsat_readback")]
    pub append_vxsat_readback: bool,
    /// Address patterns available to indexed vector loads/stores. Empty is
    /// rejected when an indexed instruction is generated.
    #[serde(default)]
    pub index_patterns: Vec<VectorIndexPattern>,
    /// Address patterns available to strided vector loads/stores. Empty is
    /// rejected when a strided instruction is generated.
    #[serde(default)]
    pub stride_patterns: Vec<VectorStridePattern>,
    /// Probability of selecting tail-agnostic (`ta`) instead of tail-undisturbed
    /// (`tu`) when both are legal.
    #[serde(default = "VectorExecutionConfig::default_tail_agnostic_probability")]
    pub tail_agnostic_probability: f64,
    /// Probability of selecting mask-agnostic (`ma`) instead of mask-undisturbed
    /// (`mu`) when both are legal.
    #[serde(default = "VectorExecutionConfig::default_mask_agnostic_probability")]
    pub mask_agnostic_probability: f64,
    /// Probability of using a masked form when an instruction exposes `vm`.
    /// Register-group allocation must reserve and initialize `v0` before this
    /// may be nonzero.
    #[serde(default = "VectorExecutionConfig::default_masked_operation_probability")]
    pub masked_operation_probability: f64,
    /// Explicit patterns available whenever an instruction reads `v0` as a
    /// mask or carry input. An empty list is rejected at the point such an
    /// instruction is generated; it is never replaced with an implicit mask.
    #[serde(default)]
    pub mask_patterns: Vec<VectorMaskPattern>,
    /// Legal encoded-register relationship classes the caller wants to
    /// exercise. Empty is a missing vector execution contract and is rejected
    /// when a vector instruction with encoded vector operands is generated.
    #[serde(default)]
    pub register_group_relationships: Vec<VectorRegisterGroupRelationship>,
    /// Raw-value classes used to initialize all explicitly encoded vector
    /// register operands, including destinations whose undisturbed lanes or
    /// accumulator value can be observed. Indexed-offset operands keep using
    /// `index_patterns`, and mask operands keep using `mask_patterns`.
    #[serde(default)]
    pub operand_value_patterns: Vec<VectorOperandValuePattern>,
    /// Private writable byte range used to stage one complete physical vector
    /// register before a whole-register load. Harnesses may relocate this
    /// range per hart. Empty patterns and `None` are the explicit opt-out.
    #[serde(default)]
    pub operand_scratch_memory_address_range: Option<(u64, u64)>,
}

impl VectorExecutionConfig {
    const fn default_state_enabled() -> bool {
        false
    }

    const fn default_vlen_bits() -> u32 {
        0
    }

    const fn default_elen_bits() -> u16 {
        0
    }

    const fn default_active_element_count_range() -> (u32, u32) {
        (1, 1)
    }

    const fn default_tail_agnostic_probability() -> f64 {
        0.0
    }

    const fn default_mask_agnostic_probability() -> f64 {
        0.0
    }

    const fn default_masked_operation_probability() -> f64 {
        0.0
    }

    const fn default_append_vxsat_readback() -> bool {
        false
    }
}

impl Default for VectorExecutionConfig {
    fn default() -> Self {
        Self {
            state_enabled: Self::default_state_enabled(),
            vlen_bits: Self::default_vlen_bits(),
            elen_bits: Self::default_elen_bits(),
            sew_bits: Vec::new(),
            floating_sew_bits: Vec::new(),
            lmul_values: Vec::new(),
            active_element_count_range: Self::default_active_element_count_range(),
            vstart_strategies: Vec::new(),
            vxrm_values: Vec::new(),
            vxsat_values: Vec::new(),
            append_vxsat_readback: Self::default_append_vxsat_readback(),
            index_patterns: Vec::new(),
            stride_patterns: Vec::new(),
            tail_agnostic_probability: Self::default_tail_agnostic_probability(),
            mask_agnostic_probability: Self::default_mask_agnostic_probability(),
            masked_operation_probability: Self::default_masked_operation_probability(),
            mask_patterns: Vec::new(),
            register_group_relationships: Vec::new(),
            operand_value_patterns: Vec::new(),
            operand_scratch_memory_address_range: None,
        }
    }
}

/// Top-level configuration threaded through random operand generation and
/// random instruction-sequence generation.
///
/// Read this against a complete generated sequence. For example, if the final
/// sequence is:
/// - `li x8, 0x8000_0040`
/// - `lw x10, 16(x8)`
///
/// then different `RandomConfig` fields separately influence:
/// - which register number appears as `x10`
/// - which register number appears as `x8`
/// - which address is loaded by `li x8, ...`
/// - which offset appears as `16`
///
/// Likewise, if the main instruction is `fadd.s f0, f1, f2`, the floating
/// execution config controls a save/initialize/capture/restore `fflags`
/// capsule around that target.
///
/// # Choosing sub-configurations
///
/// | Workload | Configure at minimum | Effect |
/// | --- | --- | --- |
/// | Scalar ALU values | [`isa_profile`](Self::isa_profile), [`register_operand_config`](Self::register_operand_config), [`edge_case_probability`](Self::edge_case_probability) | Selects widths, register numbers, and the frequency of directed boundary values. |
/// | Loads/stores/atomics | [`memory_access_config`](Self::memory_access_config) | Supplies legal base/offset/register domains and explicit address shapes. Atomics additionally consume [`atomic_execution_config`](Self::atomic_execution_config). |
/// | LR/SC | Memory config plus [`lr_sc_execution_config`](Self::lr_sc_execution_config) | Supplies aligned memory and an explicit success/failure execution capsule. |
/// | Generic CSR instructions | [`csr_selection_config`](Self::csr_selection_config) plus [`csr_execution_config`](Self::csr_execution_config) | Separates CSR-name eligibility from privilege/state/restore authorization. |
/// | Floating point | FLEN in [`isa_profile`](Self::isa_profile) plus [`floating_point_execution_config`](Self::floating_point_execution_config) | Initializes raw sources, rounding state and `fflags`, then captures and restores state. |
/// | Vector | [`vector_execution_config`](Self::vector_execution_config) | Supplies actual VLEN/ELEN, SEW/LMUL, `vtype` policy, masks, register relationships, and operand staging memory. |
/// | Branch/jump | [`control_flow_execution_config`](Self::control_flow_execution_config) | Chooses outcomes and finite local continuation shapes. Intentional fetch faults additionally use [`instruction_fetch_fault_config`](Self::instruction_fetch_fault_config). |
/// | Cross-instruction dependencies | [`register_dependency_config`](Self::register_dependency_config) and/or [`vector_register_dependency_config`](Self::vector_register_dependency_config) | Rewrites eligible adjacent targets to materialize RAW/WAR/WAW/feedback chains. |
/// | Privileged/wait/table jump | [`privileged_return_config`](Self::privileged_return_config), [`wait_config`](Self::wait_config), [`table_jump_config`](Self::table_jump_config) | Opts into platform capabilities that cannot be inferred from the instruction extension. |
///
/// `Default` intentionally leaves execution-environment-dependent families
/// disabled. A default config can construct many ordinary scalar operands but
/// must not be interpreted as “all instructions are executable”. When a
/// requested target needs a missing contract, generation returns an error that
/// identifies the relevant configuration family.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RandomConfig {
    /// Active ISA profile used when random generation must respect XLEN/FLEN.
    #[serde(default = "RandomConfig::default_isa_profile")]
    pub isa_profile: IsaProfile,
    /// Configuration for memory instructions and memory-aware operands.
    ///
    /// Example using `lw x10, 16(x8)`:
    /// - `memory_base_address_range` controls the `<addr>` in an injected
    ///   setup like `li x8, <addr>`
    /// - `memory_offset_immediate_range` controls the `16`
    /// - `memory_base_register_number_ranges` controls which `xN` may appear in
    ///   the base-register position instead of `x8`
    #[serde(default)]
    pub memory_access_config: MemoryAccessConfig,
    /// Explicit LR/SC outcomes and platform capabilities for Zalrsc execution capsules.
    #[serde(default)]
    pub lr_sc_execution_config: LrScExecutionConfig,
    /// Directed AMO/CAS value and register relationships.
    #[serde(default)]
    pub atomic_execution_config: AtomicExecutionConfig,
    /// Configuration for register-number selection in regular operand slots of
    /// the main instruction.
    ///
    /// Example:
    /// - in `add x10, x11, x12`, this controls `x10/x11/x12`
    /// - in `fadd.s f0, f1, f2`, this controls `f0/f1/f2`
    /// - in `vadd.vv v8, v9, v10`, this controls `v8/v9/v10`
    #[serde(default)]
    pub register_operand_config: RegisterOperandConfig,
    /// Configuration for which CSR names may appear in CSR operand positions.
    ///
    /// Example: in `csrrw x10, mstatus, x11`, this controls whether `mstatus`
    /// may be chosen in the CSR slot at all.
    #[serde(default)]
    pub csr_selection_config: CsrSelectionConfig,
    /// Runtime contract used to make generic CSR accesses legal and to restore
    /// writable architectural state before the linear instruction stream
    /// continues.
    #[serde(default)]
    pub csr_execution_config: CsrExecutionConfig,
    /// Directed cross-operand relationships for scalar integer instructions.
    #[serde(default)]
    pub scalar_integer_execution_config: ScalarIntegerExecutionConfig,
    /// Deterministic coverage-cycle coordinates or ordinary seeded-random selection policy.
    #[serde(default)]
    pub generation_coverage_config: GenerationCoverageConfig,
    /// Directed cross-instruction RAW/WAR/WAW/result-feedback chains.
    #[serde(default)]
    pub register_dependency_config: RegisterDependencyConfig,
    /// Directed cross-instruction vector-register RAW/WAR/WAW/result-feedback chains.
    #[serde(default)]
    pub vector_register_dependency_config: RegisterDependencyConfig,
    /// Dynamic rounding and other scalar floating-point runtime state.
    #[serde(default)]
    pub floating_point_execution_config: FloatingPointExecutionConfig,
    /// Local redirection and conditional-outcome strategy for PC-changing
    /// instructions that can be made finite without an external platform
    /// contract.
    #[serde(default)]
    pub control_flow_execution_config: ControlFlowExecutionConfig,
    /// Platform facts and private-trap resources needed by intentional
    /// instruction-access-fault control-flow scenarios.
    #[serde(default)]
    pub instruction_fetch_fault_config: InstructionFetchFaultConfig,
    /// Runtime capability and vtype/vl strategy for vector instructions.
    #[serde(default)]
    pub vector_execution_config: VectorExecutionConfig,
    /// Platform behavior needed by table-jump execution capsules.
    #[serde(default)]
    pub table_jump_config: TableJumpConfig,
    /// Execution context and auxiliary ISA support needed by MRET/SRET capsules.
    #[serde(default)]
    pub privileged_return_config: PrivilegedReturnConfig,
    /// Explicit forward-progress strategy for potentially unbounded wait instructions.
    #[serde(default)]
    pub wait_config: WaitConfig,
    /// Probability that eligible operand samplers prefer edge-case values
    /// instead of ordinary in-range values.
    ///
    /// Example effects:
    /// - `lw x10, 0(x8)` is favored over a random large offset
    /// - `addi x10, x11, -2048` or `addi x10, x11, 2047` is favored over a
    ///   middle-of-range immediate
    /// - floating-point generators may prefer `+0`, `-0`, `inf`, or `nan`
    #[serde(default = "RandomConfig::default_edge_case_probability")]
    pub edge_case_probability: f64,
}

impl Default for RandomConfig {
    fn default() -> Self {
        Self {
            isa_profile: Self::default_isa_profile(),
            memory_access_config: MemoryAccessConfig::default(),
            lr_sc_execution_config: LrScExecutionConfig::default(),
            atomic_execution_config: AtomicExecutionConfig::default(),
            register_operand_config: RegisterOperandConfig::default(),
            csr_selection_config: CsrSelectionConfig::default(),
            csr_execution_config: CsrExecutionConfig::default(),
            scalar_integer_execution_config: ScalarIntegerExecutionConfig::default(),
            generation_coverage_config: GenerationCoverageConfig::default(),
            register_dependency_config: RegisterDependencyConfig::default(),
            vector_register_dependency_config: RegisterDependencyConfig::default(),
            floating_point_execution_config: FloatingPointExecutionConfig::default(),
            control_flow_execution_config: ControlFlowExecutionConfig::default(),
            instruction_fetch_fault_config: InstructionFetchFaultConfig::default(),
            vector_execution_config: VectorExecutionConfig::default(),
            table_jump_config: TableJumpConfig::default(),
            privileged_return_config: PrivilegedReturnConfig::default(),
            wait_config: WaitConfig::default(),
            edge_case_probability: 0.2, // 默认20%概率偏向边界/特殊值
        }
    }
}

impl RandomConfig {
    /// Default execution profile: RV64 with 64-bit floating-point registers.
    ///
    /// This profile only describes widths. It does not enable F/D instructions
    /// or authorize floating-point state; callers must still select the ISA
    /// extensions and provide [`FloatingPointExecutionConfig`] when needed.
    pub const fn default_isa_profile() -> IsaProfile {
        IsaProfile::new(XLen::X64, Some(FLen::F64))
    }

    const fn default_edge_case_probability() -> f64 {
        0.2
    }

    /// Return the active integer-register width in bits.
    pub const fn xlen_bits(&self) -> u8 {
        self.isa_profile.xlen_bits()
    }

    /// Whether the selected execution profile is RV32.
    pub const fn is_rv32(&self) -> bool {
        matches!(self.isa_profile.xlen, XLen::X32)
    }

    /// Whether an integer register may carry an ordinary comparable operand or
    /// a deterministic capsule helper value.
    ///
    /// Validated configurations keep the record-only range disjoint from both
    /// ordinary operands and memory bases. The record-only check remains here
    /// as defense in depth for callers that construct a config but have not yet
    /// called `validate()`.
    pub fn integer_register_is_comparable(&self, number: u8) -> bool {
        self.register_operand_config
            .integer_register_number_ranges
            .contains(number)
            && !self
                .register_operand_config
                .integer_register_is_record_only(number)
    }

    /// Whether the selected execution profile is RV64.
    pub const fn is_rv64(&self) -> bool {
        matches!(self.isa_profile.xlen, XLen::X64)
    }

    /// Whether the configured FLEN can hold an operand of `width` bits.
    ///
    /// Half-precision and single-precision operands require at least FLEN=32;
    /// double and quad require FLEN=64 and FLEN=128 respectively. This width
    /// check does not prove that the matching ISA extension was enabled.
    pub const fn supports_float_width(&self, width: u8) -> bool {
        match width {
            16 | 32 => self.isa_profile.supports_flen(FLen::F32),
            64 => self.isa_profile.supports_flen(FLen::F64),
            128 => self.isa_profile.supports_flen(FLen::F128),
            _ => false,
        }
    }

    /// Validate configuration fields whose malformed values are independent of
    /// the particular instruction selected for generation.
    ///
    /// Instruction-specific execution contracts (for example, whether vector
    /// state is enabled at runtime) are intentionally checked only when such an
    /// instruction is requested. Numeric probabilities, ranges, architectural
    /// register numbers, and explicitly supplied vector dimensions are global
    /// structural properties and are rejected here instead of being clamped or
    /// silently interpreted by individual samplers.
    pub fn validate(&self) -> Result<(), RandomGenerationError> {
        validate_probability("edge_case_probability", self.edge_case_probability)?;
        validate_unique_entries(
            "scalar_integer_execution_config.generic_value_patterns",
            &self.scalar_integer_execution_config.generic_value_patterns,
        )?;
        validate_unique_entries(
            "csr_execution_config.access_scenarios",
            &self.csr_execution_config.access_scenarios,
        )?;
        validate_unique_entries(
            "csr_execution_config.write_value_patterns",
            &self.csr_execution_config.write_value_patterns,
        )?;
        if self
            .csr_execution_config
            .write_value_patterns
            .contains(&CsrValuePattern::WarlCoercionProbe)
            && !self.csr_execution_config.intentional_warl_coercion
        {
            return Err(invalid_config(
                "csr_execution_config.write_value_patterns contains WARL_COERCION_PROBE but intentional_warl_coercion is false",
            ));
        }
        validate_probability(
            "control_flow_execution_config.conditional_branch_taken_probability",
            self.control_flow_execution_config
                .conditional_branch_taken_probability,
        )?;
        let (minimum_loop_iterations, maximum_loop_iterations) = self
            .control_flow_execution_config
            .conditional_branch_loop_iteration_count_range;
        if minimum_loop_iterations < 2
            || minimum_loop_iterations > maximum_loop_iterations
            || maximum_loop_iterations
                > ControlFlowExecutionConfig::MAX_CONDITIONAL_BRANCH_LOOP_ITERATIONS
        {
            return Err(invalid_config(format!(
                "control_flow_execution_config.conditional_branch_loop_iteration_count_range must be an inclusive range within 2..={}, got {minimum_loop_iterations}..={maximum_loop_iterations}",
                ControlFlowExecutionConfig::MAX_CONDITIONAL_BRANCH_LOOP_ITERATIONS,
            )));
        }
        let mut unique_branch_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .conditional_branch_operand_scenarios
        {
            if !unique_branch_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.conditional_branch_operand_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_direct_jump_link_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .direct_jump_link_scenarios
        {
            if !unique_direct_jump_link_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.direct_jump_link_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_branch_control_flow_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios
        {
            if !unique_branch_control_flow_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.conditional_branch_control_flow_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_direct_jump_control_flow_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios
        {
            if !unique_direct_jump_control_flow_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.direct_jump_control_flow_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_indirect_jump_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .indirect_jump_register_scenarios
        {
            if !unique_indirect_jump_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.indirect_jump_register_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_indirect_jump_control_flow_scenarios = std::collections::HashSet::new();
        for scenario in &self
            .control_flow_execution_config
            .indirect_jump_control_flow_scenarios
        {
            if !unique_indirect_jump_control_flow_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "control_flow_execution_config.indirect_jump_control_flow_scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        let mut unique_instruction_fetch_fault_scenarios = std::collections::HashSet::new();
        for scenario in &self.instruction_fetch_fault_config.scenarios {
            if !unique_instruction_fetch_fault_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "instruction_fetch_fault_config.scenarios contains duplicate entry {scenario:?}"
                )));
            }
        }
        if !self.instruction_fetch_fault_config.scenarios.is_empty()
            && !self
                .control_flow_execution_config
                .indirect_jump_control_flow_scenarios
                .is_empty()
        {
            return Err(invalid_config(
                "normal control_flow_execution_config.indirect_jump_control_flow_scenarios and exception-only instruction_fetch_fault_config.scenarios are mutually exclusive; clear the normal domain for an intentional fault run",
            ));
        }
        if self
            .instruction_fetch_fault_config
            .scenarios
            .contains(&IntentionalInstructionFetchFaultScenario::InstructionAccessFaultAndResume)
        {
            let fault = &self.instruction_fetch_fault_config;
            if !fault.machine_mode_csr_access {
                return Err(invalid_config(
                    "InstructionAccessFaultAndResume requires instruction_fetch_fault_config.machine_mode_csr_access=true",
                ));
            }
            let target = fault.inaccessible_target_address.ok_or_else(|| {
                invalid_config(
                    "InstructionAccessFaultAndResume requires instruction_fetch_fault_config.inaccessible_target_address",
                )
            })?;
            if !target.is_multiple_of(2) {
                return Err(invalid_config(format!(
                    "instruction_fetch_fault_config.inaccessible_target_address must be even because JALR clears bit zero, got {target:#x}"
                )));
            }
            if self.is_rv32() && target > u64::from(u32::MAX) {
                return Err(invalid_config(format!(
                    "instruction_fetch_fault_config.inaccessible_target_address {target:#x} exceeds RV32 address space"
                )));
            }
        }
        validate_unique_entries(
            "scalar_integer_execution_config.division_scenarios",
            &self.scalar_integer_execution_config.division_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.add_sub_scenarios",
            &self.scalar_integer_execution_config.add_sub_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.comparison_scenarios",
            &self.scalar_integer_execution_config.comparison_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.multiply_scenarios",
            &self.scalar_integer_execution_config.multiply_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.shift_scenarios",
            &self.scalar_integer_execution_config.shift_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.shamt_scenarios",
            &self.scalar_integer_execution_config.shamt_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.shamt_register_scenarios",
            &self
                .scalar_integer_execution_config
                .shamt_register_scenarios,
        )?;
        if self
            .scalar_integer_execution_config
            .shamt_scenarios
            .is_empty()
            != self
                .scalar_integer_execution_config
                .shamt_register_scenarios
                .is_empty()
        {
            return Err(invalid_config(
                "scalar_integer_execution_config.shamt_scenarios and shamt_register_scenarios must either both be nonempty or both be empty to opt out",
            ));
        }
        validate_unique_entries(
            "scalar_integer_execution_config.bitmanip_scenarios",
            &self.scalar_integer_execution_config.bitmanip_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.bitmanip_register_scenarios",
            &self
                .scalar_integer_execution_config
                .bitmanip_register_scenarios,
        )?;
        if self
            .scalar_integer_execution_config
            .bitmanip_scenarios
            .is_empty()
            != self
                .scalar_integer_execution_config
                .bitmanip_register_scenarios
                .is_empty()
        {
            return Err(invalid_config(
                "scalar_integer_execution_config.bitmanip_scenarios and bitmanip_register_scenarios must either both be nonempty or both be empty to opt out",
            ));
        }
        validate_unique_entries(
            "scalar_integer_execution_config.unary_bitmanip_scenarios",
            &self
                .scalar_integer_execution_config
                .unary_bitmanip_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.unary_bitmanip_register_scenarios",
            &self
                .scalar_integer_execution_config
                .unary_bitmanip_register_scenarios,
        )?;
        if self
            .scalar_integer_execution_config
            .unary_bitmanip_scenarios
            .is_empty()
            != self
                .scalar_integer_execution_config
                .unary_bitmanip_register_scenarios
                .is_empty()
        {
            return Err(invalid_config(
                "scalar_integer_execution_config.unary_bitmanip_scenarios and unary_bitmanip_register_scenarios must either both be nonempty or both be empty to opt out",
            ));
        }
        validate_unique_entries(
            "scalar_integer_execution_config.crypto_scenarios",
            &self.scalar_integer_execution_config.crypto_scenarios,
        )?;
        validate_unique_entries(
            "scalar_integer_execution_config.crypto_register_scenarios",
            &self
                .scalar_integer_execution_config
                .crypto_register_scenarios,
        )?;
        if self
            .scalar_integer_execution_config
            .crypto_scenarios
            .is_empty()
            != self
                .scalar_integer_execution_config
                .crypto_register_scenarios
                .is_empty()
        {
            return Err(invalid_config(
                "scalar_integer_execution_config.crypto_scenarios and crypto_register_scenarios must either both be nonempty or both be empty to opt out",
            ));
        }
        validate_unique_entries(
            "scalar_integer_execution_config.crypto_byte_select_values",
            &self
                .scalar_integer_execution_config
                .crypto_byte_select_values,
        )?;
        for byte_select in &self
            .scalar_integer_execution_config
            .crypto_byte_select_values
        {
            if *byte_select > 3 {
                return Err(invalid_config(format!(
                    "scalar_integer_execution_config.crypto_byte_select_values must contain only 2-bit bs encodings 0..=3, got {byte_select}"
                )));
            }
        }
        validate_unique_entries(
            "scalar_integer_execution_config.aes_key_schedule_round_numbers",
            &self
                .scalar_integer_execution_config
                .aes_key_schedule_round_numbers,
        )?;
        for round_number in &self
            .scalar_integer_execution_config
            .aes_key_schedule_round_numbers
        {
            if *round_number > 10 {
                return Err(invalid_config(format!(
                    "scalar_integer_execution_config.aes_key_schedule_round_numbers must contain only AES64KS1I rnum encodings 0..=10; 11..=15 are reserved, got {round_number}"
                )));
            }
        }
        validate_unique_entries(
            "atomic_execution_config.value_scenarios",
            &self.atomic_execution_config.value_scenarios,
        )?;
        validate_unique_entries(
            "atomic_execution_config.register_relationships",
            &self.atomic_execution_config.register_relationships,
        )?;
        if self.atomic_execution_config.value_scenarios.is_empty()
            != self
                .atomic_execution_config
                .register_relationships
                .is_empty()
        {
            return Err(invalid_config(
                "atomic_execution_config.value_scenarios and register_relationships must either both be nonempty or both be empty to opt out",
            ));
        }

        let lr_sc = &self.lr_sc_execution_config;
        let mut unique_store_conditional_scenarios = std::collections::HashSet::new();
        for scenario in &lr_sc.store_conditional_scenarios {
            if !unique_store_conditional_scenarios.insert(*scenario) {
                return Err(invalid_config(format!(
                    "lr_sc_execution_config.store_conditional_scenarios contains duplicate entry {scenario:?}"
                )));
            }
            match scenario {
                StoreConditionalScenario::ConstrainedLoopEventuallySucceeds => {
                    if !lr_sc.eventuality_region {
                        return Err(invalid_config(
                            "ConstrainedLoopEventuallySucceeds requires lr_sc_execution_config.eventuality_region=true",
                        ));
                    }
                    if !lr_sc.reservation_set_has_no_external_writers {
                        return Err(invalid_config(
                            "ConstrainedLoopEventuallySucceeds requires lr_sc_execution_config.reservation_set_has_no_external_writers=true",
                        ));
                    }
                    let retry_budget = lr_sc.constrained_loop_retry_budget.ok_or_else(|| {
                        invalid_config(
                            "ConstrainedLoopEventuallySucceeds requires lr_sc_execution_config.constrained_loop_retry_budget=Some(positive finite bound)",
                        )
                    })?;
                    if retry_budget == 0 || retry_budget > i32::MAX as u32 {
                        return Err(invalid_config(format!(
                            "lr_sc_execution_config.constrained_loop_retry_budget must be within 1..={}, got {retry_budget}",
                            i32::MAX
                        )));
                    }
                }
                StoreConditionalScenario::ForcedFailureByInterveningSc => {
                    if !lr_sc.trap_handlers_preserve_forced_failure {
                        return Err(invalid_config(
                            "ForcedFailureByInterveningSc requires lr_sc_execution_config.trap_handlers_preserve_forced_failure=true",
                        ));
                    }
                }
            }
        }
        for (field, dependency) in [
            (
                "register_dependency_config",
                &self.register_dependency_config,
            ),
            (
                "vector_register_dependency_config",
                &self.vector_register_dependency_config,
            ),
        ] {
            validate_probability(&format!("{field}.chain_ratio"), dependency.chain_ratio)?;
            let (chain_min, chain_max) = dependency.chain_length_range;
            if chain_min < 2 || chain_min > chain_max {
                return Err(invalid_config(format!(
                    "{field}.chain_length_range must satisfy 2 <= min <= max, got {chain_min}..={chain_max}"
                )));
            }
            match (
                dependency.patterns.is_empty(),
                dependency.chain_ratio == 0.0,
            ) {
                (true, true) | (false, false) => {}
                (true, false) => {
                    return Err(invalid_config(format!(
                        "{field}.patterns is empty while chain_ratio is nonzero; use patterns=[] and chain_ratio=0 to opt out"
                    )));
                }
                (false, true) => {
                    return Err(invalid_config(format!(
                        "{field}.patterns is nonempty while chain_ratio is zero; use patterns=[] and chain_ratio=0 to opt out"
                    )));
                }
            }
            let mut unique_dependency_patterns = std::collections::HashSet::new();
            for pattern in &dependency.patterns {
                if !unique_dependency_patterns.insert(*pattern) {
                    return Err(invalid_config(format!(
                        "{field}.patterns contains duplicate entry {pattern:?}"
                    )));
                }
            }
        }
        let floating = &self.floating_point_execution_config;
        let mut unique_fflags_initial_values = std::collections::HashSet::new();
        for &fflags in &floating.fflags_initial_values {
            if fflags > 0b1_1111 {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.fflags_initial_values contains bits outside the 5-bit fflags CSR: {fflags:#x}"
                )));
            }
            if !unique_fflags_initial_values.insert(fflags) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.fflags_initial_values contains duplicate value {fflags:#x}"
                )));
            }
        }
        let mut unique_dynamic_rounding_modes = std::collections::HashSet::new();
        for &frm in &self.floating_point_execution_config.dynamic_rounding_modes {
            if frm > 4 {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.dynamic_rounding_modes contains reserved frm encoding {frm}; expected 0..=4"
                )));
            }
            if !unique_dynamic_rounding_modes.insert(frm) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.dynamic_rounding_modes contains duplicate frm encoding {frm}"
                )));
            }
        }
        match (
            floating.source_value_patterns.is_empty(),
            floating.source_boxing_patterns.is_empty(),
            floating.source_scratch_memory_address_range,
        ) {
            (true, true, None) | (false, false, Some(_)) => {}
            (true, true, Some(_)) => {
                return Err(invalid_config(
                    "floating_point_execution_config.source_scratch_memory_address_range is configured while source_value_patterns and source_boxing_patterns are empty; use both lists empty and scratch None to opt out",
                ));
            }
            (false, false, None) => {
                return Err(invalid_config(
                    "floating_point_execution_config source value/boxing patterns are nonempty but source_scratch_memory_address_range is missing",
                ));
            }
            (true, false, _) => {
                return Err(invalid_config(
                    "floating_point_execution_config.source_boxing_patterns is nonempty while source_value_patterns is empty",
                ));
            }
            (false, true, _) => {
                return Err(invalid_config(
                    "floating_point_execution_config.source_value_patterns is nonempty while source_boxing_patterns is empty",
                ));
            }
        }
        let mut unique_source_patterns = std::collections::HashSet::new();
        for pattern in &floating.source_value_patterns {
            if !unique_source_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_value_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        if floating.source_value_patterns.is_empty()
            && (!floating.source_nan_payload_patterns.is_empty()
                || !floating.source_nan_signs.is_empty())
        {
            return Err(invalid_config(
                "floating_point_execution_config NaN payload/sign domains are configured while source_value_patterns is empty; clear source_nan_payload_patterns and source_nan_signs when opting out",
            ));
        }
        if floating
            .source_value_patterns
            .iter()
            .any(|pattern| pattern.is_nan())
        {
            if floating.source_nan_payload_patterns.is_empty() {
                return Err(invalid_config(
                    "floating_point_execution_config.source_value_patterns contains a directed NaN while source_nan_payload_patterns is empty",
                ));
            }
            if floating.source_nan_signs.is_empty() {
                return Err(invalid_config(
                    "floating_point_execution_config.source_value_patterns contains a directed NaN while source_nan_signs is empty",
                ));
            }
        }
        let mut unique_nan_payload_patterns = std::collections::HashSet::new();
        for pattern in &floating.source_nan_payload_patterns {
            if !unique_nan_payload_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_nan_payload_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        let mut unique_nan_signs = std::collections::HashSet::new();
        for sign in &floating.source_nan_signs {
            if !unique_nan_signs.insert(*sign) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_nan_signs contains duplicate entry {sign:?}"
                )));
            }
        }
        let mut unique_boxing_patterns = std::collections::HashSet::new();
        for pattern in &floating.source_boxing_patterns {
            if !unique_boxing_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_boxing_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        if let Some((scratch_min, scratch_max)) = floating.source_scratch_memory_address_range {
            let scratch_bytes = scratch_max
                .checked_sub(scratch_min)
                .and_then(|difference| difference.checked_add(1));
            if scratch_bytes.is_none_or(|bytes| bytes < 16) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_scratch_memory_address_range must provide at least 16 ordered bytes, got {scratch_min:#x}..={scratch_max:#x}"
                )));
            }
            if !scratch_min.is_multiple_of(16) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_scratch_memory_address_range must start on a 16-byte boundary, got {scratch_min:#x}"
                )));
            }
            if self.is_rv32() && scratch_max > u64::from(u32::MAX) {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_scratch_memory_address_range maximum {scratch_max:#x} exceeds RV32 address space"
                )));
            }
            let (ordinary_min, ordinary_max) = self.memory_access_config.memory_base_address_range;
            let (offset_min, offset_max) = self.memory_access_config.memory_offset_immediate_range;
            let ordinary_touched_min = i128::from(ordinary_min) + i128::from(offset_min);
            let ordinary_touched_max = i128::from(ordinary_max) + i128::from(offset_max) + 15;
            if i128::from(scratch_min) <= ordinary_touched_max
                && ordinary_touched_min <= i128::from(scratch_max)
            {
                return Err(invalid_config(format!(
                    "floating_point_execution_config.source_scratch_memory_address_range {scratch_min:#x}..={scratch_max:#x} overlaps ordinary memory access envelope {ordinary_touched_min:#x}..={ordinary_touched_max:#x} derived from bases {ordinary_min:#x}..={ordinary_max:#x}, offsets {offset_min}..={offset_max}, and maximum 16-byte footprint"
                )));
            }
        }
        validate_probability(
            "vector_execution_config.tail_agnostic_probability",
            self.vector_execution_config.tail_agnostic_probability,
        )?;
        validate_probability(
            "vector_execution_config.mask_agnostic_probability",
            self.vector_execution_config.mask_agnostic_probability,
        )?;
        validate_probability(
            "vector_execution_config.masked_operation_probability",
            self.vector_execution_config.masked_operation_probability,
        )?;

        let register_operand_config = &self.register_operand_config;
        register_operand_config
            .integer_register_number_ranges
            .validate("register_operand_config.integer_register_number_ranges")?;
        register_operand_config
            .floating_point_register_number_ranges
            .validate("register_operand_config.floating_point_register_number_ranges")?;
        register_operand_config
            .vector_register_number_ranges
            .validate("register_operand_config.vector_register_number_ranges")?;
        self.memory_access_config
            .memory_base_register_number_ranges
            .validate("memory_access_config.memory_base_register_number_ranges")?;
        let record_only_segments =
            &register_operand_config.record_only_integer_register_number_ranges;
        record_only_segments
            .validate("register_operand_config.record_only_integer_register_number_ranges")?;
        // Record-only registers must stay outside x0-x4 (zero/link/stack/
        // template roles) and must leave at least one distinct number so the
        // harness always has a register for CSR-read/PC-derived/sp-derived
        // captures regardless of live-operand exclusions.  RV32E leaves only
        // x5/x6/x7, so no larger floor can hold across all ISA bases.
        if record_only_segments.numbers().any(|number| number < 5) {
            return Err(invalid_config(format!(
                "register_operand_config.record_only_integer_register_number_ranges must stay outside x0-x4 because those registers have zero/link/stack/template roles, got {:?}",
                record_only_segments.as_slice(),
            )));
        }
        if record_only_segments.total_count() < 1 {
            return Err(invalid_config(format!(
                "register_operand_config.record_only_integer_register_number_ranges must cover at least one distinct register, got {}",
                record_only_segments.total_count(),
            )));
        }
        let memory_segments = &self.memory_access_config.memory_base_register_number_ranges;
        let ordinary_segments = &register_operand_config.integer_register_number_ranges;
        if let Some(number) = ordinary_segments
            .numbers()
            .find(|number| record_only_segments.contains(*number))
        {
            return Err(invalid_config(format!(
                "register_operand_config.integer_register_number_ranges overlaps register_operand_config.record_only_integer_register_number_ranges at x{number}; ordinary comparable operands/helpers and record-only results must use disjoint registers"
            )));
        }
        if let Some(number) = memory_segments
            .numbers()
            .find(|number| record_only_segments.contains(*number))
        {
            return Err(invalid_config(format!(
                "register_operand_config.record_only_integer_register_number_ranges overlaps memory_access_config.memory_base_register_number_ranges at x{number}; record-only values may only be recorded and must never become addresses"
            )));
        }
        let (address_min, address_max) = self.memory_access_config.memory_base_address_range;
        if address_min > address_max {
            return Err(invalid_config(format!(
                "memory_access_config.memory_base_address_range must be ordered, got {address_min:#x}..={address_max:#x}"
            )));
        }
        if self.is_rv32() && address_max > u64::from(u32::MAX) {
            return Err(invalid_config(format!(
                "memory_access_config.memory_base_address_range maximum {address_max:#x} exceeds RV32 address space"
            )));
        }

        let (offset_min, offset_max) = self.memory_access_config.memory_offset_immediate_range;
        if offset_min > offset_max {
            return Err(invalid_config(format!(
                "memory_access_config.memory_offset_immediate_range must be ordered, got {offset_min}..={offset_max}"
            )));
        }
        if let Some(bytes) = self.memory_access_config.cache_block_size_bytes
            && (bytes < 4 || !bytes.is_power_of_two())
        {
            return Err(invalid_config(format!(
                "memory_access_config.cache_block_size_bytes must be a power of two of at least 4, got {bytes}"
            )));
        }

        let vector = &self.vector_execution_config;
        let (active_min, active_max) = vector.active_element_count_range;
        if active_min == 0 || active_min > active_max {
            return Err(invalid_config(format!(
                "vector_execution_config.active_element_count_range must satisfy 1 <= min <= max, got {active_min}..={active_max}"
            )));
        }
        if vector.vlen_bits != 0
            && (vector.vlen_bits < 32
                || vector.vlen_bits > 65_536
                || !vector.vlen_bits.is_power_of_two())
        {
            return Err(invalid_config(format!(
                "vector_execution_config.vlen_bits must be zero (unconfigured) or an architectural power of two in 32..=65536, got {}",
                vector.vlen_bits
            )));
        }
        if vector.elen_bits != 0 && !matches!(vector.elen_bits, 8 | 16 | 32 | 64) {
            return Err(invalid_config(format!(
                "vector_execution_config.elen_bits must be zero (unconfigured) or one of 8, 16, 32, or 64, got {}",
                vector.elen_bits
            )));
        }
        if vector.vlen_bits != 0
            && vector.elen_bits != 0
            && vector.vlen_bits < u32::from(vector.elen_bits)
        {
            return Err(invalid_config(format!(
                "vector_execution_config.vlen_bits={} is smaller than elen_bits={}",
                vector.vlen_bits, vector.elen_bits
            )));
        }
        for &sew in &vector.sew_bits {
            if !matches!(sew, 8 | 16 | 32 | 64) {
                return Err(invalid_config(format!(
                    "vector_execution_config.sew_bits contains unsupported SEW {sew}"
                )));
            }
            if vector.elen_bits != 0 && sew > vector.elen_bits {
                return Err(invalid_config(format!(
                    "vector_execution_config.sew_bits contains SEW {sew} larger than ELEN {}",
                    vector.elen_bits
                )));
            }
        }
        let mut unique_sews = std::collections::HashSet::new();
        for &sew in &vector.sew_bits {
            if !unique_sews.insert(sew) {
                return Err(invalid_config(format!(
                    "vector_execution_config.sew_bits contains duplicate SEW {sew}"
                )));
            }
        }
        let mut unique_floating_sews = std::collections::HashSet::new();
        for &sew in &vector.floating_sew_bits {
            if !matches!(sew, 16 | 32 | 64) {
                return Err(invalid_config(format!(
                    "vector_execution_config.floating_sew_bits contains unsupported floating SEW {sew}"
                )));
            }
            if !vector.sew_bits.contains(&sew) {
                return Err(invalid_config(format!(
                    "vector_execution_config.floating_sew_bits contains SEW {sew} absent from sew_bits"
                )));
            }
            if vector.elen_bits != 0 && sew > vector.elen_bits {
                return Err(invalid_config(format!(
                    "vector_execution_config.floating_sew_bits contains SEW {sew} larger than ELEN {}",
                    vector.elen_bits
                )));
            }
            if !unique_floating_sews.insert(sew) {
                return Err(invalid_config(format!(
                    "vector_execution_config.floating_sew_bits contains duplicate SEW {sew}"
                )));
            }
        }
        let mut unique_lmuls = std::collections::HashSet::new();
        for &lmul in &vector.lmul_values {
            if !unique_lmuls.insert(lmul) {
                return Err(invalid_config(format!(
                    "vector_execution_config.lmul_values contains duplicate entry {lmul:?}"
                )));
            }
        }
        let mut unique_vxrm_values = std::collections::HashSet::new();
        for &vxrm in &vector.vxrm_values {
            if vxrm > 3 {
                return Err(invalid_config(format!(
                    "vector_execution_config.vxrm_values contains reserved VXRM encoding {vxrm}; expected 0..=3"
                )));
            }
            if !unique_vxrm_values.insert(vxrm) {
                return Err(invalid_config(format!(
                    "vector_execution_config.vxrm_values contains duplicate encoding {vxrm}"
                )));
            }
        }
        let mut unique_vxsat_values = std::collections::HashSet::new();
        for &vxsat in &vector.vxsat_values {
            if !unique_vxsat_values.insert(vxsat) {
                return Err(invalid_config(format!(
                    "vector_execution_config.vxsat_values contains duplicate value {vxsat}"
                )));
            }
        }
        let mut unique_vstart_strategies = std::collections::HashSet::new();
        for strategy in &vector.vstart_strategies {
            if !unique_vstart_strategies.insert(*strategy) {
                return Err(invalid_config(format!(
                    "vector_execution_config.vstart_strategies contains duplicate entry {strategy:?}"
                )));
            }
        }
        let mut unique_index_patterns = std::collections::HashSet::new();
        for pattern in &vector.index_patterns {
            if !unique_index_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "vector_execution_config.index_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        let mut unique_stride_patterns = std::collections::HashSet::new();
        for pattern in &vector.stride_patterns {
            if !unique_stride_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "vector_execution_config.stride_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        let mut unique_mask_patterns = std::collections::HashSet::new();
        for pattern in &vector.mask_patterns {
            if !unique_mask_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "vector_execution_config.mask_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        let mut unique_register_group_relationships = std::collections::HashSet::new();
        for relationship in &vector.register_group_relationships {
            if !unique_register_group_relationships.insert(*relationship) {
                return Err(invalid_config(format!(
                    "vector_execution_config.register_group_relationships contains duplicate entry {relationship:?}"
                )));
            }
        }
        let mut unique_operand_patterns = std::collections::HashSet::new();
        for pattern in &vector.operand_value_patterns {
            if !unique_operand_patterns.insert(*pattern) {
                return Err(invalid_config(format!(
                    "vector_execution_config.operand_value_patterns contains duplicate entry {pattern:?}"
                )));
            }
        }
        match (
            vector.operand_value_patterns.is_empty(),
            vector.operand_scratch_memory_address_range,
        ) {
            (true, None) | (false, Some(_)) => {}
            (true, Some(_)) => {
                return Err(invalid_config(
                    "vector_execution_config.operand_scratch_memory_address_range is configured while operand_value_patterns is empty; use both empty/None to opt out",
                ));
            }
            (false, None) => {
                return Err(invalid_config(
                    "vector_execution_config.operand_value_patterns is nonempty but operand_scratch_memory_address_range is missing",
                ));
            }
        }
        if let Some((scratch_min, scratch_max)) = vector.operand_scratch_memory_address_range {
            let scratch_bytes = scratch_max
                .checked_sub(scratch_min)
                .and_then(|difference| difference.checked_add(1));
            let required_bytes = u64::from(vector.vlen_bits / 8);
            if scratch_bytes.is_none_or(|bytes| bytes < required_bytes.max(1)) {
                return Err(invalid_config(format!(
                    "vector_execution_config.operand_scratch_memory_address_range must provide one complete VLEN-sized register ({required_bytes} bytes when configured), got {scratch_min:#x}..={scratch_max:#x}"
                )));
            }
            let store_alignment = u64::from(self.xlen_bits() / 8);
            if !scratch_min.is_multiple_of(store_alignment) {
                return Err(invalid_config(format!(
                    "vector_execution_config.operand_scratch_memory_address_range must start on an XLEN-store ({store_alignment}-byte) boundary, got {scratch_min:#x}"
                )));
            }
            if self.is_rv32() && scratch_max > u64::from(u32::MAX) {
                return Err(invalid_config(format!(
                    "vector_execution_config.operand_scratch_memory_address_range maximum {scratch_max:#x} exceeds RV32 address space"
                )));
            }
            let (ordinary_min, ordinary_max) = self.memory_access_config.memory_base_address_range;
            let (offset_min, offset_max) = self.memory_access_config.memory_offset_immediate_range;
            let ordinary_touched_min = i128::from(ordinary_min) + i128::from(offset_min);
            let ordinary_touched_max = i128::from(ordinary_max) + i128::from(offset_max) + 15;
            if i128::from(scratch_min) <= ordinary_touched_max
                && ordinary_touched_min <= i128::from(scratch_max)
            {
                return Err(invalid_config(format!(
                    "vector_execution_config.operand_scratch_memory_address_range {scratch_min:#x}..={scratch_max:#x} overlaps ordinary memory access envelope {ordinary_touched_min:#x}..={ordinary_touched_max:#x}"
                )));
            }
        }

        Ok(())
    }
}

fn invalid_config(message: impl Into<String>) -> RandomGenerationError {
    RandomGenerationError::new("RandomConfig", message)
}

fn validate_unique_entries<T>(field: &str, values: &[T]) -> Result<(), RandomGenerationError>
where
    T: std::fmt::Debug + Eq + std::hash::Hash,
{
    let mut unique = std::collections::HashSet::new();
    for value in values {
        if !unique.insert(value) {
            return Err(invalid_config(format!(
                "{field} contains duplicate entry {value:?}"
            )));
        }
    }
    Ok(())
}

fn validate_probability(field: &str, value: f64) -> Result<(), RandomGenerationError> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(invalid_config(format!(
            "{field} must be finite and in [0, 1], got {value}"
        )))
    }
}
