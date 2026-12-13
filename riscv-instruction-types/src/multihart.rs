//! Provider-neutral multi-hart plans, typed targets and protocol records.
//!
//! These types describe architectural relationships and bounded lifecycles;
//! they do not embed simulator scheduling assumptions. Unsupported provider
//! capabilities remain explicit rows in capability matrices and reports.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use std::str::FromStr;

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
    MultihartMemoryLayoutContract, MultihartMemoryObject, MultihartMemoryOwnership,
    PseudoInstruction, RegisterBank, RegisterDependencyPattern, StackFrameSequenceOperation,
    VectorTypeImmediate, XLen,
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
/// A typed ordered chain of materialized register-dependency endpoints.
///
/// Each adjacent pair in `slots` must have a matching
/// [`GeneratedRegisterDependencyEdge`]. The generic dependency rewriter emits
/// adjacent instruction pairs, while specialized exact builders may use
/// overlapping chains to record multiple relations over the same pair.
pub struct GeneratedRegisterDependencyChain {
    pub pattern: RegisterDependencyPattern,
    pub slots: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Operand-level evidence for one architectural GPR dependency relation.
///
/// Most patterns record one operand at each endpoint. `ResultFeedback`
/// records the earlier destination and both the later source and destination
/// operands on the same physical register, making its read-modify-write
/// relationship independently auditable.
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
    /// Proven endpoint bounds and separately selected request/acknowledgement
    /// budgets.  Legacy records omit this field and therefore cannot be used
    /// as evidence for dynamic provider timeouts.
    #[serde(default)]
    pub progress_budget: Option<CrossHartLrScProgressBudgetRecord>,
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
    /// Symbol-relative memory object used by the LR/SC and peer writer. Older
    /// plans did not preserve this object and therefore cannot reconstruct
    /// memory writes that fell outside the generic testcase memory window.
    #[serde(default)]
    pub memory_object: Option<CrossHartLrScMemoryObjectDescriptor>,
    /// Victim finite-loop counter whose terminal value distinguishes a peer
    /// acknowledgement from local timeout.
    #[serde(default)]
    pub victim_timeout_witness_register: Option<u8>,
    /// Writer finite-loop counter whose terminal value distinguishes a victim
    /// request from local timeout.
    #[serde(default)]
    pub writer_timeout_witness_register: Option<u8>,
    /// Victim store-conditional status register used by the success/failure
    /// oracle.
    #[serde(default)]
    pub victim_success_witness_register: Option<u8>,
    /// Writer store-conditional status register, present only for a peer SC
    /// writer scenario.
    #[serde(default)]
    pub writer_success_witness_register: Option<u8>,
    /// Register loaded from the target object after the peer acknowledgement
    /// and the final victim SC attempt.
    #[serde(default)]
    pub final_observer_register: Option<u8>,
    /// Ordering and timeout domain of the final observation.
    #[serde(default)]
    pub final_observation_order: CrossHartLrScFinalObservationOrder,
    /// Exact load mnemonic used for the final observation (`lw`, `lwu`, or
    /// `ld`), preserving its RV64 extension semantics.
    #[serde(default)]
    pub final_observer_load_mnemonic: String,
    /// Maximum peer SC retry count, or zero when the peer writer is not SC.
    #[serde(default)]
    pub writer_retry_budget: u32,
}

/// Exact finite-loop evidence for one hart-local constrained LR/SC success
/// capsule found in a generated multi-hart stream.
///
/// The runtime sequence owns the typed instructions; this plan record binds
/// their private status/counter writes and timeout marker to exact logical
/// locations so comparison consumers never need a global record-only blind
/// range or opcode guessing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalLrScRetryProtocolRecord {
    /// Stable index among local LR/SC retry capsules in hart/slot scan order.
    pub instance_index: usize,
    /// Hart containing the capsule.
    pub hart_id: u32,
    /// Final sequence slot containing the capsule.
    pub sequence_slot: usize,
    /// Symbolic backward target of the finite retry branch.
    pub retry_label: String,
    /// Private destination written by the original typed SC.
    pub status_register: u8,
    /// Independent private retry counter.
    pub counter_register: u8,
    /// Positive maximum number of SC attempts.
    pub retry_budget: u32,
    /// Exact counter-initialization instruction.
    pub counter_initialization_location: MultihartComparisonEffectLocation,
    /// Exact original typed SC instruction.
    pub status_location: MultihartComparisonEffectLocation,
    /// Exact counter-decrement instruction.
    pub counter_decrement_location: MultihartComparisonEffectLocation,
    /// Exact `ebreak` reached only after counter exhaustion.
    pub timeout_witness_location: MultihartComparisonEffectLocation,
}

/// Evidence used to select the finite request and acknowledgement polling
/// budgets for one LR/SC pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartLrScProgressBudgetRecord {
    /// Absolute upper bound for the victim's request publication prefix.
    pub victim_request_publish_traceable_upper_bound: u64,
    /// Absolute upper bound for the writer's request-poll entry prefix.
    pub writer_request_poll_traceable_upper_bound: u64,
    /// Absolute upper bound for the victim's acknowledgement-poll entry prefix.
    pub victim_ack_poll_traceable_upper_bound: u64,
    /// Absolute upper bound for the writer's acknowledgement publication prefix.
    pub writer_ack_publish_traceable_upper_bound: u64,
    /// Scheduler-independent peer-prefix bound used for the request poll.
    ///
    /// This is the maximum endpoint bound, rather than the difference between
    /// two hart-local origins. A serialized or strongly skewed scheduler can
    /// start the writer polling before the victim executes any prefix, so an
    /// absolute peer bound is required for a finite proof.
    pub request_prefix_distance_traceable_upper_bound: u64,
    /// Scheduler-independent peer-prefix bound used for the acknowledgement
    /// poll. See `request_prefix_distance_traceable_upper_bound`.
    pub acknowledgement_prefix_distance_traceable_upper_bound: u64,
    pub required_request_poll_budget: u32,
    pub selected_request_poll_budget: u32,
    pub required_acknowledgement_poll_budget: u32,
    pub selected_acknowledgement_poll_budget: u32,
    pub max_poll_iterations_per_peer_traceable_instruction: u32,
    pub fixed_poll_iteration_margin: u32,
    pub poll_budget_hard_limit: u32,
}

/// Proven per-hart execution bounds and the common finite wait budget emitted
/// into each assembly stream for an execution provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartExecutionProgressBound {
    pub per_hart_traceable_instruction_upper_bounds: Vec<u64>,
    pub max_hart_traceable_instruction_upper_bound: u64,
    pub max_pairwise_skew_traceable_instruction_upper_bound: u64,
    /// Poll budget for a completion owner that may observe a peer before the
    /// peer retires any payload. This is derived from the absolute maximum
    /// per-hart bound, not just the pairwise skew.
    pub final_wait_poll_budget: u64,
    pub final_wait_budget_hard_limit: u64,
    pub max_poll_iterations_per_peer_traceable_instruction: u32,
    pub fixed_poll_iteration_margin: u32,
}

/// One pair-specific request/acknowledgement budget embedded in an assembly
/// progress directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MultihartLrScDirectiveBudget {
    pub pair_index: usize,
    pub request_poll_budget: u32,
    pub acknowledgement_poll_budget: u32,
}

/// ABI-neutral progress metadata rendered as one strict comment directive in
/// each hart stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartExecutionProgressDirective {
    pub hart_id: u32,
    pub xlen: XLen,
    pub final_wait_poll_budget: u64,
    pub final_wait_budget_hard_limit: u64,
    pub lr_sc_budgets: Vec<MultihartLrScDirectiveBudget>,
}

impl MultihartExecutionProgressDirective {
    /// Stable marker consumed by execution-provider adapters.
    pub const MARKER: &'static str = "RISCV_FUZZ_EXECUTION_PROGRESS_BOUND";

    /// Encode the exact comment grammar.  Pair rows must already be strictly
    /// ascending and unique; invalid metadata is rejected by [`validate`].
    pub fn encode_comment(&self) -> String {
        let budgets = if self.lr_sc_budgets.is_empty() {
            "-".to_string()
        } else {
            self.lr_sc_budgets
                .iter()
                .map(|budget| {
                    format!(
                        "{}:{}:{}",
                        budget.pair_index,
                        budget.request_poll_budget,
                        budget.acknowledgement_poll_budget
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "# {} hart={} xlen={} bound={} hard_limit={} lrsc_budgets={budgets}",
            Self::MARKER,
            self.hart_id,
            self.xlen.bits(),
            self.final_wait_poll_budget,
            self.final_wait_budget_hard_limit,
        )
    }

    /// Validate one directive independently of the other hart streams.
    pub fn validate(&self) -> Result<(), String> {
        if self.final_wait_poll_budget == 0
            || self.final_wait_poll_budget > self.final_wait_budget_hard_limit
        {
            return Err(format!(
                "progress bound {} must be positive and no greater than hard limit {}",
                self.final_wait_poll_budget, self.final_wait_budget_hard_limit
            ));
        }
        let mut previous = None;
        for budget in &self.lr_sc_budgets {
            if budget.request_poll_budget == 0 || budget.acknowledgement_poll_budget == 0 {
                return Err(format!(
                    "LR/SC pair {} request/acknowledgement budgets must be positive",
                    budget.pair_index
                ));
            }
            if previous.is_some_and(|pair| pair >= budget.pair_index) {
                return Err(
                    "LR/SC directive pair indices must be strictly ascending and unique"
                        .to_string(),
                );
            }
            previous = Some(budget.pair_index);
        }
        Ok(())
    }
}

impl FromStr for MultihartExecutionProgressDirective {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let tokens = line.split_whitespace().collect::<Vec<_>>();
        if tokens.len() != 7 || tokens[0] != "#" || tokens[1] != Self::MARKER {
            return Err(format!(
                "malformed execution progress directive `{line}`: expected marker and five fields"
            ));
        }
        let value =
            |index: usize, name: &str| -> Result<&str, String> {
                tokens[index].strip_prefix(&format!("{name}=")).ok_or_else(|| {
                format!(
                    "malformed execution progress directive field `{}`: expected {name}=...",
                    tokens[index]
                )
            })
            };
        let parse_u32 = |name: &str, text: &str| {
            text.parse::<u32>()
                .map_err(|_| format!("execution progress {name} `{text}` is not a u32"))
        };
        let parse_u64 = |name: &str, text: &str| {
            text.parse::<u64>()
                .map_err(|_| format!("execution progress {name} `{text}` is not a u64"))
        };
        let hart_id = parse_u32("hart", value(2, "hart")?)?;
        let xlen = match value(3, "xlen")? {
            "32" => XLen::X32,
            "64" => XLen::X64,
            other => return Err(format!("execution progress xlen `{other}` is not 32 or 64")),
        };
        let final_wait_poll_budget = parse_u64("bound", value(4, "bound")?)?;
        let final_wait_budget_hard_limit = parse_u64("hard_limit", value(5, "hard_limit")?)?;
        let budget_text = value(6, "lrsc_budgets")?;
        let mut lr_sc_budgets = Vec::new();
        if budget_text != "-" {
            if budget_text.is_empty() {
                return Err("execution progress lrsc_budgets cannot be empty".to_string());
            }
            for entry in budget_text.split(',') {
                let fields = entry.split(':').collect::<Vec<_>>();
                if fields.len() != 3 {
                    return Err(format!(
                        "malformed LR/SC budget `{entry}`: expected pair:request:acknowledgement"
                    ));
                }
                lr_sc_budgets.push(MultihartLrScDirectiveBudget {
                    pair_index: fields[0]
                        .parse::<usize>()
                        .map_err(|_| format!("LR/SC pair index `{}` is not a usize", fields[0]))?,
                    request_poll_budget: parse_u32("LR/SC request budget", fields[1])?,
                    acknowledgement_poll_budget: parse_u32(
                        "LR/SC acknowledgement budget",
                        fields[2],
                    )?,
                });
            }
        }
        let directive = Self {
            hart_id,
            xlen,
            final_wait_poll_budget,
            final_wait_budget_hard_limit,
            lr_sc_budgets,
        };
        directive.validate()?;
        Ok(directive)
    }
}

/// Validate the complete per-hart directive set, including pair consistency.
pub fn validate_multihart_execution_progress_directives(
    directives: &[MultihartExecutionProgressDirective],
    hart_count: u32,
    xlen: XLen,
) -> Result<(), String> {
    if directives.len() != hart_count as usize {
        return Err(format!(
            "found {} execution progress directives for {hart_count} harts",
            directives.len()
        ));
    }
    let mut by_hart = BTreeMap::new();
    let mut common = None;
    let mut pairs = BTreeMap::<usize, Vec<(u32, u32, u32)>>::new();
    for directive in directives {
        directive.validate()?;
        if directive.hart_id >= hart_count {
            return Err(format!(
                "execution progress directive names unavailable hart {}",
                directive.hart_id
            ));
        }
        if directive.xlen != xlen {
            return Err(format!(
                "hart {} directive XLEN {:?} does not match {:?}",
                directive.hart_id, directive.xlen, xlen
            ));
        }
        if by_hart.insert(directive.hart_id, ()).is_some() {
            return Err(format!(
                "duplicate execution progress directive for hart {}",
                directive.hart_id
            ));
        }
        let bound = (
            directive.final_wait_poll_budget,
            directive.final_wait_budget_hard_limit,
        );
        if let Some(expected) = common {
            if bound != expected {
                return Err("hart execution progress bound/hard_limit values disagree".to_string());
            }
        } else {
            common = Some(bound);
        }
        for budget in &directive.lr_sc_budgets {
            pairs.entry(budget.pair_index).or_default().push((
                directive.hart_id,
                budget.request_poll_budget,
                budget.acknowledgement_poll_budget,
            ));
        }
    }
    for (pair, entries) in pairs {
        if entries.len() != 2 {
            return Err(format!(
                "LR/SC pair {pair} appears in {} hart directives, expected exactly two",
                entries.len()
            ));
        }
        if entries[0].0 == entries[1].0
            || entries[0].1 != entries[1].1
            || entries[0].2 != entries[1].2
        {
            return Err(format!(
                "LR/SC pair {pair} endpoint request/acknowledgement budgets disagree"
            ));
        }
    }
    Ok(())
}

/// Symbol-relative description of the writable object used by one generated
/// cross-hart LR/SC protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossHartLrScMemoryObjectDescriptor {
    /// Symbol at the victim reservation/store-conditional address.
    pub target_symbol: String,
    /// Symbol at the peer writer address. It equals `target_symbol` for
    /// same-address scenarios and names an in-object offset otherwise.
    pub writer_symbol: String,
    /// Complete zero-initialized protocol object size in bytes.
    pub size_bytes: u16,
    /// Initial XLEN-truncated value at the target address.
    pub initial_value: u64,
    /// XLEN/access-width-truncated value presented by the victim SC.
    pub victim_store_value: u64,
    /// Value presented by a peer writer, or `None` when the selected scenario
    /// deliberately performs no interfering write.
    pub writer_store_value: Option<u64>,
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

/// Ordering guarantee for the final load in a bounded LR/SC capsule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossHartLrScFinalObservationOrder {
    /// Legacy record that did not carry a final observation witness.
    #[default]
    LegacyUnspecified,
    /// The load follows a required writer acknowledgement. Counter exhaustion
    /// executes the protocol-timeout failure marker instead of authorizing a
    /// normal final observation.
    AfterRequiredAcknowledgement,
}

/// Phase-local location of one executable instruction inside a generated
/// multi-hart sequence.
///
/// `traceable_ordinal` counts only instructions that can retire: blank lines,
/// comments, assembler directives, and labels do not consume an ordinal.
/// This is the same location model used by execution-trace consumers and
/// remains stable when a capsule embeds data or section-control directives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MultihartComparisonEffectLocation {
    /// Hart containing the sequence.
    pub hart_id: u32,
    /// Index of the sequence in that hart's final sequence vector.
    pub sequence_slot: usize,
    /// Sequence phase containing the instruction.
    pub phase: MultihartSequenceEffectPhase,
    /// Zero-based ordinal among traceable instructions in `phase`.
    pub traceable_ordinal: usize,
}

/// Phase of an instruction sequence used by comparison-effect locations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartSequenceEffectPhase {
    /// Setup instructions preceding the original typed target.
    Pre,
    /// The original typed target instruction.
    Target,
    /// Observation, continuation, and restoration instructions after it.
    Post,
}

/// Which active-translation observation a schedule property describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartActiveSatpObservation {
    /// Load issued before the peer is requested to replace the mapping.
    First,
    /// Load issued after the bounded peer-acknowledgement attempt and local
    /// invalidation target.
    Second,
}

/// Protocol family and stable generated instance owning a comparison effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MultihartComparisonProtocolReference {
    /// Typed protocol family.
    pub family: MultihartComparisonProtocolFamily,
    /// Stable pair/instance index within that family.
    pub instance_index: usize,
}

/// Protocol families currently represented by explicit comparison effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartComparisonProtocolFamily {
    /// Cross-hart LR/SC invalidation protocol.
    LrSc,
    /// Active SATP/VSATP/HGATP remapping protocol.
    ActiveSatp,
    /// Private shadow-stack execution capsule.
    ShadowStack,
    /// Hart-local constrained LR/SC success capsule with a finite retry
    /// counter and an explicit timeout-failure witness.
    LocalLrSc,
    /// Two-sided launch rendezvous attached to a coupled target pair.  The
    /// rendezvous publishes one ready word per hart and uses a bounded local
    /// countdown while waiting for the peer; the countdown is a scheduling
    /// observation, not a target-data exemption.
    CoupledTargetRendezvous,
    /// N-way launch rendezvous attached to a realized hotspot group.  Each
    /// member scans the other ready words with the same bounded-counter
    /// contract as a coupled pair.
    HotspotRendezvous,
    /// Stateful publisher/observer protocol centered on an original typed
    /// memory fence.  Fence helper loads and the observer's bounded poll are
    /// annotated separately from generic launch rendezvous so the comparison
    /// oracle can validate the exact fence protocol that owns them.
    CrossHartFence,
    /// Bounded remote instruction-fetch/update protocol centered on an
    /// original typed FENCE.I.  Its ready-word poll and bounded counter are
    /// distinct from ordinary launch rendezvous because the continuation may
    /// legally execute either the peer-patched instruction or the static
    /// fallback instruction.
    CrossHartInstructionFetch,
    /// Bounded launch protocol coupling an implicit Zcmp stack-frame target
    /// with the peer byte access that overlaps its frame footprint.
    CrossHartStackFrame,
    /// Bounded JVT rewrite protocol coupling an original table jump with a
    /// peer's typed XLEN-wide entry store.
    CrossHartTableJump,
    /// Bounded translation-invalidation protocol coupling a typed fence
    /// target with a peer's PTE-shaped metadata store.
    CrossHartTranslationFence,
    /// Bounded non-temporal hint plus peer-access protocol.
    CrossHartNonTemporalHint,
    /// Bounded cache-block operation plus peer-access protocol.
    CrossHartCmo,
    /// Bounded vector-memory plus peer-byte-access protocol.
    CrossHartVectorMemory,
    /// Bounded Zawrs reservation/wakeup protocol.
    CrossHartZawrs,
    /// A versioned shared-memory program whose data results are unique.
    ExactShared,
}

/// Participant whose store-conditional writes one status effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartLrScParticipant {
    /// Reservation victim.
    Victim,
    /// Interfering peer writer.
    Writer,
}

/// Attempt role of one store-conditional status write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartLrScAttemptRole {
    /// Victim's original typed SC.
    VictimInitial,
    /// Victim SC in the finite post-target retry loop.
    VictimRetry,
    /// Peer SC target, possibly re-entered by its finite retry branch.
    WriterAttempt,
}

/// Exact generated loop or handshake role owning a schedule property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartScheduleRole {
    /// Victim polling for the writer-done acknowledgement.
    LrScVictimAcknowledgementPoll,
    /// Victim's finite SC retry loop.
    LrScVictimRetry,
    /// Writer polling for the victim request.
    LrScWriterRequestPoll,
    /// Writer's finite SC retry loop.
    LrScWriterRetry,
    /// One side of the shadow-stack launch rendezvous.
    ShadowStackLaunchPoll,
    /// Active-translation invalidator polling for peer acknowledgement.
    ActiveSatpInvalidatorAcknowledgementPoll,
    /// Active-translation writer polling for request or completion.
    ActiveSatpWriterRequestPoll,
    /// Hart-local constrained SC loop retrying until success or an explicit
    /// timeout-failure witness.
    LocalLrScRetry,
    /// One side of a coupled-target launch rendezvous.
    CoupledTargetLaunchPoll,
    /// One member of a hotspot launch rendezvous.
    HotspotLaunchPoll,
    /// Observer polling the publication flag of a cross-hart fence protocol.
    CrossHartFenceObserverPoll,
    /// Executor polling the writer's ready word before a bounded remote
    /// instruction-fetch continuation.
    CrossHartInstructionFetchExecutorPoll,
    /// Stack-frame participant polling the peer launch word.
    CrossHartStackFrameLaunchPoll,
    /// Table-jump executor polling the peer's rewrite publication.
    CrossHartTableJumpExecutorPoll,
    /// Translation-fence invalidator polling the peer acknowledgement.
    CrossHartTranslationFenceInvalidatorAcknowledgementPoll,
    /// Translation-fence writer polling the invalidator request.
    CrossHartTranslationFenceWriterRequestPoll,
    /// Non-temporal hint protocol launch poll.
    CrossHartNonTemporalHintLaunchPoll,
    /// CMO protocol launch poll.
    CrossHartCmoLaunchPoll,
    /// Vector-memory protocol launch poll.
    CrossHartVectorMemoryLaunchPoll,
    /// Zawrs writer's finite delay/request poll.
    CrossHartZawrsWriterPoll,
    /// Zawrs victim's finite acknowledgement poll.
    CrossHartZawrsVictimPoll,
    /// Polling a single-assignment publication in an exact shared program.
    ExactSharedPoll,
    /// Polling an AMO-published token in a versioned exact shared program.
    ExactSharedAmoPoll,
    /// Token-owned LR/SC retry in a reconstructible exact shared capsule.
    /// Counter exhaustion is an incomplete execution, never exact success.
    ExactSharedLrScRetry,
}

/// Finite stop condition for a generated schedule-dependent loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartBoundedStopCondition {
    /// Stop after observing a nonzero peer word; reaching zero executes an
    /// explicit protocol-timeout failure marker.
    PeerNonzeroOrTimeoutFailure,
    /// Stop after observing a nonzero peer word, but legally fall through
    /// when the finite counter reaches zero.  This is used by launch
    /// rendezvous capsules whose timeout path deliberately proceeds to the
    /// target instead of executing an ebreak.  The bounded-counter oracle
    /// still checks the complete countdown evidence.
    PeerNonzeroOrBoundedFallThrough,
    /// Stop after SC status becomes zero; reaching zero executes an explicit
    /// protocol-timeout failure marker.
    ScSuccessOrTimeoutFailure,
}

/// A property oracle whose concrete register value may legally depend on the
/// multi-hart interleaving.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartScheduleProperty {
    /// Status written by one or more store-conditional attempts.
    LrScStatus {
        /// Stable protocol instance owning the status.
        protocol: MultihartComparisonProtocolReference,
        /// Hart-side role of the SC.
        participant: MultihartLrScParticipant,
        /// Initial/retry role of this concrete SC instruction.
        attempt: MultihartLrScAttemptRole,
        /// Success/failure policy recorded by the generated protocol.
        policy: CrossHartScPolicy,
        /// Maximum retry count for this role; zero means no retry loop.
        retry_bound: u32,
        /// Termination condition for a retrying SC.
        stop_condition: Option<MultihartBoundedStopCondition>,
    },
    /// Value loaded from a finite request/acknowledgement rendezvous word.
    HandshakeObservation {
        /// Stable protocol instance owning the handshake.
        protocol: MultihartComparisonProtocolReference,
        /// Symbol naming the request/acknowledgement object.
        object_symbol: String,
        /// Exact role of this finite poll.
        role: MultihartScheduleRole,
        /// Maximum number of local poll attempts.
        poll_budget: u32,
        /// Value published by the peer on success.
        published_value: u64,
        /// Value retained when the bounded poll expires.
        timeout_value: u64,
        /// Counter exhaustion is a test failure, not a legal schedule outcome.
        timeout_is_failure: bool,
        /// If the load observes a peer publication, the value must be
        /// nonzero. Zero remains legal when the bounded poll expires first.
        expected_nonzero_if_observed: bool,
    },
    /// Flag poll owned by the stateful cross-hart fence capsule. This keeps
    /// the concrete flag address in the typed effect so the poll cannot be
    /// rebound to an unrelated `li`/memory object during reduction or replay.
    FenceHandshakeObservation {
        /// Stable cross-hart fence protocol instance owning the handshake.
        protocol: MultihartComparisonProtocolReference,
        /// Concrete publication flag address installed by the publisher and
        /// observer address setup.
        flag_address: u64,
        /// Exact finite poll role.
        role: MultihartScheduleRole,
        /// Maximum number of local poll attempts.
        poll_budget: u32,
        /// Value published by the peer on success.
        published_value: u64,
        /// Value retained when the bounded poll expires.
        timeout_value: u64,
        /// Whether counter exhaustion is a protocol failure.
        timeout_is_failure: bool,
        /// A publication must be nonzero when observed.
        expected_nonzero_if_observed: bool,
    },
    /// A publisher-side data load in a cross-hart fence capsule.  The helper
    /// destination is leased from the record-only register pool for isolation,
    /// but the loaded value remains an exact architectural observation.  The
    /// property carries the typed data address so the comparator can validate
    /// the memory witness while retaining the destination in equality.
    FenceDataObservation {
        /// Stable cross-hart fence protocol instance owning the load.
        protocol: MultihartComparisonProtocolReference,
        /// Canonical byte address selected for the fence data object.
        data_address: u64,
    },
    /// Outcome of the executable shared-text instruction in a remote FENCE.I
    /// capsule.  A provider may enter the peer-patched `addi` or may reach the
    /// static fallback `nop` after the bounded poll expires; only the patched
    /// destination value is allowed when a dynamic write is present.
    InstructionFetchCodeOutcome {
        /// Stable instruction-fetch protocol instance owning the outcome.
        protocol: MultihartComparisonProtocolReference,
        /// Symbol identifying the patched code object.
        code_symbol: String,
        /// Symbol identifying the continuation reached after either outcome.
        continuation_symbol: String,
        /// Destination register encoded by the peer-patched instruction.
        patched_result_register: u8,
        /// Value produced by the peer-patched instruction.
        patched_result_value: u64,
    },
    /// Locally bounded retry/poll counter.
    BoundedCounter {
        /// Stable protocol instance owning the loop.
        protocol: MultihartComparisonProtocolReference,
        /// Exact finite-loop role.
        role: MultihartScheduleRole,
        /// Value installed before the corresponding finite loop.
        initial: u32,
        /// Condition that ends the loop before or at zero.
        stop_condition: MultihartBoundedStopCondition,
    },
    /// Marker reached only when a finite protocol wait/retry exhausts its
    /// counter without observing the required success condition.
    ProtocolTimeoutFailure {
        /// Stable protocol instance that timed out.
        protocol: MultihartComparisonProtocolReference,
        /// Exact wait/retry role that exhausted its bound.
        role: MultihartScheduleRole,
    },
    /// Final target-object value after a bounded LR/SC protocol. The status
    /// register and named memory object jointly determine the legal outcome.
    LrScFinalValue {
        /// Stable protocol instance owning the final observation.
        protocol: MultihartComparisonProtocolReference,
        /// Symbol naming the observed target object.
        object_symbol: String,
        /// SC status register: zero means the final victim value must win.
        success_status_register: u8,
        /// Counter distinguishing observed acknowledgement from timeout.
        timeout_witness_register: u8,
        /// Whether acknowledgement is mandatory or a bounded timeout may
        /// precede the final load.
        observation_order: CrossHartLrScFinalObservationOrder,
        /// Value present before either hart executes the protocol.
        initial_value: u64,
        /// Value presented by the victim store-conditional.
        victim_value: u64,
        /// Value presented by the peer writer, when that scenario has one.
        writer_value: Option<u64>,
    },
    /// Result of a load performed while an active SATP/VSATP/HGATP mapping is
    /// installed.
    ActiveSatpLoad {
        /// Stable protocol instance owning the observation.
        protocol: MultihartComparisonProtocolReference,
        /// Whether this is the pre-request or post-invalidation observation.
        observation: MultihartActiveSatpObservation,
        /// Architectural retire/fault alternatives permitted by the capsule.
        expectation: ActiveSatpLoadExpectation,
        /// Value stored in the mapped backing page for a retiring load.
        mapped_value: u64,
        /// Additional legal mapped value, used for a stale global translation
        /// whose identifier-scoped invalidation may exclude the mapping.
        alternate_mapped_value: Option<u64>,
        /// Whether the peer acknowledgement must be observed before this
        /// result is accepted.
        acknowledgement_required: bool,
        /// Counter whose zero value reaches a protocol-timeout failure marker,
        /// when acknowledgement is required.
        timeout_witness_register: Option<u8>,
    },
}

/// Why an explicitly allocated integer destination is retained for reporting
/// but is not required to have the same value in every provider execution.
///
/// This is deliberately separate from [`MultihartScheduleProperty`].  A
/// schedule property has a concrete protocol or memory-model predicate (for
/// example LR/SC status or a bounded handshake); a record-only result is an
/// observation whose raw value is useful for coverage and diagnosis, while
/// equality itself is not an architectural requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultihartRecordOnlyReason {
    /// The generation contract explicitly assigned this destination to the
    /// configured Record Only register interval. The raw value is retained
    /// for diagnostics and is intentionally excluded from equality checks.
    ConfiguredRecordOnly,
    /// A shared plain load can read different legal writes under the selected
    /// interleaving and has no stronger synchronization witness.
    SharedLoadObservation,
    /// A fixed-footprint load observes bytes that overlap another writer.
    PartialOverlapObservation,
    /// An AMO's old value depends on its legal linearization point.
    AtomicOldValue,
    /// A compare-and-swap old value or outcome is schedule dependent.
    CompareAndSwapObservation,
    /// A result is intentionally retained as a finite hotspot observation.
    HotspotObservation,
    /// An `auipc` result is relative to the provider's linked text address.
    /// The raw PC-relative value is useful for diagnostics, but its absolute
    /// bits are not portable across independently linked provider ELFs.
    ProviderRelativePc,
    /// `vsetvl[i]` reports the implementation-selected vector length.  The
    /// value is retained for coverage and diagnostics, while the vector
    /// contract decides which active lanes are comparable.
    VectorLengthObservation,
    /// A generic CSR access returns an ambient, WARL/WLRL, counter, or
    /// implementation-defined value. The CSR instruction and its exact
    /// destination remain observable, but the raw result is not an equality
    /// input for a provider comparison.
    CsrResultObservation,
    /// A publisher-side load in a cross-hart fence capsule has no global
    /// exclusivity proof. The typed fence protocol and runtime peer-memory
    /// witness must justify any provider-relative value.
    FenceDataObservation,
    /// A stack-relative address result contains the provider's initial stack
    /// address (for example `c.addi4spn` or `c.addi16sp`). Keep the raw value
    /// for diagnostics, but do not compare its absolute bits across providers.
    /// The result is tagged at its exact instruction output because the
    /// architectural destination may be fixed (`sp`) or compressed-register
    /// constrained and cannot always be moved into the numeric record-only
    /// register interval.
    ProviderRelativeStackAddress,
}

/// One typed operation in a provider-independent derived-register expression.
///
/// The execution consumer validates this operation against both the concrete
/// instruction at the effect location and that dynamic event's raw pre-state.
/// It then applies the same operation to the canonical provenance of every
/// register operand.  This preserves arithmetic mistakes as real failures
/// while allowing symbol addresses to differ between linked providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedRegisterOperation {
    /// Read the start PC of a declared instruction through an exact trap-PC
    /// observation such as `csrrs rd, mepc, x0`.
    ReadInstructionStartPc,
    /// Copy one register value without arithmetic.
    Move,
    /// XLEN-wrapping addition.
    Add,
    /// XLEN-wrapping subtraction.
    Sub,
    /// Bitwise AND.
    And,
    /// Bitwise OR.
    Or,
    /// Logical left shift with the architectural XLEN shift mask.
    ShiftLeftLogical,
    /// Logical right shift with the architectural XLEN shift mask.
    ShiftRightLogical,
}

/// One operand of a derived-register operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedRegisterOperand {
    /// Value produced by an earlier exact comparison effect.  Consumers use
    /// the most recent dynamic execution of `producer` before this effect and
    /// require that it wrote this exact register.
    Register {
        register: u8,
        producer: MultihartComparisonEffectLocation,
    },
    /// Provider-independent XLEN bit pattern.
    Immediate { value: u64 },
    /// Assembly symbol root.  Absolute provider addresses are resolved before
    /// evaluating the operation, while the symbolic identity remains stable.
    SymbolAddress { symbol: String, addend: i64 },
    /// Start PC of another exact logical instruction.  Reducers must remap
    /// this nested location together with top-level comparison locations.
    InstructionStartPc {
        location: MultihartComparisonEffectLocation,
        addend: i64,
    },
}

/// Exact expression attached to one derived architectural register write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartDerivedRegisterExpression {
    /// Architectural integer width.  Only 32 and 64 are legal.
    pub width_bits: u8,
    /// Typed operation performed by the instruction at the effect location.
    pub operation: MultihartDerivedRegisterOperation,
    /// Ordered operation operands.  Register operands carry exact producers.
    pub operands: Vec<MultihartDerivedRegisterOperand>,
}

/// Architectural meaning of a derived value after canonical evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedRegisterSemantic {
    /// Ordinary provider-independent integer expression.
    Integer,
    /// Symbol-derived virtual, physical, table-entry, or target address.
    Address,
    /// RISC-V page-table entry derived from a provider-local physical address.
    /// `flags` are the exact low PTE bits materialized by the terminal AST.
    PageTableEntry {
        physical_address_shift: u8,
        flags: u64,
    },
}

/// Role of a memory operation reached by a derived value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedMemoryRole {
    /// Generator setup of an intermediate, leaf, or executable PTE.
    PageTableEntry,
    /// The active-SATP peer's original typed leaf-PTE update.
    ActiveSatpLeafUpdate,
    /// The original or companion operation on a private shadow-stack object.
    ShadowStackBackingObject,
    /// An exact shared-memory capsule's ordinary RAM payload store.
    ExactSharedPayload,
}

/// Whether a derived value supplies the address or payload of a memory store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedMemoryOperandRole {
    Address,
    Value,
}

/// Architectural role of a derived source consumed by an original target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedTargetOperandUsage {
    Address,
    Identifier,
    Data,
}

/// Concrete downstream evidence that a derived write participates in the
/// declared protocol rather than being globally hidden scratch state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartDerivedRegisterWitness {
    /// The derived value is an exact source operand of another comparison
    /// expression.  `source_operand_index` indexes that expression's ordered
    /// operands, not rendered text tokens.
    RegisterOperand {
        location: MultihartComparisonEffectLocation,
        source_register: u8,
        source_operand_index: u8,
    },
    /// A computed address is consumed by an exact scalar load in the same
    /// protocol. `symbol_addend` fixes the selected table entry independently
    /// of a provider's linked data address; the consumer also checks the
    /// runtime base register, immediate offset, width and absence of a trap.
    MemoryLoad {
        location: MultihartComparisonEffectLocation,
        address_register: u8,
        offset: i64,
        width_bytes: u16,
        protocol: MultihartComparisonProtocolReference,
        symbol: String,
        symbol_addend: i64,
    },
    /// The value supplies one side of an exact protocol memory store.
    MemoryStore {
        location: MultihartComparisonEffectLocation,
        address_register: u8,
        value_register: u8,
        offset: i64,
        width_bytes: u16,
        protocol: MultihartComparisonProtocolReference,
        memory_role: MultihartDerivedMemoryRole,
        operand_role: MultihartDerivedMemoryOperandRole,
    },
    /// The value is consumed by an exact CSR write.
    CsrWrite {
        location: MultihartComparisonEffectLocation,
        csr: String,
        source_register: u8,
    },
    /// The value is an exact operand of the original typed protocol target.
    TargetOperand {
        location: MultihartComparisonEffectLocation,
        register: u8,
        usage: MultihartDerivedTargetOperandUsage,
    },
    /// The instruction at `location` is itself a link-producing jump whose
    /// architectural write supplies the derived return address. This is an
    /// intrinsic opcode witness rather than downstream evidence: unlike the
    /// other witness kinds it is allowed to point at the producer location
    /// itself, and is valid only for a `ReadInstructionStartPc` expression
    /// whose instruction-PC operand names that same location.
    ImplicitLinkWrite {
        location: MultihartComparisonEffectLocation,
    },
}

/// Comparison semantics for one concrete architectural destination write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultihartComparisonEffect {
    /// Generator-private state or scratch that is not an architectural
    /// observation. Saved ambient state uses a shared restoration group.
    PrivateScaffold {
        /// Stable group joining saves with the restoration capsule that makes
        /// them externally neutral. Ephemeral scratch has no group.
        restore_group: Option<u32>,
        /// CSR/state identity captured by this destination, when it is saved
        /// ambient architectural state rather than ephemeral scratch.
        restored_state: Option<String>,
        /// Concrete later instruction that restores `restored_state`. This is
        /// evidence for neutrality, not a declaration that the write may be
        /// discarded unconditionally.
        restore_witness: Option<MultihartComparisonEffectLocation>,
    },
    /// A legacy generated-value annotation for a register output.
    ///
    /// The numeric field describes the generator's value plan only. Runtime
    /// correctness is established by comparing normalized provider outputs;
    /// consumers must not reject an observed value because it differs from
    /// this field or replace the observed value with it before comparison.
    DeterministicRegister {
        /// Generator-side value metadata retained for serialized-plan
        /// compatibility and input reconstruction.
        expected_value: u64,
    },
    /// A normal architectural register output that is compared across
    /// providers after mechanical normalization.  It deliberately carries no
    /// numeric oracle: a faulty value must remain visible as a differential
    /// mismatch instead of being rejected against a generator prediction.
    ComparableRegister,
    /// A concrete integer destination whose raw value may legally differ
    /// between provider executions.  The destination remains observable in
    /// reports, but equality is not part of the comparison contract.
    RecordOnlyRegister {
        /// Typed reason for the legal variability.
        reason: MultihartRecordOnlyReason,
    },
    /// A schedule-dependent value checked by a typed property oracle.
    ScheduleProperty {
        /// Property that constrains the value and related memory effects.
        property: MultihartScheduleProperty,
    },
    /// A symbol-derived address whose absolute value may differ after layout
    /// relocation but whose symbol-relative identity must match.
    RelocatedAddress {
        /// Assembly symbol used as the relocation anchor.
        symbol: String,
        /// Signed byte displacement from `symbol`.
        addend: i64,
    },
    /// A register contains an observed address relative to the provider's
    /// instruction layout.  Compare its displacement from this instruction's
    /// start PC so independently linked providers can be compared without
    /// replacing the observed output with a predicted value.
    ProgramCounterRelativeAddress,
    /// Provider-relative value derived from exact symbol/PC roots and earlier
    /// exact register effects.  Every derived write carries nonempty concrete
    /// downstream evidence; it is never an unwitnessed private exemption.
    DerivedRegister {
        expression: MultihartDerivedRegisterExpression,
        semantic: MultihartDerivedRegisterSemantic,
        witnesses: Vec<MultihartDerivedRegisterWitness>,
    },
}

/// One explicit comparison policy attached to a concrete destination write.
///
/// `destination_register=None` is reserved for a pure memory/property oracle;
/// it never means that every write at the location may be ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultihartComparisonEffectRecord {
    /// Logical instruction location after all schedule splices are complete.
    pub location: MultihartComparisonEffectLocation,
    /// Integer destination register affected by this policy, when any.
    pub destination_register: Option<u8>,
    /// Comparison behavior for that destination or pure property.
    pub effect: MultihartComparisonEffect,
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
    /// Hart-local constrained LR/SC success loops discovered after all stream
    /// splices. Legacy plans omit this field and therefore carry no finite
    /// retry/effect evidence for their unbounded loop shape.
    #[serde(default)]
    pub local_lr_sc_retry_protocols: Vec<LocalLrScRetryProtocolRecord>,
    /// Proven dynamic progress bound used by fresh execution providers.
    /// Legacy plans deserialize without it and must take an explicit legacy
    /// timeout path instead of pretending to carry proof metadata.
    #[serde(default)]
    pub execution_progress_bound: Option<MultihartExecutionProgressBound>,
    /// Explicit per-location comparison semantics for generator-owned state,
    /// deterministic observations, schedule properties, and relocated values.
    /// Older serialized plans deserialize with no effects and retain their
    /// legacy comparison behavior.
    #[serde(default)]
    pub comparison_effects: Vec<MultihartComparisonEffectRecord>,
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
    /// Paired-fragment generation contract. Present only for programs built by
    /// the fragment composer; the strict runtime boundary revalidates it
    /// against the finalized testcase rather than trusting a scenario name.
    #[serde(default)]
    pub fragment_plan: Option<crate::FragmentPlanRecord>,
}

impl MultihartSequencePlan {
    /// The persisted fragment contract, when this plan was built by the
    /// paired-fragment composer.
    pub fn fragment_contract(&self) -> Option<&crate::FragmentPlanRecord> {
        self.fragment_plan.as_ref()
    }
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
        if let Some(progress) = &self.execution_progress_bound {
            if progress.per_hart_traceable_instruction_upper_bounds.len()
                != self.hart_count as usize
            {
                return Err(format!(
                    "execution progress has {} per-hart bounds for hart_count {}",
                    progress.per_hart_traceable_instruction_upper_bounds.len(),
                    self.hart_count
                ));
            }
            if progress
                .per_hart_traceable_instruction_upper_bounds
                .iter()
                .any(|bound| *bound == 0)
            {
                return Err("execution progress per-hart bounds must be positive".to_string());
            }
            let actual_max = progress
                .per_hart_traceable_instruction_upper_bounds
                .iter()
                .copied()
                .max()
                .unwrap_or(0);
            let actual_min = progress
                .per_hart_traceable_instruction_upper_bounds
                .iter()
                .copied()
                .min()
                .unwrap_or(0);
            if progress.max_hart_traceable_instruction_upper_bound != actual_max {
                return Err(format!(
                    "execution progress max {} does not match per-hart maximum {actual_max}",
                    progress.max_hart_traceable_instruction_upper_bound
                ));
            }
            let actual_skew = actual_max - actual_min;
            if progress.max_pairwise_skew_traceable_instruction_upper_bound != actual_skew {
                return Err(format!(
                    "execution progress skew {} does not match per-hart skew {actual_skew}",
                    progress.max_pairwise_skew_traceable_instruction_upper_bound
                ));
            }
            if progress.max_poll_iterations_per_peer_traceable_instruction == 0
                || progress.fixed_poll_iteration_margin == 0
                || progress.final_wait_budget_hard_limit == 0
            {
                return Err(
                    "execution progress scale, margin, and hard limit must be positive".to_string(),
                );
            }
            // A completion owner may reach the final wait while a peer has
            // not retired any payload yet. The harts share a start barrier,
            // but the post-release scheduler is not required to interleave
            // them fairly; equal stream lengths therefore do not imply a
            // zero wait. The safe bound is the complete maximum peer prefix,
            // not only the difference between the two static stream lengths.
            let derived_wait = actual_max
                .checked_mul(u64::from(
                    progress.max_poll_iterations_per_peer_traceable_instruction,
                ))
                .and_then(|value| {
                    value.checked_add(u64::from(progress.fixed_poll_iteration_margin))
                })
                .ok_or_else(|| "execution progress final wait derivation overflowed".to_string())?;
            if progress.final_wait_poll_budget != derived_wait
                || derived_wait == 0
                || derived_wait > progress.final_wait_budget_hard_limit
            {
                return Err(format!(
                    "execution progress final wait {} must equal derived {derived_wait} and fit hard limit {}",
                    progress.final_wait_poll_budget, progress.final_wait_budget_hard_limit
                ));
            }
        }
        for protocol in &self.cross_hart_lr_sc_protocols {
            let Some(progress) = &protocol.progress_budget else {
                continue;
            };
            if progress.max_poll_iterations_per_peer_traceable_instruction == 0
                || progress.fixed_poll_iteration_margin == 0
                || progress.poll_budget_hard_limit == 0
            {
                return Err(format!(
                    "LR/SC pair {} progress scale, margin, and hard limit must be positive",
                    protocol.pair_index
                ));
            }
            if progress.request_prefix_distance_traceable_upper_bound
                != progress
                    .victim_request_publish_traceable_upper_bound
                    .max(progress.writer_request_poll_traceable_upper_bound)
                || progress.acknowledgement_prefix_distance_traceable_upper_bound
                    != progress
                        .victim_ack_poll_traceable_upper_bound
                        .max(progress.writer_ack_publish_traceable_upper_bound)
            {
                return Err(format!(
                    "LR/SC pair {} recorded prefix distance does not match its endpoints",
                    protocol.pair_index
                ));
            }
            let derive = |distance: u64| {
                distance
                    .checked_mul(u64::from(
                        progress.max_poll_iterations_per_peer_traceable_instruction,
                    ))
                    .and_then(|value| {
                        value.checked_add(u64::from(progress.fixed_poll_iteration_margin))
                    })
                    .and_then(|value| u32::try_from(value).ok())
            };
            if derive(progress.request_prefix_distance_traceable_upper_bound)
                != Some(progress.required_request_poll_budget)
                || derive(progress.acknowledgement_prefix_distance_traceable_upper_bound)
                    != Some(progress.required_acknowledgement_poll_budget)
            {
                return Err(format!(
                    "LR/SC pair {} required poll budgets do not match the recorded derivation",
                    protocol.pair_index
                ));
            }
            if progress.required_request_poll_budget == 0
                || progress.required_acknowledgement_poll_budget == 0
                || progress.required_request_poll_budget > progress.selected_request_poll_budget
                || progress.required_acknowledgement_poll_budget
                    > progress.selected_acknowledgement_poll_budget
                || progress.selected_request_poll_budget > progress.poll_budget_hard_limit
                || progress.selected_acknowledgement_poll_budget > progress.poll_budget_hard_limit
                || protocol.poll_budget
                    != progress
                        .selected_request_poll_budget
                        .max(progress.selected_acknowledgement_poll_budget)
            {
                return Err(format!(
                    "LR/SC pair {} selected poll budgets violate required/hard-limit compatibility fields",
                    protocol.pair_index
                ));
            }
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
        let mut local_lr_sc_instances = BTreeSet::new();
        for record in &self.local_lr_sc_retry_protocols {
            if !local_lr_sc_instances.insert(record.instance_index) {
                return Err(format!(
                    "duplicate local LR/SC retry instance {}",
                    record.instance_index
                ));
            }
            if record.hart_id >= self.hart_count
                || !slot_is_in_range(record.hart_id, record.sequence_slot)
            {
                return Err(format!(
                    "local LR/SC retry instance {} references missing sequence ({}, {})",
                    record.instance_index, record.hart_id, record.sequence_slot
                ));
            }
            if record.retry_budget == 0
                || !(1..=31).contains(&record.status_register)
                || !(1..=31).contains(&record.counter_register)
                || record.status_register == record.counter_register
                || !record.retry_label.starts_with(".Lriscv_lrsc_retry_")
            {
                return Err(format!(
                    "local LR/SC retry instance {} has invalid budget/register/label evidence",
                    record.instance_index
                ));
            }
            for location in [
                record.counter_initialization_location,
                record.status_location,
                record.counter_decrement_location,
                record.timeout_witness_location,
            ] {
                if location.hart_id != record.hart_id
                    || location.sequence_slot != record.sequence_slot
                {
                    return Err(format!(
                        "local LR/SC retry instance {} has a witness outside ({}, {})",
                        record.instance_index, record.hart_id, record.sequence_slot
                    ));
                }
            }
            if record.counter_initialization_location.phase != MultihartSequenceEffectPhase::Pre
                || record.status_location.phase != MultihartSequenceEffectPhase::Target
                || record.counter_decrement_location.phase != MultihartSequenceEffectPhase::Post
                || record.timeout_witness_location.phase != MultihartSequenceEffectPhase::Post
            {
                return Err(format!(
                    "local LR/SC retry instance {} has witnesses in the wrong phases",
                    record.instance_index
                ));
            }
        }
        let mut comparison_effect_destinations = BTreeSet::new();
        for effect in &self.comparison_effects {
            if effect.location.hart_id >= self.hart_count {
                return Err(format!(
                    "comparison effect hart {} is outside plan hart_count {}",
                    effect.location.hart_id, self.hart_count
                ));
            }
            if !slot_is_in_range(effect.location.hart_id, effect.location.sequence_slot) {
                return Err(format!(
                    "comparison effect location ({}, {}) exceeds final slot counts",
                    effect.location.hart_id, effect.location.sequence_slot
                ));
            }
            if let Some(destination) = effect.destination_register
                && !(1..=31).contains(&destination)
            {
                return Err(format!(
                    "comparison effect at ({}, {}, {:?}, {}) names invalid integer destination x{}",
                    effect.location.hart_id,
                    effect.location.sequence_slot,
                    effect.location.phase,
                    effect.location.traceable_ordinal,
                    destination
                ));
            }
            match &effect.effect {
                MultihartComparisonEffect::PrivateScaffold {
                    restore_group,
                    restored_state,
                    restore_witness,
                } => {
                    if effect.destination_register.is_none() {
                        return Err("private scaffold effect must name its destination register"
                            .to_string());
                    }
                    let restoration_fields_present = (
                        restore_group.is_some(),
                        restored_state.is_some(),
                        restore_witness.is_some(),
                    );
                    if !matches!(
                        restoration_fields_present,
                        (true, true, true) | (false, false, false)
                    ) {
                        return Err(
                            "private scaffold restore group/state/witness must be all present or all absent"
                                .to_string(),
                        );
                    }
                    if restored_state.as_ref().is_some_and(String::is_empty) {
                        return Err("private scaffold restored state cannot be empty".to_string());
                    }
                    if let Some(witness) = restore_witness {
                        if witness.hart_id >= self.hart_count
                            || !slot_is_in_range(witness.hart_id, witness.sequence_slot)
                        {
                            return Err(format!(
                                "private scaffold restore witness ({}, {}) exceeds the plan",
                                witness.hart_id, witness.sequence_slot
                            ));
                        }
                    }
                }
                MultihartComparisonEffect::DeterministicRegister { .. } => {
                    if effect.destination_register.is_none() {
                        return Err(
                            "deterministic register effect must name its destination register"
                                .to_string(),
                        );
                    }
                }
                MultihartComparisonEffect::ComparableRegister => {
                    if effect.destination_register.is_none() {
                        return Err(
                            "comparable register effect must name its destination register"
                                .to_string(),
                        );
                    }
                }
                MultihartComparisonEffect::RecordOnlyRegister { .. } => {
                    if effect.destination_register.is_none() {
                        return Err(
                            "record-only register effect must name its destination register"
                                .to_string(),
                        );
                    }
                }
                MultihartComparisonEffect::ScheduleProperty { property } => match property {
                    MultihartScheduleProperty::ProtocolTimeoutFailure { .. } => {
                        if effect.destination_register.is_some() {
                            return Err(
                                "protocol timeout failure is a pure property and cannot name a destination"
                                    .to_string(),
                            );
                        }
                    }
                    _ => {
                        if effect.destination_register.is_none() {
                            return Err(
                                "register schedule property must name its destination register"
                                    .to_string(),
                            );
                        }
                    }
                },
                MultihartComparisonEffect::RelocatedAddress { symbol, .. } => {
                    if effect.destination_register.is_none() {
                        return Err(
                            "relocated address effect must name its destination register"
                                .to_string(),
                        );
                    }
                    if symbol.is_empty() {
                        return Err("relocated address symbol cannot be empty".to_string());
                    }
                }
                MultihartComparisonEffect::ProgramCounterRelativeAddress => {
                    if effect.destination_register.is_none() {
                        return Err(
                            "PC-relative address effect must name its destination register"
                                .to_string(),
                        );
                    }
                }
                MultihartComparisonEffect::DerivedRegister {
                    expression,
                    semantic,
                    witnesses,
                } => {
                    let destination = effect.destination_register.ok_or_else(|| {
                        "derived register effect must name its destination register".to_string()
                    })?;
                    if !matches!(expression.width_bits, 32 | 64) {
                        return Err(format!(
                            "derived register x{destination} has invalid width {}",
                            expression.width_bits
                        ));
                    }
                    let expected_arity = match expression.operation {
                        MultihartDerivedRegisterOperation::ReadInstructionStartPc
                        | MultihartDerivedRegisterOperation::Move => 1,
                        MultihartDerivedRegisterOperation::Add
                        | MultihartDerivedRegisterOperation::Sub
                        | MultihartDerivedRegisterOperation::And
                        | MultihartDerivedRegisterOperation::Or
                        | MultihartDerivedRegisterOperation::ShiftLeftLogical
                        | MultihartDerivedRegisterOperation::ShiftRightLogical => 2,
                    };
                    if expression.operands.len() != expected_arity {
                        return Err(format!(
                            "derived {:?} for x{destination} has {} operands, expected {expected_arity}",
                            expression.operation,
                            expression.operands.len()
                        ));
                    }
                    let nested_location_is_valid =
                        |location: &MultihartComparisonEffectLocation| {
                            location.hart_id < self.hart_count
                                && slot_is_in_range(location.hart_id, location.sequence_slot)
                        };
                    for operand in &expression.operands {
                        match operand {
                            MultihartDerivedRegisterOperand::Register { register, producer } => {
                                if !(1..=31).contains(register) {
                                    return Err(format!(
                                        "derived register operand names invalid x{register}"
                                    ));
                                }
                                if !nested_location_is_valid(producer) {
                                    return Err(format!(
                                        "derived register producer ({}, {}) exceeds the plan",
                                        producer.hart_id, producer.sequence_slot
                                    ));
                                }
                            }
                            MultihartDerivedRegisterOperand::Immediate { .. } => {}
                            MultihartDerivedRegisterOperand::SymbolAddress { symbol, .. } => {
                                if symbol.is_empty() {
                                    return Err("derived symbol-address operand cannot be empty"
                                        .to_string());
                                }
                            }
                            MultihartDerivedRegisterOperand::InstructionStartPc {
                                location,
                                ..
                            } => {
                                if !nested_location_is_valid(location) {
                                    return Err(format!(
                                        "derived instruction-PC location ({}, {}) exceeds the plan",
                                        location.hart_id, location.sequence_slot
                                    ));
                                }
                            }
                        }
                    }
                    match expression.operation {
                        MultihartDerivedRegisterOperation::ReadInstructionStartPc => {
                            if !matches!(
                                expression.operands.as_slice(),
                                [MultihartDerivedRegisterOperand::InstructionStartPc { .. }]
                            ) {
                                return Err(
                                    "ReadInstructionStartPc requires one instruction-PC operand"
                                        .to_string(),
                                );
                            }
                        }
                        MultihartDerivedRegisterOperation::Move => {
                            if !matches!(
                                expression.operands.as_slice(),
                                [MultihartDerivedRegisterOperand::Register { .. }]
                            ) {
                                return Err("Move requires one register producer".to_string());
                            }
                        }
                        MultihartDerivedRegisterOperation::ShiftLeftLogical
                        | MultihartDerivedRegisterOperation::ShiftRightLogical => {
                            let [
                                MultihartDerivedRegisterOperand::Register { .. },
                                MultihartDerivedRegisterOperand::Immediate { value },
                            ] = expression.operands.as_slice()
                            else {
                                return Err(
                                    "derived logical shift requires register then immediate"
                                        .to_string(),
                                );
                            };
                            if *value >= u64::from(expression.width_bits) {
                                return Err(format!(
                                    "derived logical shift amount {value} exceeds XLEN {}",
                                    expression.width_bits
                                ));
                            }
                        }
                        MultihartDerivedRegisterOperation::Add
                        | MultihartDerivedRegisterOperation::Sub
                        | MultihartDerivedRegisterOperation::And
                        | MultihartDerivedRegisterOperation::Or => {
                            if !matches!(
                                expression.operands.first(),
                                Some(MultihartDerivedRegisterOperand::Register { .. })
                            ) || !matches!(
                                expression.operands.get(1),
                                Some(
                                    MultihartDerivedRegisterOperand::Register { .. }
                                        | MultihartDerivedRegisterOperand::Immediate { .. }
                                )
                            ) {
                                return Err(format!(
                                    "derived {:?} requires a register lhs and register/immediate rhs",
                                    expression.operation
                                ));
                            }
                        }
                    }
                    if witnesses.is_empty() {
                        return Err(format!(
                            "derived register x{destination} has no downstream evidence witness"
                        ));
                    }
                    for (witness_index, witness) in witnesses.iter().enumerate() {
                        if witnesses[..witness_index].contains(witness) {
                            return Err(format!(
                                "derived register x{destination} has a duplicate witness"
                            ));
                        }
                        let (location, witness_register) = match witness {
                            MultihartDerivedRegisterWitness::RegisterOperand {
                                location,
                                source_register,
                                ..
                            } => (location, *source_register),
                            MultihartDerivedRegisterWitness::MemoryLoad {
                                location,
                                address_register,
                                offset,
                                width_bytes,
                                protocol,
                                symbol,
                                symbol_addend,
                            } => {
                                if !(1..=31).contains(address_register)
                                    || !matches!(*width_bytes, 1 | 2 | 4 | 8)
                                    || *offset != 0
                                    || *symbol_addend < 0
                                    || symbol.is_empty()
                                    || protocol.family
                                        != MultihartComparisonProtocolFamily::ExactShared
                                {
                                    return Err(
                                        "derived memory-load witness has invalid scalar address, width, symbol, or protocol"
                                            .to_string(),
                                    );
                                }
                                let end = (*symbol_addend as u64)
                                    .checked_add(u64::from(*width_bytes))
                                    .ok_or("derived memory-load witness address overflows")?;
                                if !self.memory_objects.iter().any(|object| {
                                    object.object_id == *symbol
                                        && object.ownership == MultihartMemoryOwnership::Shared
                                        && object.readable
                                        && object.coherent
                                        && end <= object.size_bytes
                                }) {
                                    return Err(
                                        "derived memory-load witness is outside a readable coherent shared object"
                                            .to_string(),
                                    );
                                }
                                (location, *address_register)
                            }
                            MultihartDerivedRegisterWitness::MemoryStore {
                                location,
                                address_register,
                                value_register,
                                width_bytes,
                                operand_role,
                                ..
                            } => {
                                if !(1..=31).contains(address_register)
                                    || !(1..=31).contains(value_register)
                                {
                                    return Err("derived memory witness names an invalid register"
                                        .to_string());
                                }
                                if !matches!(*width_bytes, 1 | 2 | 4 | 8 | 16) {
                                    return Err(format!(
                                        "derived memory witness has invalid width {width_bytes}"
                                    ));
                                }
                                (
                                    location,
                                    match operand_role {
                                        MultihartDerivedMemoryOperandRole::Address => {
                                            *address_register
                                        }
                                        MultihartDerivedMemoryOperandRole::Value => *value_register,
                                    },
                                )
                            }
                            MultihartDerivedRegisterWitness::CsrWrite {
                                location,
                                csr,
                                source_register,
                            } => {
                                if csr.is_empty() {
                                    return Err(
                                        "derived CSR witness has an empty CSR identity".to_string()
                                    );
                                }
                                (location, *source_register)
                            }
                            MultihartDerivedRegisterWitness::TargetOperand {
                                location,
                                register,
                                ..
                            } => (location, *register),
                            MultihartDerivedRegisterWitness::ImplicitLinkWrite { location } => {
                                if expression.operation
                                    != MultihartDerivedRegisterOperation::ReadInstructionStartPc
                                {
                                    return Err(format!(
                                        "derived x{destination} implicit-link witness requires ReadInstructionStartPc"
                                    ));
                                }
                                let Some(MultihartDerivedRegisterOperand::InstructionStartPc {
                                    location: pc_location,
                                    addend,
                                }) = expression.operands.first()
                                else {
                                    return Err(format!(
                                        "derived x{destination} implicit-link witness requires one instruction-PC operand"
                                    ));
                                };
                                if location != &effect.location || pc_location != location {
                                    return Err(format!(
                                        "derived x{destination} implicit-link witness must name its own effect location"
                                    ));
                                }
                                if !matches!(*addend, 2 | 4) {
                                    return Err(format!(
                                        "derived x{destination} implicit-link witness has invalid instruction length {addend}"
                                    ));
                                }
                                // The destination is the implicit architectural
                                // link write; use it only for the scoped
                                // destination check below, not as downstream
                                // operand evidence.
                                (location, destination)
                            }
                        };
                        if !(1..=31).contains(&witness_register) {
                            return Err(format!(
                                "derived witness names invalid source x{witness_register}"
                            ));
                        }
                        if witness_register != destination {
                            return Err(format!(
                                "derived x{destination} witness consumes x{witness_register}"
                            ));
                        }
                        if !nested_location_is_valid(location) {
                            return Err(format!(
                                "derived witness location ({}, {}) exceeds the plan",
                                location.hart_id, location.sequence_slot
                            ));
                        }
                    }
                    if let MultihartDerivedRegisterSemantic::PageTableEntry {
                        physical_address_shift,
                        flags,
                    } = semantic
                    {
                        if *physical_address_shift != 2 {
                            return Err(format!(
                                "RISC-V PTE derived effect requires physical-address shift 2, got {physical_address_shift}"
                            ));
                        }
                        if *flags >= 1024 {
                            return Err(format!(
                                "RISC-V PTE flags {flags:#x} exceed the low ten flag bits"
                            ));
                        }
                        if expression.operation != MultihartDerivedRegisterOperation::Or
                            || !matches!(
                                expression.operands.last(),
                                Some(MultihartDerivedRegisterOperand::Immediate { value })
                                    if value == flags
                            )
                        {
                            return Err(
                                "PTE semantic requires a terminal OR of the exact declared flags"
                                    .to_string(),
                            );
                        }
                    }
                }
            }
            if !comparison_effect_destinations
                .insert((effect.location, effect.destination_register))
            {
                return Err(format!(
                    "duplicate comparison effect for ({}, {}, {:?}, {}) destination {:?}",
                    effect.location.hart_id,
                    effect.location.sequence_slot,
                    effect.location.phase,
                    effect.location.traceable_ordinal,
                    effect.destination_register
                ));
            }
        }
        let comparison_effects_by_destination = self
            .comparison_effects
            .iter()
            .map(|effect| ((effect.location, effect.destination_register), effect))
            .collect::<BTreeMap<_, _>>();
        let phase_rank = |phase: MultihartSequenceEffectPhase| match phase {
            MultihartSequenceEffectPhase::Pre => 0u8,
            MultihartSequenceEffectPhase::Target => 1,
            MultihartSequenceEffectPhase::Post => 2,
        };
        let location_precedes =
            |producer: MultihartComparisonEffectLocation,
             consumer: MultihartComparisonEffectLocation| {
                producer.hart_id == consumer.hart_id
                    && producer.sequence_slot == consumer.sequence_slot
                    && (phase_rank(producer.phase), producer.traceable_ordinal)
                        < (phase_rank(consumer.phase), consumer.traceable_ordinal)
            };
        let protocol_exists = |protocol: MultihartComparisonProtocolReference| match protocol.family
        {
            MultihartComparisonProtocolFamily::ExactShared => false,
            MultihartComparisonProtocolFamily::LrSc => self
                .cross_hart_lr_sc_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::ActiveSatp => self
                .cross_hart_active_satp_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::ShadowStack => self
                .cross_hart_shadow_stack_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::LocalLrSc => self
                .local_lr_sc_retry_protocols
                .iter()
                .any(|record| record.instance_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CoupledTargetRendezvous => self
                .coupled_target_rendezvous
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::HotspotRendezvous => self
                .hotspot_rendezvous
                .iter()
                .any(|record| record.group_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartFence => self
                .cross_hart_fence_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartInstructionFetch => self
                .cross_hart_instruction_fetch_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartStackFrame => self
                .cross_hart_stack_frame_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartTableJump => self
                .cross_hart_table_jump_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartTranslationFence => self
                .cross_hart_translation_fence_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartNonTemporalHint => self
                .cross_hart_non_temporal_hint_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartCmo => self
                .cross_hart_cmo_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartVectorMemory => self
                .cross_hart_vector_memory_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
            MultihartComparisonProtocolFamily::CrossHartZawrs => self
                .cross_hart_zawrs_protocols
                .iter()
                .any(|record| record.pair_index == protocol.instance_index),
        };
        for effect in &self.comparison_effects {
            let MultihartComparisonEffect::DerivedRegister {
                expression,
                witnesses,
                ..
            } = &effect.effect
            else {
                continue;
            };
            let destination = effect
                .destination_register
                .expect("derived destination was validated above");
            for operand in &expression.operands {
                let MultihartDerivedRegisterOperand::Register { register, producer } = operand
                else {
                    continue;
                };
                let producer_effect = comparison_effects_by_destination
                    .get(&(*producer, Some(*register)))
                    .ok_or_else(|| {
                        format!(
                            "derived x{destination} references missing producer x{register} at ({}, {}, {:?}, {})",
                            producer.hart_id,
                            producer.sequence_slot,
                            producer.phase,
                            producer.traceable_ordinal
                        )
                    })?;
                if !matches!(
                    producer_effect.effect,
                    MultihartComparisonEffect::DeterministicRegister { .. }
                        | MultihartComparisonEffect::ComparableRegister
                        | MultihartComparisonEffect::RelocatedAddress { .. }
                        | MultihartComparisonEffect::DerivedRegister { .. }
                ) {
                    return Err(format!(
                        "derived x{destination} producer x{register} has no canonical value effect"
                    ));
                }
                if !location_precedes(*producer, effect.location) {
                    return Err(format!(
                        "derived x{destination} producer x{register} does not lexically precede its consumer"
                    ));
                }
            }
            for witness in witnesses {
                let witness_location = match witness {
                    MultihartDerivedRegisterWitness::RegisterOperand { location, .. }
                    | MultihartDerivedRegisterWitness::MemoryLoad { location, .. }
                    | MultihartDerivedRegisterWitness::MemoryStore { location, .. }
                    | MultihartDerivedRegisterWitness::CsrWrite { location, .. }
                    | MultihartDerivedRegisterWitness::TargetOperand { location, .. }
                    | MultihartDerivedRegisterWitness::ImplicitLinkWrite { location } => *location,
                };
                if !matches!(
                    witness,
                    MultihartDerivedRegisterWitness::ImplicitLinkWrite { .. }
                ) && !location_precedes(effect.location, witness_location)
                {
                    return Err(format!(
                        "derived x{destination} witness does not lexically follow its producer"
                    ));
                }
                match witness {
                    MultihartDerivedRegisterWitness::RegisterOperand {
                        location,
                        source_register,
                        source_operand_index,
                    } => {
                        let matching_consumer = self.comparison_effects.iter().any(|consumer| {
                            if consumer.location != *location {
                                return false;
                            }
                            let MultihartComparisonEffect::DerivedRegister {
                                expression: consumer_expression,
                                ..
                            } = &consumer.effect
                            else {
                                return false;
                            };
                            matches!(
                                consumer_expression
                                    .operands
                                    .get(usize::from(*source_operand_index)),
                                Some(MultihartDerivedRegisterOperand::Register {
                                    register,
                                    producer,
                                }) if register == source_register && producer == &effect.location
                            )
                        });
                        if !matching_consumer {
                            return Err(format!(
                                "derived x{destination} register witness does not resolve to a matching consumer operand"
                            ));
                        }
                    }
                    MultihartDerivedRegisterWitness::MemoryStore {
                        protocol,
                        memory_role,
                        ..
                    } => {
                        if !protocol_exists(*protocol) {
                            return Err(format!(
                                "derived x{destination} memory witness references missing {:?} protocol {}",
                                protocol.family, protocol.instance_index
                            ));
                        }
                        let role_matches_family = matches!(
                            (protocol.family, memory_role),
                            (
                                MultihartComparisonProtocolFamily::ExactShared,
                                MultihartDerivedMemoryRole::ExactSharedPayload
                            ) | (
                                MultihartComparisonProtocolFamily::ActiveSatp,
                                MultihartDerivedMemoryRole::PageTableEntry
                                    | MultihartDerivedMemoryRole::ActiveSatpLeafUpdate
                            ) | (
                                MultihartComparisonProtocolFamily::ShadowStack,
                                MultihartDerivedMemoryRole::PageTableEntry
                                    | MultihartDerivedMemoryRole::ShadowStackBackingObject
                            )
                        );
                        if !role_matches_family {
                            return Err(format!(
                                "derived x{destination} memory role {memory_role:?} does not match protocol family {:?}",
                                protocol.family
                            ));
                        }
                    }
                    MultihartDerivedRegisterWitness::MemoryLoad { protocol, .. } => {
                        if !protocol_exists(*protocol) {
                            return Err(format!(
                                "derived x{destination} memory-load witness references missing {:?} protocol {}",
                                protocol.family, protocol.instance_index
                            ));
                        }
                    }
                    MultihartDerivedRegisterWitness::CsrWrite { .. } => {}
                    MultihartDerivedRegisterWitness::TargetOperand { location, .. } => {
                        if location.phase != MultihartSequenceEffectPhase::Target {
                            return Err(format!(
                                "derived x{destination} target witness is not in the target phase"
                            ));
                        }
                    }
                    MultihartDerivedRegisterWitness::ImplicitLinkWrite { location } => {
                        if *location != effect.location {
                            return Err(format!(
                                "derived x{destination} implicit-link witness must name its producer location"
                            ));
                        }
                    }
                }
            }
        }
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
        // A coupled-target rendezvous is a finite countdown loop whose
        // generated shape is `li counter, budget; ...; addi counter, -1;
        // bnez counter, wait`.  Zero is not a bounded empty loop: the first
        // decrement wraps the counter to all ones and the branch remains
        // taken forever.  Validate the persisted rendezvous records here,
        // before a renderer/materializer can consume a stale replay plan.
        // Keep the endpoint and helper checks beside the budget check so a
        // duplicate record cannot make the address-consumer validator bind
        // to whichever entry happens to appear first.
        let valid_rendezvous_helpers = |helpers: &[u8; 4]| {
            helpers.iter().all(|register| (1..=31).contains(register))
                && helpers.iter().collect::<BTreeSet<_>>().len() == helpers.len()
        };
        let endpoint_is_protected = |hart_id: u32, slot: usize| {
            self.protected_sequence_indices
                .get(hart_id as usize)
                .is_some_and(|slots| slots.contains(&slot))
        };
        let mut rendezvous_endpoints = BTreeSet::<(u32, usize)>::new();
        let mut coupled_rendezvous_pairs = BTreeSet::<usize>::new();
        for rendezvous in &self.coupled_target_rendezvous {
            let context = rendezvous.pair_index;
            if !coupled_rendezvous_pairs.insert(context) {
                return Err(format!(
                    "duplicate coupled-target rendezvous pair index {context}"
                ));
            }
            if rendezvous.poll_budget == 0 {
                return Err(format!(
                    "coupled-target rendezvous {context} has a zero poll budget"
                ));
            }
            if rendezvous.hart_a_id >= self.hart_count
                || rendezvous.hart_b_id >= self.hart_count
                || rendezvous.hart_a_id == rendezvous.hart_b_id
                || !slot_is_in_range(rendezvous.hart_a_id, rendezvous.hart_a_slot)
                || !slot_is_in_range(rendezvous.hart_b_id, rendezvous.hart_b_slot)
                || !endpoint_is_protected(rendezvous.hart_a_id, rendezvous.hart_a_slot)
                || !endpoint_is_protected(rendezvous.hart_b_id, rendezvous.hart_b_slot)
            {
                return Err(format!(
                    "coupled-target rendezvous {context} has an invalid or unprotected endpoint"
                ));
            }
            if !rendezvous_endpoints.insert((rendezvous.hart_a_id, rendezvous.hart_a_slot))
                || !rendezvous_endpoints.insert((rendezvous.hart_b_id, rendezvous.hart_b_slot))
            {
                return Err(format!(
                    "coupled-target rendezvous {context} reuses an endpoint"
                ));
            }
            if !valid_rendezvous_helpers(&rendezvous.hart_a_helper_registers)
                || !valid_rendezvous_helpers(&rendezvous.hart_b_helper_registers)
            {
                return Err(format!(
                    "coupled-target rendezvous {context} has invalid or aliased helper registers"
                ));
            }
            let Some(coupled) = self.coupled_slots.iter().find(|pair| {
                pair.hart_a_id == rendezvous.hart_a_id
                    && pair.hart_a_slot == rendezvous.hart_a_slot
                    && pair.hart_b_id == rendezvous.hart_b_id
                    && pair.hart_b_slot == rendezvous.hart_b_slot
            }) else {
                return Err(format!(
                    "coupled-target rendezvous {context} does not match a coupled target pair"
                ));
            };
            if !coupled.memory_addresses_related {
                return Err(format!(
                    "coupled-target rendezvous {context} requires a shared-address coupled pair"
                ));
            }
        }

        let mut hotspot_rendezvous_groups = BTreeSet::<usize>::new();
        for rendezvous in &self.hotspot_rendezvous {
            if rendezvous.poll_budget == 0 || rendezvous.target_epoch_count == 0 {
                return Err(format!(
                    "hotspot rendezvous {} has a zero poll or epoch budget",
                    rendezvous.group_index
                ));
            }
            if !hotspot_rendezvous_groups.insert(rendezvous.group_index) {
                return Err(format!(
                    "duplicate hotspot rendezvous group index {}",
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
            for member in &rendezvous.members {
                if member.hart_id >= self.hart_count
                    || !slot_is_in_range(member.hart_id, member.slot)
                    || !endpoint_is_protected(member.hart_id, member.slot)
                {
                    return Err(format!(
                        "hotspot rendezvous {} has an invalid or unprotected member endpoint",
                        rendezvous.group_index
                    ));
                }
                if !rendezvous_endpoints.insert((member.hart_id, member.slot)) {
                    return Err(format!(
                        "hotspot rendezvous {} reuses an endpoint",
                        rendezvous.group_index
                    ));
                }
                if !valid_rendezvous_helpers(&member.helper_registers) {
                    return Err(format!(
                        "hotspot rendezvous {} has invalid or aliased helper registers",
                        rendezvous.group_index
                    ));
                }
            }
        }

        // NTL is an architectural hint, so its only legal cross-hart
        // variation is the explicitly adjacent scalar access racing with the
        // peer scalar access.  Validate the persisted capsule metadata before
        // a replay renderer can attach a launch effect to an arbitrary store
        // or load.  The instruction-level validator checks the opcode and
        // exact prefix witness later; this plan-level pass catches stale
        // identity, endpoint, and progress metadata first.
        let mut ntl_pairs = BTreeSet::<usize>::new();
        for record in &self.cross_hart_non_temporal_hint_protocols {
            let context = record.pair_index;
            if !ntl_pairs.insert(context) {
                return Err(format!(
                    "duplicate cross-hart non-temporal hint pair index {context}"
                ));
            }
            if record.poll_budget == 0
                || record.hinted_hart_id >= self.hart_count
                || record.peer_hart_id >= self.hart_count
                || record.hinted_hart_id == record.peer_hart_id
                || !slot_is_in_range(record.hinted_hart_id, record.hint_slot)
                || !slot_is_in_range(record.hinted_hart_id, record.hinted_memory_slot)
                || !slot_is_in_range(record.peer_hart_id, record.peer_slot)
                || record.hinted_memory_slot
                    != record.hint_slot.checked_add(1).unwrap_or(usize::MAX)
                || record.original_typed_hint_opcode.is_empty()
                || record.original_typed_memory_opcode.is_empty()
                || record.original_typed_peer_opcode.is_empty()
                || !valid_rendezvous_helpers(&record.hinted_helper_registers)
                || !valid_rendezvous_helpers(&record.peer_helper_registers)
            {
                return Err(format!(
                    "cross-hart non-temporal hint pair {context} has invalid endpoint, adjacency, opcode, budget, or helper metadata"
                ));
            }
            let endpoint_triplet = [
                (record.hinted_hart_id, record.hint_slot),
                (record.hinted_hart_id, record.hinted_memory_slot),
                (record.peer_hart_id, record.peer_slot),
            ];
            if endpoint_triplet
                .iter()
                .any(|endpoint| !rendezvous_endpoints.insert(*endpoint))
            {
                return Err(format!(
                    "cross-hart non-temporal hint pair {context} reuses an endpoint"
                ));
            }
            let shared_endpoints = [
                (record.hinted_hart_id, record.hint_slot),
                (record.peer_hart_id, record.peer_slot),
            ];
            for endpoint in endpoint_triplet {
                let protected = endpoint_is_protected(endpoint.0, endpoint.1);
                let shared = self
                    .shared_sequence_indices(endpoint.0 as usize)
                    .contains(&endpoint.1);
                if !protected || (shared_endpoints.contains(&endpoint) && !shared) {
                    return Err(format!(
                        "cross-hart non-temporal hint pair {context} has an unprotected or unshared endpoint"
                    ));
                }
            }
        }

        // A fence capsule owns two concrete target slots and two distinct
        // naturally aligned words: the publisher's data object and its
        // publication flag.  Keep this identity contract at the plan layer
        // as well as in the instruction-level materializer.  Otherwise a
        // stale replay record can silently bind a bounded handshake to a
        // different pair, or make the renderer accept a zero-budget loop
        // whose counter wraps after its first decrement.
        let mut fence_pairs = BTreeSet::<usize>::new();
        for record in &self.cross_hart_fence_protocols {
            let context = record.pair_index;
            if !fence_pairs.insert(context) {
                return Err(format!("duplicate cross-hart fence pair index {context}"));
            }
            if record.poll_budget == 0
                || record.publisher_hart_id >= self.hart_count
                || record.observer_hart_id >= self.hart_count
                || record.publisher_hart_id == record.observer_hart_id
                || !slot_is_in_range(record.publisher_hart_id, record.fence_slot)
                || !slot_is_in_range(record.observer_hart_id, record.observer_slot)
                || record.data_address % 4 != 0
                || record.flag_address % 4 != 0
                || record.data_address == record.flag_address
                || record.data_address.checked_add(3).is_none()
                || record.flag_address.checked_add(3).is_none()
                || record.original_typed_fence_opcode.is_empty()
                || record.original_typed_observer_opcode.is_empty()
                || !valid_rendezvous_helpers(&record.publisher_helper_registers)
                || !valid_rendezvous_helpers(&record.observer_helper_registers)
            {
                return Err(format!(
                    "cross-hart fence pair {context} has invalid endpoint, address, opcode, budget, or helper metadata"
                ));
            }
            if !matches!(
                record.original_typed_fence_opcode.as_str(),
                "fence" | "fence.tso"
            ) {
                return Err(format!(
                    "cross-hart fence pair {context} names unsupported publisher opcode `{}`",
                    record.original_typed_fence_opcode
                ));
            }
            for endpoint in [
                (record.publisher_hart_id, record.fence_slot),
                (record.observer_hart_id, record.observer_slot),
            ] {
                if protected_slots.contains(&endpoint) {
                    return Err(format!(
                        "cross-hart fence pair {context} reuses a coupled or hotspot endpoint ({}, {})",
                        endpoint.0, endpoint.1
                    ));
                }
                if !endpoint_is_protected(endpoint.0, endpoint.1)
                    || !self
                        .shared_sequence_indices(endpoint.0 as usize)
                        .contains(&endpoint.1)
                {
                    return Err(format!(
                        "cross-hart fence pair {context} has an unprotected or unshared endpoint"
                    ));
                }
                if !rendezvous_endpoints.insert(endpoint) {
                    return Err(format!(
                        "cross-hart fence pair {context} reuses endpoint ({}, {})",
                        endpoint.0, endpoint.1
                    ));
                }
            }
        }

        // A table-jump capsule owns a shared, writable/executable JVT object
        // and a peer store that rewrites one XLEN-wide entry.  Keep the
        // persisted identity strict before a renderer can turn a stale record
        // into an instruction-fetch fault or an unmodelled dispatch target.
        // The instruction-level policy later proves the exact CSR/section and
        // relocation stream; this plan pass protects the endpoint and label
        // ownership contract shared by reducers and replay consumers.
        let mut table_jump_pairs = BTreeSet::<usize>::new();
        let mut table_jump_labels = BTreeSet::<String>::new();
        for record in &self.cross_hart_table_jump_protocols {
            let context = record.pair_index;
            if !table_jump_pairs.insert(context) {
                return Err(format!(
                    "duplicate cross-hart table-jump pair index {context}"
                ));
            }
            if record.scenario != CrossHartTableJumpScenario::PeerRewritesSelectedEntry
                || record.executor_hart_id >= self.hart_count
                || record.writer_hart_id >= self.hart_count
                || record.executor_hart_id == record.writer_hart_id
                || !slot_is_in_range(record.executor_hart_id, record.table_jump_slot)
                || !slot_is_in_range(record.writer_hart_id, record.writer_slot)
                || record.table_index > u16::from(u8::MAX)
                || !matches!(record.entry_width_bytes, 4 | 8)
                || record.writer_access_width_bytes != record.entry_width_bytes
                || record.poll_budget == 0
                || record.writer_base_register == 0
                || record.writer_data_register == 0
                || record.writer_base_register == record.writer_data_register
                || !valid_rendezvous_helpers(&record.executor_helper_registers)
                || !valid_rendezvous_helpers(&record.writer_helper_registers)
                || record
                    .executor_helper_registers
                    .iter()
                    .chain(record.writer_helper_registers.iter())
                    .any(|register| *register == 2)
                || record
                    .writer_helper_registers
                    .contains(&record.writer_base_register)
                || record
                    .writer_helper_registers
                    .contains(&record.writer_data_register)
                || (record.link_register != 0
                    && record
                        .executor_helper_registers
                        .contains(&record.link_register))
            {
                return Err(format!(
                    "cross-hart table-jump pair {context} has invalid endpoint, width, helper, link, or progress metadata"
                ));
            }
            let labels = [
                record.ready_label.as_str(),
                record.table_label.as_str(),
                record.table_entry_label.as_str(),
                record.initial_trampoline_label.as_str(),
                record.replacement_trampoline_label.as_str(),
                record.continuation_label.as_str(),
            ];
            if labels.iter().any(|label| label.is_empty())
                || !record.ready_label.starts_with(".Lriscv_cross_jvt_")
                || !record.table_label.starts_with(".Lriscv_cross_jvt_")
                || !record.table_entry_label.starts_with(".Lriscv_cross_jvt_")
                || !record
                    .initial_trampoline_label
                    .starts_with(".Lriscv_cross_jvt_")
                || !record
                    .replacement_trampoline_label
                    .starts_with(".Lriscv_cross_jvt_")
                || !record.continuation_label.starts_with(".Lriscv_jvt_target_")
                || labels
                    .iter()
                    .any(|label| !table_jump_labels.insert((*label).to_string()))
            {
                return Err(format!(
                    "cross-hart table-jump pair {context} has empty, malformed, or reused labels"
                ));
            }
            for endpoint in [
                (record.executor_hart_id, record.table_jump_slot),
                (record.writer_hart_id, record.writer_slot),
            ] {
                if protected_slots.contains(&endpoint) {
                    return Err(format!(
                        "cross-hart table-jump pair {context} reuses a coupled or hotspot endpoint ({}, {})",
                        endpoint.0, endpoint.1
                    ));
                }
                if !endpoint_is_protected(endpoint.0, endpoint.1)
                    || !self
                        .shared_sequence_indices(endpoint.0 as usize)
                        .contains(&endpoint.1)
                {
                    return Err(format!(
                        "cross-hart table-jump pair {context} has an unprotected or unshared endpoint"
                    ));
                }
                if !rendezvous_endpoints.insert(endpoint) {
                    return Err(format!(
                        "cross-hart table-jump pair {context} reuses endpoint ({}, {})",
                        endpoint.0, endpoint.1
                    ));
                }
            }
        }

        // Shadow-stack capsules execute against hart-private `ssp` state and
        // private backing pages.  Their launch words are still shared
        // protocol objects, so keep the endpoint/finite-progress metadata
        // strict while deliberately requiring no shared-memory bit for the
        // target slots themselves.  The policy-layer validator proves the
        // concrete CSR save/restore and page-table stream; this pass catches
        // stale serialized identities before a renderer can run it.
        let mut shadow_pairs = BTreeSet::<usize>::new();
        let mut shadow_labels = BTreeSet::<String>::new();
        for record in &self.cross_hart_shadow_stack_protocols {
            let context = record.pair_index;
            if !shadow_pairs.insert(context) {
                return Err(format!(
                    "duplicate cross-hart shadow-stack pair index {context}"
                ));
            }
            let xlen_word_bytes = match record.xlen_word_bytes {
                4 | 8 => record.xlen_word_bytes,
                _ => {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} has invalid XLEN word width {}",
                        record.xlen_word_bytes
                    ));
                }
            };
            let expected_translation = if xlen_word_bytes == 4 { "Sv32" } else { "Sv39" };
            let expected_alias = if xlen_word_bytes == 4 {
                1_u64 << 22
            } else {
                1_u64 << 30
            };
            if record.hart_a_id >= self.hart_count
                || record.hart_b_id >= self.hart_count
                || record.hart_a_id == record.hart_b_id
                || record.poll_budget == 0
                || record.shadow_stack_page_bytes != 4096
                || record.translation_mode != expected_translation
                || record.virtual_alias_offset_bytes != expected_alias
                || !record.active_supervisor_mode
                || !record.target_exceptions_resume_to_m_mode
            {
                return Err(format!(
                    "cross-hart shadow-stack pair {context} has invalid endpoint, page, translation, alias, or progress metadata"
                ));
            }
            let endpoint_ids = [
                (record.hart_a_id, record.hart_a_slot),
                (record.hart_b_id, record.hart_b_slot),
            ];
            if endpoint_ids
                .iter()
                .any(|endpoint| !slot_is_in_range(endpoint.0, endpoint.1))
            {
                return Err(format!(
                    "cross-hart shadow-stack pair {context} references a missing sequence"
                ));
            }
            for endpoint in endpoint_ids {
                if protected_slots.contains(&endpoint) {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} reuses a coupled or hotspot endpoint ({}, {})",
                        endpoint.0, endpoint.1
                    ));
                }
                if !endpoint_is_protected(endpoint.0, endpoint.1)
                    || !rendezvous_endpoints.insert(endpoint)
                {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} has an unprotected or reused endpoint"
                    ));
                }
            }

            let endpoint_metadata = [
                (
                    record.hart_a_original_typed_opcode.as_str(),
                    record.hart_a_access_width_bytes,
                    record.hart_a_stack_slot_label.as_str(),
                    record.hart_a_stack_top_label.as_str(),
                    record.hart_a_root_page_table_label.as_str(),
                    record.hart_a_intermediate_page_table_label.as_deref(),
                    record.hart_a_leaf_page_table_label.as_str(),
                    record.hart_a_rendezvous_helper_registers,
                    record.hart_a_state_helper_registers.as_slice(),
                    record.hart_a_companion_opcode.as_deref(),
                ),
                (
                    record.hart_b_original_typed_opcode.as_str(),
                    record.hart_b_access_width_bytes,
                    record.hart_b_stack_slot_label.as_str(),
                    record.hart_b_stack_top_label.as_str(),
                    record.hart_b_root_page_table_label.as_str(),
                    record.hart_b_intermediate_page_table_label.as_deref(),
                    record.hart_b_leaf_page_table_label.as_str(),
                    record.hart_b_rendezvous_helper_registers,
                    record.hart_b_state_helper_registers.as_slice(),
                    record.hart_b_companion_opcode.as_deref(),
                ),
            ];
            for (
                opcode,
                access_width,
                stack_slot_label,
                stack_top_label,
                root_page_table_label,
                intermediate_page_table_label,
                leaf_page_table_label,
                rendezvous_helpers,
                state_helpers,
                companion_opcode,
            ) in endpoint_metadata
            {
                let shape_valid = match record.scenario {
                    CrossHartShadowStackScenario::PrivatePushPopIsolation => {
                        matches!(
                            opcode,
                            "sspush"
                                | "sspush.x1"
                                | "sspush.x5"
                                | "sspopchk"
                                | "sspopchk.x1"
                                | "sspopchk.x5"
                                | "c.sspush"
                                | "c.sspopchk"
                        ) && access_width == u16::from(xlen_word_bytes)
                            && companion_opcode.is_some()
                    }
                    CrossHartShadowStackScenario::PrivateSspReadIsolation => {
                        opcode == "ssrdp" && access_width == 0 && companion_opcode.is_none()
                    }
                    CrossHartShadowStackScenario::PrivateAtomicSwapIsolation => {
                        matches!(
                            (opcode, access_width),
                            ("ssamoswap.w", 4) | ("ssamoswap.d", 8)
                        ) && companion_opcode.is_none()
                    }
                };
                if !shape_valid {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} has an invalid typed endpoint shape"
                    ));
                }
                let labels = [
                    stack_slot_label,
                    stack_top_label,
                    root_page_table_label,
                    leaf_page_table_label,
                ];
                if labels
                    .iter()
                    .chain(intermediate_page_table_label.iter())
                    .any(|label| {
                        label.is_empty()
                            || !label.starts_with(".Lriscv_shadow_")
                            || !shadow_labels.insert((*label).to_string())
                    })
                {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} has an empty, malformed, or reused private label"
                    ));
                }
                let helpers_valid = |helpers: &[u8]| {
                    helpers
                        .iter()
                        .all(|register| (1..=31).contains(register) && *register != 2)
                        && helpers.iter().collect::<BTreeSet<_>>().len() == helpers.len()
                };
                if !helpers_valid(&rendezvous_helpers)
                    || state_helpers.len() != 12
                    || !helpers_valid(state_helpers)
                    || state_helpers[..9]
                        .iter()
                        .any(|register| rendezvous_helpers.contains(register))
                    || state_helpers.contains(&rendezvous_helpers[3])
                    || state_helpers[9..].iter().any(|register| {
                        rendezvous_helpers.contains(register)
                            && !rendezvous_helpers[..3].contains(register)
                    })
                {
                    return Err(format!(
                        "cross-hart shadow-stack pair {context} has invalid or aliased private helpers"
                    ));
                }
            }
        }

        // Zcmp stack-frame capsules expose an implicit frame footprint.  The
        // target itself has no ordinary memory operand, so retain enough
        // arithmetic metadata here to reject a stale record whose peer byte
        // could no longer be tied to a saved-register slot.  The testcase
        // policy layer performs the final configured-memory-range and
        // concrete operand checks.
        let mut stack_pairs = BTreeSet::<usize>::new();
        for record in &self.cross_hart_stack_frame_protocols {
            let context = record.pair_index;
            if !stack_pairs.insert(context) {
                return Err(format!(
                    "duplicate cross-hart stack-frame pair index {context}"
                ));
            }
            if record.stack_hart_id >= self.hart_count
                || record.peer_hart_id >= self.hart_count
                || record.stack_hart_id == record.peer_hart_id
                || !slot_is_in_range(record.stack_hart_id, record.stack_slot)
                || !slot_is_in_range(record.peer_hart_id, record.peer_slot)
                || record.poll_budget == 0
                || !(1..=13).contains(&record.register_count)
                || !matches!(record.register_word_bytes, 4 | 8)
                || record.stack_adjustment == 0
                || record.stack_adjustment % 16 != 0
                || record.initial_stack_pointer % 16 != 0
                || record.active_byte_anchor_address % u64::from(record.register_word_bytes) != 0
                || !valid_rendezvous_helpers(&record.stack_helper_registers)
                || !valid_rendezvous_helpers(&record.peer_helper_registers)
                || record.stack_helper_registers.contains(&2)
                || record.peer_helper_registers.contains(&2)
                || record.original_typed_stack_opcode.is_empty()
                || record.original_typed_peer_opcode.is_empty()
            {
                return Err(format!(
                    "cross-hart stack-frame pair {context} has invalid endpoint, frame, opcode, budget, or helper metadata"
                ));
            }
            let (expected_operation, expected_opcode) = match record.scenario {
                CrossHartStackFrameScenario::PushWithPlainByteLoad => {
                    (StackFrameSequenceOperation::Push, "cm.push")
                }
                CrossHartStackFrameScenario::PopWithPlainByteStore => {
                    (StackFrameSequenceOperation::Pop, "cm.pop")
                }
            };
            if record.stack_operation != expected_operation
                || record.original_typed_stack_opcode != expected_opcode
            {
                return Err(format!(
                    "cross-hart stack-frame pair {context} operation/opcode does not match scenario"
                ));
            }
            let restored_bytes = u64::from(record.register_count)
                .checked_mul(u64::from(record.register_word_bytes))
                .ok_or_else(|| {
                    format!("cross-hart stack-frame pair {context} saved footprint overflowed")
                })?;
            if u64::from(record.stack_adjustment) < restored_bytes {
                return Err(format!(
                    "cross-hart stack-frame pair {context} adjustment is smaller than saved footprint"
                ));
            }
            let (Some(frame_start), Some(frame_end), Some(active_start)) = (
                match expected_operation {
                    StackFrameSequenceOperation::Push => record
                        .initial_stack_pointer
                        .checked_sub(u64::from(record.stack_adjustment)),
                    StackFrameSequenceOperation::Pop => Some(record.initial_stack_pointer),
                    StackFrameSequenceOperation::PopReturn => None,
                },
                match expected_operation {
                    StackFrameSequenceOperation::Push => Some(record.initial_stack_pointer),
                    StackFrameSequenceOperation::Pop => record
                        .initial_stack_pointer
                        .checked_add(u64::from(record.stack_adjustment)),
                    StackFrameSequenceOperation::PopReturn => None,
                },
                match expected_operation {
                    StackFrameSequenceOperation::Push => {
                        record.initial_stack_pointer.checked_sub(restored_bytes)
                    }
                    StackFrameSequenceOperation::Pop => record
                        .initial_stack_pointer
                        .checked_add(u64::from(record.stack_adjustment))
                        .and_then(|end| end.checked_sub(restored_bytes)),
                    StackFrameSequenceOperation::PopReturn => None,
                },
            ) else {
                return Err(format!(
                    "cross-hart stack-frame pair {context} frame arithmetic overflowed"
                ));
            };
            let active_end = active_start
                .checked_add(restored_bytes.saturating_sub(1))
                .ok_or_else(|| {
                    format!("cross-hart stack-frame pair {context} active footprint overflowed")
                })?;
            if active_start != record.active_byte_anchor_address
                || active_start < frame_start
                || active_end >= frame_end
            {
                return Err(format!(
                    "cross-hart stack-frame pair {context} active anchor is outside its implicit frame"
                ));
            }
            for endpoint in [
                (record.stack_hart_id, record.stack_slot),
                (record.peer_hart_id, record.peer_slot),
            ] {
                if protected_slots.contains(&endpoint)
                    || !endpoint_is_protected(endpoint.0, endpoint.1)
                    || !self
                        .shared_sequence_indices(endpoint.0 as usize)
                        .contains(&endpoint.1)
                    || !rendezvous_endpoints.insert(endpoint)
                {
                    return Err(format!(
                        "cross-hart stack-frame pair {context} has an unprotected, unshared, or reused endpoint"
                    ));
                }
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
        if let Some(record) = &self.fragment_plan {
            crate::fragments::validate_fragment_plan_record(record, self.hart_count)?;
            if self.generator_loops_are_bounded {
                return Err("sealed exact polls must not claim a finite countdown exit".to_string());
            }
        } else if !self.generator_loops_are_bounded {
            return Err("unbounded generator loops require a sealed fragment contract".to_string());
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
