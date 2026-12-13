//! Typed instruction emission and exact per-site memory footprints.

use riscv_instruction_types::{
    AsmDecodeWithContext, FragmentHartSealRecord, FragmentInstructionRole,
    FragmentMustNotRetirePathRecord, FragmentPollRecord, FragmentRetryRecord, IntegerRegister,
    IsaDecodeContext, LoadImmediatePurpose,
    MultihartComparisonEffect, MultihartRecordOnlyReason, PseudoInstruction, RandomGenerationError,
    ValidatedValue, XLen, XLenImmediate,
};
use serde::{Deserialize, Serialize};

use crate::RiscvInstruction;

use super::resource::{ByteRange, ByteSet};
use super::scene_ir::SceneMemoryRole;
use super::symbolic::{AddressDomain, ScalarRange};

pub const DATA_SYMBOL: &str = riscv_instruction_types::fragments::FRAGMENT_DATA_SYMBOL;

/// Internal emission-span tag for the request-selected integer dataflow slot.
/// The span lets replay reconstruct exact GPR-version edges from the final
/// architectural instruction stream without extending `PairFragment`'s
/// public struct shape.
pub(crate) const INTEGER_DATAFLOW_SPAN_ID: &str = "scene.integer-dataflow.pre-done";
/// Main B0 register-chain random BODY. This named span distinguishes the
/// long producer/consumer chain from the common pre-DONE ALU slot.
pub(crate) const REGISTER_CHAIN_BODY_SPAN_ID: &str = "b0-register-chain-random-body";
/// Stable per-iteration spans for the B2 table-read owner-local reducer.
pub(crate) const SHARED_TABLE_READ_ITERATION_SPAN_PREFIX: &str =
    "b2-shared-table-read-iteration-";
/// Exact outer RandomBody span for B2 shared-table-read.
pub(crate) const SHARED_TABLE_READ_BODY_SPAN_ID: &str = "b2-shared-table-read-body";
/// Per-entry INIT producer spans for the B2 table's randomized payloads.
pub(crate) const B2_TABLE_INIT_PRODUCER_SPAN_PREFIX: &str =
    "b2-shared-table-init-producer-";
pub(crate) const B2_TABLE_INIT_PRODUCER_COUNT: usize = 4;
/// Exact S07 random producer -> invariant AMOOR -> ordinary consumer stream.
pub(crate) const S07_KNOWN_IMAGE_RANDOM_FLOW_SPAN_ID: &str = "s07-known-image-random-flow";
pub(crate) const S07_KNOWN_IMAGE_ITERATION_SPAN_PREFIX: &str = "s07-known-image-iteration-";
pub(crate) const S07_KNOWN_IMAGE_RESULT_CONSUMER_SPAN_ID: &str =
    "s07-known-image-result-consumer";
/// Exact V23 B0 local-call capsule, including the skip, one callee operation,
/// the TEMP-link return/call pair, caller consumer, and link cleanup.
pub(crate) const REG_LOCAL_CALL_V23_SPAN_ID: &str = "b0-register-chain-local-call-v23";
/// Exact capability-gated B0 local indirect-call capsule introduced after V30.
pub(crate) const REG_LOCAL_INDIRECT_CALL_V31_SPAN_ID: &str =
    "b0-register-chain-local-indirect-call-v31";
/// Per-operation evidence nested inside the post-skeleton S10/S11 consumers.
/// These spans are verified separately and are not logical protocol stages.
pub(crate) const ORDERED_SHARED_LOAD_CONSUMER_STEP_SPAN_ID: &str =
    "scene.ordered-shared.load-consumer.step";
/// Sealed S11 post-store payload consumer. This is an evidence span rather
/// than a Scene protocol stage; its nested steps are reconstructed from the
/// final stream before the later raced-load consumer begins.
pub(crate) const ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_SPAN_ID: &str =
    "scene.ordered-shared.store-payload-consumer";
pub(crate) const ORDERED_SHARED_STORE_PAYLOAD_CONSUMER_STEP_SPAN_ID: &str =
    "scene.ordered-shared.store-payload-consumer.step";
/// V21 S10 producer recurrence placed between the raced X load and its fixed
/// TEMP fold. The nested spans identify each emitted architectural ALU step.
pub(crate) const S10_DATA_DEPENDENCY_PRODUCER_SPAN_ID: &str = "s10-data-dependency-producer";
pub(crate) const S10_DATA_DEPENDENCY_PRODUCER_STEP_SPAN_ID: &str =
    "s10-data-dependency-producer-step";
/// V21 S11 producer recurrence placed between the raced X load and its
/// control branch. Its final GPR version is the branch source.
pub(crate) const S11_CONTROL_DEPENDENCY_PRODUCER_SPAN_ID: &str =
    "s11-control-dependency-producer";
pub(crate) const S11_CONTROL_DEPENDENCY_PRODUCER_STEP_SPAN_ID: &str =
    "s11-control-dependency-producer-step";
/// Prefix for exact S06 post-join peer-word consumer-step spans.
pub(crate) const FALSE_SHARING_PEER_CONSUMER_SPAN_PREFIX: &str =
    "s06-false-sharing-peer-consumer-step-";
/// Prefix for each pre-JOIN S06 producer/store/load/consumer pressure step.
pub(crate) const FALSE_SHARING_OWNER_STEP_SPAN_PREFIX: &str =
    "s06-false-sharing-owner-step-";
/// Narrow nested span for the S06 private scratch value produced by an
/// owner-step store/load pair. The following even-numbered owner step consumes
/// the loaded GPR version through its first ALU operation.
pub(crate) const FALSE_SHARING_SCRATCH_LOAD_SPAN_PREFIX: &str =
    "s06-false-sharing-scratch-load-step-";
/// Consumer endpoint for an S06 private scratch load from the preceding odd
/// owner step. It remains nested in the ordinary owner-step transaction.
pub(crate) const FALSE_SHARING_SCRATCH_CONSUMER_SPAN_PREFIX: &str =
    "s06-false-sharing-scratch-consumer-step-";
/// Exact V13 S01 slot consuming the post-JOIN full-word load.
pub(crate) const BYTE_LANE_WIDE_READ_CONSUMER_SPAN_ID: &str =
    "byte-lane-wide-read-consumer";
/// Prefix for exact per-iteration S01 randomized byte producer/store/load/
/// consumer slots. IDs append the hart and iteration so every owned lane
/// chain has one stable sealed source range.
pub(crate) const BYTE_LANE_RANDOM_ITERATION_SPAN_PREFIX: &str =
    "byte-lane-random-iteration-";
/// Exact S01 ordinary-GPR producer subspan nested inside each byte-lane
/// iteration's bounded store/load/consumer transaction.
pub(crate) const BYTE_LANE_RANDOM_PRODUCER_SPAN_PREFIX: &str =
    "byte-lane-random-producer-";
/// Exact V15 vector-register/private-memory round-trip evidence span.
pub(crate) const VECTOR_PRIVATE_ROUNDTRIP_SPAN_ID: &str = "vector-private-roundtrip";
/// V30 S22 ordinary-GPR consumer tail after vector state is restored.
pub(crate) const VECTOR_POST_RESTORE_GPR_CONSUMER_SPAN_ID: &str =
    "vector-post-restore-gpr-consumer";
/// V36 S22 nonzero VCSR write, alias-field readbacks and GPR consumers.
pub(crate) const VECTOR_CSR_ALIAS_DATAFLOW_SPAN_ID: &str = "vector-csr-alias-dataflow";
/// V36 S21 actual accrued FFLAGS readback-to-GPR consumer.
pub(crate) const FP_ACCRUED_FLAGS_CONSUMER_SPAN_ID: &str = "s21-fp-accrued-flags-consumer";
/// S16's randomized GPR producer that computes the invariant CAS payload.
pub(crate) const S16_CAS_PAYLOAD_PRODUCER_SPAN_ID: &str = "s16-cas-payload-producer";
pub(crate) const S16_CAS_PAYLOAD_PRODUCER_STEP_SPAN_PREFIX: &str =
    "s16-cas-payload-producer-step-";
pub(crate) const S16_CAS_RESULT_CONSUMER_SPAN_ID: &str = "s16-cas-result-consumer";
pub(crate) const S16_CAS_RESULT_CONSUMER_STEP_SPAN_PREFIX: &str =
    "s16-cas-result-consumer-step-";
pub(crate) const S16_CAS_READBACK_CONSUMER_SPAN_ID: &str = "s16-cas-readback-consumer";
pub(crate) const S16_CAS_READBACK_CONSUMER_STEP_SPAN_PREFIX: &str =
    "s16-cas-readback-consumer-step-";
/// S04's GPR consumer after the final read through the designated VA alias.
pub(crate) const S04_STATIC_ALIAS_CONSUMER_SPAN_PREFIX: &str =
    "scene.static-va-alias.consumer-";
/// S12's request-gated GPR operation that folds the raced X observation to
/// zero while retaining the PPO13 address-dependency edge.
pub(crate) const S12_PPO13_ZERO_FOLD_SPAN_ID: &str = "s12-ppo13-zero-fold";
/// V34's bounded multi-operation S12 value producer and terminal zero fold.
pub(crate) const S12_PPO13_PRODUCER_V34_SPAN_ID: &str = "s12-ppo13-address-producer-v34";
/// V28 S15 prelude kept before the protected LR/SC retry units.
pub(crate) const S15_LRSC_AUX_PRELUDE_SPAN_ID: &str = "s15-lrsc-aux-prelude";
/// V28 S15 consumer of the final successful-SC readback.
pub(crate) const S15_LRSC_AUX_CONSUMER_SPAN_ID: &str = "s15-lrsc-aux-consumer";

fn error(message: impl Into<String>) -> RandomGenerationError {
    RandomGenerationError::new("fragment emitter", message)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalEffect {
    pub ordinal: usize,
    pub destination: Option<u8>,
    pub effect: MultihartComparisonEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalAccess {
    pub local_order: u32,
    pub ordinal: usize,
    pub offset: u64,
    pub width_bytes: u8,
    pub write: bool,
    pub poll: bool,
    pub invariant: bool,
    /// Present when the architectural address is a bounded runtime value.
    /// `offset` then remains only the generator's concrete representative;
    /// permission checks must use this envelope and must not treat it as an
    /// exact read/write effect.
    pub dynamic: Option<LocalDynamicAddress>,
}

/// Symbol-relative evidence for one access through a bounded GPR address.
/// The base domain excludes the instruction displacement; the envelope
/// includes both that displacement and the complete access width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDynamicAddress {
    pub base_register: u8,
    pub displacement: i64,
    pub domain: AddressDomain,
    pub envelope: ByteRange,
}

/// A verifier-visible synchronization event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    Full,
    Release,
    Acquire,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncPoint {
    pub ordinal: usize,
    pub end_ordinal: usize,
    pub own_word: u32,
    pub peer_word: u32,
    pub offset: u64,
    pub kind: SyncKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentRegisters {
    /// Provider-relative pointers only; distinct from ordinary data and poll TEMP.
    pub address: u8,
    #[serde(default = "default_fragment_data_register")]
    pub data: u8,
    pub value: u8,
    pub result: u8,
    pub accumulator: u8,
    pub poll: u8,
    pub counter: u8,
    pub scratch: u8,
}

fn default_fragment_data_register() -> u8 {
    8
}

impl Default for FragmentRegisters {
    fn default() -> Self {
        Self {
            address: 20,
            data: 8,
            value: 9,
            result: 10,
            accumulator: 11,
            poll: 17,
            counter: 18,
            scratch: 19,
        }
    }
}

impl FragmentRegisters {
    /// Allocate four comparable data roles, three protocol TEMP roles, and a
    /// separate provider-relative address role from the configured pools.
    pub fn from_register_pools(ordinary: &[u8], record_only: &[u8]) -> Result<Self, String> {
        if ordinary.len() < 4 || record_only.len() < 4 {
            return Err("four ordinary and four record-only registers are required (three protocol TEMP plus one independent address)".into());
        }
        let roles = Self {
            address: record_only[3],
            data: ordinary[0],
            value: ordinary[1],
            result: ordinary[2],
            accumulator: ordinary[3],
            poll: record_only[0],
            counter: record_only[1],
            scratch: record_only[2],
        };
        let all: std::collections::BTreeSet<_> = roles
            .ordinary()
            .into_iter()
            .chain(roles.temporaries())
            .chain(std::iter::once(roles.address))
            .collect();
        if all.len() != 8 || all.iter().any(|r| *r < 5 || *r > 31) {
            return Err("fragment roles must be distinct and exclude x0/ra/sp/gp/tp".into());
        }
        Ok(roles)
    }

    /// Compatibility entry point; the second argument is the complete
    /// record-only pool, including the independent address register.
    pub fn validate_against(ordinary: &[u8], record_only: &[u8]) -> Result<Self, String> {
        Self::from_register_pools(ordinary, record_only)
    }

    pub fn ordinary(self) -> [u8; 4] {
        [self.data, self.value, self.result, self.accumulator]
    }

    pub fn temporaries(self) -> [u8; 3] {
        [self.poll, self.counter, self.scratch]
    }
}

pub struct HartEmitter {
    pub hart: u32,
    pub xlen: XLen,
    pub registers: FragmentRegisters,
    instructions: Vec<RiscvInstruction>,
    effects: Vec<LocalEffect>,
    accesses: Vec<LocalAccess>,
    syncs: Vec<SyncPoint>,
    roles: Vec<FragmentInstructionRole>,
    scene_spans: Vec<SceneEmissionSpan>,
    polls: Vec<FragmentPollRecord>,
    retries: Vec<FragmentRetryRecord>,
    seal: Option<FragmentHartSealRecord>,
    values: super::symbolic::RegisterValues,
    permanent_temporaries: super::resource::RegSet,
    /// New isolated streams may randomize the source-register positions of a
    /// binary GPR operation. Keep this disabled for legacy replay streams.
    randomize_binary_source_order: bool,
    /// Current isolated ALU generation additionally samples useful immediate
    /// boundaries; older schemes retain their historical values.
    randomize_boundary_alu_immediates: bool,
    /// Ordinary ALU helper calls in the fixed/off scene body are required
    /// scenario steps. Positive randomized-slot instances classify the same
    /// helper calls as RandomBody.
    default_alu_role: FragmentInstructionRole,
    ordinal: usize,
}

/// Emitter output plus abstract register/memory facts needed to undo a slot
/// whose candidate is rejected after it has begun emitting. Scene-span IDs
/// are appended only on successful close; coverage is reconstructed later
/// from committed output rather than reserved during emission.
pub(crate) struct EmitterCheckpoint {
    hart: u32,
    xlen: XLen,
    registers: FragmentRegisters,
    instruction_len: usize,
    effects: Vec<LocalEffect>,
    accesses: Vec<LocalAccess>,
    syncs: Vec<SyncPoint>,
    roles: Vec<FragmentInstructionRole>,
    scene_spans: Vec<SceneEmissionSpan>,
    polls: Vec<FragmentPollRecord>,
    retries: Vec<FragmentRetryRecord>,
    seal: Option<FragmentHartSealRecord>,
    values: super::symbolic::RegisterValues,
    permanent_temporaries: super::resource::RegSet,
    randomize_binary_source_order: bool,
    randomize_boundary_alu_immediates: bool,
    default_alu_role: FragmentInstructionRole,
    ordinal: usize,
}

/// Emitter-owned ordinal range for one emitted slot. The range is half-open
/// and refers only to traceable architectural instructions, using the same
/// local ordinals as the sealed hart stream. Internal evidence spans may be
/// consumed by manifest reconstruction without becoming logical protocol
/// stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneEmissionSpan {
    pub slot_id: String,
    pub first_ordinal: usize,
    pub end_ordinal: usize,
}

impl HartEmitter {
    pub fn new(hart: u32, xlen: XLen, registers: FragmentRegisters) -> Self {
        Self {
            hart,
            xlen,
            registers,
            instructions: Vec::new(),
            effects: Vec::new(),
            accesses: Vec::new(),
            syncs: Vec::new(),
            roles: Vec::new(),
            scene_spans: Vec::new(),
            polls: Vec::new(),
            retries: Vec::new(),
            seal: None,
            values: super::symbolic::RegisterValues::new_with_xlen(xlen),
            permanent_temporaries: super::resource::RegSet::from_numbers(&registers.temporaries()),
            randomize_binary_source_order: false,
            randomize_boundary_alu_immediates: false,
            default_alu_role: FragmentInstructionRole::RandomBody,
            ordinal: 0,
        }
    }

    /// Enable seed-driven operand-position diversity for ordinary scalar GPR
    /// binary operations. The caller owns the random stream so replay remains
    /// deterministic and isolated by fragment slot.
    pub(crate) fn set_randomize_binary_source_order(&mut self, enabled: bool) {
        self.randomize_binary_source_order = enabled;
    }

    pub(crate) fn randomize_binary_source_order(&self) -> bool {
        self.randomize_binary_source_order
    }

    pub(crate) fn set_randomize_boundary_alu_immediates(&mut self, enabled: bool) {
        self.randomize_boundary_alu_immediates = enabled;
    }

    pub(crate) fn randomize_boundary_alu_immediates(&self) -> bool {
        self.randomize_boundary_alu_immediates
    }

    pub(crate) fn set_default_alu_role(&mut self, role: FragmentInstructionRole) {
        self.default_alu_role = role;
    }

    pub(crate) fn default_alu_role(&self) -> FragmentInstructionRole {
        self.default_alu_role
    }

    /// The program keeps this identity fixed across all fragments. In
    /// particular the complete TEMP seed is record-only even when a register
    /// is not one of this emitter's three synchronization roles.
    pub fn set_permanent_temporaries(&mut self, registers: &super::resource::RegSet) {
        self.permanent_temporaries = registers.clone();
    }

    pub fn into_fragment_parts(
        self,
    ) -> (
        Vec<RiscvInstruction>,
        Vec<LocalEffect>,
        Vec<LocalAccess>,
        Vec<SyncPoint>,
    ) {
        (self.instructions, self.effects, self.accesses, self.syncs)
    }

    pub fn instructions(&self) -> &[RiscvInstruction] {
        &self.instructions
    }
    pub(crate) fn register_version(&self, register: u8) -> super::symbolic::RegisterVersion {
        self.values.version(register)
    }
    pub(crate) fn register_knowledge(&self, register: u8) -> super::symbolic::RegisterKnowledge {
        self.values.knowledge(register)
    }
    /// Current conservative symbol-relative address range for `register`, if
    /// its value was built from a deterministic data-symbol address.
    pub fn address_domain(&self, register: u8) -> Option<AddressDomain> {
        self.values.address_domain(register)
    }
    /// Current conservative numeric interval for a deterministic GPR.
    pub fn scalar_range(&self, register: u8) -> Option<ScalarRange> {
        self.values.scalar_range(register)
    }

    /// Retain a conservative range for a deterministic, masked selector even
    /// when the current generation seed lets the lightweight evaluator fold
    /// the selector to one exact value. The symbolic state checks the
    /// existing range before forgetting that exact value, so this cannot make
    /// an out-of-range or architecturally nondeterministic source look safe.
    pub(crate) fn widen_deterministic_scalar_range(
        &mut self,
        register: u8,
        maximum: u64,
    ) -> Result<(), RandomGenerationError> {
        if self
            .values
            .widen_deterministic_scalar_range(register, maximum)
        {
            Ok(())
        } else {
            Err(error(format!(
                "x{register} has no deterministic value within the requested selector bound 0..={maximum} (knowledge: {:?}, range: {:?})",
                self.values.knowledge(register),
                self.values.scalar_range(register)
            )))
        }
    }

    /// Validate every possible access made through a bounded symbol-relative
    /// base. The returned interval is a conservative byte envelope; callers
    /// can use it for permission accounting even when the address domain has
    /// holes. This helper rejects a domain unless one authorized private range
    /// contains the complete envelope.
    pub fn validate_private_address_domain(
        &self,
        base_register: u8,
        displacement: i64,
        width_bytes: u8,
        required_alignment: u8,
        authorized_private: &ByteSet,
    ) -> Result<ByteRange, RandomGenerationError> {
        let domain = self.values.address_domain(base_register).ok_or_else(|| {
            error(format!(
                "x{base_register} has no deterministic bounded data address"
            ))
        })?;
        if width_bytes == 0 || required_alignment == 0 || !required_alignment.is_power_of_two() {
            return Err(error(
                "bounded private access needs a nonzero width and power-of-two alignment",
            ));
        }
        if !authorized_private.is_canonical_within(65_536) {
            return Err(error(
                "bounded private access requires a canonical in-object permission set",
            ));
        }
        let shift = |offset: u64| {
            if displacement >= 0 {
                offset.checked_add(displacement as u64)
            } else {
                offset.checked_sub(displacement.unsigned_abs())
            }
        };
        let minimum = shift(domain.minimum_offset)
            .ok_or_else(|| error("bounded private address underflows its data object"))?;
        let maximum = shift(domain.maximum_offset)
            .ok_or_else(|| error("bounded private address underflows its data object"))?;
        let alignment = u64::from(required_alignment);
        if minimum % alignment != 0
            || (domain.step_bytes != 0 && domain.step_bytes % alignment != 0)
        {
            return Err(error(format!(
                "bounded private address is not guaranteed to be {required_alignment}-byte aligned"
            )));
        }
        let end = maximum
            .checked_add(u64::from(width_bytes))
            .ok_or_else(|| error("bounded private access byte range overflows"))?;
        let envelope = ByteRange {
            start: minimum,
            end,
        };
        if end > 65_536 || !authorized_private.contains_range(envelope) {
            return Err(error(format!(
                "bounded private access envelope [{minimum}, {end}) escapes its authorized range"
            )));
        }
        Ok(envelope)
    }
    pub fn accesses(&self) -> &[LocalAccess] {
        &self.accesses
    }
    pub fn syncs(&self) -> &[SyncPoint] {
        &self.syncs
    }
    pub fn roles(&self) -> &[FragmentInstructionRole] {
        &self.roles
    }
    pub(crate) fn scene_spans(&self) -> &[SceneEmissionSpan] {
        &self.scene_spans
    }
    /// Emit one named slot and capture its actual architectural instruction
    /// range. Failed bodies abort fragment construction, so only completed
    /// ranges can reach a manifest.
    pub(crate) fn with_scene_span<T, E>(
        &mut self,
        slot_id: &'static str,
        body: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_scene_span_named(slot_id, body)
    }

    /// Named variant for bounded per-step spans whose stable IDs include the
    /// step index. The ID records evidence only and does not affect emission.
    pub(crate) fn with_scene_span_named<T, E>(
        &mut self,
        slot_id: impl Into<String>,
        body: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let checkpoint = self.checkpoint();
        let first_ordinal = self.ordinal;
        let slot_id = slot_id.into();
        match body(self) {
            Ok(result) => {
                self.scene_spans.push(SceneEmissionSpan {
                    slot_id,
                    first_ordinal,
                    end_ordinal: self.ordinal,
                });
                Ok(result)
            }
            Err(error) => {
                // A caller may choose to reject just this candidate and keep
                // building the enclosing fragment. Restore the complete
                // emitter-owned abstract state and observations before it
                // does so; never leave an unspanned partial slot behind.
                self.rollback(checkpoint);
                Err(error)
            }
        }
    }

    /// Record a completed per-step source range without wrapping the builder's
    /// existing emission loop in another closure. This is used only after the
    /// whole step has emitted successfully; its enclosing candidate
    /// transaction still rolls the span back with every other emitter fact.
    pub(crate) fn record_scene_span_from(
        &mut self,
        slot_id: impl Into<String>,
        first_ordinal: usize,
    ) -> Result<(), RandomGenerationError> {
        if first_ordinal > self.ordinal {
            return Err(error("scene span begins after its completed emission range"));
        }
        self.scene_spans.push(SceneEmissionSpan {
            slot_id: slot_id.into(),
            first_ordinal,
            end_ordinal: self.ordinal,
        });
        Ok(())
    }

    /// Emit one randomized named slot as an emitter/RNG transaction and
    /// capture its actual architectural instruction range. If the body is
    /// rejected, restore both the emitter and the exact pre-slot random
    /// stream so a retry produces the same candidate.
    pub(crate) fn with_scene_span_rng<T, E>(
        &mut self,
        slot_id: &'static str,
        rng: &mut super::rng::SplitMix64,
        body: impl FnOnce(&mut Self, &mut super::rng::SplitMix64) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_scene_span_rng_state(slot_id, rng, &mut (), |emitter, rng, _| {
            body(emitter, rng)
        })
    }

    /// Transactionally emit a randomized slot whose planner has mutable state
    /// outside the emitter (for example an opcode-cycle cursor or a carried
    /// producer/consumer relation label). The checkpoint covers the emitter's
    /// register versions, byte provenance/accesses, effects and Scene spans,
    /// plus the slot RNG and caller-owned cloneable state. A rejected slot
    /// restores all three before returning the error.
    pub(crate) fn with_scene_span_rng_state<T, E, S: Clone>(
        &mut self,
        slot_id: &'static str,
        rng: &mut super::rng::SplitMix64,
        state: &mut S,
        body: impl FnOnce(&mut Self, &mut super::rng::SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_scene_span_named_rng_state(slot_id, rng, state, body)
    }

    /// Dynamic-ID variant for bounded per-iteration randomized slots. The
    /// identifier is still evidence-only; instruction, abstract-state, RNG,
    /// and caller-owned state rollback matches the static-ID transaction.
    pub(crate) fn with_scene_span_named_rng_state<T, E, S: Clone>(
        &mut self,
        slot_id: impl Into<String>,
        rng: &mut super::rng::SplitMix64,
        state: &mut S,
        body: impl FnOnce(&mut Self, &mut super::rng::SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        let checkpoint = self.checkpoint();
        let rng_checkpoint = rng.clone();
        let state_checkpoint = state.clone();
        let first_ordinal = self.ordinal;
        let slot_id = slot_id.into();
        match body(self, rng, state) {
            Ok(result) => {
                self.scene_spans.push(SceneEmissionSpan {
                    slot_id,
                    first_ordinal,
                    end_ordinal: self.ordinal,
                });
                Ok(result)
            }
            Err(error) => {
                self.rollback(checkpoint);
                *rng = rng_checkpoint;
                *state = state_checkpoint;
                Err(error)
            }
        }
    }

    /// Attempt one randomized instruction candidate as an emitter/RNG
    /// transaction. A failed operand/effect/postcondition check restores the
    /// exact pre-candidate GPR versions, byte-write provenance, trace metadata,
    /// and random stream; success commits by retaining the appended state.
    pub(crate) fn with_candidate<T, E>(
        &mut self,
        rng: &mut super::rng::SplitMix64,
        body: impl FnOnce(&mut Self, &mut super::rng::SplitMix64) -> Result<T, E>,
    ) -> Result<T, E> {
        let checkpoint = self.checkpoint();
        let rng_checkpoint = rng.clone();
        match body(self, rng) {
            Ok(result) => Ok(result),
            Err(error) => {
                self.rollback(checkpoint);
                *rng = rng_checkpoint;
                Err(error)
            }
        }
    }

    pub(crate) fn checkpoint(&self) -> EmitterCheckpoint {
        EmitterCheckpoint {
            hart: self.hart,
            xlen: self.xlen,
            registers: self.registers,
            instruction_len: self.instructions.len(),
            effects: self.effects.clone(),
            accesses: self.accesses.clone(),
            syncs: self.syncs.clone(),
            roles: self.roles.clone(),
            scene_spans: self.scene_spans.clone(),
            polls: self.polls.clone(),
            retries: self.retries.clone(),
            seal: self.seal.clone(),
            values: self.values.clone(),
            permanent_temporaries: self.permanent_temporaries.clone(),
            randomize_binary_source_order: self.randomize_binary_source_order,
            randomize_boundary_alu_immediates: self.randomize_boundary_alu_immediates,
            default_alu_role: self.default_alu_role,
            ordinal: self.ordinal,
        }
    }

    pub(crate) fn rollback(&mut self, checkpoint: EmitterCheckpoint) {
        self.hart = checkpoint.hart;
        self.xlen = checkpoint.xlen;
        self.registers = checkpoint.registers;
        self.instructions.truncate(checkpoint.instruction_len);
        self.effects = checkpoint.effects;
        self.accesses = checkpoint.accesses;
        self.syncs = checkpoint.syncs;
        self.roles = checkpoint.roles;
        self.scene_spans = checkpoint.scene_spans;
        self.polls = checkpoint.polls;
        self.retries = checkpoint.retries;
        self.seal = checkpoint.seal;
        self.values = checkpoint.values;
        self.permanent_temporaries = checkpoint.permanent_temporaries;
        self.randomize_binary_source_order = checkpoint.randomize_binary_source_order;
        self.randomize_boundary_alu_immediates = checkpoint.randomize_boundary_alu_immediates;
        self.default_alu_role = checkpoint.default_alu_role;
        self.ordinal = checkpoint.ordinal;
    }
    pub fn polls(&self) -> &[FragmentPollRecord] {
        &self.polls
    }
    pub fn retries(&self) -> &[FragmentRetryRecord] {
        &self.retries
    }
    pub fn architectural_instruction(&mut self, text: &str) -> Result<(), RandomGenerationError> {
        self.instruction(text, None, None)
    }
    pub fn lr_sc_retry(
        &mut self,
        width: u8,
        offset: u64,
        new_value: u8,
        stem: &str,
        guaranteed_success_attempt_bound: u16,
    ) -> Result<(), RandomGenerationError> {
        if !(1..=256).contains(&guaranteed_success_attempt_bound) {
            return Err(error("LR/SC successful-attempt bound must be in 1..=256"));
        }
        let suffix = match (width, self.xlen) {
            (4, _) => "w",
            (8, XLen::X64) => "d",
            _ => {
                return Err(error(
                    "the constrained retry profile admits W on RV32/RV64 and D on RV64",
                ));
            }
        };
        let r = self.registers;
        self.byte_address_at(offset)?;
        let label = format!("{stem}_h{}_retry", self.hart);
        self.label(label.clone());
        let lr = self.ordinal;
        self.instruction(
            &format!("lr.{suffix} x{}, (x{})", r.counter, r.address),
            Some(r.counter),
            Some(MultihartComparisonEffect::RecordOnlyRegister {
                reason: MultihartRecordOnlyReason::ConfiguredRecordOnly,
            }),
        )?;
        self.record_access(offset, width, false, false);
        self.instruction(
            &format!("sc.{suffix} x{}, x{new_value}, (x{})", r.scratch, r.address),
            Some(r.scratch),
            Some(MultihartComparisonEffect::RecordOnlyRegister {
                reason: MultihartRecordOnlyReason::ConfiguredRecordOnly,
            }),
        )?;
        self.record_access(offset, width, true, false);
        self.branch_not_zero(r.scratch, label);
        for role in &mut self.roles[lr..self.ordinal] {
            *role = FragmentInstructionRole::Retry;
        }
        self.retries.push(FragmentRetryRecord {
            hart_id: self.hart,
            lr_ordinal: lr,
            sc_ordinal: lr + 1,
            branch_ordinal: lr + 2,
            exit_ordinal: lr + 3,
            byte_offset: offset,
            width_bytes: width,
            old_register: r.counter,
            status_register: r.scratch,
            new_value_register: new_value,
            guaranteed_success_attempt_bound: Some(guaranteed_success_attempt_bound),
        });
        Ok(())
    }
    /// The existing handler skips this precise load without a destination
    /// write. Full skeleton validation independently checks the old value.
    pub(crate) fn mark_expected_trap(
        &mut self,
        ordinal: usize,
        destination: u8,
        old_value: u64,
    ) -> Result<(), RandomGenerationError> {
        if ordinal + 1 != self.ordinal
            || self.roles.get(ordinal) != Some(&FragmentInstructionRole::ExpectedTrap)
        {
            return Err(error(
                "expected trap must identify the immediately preceding skipped load",
            ));
        }
        if self.values.0[destination as usize] != super::symbolic::Value::Constant(old_value) {
            return Err(error(
                "expected-trap load must preserve the exact pre-instruction destination value",
            ));
        }
        self.effects.retain(|effect| effect.ordinal != ordinal);
        Ok(())
    }
    /// Dynamic code writes are observed through their version manifest. Do not
    /// propagate the old source-stream value past the indirect call.
    pub(crate) fn invalidate_dynamic_result(&mut self, register: u8) {
        self.values.invalidate_after_write(register);
    }
    pub fn seal(&self) -> Option<&FragmentHartSealRecord> {
        self.seal.as_ref()
    }
    pub fn traceable_count(&self) -> usize {
        self.ordinal
    }

    pub fn decode_context(&self) -> IsaDecodeContext {
        match self.xlen {
            XLen::X32 => IsaDecodeContext::RV32,
            XLen::X64 => IsaDecodeContext::RV64,
        }
    }

    pub fn reg(&self, number: u8) -> Result<IntegerRegister, RandomGenerationError> {
        IntegerRegister::new(number).map_err(|e| error(e.to_string()))
    }

    pub fn push(
        &mut self,
        instruction: RiscvInstruction,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
    ) {
        self.push_with_role(
            instruction,
            destination,
            effect,
            FragmentInstructionRole::RequiredStep,
        );
    }

    /// Append an instruction with an explicit source role. Randomized scene
    /// operations use this to keep their provenance distinct from fixed
    /// protocol and scenario steps in the sealed manifest. Poll and
    /// MUST_NOT_RETIRE are reserved for their fixed validating helpers and
    /// are demoted if supplied through this general-purpose entry point.
    pub fn push_with_role(
        &mut self,
        instruction: RiscvInstruction,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
        role: FragmentInstructionRole,
    ) {
        // A role value alone must never turn an ordinary generated operation
        // into an unretired path. Callers that intentionally build such a
        // path must use `push_must_not_retire_path`, which emits and records
        // its fixed guard as part of the same operation.
        let role = if matches!(
            role,
            FragmentInstructionRole::MustNotRetire | FragmentInstructionRole::Poll
        ) {
            // These roles are minted only by their fixed, validating
            // emitters. A caller-supplied role must not bypass the
            // corresponding architectural/control-flow contract.
            FragmentInstructionRole::RequiredStep
        } else {
            role
        };
        self.push_with_role_inner(instruction, destination, effect, role);
    }

    fn push_with_role_inner(
        &mut self,
        instruction: RiscvInstruction,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
        role: FragmentInstructionRole,
    ) {
        if super::is_traceable(&instruction) {
            if role == FragmentInstructionRole::MustNotRetire {
                // This source site exists only to describe wrong-path
                // behavior. It cannot establish a register version or an
                // architectural write/access in the sealed effect summary.
            } else if role == FragmentInstructionRole::ExpectedTrap {
                // The configured handler skips this instruction. Keep the
                // destination at its pre-trap version and do not create a
                // normal write effect or a successful-load provenance edge.
                self.values.clear_last_memory_read_sources();
            } else {
                let operands =
                    riscv_instruction_types::RuntimeOperandAccess::register_operands(&instruction);
                let inferred_destination = operands
                    .iter()
                    .find(|operand| {
                        operand.usage == riscv_instruction_types::RuntimeOperandUsage::Destination
                            && operand.register.bank
                                == riscv_instruction_types::RegisterBank::Integer
                            && operand.register.physical_number != 0
                    })
                    .map(|operand| operand.register.physical_number);
                if role == FragmentInstructionRole::Poll {
                    self.values
                        .advance_at_with_verified_poll(&instruction, self.ordinal);
                } else if role == FragmentInstructionRole::RandomBody
                    && super::validate::random_body_may_raise_skippable_exception(&instruction)
                {
                    self.values
                        .advance_with_exception_skip_at(&instruction, self.ordinal);
                } else {
                    self.values.advance_at(&instruction, self.ordinal);
                }
                if let Some(register) = destination.or(inferred_destination) {
                    let mut effect =
                        effect.unwrap_or(MultihartComparisonEffect::ComparableRegister);
                    if let super::symbolic::Value::Address(offset) =
                        self.values.0[register as usize]
                    {
                        effect = MultihartComparisonEffect::RelocatedAddress {
                            symbol: DATA_SYMBOL.into(),
                            addend: offset as i64,
                        };
                    }
                    if register != self.registers.address
                        && self.permanent_temporaries.contains(register)
                    {
                        effect = MultihartComparisonEffect::RecordOnlyRegister {
                            reason: MultihartRecordOnlyReason::ConfiguredRecordOnly,
                        };
                    }
                    self.effects.push(LocalEffect {
                        ordinal: self.ordinal,
                        destination: Some(register),
                        effect,
                    });
                }
            }
            self.roles.push(role);
            self.ordinal += 1;
        }
        self.instructions.push(instruction);
    }

    /// Emit a source-level node that must remain on a statically skipped path.
    /// The operation is deliberately indivisible: an unconditional local
    /// `beq x0, x0, resume`, the designated source instruction, and its resume
    /// label are emitted together and persisted in the active hart seal.
    /// Generic randomized emitters cannot assign this role through
    /// `push_with_role`.
    pub fn push_must_not_retire_path(
        &mut self,
        instruction: RiscvInstruction,
        resume_label: impl Into<String>,
    ) -> Result<(), RandomGenerationError> {
        if !super::is_traceable(&instruction) {
            return Err(error(
                "a MUST_NOT_RETIRE path node must be one traceable source instruction",
            ));
        }
        let Some(seal) = self.seal.as_ref() else {
            return Err(error("a MUST_NOT_RETIRE path must be inside a sealed BODY"));
        };
        if seal.end != 0 || self.ordinal < seal.body_start {
            return Err(error("a MUST_NOT_RETIRE path must be emitted before DONE"));
        }
        let resume_label = resume_label.into();
        let guard_ordinal = self.ordinal;
        self.conditional_branch("beq", 0, Some(0), resume_label.clone())?;
        let instruction_ordinal = self.ordinal;
        self.push_with_role_inner(
            instruction,
            None,
            None,
            FragmentInstructionRole::MustNotRetire,
        );
        self.label(resume_label);
        let resume_ordinal = self.ordinal;
        let seal = self
            .seal
            .as_mut()
            .ok_or_else(|| error("MUST_NOT_RETIRE path lost its active hart seal"))?;
        seal.must_not_retire_paths
            .push(FragmentMustNotRetirePathRecord {
                guard_ordinal,
                instruction_ordinal,
                resume_ordinal,
            });
        Ok(())
    }

    pub fn instruction(
        &mut self,
        text: &str,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
    ) -> Result<(), RandomGenerationError> {
        self.instruction_with_role(
            text,
            destination,
            effect,
            FragmentInstructionRole::RequiredStep,
        )
    }

    fn instruction_with_role(
        &mut self,
        text: &str,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        let decoded = RiscvInstruction::decode_asm_with_context(text, self.decode_context())
            .map_err(|e| error(format!("cannot decode `{text}`: {e}")))?;
        if role == FragmentInstructionRole::Poll {
            // This private path is used only by the fixed `wait_raw` helper.
            // Public arbitrary-role emission demotes Poll to RequiredStep.
            self.push_with_role_inner(decoded, destination, effect, role);
        } else {
            self.push_with_role(decoded, destination, effect, role);
        }
        Ok(())
    }

    /// Emit an ordinary instruction for an executable memory slot. Keep the
    /// broader role-aware helper private so scenario builders cannot mint
    /// Poll, expected-trap, or MUST_NOT_RETIRE roles.
    pub(crate) fn instruction_with_memory_slot_role(
        &mut self,
        text: &str,
        destination: Option<u8>,
        effect: Option<MultihartComparisonEffect>,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if !matches!(
            role,
            FragmentInstructionRole::RequiredStep | FragmentInstructionRole::RandomBody
        ) {
            return Err(error("memory-slot instructions require an executable source role"));
        }
        self.instruction_with_role(text, destination, effect, role)
    }

    pub fn helper(&mut self, text: &str) -> Result<(), RandomGenerationError> {
        if !text.starts_with("fence ") && text != "fence.i" && !text.starts_with("sfence.vma ") {
            return Err(error(
                "an unclassified helper must not write registers or access data",
            ));
        }
        self.instruction(text, None, None)
    }

    pub fn pseudo(&mut self, pseudo: PseudoInstruction) {
        self.push(RiscvInstruction::Pseudo(pseudo), None, None);
    }
    pub fn label(&mut self, name: impl Into<String>) {
        self.pseudo(PseudoInstruction::Label { name: name.into() });
    }
    pub fn branch_not_zero(&mut self, register: u8, label: impl Into<String>) {
        self.pseudo(PseudoInstruction::BranchNotZero {
            rs: self.reg(register).expect("validated role"),
            label: label.into(),
        });
    }
    /// Emit one of the base-I two-register conditional branches to a local
    /// label. Sealed-fragment validation subsequently proves that the label is
    /// a forward edge in the fixed `dependent-branch` or `forward-diamond`
    /// shape; arbitrary control-flow targets never enter this helper.
    pub fn conditional_branch(
        &mut self,
        mnemonic: &str,
        rs1: u8,
        rs2: Option<u8>,
        label: impl Into<String>,
    ) -> Result<(), RandomGenerationError> {
        let rs1 = self.reg(rs1)?;
        let rs2 = rs2.map(|register| self.reg(register)).transpose()?;
        let label = label.into();
        if !label.starts_with(".L") {
            return Err(error("conditional branch targets must be local labels"));
        }
        self.pseudo(PseudoInstruction::ConditionalBranch {
            mnemonic: mnemonic.to_string(),
            rs1,
            rs2,
            label,
        });
        Ok(())
    }
    pub fn jump(&mut self, label: impl Into<String>) {
        self.pseudo(PseudoInstruction::Jump {
            label: label.into(),
        });
    }

    pub fn li(
        &mut self,
        rd: u8,
        value: u64,
        record_only: Option<MultihartRecordOnlyReason>,
    ) -> Result<(), RandomGenerationError> {
        let immediate = match self.xlen {
            XLen::X32 => XLenImmediate::X32(value as u32 as i32),
            XLen::X64 => XLenImmediate::X64(value as i64),
        };
        self.push(
            RiscvInstruction::Pseudo(PseudoInstruction::LoadImmediate {
                rd: self.reg(rd)?,
                immediate,
                purpose: LoadImmediatePurpose::Generic,
            }),
            Some(rd),
            Some(match record_only {
                Some(reason) => MultihartComparisonEffect::RecordOnlyRegister { reason },
                None => MultihartComparisonEffect::ComparableRegister,
            }),
        );
        Ok(())
    }

    pub fn data_address_at(&mut self, offset: u64) -> Result<(), RandomGenerationError> {
        self.byte_address_at(offset)
    }
    pub fn byte_address_at(&mut self, offset: u64) -> Result<(), RandomGenerationError> {
        self.address_into(self.registers.address, offset)
    }

    fn address_into(&mut self, rd: u8, offset: u64) -> Result<(), RandomGenerationError> {
        if offset >= 65_536 {
            return Err(error("fragment offset exceeds the 64 KiB object bound"));
        }
        self.push(
            RiscvInstruction::Pseudo(PseudoInstruction::LoadLabelAddress {
                rd: self.reg(rd)?,
                label: DATA_SYMBOL.to_string(),
            }),
            Some(rd),
            Some(MultihartComparisonEffect::RelocatedAddress {
                symbol: DATA_SYMBOL.into(),
                addend: 0,
            }),
        );
        let mut added = 0u64;
        loop {
            let delta = (offset - added).min(2047);
            added += delta;
            self.instruction(
                &format!("addi x{rd}, x{rd}, {delta}"),
                Some(rd),
                Some(MultihartComparisonEffect::RelocatedAddress {
                    symbol: DATA_SYMBOL.into(),
                    addend: added as i64,
                }),
            )?;
            if added == offset {
                break;
            }
        }
        Ok(())
    }

    pub fn load(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        offset: u64,
        record_only: bool,
    ) -> Result<(), RandomGenerationError> {
        self.load_from(
            rd,
            self.registers.address,
            width,
            signed,
            0,
            offset,
            record_only,
            false,
            FragmentInstructionRole::RequiredStep,
        )
    }

    /// Emit a scalar load with the source role assigned by its randomized
    /// owning slot. Fixed scenario reads continue to use `load`.
    pub(crate) fn load_with_role(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        offset: u64,
        record_only: bool,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if !matches!(
            role,
            FragmentInstructionRole::RequiredStep | FragmentInstructionRole::RandomBody
        ) {
            return Err(error("slot load requires an executable source role"));
        }
        self.load_from(
            rd,
            self.registers.address,
            width,
            signed,
            0,
            offset,
            record_only,
            false,
            role,
        )
    }

    /// Emit a scalar load from the fragment's current address register plus a
    /// small fixed displacement. The caller supplies the representative
    /// symbol-relative offset separately so bounded dynamic accesses can keep
    /// their permission envelope attached to the architectural instruction.
    pub(crate) fn load_displaced(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        displacement: u64,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        if displacement > 2047 {
            return Err(error("load displacement outside I-immediate range"));
        }
        self.load_from(
            rd,
            self.registers.address,
            width,
            signed,
            displacement,
            offset,
            false,
            false,
            FragmentInstructionRole::RequiredStep,
        )
    }

    pub(crate) fn load_expected_trap(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        self.load_from(
            rd,
            self.registers.address,
            width,
            signed,
            0,
            offset,
            false,
            false,
            FragmentInstructionRole::ExpectedTrap,
        )
    }

    fn load_from(
        &mut self,
        rd: u8,
        base: u8,
        width: u8,
        signed: bool,
        displacement: u64,
        offset: u64,
        record_only: bool,
        poll: bool,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if poll != (role == FragmentInstructionRole::Poll) {
            return Err(error(
                "poll role is reserved for the fixed successful-token wait helper",
            ));
        }
        let mnemonic = match (width, signed, self.xlen) {
            (1, true, _) => "lb",
            (1, false, _) => "lbu",
            (2, true, _) => "lh",
            (2, false, _) => "lhu",
            (4, false, XLen::X64) => "lwu",
            (4, _, _) => "lw",
            (8, _, XLen::X64) => "ld",
            _ => return Err(error("invalid load width for XLEN")),
        };
        self.instruction_with_role(
            &format!("{mnemonic} x{rd}, {displacement}(x{base})"),
            Some(rd),
            Some(if record_only {
                MultihartComparisonEffect::RecordOnlyRegister {
                    reason: MultihartRecordOnlyReason::ConfiguredRecordOnly,
                }
            } else {
                MultihartComparisonEffect::ComparableRegister
            }),
            role,
        )?;
        self.record_access(offset, width, false, poll);
        Ok(())
    }

    pub fn store(&mut self, rs: u8, width: u8, offset: u64) -> Result<(), RandomGenerationError> {
        self.store_from(rs, self.registers.address, width, 0, offset)
    }

    /// Emit a scalar store with the source role assigned by its randomized
    /// owning slot. Fixed scenario writes continue to use `store`.
    pub(crate) fn store_with_role(
        &mut self,
        rs: u8,
        width: u8,
        offset: u64,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if !matches!(
            role,
            FragmentInstructionRole::RequiredStep | FragmentInstructionRole::RandomBody
        ) {
            return Err(error("slot store requires an executable source role"));
        }
        self.store_from_with_role(rs, self.registers.address, width, 0, offset, role)
    }

    /// Emit a scalar store from the fragment's current address register plus
    /// a small fixed displacement. The caller supplies the representative
    /// symbol-relative offset separately so bounded dynamic accesses can keep
    /// their permission envelope attached to the architectural instruction.
    pub(crate) fn store_displaced(
        &mut self,
        rs: u8,
        width: u8,
        displacement: u64,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        if displacement > 2047 {
            return Err(error("store displacement outside S-immediate range"));
        }
        self.store_from(rs, self.registers.address, width, displacement, offset)
    }

    fn store_from(
        &mut self,
        rs: u8,
        base: u8,
        width: u8,
        displacement: u64,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        self.store_from_with_role(
            rs,
            base,
            width,
            displacement,
            offset,
            FragmentInstructionRole::RequiredStep,
        )
    }

    fn store_from_with_role(
        &mut self,
        rs: u8,
        base: u8,
        width: u8,
        displacement: u64,
        offset: u64,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        let mnemonic = match (width, self.xlen) {
            (1, _) => "sb",
            (2, _) => "sh",
            (4, _) => "sw",
            (8, XLen::X64) => "sd",
            _ => return Err(error("invalid store width for XLEN")),
        };
        self.instruction_with_role(
            &format!("{mnemonic} x{rs}, {displacement}(x{base})"),
            None,
            None,
            role,
        )?;
        self.record_access(offset, width, true, false);
        Ok(())
    }

    pub fn load_at(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        self.byte_address_at(offset)?;
        self.load(rd, width, signed, offset, false)
    }
    pub fn store_at(
        &mut self,
        rs: u8,
        width: u8,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        self.byte_address_at(offset)?;
        self.store(rs, width, offset)
    }
    pub fn load_unaligned(
        &mut self,
        rd: u8,
        width: u8,
        signed: bool,
        base: u64,
        delta: u64,
        record_only: bool,
    ) -> Result<(), RandomGenerationError> {
        if delta > 2047 {
            return Err(error("load displacement outside I-immediate range"));
        }
        self.byte_address_at(base)?;
        self.load_from(
            rd,
            self.registers.address,
            width,
            signed,
            delta,
            base + delta,
            record_only,
            false,
            FragmentInstructionRole::RequiredStep,
        )
    }
    pub fn store_unaligned(
        &mut self,
        rs: u8,
        width: u8,
        base: u64,
        delta: u64,
    ) -> Result<(), RandomGenerationError> {
        if delta > 2047 {
            return Err(error("store displacement outside S-immediate range"));
        }
        self.byte_address_at(base)?;
        self.store_from(rs, self.registers.address, width, delta, base + delta)
    }

    pub fn amo(
        &mut self,
        rd: u8,
        rs: u8,
        operation: &str,
        width: u8,
        ordering: &str,
        offset: u64,
        invariant: bool,
    ) -> Result<(), RandomGenerationError> {
        let suffix = match (width, self.xlen) {
            (1, _) => "b",
            (2, _) => "h",
            (4, _) => "w",
            (8, XLen::X64) => "d",
            _ => return Err(error("invalid AMO width")),
        };
        self.instruction(
            &format!(
                "amo{operation}.{suffix}{ordering} x{rd}, x{rs}, (x{})",
                self.registers.address
            ),
            (rd != 0).then_some(rd),
            (rd != 0).then_some(MultihartComparisonEffect::ComparableRegister),
        )?;
        self.record_access(offset, width, false, false);
        self.record_access(offset, width, true, false);
        if invariant {
            self.mark_last_access_invariant();
        }
        Ok(())
    }

    /// Emit an AMO in a Scene-declared owner-private data slot. The caller
    /// supplies the owner window and all forbidden alias regions from the
    /// bound layout; the emitted paired LocalAccess records are rechecked
    /// before the symbolic transfer may use the private-memory proof.
    pub(crate) fn amo_owner_private(
        &mut self,
        rd: u8,
        rs: u8,
        operation: &str,
        width: u8,
        ordering: &str,
        offset: u64,
        invariant: bool,
        scene_role: SceneMemoryRole,
        owner_window: ByteRange,
        forbidden_aliases: &[ByteRange],
    ) -> Result<(), RandomGenerationError> {
        let end = offset
            .checked_add(u64::from(width))
            .ok_or_else(|| error("owner-private AMO byte envelope overflows"))?;
        let access = ByteRange { start: offset, end };
        if scene_role != SceneMemoryRole::PrivateData
            || width == 0
            || offset % u64::from(width) != 0
            || owner_window.start > access.start
            || access.end > owner_window.end
            || forbidden_aliases
                .iter()
                .any(|forbidden| owner_window.overlaps(forbidden) || access.overlaps(forbidden))
        {
            return Err(error(
                "owner-private AMO lacks an aligned private Scene role and disjoint byte envelope",
            ));
        }

        let ordinal = self.ordinal;
        self.amo(rd, rs, operation, width, ordering, offset, invariant)?;
        let access_pair = self
            .accesses
            .iter()
            .filter(|record| record.ordinal == ordinal)
            .collect::<Vec<_>>();
        if access_pair.len() != 2
            || access_pair[0].write
            || !access_pair[1].write
            || access_pair.iter().any(|record| {
                record.offset != offset
                    || record.width_bytes != width
                    || record.poll
                    || record.invariant
                    || record.dynamic.is_some()
            })
        {
            return Err(error(
                "owner-private AMO did not emit its exact read/write LocalAccess pair",
            ));
        }
        let instruction = self
            .instructions
            .last()
            .filter(|instruction| super::is_traceable(instruction))
            .ok_or_else(|| error("owner-private AMO lost its emitted instruction"))?;
        self.values.advance_at_with_owner_private_atomic_rmw(
            instruction,
            ordinal,
            offset,
            width,
        );
        Ok(())
    }

    pub fn amo_compare_swap(
        &mut self,
        rd: u8,
        rs2: u8,
        width: u8,
        offset: u64,
    ) -> Result<(), RandomGenerationError> {
        let suffix = match (width, self.xlen) {
            (4, _) => "w",
            (8, XLen::X64) => "d",
            _ => return Err(error("unsupported CAS width")),
        };
        self.byte_address_at(offset)?;
        self.instruction(
            &format!(
                "amocas.{suffix} x{rd}, x{rs2}, (x{})",
                self.registers.address
            ),
            Some(rd),
            Some(MultihartComparisonEffect::ComparableRegister),
        )?;
        self.record_access(offset, width, false, false);
        self.record_access(offset, width, true, false);
        self.mark_last_access_invariant();
        Ok(())
    }

    pub fn record_access(&mut self, offset: u64, width: u8, write: bool, poll: bool) {
        self.accesses.push(LocalAccess {
            local_order: self.accesses.len() as u32,
            ordinal: self.ordinal.saturating_sub(1),
            offset,
            width_bytes: width,
            write,
            poll,
            invariant: false,
            dynamic: None,
        });
    }

    /// Mark every memory effect just recorded for the current architectural
    /// instruction as using a bounded runtime address. This also handles an
    /// AMO's paired read and write events.
    pub fn mark_last_instruction_dynamic(
        &mut self,
        dynamic: LocalDynamicAddress,
    ) -> Result<(), RandomGenerationError> {
        let ordinal = self
            .ordinal
            .checked_sub(1)
            .ok_or_else(|| error("dynamic access has no preceding instruction"))?;
        let mut found = false;
        for access in self
            .accesses
            .iter_mut()
            .filter(|access| access.ordinal == ordinal)
        {
            if access.dynamic.is_some() {
                return Err(error("memory access was marked dynamic twice"));
            }
            access.dynamic = Some(dynamic);
            found = true;
        }
        if !found {
            return Err(error(
                "dynamic address instruction has no recorded memory effect",
            ));
        }
        Ok(())
    }
    pub fn record_invariant_access(&mut self, offset: u64, width: u8) {
        self.record_access(offset, width, true, false);
        self.mark_last_access_invariant();
    }
    pub fn record_invariant_read(&mut self, offset: u64, width: u8) {
        self.record_access(offset, width, false, false);
    }
    pub fn mark_last_access_invariant(&mut self) {
        if let Some(last) = self.accesses.last_mut() {
            if last.write {
                last.invariant = true;
            }
        }
    }

    pub fn alu(
        &mut self,
        mnemonic: &str,
        rd: u8,
        rs1: u8,
        rs2: u8,
    ) -> Result<(), RandomGenerationError> {
        self.instruction(
            &format!("{mnemonic} x{rd}, x{rs1}, x{rs2}"),
            Some(rd),
            Some(MultihartComparisonEffect::ComparableRegister),
        )
    }

    /// Emit a scalar GPR operation with an explicit executable slot role.
    /// This is used when a fixed scenario skeleton contains a deliberately
    /// randomized, contract-checked instruction range whose sites must remain
    /// distinguishable from required protocol steps in the sealed manifest.
    pub(crate) fn alu_with_role(
        &mut self,
        mnemonic: &str,
        rd: u8,
        rs1: u8,
        rs2: u8,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if !matches!(
            role,
            FragmentInstructionRole::RequiredStep | FragmentInstructionRole::RandomBody
        ) {
            return Err(error("scalar ALU slot requires an executable source role"));
        }
        self.instruction_with_role(
            &format!("{mnemonic} x{rd}, x{rs1}, x{rs2}"),
            Some(rd),
            Some(MultihartComparisonEffect::ComparableRegister),
            role,
        )
    }

    pub fn alu_imm(
        &mut self,
        mnemonic: &str,
        rd: u8,
        rs1: u8,
        immediate: i64,
    ) -> Result<(), RandomGenerationError> {
        self.instruction(
            &format!("{mnemonic} x{rd}, x{rs1}, {immediate}"),
            Some(rd),
            Some(MultihartComparisonEffect::ComparableRegister),
        )
    }

    /// Immediate-form counterpart of `alu_with_role` for a certified scalar
    /// randomized slot.
    pub(crate) fn alu_imm_with_role(
        &mut self,
        mnemonic: &str,
        rd: u8,
        rs1: u8,
        immediate: i64,
        role: FragmentInstructionRole,
    ) -> Result<(), RandomGenerationError> {
        if !matches!(
            role,
            FragmentInstructionRole::RequiredStep | FragmentInstructionRole::RandomBody
        ) {
            return Err(error("scalar ALU slot requires an executable source role"));
        }
        self.instruction_with_role(
            &format!("{mnemonic} x{rd}, x{rs1}, {immediate}"),
            Some(rd),
            Some(MultihartComparisonEffect::ComparableRegister),
            role,
        )
    }

    /// The loop exits only on 1. Both its load and branch remain checked sites.
    pub fn wait_raw(&mut self, offset: u64, label_stem: &str) -> Result<(), RandomGenerationError> {
        let r = self.registers;
        self.address_into(r.scratch, offset)?;
        self.li(r.counter, 1, None)?;
        let label = format!("{label_stem}_wait");
        self.label(label.clone());
        let load = self.ordinal;
        self.load_from(
            r.poll,
            r.scratch,
            4,
            true,
            0,
            offset,
            true,
            true,
            FragmentInstructionRole::Poll,
        )?;
        self.instruction_with_role(
            &format!("bne x{}, x{}, {label}", r.poll, r.counter),
            None,
            None,
            FragmentInstructionRole::Poll,
        )?;
        self.polls.push(FragmentPollRecord {
            hart_id: self.hart,
            load_ordinal: load,
            branch_ordinal: load + 1,
            byte_offset: offset,
            width_bytes: 4,
            destination_register: r.poll,
            published_value: 1,
        });
        Ok(())
    }

    pub fn poll_until_nonzero(
        &mut self,
        offset: u64,
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        self.wait_raw(offset, stem)
    }
    pub fn publish_w(&mut self, offset: u64, word: u32) -> Result<(), RandomGenerationError> {
        self.helper("fence w, w")?;
        self.publish_store(offset)?;
        self.syncs.push(SyncPoint {
            ordinal: self.ordinal,
            end_ordinal: self.ordinal,
            own_word: word,
            peer_word: u32::MAX,
            offset,
            kind: SyncKind::Release,
        });
        Ok(())
    }
    fn publish_store(&mut self, offset: u64) -> Result<(), RandomGenerationError> {
        let r = self.registers;
        self.address_into(r.scratch, offset)?;
        self.li(r.counter, 1, None)?;
        self.store_from(r.counter, r.scratch, 4, 0, offset)
    }
    pub fn publish_flag(
        &mut self,
        offset: u64,
        own: u32,
        peer: u32,
    ) -> Result<(), RandomGenerationError> {
        self.release_fence()?;
        self.publish_store(offset)?;
        self.syncs.push(SyncPoint {
            ordinal: self.ordinal,
            end_ordinal: self.ordinal,
            own_word: own,
            peer_word: peer,
            offset,
            kind: SyncKind::Release,
        });
        Ok(())
    }
    pub fn wait_flag(
        &mut self,
        offset: u64,
        own: u32,
        peer: u32,
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        self.wait_raw(offset, stem)?;
        self.acquire_fence()?;
        self.syncs.push(SyncPoint {
            ordinal: self.ordinal,
            end_ordinal: self.ordinal,
            own_word: own,
            peer_word: peer,
            offset,
            kind: SyncKind::Acquire,
        });
        Ok(())
    }
    pub fn pair_join(
        &mut self,
        own_offset: u64,
        peer_offset: u64,
        own_word: u32,
        peer_word: u32,
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        self.pair_join_inner(own_offset, peer_offset, own_word, peer_word, stem, false)
    }

    /// Emit S08's warm-up join with a W->R edge between publishing this
    /// hart's marker and polling the peer's marker. The preceding full fence
    /// does not order a later store before a later load, so this scoped join
    /// fence is required to prevent both harts from remaining in their poll
    /// loops after each has published. Keep ordinary BODY joins on
    /// `pair_join`; their ordering contract is intentionally unchanged.
    pub(crate) fn s08_warm_handoff_join(
        &mut self,
        own_offset: u64,
        peer_offset: u64,
        own_word: u32,
        peer_word: u32,
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        self.pair_join_inner(own_offset, peer_offset, own_word, peer_word, stem, true)
    }

    /// READY/DONE are lifecycle barriers, so their publication must be
    /// ordered before the following peer poll. The W->R fence prevents both
    /// harts from observing the old control-word values in a store-buffering
    /// execution. Keep ordinary BODY joins on `pair_join` so their memory
    /// ordering contract remains unchanged.
    fn lifecycle_pair_join(
        &mut self,
        own_offset: u64,
        peer_offset: u64,
        own_word: u32,
        peer_word: u32,
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        self.pair_join_inner(own_offset, peer_offset, own_word, peer_word, stem, true)
    }

    fn pair_join_inner(
        &mut self,
        own_offset: u64,
        peer_offset: u64,
        own_word: u32,
        peer_word: u32,
        stem: &str,
        order_publish_before_poll: bool,
    ) -> Result<(), RandomGenerationError> {
        let ordinal = self.ordinal;
        self.full_fence()?;
        self.publish_store(own_offset)?;
        if order_publish_before_poll {
            self.helper("fence w, r")?;
        }
        self.wait_raw(peer_offset, stem)?;
        self.full_fence()?;
        self.syncs.push(SyncPoint {
            ordinal,
            end_ordinal: self.ordinal,
            own_word,
            peer_word,
            offset: own_offset,
            kind: SyncKind::Full,
        });
        Ok(())
    }

    pub fn begin_body(
        &mut self,
        own: u64,
        peer: u64,
        words: [u32; 2],
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        if self.seal.is_some() {
            return Err(error("READY was emitted twice"));
        }
        let init_end = self.ordinal;
        self.lifecycle_pair_join(
            own,
            peer,
            words[self.hart as usize],
            words[1 - self.hart as usize],
            stem,
        )?;
        self.seal = Some(FragmentHartSealRecord {
            init_end,
            body_start: self.ordinal,
            body_end: 0,
            end: 0,
            must_not_retire_paths: Vec::new(),
        });
        Ok(())
    }
    pub fn end_body(
        &mut self,
        own: u64,
        peer: u64,
        words: [u32; 2],
        stem: &str,
    ) -> Result<(), RandomGenerationError> {
        if self.seal.as_ref().is_none_or(|seal| seal.end != 0) {
            return Err(error("DONE without one preceding READY"));
        }
        let body_end = self.ordinal;
        self.lifecycle_pair_join(
            own,
            peer,
            words[self.hart as usize],
            words[1 - self.hart as usize],
            stem,
        )?;
        let end = self.ordinal;
        let seal = self.seal.as_mut().expect("READY checked");
        seal.body_end = body_end;
        seal.end = end;
        Ok(())
    }

    pub fn release_fence(&mut self) -> Result<(), RandomGenerationError> {
        self.helper("fence rw, w")
    }
    pub fn acquire_fence(&mut self) -> Result<(), RandomGenerationError> {
        self.helper("fence r, rw")
    }
    pub fn full_fence(&mut self) -> Result<(), RandomGenerationError> {
        self.helper("fence rw, rw")
    }
    pub fn access_range(access: &LocalAccess) -> ByteRange {
        access
            .dynamic
            .map(|dynamic| dynamic.envelope)
            .unwrap_or_else(|| ByteRange::new(access.offset, u64::from(access.width_bytes)))
    }
}
