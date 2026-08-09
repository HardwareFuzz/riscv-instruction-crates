//! Provider-neutral multi-hart plans, typed targets and protocol records.
//!
//! These types describe architectural relationships and bounded lifecycles;
//! they do not embed simulator scheduling assumptions. Unsupported provider
//! capabilities remain explicit rows in capability matrices and reports.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AtomicMemoryOrdering, CrossHartActivePteGlobality, CrossHartActiveSatpScenario,
    CrossHartActiveSatpTarget, CrossHartActiveTranslationStage, CrossHartCmoScenario,
    CrossHartFenceScenario, CrossHartInstructionFetchScenario, CrossHartLrScScenario,
    CrossHartNonTemporalHintScenario, CrossHartShadowStackScenario, CrossHartStackFrameScenario,
    CrossHartTableJumpScenario, CrossHartTranslationExecutionContext,
    CrossHartTranslationFenceScenario, CrossHartTranslationFenceScope,
    CrossHartTranslationFenceTarget, CrossHartVectorMemoryScenario, CrossHartZawrsScenario,
    FenceMode, InstructionSequence, LrScReservationSetStrategy, MultihartAddressTopology,
    MultihartHotspotScenario, MultihartHotspotTopology, MultihartInteractionGraph,
    MultihartInteractionKind, MultihartLifecyclePlan, MultihartMemoryInteractionScenario,
    MultihartMemoryLayoutContract, MultihartMemoryObject, PseudoInstruction, RegisterBank,
    RegisterDependencyPattern, StackFrameSequenceOperation, VectorTypeImmediate, XLen,
};

/// Reduced typed concurrency class persisted for each coupled target.  LR/SC
/// and waits use their dedicated protocol records rather than this generic
/// fixed-footprint classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartMemoryAccessClass {
    PlainLoad,
    PlainStore,
    AtomicRmw,
    CompareAndSwap,
    AcquireLoad,
    ReleaseStore,
    PrefetchHint,
    OtherFixedMemory,
}

/// Versioned memory-model litmus families owned by the instruction generator.
/// The execution harness only supplies scheduling, memory mapping, markers,
/// and Spike/DUT lifecycle; it must not recreate these target streams from
/// mnemonic heuristics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartLitmusFamily {
    Mp,
    Sb,
    Lb,
    Iriw,
    Wrc,
    Rwc,
    Dekker,
    /// Coherence-order read/read pair on one location.
    Corr,
    /// Coherence-order read/write pair on one location.
    Corw,
    /// Coherence-order write/read pair on one location.
    Cowr,
    /// Coherence-order write/write pair on one location.
    Coww,
    /// Mixed-size byte/word publication on one naturally aligned object.
    MixedSize,
    /// Dependency-ordered publication/observation.
    Dependency,
    /// RMW publication representative.  The plan carries its exact A/Zaamo
    /// requirements instead of making the harness infer them from the text.
    Rmw,
    /// The explicit `fence.tso` instruction under the Ztso contract.
    FenceTso,
    /// Two hart compare-and-swap contention with independent expected values.
    CasContention,
    /// Zalasr release-store/acquire-load publication pair.
    ZalasrPublication,
    /// Two finite LR/SC target streams sharing one naturally aligned word.
    LrScContention,
    /// Bounded hint-only spin perturbation; it has no memory-model oracle.
    PauseSpin,
    /// Three-hart publication followed by an AMO RMW and a reader.  The
    /// observed value remains record-only; the family exists to keep the
    /// release-sequence-shaped target stream explicit and reproducible.
    ReleaseSequence,
    /// Four-hart release-sequence relay: publisher, two distinct RMW
    /// operations, and a final reader.  The reader value remains
    /// record-only; this family exists to exercise a longer finite chain.
    ReleaseSequenceChain,
    /// Four-hart token handoff shape.  Each hart performs a finite
    /// load/store handoff on the shared words; the harness supplies the
    /// outer start barrier and completion markers, so this family never
    /// relies on an unbounded spin loop.
    TokenRing,
    /// One sink hart observes stores issued by three independent publishers.
    /// The stores are deliberately finite and the observed value is
    /// record-only; this is a fan-in pressure shape, not a result oracle.
    FanIn,
    /// One publisher is observed by three independent reader harts.  Each
    /// reader has its own finite target stream and completion marker.
    FanOut,
    /// Four harts execute a fence-bracketed publication/observation shape
    /// before the common bounded completion protocol.  It exercises a
    /// barrier-shaped schedule without embedding an unbounded barrier loop
    /// in the target stream.
    BoundedBarrier,
    /// Two harts contend with AMOSWAP and then perform a finite readback.
    /// This keeps the AMOSWAP old-value/write path distinct from AMOADD and
    /// CAS contention while retaining a bounded fallthrough.
    AmoSwapContention,
    /// Four harts issue different logical/min-max AMOs to one naturally
    /// aligned word.  The family is an opcode-diverse RMW pressure shape,
    /// not a value oracle.
    AmoLogicalContention,
    /// A finite seqlock-shaped publication: writer sequence/data/sequence
    /// stores and reader sequence/data/sequence loads.  The reader never
    /// spins; all observations are record-only so termination is independent
    /// of the interleaving.
    SeqlockSnapshot,
    /// A finite A-B-A writer sequence paired with a CAS observer.  It keeps
    /// the ABA-shaped memory history explicit without making CAS success a
    /// prerequisite for the exit path.
    AbaCasContention,
    /// Three-hart ticket-style allocation and serving publication.  Every
    /// hart performs one finite AMO/observation step; no hart spins waiting
    /// for a ticket owner.
    TicketHandoff,
    /// Natural-word and halfword AMOs overlap one shared object.  This is an
    /// explicit Zabha domain and is never substituted with a plain byte/word
    /// pair when the capability is unavailable.
    MixedSizeAtomicContention,
    /// A load feeds a bounded address calculation before a second load.  The
    /// mask keeps the effective address inside the declared object while the
    /// dependency remains visible in the typed target stream.
    AddressDependency,
    /// A load controls a branch that skips only an inserted local helper; the
    /// next typed store is reached on both branch outcomes, so control
    /// dependence cannot strand a marker or exit path.
    ControlDependency,
    /// Three-hart LR/SC victim with two independent finite writers.  The
    /// writers never retry and the victim never makes SC success mandatory.
    LrScMultiWriter,
    /// Four-hart hierarchical publication: two leaves publish, one parent
    /// combines finite observations, and a root performs a final readback.
    /// No phase is implemented as a spin barrier; all values are record-only.
    TreeReduction,
    /// Two harts exercise a store-to-load forwarding path locally while the
    /// peer observes the same object through a finite cross-hart stream.  The
    /// forwarded value and the peer observation are record-only; neither is a
    /// completion condition.
    StoreForwarding,
    /// Four harts issue signed and unsigned min/max AMOs to one naturally
    /// aligned word.  This keeps the min/max opcode class distinct from the
    /// logical-AMO family instead of letting AMOADD/AMOMAXU stand in for it.
    AmoMinMaxContention,
    /// A finite LR/SC victim is interfered with by writers to a distinct
    /// object in the same declared cache-line/reservation-set topology.  The
    /// generator records the topology explicitly; SC success is record-only.
    LrScReservationAlias,
    /// Two harts issue compare-and-swap operations whose expected values both
    /// intentionally mismatch the initialized object.  Failure is the target
    /// path, but it never gates marker or final exit.
    CasBothFail,
    /// Four harts execute the same finite publication/readback shape with
    /// distinct FENCE predecessor/successor masks.  The mask is retained as
    /// part of the typed target; no single observed ordering is an oracle.
    FenceDomainMatrix,
    /// Four harts execute AMOADD with relaxed, acquire, release, and
    /// acquire-release ordering bits.  Keeping these encodings distinct
    /// exercises aq/rl decode and retirement under contention.
    AmoOrderingMatrix,
    /// Three finite relation-shaped streams: an internal store-to-load
    /// observation (Rfi), a load followed by a peer write (Fr), and an
    /// LR/SC reservation handoff (Rsw-shaped).  The relation names describe
    /// the target shape only; no single Spike interleaving is an oracle.
    RfiFrRsw,
}

impl MultihartLitmusFamily {
    pub const ALL: [Self; 42] = [
        Self::Mp,
        Self::Sb,
        Self::Lb,
        Self::Iriw,
        Self::Wrc,
        Self::Rwc,
        Self::Dekker,
        Self::Corr,
        Self::Corw,
        Self::Cowr,
        Self::Coww,
        Self::MixedSize,
        Self::Dependency,
        Self::Rmw,
        Self::FenceTso,
        Self::CasContention,
        Self::ZalasrPublication,
        Self::LrScContention,
        Self::PauseSpin,
        Self::ReleaseSequence,
        Self::ReleaseSequenceChain,
        Self::TokenRing,
        Self::FanIn,
        Self::FanOut,
        Self::BoundedBarrier,
        Self::AmoSwapContention,
        Self::AmoLogicalContention,
        Self::SeqlockSnapshot,
        Self::AbaCasContention,
        Self::TicketHandoff,
        Self::MixedSizeAtomicContention,
        Self::AddressDependency,
        Self::ControlDependency,
        Self::LrScMultiWriter,
        Self::TreeReduction,
        Self::StoreForwarding,
        Self::AmoMinMaxContention,
        Self::LrScReservationAlias,
        Self::CasBothFail,
        Self::FenceDomainMatrix,
        Self::AmoOrderingMatrix,
        Self::RfiFrRsw,
    ];

    pub const fn hart_count(self) -> usize {
        match self {
            Self::Iriw => 4,
            Self::Wrc | Self::Rwc | Self::ReleaseSequence | Self::RfiFrRsw => 3,
            Self::ReleaseSequenceChain
            | Self::TokenRing
            | Self::FanIn
            | Self::FanOut
            | Self::BoundedBarrier
            | Self::TreeReduction
            | Self::AmoLogicalContention
            | Self::AmoMinMaxContention
            | Self::FenceDomainMatrix
            | Self::AmoOrderingMatrix => 4,
            Self::AbaCasContention
            | Self::TicketHandoff
            | Self::LrScMultiWriter
            | Self::LrScReservationAlias => 3,
            _ => 2,
        }
    }

    pub const fn model_name(self) -> &'static str {
        match self {
            Self::Mp => "MP",
            Self::Sb => "SB",
            Self::Lb => "LB",
            Self::Iriw => "IRIW",
            Self::Wrc => "WRC",
            Self::Rwc => "RWC",
            Self::Dekker => "DEKKER",
            Self::Corr => "CoRR",
            Self::Corw => "CoRW",
            Self::Cowr => "CoWR",
            Self::Coww => "CoWW",
            Self::MixedSize => "MIXED-SIZE",
            Self::Dependency => "DEPENDENCY",
            Self::Rmw => "RMW-PUBLICATION",
            Self::FenceTso => "FENCE.TSO",
            Self::CasContention => "CAS-CONTENTION",
            Self::ZalasrPublication => "ZALASR-PUBLICATION",
            Self::LrScContention => "LR-SC-CONTENTION",
            Self::PauseSpin => "PAUSE-SPIN",
            Self::ReleaseSequence => "RELEASE-SEQUENCE",
            Self::ReleaseSequenceChain => "RELEASE-SEQUENCE-CHAIN",
            Self::TokenRing => "TOKEN-RING",
            Self::FanIn => "FAN-IN",
            Self::FanOut => "FAN-OUT",
            Self::BoundedBarrier => "BOUNDED-BARRIER",
            Self::AmoSwapContention => "AMO-SWAP-CONTENTION",
            Self::AmoLogicalContention => "AMO-LOGICAL-CONTENTION",
            Self::SeqlockSnapshot => "SEQLOCK-SNAPSHOT",
            Self::AbaCasContention => "ABA-CAS-CONTENTION",
            Self::TicketHandoff => "TICKET-HANDOFF",
            Self::MixedSizeAtomicContention => "MIXED-SIZE-ATOMIC-CONTENTION",
            Self::AddressDependency => "ADDRESS-DEPENDENCY",
            Self::ControlDependency => "CONTROL-DEPENDENCY",
            Self::LrScMultiWriter => "LR-SC-MULTI-WRITER",
            Self::TreeReduction => "TREE-REDUCTION",
            Self::StoreForwarding => "STORE-FORWARDING",
            Self::AmoMinMaxContention => "AMO-MIN-MAX-CONTENTION",
            Self::LrScReservationAlias => "LR-SC-RESERVATION-ALIAS",
            Self::CasBothFail => "CAS-BOTH-FAIL",
            Self::FenceDomainMatrix => "FENCE-DOMAIN-MATRIX",
            Self::AmoOrderingMatrix => "AMO-ORDERING-MATRIX",
            Self::RfiFrRsw => "RFI-FR-RSW",
        }
    }
}

/// Ordering primitive used by a typed litmus plan.  The execution harness
/// records this metadata and renders only the canonical target opcodes from
/// the plan; it does not infer ordering from assembly text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartLitmusOrderingVariant {
    Relaxed,
    FenceRwRw,
    FenceTso,
    AcquireRelease,
}

impl Default for MultihartLitmusOrderingVariant {
    fn default() -> Self {
        Self::Relaxed
    }
}

/// A real producer/consumer relationship in a litmus target stream.  The
/// edge is persisted so a consumer can verify that a generated dependency is
/// not merely a dead arithmetic instruction between two memory operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartDependencyKind {
    Address,
    Data,
    Control,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartDependencyEdge {
    pub producer_hart_id: u32,
    pub producer_slot: usize,
    pub consumer_hart_id: u32,
    pub consumer_slot: usize,
    pub kind: MultihartDependencyKind,
    pub produced_register: u8,
    pub consumed_register: u8,
}

/// Explicit launch order for a generated multi-hart capsule.  The harness
/// records and realizes this order; it must not infer one from rendered
/// assembly or silently replace it when a platform cannot realize it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartLaunchOrder {
    HartIdAscending,
    HartIdDescending,
    SeededPermutation,
    PublisherFirst,
    ObserverFirst,
    VictimFirst,
    AggressorFirst,
}

impl Default for MultihartLaunchOrder {
    fn default() -> Self {
        Self::HartIdAscending
    }
}

/// Finite delay/retry strategy used by a multi-hart schedule.  These are
/// metadata values as well as generator inputs; every rendered wait still
/// receives an independent local countdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartBackoffStrategy {
    None,
    Fixed,
    Linear,
    BoundedExponential,
    SeededTable,
}

impl Default for MultihartBackoffStrategy {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartSchedulePhase {
    Launch,
    PreTarget,
    BetweenTargets,
    PostTarget,
    Poll,
    Retry,
    Completion,
}

/// Deterministic finite schedule shape used to skew hart progress.  A shape
/// changes only the order and bounded delay of helper NOPs; it never changes,
/// removes, or duplicates an original typed target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartScheduleShape {
    /// All harts receive the same phase delay.
    Synchronized,
    /// Later hart IDs receive larger bounded delays.
    AscendingSkew,
    /// Earlier hart IDs receive larger bounded delays.
    DescendingSkew,
    /// Alternate the smallest and largest delay across hart IDs.
    AlternatingEdges,
    /// Keep one hart ahead for a bounded burst before releasing the others.
    BurstByHart,
    /// Progress in a forward wave and then a reverse wave.
    Wavefront,
    /// One hart remains a bounded convoy leader while others trail it.
    Convoy,
    /// Increase delays at each epoch to create a finite barrier-like skew.
    BarrierSkew,
    /// Apply the same bounded skew independently within two hart clusters.
    ClusterFirst,
    /// Select all phase delays from the configured domain using the seed.
    SeededJitter,
    /// Give each hart a deterministic turn in hart-id order.  The delay is
    /// still materialized as a finite local helper stream; this shape never
    /// waits for another hart to make progress.
    RoundRobin,
    /// Alternate pressure between adjacent hart pairs.  Even epochs favor
    /// the lower member of each pair and odd epochs favor the upper member.
    PairwisePingPong,
    /// Release hart zero first and give later harts a bounded trailing delay.
    ProducerFirst,
    /// Delay hart zero and release the remaining harts first.  This is the
    /// inverse of `ProducerFirst` and is useful for consumer-before-publisher
    /// observations without an unbounded wait.
    ConsumerFirst,
    /// Hold higher hart IDs back for a finite prefix before allowing them to
    /// join the same schedule domain.
    LateJoin,
    /// Let higher hart IDs finish their local delay prefix earlier, creating a
    /// finite early-exit-shaped interleaving without removing any target.
    EarlyExit,
    /// Rotate the bounded leader by epoch.  This creates owner/producer
    /// turnover while retaining a finite, replayable schedule.
    OwnerRotation,
    /// Choose a deterministic pseudo-random delay for every hart/epoch/phase
    /// from the configured finite domain.  The choice is derived from the
    /// serialized schedule inputs, so it is replayable and never introduces
    /// runtime randomness or an unbounded wait.
    BoundedShuffle,
    /// Increase the delay of later epochs while alternating the leading hart;
    /// this creates finite epoch skew without embedding a barrier.
    EpochStagger,
    /// Release the lower hart cluster first and the upper cluster later in
    /// pre-target phases, then reverse the order after the target.  This is a
    /// finite fan-out/fan-in-shaped schedule, not a runtime barrier.
    FanOutFanIn,
    /// A forward relay wave followed by a reverse completion wave.  Every
    /// delay remains local and finite, so a missing peer cannot block exit.
    RelayWave,
}

impl Default for MultihartScheduleShape {
    fn default() -> Self {
        Self::SeededJitter
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartSchedulePoint {
    pub hart_id: u32,
    pub epoch: u32,
    pub phase: MultihartSchedulePhase,
    pub delay_count: u32,
    pub strategy: MultihartBackoffStrategy,
}

/// Realized, finite schedule metadata attached to a complete instruction
/// program.  It is deliberately independent of a simulator's notion of
/// fairness: the only required property is that every requested delay is
/// finite and replayable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartSchedulePlan {
    #[serde(default)]
    pub shape: MultihartScheduleShape,
    /// The sole hart permitted to publish the successful completion value.
    /// Older plans omitted this field and therefore default to hart zero.
    #[serde(default)]
    pub completion_owner_hart: u32,
    pub launch_order: MultihartLaunchOrder,
    /// Concrete permutation selected for `SeededPermutation` and recorded for
    /// every other launch policy as well.  The enum alone is not enough to
    /// replay a seeded order after serialization.
    #[serde(default)]
    pub realized_hart_order: Vec<u32>,
    pub backoff_strategy: MultihartBackoffStrategy,
    pub epoch_count: u32,
    pub points: Vec<MultihartSchedulePoint>,
    pub max_total_delay_instructions_per_hart: u32,
}

impl Default for MultihartSchedulePlan {
    fn default() -> Self {
        Self {
            shape: MultihartScheduleShape::default(),
            completion_owner_hart: 0,
            launch_order: MultihartLaunchOrder::HartIdAscending,
            realized_hart_order: Vec::new(),
            backoff_strategy: MultihartBackoffStrategy::None,
            epoch_count: 1,
            points: Vec::new(),
            max_total_delay_instructions_per_hart: 0,
        }
    }
}

/// Stable generator-owned identity for one architectural target.  It is
/// deliberately independent of the linked PC so reduction and replay retain
/// identity when helper code moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StableTargetId(pub u64);

/// Stable identity written into Spike trace/marker maps for one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StableTraceId(pub u64);

/// Generator-owned label identity.  Renderers choose the textual spelling;
/// semantic code never parses or compares assembler label strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TypedLabelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartExpectedExceptionPolicy {
    NoUnexpectedException,
    ImplementationDefinedIllegalInstructionMayResume,
    IntentionalExceptionMustResume,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartTargetRole {
    Instruction,
    Publisher,
    Reader,
    Writer,
    AtomicRmw {
        width_bytes: u16,
        ordering: AtomicMemoryOrdering,
    },
    CompareAndSwap {
        width_bytes: u16,
        ordering: AtomicMemoryOrdering,
    },
    LoadReserved {
        width_bytes: u16,
        ordering: AtomicMemoryOrdering,
    },
    StoreConditional {
        width_bytes: u16,
        ordering: AtomicMemoryOrdering,
    },
    Fence {
        predecessor: FenceMode,
        successor: FenceMode,
    },
    ControlDependencyBranch,
    ControlDependencyJoin,
    RecordOnlyObserver,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartContinuationPolicy {
    FallThrough,
    RejoinAt {
        label: TypedLabelId,
    },
    SkipLocalHelpersAndRejoin {
        helper_count: usize,
        join_label: TypedLabelId,
    },
    BoundedRetry {
        retry_budget: u32,
        timeout_label: TypedLabelId,
        continuation_label: TypedLabelId,
    },
    ExpectedTrapResume {
        continuation_label: TypedLabelId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartTypedTarget<T> {
    pub target_id: StableTargetId,
    pub trace_id: StableTraceId,
    pub slot: usize,
    pub instruction: T,
    pub role: MultihartTargetRole,
    pub continuation: MultihartContinuationPolicy,
    pub expected_exception: MultihartExpectedExceptionPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHartPlan<T> {
    pub hart_id: u32,
    pub targets: Vec<MultihartTypedTarget<T>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssemblerDirective {
    Section(String),
    Align(u32),
    Global(String),
    Option(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssemblyDataDefinition {
    Byte(Vec<u8>),
    Word(Vec<u32>),
    Doubleword(Vec<u64>),
    Zero(usize),
}

/// Typed execution IR.  Architectural targets and helpers remain typed until
/// the final GNU-assembly renderer; labels, directives and data are distinct
/// variants and therefore cannot accidentally enter opcode coverage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartAssemblyItem<T> {
    Target {
        target_id: StableTargetId,
        trace_id: StableTraceId,
        instruction: T,
    },
    Helper {
        helper_id: u64,
        instruction: T,
    },
    Pseudo {
        helper_id: u64,
        instruction: PseudoInstruction,
    },
    Label(TypedLabelId),
    Directive(AssemblerDirective),
    Data(AssemblyDataDefinition),
    Comment(String),
}

/// Provider-neutral typed litmus target description.  The instruction type
/// remains generic so this crate does not depend on the generated
/// `RiscvInstruction` enum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartLitmusPlan<T> {
    pub family: MultihartLitmusFamily,
    pub model_version: String,
    /// Stable, generator-owned variant identity.  Matrix expanders use this
    /// field to distinguish otherwise identical family records without
    /// making the execution harness infer a variant from rendered assembly.
    /// The field is additive so older serialized plans remain readable.
    #[serde(default)]
    pub variant_key: String,
    pub hart_count: usize,
    /// Generator-owned finite lifecycle contract.  The harness may render
    /// this contract into its template, but it must not invent a second
    /// unbounded wait/exit protocol or silently change the completion owner.
    #[serde(default)]
    pub lifecycle: Option<MultihartLifecyclePlan>,
    /// Optional relationship for families whose correctness-sensitive
    /// address geometry is part of the typed strategy.  `None` preserves the
    /// legacy two-object litmus layout; a value must be honored by the
    /// renderer and may not be silently replaced with another topology.
    #[serde(default)]
    pub address_topology: Option<MultihartAddressTopology>,
    #[serde(default)]
    pub ordering_variant: MultihartLitmusOrderingVariant,
    /// Exact target ISA contract.  Consumers must pass this set unchanged to
    /// the assembler/Spike capability layer; it is never inferred from a
    /// rendered mnemonic or silently augmented by the harness.
    #[serde(default)]
    pub exact_requested_extension_set: Vec<String>,
    pub harts: Vec<MultihartHartPlan<T>>,
    pub expected_outcome_classes: Vec<String>,
    #[serde(default)]
    pub dependency_edges: Vec<MultihartDependencyEdge>,
}

/// Stateful multi-hart families whose executable capsule needs more than a
/// plain memory pair.  The plan is intentionally provider-neutral: a harness
/// may report an assembler/Spike/platform gap, but it may not drop the family
/// or replace its original typed target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartPropertyFamily {
    MixedAtomic,
    /// RV64 W/D AMO ordering matrix.  The original width and aq/rl bits are
    /// retained as typed targets; old-value observations remain record-only.
    AtomicWidthOrdering,
    VectorMemory,
    TranslationFence,
    ShadowStack,
    StackFrame,
    TableJump,
    /// Opaque may-be-operation instructions.  The family records operands
    /// and termination only; it never assumes an implementation-specific
    /// operation is a NOP or derives a result oracle from the mnemonic.
    MopOpaque,
}

impl MultihartPropertyFamily {
    pub const ALL: [Self; 8] = [
        Self::MixedAtomic,
        Self::AtomicWidthOrdering,
        Self::VectorMemory,
        Self::TranslationFence,
        Self::ShadowStack,
        Self::StackFrame,
        Self::TableJump,
        Self::MopOpaque,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::MixedAtomic => "mixed-atomic",
            Self::AtomicWidthOrdering => "atomic-width-ordering",
            Self::VectorMemory => "vector-memory",
            Self::TranslationFence => "translation-fence",
            Self::ShadowStack => "shadow-stack",
            Self::StackFrame => "stack-frame",
            Self::TableJump => "table-jump",
            Self::MopOpaque => "mop-opaque",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartPropertyPlan<T> {
    pub family: MultihartPropertyFamily,
    pub model_version: String,
    pub xlen: XLen,
    /// Stable identity for an expanded stateful-family matrix cell.
    #[serde(default)]
    pub variant_key: String,
    pub exact_requested_extension_set: Vec<String>,
    pub hart_count: usize,
    pub harts: Vec<MultihartHartPlan<T>>,
    pub expected_exception_policy: String,
    pub platform_contract: String,
}

/// One capability decision in the exhaustive multi-hart provider matrix.
/// Unsupported rows remain in the denominator with their exact missing
/// extensions; callers must never silently remove them while adapting a
/// provider profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCapabilityFamilyCell {
    pub family_kind: String,
    pub family_name: String,
    pub variant_key: String,
    pub hart_count: usize,
    pub exact_requested_extension_set: Vec<String>,
    pub supported: bool,
    pub missing_extensions: Vec<String>,
}

/// Generator-owned exhaustive matrix for one exact CPU capability profile.
/// It separates architectural family applicability from schedule/address
/// sampling so execution runners can prove every dimension was actually
/// materialized instead of merely placing alternatives in a random domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCapabilityMatrixPlan {
    pub schema_version: u32,
    pub xlen: XLen,
    pub exact_supported_extension_set: Vec<String>,
    pub family_cells: Vec<MultihartCapabilityFamilyCell>,
    pub schedule_shapes: Vec<MultihartScheduleShape>,
    pub launch_orders: Vec<MultihartLaunchOrder>,
    pub backoff_strategies: Vec<MultihartBackoffStrategy>,
    pub address_topologies: Vec<MultihartAddressTopology>,
    pub interaction_graphs: Vec<MultihartInteractionGraph>,
    pub memory_interaction_scenarios: Vec<MultihartMemoryInteractionScenario>,
}

fn validate_typed_harts<T>(
    expected_hart_count: usize,
    harts: &[MultihartHartPlan<T>],
) -> Result<(), String> {
    if harts.len() != expected_hart_count {
        return Err(format!(
            "hart plan count {} does not match declared count {expected_hart_count}",
            harts.len()
        ));
    }
    let mut target_ids = BTreeSet::new();
    let mut trace_ids = BTreeSet::new();
    for (hart_index, hart) in harts.iter().enumerate() {
        if hart.hart_id as usize != hart_index {
            return Err(format!(
                "hart slot {hart_index} carries non-contiguous id {}",
                hart.hart_id
            ));
        }
        if hart.targets.is_empty() {
            return Err(format!(
                "hart {} has no architectural targets",
                hart.hart_id
            ));
        }
        for (slot, target) in hart.targets.iter().enumerate() {
            if target.slot != slot {
                return Err(format!(
                    "hart {} target vector slot {slot} carries slot {}",
                    hart.hart_id, target.slot
                ));
            }
            if !target_ids.insert(target.target_id) {
                return Err(format!("duplicate target id {}", target.target_id.0));
            }
            if !trace_ids.insert(target.trace_id) {
                return Err(format!("duplicate trace id {}", target.trace_id.0));
            }
            if let MultihartContinuationPolicy::BoundedRetry { retry_budget, .. } =
                &target.continuation
            {
                if *retry_budget == 0 {
                    return Err(format!(
                        "hart {} target {slot} has a zero bounded-retry budget",
                        hart.hart_id
                    ));
                }
            }
        }
    }
    Ok(())
}

impl<T> MultihartLitmusPlan<T> {
    pub fn validate_typed_targets(&self) -> Result<(), String> {
        validate_typed_harts(self.hart_count, &self.harts)
    }
}

impl<T> MultihartPropertyPlan<T> {
    pub fn validate_typed_targets(&self) -> Result<(), String> {
        validate_typed_harts(self.hart_count, &self.harts)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedRegisterDependencyChain {
    pub pattern: RegisterDependencyPattern,
    pub slots: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedRegisterDependencyEdge {
    pub pattern: RegisterDependencyPattern,
    pub earlier_slot: usize,
    pub later_slot: usize,
    pub register_bank: RegisterBank,
    pub start_register: u8,
    pub register_count: u8,
    pub earlier_operands: Vec<String>,
    pub later_operands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HartRegisterDependencyPlan {
    pub hart_id: u32,
    pub scalar_eligible_slot_count: usize,
    pub scalar_target_slot_count: usize,
    pub scalar_covered_slot_count: usize,
    pub scalar_chains: Vec<GeneratedRegisterDependencyChain>,
    pub scalar_edges: Vec<GeneratedRegisterDependencyEdge>,
    pub vector_eligible_slot_count: usize,
    pub vector_target_slot_count: usize,
    pub vector_covered_slot_count: usize,
    pub vector_chains: Vec<GeneratedRegisterDependencyChain>,
    pub vector_edges: Vec<GeneratedRegisterDependencyEdge>,
}

/// Exact ISA/property capabilities supplied by the caller for architecture
/// helpers that are not ordinary random targets.  These flags are validated;
/// the instruction crate never turns one on to make a scenario buildable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartIsaCapabilities {
    pub xlen: XLen,
    /// Exact Zicsr capability used by stateful helper capsules.  It is never
    /// inferred from the presence of a target instruction.
    #[serde(default)]
    pub zicsr: bool,
    /// Exact Zifencei capability used after a remote JVT-entry publication.
    #[serde(default)]
    pub zifencei: bool,
    #[serde(default)]
    pub zimop: bool,
    #[serde(default)]
    pub zicfiss: bool,
    /// Exact presence of the standard Supervisor privilege mode used by
    /// active SSPUSH/SSPOPCHK/SSRDP capsules.
    #[serde(default)]
    pub supervisor_mode: bool,
    /// Exact H capability for HFENCE/HINVAL targets.
    #[serde(default)]
    pub hypervisor_mode: bool,
    /// Exact Svinval capability for fine-grained invalidation sequences.
    #[serde(default)]
    pub svinval: bool,
    pub zalrsc: bool,
    pub zaamo: bool,
    pub za64rs: bool,
    pub za128rs: bool,
    #[serde(default)]
    pub zawrs: bool,
}

/// One pair of slots that the instruction generator deliberately related.
/// Slot numbers refer to the final, block-scheduled streams returned in
/// [`MultihartInstructionProgram`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartCoupledSlot {
    pub hart_a_id: u32,
    pub hart_a_slot: usize,
    pub hart_b_id: u32,
    pub hart_b_slot: usize,
    pub interaction_kind: MultihartInteractionKind,
    pub address_topology: Option<MultihartAddressTopology>,
    #[serde(default)]
    pub memory_scenario: Option<MultihartMemoryInteractionScenario>,
    #[serde(default)]
    pub hart_a_memory_class: Option<MultihartMemoryAccessClass>,
    #[serde(default)]
    pub hart_b_memory_class: Option<MultihartMemoryAccessClass>,
    pub register_numbers_correlated: bool,
    pub memory_addresses_related: bool,
}

/// Stable description of one generated cross-hart LR/SC invalidation
/// protocol.  The executable instructions live in the corresponding slots;
/// this record makes the relationship reportable without parsing assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartLrScProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartLrScScenario,
    pub reservation_set_strategy: Option<LrScReservationSetStrategy>,
    pub writer_address_offset: u16,
    pub victim_hart_id: u32,
    pub victim_slot: usize,
    pub aggressor_hart_id: u32,
    pub aggressor_slot: usize,
    pub access_width_bytes: u16,
    /// Width of the victim LR/SC access.  `access_width_bytes` is retained as
    /// the compatibility alias for this field in older serialized reports.
    #[serde(default)]
    pub victim_access_width_bytes: u16,
    /// Width of the peer operation.  Mixed-width scenarios use the other
    /// legal RV64 width while preserving overlap with the victim access.
    #[serde(default)]
    pub writer_access_width_bytes: u16,
    pub victim_mnemonic: String,
    pub aggressor_mnemonic: String,
    pub poll_budget: u32,
    #[serde(default)]
    pub writer_interference_count: u32,
    #[serde(default)]
    pub writer_stops_before_victim_retry: bool,
    #[serde(default)]
    pub victim_retry_budget: u32,
    #[serde(default)]
    pub request_label: String,
    #[serde(default)]
    pub acknowledge_label: String,
    #[serde(default)]
    pub writer_done_label: String,
    #[serde(default)]
    pub victim_helper_registers: [u8; 7],
    #[serde(default)]
    pub aggressor_helper_registers: [u8; 7],
    #[serde(default)]
    pub expected_sc_policy: CrossHartScPolicy,
}

/// What the execution harness may infer from SC status values in a generated
/// multi-hart capsule.  The current termination-focused runner records status
/// writes but deliberately does not use one Spike interleaving as an RVWMO
/// correctness oracle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossHartScPolicy {
    #[default]
    SingleAttemptRecordOnly,
    FiniteRetryRecordOnly,
}

/// One finite two-sided launch rendezvous attached to an existing coupled
/// target pair.  Helper registers are recorded because they are part of the
/// generated execution capsule even though they are not target operands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoupledTargetRendezvousRecord {
    pub pair_index: usize,
    pub hart_a_id: u32,
    pub hart_a_slot: usize,
    pub hart_b_id: u32,
    pub hart_b_slot: usize,
    pub poll_budget: u32,
    pub hart_a_helper_registers: [u8; 4],
    pub hart_b_helper_registers: [u8; 4],
}

/// One distinct typed target participating in an N-hart shared-memory group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHotspotMemberRecord {
    pub hart_id: u32,
    pub slot: usize,
    pub memory_class: MultihartMemoryAccessClass,
    pub original_typed_opcode: String,
    #[serde(default)]
    pub effective_address: u64,
    /// Fixed target footprint in bytes.  Persisting it makes mixed-width
    /// groups auditable without reparsing generated assembly.  Zero denotes
    /// an older serialized plan that predates this field.
    #[serde(default)]
    pub access_width_bytes: u16,
}

/// Stable machine-readable description of one realized N-hart hotspot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHotspotGroupRecord {
    pub group_index: usize,
    pub scenario: MultihartHotspotScenario,
    #[serde(default)]
    pub topology: MultihartHotspotTopology,
    /// Anchor effective address.  For `SameAddress` every member equals this;
    /// for `SameCacheLine` member records carry their distinct addresses.
    pub effective_address: u64,
    pub members: Vec<MultihartHotspotMemberRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHotspotRendezvousMemberRecord {
    pub hart_id: u32,
    pub slot: usize,
    pub helper_registers: [u8; 4],
}

/// One finite N-way launch rendezvous attached to a hotspot group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartHotspotRendezvousRecord {
    pub group_index: usize,
    pub poll_budget: u32,
    /// Finite number of dynamic executions of every member's original typed
    /// target after the launch rendezvous.  Old persisted records ran once.
    #[serde(default = "default_hotspot_target_epoch_count")]
    pub target_epoch_count: u32,
    pub members: Vec<MultihartHotspotRendezvousMemberRecord>,
}

const fn default_hotspot_target_epoch_count() -> u32 {
    1
}

/// Original NTL target plus the immediately following explicit memory target,
/// paired with an original plain access on another hart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartNonTemporalHintProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartNonTemporalHintScenario,
    pub hinted_hart_id: u32,
    pub hint_slot: usize,
    pub original_typed_hint_opcode: String,
    pub hinted_memory_slot: usize,
    pub original_typed_memory_opcode: String,
    pub peer_hart_id: u32,
    pub peer_slot: usize,
    pub original_typed_peer_opcode: String,
    pub effective_address: u64,
    pub poll_budget: u32,
    pub hinted_helper_registers: [u8; 4],
    pub peer_helper_registers: [u8; 4],
}

/// One bounded remote code-update protocol using two original typed FENCE.I
/// targets.  Labels are persisted because the executable code/ready objects
/// are symbolic inline-text resources rather than ordinary fuzz-memory base
/// addresses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartInstructionFetchProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartInstructionFetchScenario,
    pub writer_hart_id: u32,
    pub writer_slot: usize,
    pub original_typed_writer_opcode: String,
    pub executor_hart_id: u32,
    pub executor_slot: usize,
    pub original_typed_executor_opcode: String,
    pub poll_budget: u32,
    pub patched_instruction_encoding: u32,
    pub patched_result_register: u8,
    pub patched_result_value: u64,
    pub ready_label: String,
    pub code_label: String,
    pub continuation_label: String,
    pub writer_helper_registers: [u8; 4],
    pub executor_helper_registers: [u8; 4],
}

/// One bounded peer rewrite of the selected JVT entry used by an original
/// typed table jump.  Every symbolic resource and typed operand needed for
/// replay is persisted; consumers do not need to recover the relationship by
/// parsing rendered assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartTableJumpProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartTableJumpScenario,
    pub executor_hart_id: u32,
    pub table_jump_slot: usize,
    pub original_typed_table_jump_opcode: String,
    pub table_index: u16,
    pub link_register: u8,
    pub writer_hart_id: u32,
    pub writer_slot: usize,
    pub original_typed_writer_opcode: String,
    pub writer_access_width_bytes: u16,
    pub writer_base_register: u8,
    pub writer_data_register: u8,
    pub writer_offset: i64,
    pub entry_width_bytes: u16,
    pub poll_budget: u32,
    pub ready_label: String,
    pub table_label: String,
    pub table_entry_label: String,
    pub initial_trampoline_label: String,
    pub replacement_trampoline_label: String,
    pub continuation_label: String,
    pub executor_helper_registers: [u8; 4],
    pub writer_helper_registers: [u8; 4],
}

/// One pair of original typed shadow-stack targets executing concurrently
/// against two distinct hart-private state objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartShadowStackProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartShadowStackScenario,
    pub hart_a_id: u32,
    pub hart_a_slot: usize,
    pub hart_a_original_typed_opcode: String,
    pub hart_b_id: u32,
    pub hart_b_slot: usize,
    pub hart_b_original_typed_opcode: String,
    pub xlen_word_bytes: u8,
    pub shadow_stack_page_bytes: u16,
    pub translation_mode: String,
    pub virtual_alias_offset_bytes: u64,
    pub hart_a_access_width_bytes: u16,
    pub hart_b_access_width_bytes: u16,
    pub poll_budget: u32,
    pub hart_a_stack_slot_label: String,
    pub hart_a_stack_top_label: String,
    pub hart_b_stack_slot_label: String,
    pub hart_b_stack_top_label: String,
    pub hart_a_root_page_table_label: String,
    pub hart_a_intermediate_page_table_label: Option<String>,
    pub hart_a_leaf_page_table_label: String,
    pub hart_b_root_page_table_label: String,
    pub hart_b_intermediate_page_table_label: Option<String>,
    pub hart_b_leaf_page_table_label: String,
    pub hart_a_companion_opcode: Option<String>,
    pub hart_b_companion_opcode: Option<String>,
    pub hart_a_rendezvous_helper_registers: [u8; 4],
    pub hart_b_rendezvous_helper_registers: [u8; 4],
    pub hart_a_state_helper_registers: Vec<u8>,
    pub hart_b_state_helper_registers: Vec<u8>,
    pub active_supervisor_mode: bool,
    pub target_exceptions_resume_to_m_mode: bool,
}

/// Stateful publisher/observer protocol centered on an original typed fence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartFenceProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartFenceScenario,
    pub publisher_hart_id: u32,
    pub fence_slot: usize,
    pub original_typed_fence_opcode: String,
    pub observer_hart_id: u32,
    pub observer_slot: usize,
    pub original_typed_observer_opcode: String,
    pub data_address: u64,
    pub flag_address: u64,
    pub poll_budget: u32,
    pub publisher_helper_registers: [u8; 4],
    pub observer_helper_registers: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TranslationFenceIdentifierKind {
    None,
    Asid,
    Vmid,
}

/// One local translation invalidation target paired with a peer's original
/// typed XLEN-wide store to a page-aligned, PTE-shaped metadata object.  The
/// context field makes it explicit that the first execution family does not
/// install this object into SATP/VSATP/HGATP and therefore is not a remote TLB
/// shootdown oracle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartTranslationFenceProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartTranslationFenceScenario,
    pub target_kind: CrossHartTranslationFenceTarget,
    pub operand_scope: Option<CrossHartTranslationFenceScope>,
    pub execution_context: CrossHartTranslationExecutionContext,
    pub invalidator_hart_id: u32,
    pub invalidator_slot: usize,
    pub original_typed_invalidation_opcode: String,
    pub writer_hart_id: u32,
    pub writer_slot: usize,
    pub original_typed_writer_opcode: String,
    pub pte_metadata_label: String,
    pub pte_metadata_address_alignment: u32,
    pub pte_width_bytes: u8,
    pub pte_value: u64,
    pub request_label: String,
    pub acknowledge_label: String,
    pub poll_budget: u32,
    pub address_register: Option<u8>,
    pub identifier_register: Option<u8>,
    pub identifier_kind: TranslationFenceIdentifierKind,
    pub identifier_value: Option<u64>,
    pub svinval_sequence_bracketed: bool,
    pub peer_write_must_precede_target: bool,
    pub local_invalidation_only: bool,
    pub active_translation_mapping: bool,
    pub invalidator_helper_registers: [u8; 8],
    pub writer_helper_registers: [u8; 8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveSatpLoadExpectation {
    RetireWithMappedValue,
    LoadPageFaultAndResume,
    LoadGuestPageFaultAndResume,
    RetireWithMappedValueOrLoadPageFaultAndResume,
    RetireWithMappedValueOrLoadGuestPageFaultAndResume,
}

impl Default for ActiveSatpLoadExpectation {
    fn default() -> Self {
        Self::RetireWithMappedValue
    }
}

const fn default_active_leaf_pte_flag_bits() -> u16 {
    0xc7
}

/// One active Sv32/Sv39 valid-to-valid remap.  The observing hart performs an
/// S-mode load through the old mapping, requests an original typed peer PTE
/// store, executes its original local invalidation target, then performs a
/// second S-mode load.  Polling remains finite, so the observation fields are
/// replay evidence rather than an assumption that the peer met a deadline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartActiveSatpProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartActiveSatpScenario,
    #[serde(default)]
    pub pte_globality: CrossHartActivePteGlobality,
    pub target_kind: CrossHartActiveSatpTarget,
    #[serde(default)]
    pub translation_stage: CrossHartActiveTranslationStage,
    pub operand_scope: Option<CrossHartTranslationFenceScope>,
    pub xlen: XLen,
    pub invalidator_hart_id: u32,
    pub invalidator_slot: usize,
    pub original_typed_invalidation_opcode: String,
    pub writer_hart_id: u32,
    pub writer_slot: usize,
    pub original_typed_writer_opcode: String,
    pub translation_mode: String,
    #[serde(default)]
    pub two_stage_translation: bool,
    #[serde(default)]
    pub vs_stage_translation_mode: Option<String>,
    #[serde(default)]
    pub g_stage_translation_mode: Option<String>,
    pub asid: u16,
    #[serde(default)]
    pub vmid: u16,
    #[serde(default)]
    pub asid_width_bits: u8,
    #[serde(default)]
    pub vmid_width_bits: u8,
    #[serde(default)]
    pub target_identifier_value: Option<u16>,
    #[serde(default)]
    pub target_identifier_zero_value_uses_nonzero_register: bool,
    pub virtual_alias_offset_bytes: u64,
    pub old_page_label: String,
    pub new_page_label: String,
    pub root_page_table_label: String,
    #[serde(default)]
    pub root_page_table_bytes: u32,
    #[serde(default)]
    pub identifier_reuse_root_reassociation: bool,
    #[serde(default)]
    pub replacement_root_page_table_label: Option<String>,
    #[serde(default)]
    pub replacement_root_page_table_bytes: u32,
    #[serde(default)]
    pub replacement_intermediate_page_table_label: Option<String>,
    #[serde(default)]
    pub replacement_leaf_page_table_label: Option<String>,
    #[serde(default)]
    pub recycled_identifier_value: Option<u16>,
    #[serde(default)]
    pub root_reassociation_precedes_original_target: bool,
    #[serde(default)]
    pub same_virtual_alias_across_roots: bool,
    #[serde(default)]
    pub distinct_root_page_tables: bool,
    #[serde(default)]
    pub vs_root_page_table_label: Option<String>,
    #[serde(default)]
    pub vs_root_page_table_bytes: u32,
    #[serde(default)]
    pub g_root_page_table_label: Option<String>,
    #[serde(default)]
    pub g_root_page_table_bytes: u32,
    pub intermediate_page_table_label: Option<String>,
    pub leaf_page_table_label: String,
    pub leaf_pte_entry_offset_bytes: Option<u32>,
    pub leaf_pte_index_derived_from_virtual_alias_at_runtime: bool,
    pub old_page_value: u64,
    pub new_page_value: u64,
    pub old_leaf_pte_value: Option<u64>,
    pub new_leaf_pte_value: Option<u64>,
    pub leaf_pte_flag_bits: u16,
    #[serde(default = "default_active_leaf_pte_flag_bits")]
    pub initial_leaf_pte_flag_bits: u16,
    #[serde(default = "default_active_leaf_pte_flag_bits")]
    pub replacement_leaf_pte_flag_bits: u16,
    #[serde(default)]
    pub permission_transition: bool,
    #[serde(default)]
    pub initial_leaf_physical_page_label: Option<String>,
    #[serde(default)]
    pub replacement_leaf_physical_page_label: Option<String>,
    #[serde(default)]
    pub physical_leaf_target_changed: bool,
    #[serde(default)]
    pub initial_leaf_pte_global: bool,
    #[serde(default)]
    pub replacement_leaf_pte_global: bool,
    #[serde(default)]
    pub identifier_scoped_invalidation_excludes_global_mappings: bool,
    #[serde(default)]
    pub second_load_allows_stale_global_translation: bool,
    #[serde(default)]
    pub first_load_expectation: ActiveSatpLoadExpectation,
    #[serde(default)]
    pub second_load_expectation: ActiveSatpLoadExpectation,
    pub request_label: String,
    pub acknowledge_label: String,
    pub invalidator_ack_poll_budget: u32,
    pub writer_request_poll_budget: u32,
    pub address_register: Option<u8>,
    pub identifier_register: Option<u8>,
    #[serde(default)]
    pub guest_physical_address_operand_shift: u8,
    pub old_result_register: u8,
    pub new_result_register: u8,
    #[serde(default)]
    pub observation_results_are_record_only: bool,
    pub svinval_sequence_bracketed: bool,
    pub first_load_precedes_peer_request: bool,
    pub peer_store_requested_before_target: bool,
    pub active_translation_mapping: bool,
    #[serde(default)]
    pub virtualized_execution: bool,
    #[serde(default)]
    pub hgatp_bare_during_observation: bool,
    #[serde(default)]
    pub vsatp_bare_during_observation: bool,
    #[serde(default)]
    pub remote_ipi_mmio_address: Option<u64>,
    #[serde(default)]
    pub remote_ipi_value: Option<u32>,
    #[serde(default)]
    pub remote_ipi_handler_label: Option<String>,
    #[serde(default)]
    pub remote_ipi_target_acknowledge_label: Option<String>,
    #[serde(default)]
    pub remote_ipi_poll_budget: Option<u32>,
    #[serde(default)]
    pub remote_ipi_writer_completion_wait_label: Option<String>,
    #[serde(default)]
    pub remote_ipi_completion_poll_budget: Option<u32>,
    #[serde(default)]
    pub remote_ipi_bounded_direct_fallback: bool,
    pub local_invalidation_only: bool,
    pub remote_shootdown: bool,
    pub active_supervisor_load_count: u8,
    pub machine_csr_state_restored: bool,
    pub generator_waits_are_bounded: bool,
    pub invalidator_helper_registers: [u8; 8],
    pub writer_helper_registers: [u8; 8],
    pub invalidator_state_helper_registers: Vec<u8>,
}

/// Bounded cross-hart reservation-wait protocol using an original WRS.STO and
/// an original typed plain-store writer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartZawrsProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartZawrsScenario,
    pub victim_hart_id: u32,
    pub wait_slot: usize,
    pub original_typed_wait_opcode: String,
    pub writer_hart_id: u32,
    pub writer_slot: usize,
    pub original_typed_writer_opcode: String,
    pub reservation_address: u64,
    pub delay_budget: u32,
    pub victim_address_register: u8,
    pub writer_delay_register: u8,
    #[serde(default)]
    pub reservation_state_before_wait: CrossHartZawrsReservationState,
    #[serde(default)]
    pub ready_address: Option<u64>,
    #[serde(default)]
    pub acknowledge_address: Option<u64>,
    #[serde(default)]
    pub handshake_poll_budget: u32,
    #[serde(default)]
    pub writer_access_width_bytes: u16,
    #[serde(default)]
    pub victim_helper_registers: [u8; 4],
    #[serde(default)]
    pub writer_helper_registers: [u8; 4],
    #[serde(default)]
    pub continuation_policy: CrossHartZawrsContinuationPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossHartZawrsReservationState {
    #[default]
    NotEstablished,
    EstablishedBeforeWait,
    InvalidatedBeforeWait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossHartZawrsContinuationPolicy {
    #[default]
    ShortTimeoutOrSpuriousReturn,
    ShortTimeoutSpuriousOrExternalStore,
}

/// Same-cache-block CBO/observer pair with a bounded launch rendezvous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartCmoProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartCmoScenario,
    pub operator_hart_id: u32,
    pub cmo_slot: usize,
    pub original_typed_cmo_opcode: String,
    pub observer_hart_id: u32,
    pub observer_slot: usize,
    pub original_typed_observer_opcode: String,
    pub cache_block_address: u64,
    pub observer_effective_address: u64,
    pub poll_budget: u32,
    pub operator_helper_registers: [u8; 4],
    pub observer_helper_registers: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VectorMemoryOperation {
    Load,
    Store,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VectorMemoryAddressingClass {
    Linear,
    Strided,
    Indexed,
}

/// One active vector-memory footprint coupled to an original typed byte
/// access on another hart.  The vector base is retained and the byte target is
/// relocated to it, so the complete vector footprint remains inside the
/// generator's original safe mapped range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartVectorMemoryProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartVectorMemoryScenario,
    pub vector_operation: VectorMemoryOperation,
    pub addressing_class: VectorMemoryAddressingClass,
    pub vector_hart_id: u32,
    pub vector_slot: usize,
    pub original_typed_vector_opcode: String,
    pub peer_hart_id: u32,
    pub peer_slot: usize,
    pub original_typed_peer_opcode: String,
    pub active_element_anchor_address: u64,
    pub original_vl: u32,
    pub active_vl: u32,
    pub active_vtype: VectorTypeImmediate,
    pub vstart_forced_zero: bool,
    pub index_forced_zero: bool,
    pub poll_budget: u32,
    pub vector_helper_registers: [u8; 4],
    pub peer_helper_registers: [u8; 4],
}

/// Exact implicit Zcmp stack-frame footprint coupled to a byte access on
/// another hart. Pop-return forms are deliberately absent because racing on
/// their saved link address would make control-flow termination depend on the
/// interleaving.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartStackFrameProtocolRecord {
    pub pair_index: usize,
    pub scenario: CrossHartStackFrameScenario,
    pub stack_operation: StackFrameSequenceOperation,
    pub stack_hart_id: u32,
    pub stack_slot: usize,
    pub original_typed_stack_opcode: String,
    pub peer_hart_id: u32,
    pub peer_slot: usize,
    pub original_typed_peer_opcode: String,
    pub initial_stack_pointer: u64,
    pub stack_adjustment: u32,
    pub register_count: u8,
    pub register_word_bytes: u8,
    pub active_byte_anchor_address: u64,
    pub poll_budget: u32,
    pub stack_helper_registers: [u8; 4],
    pub peer_helper_registers: [u8; 4],
}

/// Machine-readable plan produced together with the instruction streams.
///
/// A consumer uses `shared_base_address_sequence_indices` only to relocate
/// those `BaseAddress` setup pseudos onto a shared object.  It must not infer
/// sharing by looking for equal register numbers across harts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MultihartSequencePlan {
    pub hart_count: u32,
    /// Seeded launch/delay/epoch schedule realized by the generator.  Older
    /// serialized plans omit this field and deserialize to the single-epoch
    /// no-delay schedule.
    #[serde(default)]
    pub schedule: MultihartSchedulePlan,
    #[serde(default)]
    pub interaction_graph: Option<MultihartInteractionGraph>,
    /// Concrete undirected graph edges realized for the selected strategy.
    /// Persisting the edge list makes replay independent of the graph
    /// implementation and prevents a consumer from reconstructing a
    /// different topology from the enum alone.
    #[serde(default)]
    pub interaction_graph_edges: Vec<(u32, u32)>,
    pub original_slot_counts: Vec<usize>,
    pub final_slot_counts: Vec<usize>,
    pub target_interaction_count: usize,
    #[serde(default)]
    pub target_hotspot_group_count: usize,
    pub realized_shared_memory_count: usize,
    #[serde(default)]
    pub realized_partial_overlap_count: usize,
    pub realized_false_sharing_count: usize,
    pub realized_disjoint_control_count: usize,
    pub realized_correlated_register_count: usize,
    #[serde(default)]
    pub realized_memory_scenario_counts: BTreeMap<MultihartMemoryInteractionScenario, usize>,
    #[serde(default)]
    pub realized_hotspot_scenario_counts: BTreeMap<MultihartHotspotScenario, usize>,
    #[serde(default)]
    pub realized_hotspot_topology_counts: BTreeMap<MultihartHotspotTopology, usize>,
    pub coupled_slots: Vec<MultihartCoupledSlot>,
    #[serde(default)]
    pub hotspot_groups: Vec<MultihartHotspotGroupRecord>,
    /// Bounded launch synchronization added to a configured subset of
    /// `coupled_slots`.  Old persisted plans deserialize this as an empty list.
    #[serde(default)]
    pub coupled_target_rendezvous: Vec<CoupledTargetRendezvousRecord>,
    #[serde(default)]
    pub hotspot_rendezvous: Vec<MultihartHotspotRendezvousRecord>,
    #[serde(default)]
    pub cross_hart_non_temporal_hint_protocols: Vec<CrossHartNonTemporalHintProtocolRecord>,
    #[serde(default)]
    pub cross_hart_instruction_fetch_protocols: Vec<CrossHartInstructionFetchProtocolRecord>,
    #[serde(default)]
    pub cross_hart_table_jump_protocols: Vec<CrossHartTableJumpProtocolRecord>,
    #[serde(default)]
    pub cross_hart_shadow_stack_protocols: Vec<CrossHartShadowStackProtocolRecord>,
    #[serde(default)]
    pub cross_hart_fence_protocols: Vec<CrossHartFenceProtocolRecord>,
    #[serde(default)]
    pub cross_hart_translation_fence_protocols: Vec<CrossHartTranslationFenceProtocolRecord>,
    #[serde(default)]
    pub cross_hart_active_satp_protocols: Vec<CrossHartActiveSatpProtocolRecord>,
    #[serde(default)]
    pub cross_hart_zawrs_protocols: Vec<CrossHartZawrsProtocolRecord>,
    #[serde(default)]
    pub cross_hart_cmo_protocols: Vec<CrossHartCmoProtocolRecord>,
    #[serde(default)]
    pub cross_hart_vector_memory_protocols: Vec<CrossHartVectorMemoryProtocolRecord>,
    #[serde(default)]
    pub cross_hart_stack_frame_protocols: Vec<CrossHartStackFrameProtocolRecord>,
    pub cross_hart_lr_sc_protocols: Vec<CrossHartLrScProtocolRecord>,
    /// Per-hart cross-sequence scalar/vector dependency plans applied after
    /// cross-hart coupling.  Their slots are also present in
    /// `protected_sequence_indices`.
    pub register_dependency_plans: Vec<HartRegisterDependencyPlan>,
    pub shared_base_address_sequence_indices: Vec<BTreeSet<usize>>,
    /// Slots that downstream register-dependency rewriting must leave intact.
    pub protected_sequence_indices: Vec<BTreeSet<usize>>,
    /// True only when every generator-owned polling/retry loop has an explicit
    /// local countdown and a finite fallthrough path.
    pub generator_loops_are_bounded: bool,
    /// Explicit PMA/object contract used by the plan.  Legacy plans deserialize
    /// to the conservative main-memory contract and carry no guessed physical
    /// addresses in `memory_objects`.
    #[serde(default)]
    pub memory_layout_contract: MultihartMemoryLayoutContract,
    /// Typed shared/private object metadata.  An absent physical address means
    /// that the harness did not provide a VA-to-PA contract; it is never
    /// interpreted as an identity mapping.
    #[serde(default)]
    pub memory_objects: Vec<MultihartMemoryObject>,
    /// Common finite lifecycle used by a harness for boot, target, completion,
    /// marker and park phases.
    #[serde(default)]
    pub lifecycle: Option<MultihartLifecyclePlan>,
}

impl MultihartSequencePlan {
    pub fn shared_sequence_indices(&self, hart_id: usize) -> &BTreeSet<usize> {
        self.shared_base_address_sequence_indices
            .get(hart_id)
            .unwrap_or_else(|| {
                static EMPTY: std::sync::LazyLock<BTreeSet<usize>> =
                    std::sync::LazyLock::new(BTreeSet::new);
                &EMPTY
            })
    }

    pub fn protected_sequence_indices(&self, hart_id: usize) -> &BTreeSet<usize> {
        self.protected_sequence_indices
            .get(hart_id)
            .unwrap_or_else(|| {
                static EMPTY: std::sync::LazyLock<BTreeSet<usize>> =
                    std::sync::LazyLock::new(BTreeSet::new);
                &EMPTY
            })
    }

    /// Validate the non-ISA execution contracts embedded in this plan before
    /// a provider renders assembly.  This deliberately returns a plain
    /// string: callers already have their own generation error type, while the
    /// message remains stable in replay artifacts.
    pub fn validate_execution_contracts(&self) -> Result<(), String> {
        self.memory_layout_contract
            .validate()
            .map_err(|error| error.to_string())?;
        for object in &self.memory_objects {
            self.memory_layout_contract
                .validate_object(object)
                .map_err(|error| error.to_string())?;
        }
        if let Some(lifecycle) = &self.lifecycle {
            lifecycle.validate().map_err(|error| error.to_string())?;
            if lifecycle.hart_count != self.hart_count {
                return Err(format!(
                    "lifecycle hart_count {} does not match plan hart_count {}",
                    lifecycle.hart_count, self.hart_count
                ));
            }
        }
        if self.hart_count == 0 {
            return Err("multihart plan hart_count must be nonzero".to_string());
        }
        if self.schedule.completion_owner_hart >= self.hart_count {
            return Err(format!(
                "schedule completion owner hart {} is outside plan hart_count {}",
                self.schedule.completion_owner_hart, self.hart_count
            ));
        }
        if let Some(lifecycle) = &self.lifecycle
            && lifecycle.completion_owner_hart != self.schedule.completion_owner_hart
        {
            // Schedules serialized before the owner field was introduced
            // deserialize to the all-default, empty schedule.  Keep those
            // legacy plans readable; every realized non-empty schedule must
            // carry the same owner into its lifecycle.
            let legacy_schedule = self.schedule.points.is_empty()
                && self.schedule.realized_hart_order.is_empty()
                && self.schedule.max_total_delay_instructions_per_hart == 0;
            if !legacy_schedule {
                return Err(format!(
                    "lifecycle completion owner hart {} does not match schedule owner {}",
                    lifecycle.completion_owner_hart, self.schedule.completion_owner_hart
                ));
            }
        }
        let mut graph_edges = BTreeSet::new();
        for &(left, right) in &self.interaction_graph_edges {
            if left >= self.hart_count || right >= self.hart_count || left == right {
                return Err(format!(
                    "interaction graph edge ({left}, {right}) is outside hart_count {} or is a self-edge",
                    self.hart_count
                ));
            }
            let canonical = if left < right {
                (left, right)
            } else {
                (right, left)
            };
            if !graph_edges.insert(canonical) {
                return Err(format!(
                    "interaction graph contains duplicate edge ({}, {})",
                    canonical.0, canonical.1
                ));
            }
        }
        let disjoint_pair_graph = matches!(
            self.interaction_graph,
            Some(MultihartInteractionGraph::DisjointPairs)
        );
        if disjoint_pair_graph {
            if self.hart_count % 2 != 0 {
                return Err(format!(
                    "DisjointPairs requires an even hart_count, got {}",
                    self.hart_count
                ));
            }
            let mut degree = vec![0usize; self.hart_count as usize];
            for &(left, right) in &self.interaction_graph_edges {
                degree[left as usize] += 1;
                degree[right as usize] += 1;
            }
            if degree.iter().any(|count| *count != 1) {
                return Err(
                    "DisjointPairs must cover every hart exactly once; the graph is not a pair partition"
                        .to_string(),
                );
            }
        }
        if self.hart_count > 1
            && self.interaction_graph.is_some()
            && !self.interaction_graph_edges.is_empty()
            && !disjoint_pair_graph
        {
            let mut reached = BTreeSet::from([0_u32]);
            loop {
                let before = reached.len();
                for &(left, right) in &self.interaction_graph_edges {
                    if reached.contains(&left) {
                        reached.insert(right);
                    }
                    if reached.contains(&right) {
                        reached.insert(left);
                    }
                }
                if reached.len() == before {
                    break;
                }
            }
            if reached.len() != self.hart_count as usize {
                return Err(format!(
                    "interaction graph reaches {} of {} harts",
                    reached.len(),
                    self.hart_count
                ));
            }
        }
        for (name, counts) in [
            ("original_slot_counts", &self.original_slot_counts),
            ("final_slot_counts", &self.final_slot_counts),
        ] {
            if !counts.is_empty() && counts.len() != self.hart_count as usize {
                return Err(format!(
                    "{name} has {} entries but plan hart_count is {}",
                    counts.len(),
                    self.hart_count
                ));
            }
        }
        for (name, entries) in [
            (
                "shared_base_address_sequence_indices",
                self.shared_base_address_sequence_indices.len(),
            ),
            (
                "protected_sequence_indices",
                self.protected_sequence_indices.len(),
            ),
            (
                "register_dependency_plans",
                self.register_dependency_plans.len(),
            ),
        ] {
            if entries != 0 && entries != self.hart_count as usize {
                return Err(format!(
                    "{name} has {entries} entries but plan hart_count is {}",
                    self.hart_count
                ));
            }
        }
        for (index, dependency_plan) in self.register_dependency_plans.iter().enumerate() {
            if dependency_plan.hart_id != index as u32 {
                return Err(format!(
                    "register dependency plan at index {index} names hart {}, expected {index}",
                    dependency_plan.hart_id
                ));
            }
        }
        let slot_is_in_range = |hart_id: u32, slot: usize| {
            self.final_slot_counts
                .get(hart_id as usize)
                .is_none_or(|count| slot < *count)
        };
        let mut protected_slots = BTreeSet::<(u32, usize)>::new();
        for coupled in &self.coupled_slots {
            if coupled.hart_a_id >= self.hart_count || coupled.hart_b_id >= self.hart_count {
                return Err(format!(
                    "coupled slot names hart {} or {} outside plan hart_count {}",
                    coupled.hart_a_id, coupled.hart_b_id, self.hart_count
                ));
            }
            if coupled.hart_a_id == coupled.hart_b_id {
                return Err(format!(
                    "coupled slot cannot relate hart {} to itself",
                    coupled.hart_a_id
                ));
            }
            for (hart_id, slot) in [
                (coupled.hart_a_id, coupled.hart_a_slot),
                (coupled.hart_b_id, coupled.hart_b_slot),
            ] {
                if !slot_is_in_range(hart_id, slot) {
                    return Err(format!(
                        "coupled slot ({hart_id}, {slot}) exceeds final slot counts"
                    ));
                }
                if !protected_slots.insert((hart_id, slot)) {
                    return Err(format!(
                        "target slot ({hart_id}, {slot}) participates in multiple coupled records"
                    ));
                }
            }
        }
        let mut group_indices = BTreeSet::new();
        for group in &self.hotspot_groups {
            if !group_indices.insert(group.group_index) {
                return Err(format!(
                    "duplicate hotspot group index {}",
                    group.group_index
                ));
            }
            if group.members.len() < 3 {
                return Err(format!(
                    "hotspot group {} has {} members; at least three are required",
                    group.group_index,
                    group.members.len()
                ));
            }
            let mut member_harts = BTreeSet::new();
            let mut member_addresses = BTreeSet::new();
            let mut footprints = Vec::new();
            for member in &group.members {
                if member.hart_id >= self.hart_count {
                    return Err(format!(
                        "hotspot group {} names hart {} outside plan hart_count {}",
                        group.group_index, member.hart_id, self.hart_count
                    ));
                }
                if !member_harts.insert(member.hart_id) {
                    return Err(format!(
                        "hotspot group {} assigns multiple members to hart {}",
                        group.group_index, member.hart_id
                    ));
                }
                if !slot_is_in_range(member.hart_id, member.slot) {
                    return Err(format!(
                        "hotspot group {} member ({}, {}) exceeds final slot counts",
                        group.group_index, member.hart_id, member.slot
                    ));
                }
                if !protected_slots.insert((member.hart_id, member.slot)) {
                    return Err(format!(
                        "target slot ({}, {}) participates in multiple coupled/hotspot records",
                        member.hart_id, member.slot
                    ));
                }
                if member.original_typed_opcode.is_empty() {
                    return Err(format!(
                        "hotspot group {} has an empty original typed opcode",
                        group.group_index
                    ));
                }
                if member.access_width_bytes != 0 {
                    if !matches!(group.topology, MultihartHotspotTopology::SameAddress)
                        && !member_addresses.insert(member.effective_address)
                    {
                        return Err(format!(
                            "hotspot group {} reuses effective address {}",
                            group.group_index, member.effective_address
                        ));
                    }
                    let end = member
                        .effective_address
                        .checked_add(u64::from(member.access_width_bytes).saturating_sub(1))
                        .ok_or_else(|| {
                            format!(
                                "hotspot group {} member footprint overflows",
                                group.group_index
                            )
                        })?;
                    footprints.push((member.effective_address, end));
                }
            }
            let publisher_count = group
                .members
                .iter()
                .filter(|member| {
                    matches!(
                        member.memory_class,
                        MultihartMemoryAccessClass::PlainStore
                            | MultihartMemoryAccessClass::ReleaseStore
                    )
                })
                .count();
            let reader_count = group
                .members
                .iter()
                .filter(|member| {
                    matches!(
                        member.memory_class,
                        MultihartMemoryAccessClass::PlainLoad
                            | MultihartMemoryAccessClass::AcquireLoad
                    )
                })
                .count();
            let atomic_rmw_count = group
                .members
                .iter()
                .filter(|member| {
                    matches!(
                        member.memory_class,
                        MultihartMemoryAccessClass::AtomicRmw
                            | MultihartMemoryAccessClass::CompareAndSwap
                    )
                })
                .count();
            let ordinary_amo_count = group
                .members
                .iter()
                .filter(|member| member.memory_class == MultihartMemoryAccessClass::AtomicRmw)
                .count();
            let cas_count = group
                .members
                .iter()
                .filter(|member| member.memory_class == MultihartMemoryAccessClass::CompareAndSwap)
                .count();
            let distinct_opcodes = group
                .members
                .iter()
                .map(|member| member.original_typed_opcode.as_str())
                .collect::<BTreeSet<_>>()
                .len();
            let scenario_valid = match group.scenario {
                MultihartHotspotScenario::AmoOperationMix => {
                    ordinary_amo_count == group.members.len() && distinct_opcodes >= 2
                }
                MultihartHotspotScenario::CasOutcomePressure => {
                    cas_count == group.members.len() && distinct_opcodes >= 2
                }
                MultihartHotspotScenario::OnePublisherManyReaders => {
                    publisher_count == 1 && reader_count + publisher_count == group.members.len()
                }
                MultihartHotspotScenario::ManyPlainReaders => {
                    reader_count == group.members.len()
                        && group.members.iter().all(|member| {
                            matches!(
                                member.memory_class,
                                MultihartMemoryAccessClass::PlainLoad
                                    | MultihartMemoryAccessClass::AcquireLoad
                            )
                        })
                }
                MultihartHotspotScenario::MixedWidthPlainReaders => {
                    reader_count == group.members.len()
                        && group.members.iter().all(|member| {
                            matches!(
                                member.memory_class,
                                MultihartMemoryAccessClass::PlainLoad
                                    | MultihartMemoryAccessClass::AcquireLoad
                            )
                        })
                        && group
                            .members
                            .iter()
                            .map(|member| member.access_width_bytes)
                            .collect::<BTreeSet<_>>()
                            .len()
                            >= 2
                }
                MultihartHotspotScenario::ReleaseSequence => {
                    publisher_count == 1
                        && atomic_rmw_count == 1
                        && reader_count + publisher_count + atomic_rmw_count == group.members.len()
                }
                MultihartHotspotScenario::ReleaseSequenceRelay => {
                    publisher_count == 1
                        && atomic_rmw_count >= 2
                        && reader_count == 1
                        && reader_count + publisher_count + atomic_rmw_count == group.members.len()
                }
                _ => true,
            };
            if !scenario_valid {
                return Err(format!(
                    "hotspot group {} members do not satisfy {:?} role contract",
                    group.group_index, group.scenario
                ));
            }
            // Width zero is the compatibility marker for old persisted plans;
            // do not reinterpret its legacy address as a real footprint.
            if footprints.len() == group.members.len() {
                let cache_block = self.memory_layout_contract.cache_block_size_bytes;
                match group.topology {
                    MultihartHotspotTopology::SameAddress => {
                        if group
                            .members
                            .iter()
                            .any(|member| member.effective_address != group.effective_address)
                        {
                            return Err(format!(
                                "hotspot group {} violates SameAddress",
                                group.group_index
                            ));
                        }
                    }
                    MultihartHotspotTopology::PartialOverlap => {
                        let anchor = group
                            .members
                            .iter()
                            .find(|member| member.effective_address == group.effective_address)
                            .and_then(|member| {
                                let end = member.effective_address.checked_add(
                                    u64::from(member.access_width_bytes).saturating_sub(1),
                                )?;
                                Some((member.effective_address, end))
                            })
                            .ok_or_else(|| {
                                format!(
                                    "hotspot group {} PartialOverlap has no anchor footprint",
                                    group.group_index
                                )
                            })?;
                        if group
                            .members
                            .iter()
                            .any(|member| member.effective_address == group.effective_address)
                            && group
                                .members
                                .iter()
                                .all(|member| member.effective_address == group.effective_address)
                        {
                            return Err(format!(
                                "hotspot group {} PartialOverlap has no distinct start",
                                group.group_index
                            ));
                        }
                        if footprints.iter().any(|(start, end)| {
                            *start != anchor.0 && !(*start <= anchor.1 && anchor.0 <= *end)
                        }) {
                            return Err(format!(
                                "hotspot group {} has a non-overlapping PartialOverlap member",
                                group.group_index
                            ));
                        }
                    }
                    MultihartHotspotTopology::SameCacheLine
                    | MultihartHotspotTopology::DifferentCacheLine => {
                        let Some(block_size) = cache_block.map(u64::from) else {
                            return Err(format!(
                                "hotspot group {} requires an explicit cache block size",
                                group.group_index
                            ));
                        };
                        let blocks = group
                            .members
                            .iter()
                            .map(|member| member.effective_address & !(block_size - 1))
                            .collect::<Vec<_>>();
                        if matches!(group.topology, MultihartHotspotTopology::SameCacheLine)
                            && blocks.iter().any(|block| *block != blocks[0])
                        {
                            return Err(format!(
                                "hotspot group {} members are not in one cache block",
                                group.group_index
                            ));
                        }
                        if matches!(group.topology, MultihartHotspotTopology::DifferentCacheLine)
                            && BTreeSet::<u64>::from_iter(blocks).len() != group.members.len()
                        {
                            return Err(format!(
                                "hotspot group {} members do not occupy distinct cache blocks",
                                group.group_index
                            ));
                        }
                        if matches!(group.topology, MultihartHotspotTopology::SameCacheLine)
                            && footprints.iter().enumerate().any(|(index, left)| {
                                footprints
                                    .iter()
                                    .skip(index + 1)
                                    .any(|right| left.0 <= right.1 && right.0 <= left.1)
                            })
                        {
                            return Err(format!(
                                "hotspot group {} SameCacheLine footprints overlap",
                                group.group_index
                            ));
                        }
                    }
                }
            }
        }
        for rendezvous in &self.hotspot_rendezvous {
            if rendezvous.poll_budget == 0 || rendezvous.target_epoch_count == 0 {
                return Err(format!(
                    "hotspot rendezvous {} has a zero poll or epoch budget",
                    rendezvous.group_index
                ));
            }
            let Some(group) = self
                .hotspot_groups
                .iter()
                .find(|group| group.group_index == rendezvous.group_index)
            else {
                return Err(format!(
                    "hotspot rendezvous references missing group {}",
                    rendezvous.group_index
                ));
            };
            let group_member_slots = group
                .members
                .iter()
                .map(|member| (member.hart_id, member.slot))
                .collect::<BTreeSet<_>>();
            let rendezvous_member_slots = rendezvous
                .members
                .iter()
                .map(|member| (member.hart_id, member.slot))
                .collect::<BTreeSet<_>>();
            if rendezvous.members.len() != group.members.len()
                || rendezvous_member_slots != group_member_slots
            {
                return Err(format!(
                    "hotspot rendezvous {} does not cover exactly its group members",
                    rendezvous.group_index
                ));
            }
        }
        if self.schedule.epoch_count == 0 {
            return Err("schedule epoch_count must be nonzero".to_string());
        }
        if !self.schedule.realized_hart_order.is_empty() {
            if self.schedule.realized_hart_order.len() != self.hart_count as usize
                || self
                    .schedule
                    .realized_hart_order
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    != (0..self.hart_count).collect::<BTreeSet<_>>()
            {
                return Err(format!(
                    "realized_hart_order must be a permutation of 0..{}",
                    self.hart_count
                ));
            }
        }
        if self.schedule.max_total_delay_instructions_per_hart == 0
            && !self.schedule.points.is_empty()
        {
            return Err(
                "schedule points are present but max_total_delay_instructions_per_hart is zero"
                    .to_string(),
            );
        }
        let mut per_hart_delay = BTreeMap::<u32, u64>::new();
        let mut schedule_points = BTreeSet::<(u32, u32, MultihartSchedulePhase)>::new();
        for point in &self.schedule.points {
            if point.hart_id >= self.hart_count {
                return Err(format!(
                    "schedule point hart {} exceeds plan hart_count {}",
                    point.hart_id, self.hart_count
                ));
            }
            if point.epoch >= self.schedule.epoch_count {
                return Err(format!(
                    "schedule point epoch {} exceeds schedule epoch_count {}",
                    point.epoch, self.schedule.epoch_count
                ));
            }
            if point.strategy != self.schedule.backoff_strategy {
                return Err(format!(
                    "schedule point hart {} epoch {} uses {:?}, but plan uses {:?}",
                    point.hart_id, point.epoch, point.strategy, self.schedule.backoff_strategy
                ));
            }
            if !schedule_points.insert((point.hart_id, point.epoch, point.phase)) {
                return Err(format!(
                    "duplicate schedule point for hart {} epoch {} phase {:?}",
                    point.hart_id, point.epoch, point.phase
                ));
            }
            let total = per_hart_delay.entry(point.hart_id).or_default();
            *total = total
                .checked_add(u64::from(point.delay_count))
                .ok_or_else(|| format!("schedule hart {} delay total overflowed", point.hart_id))?;
            if *total > u64::from(self.schedule.max_total_delay_instructions_per_hart) {
                return Err(format!(
                    "schedule hart {} delay {} exceeds configured maximum {}",
                    point.hart_id, total, self.schedule.max_total_delay_instructions_per_hart
                ));
            }
        }
        if !self.generator_loops_are_bounded {
            return Err("generator_loops_are_bounded must be true".to_string());
        }
        Ok(())
    }
}

/// Complete provider-neutral multi-hart workload produced by the instruction
/// crate.  Harness-specific startup, trap plumbing, ELF layout, and final
/// `tohost` ownership are intentionally not represented here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartInstructionProgram<T> {
    pub harts: Vec<Vec<InstructionSequence<T>>>,
    pub plan: MultihartSequencePlan,
}

impl<T> MultihartInstructionProgram<T> {
    pub fn hart(&self, hart_id: usize) -> Option<&[InstructionSequence<T>]> {
        self.harts.get(hart_id).map(Vec::as_slice)
    }

    pub fn into_harts(self) -> Vec<Vec<InstructionSequence<T>>> {
        self.harts
    }
}
