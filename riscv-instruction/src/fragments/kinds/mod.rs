//! Builders of sealed paired fragments and their request-derived shape domain.

use std::cell::RefCell;

mod extensions;
mod instruction_adapter;
mod lrsc;
mod ordered_shared;
mod page;
mod private_mem;
mod reg;
mod shared_read;
mod stable_update;
pub(crate) mod system;

use riscv_instruction_types::{
    FragmentKind, FragmentRandomStreamDerivation, FragmentRandomStreamRecord,
    MultihartComparisonEffect, RandomGenerationError, RuntimeOperandAccess, RuntimeOperandUsage,
    XLen,
};

use crate::march_util::InstructionMetadataLookup;

use super::effect::{EntryRequirements, FragmentEffects, PairFragment, PollSite};
use super::emitter::{FragmentRegisters, HartEmitter, INTEGER_DATAFLOW_SPAN_ID};
use super::resource::{
    ByteRange, ByteSet, FragmentResourceAllocator, RegSet,
};
use super::rng::SplitMix64;
use super::spec::{FragmentCapabilities, FragmentProgramRequest, FragmentSpec};
use super::validate::FragmentValidationError;

pub const CONTROL_WORD_STRIDE: u64 = 8;

pub struct FragmentBuildContext<'a> {
    pub request: &'a FragmentProgramRequest,
    pub spec: &'a FragmentSpec,
    pub label_stem: String,
    pub registers: FragmentRegisters,
    pub private_bases: Vec<u64>,
    pub private_size: u64,
    pub shared_rw_base: u64,
    pub shared_rw_size: u64,
    /// Only internal BODY words; the shell's words are allocated separately.
    pub control_words: Vec<u32>,
    pub ready_words: [u32; 2],
    pub done_words: [u32; 2],
    pub control_base: u64,
    pub rounds: u32,
    pub width_bytes: u8,
    pub stride_bytes: u32,
    /// Per-build ledger of all concrete random streams opened by this builder.
    /// This is emission metadata only and does not affect stream state.
    pub random_streams: RefCell<Vec<FragmentRandomStreamRecord>>,
}

impl FragmentBuildContext<'_> {
    /// Reject an incomplete or contradictory public binding before a builder
    /// indexes a hart, samples a width, or allocates any protocol instruction.
    pub fn validate(&self) -> Result<(), FragmentValidationError> {
        self.request
            .validate()
            .map_err(FragmentValidationError::Request)?;
        self.spec
            .validate_for(self.request)
            .map_err(FragmentValidationError::Request)?;
        let shape = variant_shapes(self.spec.kind)
            .iter()
            .find(|shape| self.spec.variant.is_empty() || shape.name == self.spec.variant)
            .ok_or_else(|| FragmentValidationError::Request("unknown fragment shape".into()))?;
        let mut bases = vec![
            self.request.layout.private_region(0).0,
            self.request.layout.private_region(1).0,
        ];
        if self.spec.layout_policy == super::spec::LayoutPolicy::Exchangeable {
            bases.swap(0, 1);
        }
        let expected_width = self.spec.access_widths
            [(self.spec.seed % self.spec.access_widths.len() as u64) as usize];
        let required_shared_bytes =
            required_shared_bytes(shape, self.request).ok_or_else(|| {
                FragmentValidationError::CapabilityUnavailable(format!(
                    "variant `{}` has no supported shared-window requirement for this profile",
                    shape.name
                ))
            })?;
        if self.registers != self.request.registers
            || self.private_bases != bases
            || self.private_size != self.request.layout.private_size
            || self.shared_rw_base != self.request.layout.shared_rw_base
            || self.shared_rw_size != required_shared_bytes.max(8)
            || self.shared_rw_size > self.request.layout.shared_rw_size
            || self.control_base != self.request.layout.control_base
            || self.rounds != self.spec.rounds
            || self.width_bytes != expected_width
            || self.stride_bytes != self.spec.stride_bytes
            || self.label_stem != format!(".Lfrag{}", self.spec.instance_id)
        {
            return Err(FragmentValidationError::ResourceViolation(
                "build context differs from its descriptor and bound execution request".into(),
            ));
        }
        let owned: std::collections::BTreeSet<_> = self
            .ready_words
            .into_iter()
            .chain(self.done_words)
            .chain(self.control_words.iter().copied())
            .collect();
        if owned.len() != self.control_words.len() + 4
            || self.control_words.len() != shape.control_words as usize
            || owned
                .iter()
                .any(|word| *word >= self.request.max_control_words)
        {
            return Err(FragmentValidationError::ResourceViolation(
                "build context must own distinct in-bounds READY/DONE and internal words".into(),
            ));
        }
        let shared_end = self.shared_rw_base + self.shared_rw_size;
        if !self
            .spec
            .resources
            .shared_rw_mem
            .ranges
            .iter()
            .any(|range| range.start <= self.shared_rw_base && shared_end <= range.end)
        {
            return Err(FragmentValidationError::ResourceViolation(
                "build context shared window is not fully authorized by its descriptor".into(),
            ));
        }
        if !shape_available(shape, self.request) {
            return Err(FragmentValidationError::CapabilityUnavailable(format!(
                "variant `{}` lacks its execution, footprint or observation contract",
                shape.name
            )));
        }
        Ok(())
    }

    pub fn hart_count(&self) -> u32 {
        self.request.hart_count
    }
    pub fn control_offset(&self, word: u32) -> u64 {
        self.control_base + u64::from(word) * CONTROL_WORD_STRIDE
    }
    pub fn rng(&self, salt: u64) -> SplitMix64 {
        let derived_seed = self.spec.seed ^ salt;
        self.record_random_stream(
            FragmentRandomStreamDerivation::LegacySalt,
            0,
            0,
            0,
            Some(salt),
            derived_seed,
        );
        SplitMix64::new(derived_seed)
    }
    /// Open an isolated random stream for a stable logical slot.
    ///
    /// `rng(salt)` remains the legacy stream constructor so previously
    /// recorded fragment seeds continue to rebuild byte-for-byte identical
    /// output. New or explicitly versioned randomized slots should use this
    /// method and persist the request seed, fragment descriptor, slot ID and
    /// attempt for replay.
    pub fn rng_for_slot(&self, hart: u32, slot_id: u64, attempt: u32) -> SplitMix64 {
        let derived_seed = self
            .request
            .derive_slot_seed(self.spec.instance_id, hart, slot_id, attempt);
        self.record_random_stream(
            FragmentRandomStreamDerivation::IsolatedSlot,
            hart,
            slot_id,
            attempt,
            None,
            derived_seed,
        );
        SplitMix64::new(derived_seed)
    }

    fn record_random_stream(
        &self,
        derivation: FragmentRandomStreamDerivation,
        hart_id: u32,
        slot_id: u64,
        attempt: u32,
        legacy_salt: Option<u64>,
        derived_seed: u64,
    ) {
        let mut streams = self.random_streams.borrow_mut();
        let ordinal = streams.len().min(u32::MAX as usize) as u32;
        streams.push(FragmentRandomStreamRecord {
            ordinal,
            derivation,
            request_seed: self.request.seed,
            descriptor_seed: self.spec.seed,
            fragment_id: self.spec.instance_id,
            hart_id,
            slot_id,
            attempt,
            legacy_salt,
            derived_seed,
        });
    }
    /// Version-aware stream constructor used by existing slots during the
    /// migration. Legacy descriptors retain their exact prior seed XOR salt;
    /// all isolated descriptor versions derive independent streams from
    /// stable IDs.
    pub fn rng_for_slot_compatible(
        &self,
        hart: u32,
        slot_id: u64,
        attempt: u32,
        legacy_salt: u64,
    ) -> SplitMix64 {
        match self.spec.rng_scheme {
            super::spec::FragmentRngScheme::LegacyV1 => self.rng(legacy_salt),
            super::spec::FragmentRngScheme::IsolatedV2
            | super::spec::FragmentRngScheme::IsolatedV3
            | super::spec::FragmentRngScheme::IsolatedV4
            | super::spec::FragmentRngScheme::IsolatedV5
            | super::spec::FragmentRngScheme::IsolatedV6
            | super::spec::FragmentRngScheme::IsolatedV7
            | super::spec::FragmentRngScheme::IsolatedV8
            | super::spec::FragmentRngScheme::IsolatedV9
            | super::spec::FragmentRngScheme::IsolatedV10
            | super::spec::FragmentRngScheme::IsolatedV11
            | super::spec::FragmentRngScheme::IsolatedV12
            | super::spec::FragmentRngScheme::IsolatedV13
            | super::spec::FragmentRngScheme::IsolatedV14
            | super::spec::FragmentRngScheme::IsolatedV15
            | super::spec::FragmentRngScheme::IsolatedV16
            | super::spec::FragmentRngScheme::IsolatedV17
            | super::spec::FragmentRngScheme::IsolatedV18
            | super::spec::FragmentRngScheme::IsolatedV19
            | super::spec::FragmentRngScheme::IsolatedV20
            | super::spec::FragmentRngScheme::IsolatedV21
            | super::spec::FragmentRngScheme::IsolatedV22
            | super::spec::FragmentRngScheme::IsolatedV23
            | super::spec::FragmentRngScheme::IsolatedV24
            | super::spec::FragmentRngScheme::IsolatedV25
            | super::spec::FragmentRngScheme::IsolatedV26
            | super::spec::FragmentRngScheme::IsolatedV27
            | super::spec::FragmentRngScheme::IsolatedV28
            | super::spec::FragmentRngScheme::IsolatedV29
            | super::spec::FragmentRngScheme::IsolatedV30
            | super::spec::FragmentRngScheme::IsolatedV31
            | super::spec::FragmentRngScheme::IsolatedV32
            | super::spec::FragmentRngScheme::IsolatedV33
            | super::spec::FragmentRngScheme::IsolatedV34
            | super::spec::FragmentRngScheme::IsolatedV35
            | super::spec::FragmentRngScheme::IsolatedV36
            | super::spec::FragmentRngScheme::IsolatedV37 => {
                self.rng_for_slot(hart, slot_id, attempt)
            }
        }
    }

    /// Run one randomized scene slot as a single transaction across its
    /// emitted instructions, abstract emitter facts, caller-owned planner
    /// state, and random-stream manifest. A rejected slot leaves no span or
    /// stream record behind, and the next attempt derives the same RNG seed.
    pub(crate) fn with_randomized_slot<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        span_id: &'static str,
        hart: u32,
        slot_id: u64,
        attempt: u32,
        legacy_salt: u64,
        state: &mut S,
        body: impl FnOnce(&mut HartEmitter, &mut SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        let stream_checkpoint = self.random_stream_checkpoint();
        let mut rng = self.rng_for_slot_compatible(hart, slot_id, attempt, legacy_salt);
        self.with_randomized_slot_using_rng(
            emitter,
            span_id,
            &mut rng,
            stream_checkpoint,
            state,
            body,
        )
    }

    /// Checkpoint the stream ledger before a caller opens several compatible
    /// streams for one slot. The returned length is intentionally opaque to
    /// builders; it is consumed only by `with_randomized_slot_using_rng`.
    pub(crate) fn random_stream_checkpoint(&self) -> usize {
        self.random_streams.borrow().len()
    }

    /// Transaction boundary for a slot that continues from an existing RNG
    /// stream. This preserves legacy draw order while still restoring the
    /// stream, external cycle state, emitter facts and any streams opened by
    /// the candidate if materialization fails.
    pub(crate) fn with_randomized_slot_using_rng<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        span_id: &'static str,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        body: impl FnOnce(&mut HartEmitter, &mut SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_randomized_slot_named_using_rng(
            emitter,
            span_id,
            rng,
            stream_checkpoint,
            state,
            body,
        )
    }

    /// Dynamic-ID transaction for repeated, independently named randomized
    /// units such as byte-lane producer/store/load/consumer iterations.
    pub(crate) fn with_randomized_slot_named_using_rng<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        span_id: impl Into<String>,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        body: impl FnOnce(&mut HartEmitter, &mut SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        let result =
            emitter.with_scene_span_named_rng_state(span_id, rng, state, body);
        if result.is_err() {
            self.random_streams
                .borrow_mut()
                .truncate(stream_checkpoint);
        }
        result
    }

    /// Randomized slot transaction that also stages resource leases. A slot
    /// which fails after selecting registers or physical bytes restores the
    /// lease ledger together with the emitter, RNG, planner state, and stream
    /// manifest.
    pub(crate) fn with_randomized_slot_using_resource_state<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        span_id: &'static str,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        resources: &mut FragmentResourceAllocator,
        body: impl FnOnce(
            &mut HartEmitter,
            &mut SplitMix64,
            &mut S,
            &mut FragmentResourceAllocator,
        ) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut resource_transaction = resources.transaction();
        let result = self.with_randomized_slot_using_rng(
            emitter,
            span_id,
            rng,
            stream_checkpoint,
            state,
            |emitter, rng, state| {
                body(
                    emitter,
                    rng,
                    state,
                    resource_transaction.allocator_mut(),
                )
            },
        );
        if result.is_ok() {
            resource_transaction.commit();
        }
        result
    }

    /// Dynamic-name counterpart used by per-lane and per-iteration BODY
    /// candidates whose physical footprint is selected while the slot is
    /// emitted.
    pub(crate) fn with_randomized_slot_named_using_resource_state<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        span_id: impl Into<String>,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        resources: &mut FragmentResourceAllocator,
        body: impl FnOnce(
            &mut HartEmitter,
            &mut SplitMix64,
            &mut S,
            &mut FragmentResourceAllocator,
        ) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut resource_transaction = resources.transaction();
        let result = self.with_randomized_slot_named_using_rng(
            emitter,
            span_id,
            rng,
            stream_checkpoint,
            state,
            |emitter, rng, state| {
                body(
                    emitter,
                    rng,
                    state,
                    resource_transaction.allocator_mut(),
                )
            },
        );
        if result.is_ok() {
            resource_transaction.commit();
        }
        result
    }

    /// Candidate transaction with the same emitter/RNG/external-state and
    /// stream-ledger rollback guarantees, but without adding a Scene span.
    /// Fixed-mode builders use this to preserve their existing zero-random
    /// manifest shape while still keeping compound candidates atomic.
    pub(crate) fn with_candidate_using_rng_state<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        body: impl FnOnce(&mut HartEmitter, &mut SplitMix64, &mut S) -> Result<T, E>,
    ) -> Result<T, E> {
        let state_checkpoint = state.clone();
        let result = emitter.with_candidate(rng, |emitter, rng| body(emitter, rng, state));
        if result.is_err() {
            *state = state_checkpoint;
            self.random_streams
                .borrow_mut()
                .truncate(stream_checkpoint);
        }
        result
    }

    /// Candidate transaction that also checkpoints the fragment allocation
    /// ledger. A rejected slot restores its register/byte reservations along
    /// with the emitter, RNG, planner state, and stream manifest.
    pub(crate) fn with_candidate_using_resource_state<T, E, S: Clone>(
        &self,
        emitter: &mut HartEmitter,
        rng: &mut SplitMix64,
        stream_checkpoint: usize,
        state: &mut S,
        resources: &mut FragmentResourceAllocator,
        body: impl FnOnce(
            &mut HartEmitter,
            &mut SplitMix64,
            &mut S,
            &mut FragmentResourceAllocator,
        ) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut resource_transaction = resources.transaction();
        let result = self.with_candidate_using_rng_state(
            emitter,
            rng,
            stream_checkpoint,
            state,
            |emitter, rng, state| {
                body(
                    emitter,
                    rng,
                    state,
                    resource_transaction.allocator_mut(),
                )
            },
        );
        if result.is_ok() {
            resource_transaction.commit();
        }
        result
    }

    /// Version-aware stream for an instance-wide random value shared by both
    /// harts (for example a common image's INIT constant).
    pub fn rng_for_shared_slot_compatible(
        &self,
        slot_id: u64,
        attempt: u32,
        legacy_salt: u64,
    ) -> SplitMix64 {
        match self.spec.rng_scheme {
            super::spec::FragmentRngScheme::LegacyV1 => self.rng(legacy_salt),
            super::spec::FragmentRngScheme::IsolatedV2
            | super::spec::FragmentRngScheme::IsolatedV3
            | super::spec::FragmentRngScheme::IsolatedV4
            | super::spec::FragmentRngScheme::IsolatedV5
            | super::spec::FragmentRngScheme::IsolatedV6
            | super::spec::FragmentRngScheme::IsolatedV7
            | super::spec::FragmentRngScheme::IsolatedV8
            | super::spec::FragmentRngScheme::IsolatedV9
            | super::spec::FragmentRngScheme::IsolatedV10
            | super::spec::FragmentRngScheme::IsolatedV11
            | super::spec::FragmentRngScheme::IsolatedV12
            | super::spec::FragmentRngScheme::IsolatedV13
            | super::spec::FragmentRngScheme::IsolatedV14
            | super::spec::FragmentRngScheme::IsolatedV15
            | super::spec::FragmentRngScheme::IsolatedV16
            | super::spec::FragmentRngScheme::IsolatedV17
            | super::spec::FragmentRngScheme::IsolatedV18
            | super::spec::FragmentRngScheme::IsolatedV19
            | super::spec::FragmentRngScheme::IsolatedV20
            | super::spec::FragmentRngScheme::IsolatedV21
            | super::spec::FragmentRngScheme::IsolatedV22
            | super::spec::FragmentRngScheme::IsolatedV23
            | super::spec::FragmentRngScheme::IsolatedV24
            | super::spec::FragmentRngScheme::IsolatedV25
            | super::spec::FragmentRngScheme::IsolatedV26
            | super::spec::FragmentRngScheme::IsolatedV27
            | super::spec::FragmentRngScheme::IsolatedV28
            | super::spec::FragmentRngScheme::IsolatedV29
            | super::spec::FragmentRngScheme::IsolatedV30
            | super::spec::FragmentRngScheme::IsolatedV31
            | super::spec::FragmentRngScheme::IsolatedV32
            | super::spec::FragmentRngScheme::IsolatedV33
            | super::spec::FragmentRngScheme::IsolatedV34
            | super::spec::FragmentRngScheme::IsolatedV35
            | super::spec::FragmentRngScheme::IsolatedV36
            | super::spec::FragmentRngScheme::IsolatedV37 => {
                self.rng_for_slot(u32::MAX, slot_id, attempt)
            }
        }
    }
    pub fn word_width(&self) -> u8 {
        self.request.xlen.bits() / 8
    }
    pub fn amo_width_bytes(&self) -> u8 {
        if let Some(opcode) = &self.spec.focused_amo_opcode {
            let suffix = opcode.rsplit('.').next().unwrap_or("");
            let width = match suffix {
                "b" => 1,
                "h" => 2,
                "w" => 4,
                "d" => 8,
                _ => 0,
            };
            if self.request.amo_width_bytes_domain.contains(&width) {
                return width;
            }
        }
        let widths = &self.request.amo_width_bytes_domain;
        if widths.is_empty() {
            return self.width_bytes;
        }
        widths[(self.spec.seed % widths.len() as u64) as usize]
    }
    pub fn has_atomics(&self) -> bool {
        !self.request.amo_width_bytes_domain.is_empty()
    }
    /// Whether this instance permits randomized slot expansions. The request
    /// may allow a range containing zero, but an instance sampled at zero must
    /// stay on its fixed scene path rather than emit random payload/filler.
    pub fn randomization_enabled(&self) -> bool {
        self.request.randomization == super::spec::FragmentRandomization::On
            && self.request.body_length_range.max > 0
            && self.spec.body_length > 0
    }

    /// Iteration count for a loop that implements the fragment's defining
    /// scenario operation rather than optional random filler. `Off` sets the
    /// randomized BODY budget to zero, but a fragment such as a register
    /// chain, shared read, or forwarding guard must still contain its minimum
    /// architectural operation to remain the scenario it advertises.
    /// Positive budgets retain their exact historical count.
    pub fn core_body_iterations(&self) -> usize {
        self.spec.body_length.max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariantShape {
    pub name: &'static str,
    pub requires: FragmentCapabilities,
    pub shared_bytes: u64,
    pub control_words: u32,
    pub internal_join: bool,
}

pub fn variant_shapes(kind: FragmentKind) -> &'static [VariantShape] {
    match kind {
        FragmentKind::Reg => reg::VARIANTS,
        FragmentKind::PrivateMem => {
            static SHAPES: std::sync::OnceLock<Vec<VariantShape>> = std::sync::OnceLock::new();
            SHAPES.get_or_init(|| {
                private_mem::VARIANTS
                    .iter()
                    .chain(lrsc::VARIANTS.iter())
                    .chain(page::VARIANTS.iter())
                    .copied()
                    .collect()
            })
        }
        FragmentKind::SharedRead => shared_read::VARIANTS,
        FragmentKind::StableUpdate => stable_update::VARIANTS,
        FragmentKind::OrderedShared => {
            static SHAPES: std::sync::OnceLock<Vec<VariantShape>> = std::sync::OnceLock::new();
            SHAPES.get_or_init(|| {
                ordered_shared::VARIANTS
                    .iter()
                    .chain(extensions::VARIANTS.iter())
                    .chain(system::VARIANTS.iter())
                    .copied()
                    .collect()
            })
        }
    }
}

pub fn variants_for_kind(kind: FragmentKind) -> Vec<&'static str> {
    variant_shapes(kind)
        .iter()
        .map(|shape| shape.name)
        .collect()
}

pub fn resolve_variant(kind: FragmentKind, name: &str) -> VariantShape {
    let shapes = variant_shapes(kind);
    shapes
        .iter()
        .copied()
        .find(|shape| shape.name == name)
        .unwrap_or(shapes[0])
}

/// List variants of one active kind that satisfy the complete request,
/// including ISA extension, XLEN, layout, width, platform and observation
/// contracts. Do not use a capability bitset alone as a generation domain.
pub fn selectable_variants(
    kind: FragmentKind,
    request: &FragmentProgramRequest,
) -> Vec<VariantShape> {
    if request.validate().is_err()
        || !request
            .kind_weights
            .get(kind.as_str())
            .is_some_and(|weight| *weight > 0.0)
    {
        return Vec::new();
    }
    variant_shapes(kind)
        .iter()
        .copied()
        .filter(|shape| shape_available(shape, request))
        .collect()
}

/// Resolve the shared writable bytes a variant actually needs under this
/// request. CMO operates on the complete profile-attested cache block, so its
/// requirement is dynamic instead of the old maximum-block reservation.
pub(crate) fn required_shared_bytes(
    shape: &VariantShape,
    request: &FragmentProgramRequest,
) -> Option<u64> {
    if shape.name == "cmo-preserve" {
        let bytes = u64::from(request.execution_profile.cache_block_bytes?);
        if !(u64::from(super::profile::MIN_CMO_BLOCK_BYTES)
            ..=u64::from(super::profile::MAX_CMO_BLOCK_BYTES))
            .contains(&bytes)
            || !bytes.is_power_of_two()
        {
            return None;
        }
        Some(bytes)
    } else if shape.name == "code-version-publish" {
        let slot = request
            .execution_profile
            .system
            .as_ref()?
            .code_slot
            .as_ref()?;
        system::valid_code_slot_size(slot.size_bytes).then_some(u64::from(slot.size_bytes))
    } else {
        Some(shape.shared_bytes)
    }
}

/// LR/SC widths that are supported by both the request's final ISA profile
/// and every hart's actual private region. Keep this shared by shape
/// admission and the builder so a wider optional form cannot hide a usable
/// narrower form or be sampled when its footprint does not fit.
pub(super) fn admitted_lrsc_widths(request: &FragmentProgramRequest) -> Vec<u8> {
    let mut widths = request
        .lrsc_width_bytes_domain
        .iter()
        .copied()
        // The retry capsule also initializes and verifies the target with an
        // ordinary store/load of the LR/SC width.  Keep the shape available
        // only when that exact footprint is granted by both request domains;
        // otherwise a request could select a supported LR.D/SC.D pair and
        // later fail ordinary memory validation for its SD/LD setup.
        .filter(|width| request.width_bytes_domain.contains(width))
        .filter(|width| request.supports_lrsc_width(*width))
        .filter(|width| {
            let bytes = u64::from(*width);
            (0..request.hart_count).all(|hart| {
                let (base, size) = request.layout.private_region(hart);
                size >= bytes
                    && base % bytes == 0
                    && base
                        .checked_add(bytes)
                        .is_some_and(|end| end <= request.layout.shared_rw_base)
            })
        })
        .collect::<Vec<_>>();
    widths.sort_unstable();
    widths.dedup();
    widths
}

fn shape_available(shape: &VariantShape, request: &FragmentProgramRequest) -> bool {
    let Some(shared_bytes) = required_shared_bytes(shape, request) else {
        return false;
    };
    if !request.execution_profile.admits_poll()
        || !shape.requires.is_satisfied_by(request.capabilities)
        || shared_bytes.max(8) > request.layout.shared_rw_size
        || request.max_control_words < shape.control_words.saturating_add(4)
    {
        return false;
    }
    // The mesh is a randomized dataflow workload, not a fixed core shape.
    // Its maximum request budget must fit the two producers, one fan-in, and
    // two fan-out consumers. The composer raises this shape's sampled budget
    // to five when the request's minimum is smaller; it never exceeds max.
    if shape.name == "dataflow-mesh"
        && (request.randomization != super::spec::FragmentRandomization::On
            || request.body_length_range.max < 5
            || !request.alu_ops.iter().any(|mnemonic| {
                request.supports_instruction(mnemonic)
                    && matches!(
                        super::spec::integer_alu_shape(mnemonic, request.xlen),
                        Some(super::spec::IntegerAluShape::Binary)
                    )
            }))
    {
        return false;
    }
    // The diamond expands its effective ALU budget to fit a producer, the
    // duplicated arm target and a consumer. A one-site request is therefore
    // still usable. Source-free constructors are admitted only as an exact
    // focused target; they cannot fill the value-carrying dependency chain.
    if shape.name == "forward-diamond" {
        let has_value_carrying_alu = request.alu_ops.iter().any(|mnemonic| {
            request.supports_instruction(mnemonic)
                && !matches!(
                    super::spec::integer_alu_shape(mnemonic, request.xlen).or_else(|| {
                        super::spec::randomized_focused_integer_alu_shape(mnemonic, request.xlen)
                            .map(|shape| shape.dataflow)
                    }),
                    None | Some(super::spec::IntegerAluShape::ImmediateOnly { .. })
                )
        });
        let has_focused_source_free_target =
            request.focus_alu_opcode.as_deref().is_some_and(|focused| {
                request.supports_instruction(focused)
                    && request.alu_ops.iter().any(|mnemonic| mnemonic == focused)
                    && matches!(
                        super::spec::integer_alu_shape(focused, request.xlen),
                        Some(super::spec::IntegerAluShape::ImmediateOnly { .. })
                    )
            });
        if request.randomization != super::spec::FragmentRandomization::On
            || request.body_length_range.max == 0
            || (!has_value_carrying_alu && !has_focused_source_free_target)
        {
            return false;
        }
    }
    if system::is_system_variant(shape.name) && !system::admits_variant(shape.name, request) {
        return false;
    }
    if !request.supports_variant_isa(shape.name, request.capabilities.cas_width_bytes) {
        return false;
    }
    let word = u64::from(request.xlen.bits() / 8);
    let ordinary = &request.width_bytes_domain;
    let required_widths: &[u8] = match shape.name {
        "store-merge" => {
            if word == 8 {
                &[1, 2, 8]
            } else {
                &[1, 2, 4]
            }
        }
        "forwarding-guard" | "static-va-alias" | "code-version-publish" => &[4],
        "split-access" => {
            if word == 8 {
                &[4, 8]
            } else {
                &[2, 4]
            }
        }
        "byte-lane-split" => {
            if word == 8 {
                &[1, 8]
            } else {
                &[1, 4]
            }
        }
        "mixed-width-mirror" => {
            if word == 8 {
                &[2, 4, 8]
            } else {
                &[2, 4]
            }
        }
        "shared-table-read"
        | "invariant-shared-update"
        | "same-value-echo"
        | "runtime-init-invariant"
        | "known-image-mirror"
        | "bidirectional-snapshot"
        | "false-sharing"
        | "cmo-preserve" => {
            if word == 8 {
                &[8]
            } else {
                &[4]
            }
        }
        "leaf-pte-publish" | "expected-page-fault" => &[8],
        "cross-page-access" => {
            if word == 8 {
                &[1, 8]
            } else {
                &[1, 4]
            }
        }
        "warm-handoff"
        | "corr"
        | "data-dependency-cycle"
        | "control-dependency-cycle"
        | "ppo13"
        | "ppo12"
        | "control-amo"
        | "fp-rounding"
        | "vector-frozen" => &[4],
        "guaranteed-cas" => std::slice::from_ref(&request.capabilities.cas_width_bytes),
        _ => &[],
    };
    if required_widths
        .iter()
        .any(|width| !ordinary.contains(width))
        || (matches!(
            shape.name,
            "invariant-shared-update" | "runtime-init-invariant"
        ) && request
            .amo_width_bytes_domain
            .iter()
            .any(|width| !ordinary.contains(width)))
    {
        return false;
    }
    let private_minimum = match shape.name {
        "private-memory-mix" => u64::from(
            ordinary
                .iter()
                .chain(request.amo_width_bytes_domain.iter())
                .copied()
                .max()
                .unwrap_or(1),
        ),
        "store-merge" => word,
        "forwarding-guard" => 68,
        "split-access" => {
            if request.xlen == XLen::X64 {
                24
            } else {
                20
            }
        }
        "false-sharing" => 64 + word,
        "lr-sc-retry" => admitted_lrsc_widths(request).into_iter().min().unwrap_or(0) as u64,
        "cross-page-access" => 8192,
        "fp-rounding" => 8,
        "vector-frozen" => 8,
        _ => 0,
    };
    if request.layout.private_size < private_minimum {
        return false;
    }
    if shape.name == "fp-rounding"
        && request.randomization == super::spec::FragmentRandomization::On
        && request.body_length_range.max > 0
    {
        // Keep the FP capsule available when Q is enabled but this resource
        // assignment can only hold a lower-precision snapshot. Q requires a
        // complete 16-byte slot and a naturally aligned address in both
        // harts' actual private regions; lower formats need at most eight.
        // The emitter applies the same per-hart predicate before selecting a
        // precision, so a pair is admitted only when each hart has at least
        // one common-form candidate it can safely snapshot.
        let fp_opcodes = request.supported_fp_opcodes();
        for hart in 0..2 {
            let (private_base, private_size) = request.layout.private_region(hart);
            let has_resource_compatible_precision = fp_opcodes.iter().any(|operation| {
                let Some((_, suffix)) = operation.rsplit_once('.') else {
                    return false;
                };
                match suffix {
                    "q" => private_size >= 16 && private_base % 16 == 0,
                    "d" | "h" | "s" => private_size >= 8,
                    _ => false,
                }
            });
            if !has_resource_compatible_precision {
                return false;
            }
        }
    }
    let profile = &request.execution_profile;
    if shape.name == "cross-page-access"
        && (profile.page_bytes != Some(4096)
            || !profile.contiguous_private_pages
            || !profile.architectural_byte_effects
            || request.layout.private_size < 8192
            || (0..2).any(|hart| request.layout.private_region(hart).0 % 4096 != 0))
    {
        return false;
    }
    if shape.requires.lrsc && (!profile.admits_lrsc() || admitted_lrsc_widths(request).is_empty()) {
        return false;
    }
    if shape.requires.cache_block {
        if !profile.admits_cmo()
            || profile
                .cache_block_bytes
                .is_none_or(|bytes| request.layout.shared_rw_base % u64::from(bytes) != 0)
        {
            return false;
        }
    }
    if shape.requires.fp && !profile.admits_fp() {
        return false;
    }
    if shape.requires.vector && !profile.admits_vector() {
        return false;
    }
    if matches!(shape.name, "control-amo" | "s14-control-amo")
        && !request.amo_width_bytes_domain.contains(&4)
    {
        return false;
    }
    if shape.requires.atomic_cas
        && (!matches!(request.capabilities.cas_width_bytes, 4 | 8)
            || !request
                .amo_width_bytes_domain
                .contains(&request.capabilities.cas_width_bytes))
    {
        return false;
    }
    if request.xlen == XLen::X32
        && shape.requires.atomic_cas
        && request.capabilities.cas_width_bytes != 4
    {
        return false;
    }
    true
}

pub fn selectable_variants_for_request(
    request: &FragmentProgramRequest,
) -> Vec<(FragmentKind, VariantShape)> {
    if request.validate().is_err() {
        return Vec::new();
    }
    selectable_variants_for_request_unchecked(request)
}

/// Whether one admitted shape has the generic pre-DONE integer dataflow slot
/// that can emit `mnemonic` without entering its protected scenario region.
/// The builder materializes and verifies this slot for every admitted shape.
pub fn variant_has_alu_slot(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
    mnemonic: &str,
) -> bool {
    if request.validate().is_err() {
        return false;
    }
    variant_has_alu_slot_in_domain(
        request,
        kind,
        variant,
        mnemonic,
        &selectable_variants_for_request_unchecked(request),
    )
}

/// Validation-internal form. The caller already has the request's admitted
/// shapes, which avoids recursively invoking `FragmentProgramRequest::validate`
/// while that validator checks an exact ALU focus.
pub(crate) fn variant_has_alu_slot_unchecked(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
    mnemonic: &str,
    admitted_shapes: &[(FragmentKind, VariantShape)],
) -> bool {
    variant_has_alu_slot_in_domain(request, kind, variant, mnemonic, admitted_shapes)
}

fn variant_has_alu_slot_in_domain(
    request: &FragmentProgramRequest,
    kind: FragmentKind,
    variant: &str,
    mnemonic: &str,
    admitted_shapes: &[(FragmentKind, VariantShape)],
) -> bool {
    if !request
        .alu_ops
        .iter()
        .any(|candidate| candidate == mnemonic)
        || !request.supports_instruction(mnemonic)
        || !admitted_shapes
            .iter()
            .any(|(admitted_kind, shape)| *admitted_kind == kind && shape.name == variant)
    {
        return false;
    }
    // Every admitted scene gets a standalone GPR-only dataflow tail after its
    // protected body. A source-free focused constructor needs a separate
    // value-carrying opcode to consume the constructed register value.
    match super::spec::integer_alu_shape(mnemonic, request.xlen) {
        Some(super::spec::IntegerAluShape::ImmediateOnly { .. }) => {
            request
                .focus_alu_opcode
                .as_deref()
                .is_none_or(|focused| focused == mnemonic)
                && request.alu_ops.iter().any(|candidate| {
                    request.supports_instruction(candidate)
                        && matches!(
                            super::spec::integer_alu_shape(candidate, request.xlen),
                            Some(
                                super::spec::IntegerAluShape::Unary
                                    | super::spec::IntegerAluShape::Binary
                                    | super::spec::IntegerAluShape::Immediate { .. }
                            )
                        )
                })
        }
        Some(_) => true,
        None => {
            if super::spec::randomized_focused_integer_alu_shape(mnemonic, request.xlen).is_some() {
                true
            } else {
                if request.focus_alu_opcode.as_deref() != Some(mnemonic) {
                    return false;
                }
                let Some(focused) = super::spec::focused_integer_alu_shape(mnemonic, request.xlen)
                else {
                    return false;
                };
                if matches!(
                    focused.dataflow,
                    super::spec::IntegerAluShape::ImmediateOnly { .. }
                ) {
                    request.alu_ops.iter().any(|candidate| {
                        request.supports_instruction(candidate)
                            && (matches!(
                                super::spec::integer_alu_shape(candidate, request.xlen),
                                Some(
                                    super::spec::IntegerAluShape::Unary
                                        | super::spec::IntegerAluShape::Binary
                                        | super::spec::IntegerAluShape::Immediate { .. }
                                )
                            ) || super::spec::randomized_focused_integer_alu_shape(
                                candidate,
                                request.xlen,
                            )
                            .is_some())
                    })
                } else {
                    false
                }
            }
        }
    }
}

pub(crate) fn selectable_variants_for_request_unchecked(
    request: &FragmentProgramRequest,
) -> Vec<(FragmentKind, VariantShape)> {
    FragmentKind::ALL
        .into_iter()
        .filter(|kind| {
            request
                .kind_weights
                .get(kind.as_str())
                .is_some_and(|weight| *weight > 0.0)
        })
        .flat_map(|kind| {
            variant_shapes(kind)
                .iter()
                .filter(|shape| shape_available(shape, request))
                .map(move |shape| (kind, *shape))
        })
        .collect()
}

pub fn fragment_kinds_for_request(request: &FragmentProgramRequest) -> Vec<FragmentKind> {
    FragmentKind::ALL
        .into_iter()
        .filter(|kind| {
            selectable_variants_for_request(request)
                .iter()
                .any(|(selected, _)| selected == kind)
        })
        .collect()
}

pub fn build_fragment(
    context: &mut FragmentBuildContext<'_>,
) -> Result<PairFragment, FragmentValidationError> {
    context.validate()?;
    let shape = variant_shapes(context.spec.kind)
        .iter()
        .find(|shape| shape.name == context.spec.variant || context.spec.variant.is_empty())
        .ok_or_else(|| {
            FragmentValidationError::Request(format!("unknown variant `{}`", context.spec.variant))
        })?;
    if !shape_available(shape, context.request)
        || context.control_words.len() != shape.control_words as usize
    {
        return Err(FragmentValidationError::CapabilityUnavailable(format!(
            "variant `{}` lacks its execution or control-word contract",
            shape.name
        )));
    }
    let fragment = if system::is_system_variant(shape.name) {
        system::build(context)?
    } else if shape.name == "lr-sc-retry" {
        lrsc::build(context)?
    } else if shape.name == "cross-page-access" {
        page::build(context)?
    } else if matches!(shape.name, "cmo-preserve" | "fp-rounding" | "vector-frozen") {
        extensions::build(context)?
    } else {
        match context.spec.kind {
            FragmentKind::Reg => reg::build(context)?,
            FragmentKind::PrivateMem => private_mem::build(context)?,
            FragmentKind::SharedRead => shared_read::build(context)?,
            FragmentKind::StableUpdate => stable_update::build(context)?,
            FragmentKind::OrderedShared => ordered_shared::build(context)?,
        }
    };
    validate_fragment_isa(&fragment, context.request)?;
    Ok(fragment)
}

/// Defense in depth: scenario preflight selects only known supported shapes,
/// and every concrete instruction is checked again after emission. Pseudo
/// instructions are the fragment emitter's base-I sequences (`li`, local
/// branches and bound label addresses); the request itself requires I.
fn validate_fragment_isa(
    fragment: &PairFragment,
    request: &FragmentProgramRequest,
) -> Result<(), FragmentValidationError> {
    for (hart, instructions) in fragment.code.iter().enumerate() {
        for instruction in instructions {
            let Some(metadata) = instruction.instruction_metadata() else {
                continue;
            };
            if !request.supports_instruction(metadata.mnemonic()) {
                return Err(FragmentValidationError::CapabilityUnavailable(format!(
                    "hart {hart} instruction `{}` is not supported by enabled extensions {:?}",
                    metadata.mnemonic(),
                    request.enabled_extensions
                )));
            }
        }
    }
    if let Some(system) = &fragment.system {
        for version in &system.code_versions {
            for text in &version.instructions {
                let mnemonic = text.split_whitespace().next().unwrap_or_default();
                if !request.supports_instruction(mnemonic) {
                    return Err(FragmentValidationError::CapabilityUnavailable(format!(
                        "dynamic code instruction `{mnemonic}` is not supported by enabled extensions {:?}",
                        request.enabled_extensions
                    )));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn emitter_for(hart: u32, context: &FragmentBuildContext<'_>) -> HartEmitter {
    let mut emitter = HartEmitter::new(hart, context.request.xlen, context.registers);
    emitter.set_permanent_temporaries(&context.request.temp_registers);
    emitter.set_randomize_binary_source_order(context.spec.rng_scheme.uses_isolated_v3_behavior());
    emitter.set_randomize_boundary_alu_immediates(
        matches!(
            context.spec.rng_scheme,
            super::spec::FragmentRngScheme::IsolatedV4
                | super::spec::FragmentRngScheme::IsolatedV5
                | super::spec::FragmentRngScheme::IsolatedV6
                | super::spec::FragmentRngScheme::IsolatedV7
                | super::spec::FragmentRngScheme::IsolatedV8
        ) && context.randomization_enabled(),
    );
    emitter.set_default_alu_role(if context.randomization_enabled() {
        riscv_instruction_types::FragmentInstructionRole::RandomBody
    } else {
        riscv_instruction_types::FragmentInstructionRole::RequiredStep
    });
    emitter.pseudo(riscv_instruction_types::PseudoInstruction::OptionPush);
    emitter.pseudo(riscv_instruction_types::PseudoInstruction::OptionNoRvc);
    emitter.pseudo(riscv_instruction_types::PseudoInstruction::OptionNoRelax);
    for register in context
        .registers
        .ordinary()
        .into_iter()
        .chain(std::iter::once(context.registers.address))
        .chain(context.request.temp_registers.iter())
    {
        emitter
            .li(register, 0, None)
            .expect("validated register roles and zero immediate");
    }
    emitter
}

pub(crate) fn emit_error(error: RandomGenerationError) -> FragmentValidationError {
    FragmentValidationError::Request(error.to_string())
}

pub(crate) fn ready(
    emitter: &mut HartEmitter,
    context: &FragmentBuildContext<'_>,
) -> Result<(), FragmentValidationError> {
    let hart = emitter.hart as usize;
    emitter
        .begin_body(
            context.control_offset(context.ready_words[hart]),
            context.control_offset(context.ready_words[1 - hart]),
            context.ready_words,
            &format!("{}_ready_h{hart}", context.label_stem),
        )
        .map_err(emit_error)
}

pub(crate) fn finish_fragment(
    context: &FragmentBuildContext<'_>,
    variant: &str,
    emitters: Vec<HartEmitter>,
    _poll_sites: Vec<PollSite>,
    stable_regions: ByteSet,
) -> Result<PairFragment, FragmentValidationError> {
    let mut code = Vec::new();
    let mut local_effects = Vec::new();
    let mut local_accesses = Vec::new();
    let mut internal_joins = Vec::new();
    let mut memory_reads = Vec::new();
    let mut memory_writes = Vec::new();
    let mut invariant_writes = Vec::new();
    let mut normal_register_writes = Vec::new();
    let mut address_register_writes = Vec::new();
    let mut register_reads = Vec::new();
    let mut temp_clobbers = Vec::new();
    let mut traceable_counts = Vec::new();
    let mut seals = Vec::new();
    let mut instruction_roles = Vec::new();
    let mut scene_spans = Vec::new();
    let mut polls = Vec::new();
    let mut retries = Vec::new();
    for mut emitter in emitters {
        let hart = emitter.hart as usize;
        let has_post_body_integer_slot = !matches!(variant, "forward-diamond" | "bounded-loop")
            && super::scene_ir::plan_integer_dataflow_slot(context.request, context.spec)
                .map_err(FragmentValidationError::Request)?
                .is_some();
        if has_post_body_integer_slot {
            let slot_hart = emitter.hart;
            let exported_register = context.with_randomized_slot(
                &mut emitter,
                INTEGER_DATAFLOW_SPAN_ID,
                slot_hart,
                reg::RNG_SLOT_SCENE_ALU_TAIL,
                0,
                reg::RNG_SLOT_SCENE_ALU_TAIL ^ u64::from(slot_hart),
                &mut (),
                |emitter, rng, _| reg::emit_scene_alu_tail_in_slot(context, emitter, rng),
            )?;
            reg::emit_integer_dataflow_successor_consumer(&mut emitter, exported_register)?;
        } else {
            reg::emit_scene_alu_tail(context, &mut emitter)?;
        }
        emitter
            .end_body(
                context.control_offset(context.done_words[hart]),
                context.control_offset(context.done_words[1 - hart]),
                context.done_words,
                &format!("{}_done_h{hart}", context.label_stem),
            )
            .map_err(emit_error)?;
        emitter.pseudo(riscv_instruction_types::PseudoInstruction::OptionPop);
        seals.push(emitter.seal().expect("closed seal").clone());
        instruction_roles.push(emitter.roles().to_vec());
        scene_spans.push(emitter.scene_spans().to_vec());
        polls.extend_from_slice(emitter.polls());
        retries.extend_from_slice(emitter.retries());
        let (instructions, effects, accesses, joins) = emitter.into_fragment_parts();
        let mut gpr_reads = RegSet::new();
        for instruction in &instructions {
            let compare_operand = instruction
                .instruction_metadata()
                .and_then(|metadata| metadata.concurrency_semantics())
                .and_then(|semantics| semantics.compare_operand.as_deref());
            let reads_destination = instruction.instruction_metadata().is_some_and(|metadata| {
                super::spec::randomized_focused_integer_alu_shape(
                    metadata.mnemonic(),
                    context.request.xlen,
                )
                .is_some_and(|shape| shape.reads_destination)
            });
            for operand in instruction.register_operands() {
                if operand.register.bank == riscv_instruction_types::RegisterBank::Integer
                    && operand.register.physical_number != 0
                    && (matches!(
                        operand.usage,
                        RuntimeOperandUsage::Source | RuntimeOperandUsage::MemoryBase
                    ) || compare_operand == Some(operand.name)
                        || (reads_destination && operand.usage == RuntimeOperandUsage::Destination))
                {
                    gpr_reads.insert(operand.register.physical_number);
                }
            }
        }
        register_reads.push(gpr_reads);
        let mut reads = ByteSet::new();
        let mut writes = ByteSet::new();
        let mut invariant = ByteSet::new();
        for access in &accesses {
            // A dynamic access envelope is an ownership proof, not an exact
            // architectural byte effect. Its width/direction/address domain
            // remains in LocalAccess and the versioned manifest record.
            if access.dynamic.is_some() {
                continue;
            }
            let range = HartEmitter::access_range(access);
            if access.write {
                writes.insert(range);
                if access.invariant {
                    invariant.insert(range);
                }
            } else {
                reads.insert(range);
            }
        }
        let mut ordinary = RegSet::new();
        let mut addresses = RegSet::new();
        let mut temporary = RegSet::new();
        for effect in &effects {
            if let Some(rd) = effect.destination {
                if rd == context.registers.address {
                    addresses.insert(rd);
                } else if matches!(
                    effect.effect,
                    MultihartComparisonEffect::RecordOnlyRegister { .. }
                ) {
                    temporary.insert(rd);
                } else {
                    ordinary.insert(rd);
                }
            }
        }
        traceable_counts.push(
            instructions
                .iter()
                .filter(|i| super::is_traceable(i))
                .count(),
        );
        normal_register_writes.push(ordinary);
        address_register_writes.push(addresses);
        temp_clobbers.push(temporary);
        memory_reads.push(reads);
        memory_writes.push(writes);
        invariant_writes.push(invariant);
        code.push(instructions);
        local_effects.push(effects);
        local_accesses.push(accesses);
        internal_joins.push(joins);
    }
    let resources = context.spec.resources.clone();
    let poll_sites = polls
        .iter()
        .map(|poll| PollSite {
            hart: poll.hart_id,
            offset: poll.byte_offset,
            width_bytes: poll.width_bytes,
            published_value: poll.published_value,
        })
        .collect();
    let control_words = context
        .ready_words
        .into_iter()
        .chain(context.done_words)
        .chain(context.control_words.iter().copied())
        .collect();
    Ok(PairFragment {
        instance_id: context.spec.instance_id,
        kind: context.spec.kind,
        variant: variant.into(),
        code,
        local_effects,
        local_accesses,
        entry_requirements: EntryRequirements {
            defined_registers: vec![RegSet::new(); 2],
            initialized_bytes: ByteSet::new(),
            stable_regions,
        },
        effects: FragmentEffects {
            register_reads,
            normal_register_writes,
            address_register_writes,
            temp_clobbers,
            memory_reads,
            memory_writes,
            invariant_writes,
            resources,
        },
        traceable_counts,
        control_words,
        ready_words: context.ready_words,
        done_words: context.done_words,
        protected_windows: vec![ByteRange::new(0, context.request.layout.total_size)],
        poll_sites,
        internal_joins,
        seals,
        instruction_roles,
        scene_spans,
        polls,
        retries,
        system: None,
        random_streams: Some(context.random_streams.borrow().clone()),
    })
}
