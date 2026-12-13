//! Fragment descriptors and the program-level generation request.
//!
//! A descriptor says *what may be used*; the body length, opcode weights and
//! seed say *what is generated*. Nothing here is a boolean the caller may set
//! to declare a fragment deterministic: determinism is re-derived from the
//! emitted accesses by the validator.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};

use super::resource::{MemorySet, RegSet, ResourceCfg};
use super::rng::derive_subseed;
use riscv_instruction_schema::{
    AssemblySyntax, FloatingPointOperandFormat, ISABase, ImmediateKind, Instruction,
    InstructionResultContract, InstructionResultContractEvidence, InstructionResultDataflowStatus,
    InstructionResultDependency, InstructionResultRequirement, InstructionResultUniquenessClass,
    MemoryAccessKind, MemoryConcurrencyClass, OperandKind, OperandUsage, RegisterBank,
};
use riscv_instruction_types::{FragmentInterleaving, FragmentKind, FragmentSharedAccess, XLen};

use crate::catalog_audit::{
    ControlFlowClassification, checked_in_instruction_catalog, classify_control_flow,
};
use crate::march_util::{InstructionBase, lookup_instruction_metadata};

/// Finite, exactly representable binary32 inputs admitted by the bounded
/// GPR-to-F bit-move capsule. The values are positive and leave ample room
/// for the exact sign-injection operation used by that slot.
pub(crate) const FP_GPR_MOVE_INPUTS: [u32; 4] =
    [0x3fc0_0000, 0x4020_0000, 0x4050_0000, 0x4090_0000];

/// Nonzero word values admitted for the request-gated S14 AMOSWAP replacement
/// operand. Each fits one LI pseudo instruction, preserving the fixed AMO and
/// readback topology while selecting deterministic data from the isolated RNG.
pub(crate) const S14_AMO_REPLACEMENT_INPUTS: [u64; 5] = [1, 3, 7, 15, 31];

/// Largest seed-plus-one AMOSWAP replacement produced by S14's typed ADDI
/// operand producer. The seed and result both fit a single ordinary
/// immediate-domain value on RV32 and RV64.
pub(crate) const S14_AMO_PRODUCER_SEED_LIMIT: u64 = 2047;

/// How the composer may place a fragment's private bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutPolicy {
    /// Keep the fragment's private bytes in the window it was planned for.
    Fixed,
    /// The composer may exchange the two harts' private windows for this
    /// fragment, so the same logical accesses land on the other hart's bytes.
    Exchangeable,
}

/// Random stream scheme used to rebuild this descriptor.
///
/// Missing values in old persisted requests/descriptors intentionally select
/// `LegacyV1`; older isolated versions remain available for exact replay,
/// while newly constructed requests select the current version.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentRngScheme {
    #[default]
    LegacyV1,
    /// Stable isolated slot streams used by existing persisted V2 programs.
    /// Keep this scheme unchanged so those programs remain replayable.
    IsolatedV2,
    /// Isolated slot streams used by requests created before boundary-biased
    /// immediate operands were added. Keep this version unchanged for replay.
    IsolatedV3,
    /// Isolated slot streams with V3 behavior plus boundary-biased immediate
    /// operands in randomized integer ALU slots. Kept separate so persisted
    /// V3 descriptors retain byte-for-byte replay.
    IsolatedV4,
    /// Isolated slot streams with V4 behavior plus additional physical GPR
    /// alias/WAW diversity in randomized dataflow chains. Kept separate so
    /// persisted V4 descriptors retain byte-for-byte replay.
    IsolatedV5,
    /// Isolated slot streams with V5 behavior plus the forwarding-guard
    /// private store/loadback dataflow. Kept separate so persisted V5
    /// descriptors retain byte-for-byte replay.
    IsolatedV6,
    /// Isolated slot streams with V6 behavior plus a terminal FP target
    /// producer/consumer chain. Kept separate so persisted V6 descriptors
    /// retain byte-for-byte replay.
    IsolatedV7,
    /// Isolated slot streams with V7 behavior plus guest-produced CMO block
    /// payloads. Kept separate so persisted V7 descriptors retain exact
    /// replay.
    IsolatedV8,
    /// Isolated slot streams with V8 behavior plus a request-gated fflags
    /// write/readback/consumer chain. Kept separate so persisted V8
    /// descriptors retain exact replay.
    IsolatedV9,
    /// Isolated slot streams with V9 behavior plus a consumer for the
    /// post-join peer-word observation in S06 `false-sharing`. Kept separate
    /// so persisted V9 descriptors retain exact replay.
    IsolatedV10,
    /// Isolated slot streams with V10 behavior plus the bounded GPR/FPR
    /// bit-move chain in `fp-rounding`. Kept separate so persisted V10
    /// descriptors retain exact replay.
    IsolatedV11,
    /// Isolated slot streams with V11 behavior plus a complete vector-result
    /// consumer in `vector-frozen`. Earlier descriptors retain exact replay.
    IsolatedV12,
    /// Isolated slot streams with V12 behavior plus the S01 post-JOIN
    /// whole-word read consumer. Earlier descriptors retain exact replay.
    IsolatedV13,
    /// Isolated slot streams with V13 behavior plus the request-gated
    /// FP-private-memory-GPR round trip. Earlier descriptors retain exact
    /// replay.
    IsolatedV14,
    /// Isolated slot streams with V14 behavior plus a complete vector
    /// register/private-memory round trip. Earlier descriptors retain exact
    /// replay.
    IsolatedV15,
    /// Isolated slot streams with V15 behavior plus the S16 producer-to-CAS
    /// compare/replacement chain. Earlier descriptors retain exact replay.
    IsolatedV16,
    /// Isolated slot streams with V16 behavior plus the request-gated S12
    /// PPO13 zero-fold operation. Earlier descriptors retain exact replay.
    IsolatedV17,
    /// Isolated slot streams with V17 behavior plus randomized INIT payloads
    /// reserved for the S18 leaf-PTE translation update. This scheme is kept
    /// for exact replay; the actual translation-page ALU producer is enabled
    /// by V20 below.
    IsolatedV18,
    /// Isolated streams with V18 behavior plus the request-constrained
    /// S13/PPO12 ordinary-GPR producer and constant fold. Earlier persisted
    /// descriptors retain their exact instruction streams.
    IsolatedV19,
    /// Isolated streams with all V18 behavior plus request-gated randomized
    /// ALU producers for S18 leaf-PTE backing-page contents. Earlier persisted
    /// descriptors retain their exact instruction streams.
    IsolatedV20,
    /// Isolated streams inheriting V20, including S18 translation payloads,
    /// plus request-gated S10/S11 dependency-chain producers. Earlier
    /// persisted descriptors retain their exact instruction streams.
    IsolatedV21,
    /// Isolated streams inheriting V21 behavior, plus sealed S17 validation
    /// of the producer -> randomized installed-code -> ordinary-consumer
    /// chain. The installed-code and synchronization protocol stays fixed.
    IsolatedV22,
    /// Isolated streams inheriting V22 behavior, plus a sealed B0 local-call
    /// capsule with one request-supported callee operation and caller-side
    /// result consumption. Earlier schemes retain exact replay.
    IsolatedV23,
    /// Isolated streams inheriting V23 behavior, plus the S19 expected-page-
    /// fault recovery consumer chain. Earlier schemes retain exact replay.
    IsolatedV24,
    /// Isolated streams inheriting V24 behavior plus the request-gated S14
    /// AMOSWAP replacement-operand domain. Earlier descriptors keep their
    /// fixed replacement value and exact instruction streams.
    IsolatedV25,
    /// Isolated streams inheriting V25 behavior plus the request-constrained
    /// S10 data-dependency zero-fold operation. Earlier descriptors retain
    /// the fixed XOR core.
    IsolatedV26,
    /// Isolated streams inheriting V26 behavior plus the CoRR S09 shared
    /// candidate-address selection. Earlier descriptors retain their exact
    /// fixed address streams.
    IsolatedV27,
    /// Isolated streams inheriting V27 behavior plus an LR/SC-only auxiliary
    /// BODY budget for work outside the protected retry/readback units.
    /// Earlier descriptors retain their original `body_length`-coupled stream.
    IsolatedV28,
    /// Isolated streams inheriting V28 behavior plus request-gated randomized
    /// FP target-to-GPR consumer spans and an observed zero-state readback in
    /// S21. Earlier persisted descriptors retain their exact instruction streams.
    IsolatedV29,
    /// Isolated streams inheriting V29 behavior plus an independently budgeted
    /// post-restore GPR consumer tail in the frozen-vector scene. Earlier
    /// persisted descriptors retain their exact instruction streams.
    IsolatedV30,
    /// Isolated streams inheriting V30 behavior plus a capability-gated B0
    /// local indirect-call capsule. Earlier descriptors retain exact replay.
    IsolatedV31,
    /// Isolated streams inheriting V31 behavior plus reproducible boundary-
    /// biased initialization of ordinary B1 private-memory footprints.
    /// Earlier descriptors retain their exact initialization and RNG streams.
    IsolatedV32,
    /// Isolated streams inheriting V32 behavior plus an S19 deterministic
    /// pre-fault GPR producer bound to the exact handler-preserved value.
    /// Earlier persisted descriptors retain their original -77 fault input.
    IsolatedV33,
    /// Isolated streams inheriting V33 behavior plus the certified S12/PPO13
    /// multi-operation address producer. Earlier persisted descriptors keep
    /// their original one-operation or fixed-XOR stream.
    IsolatedV34,
    /// Isolated streams inheriting V34 behavior plus the B0 forward-diamond
    /// MUST_NOT_RETIRE capsule. Earlier descriptors retain their exact BODY
    /// stream and do not acquire the new unreachable fixture.
    IsolatedV35,
    /// Isolated streams inheriting V35 behavior plus a request-gated VCSR alias
    /// write/readback chain in the frozen-vector scene. Earlier descriptors
    /// retain their exact instruction streams.
    IsolatedV36,
    /// Isolated streams inheriting V36 behavior plus instruction-library-backed
    /// producer/target/consumer operations in randomized B1 private-memory bodies.
    /// Earlier descriptors retain their exact instruction streams.
    IsolatedV37,
}

impl FragmentRngScheme {
    /// V3 behavior is cumulative: later isolated schemes keep its independent
    /// slot streams, diversified operation cycles and operand selection.
    pub(crate) fn uses_isolated_v3_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV3
                | Self::IsolatedV4
                | Self::IsolatedV5
                | Self::IsolatedV6
                | Self::IsolatedV7
                | Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the request opts into new physical-register alias choices.
    /// Older serialized random streams remain exact replays.
    pub(crate) fn uses_register_alias_diversification(self) -> bool {
        matches!(
            self,
            Self::IsolatedV5
                | Self::IsolatedV6
                | Self::IsolatedV7
                | Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor includes the cumulative V5 behavior: expanded
    /// private-memory targets, bounded store-merge addresses, and their
    /// corresponding evidence. New versions preserve this behavior unless
    /// they explicitly select a different slot contract.
    pub(crate) fn uses_isolated_v5_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV5
                | Self::IsolatedV6
                | Self::IsolatedV7
                | Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor includes the cumulative V6 forwarding-guard
    /// writeback chain. V7 and later inherit this behavior; V5 replay remains
    /// unchanged.
    pub(crate) fn uses_isolated_v6_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV6
                | Self::IsolatedV7
                | Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor includes cumulative behavior introduced in V7.
    /// V8 keeps V7 behavior; older isolated versions remain byte-for-byte
    /// replayable.
    pub(crate) fn uses_isolated_v7_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV7
                | Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into behavior introduced specifically in
    /// V8. Older persisted versions remain byte-for-byte replayable.
    pub(crate) fn uses_isolated_v8_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV8
                | Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the fflags writeback chain added in
    /// V9. Older persisted versions remain byte-for-byte replayable.
    pub(crate) fn uses_isolated_v9_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV9
                | Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the S06 peer-load consumer chain
    /// introduced in V10. Older persisted versions retain their exact streams.
    pub(crate) fn uses_isolated_v10_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV10
                | Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the GPR/FPR bit-move chain added in
    /// V11. Earlier persisted versions retain their exact streams.
    pub(crate) fn uses_isolated_v11_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV11
                | Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the complete vector-result consumer
    /// introduced specifically in V12. Earlier schemes retain exact streams.
    pub(crate) fn uses_isolated_v12_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV12
                | Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the S01 post-JOIN wide-read consumer
    /// introduced specifically in V13. Earlier schemes retain exact streams.
    pub(crate) fn uses_isolated_v13_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV13
                | Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether the descriptor opts into the FP/private-memory/GPR round trip
    /// introduced specifically in V14. Earlier persisted schemes retain their
    /// exact instruction streams.
    pub(crate) fn uses_isolated_v14_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV14
                | Self::IsolatedV15
                | Self::IsolatedV16
                | Self::IsolatedV17
                | Self::IsolatedV18
                | Self::IsolatedV19
                | Self::IsolatedV20
                | Self::IsolatedV21
                | Self::IsolatedV22
                | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether this descriptor opts into the V15 vector-register/private-memory
    /// round trip. Earlier persisted descriptors keep their exact stream.
    pub(crate) fn uses_isolated_v15_behavior(self) -> bool {
        matches!(
            self,
            Self::IsolatedV15 | Self::IsolatedV16 | Self::IsolatedV17 | Self::IsolatedV18 | Self::IsolatedV19 | Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37
        )
    }

    /// Whether this descriptor opts into the S16 randomized producer that
    /// computes the guaranteed CAS compare/replacement value. V17 inherits
    /// it, while earlier persisted descriptors keep their exact streams.
    pub(crate) fn uses_isolated_v16_behavior(self) -> bool {
        matches!(self, Self::IsolatedV16 | Self::IsolatedV17 | Self::IsolatedV18 | Self::IsolatedV19 | Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the S12 PPO13 zero-fold operation
    /// added in V17. Earlier persisted descriptors keep their exact stream.
    pub(crate) fn uses_isolated_v17_behavior(self) -> bool {
        matches!(self, Self::IsolatedV17 | Self::IsolatedV18 | Self::IsolatedV19 | Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into randomized S18 translation-page
    /// payload producers added in V18. Earlier schemes retain their exact
    /// instruction streams.
    pub(crate) fn uses_isolated_v18_behavior(self) -> bool {
        matches!(self, Self::IsolatedV18 | Self::IsolatedV19 | Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the request-constrained S13/PPO12
    /// ordinary-GPR producer and constant fold introduced in V19. V20 keeps
    /// its independent S18 behavior until the schemes are deliberately
    /// combined; earlier persisted descriptors retain exact replay.
    pub(crate) fn uses_isolated_v19_behavior(self) -> bool {
        matches!(self, Self::IsolatedV19)
    }

    /// Whether this descriptor inherits the S13/PPO12 behavior introduced in
    /// V19. Keep the exact-version helper above for replay or diagnostics that
    /// need to distinguish a V19 descriptor from a later descriptor; new
    /// isolated schemes must use this cumulative gate when they inherit the
    /// producer/fold contract.
    pub(crate) fn uses_isolated_v19_or_later_behavior(self) -> bool {
        matches!(self, Self::IsolatedV19 | Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the sealed S18 translation-page
    /// payload producer chain introduced in V20. Earlier descriptors retain
    /// their exact INIT instructions and mapped load values.
    pub(crate) fn uses_isolated_v20_behavior(self) -> bool {
        matches!(self, Self::IsolatedV20)
    }

    /// Whether this descriptor inherits the S18 payload behavior introduced
    /// in V20. The exact-version helper remains available for replay identity.
    pub(crate) fn uses_isolated_v20_or_later_behavior(self) -> bool {
        matches!(self, Self::IsolatedV20 | Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether the descriptor opts into request-gated S10/S11 ALU producers
    /// introduced in V21. Earlier persisted descriptors retain exact streams.
    pub(crate) fn uses_isolated_v21_behavior(self) -> bool {
        matches!(self, Self::IsolatedV21)
    }

    /// Whether the descriptor inherits V21's request-gated S10/S11 dataflow
    /// producers. The exact-version helper remains available to distinguish
    /// persisted V21 descriptors from later schemes.
    pub(crate) fn uses_isolated_v21_or_later_behavior(self) -> bool {
        matches!(self, Self::IsolatedV21 | Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether the descriptor opts into the V22 S17 installed-code dataflow
    /// verifier. Earlier descriptors retain their established code capsule
    /// behavior and are not reinterpreted under the new sealed contract.
    pub(crate) fn uses_isolated_v22_behavior(self) -> bool {
        matches!(self, Self::IsolatedV22)
    }

    /// Whether this descriptor inherits the V22 installed-code verifier.
    /// The exact-version helper above remains available for replay identity.
    pub(crate) fn uses_isolated_v22_or_later_behavior(self) -> bool {
        matches!(self, Self::IsolatedV22 | Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor carries the V23 B0 local-call capsule.
    /// V24 inherits this feature; earlier sealed register-chain replays stay
    /// unchanged.
    pub(crate) fn uses_isolated_v23_behavior(self) -> bool {
        matches!(self, Self::IsolatedV23 | Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the S19 recovery-consumer chain.
    /// Earlier persisted descriptors keep the original precise-fault capsule.
    pub(crate) fn uses_isolated_v24_behavior(self) -> bool {
        matches!(self, Self::IsolatedV24 | Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the S14 AMOSWAP replacement domain.
    /// Randomization-off and zero-budget requests still use the fixed value.
    pub(crate) fn uses_isolated_v25_behavior(self) -> bool {
        matches!(self, Self::IsolatedV25 | Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor inherits the S10 request-constrained zero-fold
    /// operation introduced by V26.
    pub(crate) fn uses_isolated_v26_or_later_behavior(self) -> bool {
        matches!(self, Self::IsolatedV26 | Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into S09's shared, bounded CoRR address
    /// choice. This is exact-version gated so all earlier persisted streams
    /// retain their original fixed address.
    pub(crate) fn uses_isolated_v27_behavior(self) -> bool {
        matches!(self, Self::IsolatedV27 | Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor inherits the independent S15 LR/SC auxiliary
    /// budget. V29 keeps the V28 budget while adding the S21 consumer slot.
    pub(crate) fn uses_isolated_v28_behavior(self) -> bool {
        matches!(self, Self::IsolatedV28 | Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor inherits randomized S21 FP target consumers
    /// and its ordinary GPR consumer. Earlier descriptors preserve exact replay.
    pub(crate) fn uses_isolated_v29_behavior(self) -> bool {
        matches!(self, Self::IsolatedV29 | Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the post-restore GPR consumer tail
    /// for the frozen-vector capsule. V30 is exact-version gated so V29
    /// descriptors preserve their one-operation stream.
    pub(crate) fn uses_isolated_v30_behavior(self) -> bool {
        matches!(self, Self::IsolatedV30 | Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the B0 local indirect-call capsule.
    /// Earlier persisted streams remain byte-for-byte unchanged.
    pub(crate) fn uses_isolated_v31_behavior(self) -> bool {
        matches!(self, Self::IsolatedV31 | Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor inherits B1's boundary-biased private-memory
    /// INIT payloads introduced by V32. Earlier persisted programs retain
    /// their zero-fill initialization.
    pub(crate) fn uses_isolated_v32_behavior(self) -> bool {
        matches!(self, Self::IsolatedV32 | Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into randomized S19 pre-fault producer
    /// values while retaining the precise skipped-load contract.
    pub(crate) fn uses_isolated_v33_behavior(self) -> bool {
        matches!(self, Self::IsolatedV33 | Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the certified S12/PPO13 multi-op
    /// address producer introduced in V34.
    pub(crate) fn uses_isolated_v34_behavior(self) -> bool {
        matches!(self, Self::IsolatedV34 | Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the B0 MUST_NOT_RETIRE fixture
    /// introduced in V35. Earlier persisted descriptors retain their exact BODY.
    pub(crate) fn uses_isolated_v35_behavior(self) -> bool {
        matches!(self, Self::IsolatedV35 | Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into the VCSR alias transfer capsule.
    /// V36 adds the first nonzero VCSR write/readback chain; earlier persisted
    /// schemes retain their exact vector-state prelude.
    pub(crate) fn uses_isolated_v36_behavior(self) -> bool {
        matches!(self, Self::IsolatedV36 | Self::IsolatedV37)
    }

    /// Whether this descriptor opts into typed instruction-library generation
    /// for the randomized B1 private-memory dataflow body. Earlier persisted
    /// streams retain their original hand-emitted instruction sequence.
    pub(crate) fn uses_isolated_v37_behavior(self) -> bool {
        matches!(self, Self::IsolatedV37)
    }
}

/// One fragment descriptor, created before the joint shuffle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentSpec {
    pub instance_id: u64,
    pub kind: FragmentKind,
    /// The concrete access shape this fragment uses. Resolved against
    /// [`super::kinds::variants_for_kind`]; an empty name selects the default,
    /// while an unknown name is rejected.
    pub variant: String,
    pub resources: ResourceCfg,
    pub body_length: usize,
    /// S15-only optional producer/prelude and post-readback consumer budget.
    /// Earlier serialized descriptors omit this field and default to zero.
    #[serde(default)]
    pub lrsc_auxiliary_body_budget: usize,
    /// S22-only per-instance budget for ordinary GPR consumers after vector
    /// state restoration. Missing historical descriptors default to zero.
    #[serde(default)]
    pub vector_frozen_gpr_consumer_body_budget: usize,
    pub opcode_weights: BTreeMap<String, f64>,
    /// Exact integer ALU opcode target assigned to this one scene instance.
    /// Repeated instances use the normal request-supported random domain.
    #[serde(default)]
    pub focused_alu_opcode: Option<String>,
    /// Exact ordinary AMO opcode target assigned to this sealed descriptor.
    /// Unlike a request-wide target, this is local to one candidate so other
    /// private-memory fragments do not accidentally claim the same coverage.
    #[serde(default)]
    pub focused_amo_opcode: Option<String>,
    /// Exact scalar load/store target assigned to one private-memory instance.
    #[serde(default)]
    pub focused_memory_opcode: Option<String>,
    /// Exact scalar FP arithmetic target assigned to an FP rounding fragment
    /// (`.h`, `.s`, `.d`, or `.q`). This remains local to one descriptor so
    /// unrelated FP scenes do not claim the same coverage.
    #[serde(default)]
    pub focused_fp_opcode: Option<String>,
    /// Exact catalog-supported integer-vector arithmetic target assigned to
    /// a frozen vector fragment (`.vi`, `.vv` or `.vx`).
    #[serde(default)]
    pub focused_vector_opcode: Option<String>,
    pub access_widths: Vec<u8>,
    /// Byte spacing this fragment uses between slots inside its window.
    pub stride_bytes: u32,
    /// Protocol round count for fragments that expand rounds.
    pub rounds: u32,
    pub layout_policy: LayoutPolicy,
    pub seed: u64,
    /// Versioned random stream derivation. Old manifests omit this field and
    /// therefore replay with the original salt-based SplitMix stream.
    #[serde(default)]
    pub rng_scheme: FragmentRngScheme,
    /// Exact base-I conditional branch target assigned to a closed REG branch
    /// scene. Appended with a default to preserve older serialized manifests.
    #[serde(default)]
    pub focused_branch_opcode: Option<String>,
}

/// Platform capabilities a fragment variant may require.
///
/// A fragment *kind* says which interleaving guarantee the fragment proves; a
/// *variant* says which concrete access shape establishes it. A shape may need
/// an instruction, a privilege level or a platform contract the run may not
/// have. The request carries what the run actually established, and a variant
/// whose requirement is absent is never selected, so the generator cannot emit
/// an access shape whose comparison would rest on an unchecked assumption.
///
/// Every field is a conjunction element: a variant requires the fields it sets
/// and ignores the rest, so a run with fewer capabilities simply gets fewer
/// shapes rather than a silently weakened comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentCapabilities {
    /// An access that is not naturally aligned and still completes normally,
    /// with full per-instruction byte effects the collector can attribute.
    pub misaligned_complete: bool,
    /// `lr`/`sc` with the bounded retry adapter, over an address the platform
    /// declares to have eventuality.
    pub lrsc: bool,
    /// Zacas `amocas` with a compare input that is guaranteed to match.
    pub atomic_cas: bool,
    /// The width a guaranteed-success `amocas` may use. Only consulted when
    /// `atomic_cas`.
    pub cas_width_bytes: u8,
    /// `fence.i` plus an explicitly bound writable, executable code slot and
    /// independently assembled version artifacts.
    pub code_patch: bool,
    /// `sfence.vma` plus a stable page-table window the fragment may write.
    pub translation: bool,
    /// A content-preserving `cbo.clean` or `cbo.flush` over a whole cache
    /// block the fragment owns.
    pub cache_block: bool,
    #[serde(default)]
    pub fp: bool,
    #[serde(default)]
    pub vector: bool,
    /// A sealed B0 register-chain capsule may use a statically bounded
    /// `jalr` call whose target is constructed from the local AUIPC PC and
    /// one fixed same-capsule label. This does not admit arbitrary indirect
    /// targets or general function pointers.
    #[serde(default)]
    pub local_indirect_call: bool,
    /// Admit the B0 fixed-trip-count loop capsule. This only enables its
    /// counter-protected, pure-GPR DATAFLOW body and its sealed LocalCFG/ELF
    /// relocation contract; it does not enable arbitrary loops or CFGs.
    #[serde(default)]
    pub fixed_bounded_loop: bool,
}

impl FragmentCapabilities {
    /// No optional capability: the generator emits only shapes that need
    /// nothing beyond base integer, naturally aligned memory, and the atomic
    /// widths the request already lists.
    pub const fn none() -> Self {
        Self {
            misaligned_complete: false,
            lrsc: false,
            atomic_cas: false,
            cas_width_bytes: 0,
            code_patch: false,
            translation: false,
            cache_block: false,
            fp: false,
            vector: false,
            local_indirect_call: false,
            fixed_bounded_loop: false,
        }
    }

    /// A guaranteed-success `amocas` at `width_bytes`.
    pub const fn with_cas(width_bytes: u8) -> Self {
        Self {
            atomic_cas: true,
            cas_width_bytes: width_bytes,
            ..Self::none()
        }
    }

    /// Whether every capability this value requires is present in `available`.
    /// A capability this value does not require is ignored.
    pub const fn is_satisfied_by(self, available: Self) -> bool {
        (!self.misaligned_complete || available.misaligned_complete)
            && (!self.lrsc || available.lrsc)
            && (!self.atomic_cas || available.atomic_cas)
            && (!self.code_patch || available.code_patch)
            && (!self.translation || available.translation)
            && (!self.cache_block || available.cache_block)
            && (!self.fp || available.fp)
            && (!self.vector || available.vector)
            && (!self.local_indirect_call || available.local_indirect_call)
            && (!self.fixed_bounded_loop || available.fixed_bounded_loop)
    }
}

/// Fixed iteration count for the B0 bounded-loop capsule. Kept as a source
/// contract constant so emission, structural validation, and Scene evidence
/// cannot silently drift to different bounds.
pub(super) const B0_BOUNDED_LOOP_TRIP_COUNT: usize = 3;

/// Exact maximum dynamic source-instruction count for the B0 loop BODY. The
/// counter initialization executes once; each trip executes the permitted
/// DATAFLOW sites, one protected decrement, and one protected branch.
pub(super) fn b0_bounded_loop_instruction_budget(dataflow_sites_per_trip: usize) -> Option<usize> {
    B0_BOUNDED_LOOP_TRIP_COUNT
        .checked_mul(dataflow_sites_per_trip.checked_add(2)?)?
        .checked_add(1)
}

/// The interleaving guarantee a fragment kind must prove.
pub fn interleaving_for_kind(kind: FragmentKind) -> FragmentInterleaving {
    match kind {
        FragmentKind::Reg | FragmentKind::PrivateMem => FragmentInterleaving::BytePrivate,
        FragmentKind::SharedRead => FragmentInterleaving::StableReadOnly,
        FragmentKind::StableUpdate => FragmentInterleaving::InvariantContent,
        FragmentKind::OrderedShared => FragmentInterleaving::ProtocolOrdered,
    }
}

impl FragmentSpec {
    /// Validate a caller-created descriptor before a builder can index its
    /// domains or initialize a register. The composer and manifest replay use
    /// the same admission contract as the public standalone builder.
    pub fn validate_for(&self, request: &FragmentProgramRequest) -> Result<(), String> {
        if self.rng_scheme != request.rng_scheme {
            return Err("descriptor RNG scheme differs from the bound request".into());
        }
        let randomization_off = request.randomization == FragmentRandomization::Off
            || request.body_length_range.max == 0;
        let s06_reduction_body_override = request
            .s06_false_sharing_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::OrderedShared
                    && self.variant == "false-sharing"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let owner_random_body_reduction_override = request
            .owner_random_body_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                let (kind, variant) = reduction.shape.binding();
                let expected_body_length = match reduction.shape {
                    // S12 changes only the post-Probe consumer budget. Keep
                    // the sampled descriptor budget for its fixed core.
                    OwnerRandomBodyReductionShape::S12Ppo13 => {
                        reduction.original_body_length
                    }
                    _ => reduction.body_length,
                };
                self.kind == kind
                    && self.variant == variant
                    && self.body_length == expected_body_length
            })
            .is_some();
        let shared_table_read_reduction_body_override = request
            .shared_table_read_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|_| {
                self.kind == FragmentKind::SharedRead
                    && self.variant == "shared-table-read"
                    && request.shared_table_read_reduction.is_some_and(|reduction| {
                        self.body_length == reduction.body_length
                    })
            })
            .is_some();
        let b1_address_late_reduction_body_override = request
            .b1_address_late_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                request.focus_dataflow_relation == Some(DataflowRelationGoal::AddressLate)
                    && self.kind == FragmentKind::PrivateMem
                    && self.variant == "private-memory-mix"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let b1_private_memory_mix_reduction_body_override = request
            .b1_private_memory_mix_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::PrivateMem
                    && self.variant == "private-memory-mix"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s07_known_image_reduction_body_override = request
            .s07_known_image_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::StableUpdate
                    && self.variant == "known-image-mirror"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s02_store_merge_reduction_body_override = request
            .s02_store_merge_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::PrivateMem
                    && self.variant == "store-merge"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s05_access_reduction_body_override = request
            .s05_access_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::PrivateMem
                    && self.variant == reduction.variant.as_str()
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s04_static_alias_reduction_body_override = request
            .s04_static_alias_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::OrderedShared
                    && self.variant == "static-va-alias"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s21_fp_rounding_reduction_body_override = request
            .s21_fp_rounding_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::OrderedShared
                    && self.variant == "fp-rounding"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let b3_runtime_init_consumer_reduction_override = request
            .b3_runtime_init_invariant_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::StableUpdate
                    && matches!(
                        self.variant.as_str(),
                        "runtime-init-invariant"
                            | "invariant-shared-update"
                            | "mixed-width-mirror"
                            | "same-value-echo"
                    )
                    && self.body_length == reduction.original_consumer_budget
            })
            .is_some();
        let s22_vector_frozen_consumer_reduction_override = request
            .s22_vector_frozen_consumer_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::OrderedShared
                    && self.variant == "vector-frozen"
                    && self.body_length == reduction.original_consumer_budget
                    && self.vector_frozen_gpr_consumer_body_budget == reduction.consumer_budget
            })
            .is_some();
        let s15_lrsc_retry_reduction_body_override = request
            .s15_lrsc_retry_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::PrivateMem
                    && self.variant == "lr-sc-retry"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        let s20_cmo_relation_reduction_body_override = request
            .s20_cmo_relation_reduction
            .filter(|reduction| reduction.owner_instance_id == self.instance_id)
            .filter(|reduction| {
                self.kind == FragmentKind::OrderedShared
                    && self.variant == "cmo-preserve"
                    && self.body_length == reduction.body_length
            })
            .is_some();
        if request
            .s06_false_sharing_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s06_reduction_body_override
        {
            return Err("S06 reduction override does not bind its designated false-sharing instance".into());
        }
        if request
            .owner_random_body_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !owner_random_body_reduction_override
        {
            return Err("owner-local BODY reduction override does not bind its designated supported scene instance".into());
        }
        if request
            .shared_table_read_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !shared_table_read_reduction_body_override
        {
            return Err("B2 reduction override does not bind its designated SharedRead/shared-table-read instance".into());
        }
        if request
            .b1_address_late_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !b1_address_late_reduction_body_override
        {
            return Err("B1 AddressLate reduction override does not bind its designated private-memory-mix instance".into());
        }
        if request
            .b1_private_memory_mix_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !b1_private_memory_mix_reduction_body_override
        {
            return Err("B1 private-memory-mix reduction override does not bind its designated instance".into());
        }
        if request
            .s07_known_image_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s07_known_image_reduction_body_override
        {
            return Err("S07 known-image reduction override does not bind its designated StableUpdate/known-image-mirror instance".into());
        }
        if request
            .s02_store_merge_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s02_store_merge_reduction_body_override
        {
            return Err("S02 reduction override does not bind its designated PrivateMem/store-merge instance".into());
        }
        if request
            .s05_access_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s05_access_reduction_body_override
        {
            return Err("S05 access reduction override does not bind its designated PrivateMem access instance".into());
        }
        if request
            .s04_static_alias_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s04_static_alias_reduction_body_override
        {
            return Err("S04 reduction override does not bind its designated OrderedShared/static-va-alias instance".into());
        }
        if request
            .s21_fp_rounding_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s21_fp_rounding_reduction_body_override
        {
            return Err("S21 FP-rounding reduction override does not bind its designated OrderedShared/fp-rounding instance".into());
        }
        if request
            .b3_runtime_init_invariant_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !b3_runtime_init_consumer_reduction_override
        {
            return Err("B3 reduction override does not bind its designated StableUpdate result-consumer chain".into());
        }
        if request
            .s22_vector_frozen_consumer_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s22_vector_frozen_consumer_reduction_override
        {
            return Err("S22 reduction override does not bind its designated OrderedShared/vector-frozen consumer tail".into());
        }
        if request
            .s15_lrsc_retry_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s15_lrsc_retry_reduction_body_override
        {
            return Err("S15 retry-unit reduction override does not bind its designated PrivateMem/lr-sc-retry instance".into());
        }
        if request
            .s20_cmo_relation_reduction
            .is_some_and(|reduction| reduction.owner_instance_id == self.instance_id)
            && !s20_cmo_relation_reduction_body_override
        {
            return Err("S20 reduction override does not bind its designated OrderedShared/cmo-preserve instance".into());
        }
        let expected_lrsc_auxiliary_body_budget =
            if self.rng_scheme.uses_isolated_v28_behavior()
                && !randomization_off
                && self.kind == FragmentKind::PrivateMem
                && (self.variant.is_empty() || self.variant == "lr-sc-retry")
            {
                request.lrsc_auxiliary_body_budget
            } else {
                0
            };
        let vector_gpr_consumer_tail_supported =
            request.supports_vector_frozen_gpr_consumer_tail(self);
        if (!randomization_off
            && !s06_reduction_body_override
            && !owner_random_body_reduction_override
            && !shared_table_read_reduction_body_override
            && !b1_address_late_reduction_body_override
            && !b1_private_memory_mix_reduction_body_override
            && !s07_known_image_reduction_body_override
            && !s02_store_merge_reduction_body_override
            && !s05_access_reduction_body_override
            && !s04_static_alias_reduction_body_override
            && !s21_fp_rounding_reduction_body_override
            && !s15_lrsc_retry_reduction_body_override
            && !s20_cmo_relation_reduction_body_override
            && !request.body_length_range.contains(self.body_length as u64))
            || (randomization_off && self.body_length != 0)
            || !request.rounds_range.contains(u64::from(self.rounds))
            || self.body_length > 256
            || self.lrsc_auxiliary_body_budget > 256
            || self.lrsc_auxiliary_body_budget != expected_lrsc_auxiliary_body_budget
            || self.vector_frozen_gpr_consumer_body_budget > 256
            || self.vector_frozen_gpr_consumer_body_budget
                > request.body_length_range.max as usize
            || self.vector_frozen_gpr_consumer_body_budget
                != if vector_gpr_consumer_tail_supported {
                    request
                        .s22_vector_frozen_consumer_reduction
                        .filter(|reduction| reduction.owner_instance_id == self.instance_id)
                        .map_or(self.body_length, |reduction| reduction.consumer_budget)
                } else {
                    0
                }
            || (self.vector_frozen_gpr_consumer_body_budget > 0
                && !vector_gpr_consumer_tail_supported)
            || self.rounds == 0
            || self.rounds > 4
        {
            return Err("descriptor body/round budgets are outside the request".into());
        }
        // The same domain also drives initialization and fixed-width shape
        // admission. Bind its complete order so standalone construction and
        // persisted manifest replay cannot sample different widths.
        if self.access_widths.is_empty() || self.access_widths != request.width_bytes_domain {
            return Err("descriptor access widths must match the bound request domain".into());
        }
        if !request.stride_bytes_domain.contains(&self.stride_bytes) {
            return Err("descriptor stride is outside the request".into());
        }
        if self.layout_policy == LayoutPolicy::Exchangeable && !request.exchange_private_windows {
            return Err(
                "descriptor exchanges private windows without request authorization".into(),
            );
        }
        if self.opcode_weights.iter().any(|(name, weight)| {
            !weight.is_finite() || *weight < 0.0 || !request.alu_ops.contains(name)
        }) {
            return Err("descriptor opcode weights must name admitted ALU operations".into());
        }
        match (&self.focused_alu_opcode, &request.focus_alu_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && request.supports_instruction(local)
                    && request.alu_ops.iter().any(|candidate| candidate == local)
                    && self.opcode_weights.get(local).copied().unwrap_or(1.0) > 0.0
                    && super::kinds::variant_has_alu_slot(
                        request,
                        self.kind,
                        &self.variant,
                        local,
                    ) => {}
            (None, _) => {}
            _ => {
                return Err("descriptor ALU target differs from its request or scene slot".into());
            }
        }
        match (&self.focused_amo_opcode, &request.focus_amo_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && self.kind == FragmentKind::PrivateMem
                    && self.variant == "private-memory-mix" => {}
            (None, _) => {}
            _ => return Err("descriptor AMO target differs from its request or scene slot".into()),
        }
        match (&self.focused_memory_opcode, &request.focus_memory_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && self.kind == FragmentKind::PrivateMem
                    && self.variant == "private-memory-mix" => {}
            (None, _) => {}
            _ => {
                return Err(
                    "descriptor memory target differs from its request or scene slot".into(),
                );
            }
        }
        match (&self.focused_fp_opcode, &request.focus_fp_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && self.kind == FragmentKind::OrderedShared
                    && self.variant == "fp-rounding" => {}
            (None, _) => {}
            _ => return Err("descriptor FP target differs from its request or scene slot".into()),
        }
        match (&self.focused_vector_opcode, &request.focus_vector_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && self.kind == FragmentKind::OrderedShared
                    && self.variant == "vector-frozen" => {}
            (None, _) => {}
            _ => {
                return Err(
                    "descriptor vector target differs from its request or scene slot".into(),
                );
            }
        }
        match (&self.focused_branch_opcode, &request.focus_branch_opcode) {
            (Some(local), Some(requested))
                if local == requested
                    && self.kind == FragmentKind::Reg
                    && matches!(
                        self.variant.as_str(),
                        "dependent-branch" | "forward-diamond"
                    ) => {}
            (None, _) => {}
            _ => {
                return Err(
                    "descriptor branch target differs from its request or closed REG branch slot"
                        .into(),
                );
            }
        }
        if request.alu_ops.iter().all(|operation| {
            self.opcode_weights
                .get(operation)
                .is_some_and(|weight| *weight == 0.0)
        }) {
            return Err("descriptor must retain a positive-weight ALU operation".into());
        }
        if !super::kinds::variant_shapes(self.kind)
            .iter()
            .any(|shape| self.variant.is_empty() || shape.name == self.variant)
        {
            return Err(format!(
                "unknown {} variant `{}`",
                self.kind.as_str(),
                self.variant
            ));
        }
        let resources = &self.resources;
        resources
            .validate_shape(2, super::DATA_SYMBOL, request.layout.total_size)
            .map_err(|error| error.to_string())?;
        let ordinary = request.writable_registers.union(&request.common_registers);
        for hart in 0..2 {
            let writable = resources
                .checked_writable(hart)
                .ok_or("descriptor resource vectors do not bind this hart")?;
            if !writable.difference(&ordinary).is_empty()
                || writable.intersects(&resources.readonly_regs[hart as usize])
                || resources.readonly_regs[hart as usize].intersects(&request.temp_registers)
                || writable.intersects(&request.temp_registers)
                || !resources.temp_regs[hart as usize]
                    .difference(&request.temp_registers)
                    .is_empty()
                || !request
                    .temp_registers
                    .difference(&resources.temp_regs[hart as usize])
                    .is_empty()
                || request
                    .registers
                    .ordinary()
                    .iter()
                    .any(|reg| !writable.contains(*reg))
                || resources.readonly_regs[hart as usize]
                    .iter()
                    .any(|reg| reg < 5 || reg > 31)
            {
                return Err(format!(
                    "descriptor hart {hart} violates permanent register ownership"
                ));
            }
        }
        let contains = |memory: &MemorySet, start: u64, size: u64| {
            start.checked_add(size).is_some_and(|end| {
                memory
                    .ranges
                    .iter()
                    .any(|range| range.start <= start && end <= range.end)
            })
        };
        for hart in 0..2 {
            let owner = if self.layout_policy == LayoutPolicy::Exchangeable {
                1 - hart
            } else {
                hart
            };
            let (start, size) = request.layout.private_region(owner);
            if !contains(&resources.private_mem[hart as usize], start, size)
                || resources.private_mem[hart as usize]
                    .ranges
                    .iter()
                    .any(|range| range.start < start || range.end > start.saturating_add(size))
            {
                return Err(
                    "descriptor private memory differs from its physical owner binding".into(),
                );
            }
        }
        if resources.private_mem[0].overlaps(&resources.private_mem[1])
            || !contains(
                &resources.shared_ro_mem,
                request.layout.shared_image_offset,
                request.layout.shared_image_size,
            )
            || resources.shared_ro_mem.ranges.iter().any(|range| {
                range.start < request.layout.shared_image_offset
                    || range.end
                        > request
                            .layout
                            .shared_image_offset
                            .saturating_add(request.layout.shared_image_size)
            })
            || resources.shared_rw_mem.ranges.iter().any(|range| {
                range.start < request.layout.shared_rw_base
                    || range.end
                        > request
                            .layout
                            .shared_rw_base
                            .saturating_add(request.layout.shared_rw_size)
            })
        {
            return Err(
                "descriptor data permissions cross a private/shared/control boundary".into(),
            );
        }
        Ok(())
    }

    pub fn shared_access(&self) -> FragmentSharedAccess {
        match self.kind {
            FragmentKind::Reg | FragmentKind::PrivateMem => FragmentSharedAccess::None,
            FragmentKind::SharedRead => FragmentSharedAccess::StableRead,
            FragmentKind::StableUpdate => FragmentSharedAccess::InvariantUpdate,
            FragmentKind::OrderedShared => FragmentSharedAccess::ClosedProtocol,
        }
    }

    pub fn interleaving(&self) -> FragmentInterleaving {
        interleaving_for_kind(self.kind)
    }
}

/// Inclusive integer range helper used by the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InclusiveRange {
    pub min: u64,
    pub max: u64,
}

/// Hard ceiling for coverage-target reconstruction attempts. Callers may
/// lower the default per request, but persisted requests can never make a
/// candidate loop unbounded.
pub const MAX_FRAGMENT_CANDIDATE_ATTEMPTS: u32 = 64;
pub const DEFAULT_FRAGMENT_COVERAGE_CANDIDATE_ATTEMPTS: u32 = 3;

fn default_fragment_coverage_candidate_attempts() -> u32 {
    DEFAULT_FRAGMENT_COVERAGE_CANDIDATE_ATTEMPTS
}

impl InclusiveRange {
    pub const fn new(min: u64, max: u64) -> Self {
        Self { min, max }
    }

    pub fn contains(&self, value: u64) -> bool {
        self.min <= value && value <= self.max
    }

    pub fn pick<R: rand::Rng>(&self, rng: &mut R) -> u64 {
        if self.max <= self.min {
            self.min
        } else {
            rng.random_range(self.min..=self.max)
        }
    }
}

/// Byte layout of the reusable data windows and disjoint one-shot flags.
///
/// All offsets belong to one bounded, symbol-relative object. Large offsets
/// use several legal `addi` steps rather than shrinking declared resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FragmentLayout {
    /// Stable shared image, read by `SHARED_READ`.
    pub shared_image_offset: u64,
    pub shared_image_size: u64,
    /// Per-hart private windows, `hart * private_stride + private_base`.
    pub private_base: u64,
    pub private_stride: u64,
    pub private_size: u64,
    /// Shared read/write area used by `STABLE_UPDATE` and `ORDERED_SHARED`.
    pub shared_rw_base: u64,
    pub shared_rw_size: u64,
    /// One-shot control words for closed protocols and full boundaries.
    pub control_base: u64,
    pub control_size: u64,
    pub total_size: u64,
}

impl FragmentLayout {
    /// Reusable data windows and a separate pool of 512 one-shot flags.
    pub fn dual_hart() -> Self {
        Self::for_harts(2, 128, 192, 512, 4096)
    }

    /// Whole reserved pages for Sv39 old/new data and a stable PTE window.
    pub fn system_dual_hart() -> Self {
        Self::for_harts(2, 4096, 4096, 12_288, 8192)
    }

    pub fn cross_page_dual_hart() -> Self {
        Self::for_harts(2, 4096, 8192, 512, 4096)
    }

    pub fn for_harts(
        hart_count: u32,
        shared_image_size: u64,
        private_size: u64,
        shared_rw_size: u64,
        control_size: u64,
    ) -> Self {
        let shared_image_offset = 0;
        let align = |size: u64, minimum, alignment| {
            size.max(minimum)
                .checked_next_multiple_of(alignment)
                .unwrap_or(u64::MAX)
        };
        let shared_image_size = align(shared_image_size, 8, 64);
        let private_base = shared_image_size;
        let private_stride = align(private_size, 8, 64);
        let shared_rw_size = align(shared_rw_size, 8, 64);
        let control_size = align(control_size, 8, 8);
        let shared_rw_base =
            private_base.saturating_add(private_stride.saturating_mul(u64::from(hart_count)));
        let control_base = shared_rw_base.saturating_add(shared_rw_size);
        let total_size = control_base.saturating_add(control_size);
        Self {
            shared_image_offset,
            shared_image_size,
            private_base,
            private_stride,
            private_size: private_stride,
            shared_rw_base,
            shared_rw_size,
            control_base,
            control_size,
            total_size,
        }
    }

    pub fn private_region(&self, hart: u32) -> (u64, u64) {
        let start = self
            .private_base
            .saturating_add(self.private_stride.saturating_mul(u64::from(hart)));
        (start, self.private_size)
    }

    pub fn shared_image_region(&self) -> (u64, u64) {
        (self.shared_image_offset, self.shared_image_size)
    }

    pub fn shared_rw_region(&self) -> (u64, u64) {
        (self.shared_rw_base, self.shared_rw_size)
    }

    pub fn control_region(&self) -> (u64, u64) {
        (self.control_base, self.control_size)
    }
}

/// The complete request for one multi-hart fragment program.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FragmentProgramRequest {
    pub xlen: XLen,
    /// Canonical names in the final ISA extension set used to assemble and run
    /// this program (for example `I`, `M`, `Zmmul`, `Zaamo`, `Zacas`, `Zicbom`,
    /// `F`, or `V`). This is architectural support only: PMA, privilege,
    /// observation and other execution facts remain in the separate fields
    /// below. The set is persisted so manifest replay can apply the same ISA
    /// admission checks as generation.
    #[serde(default)]
    pub enabled_extensions: BTreeSet<String>,
    pub hart_count: u32,
    pub layout: FragmentLayout,
    /// Desired number of complete fragments before budget-based packing stops.
    /// A request focus selects the first fragment; later fragments are sampled
    /// from the full supported domain. This is not an ISA allowlist.
    pub fragment_count: usize,
    /// Conservative upper bound for machine instructions in each generated
    /// hart ASM. The limit applies independently to every hart stream, and
    /// pseudo-instruction expansions are included. The engine subtracts its
    /// per-hart INIT stream budget before composing the paired-fragment body.
    #[serde(default = "default_max_instruction_count")]
    pub max_instruction_count: usize,
    /// Whether the composer may populate the existing scenario random slots.
    /// `Off` leaves every fixed scene instruction and protocol intact while
    /// assigning a zero operation budget to randomized slots. Missing values
    /// in older serialized requests default to `On`, preserving their prior
    /// generation behavior.
    #[serde(default)]
    pub randomization: FragmentRandomization,
    /// Per-kind weight. A kind with zero weight is never selected.
    pub kind_weights: BTreeMap<String, f64>,
    /// Inclusive randomized-slot operation budget per fragment. A `0..=0`
    /// range emits no budgeted slot operations; the fragment's fixed scenario
    /// and protocol instructions still execute.
    pub body_length_range: InclusiveRange,
    /// Maximum deterministic composer candidates tried for one selected
    /// coverage target. The no-progress bound below may stop earlier.
    #[serde(default = "default_fragment_coverage_candidate_attempts")]
    pub coverage_target_candidate_attempt_limit: u32,
    /// Maximum consecutive rejected candidates for one selected target. This
    /// is positive and cannot exceed the overall candidate-attempt limit.
    #[serde(default = "default_fragment_coverage_candidate_attempts")]
    pub coverage_target_no_progress_limit: u32,
    /// Optional total attempts for strict multi-opcode target construction.
    /// None preserves the historical target-count-derived bound (8..=64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_target_candidate_attempt_limit: Option<u32>,
    /// Optional consecutive no-progress limit for strict target construction.
    /// None uses the effective total attempt bound, preserving legacy replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_target_no_progress_limit: Option<u32>,
    /// Serde-compatible, reducer-only override for one active S06 instance.
    /// Normal generation always leaves this unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s06_false_sharing_reduction: Option<S06FalseSharingReductionOverride>,
    /// Reducer-only override for one B0 register-chain, B4 snapshot, S08
    /// warm-handoff, or S11 control-dependency RandomBody stream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_random_body_reduction: Option<OwnerRandomBodyReductionOverride>,
    /// Reducer-only override for shortening complete B2 shared-table
    /// read/consumer iterations in exactly one SharedRead instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_table_read_reduction: Option<SharedTableReadReductionOverride>,
    /// Serde-compatible, reducer-only override for complete optional tail
    /// access units in one focused B1 `PRIVATE_MEM::private-memory-mix`
    /// AddressLate instance. INIT keeps the original plan while only the
    /// emitted RandomBody access-unit prefix is shortened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b1_address_late_reduction: Option<B1AddressLateReductionOverride>,
    /// Reducer-only override for a positive prefix of one unfocused B1
    /// `PrivateMem/private-memory-mix` instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b1_private_memory_mix_reduction: Option<B1PrivateMemoryMixReductionOverride>,
    /// Serde-compatible, reducer-only override for complete optional tail
    /// iterations in one S07 `StableUpdate/known-image-mirror` instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s07_known_image_reduction: Option<S07KnownImageReductionOverride>,
    /// Reducer-only override for removing complete optional paired S02 merge
    /// iterations from one `PrivateMem/store-merge` instance. The original
    /// iteration count preserves its initialized address envelope while the
    /// selected body length emits only the retained paired prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s02_store_merge_reduction: Option<S02StoreMergeReductionOverride>,
    /// Serde-compatible reducer-only override for complete paired BODY
    /// iterations in one S05 `PrivateMem/split-access` or
    /// `PrivateMem/cross-page-access` instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s05_access_reduction: Option<S05AccessReductionOverride>,
    /// Reducer-only override for a positive prefix of one S04 static VA-alias
    /// instance; the request-wide budget and alias mapping remain fixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s04_static_alias_reduction: Option<S04StaticAliasReductionOverride>,
    /// Reducer-only override for retaining a positive prefix of FP arithmetic
    /// targets in one S21 `OrderedShared/fp-rounding` instance. The V29
    /// terminal target/conversion/GPR-consumer relation remains in that
    /// retained prefix; fixed FP/CSR setup and restoration are rebuilt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s21_fp_rounding_reduction: Option<S21FpRoundingReductionOverride>,
    /// Reducer-only override for the number of optional GPR consumers after
    /// one B3 shared-update core. It does not change that core's stable-update
    /// iteration count or any shared-memory event. The legacy field name is
    /// retained for serialized request compatibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b3_runtime_init_invariant_reduction: Option<B3RuntimeInitInvariantReductionOverride>,
    /// Reducer-only override for shortening one S22 vector-frozen instance's
    /// post-restore ordinary-GPR consumer tail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s22_vector_frozen_consumer_reduction: Option<S22VectorFrozenConsumerReductionOverride>,
    /// Reducer-only override for retaining a positive prefix of one S15
    /// instance's complete successful LR/SC plus same-word readback units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s15_lrsc_retry_reduction: Option<S15LrscRetryReductionOverride>,
    /// Reducer-only override for shortening the complete randomized S20
    /// cache-block update tail in one CMO-preservation instance. The request
    /// BODY range and every other instance retain their original budgets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s20_cmo_relation_reduction: Option<S20CmoRelationReductionOverride>,
    /// Independent S15 LR/SC prelude and post-readback consumer budget.
    /// Older serialized requests omit the field and retain their prior
    /// `body_length`-coupled behavior through the legacy RNG scheme.
    #[serde(default)]
    pub lrsc_auxiliary_body_budget: usize,
    /// Inclusive protocol round count for protocol fragments.
    pub rounds_range: InclusiveRange,
    /// Access widths the fragment generator may select for ordinary loads
    /// and stores.
    pub width_bytes_domain: Vec<u8>,
    /// Access widths available to atomic operations. Kept separate because a
    /// narrow atomic needs Zabha while an ordinary narrow access needs
    /// nothing. An empty domain means the configuration grants no atomic
    /// memory operation, so the generator uses only non-atomic updates.
    pub amo_width_bytes_domain: Vec<u8>,
    #[serde(default)]
    pub lrsc_width_bytes_domain: Vec<u8>,
    #[serde(default)]
    pub execution_profile: super::profile::FragmentExecutionProfile,
    /// Three-operand integer ALU mnemonics the configuration's extensions
    /// can execute. A configuration without M must not emit `mul` or `div`.
    pub alu_ops: Vec<String>,
    /// Byte spacings the fragment generator may select.
    pub stride_bytes_domain: Vec<u32>,
    /// Registers a fragment may write.
    pub writable_registers: RegSet,
    /// Registers both harts may use.
    pub common_registers: RegSet,
    /// Registers that must stay temporary.
    pub temp_registers: RegSet,
    /// Registers whose raw value is excluded from the comparison verdict.
    pub record_only_registers: RegSet,
    /// Swap the two harts' private windows at some boundary, so the same
    /// fragment configuration lands on the other hart's bytes.
    pub exchange_private_windows: bool,
    /// One-shot control words the program may allocate. Each occupies an
    /// eight-byte aligned slot inside the layout's control region.
    pub max_control_words: u32,
    /// The fixed register roles every fragment uses. They must be drawn from
    /// the caller's own ordinary and record-only intervals.
    pub registers: super::emitter::FragmentRegisters,
    /// Optional platform capabilities. A variant whose capability is absent is
    /// never selected, so the generator cannot emit an access shape the run
    /// did not establish a contract for.
    #[serde(default)]
    pub capabilities: FragmentCapabilities,
    /// A coverage slot may focus one concrete shape supported by this request.
    #[serde(default)]
    pub focus_variant: Option<String>,
    /// Optional persisted ALU coverage target. When paired with a focused shape
    /// that has a compatible certified ALU slot, composition places the exact
    /// mnemonic there; otherwise it uses `REG::register-chain`. It is checked
    /// against XLEN, enabled extensions and the request ALU domain.
    #[serde(default)]
    pub focus_alu_opcode: Option<String>,
    /// Optional exact, catalog-derived ordinary AMO target. The composer binds
    /// it to one private-memory mix instance and chooses its legal width.
    #[serde(default)]
    pub focus_amo_opcode: Option<String>,
    /// Optional exact catalog-derived scalar load/store target. Its width and
    /// direction are recovered from instruction metadata and bound to a
    /// private-memory mix slot.
    #[serde(default)]
    pub focus_memory_opcode: Option<String>,
    /// Optional exact catalog-supported FP arithmetic target. The composer
    /// binds it to the existing `ORDERED_SHARED::fp-rounding` operation point.
    #[serde(default)]
    pub focus_fp_opcode: Option<String>,
    /// Optional exact catalog-supported vector arithmetic target. The
    /// composer binds it to `ORDERED_SHARED::vector-frozen`.
    #[serde(default)]
    pub focus_vector_opcode: Option<String>,
    /// Optional relationship goal for one focused randomized fragment. This
    /// selects a shape without adding an ISA allowlist: register relations map
    /// to their REG shape, while AddressLate/DataLate map to
    /// PRIVATE_MEM::private-memory-mix and require a focused memory opcode.
    #[serde(default)]
    pub focus_dataflow_relation: Option<DataflowRelationGoal>,
    pub seed: u64,
    /// Random stream scheme for newly composed fragment bodies. Old serialized
    /// requests without this field retain legacy generation during replay;
    /// newly constructed requests use the current isolated version, while older explicit
    /// versions remain reconstructible.
    #[serde(default)]
    pub rng_scheme: FragmentRngScheme,
    /// Optional exact base-I conditional branch target. Only the closed local
    /// forward sites in REG::dependent-branch and REG::forward-diamond accept
    /// a target.
    #[serde(default)]
    pub focus_branch_opcode: Option<String>,
}

/// Random-slot compatibility mode for paired fragment generation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentRandomization {
    /// Emit the legacy fixed scene/protocol without adding slot operations.
    Off,
    /// Preserve the request's positive `body_length_range` behavior.
    #[default]
    On,
}

/// Narrow recomposition override used only by the S06 false-sharing reducer.
/// It changes one sealed `OrderedShared/false-sharing` instance without
/// changing the request-wide BODY range or any other instance's budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S06FalseSharingReductionOverride {
    pub owner_instance_id: u64,
    pub body_length: usize,
}

/// A scenario shape admitted by an owner-local BODY reducer. Keeping this as
/// a closed enum prevents it from silently rewriting a protected scenario
/// merely because it has a `body_length`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerRandomBodyReductionShape {
    RegisterChain,
    B4Roundtrip,
    S08WarmHandoff,
    S11ControlDependency,
    S12Ppo13,
    S14ControlAmo,
    S17CodePublish,
    S18LeafPte,
}

impl OwnerRandomBodyReductionShape {
    pub const fn binding(self) -> (FragmentKind, &'static str) {
        match self {
            Self::RegisterChain => (FragmentKind::Reg, "register-chain"),
            Self::B4Roundtrip => (FragmentKind::OrderedShared, "bidirectional-snapshot"),
            Self::S08WarmHandoff => (FragmentKind::OrderedShared, "warm-handoff"),
            Self::S11ControlDependency => {
                (FragmentKind::OrderedShared, "control-dependency-cycle")
            }
            Self::S12Ppo13 => (FragmentKind::OrderedShared, "ppo13"),
            Self::S14ControlAmo => (FragmentKind::OrderedShared, "control-amo"),
            Self::S17CodePublish => (FragmentKind::OrderedShared, "code-version-publish"),
            Self::S18LeafPte => (FragmentKind::OrderedShared, "leaf-pte-publish"),
        }
    }
}

/// Request-replayable override for reducing one ordinary randomized BODY.
/// INIT/protocol/restoration are rebuilt by the selected shape's normal
/// builder; the request-wide budget and all other selected instances remain
/// fixed. S12 interprets `body_length` as the post-Probe consumer budget while
/// preserving the owner's original descriptor budget and PPO13 core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerRandomBodyReductionOverride {
    pub owner_instance_id: u64,
    pub shape: OwnerRandomBodyReductionShape,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Per-instance B2 override. The original budget remains bound so replay can
/// rebuild the same table initialization, while `body_length` selects a
/// shorter prefix of complete shared-load/consumer units for one owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedTableReadReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow recomposition override used only by the B1 AddressLate reducer.
/// `original_body_length` preserves the original INIT footprint and address
/// plan; `body_length` selects the retained RandomBody access-unit prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct B1AddressLateReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow reducer-only override for shortening one ordinary
/// `PrivateMem/private-memory-mix` instance. The complete original access
/// plan remains the source of its INIT footprint; only a positive prefix of
/// whole mixed-memory BODY iterations is emitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct B1PrivateMemoryMixReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow recomposition override used only by the S07 known-image reducer.
/// INIT and the shared K image are reconstructed from the original request;
/// only the retained complete BODY iteration prefix changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S07KnownImageReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow per-instance override for complete optional S02 store-merge
/// iterations. INIT and the original bounded address domain stay fixed; only
/// the paired BODY iteration prefix is shortened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S02StoreMergeReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// The S05 access shape selected by a per-instance reduction override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum S05AccessReductionVariant {
    SplitAccess,
    CrossPageAccess,
}

impl S05AccessReductionVariant {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SplitAccess => "split-access",
            Self::CrossPageAccess => "cross-page-access",
        }
    }
}

/// Narrow recomposition override for complete paired S05 access iterations.
/// INIT keeps the original footprint and only the retained BODY prefix changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S05AccessReductionOverride {
    pub owner_instance_id: u64,
    pub variant: S05AccessReductionVariant,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow per-instance override used only by the S04 static VA-alias reducer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S04StaticAliasReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow recomposition override for a positive prefix of S21 FP targets.
/// The original descriptor length is recorded so replay can verify that this
/// is a strict same-instance reduction while the terminal consumer remains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S21FpRoundingReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow per-instance override for the recursive ordinary GPR consumer tail
/// in a B3 stable-update shape. At least one consumer remains; the original
/// stable-update BODY budget is preserved so all shared-image and AMO/load
/// events stay fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct B3RuntimeInitInvariantReductionOverride {
    pub owner_instance_id: u64,
    pub original_consumer_budget: usize,
    pub consumer_budget: usize,
}

/// Narrow per-instance override for the recursive GPR consumer tail after
/// S22 has restored vector state. The vector probe and its complete register
/// round-trip keep their original descriptor/body budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S22VectorFrozenConsumerReductionOverride {
    pub owner_instance_id: u64,
    pub original_consumer_budget: usize,
    pub consumer_budget: usize,
}

/// Narrow owner-local override for complete S15 reservation/readback units.
/// The surrounding randomized prelude, post-readback consumer, retry
/// semantics, and every other fragment keep their original budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S15LrscRetryReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

/// Narrow owner-local override for S20's complete CMO-block update/readback
/// iterations. INIT image, fixed CMO/fence/handoff/snapshot code, and all
/// non-owner fragment streams are reconstructed from the unchanged request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct S20CmoRelationReductionOverride {
    pub owner_instance_id: u64,
    pub original_body_length: usize,
    pub body_length: usize,
}

impl FragmentProgramRequest {
    /// A dual-hart request using the repository's standard register split:
    /// ordinary results in x8..x16, record-only temporaries in x17..x31.
    pub fn dual_hart(xlen: XLen, seed: u64) -> Self {
        let mut kind_weights = BTreeMap::new();
        for kind in FragmentKind::ALL {
            kind_weights.insert(kind.as_str().to_string(), 1.0);
        }
        let mut request = Self {
            xlen,
            enabled_extensions: BTreeSet::from(["I".to_string()]),
            hart_count: 2,
            layout: FragmentLayout::dual_hart(),
            // The composer considers a full variety-first candidate cycle and
            // fills only complete instances that fit the per-ASM instruction
            // and one-shot control budgets.
            // Start with at least one candidate for every implemented shape.
            // The final ISA/platform request filters this full catalog to its
            // supported domain, and the 400-instruction packer decides how
            // many complete instances fit in a concrete program.
            fragment_count: default_fragment_count(),
            max_instruction_count: default_max_instruction_count(),
            randomization: FragmentRandomization::On,
            kind_weights,
            // Allow compact focused shapes and longer random dataflow slots;
            // the composer prioritizes complete shape variety and enforces the
            // request's overall instruction budget.
            body_length_range: InclusiveRange::new(1, 16),
            coverage_target_candidate_attempt_limit:
                DEFAULT_FRAGMENT_COVERAGE_CANDIDATE_ATTEMPTS,
            coverage_target_no_progress_limit:
                DEFAULT_FRAGMENT_COVERAGE_CANDIDATE_ATTEMPTS,
            required_target_candidate_attempt_limit: None,
            required_target_no_progress_limit: None,
            s06_false_sharing_reduction: None,
            owner_random_body_reduction: None,
            shared_table_read_reduction: None,
            b1_address_late_reduction: None,
            b1_private_memory_mix_reduction: None,
            s07_known_image_reduction: None,
            s02_store_merge_reduction: None,
            s05_access_reduction: None,
            s04_static_alias_reduction: None,
            s21_fp_rounding_reduction: None,
            b3_runtime_init_invariant_reduction: None,
            s22_vector_frozen_consumer_reduction: None,
            s15_lrsc_retry_reduction: None,
            s20_cmo_relation_reduction: None,
            lrsc_auxiliary_body_budget: 16,
            rounds_range: InclusiveRange::new(1, 2),
            width_bytes_domain: if xlen == XLen::X64 {
                vec![1, 2, 4, 8]
            } else {
                vec![1, 2, 4]
            },
            // AMO legality needs both an enabled atomic extension and a
            // provider-pair PMA contract. The base request knows neither, so
            // it deliberately starts with an empty atomic domain.
            amo_width_bytes_domain: Vec::new(),
            lrsc_width_bytes_domain: Vec::new(),
            execution_profile: super::profile::FragmentExecutionProfile {
                interrupts_disabled: true,
                ..Default::default()
            },
            // Filled from the complete catalog-derived integer dataflow
            // domain below, just like extension-bound requests.
            alu_ops: Vec::new(),
            stride_bytes_domain: vec![8, 64, 128],
            writable_registers: RegSet::from_range(8, 16),
            common_registers: RegSet::from_range(8, 16),
            temp_registers: RegSet::from_range(17, 31).difference(&RegSet::from_numbers(&[
                super::emitter::FragmentRegisters::default().address,
            ])),
            record_only_registers: RegSet::from_range(17, 31),
            exchange_private_windows: false,
            max_control_words: 512,
            registers: super::emitter::FragmentRegisters::default(),
            capabilities: FragmentCapabilities::none(),
            focus_variant: None,
            focus_alu_opcode: None,
            focus_amo_opcode: None,
            focus_memory_opcode: None,
            focus_fp_opcode: None,
            focus_vector_opcode: None,
            focus_dataflow_relation: None,
            seed,
            rng_scheme: FragmentRngScheme::IsolatedV37,
            focus_branch_opcode: None,
        };
        request.alu_ops = all_integer_alu_operations(xlen)
            .into_iter()
            .filter(|operation| request.supports_instruction(operation))
            .map(|operation| (*operation).to_string())
            .collect();
        request
    }

    /// Construct a request whose integer instruction domain is derived from
    /// the final enabled ISA extensions. Platform capabilities remain closed:
    /// callers still bind PMA widths, execution profiles and observation
    /// contracts separately.
    pub fn dual_hart_for_extensions<I, S>(
        xlen: XLen,
        enabled_extensions: I,
        seed: u64,
    ) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut request = Self::dual_hart(xlen, seed);
        request.set_enabled_extensions(enabled_extensions)?;
        // ISA support alone does not establish that atomic accesses are
        // permitted by the selected PMA. Keep the domain empty until the
        // caller intersects extensions with platform widths.
        request.amo_width_bytes_domain.clear();
        request.lrsc_width_bytes_domain.clear();
        request.validate()?;
        Ok(request)
    }

    /// Bind the exact enabled extension set. Names are trimmed, validated as
    /// canonical ASCII identifiers and stored in sorted/deduplicated order.
    /// The ordinary integer dataflow domain is rebuilt from the checked-in
    /// instruction catalog for this exact XLEN/extension set. Atomic widths
    /// remain intersected with their existing platform/PMA domain because ISA
    /// support alone does not establish that an address permits an AMO.
    pub fn set_enabled_extensions<I, S>(&mut self, enabled_extensions: I) -> Result<(), String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut normalized = BTreeSet::new();
        for extension in enabled_extensions {
            let name = normalize_extension_name(extension.as_ref())?;
            normalized.insert(name);
        }
        // Callers commonly describe the implemented architecture using its
        // aggregate ISA letters (`G`, `A`, `M`, `V`, or `Q`) rather than
        // redundantly spelling every extension those letters imply. Resolve
        // unconditional catalog requirements here so extension admission,
        // instruction selection, and coverage all see the same effective
        // profile. This is dependency expansion from the checked-in ISA
        // catalog, not an instruction allow/deny list.
        let isa_base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        loop {
            let mut added_dependency = false;
            for extension in normalized.iter().cloned().collect::<Vec<_>>() {
                let metadata = crate::catalog_audit::checked_in_extension_catalog()
                    .extensions
                    .iter()
                    .find(|metadata| metadata.name.as_str() == extension)
                    .ok_or_else(|| format!("unknown ISA extension `{extension}`"))?;
                let Some(branches) = metadata.requirements.get(&isa_base) else {
                    continue;
                };
                // A single unconditional branch denotes an implication. For
                // alternative branches, retain the caller's exact choice and
                // let the validation below require that one complete branch
                // is explicitly represented.
                if let [branch] = branches.as_slice()
                    && branch.none_of.is_empty()
                {
                    for required in &branch.all_of {
                        added_dependency |= normalized.insert(required.as_str().to_string());
                    }
                }
            }
            if !added_dependency {
                break;
            }
        }
        if !normalized.contains("I") {
            return Err("sealed fragments require the RV32I/RV64I integer base".into());
        }
        let extension_catalog = crate::catalog_audit::checked_in_extension_catalog();
        for extension in &normalized {
            let metadata = extension_catalog
                .extensions
                .iter()
                .find(|metadata| metadata.name.as_str() == extension)
                .ok_or_else(|| format!("unknown ISA extension `{extension}`"))?;
            if !metadata.supported_bases.contains(&isa_base) {
                return Err(format!(
                    "ISA extension `{extension}` is unavailable for {isa_base}"
                ));
            }
            if let Some(branches) = metadata.requirements.get(&isa_base) {
                let satisfied = branches.iter().any(|branch| {
                    branch
                        .all_of
                        .iter()
                        .all(|required| normalized.contains(required.as_str()))
                        && branch
                            .none_of
                            .iter()
                            .all(|forbidden| !normalized.contains(forbidden.as_str()))
                });
                if !satisfied {
                    return Err(format!(
                        "ISA extension `{extension}` has unsatisfied dependencies or conflicts in {isa_base}"
                    ));
                }
            }
        }

        self.enabled_extensions = normalized;
        // Do not let the base constructor's seed examples become an accidental
        // mnemonic whitelist when callers later bind M/B or other extensions.
        // Enumerate every catalog-derived, ordinary GPR dataflow candidate
        // available under the final architectural profile.
        self.alu_ops = all_integer_alu_operations(self.xlen)
            .into_iter()
            .filter(|operation| self.supports_instruction(operation))
            .map(|operation| (*operation).to_string())
            .collect();
        let supported_request = self.clone();
        self.amo_width_bytes_domain
            .retain(|width| supported_request.supports_amo_width(*width));
        self.lrsc_width_bytes_domain
            .retain(|width| supported_request.supports_lrsc_width(*width));
        Ok(())
    }

    /// Builder form of [`Self::set_enabled_extensions`].
    pub fn with_enabled_extensions<I, S>(mut self, enabled_extensions: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.set_enabled_extensions(enabled_extensions)?;
        Ok(self)
    }

    /// Derive and expose the deterministic seed for one logical randomized
    /// slot. The tuple is intentionally explicit so manifests can record it
    /// and rebuild a slot without depending on emission order or Rust's
    /// process-randomized hashing.
    pub fn derive_slot_seed(
        &self,
        fragment_id: u64,
        hart_id: u32,
        slot_id: u64,
        attempt: u32,
    ) -> u64 {
        derive_subseed(self.seed, fragment_id, hart_id, slot_id, attempt)
    }

    /// Derive a stable candidate-attempt seed for a scheduled coverage target.
    /// `target_id` must be the stable identifier emitted by the coverage
    /// scheduler. FNV-1a is used as a fixed byte hash; `Hash`/`DefaultHasher`
    /// are deliberately avoided so persisted requests replay across process
    /// invocations and toolchain versions.
    pub fn derive_target_attempt_seed(
        &self,
        target_id: &str,
        selection_seed: u64,
        attempt: u32,
    ) -> u64 {
        let target_hash = target_id
            .bytes()
            .fold(0xCBF2_9CE4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
            });
        derive_subseed(self.seed, selection_seed, 0, target_hash, attempt)
    }

    /// Whether the request's XLEN and final enabled extension set support a
    /// concrete instruction, using the embedded Unified DB metadata.
    pub fn supports_instruction(&self, mnemonic: &str) -> bool {
        lookup_instruction_metadata(mnemonic)
            .is_some_and(|metadata| self.supports_instruction_metadata(metadata))
    }

    fn supports_instruction_metadata(
        &self,
        metadata: &crate::march_util::InstructionMetadata,
    ) -> bool {
        let mut supported = self.enabled_extensions.clone();
        // The legacy aggregate extensions include their ratified modular
        // components. These aliases are architectural equivalences, not
        // platform assumptions.
        if supported.contains("A") {
            supported.extend(["Zaamo".to_string(), "Zalrsc".to_string()]);
        }
        if supported.contains("M") {
            supported.insert("Zmmul".to_string());
        }
        if supported.contains("V") {
            // V guarantees at least the minimum vector length represented by
            // Zvl128b, which in turn satisfies smaller Zvl requirements.
            supported.extend([
                "Zvl32b".to_string(),
                "Zvl64b".to_string(),
                "Zvl128b".to_string(),
            ]);
        }
        if ["Zve32x", "Zve32f", "Zve64x", "Zve64f", "Zve64d"]
            .iter()
            .any(|extension| supported.contains(*extension))
        {
            supported.insert("Zvl32b".to_string());
        }
        metadata.is_supported_by_extensions(&supported, self.instruction_base())
    }

    fn instruction_base(&self) -> InstructionBase {
        match self.xlen {
            XLen::X32 => InstructionBase::RV32,
            XLen::X64 => InstructionBase::RV64,
        }
    }

    fn has_extension(&self, extension: &str) -> bool {
        self.enabled_extensions.contains(extension)
    }

    /// Whether the requested ordinary AMO width has an architectural
    /// instruction for this extension set. PMA permission must still be
    /// intersected by the caller.
    pub fn supports_amo_width(&self, width_bytes: u8) -> bool {
        let Some(suffix) = atomic_width_suffix(width_bytes, self.xlen) else {
            return false;
        };
        self.supports_instruction(&format!("amoadd.{suffix}"))
    }

    /// Whether the request supports both LR and SC at the given width.
    pub fn supports_lrsc_width(&self, width_bytes: u8) -> bool {
        let Some(suffix) = atomic_width_suffix(width_bytes, self.xlen) else {
            return false;
        };
        self.supports_instruction(&format!("lr.{suffix}"))
            && self.supports_instruction(&format!("sc.{suffix}"))
    }

    /// Whether this request can emit the selected handbook variant's fixed
    /// extension instructions. The normal code-path checker still validates
    /// every emitted instruction independently after construction.
    pub(crate) fn supports_variant_isa(&self, variant: &str, cas_width: u8) -> bool {
        let required: &[&str] = match variant {
            "lr-sc-retry" => &[],
            "guaranteed-cas" => &[],
            "code-version-publish" => &["fence.i"],
            "leaf-pte-publish" | "expected-page-fault" => &["sfence.vma"],
            "cmo-preserve" => &[],
            // Binary32 remains the fixed zero-budget capsule. Randomized
            // precision helpers are checked below only when that format has
            // a request-supported arithmetic candidate.
            "fp-rounding" => &["fcvt.w.s", "fcvt.wu.s", "fsw", "csrrwi"],
            "vector-frozen" => &[
                "vsetvli", "vsetivli", "vle32.v", "vadd.vi", "vmv.x.s", "vmv.v.i",
            ],
            _ => &[],
        };
        if !required
            .iter()
            .all(|mnemonic| self.supports_instruction(mnemonic))
        {
            return false;
        }
        if variant == "cmo-preserve"
            && !["cbo.clean", "cbo.flush"]
                .iter()
                .any(|mnemonic| self.supports_instruction(mnemonic))
        {
            return false;
        }
        if variant == "fp-rounding"
            && self
                .supported_fp_opcodes()
                .iter()
                .any(|operation| operation.ends_with(".d"))
            && !["fcvt.d.s", "fcvt.w.d", "fcvt.wu.d", "fsd"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
        {
            return false;
        }
        if variant == "fp-rounding"
            && self
                .supported_fp_opcodes()
                .iter()
                .any(|operation| operation.ends_with(".q"))
            && !["fcvt.q.s", "fcvt.w.q", "fcvt.wu.q", "fsq"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
        {
            return false;
        }
        match variant {
            "lr-sc-retry" => self
                .lrsc_width_bytes_domain
                .iter()
                .any(|width| self.supports_lrsc_width(*width)),
            "guaranteed-cas" => {
                let suffix = match (cas_width, self.xlen) {
                    (4, _) => "w",
                    (8, XLen::X64) => "d",
                    _ => return false,
                };
                self.supports_instruction(&format!("amocas.{suffix}"))
            }
            "control-amo" | "s14-control-amo" => self.supports_instruction("amoswap.w"),
            "vector-frozen" => {
                self.has_extension("V")
                    || ["Zve32x", "Zve32f", "Zve64x", "Zve64f", "Zve64d"]
                        .iter()
                        .any(|extension| self.has_extension(extension))
            }
            "static-va-alias" | "leaf-pte-publish" | "expected-page-fault" => {
                self.has_extension("S")
            }
            _ => true,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.hart_count != 2 {
            return Err("sealed paired fragments support exactly two harts".to_string());
        }
        if self.enabled_extensions.iter().any(|extension| {
            normalize_extension_name(extension).is_err()
                || normalize_extension_name(extension).is_ok_and(|name| name != *extension)
        }) {
            return Err("enabled ISA extension names must use canonical spelling".into());
        }
        if !self.enabled_extensions.contains("I") {
            return Err("sealed fragments require the RV32I/RV64I integer base".into());
        }
        if !self.execution_profile.admits_poll() {
            return Err("sealed polls require disabled asynchronous interrupts and no uncontrolled handler counter writes".into());
        }
        if !(1..=128).contains(&self.fragment_count)
            || !(1..=super::MAX_ASM_INSTRUCTIONS_PER_PROGRAM).contains(&self.max_instruction_count)
            || self.body_length_range.min > self.body_length_range.max
            || self.body_length_range.max > 256
            || self.lrsc_auxiliary_body_budget > 256
            || self.rounds_range.min == 0
            || self.rounds_range.min > self.rounds_range.max
            || self.rounds_range.max > 4
        {
            return Err("invalid fragment count, ASM instruction, body or round budget".into());
        }
        if !(1..=MAX_FRAGMENT_CANDIDATE_ATTEMPTS)
            .contains(&self.coverage_target_candidate_attempt_limit)
            || !(1..=self.coverage_target_candidate_attempt_limit)
                .contains(&self.coverage_target_no_progress_limit)
            || self
                .required_target_candidate_attempt_limit
                .is_some_and(|limit| !(1..=MAX_FRAGMENT_CANDIDATE_ATTEMPTS).contains(&limit))
            || self.required_target_no_progress_limit.is_some_and(|limit| {
                limit == 0
                    || limit
                        > self
                            .required_target_candidate_attempt_limit
                            .unwrap_or(MAX_FRAGMENT_CANDIDATE_ATTEMPTS)
            })
        {
            return Err(format!(
                "coverage-target candidate/no-progress limits must be positive and at most {MAX_FRAGMENT_CANDIDATE_ATTEMPTS}, with the no-progress limit not exceeding the attempt limit"
            ));
        }
        if self.s06_false_sharing_reduction.is_some()
            && self.b1_address_late_reduction.is_some()
        {
            return Err("a request cannot combine S06 and B1 per-instance reduction overrides".into());
        }
        if self.s07_known_image_reduction.is_some()
            && (self.s06_false_sharing_reduction.is_some()
                || self.b1_address_late_reduction.is_some()
                || self.s05_access_reduction.is_some())
        {
            return Err("a request cannot combine the S07 reduction override with another per-instance reduction override".into());
        }
        if self.s05_access_reduction.is_some()
            && (self.s06_false_sharing_reduction.is_some()
                || self.b1_address_late_reduction.is_some()
                || self.s21_fp_rounding_reduction.is_some())
        {
            return Err("a request cannot combine the S05 access reduction override with another per-instance reduction override".into());
        }
        if self.s21_fp_rounding_reduction.is_some()
            && (self.s06_false_sharing_reduction.is_some()
                || self.b1_address_late_reduction.is_some()
                || self.s07_known_image_reduction.is_some()
                || self.s05_access_reduction.is_some())
        {
            return Err("a request cannot combine the S21 FP-rounding reduction override with another per-instance reduction override".into());
        }
        if self.b3_runtime_init_invariant_reduction.is_some()
            && (self.s06_false_sharing_reduction.is_some()
                || self.b1_address_late_reduction.is_some()
                || self.s07_known_image_reduction.is_some()
                || self.s05_access_reduction.is_some()
                || self.s21_fp_rounding_reduction.is_some())
        {
            return Err("a request cannot combine the B3 consumer-chain reduction override with another per-instance reduction override".into());
        }
        if self.s22_vector_frozen_consumer_reduction.is_some()
            && (self.s06_false_sharing_reduction.is_some()
                || self.b1_address_late_reduction.is_some()
                || self.s07_known_image_reduction.is_some()
                || self.s05_access_reduction.is_some()
                || self.s21_fp_rounding_reduction.is_some()
                || self.b3_runtime_init_invariant_reduction.is_some())
        {
            return Err("a request cannot combine the S22 consumer-tail override with another per-instance reduction override".into());
        }
        let per_instance_reduction_override_count = [
            self.s06_false_sharing_reduction.is_some(),
            self.owner_random_body_reduction.is_some(),
            self.shared_table_read_reduction.is_some(),
            self.b1_address_late_reduction.is_some(),
            self.b1_private_memory_mix_reduction.is_some(),
            self.s07_known_image_reduction.is_some(),
            self.s02_store_merge_reduction.is_some(),
            self.s05_access_reduction.is_some(),
            self.s04_static_alias_reduction.is_some(),
            self.s21_fp_rounding_reduction.is_some(),
            self.b3_runtime_init_invariant_reduction.is_some(),
            self.s22_vector_frozen_consumer_reduction.is_some(),
            self.s15_lrsc_retry_reduction.is_some(),
            self.s20_cmo_relation_reduction.is_some(),
        ]
        .into_iter()
        .filter(|present| *present)
        .count();
        if per_instance_reduction_override_count > 1 {
            return Err("a request cannot combine multiple per-instance reduction overrides".into());
        }
        if let Some(reduction) = self.s06_false_sharing_reduction {
            if self.randomization != FragmentRandomization::On
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.body_length == 0
                || reduction.body_length > 256
                || reduction.body_length as u64 >= self.body_length_range.max
            {
                return Err("S06 false-sharing reduction override is outside its positive-budget request".into());
            }
        }
        if let Some(reduction) = self.owner_random_body_reduction {
            let (kind, variant) = reduction.shape.binding();
            let rng_supported = match reduction.shape {
                OwnerRandomBodyReductionShape::RegisterChain => {
                    self.rng_scheme.uses_isolated_v3_behavior()
                }
                OwnerRandomBodyReductionShape::B4Roundtrip
                | OwnerRandomBodyReductionShape::S08WarmHandoff => {
                    self.rng_scheme.uses_isolated_v35_behavior()
                }
                OwnerRandomBodyReductionShape::S11ControlDependency => {
                    self.rng_scheme.uses_isolated_v21_or_later_behavior()
                }
                OwnerRandomBodyReductionShape::S12Ppo13 => {
                    self.rng_scheme.uses_isolated_v34_behavior()
                }
                OwnerRandomBodyReductionShape::S14ControlAmo => {
                    self.rng_scheme.uses_isolated_v25_behavior()
                }
                OwnerRandomBodyReductionShape::S17CodePublish => {
                    self.rng_scheme.uses_isolated_v22_or_later_behavior()
                        && self.capabilities.code_patch
                }
                OwnerRandomBodyReductionShape::S18LeafPte => {
                    self.rng_scheme.uses_isolated_v20_or_later_behavior()
                        && self.capabilities.translation
                }
            };
            if self.randomization != FragmentRandomization::On
                || !rng_supported
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
                || self.focus_alu_opcode.is_some()
                || self.focus_amo_opcode.is_some()
                || self.focus_memory_opcode.is_some()
                || self.focus_fp_opcode.is_some()
                || self.focus_vector_opcode.is_some()
                || self.focus_branch_opcode.is_some()
                || self.focus_variant.is_some()
                || self.focus_dataflow_relation.is_some()
                || !self.kind_weights.contains_key(kind.as_str())
                || self.kind_weights.get(kind.as_str()).copied().unwrap_or_default() <= 0.0
                || variant.is_empty()
            {
                return Err("owner-local BODY reduction override is outside its positive unfocused request or supported RNG scheme".into());
            }
        }
        if let Some(reduction) = self.shared_table_read_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v3_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
                || self.focus_alu_opcode.is_some()
                || self.focus_amo_opcode.is_some()
                || self.focus_memory_opcode.is_some()
                || self.focus_fp_opcode.is_some()
                || self.focus_vector_opcode.is_some()
                || self.focus_branch_opcode.is_some()
                || self.focus_variant.is_some()
                || self.focus_dataflow_relation.is_some()
                || self
                    .kind_weights
                    .get(FragmentKind::SharedRead.as_str())
                    .copied()
                    .unwrap_or_default()
                    <= 0.0
            {
                return Err("B2 shared-table-read reduction override is outside its positive unfocused V3+ request".into());
            }
        }
        if let Some(reduction) = self.b1_address_late_reduction {
            if self.randomization != FragmentRandomization::On
                || self.focus_dataflow_relation != Some(DataflowRelationGoal::AddressLate)
                || self.focus_memory_opcode.is_none()
                || !self.rng_scheme.uses_isolated_v5_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("B1 AddressLate reduction override is outside its positive focused private-memory request".into());
            }
        }
        if let Some(reduction) = self.b1_private_memory_mix_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v3_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
                || self.focus_alu_opcode.is_some()
                || self.focus_amo_opcode.is_some()
                || self.focus_memory_opcode.is_some()
                || self.focus_fp_opcode.is_some()
                || self.focus_vector_opcode.is_some()
                || self.focus_branch_opcode.is_some()
                || self.focus_variant.is_some()
                || self.focus_dataflow_relation.is_some()
                || self.kind_weights.get(FragmentKind::PrivateMem.as_str()).copied().unwrap_or_default() <= 0.0
            {
                return Err("B1 private-memory-mix reduction override is outside its positive unfocused V3+ request".into());
            }
        }
        if let Some(reduction) = self.s07_known_image_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v7_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S07 known-image reduction override is outside its positive V7+ request".into());
            }
        }
        if let Some(reduction) = self.s02_store_merge_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v5_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S02 store-merge reduction override is outside its positive V5+ request".into());
            }
        }
        if let Some(reduction) = self.s05_access_reduction {
            if self.randomization != FragmentRandomization::On
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S05 access reduction override is outside its positive-budget request".into());
            }
        }
        if let Some(reduction) = self.s04_static_alias_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v3_behavior()
                || self.execution_profile.system.as_ref().and_then(|system| system.static_alias.as_ref()).is_none()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S04 static-alias reduction override is outside its positive V3+ mapped request".into());
            }
        }
        if let Some(reduction) = self.s21_fp_rounding_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v29_behavior()
                || !self.capabilities.fp
                || !self.execution_profile.admits_fp()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S21 FP-rounding reduction override is outside its positive V29 FP request".into());
            }
        }
        if let Some(reduction) = self.b3_runtime_init_invariant_reduction {
            if self.randomization != FragmentRandomization::On
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_consumer_budget <= 1
                || reduction.consumer_budget == 0
                || reduction.consumer_budget >= reduction.original_consumer_budget
                || reduction.original_consumer_budget > 256
                || reduction.original_consumer_budget as u64 > self.body_length_range.max
            {
                return Err("B3 consumer-chain reduction override is outside its positive-budget request".into());
            }
        }
        if let Some(reduction) = self.s22_vector_frozen_consumer_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v30_behavior()
                || !self.capabilities.vector
                || !self.execution_profile.admits_vector()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_consumer_budget <= 1
                || reduction.consumer_budget == 0
                || reduction.consumer_budget >= reduction.original_consumer_budget
                || reduction.original_consumer_budget > 256
                || reduction.original_consumer_budget as u64 > self.body_length_range.max
            {
                return Err("S22 consumer-tail reduction override is outside its positive V30 vector request".into());
            }
        }
        if let Some(reduction) = self.s15_lrsc_retry_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v28_behavior()
                || !self.capabilities.lrsc
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
                || (reduction.original_body_length as u64) < self.body_length_range.min
            {
                return Err("S15 retry-unit reduction override is outside its positive V28 LR/SC request".into());
            }
        }
        if let Some(reduction) = self.s20_cmo_relation_reduction {
            if self.randomization != FragmentRandomization::On
                || !self.rng_scheme.uses_isolated_v8_behavior()
                || self.body_length_range.max == 0
                || reduction.owner_instance_id >= self.fragment_count as u64
                || reduction.original_body_length <= 1
                || reduction.body_length == 0
                || reduction.body_length >= reduction.original_body_length
                || reduction.original_body_length > 256
                || reduction.original_body_length as u64 > self.body_length_range.max
            {
                return Err("S20 CMO relation reduction override is outside its positive V8+ request".into());
            }
        }
        if self.kind_weights.iter().any(|(name, weight)| {
            !weight.is_finite()
                || *weight < 0.0
                || !FragmentKind::ALL.iter().any(|kind| kind.as_str() == name)
        }) {
            return Err("kind weights must be finite, nonnegative and name a known kind".into());
        }
        if self
            .width_bytes_domain
            .iter()
            .chain(self.amo_width_bytes_domain.iter())
            .any(|width| !matches!(width, 1 | 2 | 4 | 8))
            || self
                .stride_bytes_domain
                .iter()
                .any(|stride| *stride == 0 || *stride > 512)
        {
            return Err("invalid memory width or stride domain".into());
        }
        for widths in [
            &self.width_bytes_domain,
            &self.amo_width_bytes_domain,
            &self.lrsc_width_bytes_domain,
        ] {
            if widths
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != widths.len()
            {
                return Err("memory width domains must not contain duplicate entries".into());
            }
        }
        let profile = &self.execution_profile;
        if (self.capabilities.lrsc
            && (!profile.admits_lrsc()
                || !self
                    .lrsc_width_bytes_domain
                    .iter()
                    .any(|width| self.supports_lrsc_width(*width))))
            || (self.capabilities.cache_block && !profile.admits_cmo())
            || (self.capabilities.fp && !profile.admits_fp())
            || (self.capabilities.vector && !profile.admits_vector())
            || (self.capabilities.misaligned_complete && !profile.architectural_byte_effects)
        {
            return Err(
                "the optional shape lacks its complete platform/observation contract".into(),
            );
        }
        if self
            .lrsc_width_bytes_domain
            .iter()
            .any(|width| !matches!(width, 4 | 8))
        {
            return Err("the constrained retry adapter supports only W/D LR/SC widths".into());
        }
        if self.capabilities.atomic_cas
            && (!matches!(self.capabilities.cas_width_bytes, 4 | 8)
                || (self.xlen == XLen::X32 && self.capabilities.cas_width_bytes != 4)
                || !self
                    .amo_width_bytes_domain
                    .contains(&self.capabilities.cas_width_bytes))
        {
            return Err("CAS must use one supported XLEN-sized register width".into());
        }
        if self.xlen == XLen::X32 && self.width_bytes_domain.contains(&8) {
            return Err("RV32 cannot use an eight-byte access width".to_string());
        }
        if self.xlen == XLen::X32 && self.amo_width_bytes_domain.contains(&8) {
            return Err("RV32 cannot use an eight-byte atomic access width".to_string());
        }
        if self.width_bytes_domain.is_empty() {
            return Err("the access width domain must be nonempty".to_string());
        }
        if self.alu_ops.is_empty() {
            return Err("the integer ALU domain must be nonempty".to_string());
        }
        let mut seen_alu_ops = BTreeSet::new();
        for operation in &self.alu_ops {
            if !seen_alu_ops.insert(operation) {
                return Err(format!("duplicate fragment ALU operation `{operation}`"));
            }
            if !all_integer_alu_operations(self.xlen)
                .iter()
                .any(|candidate| *candidate == operation.as_str())
            {
                return Err(format!("unsupported fragment ALU operation `{operation}`"));
            }
            if !self.supports_instruction(operation) {
                return Err(format!(
                    "fragment ALU operation `{operation}` is not supported by enabled extensions {:?}",
                    self.enabled_extensions
                ));
            }
        }
        for width in &self.amo_width_bytes_domain {
            if !self.supports_amo_width(*width) {
                return Err(format!(
                    "{width}-byte AMOs are not supported by enabled extensions {:?}",
                    self.enabled_extensions
                ));
            }
        }
        for width in &self.lrsc_width_bytes_domain {
            if !self.supports_lrsc_width(*width) {
                return Err(format!(
                    "{width}-byte LR/SC is not supported by enabled extensions {:?}",
                    self.enabled_extensions
                ));
            }
        }
        if self.stride_bytes_domain.is_empty() {
            return Err("the stride domain must be nonempty".to_string());
        }
        if self.layout.total_size == 0 || self.layout.total_size > 65_536 {
            return Err("the fragment object must fit the bounded 64 KiB address layout".into());
        }
        let layout = self.layout;
        let mut regions = vec![
            (layout.shared_image_offset, layout.shared_image_size),
            (layout.shared_rw_base, layout.shared_rw_size),
            (layout.control_base, layout.control_size),
        ];
        regions.extend((0..2).map(|hart| layout.private_region(hart)));
        for (index, (start, size)) in regions.iter().enumerate() {
            let end = start.checked_add(*size).ok_or("layout range overflow")?;
            if *size == 0 || *start % 8 != 0 || end > layout.total_size {
                return Err("unaligned, empty or out-of-bounds layout region".into());
            }
            for (other_start, other_size) in &regions[..index] {
                if *start < other_start + other_size && *other_start < end {
                    return Err("private, shared and one-shot control regions overlap".into());
                }
            }
        }
        if layout.private_stride < layout.private_size {
            return Err("per-hart private windows overlap".into());
        }
        if self.max_control_words == 0
            || u64::from(self.max_control_words) * 8 > layout.control_size
        {
            return Err("one-shot control budget exceeds its allocated region".into());
        }
        if self.layout.control_size == 0 || self.layout.control_size % 8 != 0 {
            return Err(format!(
                "the one-shot control region must be a nonzero multiple of eight bytes, found {}",
                self.layout.control_size
            ));
        }
        let writable = self
            .writable_registers
            .union(&self.common_registers)
            .difference(&self.record_only_registers);
        if self
            .writable_registers
            .iter()
            .chain(self.common_registers.iter())
            .chain(self.temp_registers.iter())
            .chain(self.record_only_registers.iter())
            .any(|register| register < 5 || register > 31)
        {
            return Err("register domains must exclude runtime-reserved and invalid GPRs".into());
        }
        if writable.is_empty() {
            return Err(
                "no ordinary writable register remains after the record-only split".to_string(),
            );
        }
        if !self
            .temp_registers
            .difference(&self.record_only_registers)
            .is_empty()
            || self.temp_registers.is_empty()
        {
            return Err(
                "temporary registers must stay inside the record-only register interval"
                    .to_string(),
            );
        }
        let roles = self.registers;
        if roles
            .ordinary()
            .into_iter()
            .chain(roles.temporaries())
            .chain(std::iter::once(roles.address))
            .any(|r| r < 5 || r > 31)
            || self.temp_registers.intersects(&self.common_registers)
        {
            return Err(
                "fragment roles may not use runtime-reserved registers or change TEMP identity"
                    .into(),
            );
        }
        for register in roles.ordinary() {
            if !self.writable_registers.contains(register)
                && !self.common_registers.contains(register)
            {
                return Err(format!(
                    "the fragment role register x{register} is outside the configured ordinary interval"
                ));
            }
            if self.record_only_registers.contains(register) {
                return Err(format!(
                    "the fragment role register x{register} must not be a record-only register"
                ));
            }
        }
        for register in roles.temporaries() {
            if !self.temp_registers.contains(register) {
                return Err(format!(
                    "the fragment temporary x{register} is outside the configured record-only interval"
                ));
            }
        }
        if !self.record_only_registers.contains(roles.address)
            || self.temp_registers.contains(roles.address)
            || self.writable_registers.contains(roles.address)
            || self.common_registers.contains(roles.address)
        {
            return Err(
                "the dedicated fragment address role must be record-only and separate from ordinary data and protocol TEMP".into(),
            );
        }
        if roles
            .ordinary()
            .into_iter()
            .chain(roles.temporaries())
            .chain(std::iter::once(roles.address))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != 8
        {
            return Err("the fragment register roles must be distinct".to_string());
        }
        let overlap = self.temp_registers.intersection(&self.writable_registers);
        if !overlap.is_empty() {
            return Err(format!(
                "temporary registers {:?} must not also be ordinary writable registers",
                overlap.iter().collect::<Vec<_>>()
            ));
        }
        super::kinds::system::validate_profile(self)?;
        let admitted = super::kinds::selectable_variants_for_request_unchecked(self);
        if admitted.is_empty() {
            return Err("no admitted fragment shape has a positive kind weight".into());
        }
        if self.focus_variant.as_ref().is_some_and(|focus| {
            !admitted
                .iter()
                .any(|(kind, shape)| format!("{}::{}", kind.as_str(), shape.name) == *focus)
        }) {
            return Err("the focused shape is outside the admitted execution domain".into());
        }
        if let Some(goal) = self.focus_dataflow_relation {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a dataflow relationship goal requires a positive randomized-slot budget"
                        .into(),
                );
            }
            let (target_kind, target_shape) = goal.required_shape();
            if !admitted
                .iter()
                .any(|(kind, shape)| *kind == target_kind && shape.name == target_shape)
            {
                return Err(format!(
                    "dataflow relationship goal {goal:?} requires an admitted {}::{target_shape} shape and sufficient body budget",
                    target_kind.as_str()
                ));
            }
            if goal == DataflowRelationGoal::WidthStateTransition
                && self.focus_variant.as_deref().is_some_and(|focus| {
                    focus != format!("{}::{target_shape}", target_kind.as_str())
                })
            {
                return Err(format!(
                    "width_state_transition requires focus_variant `{}::{target_shape}`; an explicit focus_variant for another shape cannot own the exact word-result target",
                    target_kind.as_str()
                ));
            }
            if self
                .focus_variant
                .as_ref()
                .is_some_and(|focus| focus != &format!("REG::{target_shape}"))
                && self.fragment_count < 2
            {
                return Err(
                    "the requested shape and dataflow relationship need at least two fragments"
                        .into(),
                );
            }
            match goal {
                DataflowRelationGoal::AddressLate => {
                    let Some(operation) = self.focus_memory_opcode.as_deref() else {
                        return Err(
                            "address_late requires a focused scalar load/store opcode so the dynamic address is consumed by a mandatory target"
                                .into(),
                        );
                    };
                    if self.scalar_memory_operation(operation).is_none() {
                        return Err(format!(
                            "address_late target `{operation}` is not a supported scalar memory opcode"
                        ));
                    }
                    for mnemonic in ["andi", "slli", "add"] {
                        if !self.supports_instruction(mnemonic) {
                            return Err(format!(
                                "address_late needs the supported ordinary address-chain instruction `{mnemonic}`"
                            ));
                        }
                    }
                }
                DataflowRelationGoal::DataLate => {
                    let Some(operation) = self.focus_memory_opcode.as_deref() else {
                        return Err(
                            "data_late requires a focused scalar store opcode so its produced value is consumed by a mandatory target"
                                .into(),
                        );
                    };
                    if !self
                        .scalar_memory_operation(operation)
                        .is_some_and(|(_, is_store, _)| is_store)
                    {
                        return Err(format!(
                            "data_late target `{operation}` must be a request-supported scalar store"
                        ));
                    }
                    if !self.alu_ops.iter().any(|mnemonic| {
                        self.supports_instruction(mnemonic)
                            && matches!(
                                integer_alu_shape(mnemonic, self.xlen),
                                Some(
                                    IntegerAluShape::Binary
                                        | IntegerAluShape::Immediate { .. }
                                        | IntegerAluShape::Unary
                                )
                            )
                    }) {
                        return Err(
                            "data_late needs at least one supported value-carrying ordinary ALU opcode for the store-data producer chain"
                                .into(),
                        );
                    }
                }
                DataflowRelationGoal::WidthStateTransition => {
                    if self.xlen != XLen::X64 {
                        return Err(
                            "width_state_transition requires RV64 word-result instructions".into(),
                        );
                    }
                    let Some(operation) = self.focus_alu_opcode.as_deref() else {
                        return Err(
                            "width_state_transition requires an exact supported RV64 word-result ALU opcode"
                                .into(),
                        );
                    };
                    if !self
                        .supported_width_state_transition_opcodes()
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(operation))
                    {
                        return Err(format!(
                            "width_state_transition target `{operation}` is not a catalog-derived supported RV64 word-result ALU opcode"
                        ));
                    }
                    if self.supported_full_width_alu_consumer_opcodes().is_empty() {
                        return Err(
                            "width_state_transition needs at least one request-supported full-width integer ALU consumer"
                                .into(),
                        );
                    }
                }
                _ => {}
            }
        }
        if let Some(operation) = &self.focus_alu_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused ALU opcode requires a positive randomized-slot budget".into(),
                );
            }
            if !all_integer_alu_operations(self.xlen).contains(&operation.as_str())
                || focused_integer_alu_shape(operation, self.xlen).is_none()
                || !self.supports_instruction(operation)
                || !self.alu_ops.iter().any(|candidate| candidate == operation)
            {
                return Err(format!(
                    "focused ALU opcode `{operation}` is outside the request XLEN/extension/domain"
                ));
            }
            if !admitted.iter().any(|(kind, shape)| {
                super::kinds::variant_has_alu_slot_unchecked(
                    self, *kind, shape.name, operation, &admitted,
                )
            }) {
                return Err(
                    "focused ALU opcode requires an admitted scene with a compatible integer ALU slot".into(),
                );
            }
        }
        let focused_opcode_count = usize::from(self.focus_alu_opcode.is_some())
            + usize::from(self.focus_amo_opcode.is_some())
            + usize::from(self.focus_memory_opcode.is_some())
            + usize::from(self.focus_fp_opcode.is_some())
            + usize::from(self.focus_vector_opcode.is_some())
            + usize::from(self.focus_branch_opcode.is_some());
        if focused_opcode_count > 1 {
            return Err("one coverage request may focus only one opcode target".into());
        }
        if let Some(operation) = &self.focus_amo_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused AMO opcode requires a positive randomized-slot budget".into(),
                );
            }
            if !self.supported_amo_opcodes().contains(operation)
                || self.amo_width_bytes_domain.is_empty()
            {
                return Err(format!(
                    "focused AMO opcode `{operation}` is outside the request XLEN/extension/PMA domain"
                ));
            }
            if !admitted.iter().any(|(kind, shape)| {
                *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
            }) {
                return Err(
                    "focused AMO opcode requires an admitted PRIVATE_MEM::private-memory-mix shape"
                        .into(),
                );
            }
        }
        if let Some(operation) = &self.focus_memory_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused scalar memory opcode requires a positive randomized-slot budget"
                        .into(),
                );
            }
            if self.scalar_memory_operation(operation).is_none()
                || !admitted.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::PrivateMem && shape.name == "private-memory-mix"
                })
            {
                return Err(format!(
                    "focused scalar memory opcode `{operation}` is outside the request XLEN/extension/width/shape domain"
                ));
            }
        }
        if let Some(operation) = &self.focus_fp_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused FP opcode requires a positive randomized-slot budget".into(),
                );
            }
            if !self
                .supported_fp_opcodes()
                .iter()
                .any(|candidate| candidate == operation)
                || !admitted.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::OrderedShared && shape.name == "fp-rounding"
                })
            {
                return Err(format!(
                    "focused FP opcode `{operation}` is outside the request XLEN/extension/capability domain"
                ));
            }
        }
        if let Some(operation) = &self.focus_vector_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused vector opcode requires a positive randomized-slot budget".into(),
                );
            }
            if !self
                .supported_vector_opcodes()
                .iter()
                .any(|candidate| candidate == operation)
                || !admitted.iter().any(|(kind, shape)| {
                    *kind == FragmentKind::OrderedShared && shape.name == "vector-frozen"
                })
            {
                return Err(format!(
                    "focused vector opcode `{operation}` is outside the request XLEN/extension/capability domain"
                ));
            }
        }
        if let Some(operation) = &self.focus_branch_opcode {
            if self.randomization == FragmentRandomization::Off || self.body_length_range.max == 0 {
                return Err(
                    "a focused conditional branch requires a positive randomized-slot budget"
                        .into(),
                );
            }
            if !self
                .supported_conditional_branch_opcodes()
                .iter()
                .any(|candidate| candidate == operation)
            {
                return Err(format!(
                    "focused branch opcode `{operation}` is outside the request XLEN/extension domain"
                ));
            }
            if !admitted.iter().any(|(kind, shape)| {
                *kind == FragmentKind::Reg
                    && matches!(shape.name, "dependent-branch" | "forward-diamond")
            }) {
                return Err(
                    "focused branch opcode requires an admitted REG dependent-branch or forward-diamond shape"
                        .into(),
                );
            }
            if self.focus_variant.as_ref().is_some_and(|focus| {
                focus != "REG::dependent-branch" && focus != "REG::forward-diamond"
            }) && self.fragment_count < 2
            {
                return Err(
                    "the requested shape and conditional branch target need at least two fragments"
                        .into(),
                );
            }
            if self.focus_dataflow_relation.is_some() && self.fragment_count < 2 {
                return Err(
                    "a conditional branch target and a distinct dataflow relationship need at least two fragments"
                        .into(),
                );
            }
            if let (Some(goal), Some(focus)) =
                (self.focus_dataflow_relation, self.focus_variant.as_deref())
            {
                let relation_shape = goal.required_shape();
                let relation_focus = format!("{}::{}", relation_shape.0.as_str(), relation_shape.1);
                let branch_focus =
                    focus == "REG::dependent-branch" || focus == "REG::forward-diamond";
                if focus != relation_focus && !branch_focus && self.fragment_count < 3 {
                    return Err(
                        "conditional branch, focused scene, and dataflow relation need three distinct fragments"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }

    /// Ordinary non-CAS AMO instruction forms that this exact request can
    /// execute at one of its platform-admitted widths. Ordering suffix forms
    /// share the same functional opcode and are emitted as randomized variants.
    pub fn supported_amo_opcodes(&self) -> Vec<String> {
        let catalog = checked_in_instruction_catalog();
        let mut supported = BTreeSet::new();
        for width in &self.amo_width_bytes_domain {
            let suffix = match (*width, self.xlen) {
                (1, _) => "b",
                (2, _) => "h",
                (4, _) => "w",
                (8, XLen::X64) => "d",
                _ => continue,
            };
            for instruction in catalog {
                let Some(rest) = instruction.name.strip_prefix("amo") else {
                    continue;
                };
                let Some((operation, form)) = rest.split_once('.') else {
                    continue;
                };
                if operation.is_empty()
                    || (form != suffix && !form.starts_with(&format!("{suffix}.")))
                    || matches!(
                        instruction
                            .semantics
                            .concurrency
                            .as_ref()
                            .map(|item| item.class),
                        Some(riscv_instruction_schema::MemoryConcurrencyClass::CompareAndSwap)
                    )
                {
                    continue;
                }
                let canonical = format!("amo{operation}.{suffix}");
                if catalog.iter().any(|candidate| candidate.name == canonical)
                    && self.supports_instruction(&canonical)
                {
                    supported.insert(canonical);
                }
            }
        }
        supported.into_iter().collect()
    }

    /// (width in bytes, is_store, is_signed_load) for a catalog-derived
    /// naturally-sized scalar integer load/store that the private-memory
    /// builder can emit exactly.
    pub fn scalar_memory_operation(&self, mnemonic: &str) -> Option<(u8, bool, bool)> {
        // HLV/HLVX/HSV access guest-virtual memory under the active
        // hypervisor translation context. Their address space and permission
        // source are not the ordinary fragment data object, even though the
        // instruction catalog describes a fixed byte width and GPR operands.
        // Keep them out of generic scalar-memory targets until a dedicated
        // virtualization capsule supplies and restores that environment.
        if ["hlv.", "hlvx.", "hsv."]
            .iter()
            .any(|prefix| mnemonic.starts_with(prefix))
        {
            return None;
        }
        let instruction = checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == mnemonic)?;
        let isa_base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        if !instruction.isa_bases.contains(&isa_base)
            || !self.supports_instruction(mnemonic)
            || instruction
                .semantics
                .concurrency
                .as_ref()
                .is_some_and(|concurrency| {
                    !matches!(
                        concurrency.class,
                        MemoryConcurrencyClass::PlainLoad
                            | MemoryConcurrencyClass::AcquireLoad
                            | MemoryConcurrencyClass::PlainStore
                            | MemoryConcurrencyClass::ReleaseStore
                    )
                })
            || instruction.semantics.csr.is_some()
            || instruction.semantics.control_flow.is_some()
            || instruction.semantics.touches_floating_point
            || instruction.semantics.touches_vector_registers
            || !instruction
                .semantics
                .floating_point_operand_formats
                .is_empty()
            || mnemonic.starts_with("c.")
        {
            return None;
        }
        let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
            return None;
        };
        if pattern.split_whitespace().next()? != mnemonic {
            return None;
        }
        let memory = instruction.memory_access.as_ref()?;
        if memory.base_register_operand.is_none()
            || memory.base_register_fixed.is_some()
            || memory.index_register_operand.is_some()
        {
            return None;
        }
        let MemoryAccessKind::Fixed { bytes } = memory.access else {
            return None;
        };
        let width = u8::try_from(bytes).ok()?;
        if !self.width_bytes_domain.contains(&width) {
            return None;
        }
        let concurrency = instruction.semantics.concurrency.as_ref()?;
        let (is_store, data_operand_name) = match concurrency.class {
            MemoryConcurrencyClass::PlainLoad | MemoryConcurrencyClass::AcquireLoad => {
                (false, concurrency.result_operand.as_deref())
            }
            MemoryConcurrencyClass::PlainStore | MemoryConcurrencyClass::ReleaseStore => {
                (true, concurrency.data_operand.as_deref())
            }
            _ => return None,
        };
        let data_operand_name = data_operand_name?;
        let has_data_register = instruction
            .operands
            .iter()
            .find(|operand| operand.name == data_operand_name)
            .is_some_and(|operand| {
                matches!(
                    &operand.kind,
                    OperandKind::Register(register) if register.bank == RegisterBank::Integer
                )
            });
        let base_mnemonic = mnemonic.split('.').next().unwrap_or(mnemonic);
        let is_signed_load = !matches!(base_mnemonic, "lbu" | "lhu" | "lwu");
        has_data_register.then_some((width, is_store, !is_store && is_signed_load))
    }

    pub fn supported_scalar_memory_opcodes(&self) -> Vec<String> {
        checked_in_instruction_catalog()
            .iter()
            .filter_map(|instruction| {
                self.scalar_memory_operation(&instruction.name)
                    .map(|_| instruction.name.clone())
            })
            .collect()
    }

    /// RV64 ALU instructions whose catalog encoding is in the architectural
    /// OP-32 or OP-IMM-32 space and whose result contract has complete,
    /// normative uniqueness metadata. The ISA opcode space defines these
    /// results as 32-bit operations sign-extended to XLEN. Requiring the
    /// checked-in result contract excludes catalog rows that currently share
    /// those encoding spaces but do not yet carry enough semantics evidence
    /// to certify the width transition.
    pub fn supported_width_state_transition_opcodes(&self) -> Vec<String> {
        if self.xlen != XLen::X64 {
            return Vec::new();
        }
        checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                self.alu_ops
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(&instruction.name))
                    && self.supports_instruction(&instruction.name)
                    && randomized_focused_integer_alu_shape(&instruction.name, self.xlen)
                        .is_some_and(|shape| {
                            matches!(
                                shape.dataflow,
                                IntegerAluShape::Binary | IntegerAluShape::Immediate { .. }
                            )
                        })
                    && catalog_word_result_transition_input_witness(instruction).is_some()
            })
            .map(|instruction| instruction.name.clone())
            .collect()
    }

    /// Request-supported ordinary full-width ALU candidates for directly
    /// consuming an RV64 word result. These instructions have catalog
    /// applicability on both RV32 and RV64 and a generic source binding,
    /// which avoids a hidden copy or tied-destination rewrite in the observed
    /// width transition.
    pub fn supported_full_width_alu_consumer_opcodes(&self) -> Vec<String> {
        if self.xlen != XLen::X64 {
            return Vec::new();
        }
        checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                instruction.isa_bases.contains(&ISABase::RV32)
                    && instruction.isa_bases.contains(&ISABase::RV64)
                    && self
                        .alu_ops
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(&instruction.name))
                    && self.supports_instruction(&instruction.name)
                    && randomized_focused_integer_alu_shape(&instruction.name, self.xlen)
                        .is_some_and(|shape| {
                            !matches!(shape.dataflow, IntegerAluShape::ImmediateOnly { .. })
                        })
            })
            .map(|instruction| instruction.name.clone())
            .collect()
    }

    /// Catalog-derived FP arithmetic forms that match the current capsule's
    /// fixed destination/source/round-mode shape. Forms that require another
    /// operand contract (for example conversions or unary operations) remain
    /// visible as unmodelled by scene coverage. ISA eligibility comes from the
    /// request; complete register observation and FLEN remain separate
    /// execution-profile facts.
    pub fn supported_fp_opcodes(&self) -> Vec<String> {
        if !self.capabilities.fp || !self.execution_profile.admits_fp() {
            return Vec::new();
        }
        checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                self.supports_instruction(&instruction.name)
                    && catalog_fp_rounding_shape(
                        instruction,
                        self.xlen,
                        self.execution_profile.flen_bits,
                    )
                    && instruction
                        .name
                        .rsplit_once('.')
                        .is_some_and(|(_, suffix)| self.supports_fp_rounding_helpers(suffix))
            })
            .map(|instruction| instruction.name.clone())
            .collect()
    }

    /// Whether this isolated V9 FP request can materialize the bounded
    /// fflags write/readback dataflow slot. The slot is deliberately opt-in:
    /// it needs an observed FP environment, both CSR forms, and an enabled
    /// positive-weight ordinary ADD consumer. Earlier RNG schemes retain
    /// their exact instruction streams.
    pub(crate) fn admits_fp_fflags_dataflow(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v9_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.fp
            && self.execution_profile.admits_fp()
            && !self.supported_fp_opcodes().is_empty()
            && ["csrrw", "csrrs", "add"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
            && self.alu_ops.iter().any(|mnemonic| {
                mnemonic.eq_ignore_ascii_case("add") && self.supports_instruction(mnemonic)
            })
            && spec
                .opcode_weights
                .iter()
                .find(|(mnemonic, _)| mnemonic.eq_ignore_ascii_case("add"))
                .map_or(1.0, |(_, weight)| *weight)
                > 0.0
    }

    /// Whether V36 may consume the actual accrued FP flags readback with one
    /// request-supported ordinary GPR operation in S21. The FP target and
    /// flags remain governed by the complete FP/CSR profile; this adds no
    /// arithmetic oracle and older RNG schemes retain their exact stream.
    pub(crate) fn admits_fp_accrued_flags_consumer(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v36_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && spec.kind == FragmentKind::OrderedShared
            && spec.variant == "fp-rounding"
            && self.capabilities.fp
            && self.execution_profile.admits_fp()
            && !self.supported_fp_opcodes().is_empty()
            && self.supports_instruction("csrrs")
            && !self.fp_private_memory_gpr_consumers(spec).is_empty()
    }

    /// Single-precision bit-move forms that can participate in the bounded
    /// GPR/FPR bridge. These sign-injection operations preserve a finite
    /// binary32 magnitude and do not update `fflags` or depend on `frm`.
    pub(crate) fn supported_fp_gpr_move_operations(&self) -> Vec<String> {
        if !self.capabilities.fp
            || !self.execution_profile.admits_fp()
            || !self
                .execution_profile
                .flen_bits
                .is_some_and(|flen| flen >= 32)
        {
            return Vec::new();
        }
        ["fsgnj.s", "fsgnjn.s", "fsgnjx.s"]
            .into_iter()
            .filter(|mnemonic| self.supports_instruction(mnemonic))
            .map(str::to_string)
            .collect()
    }

    /// Whether the current isolated V11 `fp-rounding` request can build the
    /// finite GPR -> FPR bit move -> FP sign operation -> GPR consumer chain.
    /// Both integer steps must be enabled, positively weighted request
    /// operations; older RNG schemes and budget-zero descriptors retain their
    /// exact historical stream.
    pub(crate) fn admits_fp_gpr_move_dataflow(&self, spec: &FragmentSpec) -> bool {
        let has_positive_weight_integer_operation = |mnemonic: &str| {
            self.alu_ops.iter().any(|candidate| {
                candidate.eq_ignore_ascii_case(mnemonic)
                    && self.supports_instruction(candidate)
                    && spec
                        .opcode_weights
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(mnemonic))
                        .map_or(1.0, |(_, weight)| *weight)
                        > 0.0
            })
        };
        self.rng_scheme.uses_isolated_v11_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.fp
            && self.execution_profile.admits_fp()
            && self
                .execution_profile
                .flen_bits
                .is_some_and(|flen| flen >= 32)
            && ["fmv.w.x", "fmv.x.w"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
            && !self.supported_fp_opcodes().is_empty()
            && !self.supported_fp_gpr_move_operations().is_empty()
            && has_positive_weight_integer_operation("addi")
            && has_positive_weight_integer_operation("add")
    }

    /// Whether an isolated S21 request can bind one normal FP arithmetic
    /// target to a concrete ordinary GPR consumer. This is an additive V29
    /// slot: older descriptors keep their exact stream and a missing FP or
    /// weighted ALU capability leaves the target in the legacy required body.
    pub(crate) fn admits_fp_target_gpr_consumer(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v29_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.fp
            && self.execution_profile.admits_fp()
            && !self.supported_fp_opcodes().is_empty()
            && self.supports_instruction("fmv.x.w")
            && !self.fp_private_memory_gpr_consumers(spec).is_empty()
    }

    /// Request-supported ordinary ALU forms that directly consume a GPR
    /// result through their architectural first source. Immediate, unary and
    /// binary forms are all admissible; source-free constructors are not.
    pub(crate) fn fp_private_memory_gpr_consumers(
        &self,
        spec: &FragmentSpec,
    ) -> Vec<String> {
        self.alu_ops
            .iter()
            .filter(|mnemonic| {
                self.supports_instruction(mnemonic)
                    && integer_alu_shape(mnemonic, self.xlen)
                        .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
                    && spec
                        .opcode_weights
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(mnemonic))
                        .map_or(1.0, |(_, weight)| *weight)
                        > 0.0
            })
            .cloned()
            .collect()
    }

    /// Whether a new V14 randomized FP descriptor can build a finite
    /// GPR -> FMV.W.X -> private FSW/FLW -> FMV.X.W -> ordinary ALU chain.
    /// Per-hart precision and the concrete private-window alignment are
    /// checked by the emitter and the final-stream verifier.
    pub(crate) fn admits_fp_private_memory_gpr_dataflow(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v14_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.fp
            && self.execution_profile.admits_fp()
            && self
                .execution_profile
                .flen_bits
                .is_some_and(|flen| flen >= 32)
            && ["fmv.w.x", "fmv.x.w", "fsw", "flw"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
            && !self.fp_private_memory_gpr_consumers(spec).is_empty()
    }

    /// Whether a new V15 frozen-vector descriptor can prove a complete
    /// vector-register -> owner-private bytes -> vector-register -> vector
    /// consumer chain. The first adapter deliberately admits only VLEN=128:
    /// the existing LocalAccess and typed vector-memory contract then has an
    /// exact 16-byte footprint, with no inferred or truncated larger effect.
    pub(crate) fn admits_vector_private_memory_round_trip(
        &self,
        spec: &FragmentSpec,
    ) -> bool {
        let private_windows_are_bound = (0..2u32).all(|hart| {
            let owner = if spec.layout_policy == LayoutPolicy::Exchangeable {
                1 - hart
            } else {
                hart
            };
            let (start, size) = self.layout.private_region(owner);
            let Some(end) = start.checked_add(size) else {
                return false;
            };
            spec.resources
                .private_mem
                .get(hart as usize)
                .is_some_and(|memory| {
                    memory
                        .ranges
                        .iter()
                        .any(|range| range.start <= start && end <= range.end)
                })
        });
        self.rng_scheme.uses_isolated_v15_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.vector
            && self.execution_profile.admits_vector()
            && self.execution_profile.vlen_bits == Some(128)
            && self.layout.private_size >= 32
            && private_windows_are_bound
            && ["vse8.v", "vle8.v", "vadd.vv"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
    }

    /// Catalog-derived FP classification forms with a deterministic GPR
    /// destination. These are emitted as fixed observations by the existing
    /// FP capsule, independently of its arithmetic target domain. Keeping the
    /// list separate preserves `supported_fp_opcodes`' same-format arithmetic
    /// contract.
    pub fn supported_fp_to_gpr_classification_opcodes(&self) -> Vec<String> {
        if !self.capabilities.fp || !self.execution_profile.admits_fp() {
            return Vec::new();
        }
        let mut operations = checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                instruction
                    .name
                    .strip_prefix("fclass.")
                    .is_some_and(|format| !format.is_empty() && !format.contains('.'))
                    && self.supports_instruction(&instruction.name)
                    && catalog_fp_to_gpr_classification_shape(
                        instruction,
                        self.xlen,
                        self.execution_profile.flen_bits,
                    )
            })
            .map(|instruction| instruction.name.clone())
            .collect::<Vec<_>>();
        operations.sort();
        operations.dedup();
        operations
    }

    /// Bind one admitted FP classification form from the checked-in catalog
    /// to the selected ordinary GPR destination and FP source.
    pub(super) fn fp_to_gpr_classification_assembly(
        operation: &str,
        destination: u8,
        source: u8,
    ) -> Option<String> {
        let instruction = checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == operation)?;
        let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
            return None;
        };
        let mut assembly = pattern.clone();
        for operand in &instruction.operands {
            let binding = match (&operand.kind, operand.usage(instruction)) {
                (OperandKind::Register(register), OperandUsage::Destination)
                    if register.bank == RegisterBank::Integer =>
                {
                    format!("x{destination}")
                }
                (OperandKind::Register(register), OperandUsage::Source)
                    if register.bank == RegisterBank::FloatingPoint =>
                {
                    format!("f{source}")
                }
                _ => return None,
            };
            assembly = assembly.replace(&format!("{{{}}}", operand.name), &binding);
        }
        (!assembly.contains('{')).then_some(assembly)
    }

    /// Whether the capsule can initialize and consume a same-format value for
    /// one catalog arithmetic suffix. Keeping this next to the request-derived
    /// opcode domain prevents a precision from being advertised when the
    /// fixed conversion/store steps needed by its dataflow are unavailable.
    fn supports_fp_rounding_helpers(&self, suffix: &str) -> bool {
        let required: &[&str] = match suffix {
            "h" => &["fcvt.h.s", "fcvt.w.h", "fcvt.wu.h", "fsw"],
            "s" => &["fcvt.w.s", "fcvt.wu.s", "fsw"],
            "d" => &["fcvt.d.s", "fcvt.w.d", "fcvt.wu.d", "fsd"],
            "q" => &["fcvt.q.s", "fcvt.w.q", "fcvt.wu.q", "fsq"],
            _ => return false,
        };
        required
            .iter()
            .all(|mnemonic| self.supports_instruction(mnemonic))
    }

    /// Operand syntax for the FP operations admitted by the rounding capsule.
    /// FMA consumes a third FP source; the capsule initializes that source
    /// explicitly before selecting these forms.
    pub(super) fn fp_arithmetic_assembly(operation: &str) -> String {
        if ["fmadd.", "fmsub.", "fnmsub.", "fnmadd."]
            .iter()
            .any(|prefix| operation.starts_with(prefix))
        {
            format!("{operation} f0, f0, f1, f2, dyn")
        } else {
            format!("{operation} f0, f0, f1, dyn")
        }
    }

    /// Render an admitted integer-vector form using the operand order in its
    /// checked-in catalog assembly template. Some vector MAC instructions use
    /// `vd, xs1, vs2` / `vd, vs1, vs2`, unlike the more common `vd, vs2, xs1`
    /// spelling. The capsule always uses an unmasked form, so the catalog's
    /// optional `vm_suffix` is intentionally empty.
    pub(super) fn vector_arithmetic_assembly(
        operation: &str,
        scalar_register: u8,
        xlen: XLen,
        vector_destination: u8,
        vector_data_source: u8,
    ) -> Option<String> {
        let instruction = checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == operation)?;
        let shape = catalog_vector_integer_shape(instruction, xlen)?;
        let operands = shape
            .assembly_operands
            .iter()
            .map(|operand| match operand.as_str() {
                "vd" => Some(format!("v{vector_destination}")),
                // The first operation consumes the frozen array in v2; each
                // later operation consumes the previous result in v3 or v4.
                // This makes a randomized vector body a real producer/consumer
                // chain while preserving v1 as the independent second source.
                "vs2" => Some(format!("v{vector_data_source}")),
                "vs1" => Some("v1".to_string()),
                "xs1" => Some(format!("x{scalar_register}")),
                "imm" => Some("3".to_string()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some(format!("{operation} {}", operands.join(", ")))
    }

    /// Choose a vector destination and data source for the frozen-vector
    /// arithmetic chain. The first operation consumes the loaded array in v2;
    /// later operations consume the prior result while alternating v3/v4.
    /// Alternation keeps `vd` disjoint from `vs2`, as required by the
    /// `vslideup`, `vslide1up`, and `vrgather` overlap restrictions (including
    /// `vrgatherei16`).
    pub(super) const fn vector_arithmetic_registers(operation_index: usize) -> (u8, u8) {
        let destination = if operation_index % 2 == 0 { 3 } else { 4 };
        let data_source = if operation_index == 0 {
            2
        } else if operation_index % 2 == 0 {
            4
        } else {
            3
        };
        (destination, data_source)
    }

    /// The required active element width of an operation admitted by the
    /// frozen integer-vector capsule. The common arithmetic forms use e32;
    /// Zvbc carry-less multiply forms are defined for e64.
    pub(super) fn vector_arithmetic_sew(&self, operation: &str) -> Option<u16> {
        let instruction = checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == operation)?;
        Some(catalog_vector_integer_shape(instruction, self.xlen)?.required_sew)
    }

    /// Catalog-derived vector integer forms whose operands fit the current
    /// frozen-array arithmetic slot. Forms with memory, scalar FP, reduction,
    /// widening, or hidden operand/state contracts remain unmodelled by this
    /// capsule. ISA eligibility and complete vector-state observation are
    /// checked independently.
    pub fn supported_vector_opcodes(&self) -> Vec<String> {
        if !self.capabilities.vector || !self.execution_profile.admits_vector() {
            return Vec::new();
        }
        checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                self.supports_instruction(&instruction.name)
                    // This slot's typed whole-register replay only models a
                    // bounded element-wise integer family. Catalog operand
                    // shape alone would otherwise admit vector crypto/Zvbc
                    // encodings that happen to use vv/vx/vi registers but
                    // whose element/state transfer is not implemented.
                    && super::symbolic::vector_integer_result_transfer_is_modeled(
                        &instruction.name,
                    )
                    && catalog_vector_integer_shape(instruction, self.xlen).is_some_and(|shape| {
                        self.execution_profile
                            .elen_bits
                            .is_some_and(|elen| elen >= shape.required_sew)
                            && self
                                .execution_profile
                                .vlen_bits
                                .is_some_and(|vlen| vlen / u32::from(shape.required_sew) >= 2)
                            && (shape.required_sew != 64 || self.supports_instruction("vle64.v"))
                    })
            })
            .map(|instruction| instruction.name.clone())
            .collect()
    }

    /// Catalog-backed element-wise vector operations that can consume a full
    /// prior result register in the V12 frozen-vector capsule. Scalar forms
    /// are admitted only when the caller can build the ordinary GPR producer;
    /// otherwise the consumer is restricted to immediate and vector sources.
    pub(crate) fn supported_vector_result_consumers(
        &self,
        sew: u16,
        allow_scalar_source: bool,
    ) -> Vec<String> {
        self.supported_vector_opcodes()
            .into_iter()
            .filter(|operation| self.vector_arithmetic_sew(operation) == Some(sew))
            .filter(|operation| {
                match operation.rsplit('.').next() {
                    Some("vi" | "vv") => true,
                    Some("vx") => allow_scalar_source,
                    _ => false,
                }
            })
            .collect()
    }

    /// Whether this descriptor requires the V12 full-vector output consumer.
    /// The body budget remains the count of randomized targets; the extra
    /// consumer is a required contract step and is deliberately outside it.
    pub(crate) fn admits_vector_result_consumer(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v12_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && self.capabilities.vector
            && self.execution_profile.admits_vector()
    }

    /// Whether V36 may insert the S22 VCSR alias write/readback capsule.
    /// It is restricted to complete observed vector/CSR state and to a
    /// request-supported ordinary ADD consumer; earlier schemes preserve the
    /// historical vector-frozen instruction stream exactly.
    pub(crate) fn admits_vector_csr_alias_dataflow(&self, spec: &FragmentSpec) -> bool {
        self.rng_scheme.uses_isolated_v36_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && spec.kind == FragmentKind::OrderedShared
            && spec.variant == "vector-frozen"
            && self.capabilities.vector
            && self.execution_profile.admits_vector()
            && self.execution_profile.vector_state_available
            && self.execution_profile.vector_register_effects
            && self.execution_profile.csr_effects
            && ["csrrwi", "csrrs", "add"]
                .iter()
                .all(|mnemonic| self.supports_instruction(mnemonic))
            && self.alu_ops.iter().any(|candidate| {
                candidate.eq_ignore_ascii_case("add")
                    && self.supports_instruction(candidate)
                    && spec
                        .opcode_weights
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case("add"))
                        .map_or(1.0, |(_, weight)| *weight)
                        > 0.0
            })
    }

    /// Whether a positive-weight ordinary GPR operation can produce the
    /// scalar operand required by a vector `.vx` consumer.
    pub(crate) fn has_positive_weight_left_input_alu(&self, spec: &FragmentSpec) -> bool {
        self.alu_ops.iter().any(|operation| {
            self.supports_instruction(operation)
                && integer_alu_shape(operation, self.xlen)
                    .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
                && spec
                    .opcode_weights
                    .get(operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
        })
    }

    /// Whether a positive-weight ordinary catalog GPR ALU form can consume a
    /// live LeftInput value without an operand-adaptation instruction.
    pub(crate) fn has_positive_weight_base_left_input_alu(
        &self,
        spec: &FragmentSpec,
    ) -> bool {
        self.alu_ops.iter().any(|operation| {
            self.supports_instruction(operation)
                && integer_alu_shape(operation, self.xlen)
                    .is_some_and(|shape| !matches!(shape, IntegerAluShape::ImmediateOnly { .. }))
                && spec
                    .opcode_weights
                    .get(operation)
                    .copied()
                    .unwrap_or(1.0)
                    > 0.0
        })
    }

    /// Whether this request and descriptor can host S22's post-restore GPR
    /// consumer tail. The per-instance budget is deliberately checked by the
    /// companion admission method so the composer can derive that budget.
    pub(crate) fn supports_vector_frozen_gpr_consumer_tail(
        &self,
        spec: &FragmentSpec,
    ) -> bool {
        self.rng_scheme.uses_isolated_v30_behavior()
            && self.randomization == FragmentRandomization::On
            && self.body_length_range.max > 0
            && spec.body_length > 0
            && spec.kind == FragmentKind::OrderedShared
            && spec.variant == "vector-frozen"
            && self.capabilities.vector
            && self.execution_profile.admits_vector()
            && self.has_positive_weight_base_left_input_alu(spec)
    }

    /// Whether the independently budgeted S22 consumer tail is active for
    /// this sealed vector-frozen descriptor.
    pub(crate) fn admits_vector_frozen_gpr_consumer_tail(
        &self,
        spec: &FragmentSpec,
    ) -> bool {
        self.supports_vector_frozen_gpr_consumer_tail(spec)
            && spec.vector_frozen_gpr_consumer_body_budget > 0
    }

    /// Base-I two-register conditional branches supported by the request's
    /// XLEN and enabled extensions. Generation additionally restricts these
    /// catalog-derived targets to closed local-forward REG branch shapes.
    pub fn supported_conditional_branch_opcodes(&self) -> Vec<String> {
        let base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        checked_in_instruction_catalog()
            .iter()
            .filter(|instruction| {
                classify_control_flow(instruction) == ControlFlowClassification::ConditionalBranch
                    && local_conditional_branch_shape(instruction, base).is_some()
                    && self.supports_instruction(&instruction.name)
                    && (!local_conditional_branch_shape(instruction, base)
                        .is_some_and(|shape| shape.compressed_registers)
                        || self
                            .registers
                            .ordinary()
                            .iter()
                            .any(|register| (8..=15).contains(register)))
            })
            .map(|instruction| instruction.name.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// Number of explicit GPR inputs accepted by the metadata-renderable
    /// local-label branch shape. The architectural target is represented by a
    /// sealed pseudo label, never by the catalog's numeric PC-relative field.
    pub fn conditional_branch_source_count(&self, mnemonic: &str) -> Option<usize> {
        let base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == mnemonic)
            .and_then(|instruction| local_conditional_branch_shape(instruction, base))
            .map(|shape| shape.source_count)
    }

    pub fn conditional_branch_uses_compressed_registers(&self, mnemonic: &str) -> bool {
        let base = match self.xlen {
            XLen::X32 => ISABase::RV32,
            XLen::X64 => ISABase::RV64,
        };
        checked_in_instruction_catalog()
            .iter()
            .find(|instruction| instruction.name == mnemonic)
            .and_then(|instruction| local_conditional_branch_shape(instruction, base))
            .is_some_and(|shape| shape.compressed_registers)
    }

    /// The private memory set for one hart.
    pub fn private_memory(&self, hart: u32) -> MemorySet {
        let mut set = MemorySet::new(super::DATA_SYMBOL);
        let (start, size) = self.layout.private_region(hart);
        set.insert(super::resource::ByteRange::new(start, size));
        set
    }
}

/// Register or memory dependency topology requested for coverage-driven generation.
///
/// These goals select only the dependency construction shape. Opcode
/// eligibility still comes from the request's XLEN and enabled extensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataflowRelationGoal {
    Chain,
    FanIn,
    FanOut,
    WriteAfterWrite,
    AddressLate,
    DataLate,
    /// An RV64 32-bit word-result instruction whose sign-extended result is
    /// consumed by a full-width integer operation.
    WidthStateTransition,
}

impl DataflowRelationGoal {
    pub(crate) const fn required_shape(self) -> (FragmentKind, &'static str) {
        match self {
            Self::Chain => (FragmentKind::Reg, "register-chain"),
            Self::FanIn | Self::FanOut => (FragmentKind::Reg, "dataflow-mesh"),
            Self::WriteAfterWrite => (FragmentKind::Reg, "waw-chain"),
            Self::AddressLate | Self::DataLate => (FragmentKind::PrivateMem, "private-memory-mix"),
            Self::WidthStateTransition => (FragmentKind::Reg, "register-chain"),
        }
    }
}

/// Fixed GPR inputs that make a catalog-classified word-result operation
/// produce a value with bit 31 set, so sign extension changes the upper XLEN
/// bits and the following full-width consumer observes that transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WidthStateTransitionInputWitness {
    pub left: u64,
    pub right: u64,
    /// Exact signed or shift immediate when the word operation uses OP-IMM-32.
    /// `None` means that both inputs are explicit GPRs.
    pub immediate: Option<i64>,
    /// The proven low 32-bit result for the catalog encoding and fixed inputs.
    pub word_result: u32,
}

#[derive(Debug, Clone, Copy)]
struct LocalConditionalBranchShape {
    source_count: usize,
    compressed_registers: bool,
}

/// Infer the closed emitter shape from checked-in ISA metadata. A branch is
/// renderable when it has a fixed 16/32-bit encoding, a simple format with one
/// or two integer sources followed by a direct PC-relative immediate, and no
/// extra or hidden operands. The immediate is replaced only with a local label;
/// `validate.rs` separately proves that label is a bounded forward edge.
fn local_conditional_branch_shape(
    instruction: &Instruction,
    base: ISABase,
) -> Option<LocalConditionalBranchShape> {
    let control_flow = instruction.semantics.control_flow.as_ref()?;
    if !control_flow.branches || !control_flow.jumps {
        return None;
    }
    let target = control_flow.target_immediate_operand.as_deref()?;
    let AssemblySyntax::Format(format) = &instruction.assembly_syntax else {
        return None;
    };
    let encoding = instruction.encoding.as_ref()?.form_for(base)?;
    let encoding_bits = encoding.match_pattern.len();
    if !matches!(encoding_bits, 16 | 32)
        || !encoding
            .match_pattern
            .bytes()
            .all(|bit| matches!(bit, b'0' | b'1' | b'-'))
    {
        return None;
    }
    let variables = encoding.variables.as_ref()?;
    if variables.iter().any(|variable| variable.alias.is_some()) {
        return None;
    }

    let operands = &instruction.operands;
    let target_operand = operands.iter().find(|operand| operand.name == target)?;
    let riscv_instruction_schema::OperandKind::Immediate(_) = target_operand.kind else {
        return None;
    };
    if !matches!(
        target_operand.runtime_immediate_kind(instruction),
        Some(ImmediateKind::LinearBranch | ImmediateKind::LinearCompressedBranch)
    ) {
        return None;
    }
    let source_operands = operands
        .iter()
        .filter(|operand| operand.name != target)
        .collect::<Vec<_>>();
    if !(1..=2).contains(&source_operands.len()) || source_operands.len() + 1 != operands.len() {
        return None;
    }
    // Require the exact linear branch shape: `mnemonic {rs...}, . + {imm}`.
    // Metadata order is used for register binding; no mnemonic list is needed.
    let pieces = format.split(',').map(str::trim).collect::<Vec<_>>();
    if pieces.len() != source_operands.len() + 1
        || pieces.last().copied() != Some(format!(". + {{{target}}}").as_str())
    {
        return None;
    }
    let first = pieces.first()?.split_whitespace().collect::<Vec<_>>();
    if first.len() != 2 || first[0] != instruction.name {
        return None;
    }
    let mut syntax_sources = vec![first[1]];
    for piece in pieces
        .iter()
        .skip(1)
        .take(source_operands.len().saturating_sub(1))
    {
        syntax_sources.push(*piece);
    }
    let syntax_names = syntax_sources
        .iter()
        .map(|placeholder| placeholder.strip_prefix('{')?.strip_suffix('}'))
        .collect::<Option<Vec<_>>>()?;
    if syntax_names.len() != source_operands.len()
        || syntax_names
            .iter()
            .any(|name| !source_operands.iter().any(|operand| operand.name == *name))
        || syntax_names.iter().collect::<BTreeSet<_>>().len() != syntax_names.len()
    {
        return None;
    }
    let ordered_sources = syntax_names
        .iter()
        .map(|name| operands.iter().find(|operand| operand.name == *name))
        .collect::<Option<Vec<_>>>()?;
    for operand in &ordered_sources {
        let riscv_instruction_schema::OperandKind::Register(register) = operand.kind else {
            return None;
        };
        if register.bank != riscv_instruction_schema::RegisterBank::Integer
            || !operand.bit_lengths.contains_key(&base)
        {
            return None;
        }
    }
    let variable_names = variables
        .iter()
        .map(|variable| variable.name.as_str())
        .collect::<BTreeSet<_>>();
    let expected_names = source_operands
        .iter()
        .map(|operand| operand.name.as_str())
        .chain(std::iter::once(target))
        .collect::<BTreeSet<_>>();
    if variable_names != expected_names || variables.len() != expected_names.len() {
        return None;
    }
    let compressed_registers = encoding_bits == 16;
    if ordered_sources
        .iter()
        .any(|operand| operand.bit_length_for(base) != if compressed_registers { 3 } else { 5 })
    {
        return None;
    }
    Some(LocalConditionalBranchShape {
        source_count: source_operands.len(),
        compressed_registers,
    })
}

const fn default_max_instruction_count() -> usize {
    super::MAX_ASM_INSTRUCTIONS_PER_PROGRAM
}

fn default_fragment_count() -> usize {
    FragmentKind::ALL
        .iter()
        .map(|kind| super::kinds::variant_shapes(*kind).len())
        .sum::<usize>()
        .clamp(1, 128)
}

fn normalize_extension_name(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("invalid ISA extension name `{value}`"));
    }
    let mut chars = trimmed.chars();
    let first = chars
        .next()
        .expect("nonempty extension name was checked")
        .to_ascii_uppercase();
    let rest = chars.as_str().to_ascii_lowercase();
    Ok(format!("{first}{rest}"))
}

/// Derive the closed integer dataflow domain from the instruction catalog,
/// rather than maintaining a mnemonic allowlist. The catalog operand list,
/// assembly placeholders, result effects, and the emitter's operand
/// convention must agree exactly. Instructions with non-GPR architectural
/// effects, incomplete semantic contracts or unsourced result-uniqueness
/// classifications are not ordinary ALU dataflow candidates.
#[derive(Debug, Clone, Copy)]
pub(super) enum IntegerAluShape {
    Unary,
    Binary,
    Immediate {
        kind: ImmediateKind,
        bits: u8,
    },
    /// An integer GPR destination constructed from an unsigned immediate
    /// without an architectural GPR source. Keep this out of ordinary
    /// randomized dependency cycles; the explicit opcode focus can still
    /// schedule it as a deterministic register-producing event.
    ImmediateOnly {
        kind: ImmediateKind,
        bits: u8,
    },
}

/// Operand binding for one explicitly focused ALU opcode. This is deliberately
/// separate from [`IntegerAluShape`]: constrained encodings are only admitted
/// as the exact target and never leak into the generic random ALU cycle.
#[derive(Debug, Clone)]
pub(super) struct FocusedIntegerAluShape {
    pub dataflow: IntegerAluShape,
    pub reads_destination: bool,
    pub destination: FocusedRegisterOperand,
    pub sources: Vec<FocusedRegisterOperand>,
    pub immediate: Option<FocusedImmediateOperand>,
    pub assembly_operand_order: Vec<String>,
}

#[derive(Debug, Clone)]
pub(super) struct FocusedRegisterOperand {
    pub name: String,
    pub restrictions: Option<OperandValueRestrictions>,
}

#[derive(Debug, Clone)]
pub(super) struct FocusedImmediateOperand {
    pub name: String,
    pub kind: ImmediateKind,
    pub bits: u8,
    pub restrictions: Option<OperandValueRestrictions>,
}

/// Scalar value constraints copied from the catalog. Unsupported operand
/// forms still fail closed; the focused emitter samples only values accepted
/// by this metadata.
#[derive(Debug, Clone, Default)]
pub(super) struct OperandValueRestrictions {
    pub min_max: Option<(i64, i64)>,
    pub multiple_of: Option<u64>,
    pub forbidden_values: Vec<i64>,
    pub odd_only: bool,
}

impl OperandValueRestrictions {
    fn from_schema(restriction: Option<&riscv_instruction_schema::OperandRestriction>) -> Self {
        let Some(restriction) = restriction else {
            return Self::default();
        };
        Self {
            min_max: restriction.min_max,
            multiple_of: restriction.multiple_of,
            forbidden_values: restriction.forbidden_values.clone(),
            odd_only: restriction.odd_only,
        }
    }

    pub fn allows(&self, value: i64) -> bool {
        self.min_max
            .is_none_or(|(minimum, maximum)| (minimum..=maximum).contains(&value))
            && self.multiple_of.is_none_or(|multiple| {
                multiple != 0 && (value as i128).rem_euclid(multiple as i128) == 0
            })
            && (!self.odd_only || value.rem_euclid(2) == 1)
            && !self.forbidden_values.contains(&value)
    }
}

/// Resolve an opcode only for a request that names it as the exact focused
/// target. Unlike the generic dataflow resolver this understands tied
/// destination reads and catalog-constrained scalar operands, while rejecting
/// hidden fixed registers, non-GPR effects, and unsupported assembly shapes.
pub(super) fn focused_integer_alu_shape(
    mnemonic: &str,
    xlen: XLen,
) -> Option<FocusedIntegerAluShape> {
    let instruction = checked_in_instruction_catalog()
        .iter()
        .find(|instruction| instruction.name == mnemonic)?;
    focused_integer_alu_shape_for_instruction(instruction, xlen)
}

/// Resolve an additional catalog-bound GPR operation for a randomized ALU
/// slot. The regular slot binder already covers unrestricted positional
/// forms; this path admits the remaining tied or operand-constrained forms
/// only when their result has a sourced normative uniqueness contract. The
/// random emitter establishes the explicit operand values, XLEN and ISA
/// profile conditions below, then uses the focused binder to preserve the
/// catalog's register restrictions and tied-destination semantics.
pub(super) fn randomized_focused_integer_alu_shape(
    mnemonic: &str,
    xlen: XLen,
) -> Option<FocusedIntegerAluShape> {
    let instruction = checked_in_instruction_catalog()
        .iter()
        .find(|instruction| instruction.name == mnemonic)?;
    let shape = focused_integer_alu_shape_for_instruction(instruction, xlen)?;
    if matches!(shape.dataflow, IntegerAluShape::ImmediateOnly { .. }) {
        // Source-free constructors belong in explicit target slots, not in a
        // recurrence whose every randomized step must consume its producer.
        return None;
    }
    Some(shape)
}

fn focused_integer_alu_shape_for_instruction(
    instruction: &riscv_instruction_schema::Instruction,
    xlen: XLen,
) -> Option<FocusedIntegerAluShape> {
    let isa_base = match xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
        return None;
    };
    if instruction.memory_access.is_some()
        || !instruction.isa_bases.contains(&isa_base)
        || instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.semantics.concurrency.is_some()
        || instruction.semantics.touches_floating_point
        || instruction.semantics.touches_vector_registers
        || !instruction
            .semantics
            .floating_point_operand_formats
            .is_empty()
        || pattern.contains('(')
    {
        return None;
    }

    let placeholders = assembly_placeholders(pattern)?;
    let operand_names: BTreeSet<_> = instruction
        .operands
        .iter()
        .map(|operand| operand.name.as_str())
        .collect();
    if operand_names.len() != instruction.operands.len()
        || placeholders.len() != instruction.operands.len()
        || placeholders.iter().copied().collect::<BTreeSet<_>>() != operand_names
    {
        return None;
    }

    let mut destination = None;
    let mut sources = Vec::new();
    let mut immediate = None;
    for operand in &instruction.operands {
        match (&operand.kind, operand.usage(instruction)) {
            (OperandKind::Register(register), OperandUsage::Destination)
                if register.bank == RegisterBank::Integer && operand.name == "xd" =>
            {
                destination = Some(FocusedRegisterOperand {
                    name: operand.name.clone(),
                    restrictions: Some(OperandValueRestrictions::from_schema(
                        operand.restrictions_for(isa_base),
                    )),
                });
            }
            (OperandKind::Register(register), OperandUsage::Source)
                if register.bank == RegisterBank::Integer
                    && matches!(operand.name.as_str(), "xs1" | "xs2") =>
            {
                sources.push(FocusedRegisterOperand {
                    name: operand.name.clone(),
                    restrictions: Some(OperandValueRestrictions::from_schema(
                        operand.restrictions_for(isa_base),
                    )),
                });
            }
            (OperandKind::Immediate(spec), OperandUsage::SyntaxOnly)
                if matches!(
                    spec.kind,
                    ImmediateKind::Signed | ImmediateKind::Unsigned | ImmediateKind::ShiftAmount
                ) =>
            {
                if immediate.is_some() {
                    return None;
                }
                immediate = Some(FocusedImmediateOperand {
                    name: operand.name.clone(),
                    kind: spec.kind,
                    bits: operand.bit_length_for(isa_base),
                    restrictions: Some(OperandValueRestrictions::from_schema(
                        operand.restrictions_for(isa_base),
                    )),
                });
            }
            _ => return None,
        }
    }
    let destination = destination?;
    // Schema operand lists are not required to use assembly order (the
    // checked-in catalog commonly lists rs2 before rs1). The focused emitter
    // binds by operand name, but the shape classifier relies on source order,
    // so normalize it to the actual syntax before classifying binary forms.
    sources.sort_by_key(|source| {
        placeholders
            .iter()
            .position(|name| *name == source.name)
            .unwrap_or(usize::MAX)
    });
    let result_contract = instruction.semantics.result_contracts.get("xd")?;
    let mut expected_sources = sources
        .iter()
        .map(|source| source.name.clone())
        .collect::<BTreeSet<_>>();
    if let Some(immediate) = &immediate {
        expected_sources.insert(immediate.name.clone());
    }
    let dataflow_status = instruction.semantics.result_dataflow.get("xd");
    let reviewed_profile = result_contract.evidence
        == Some(InstructionResultContractEvidence::ReviewedInstructionProfile);
    if (dataflow_status != Some(&InstructionResultDataflowStatus::Analyzed)
        && !(reviewed_profile
            && dataflow_status == Some(&InstructionResultDataflowStatus::Unsupported)))
        || !integer_alu_result_contract_is_eligible_for_random_alu(result_contract)
        || result_contract.source_operands != expected_sources
        || result_contract.dependencies.iter().any(|dependency| {
            matches!(
                dependency,
                InstructionResultDependency::MemoryContents
                    | InstructionResultDependency::ProgramCounter
                    | InstructionResultDependency::ArchitecturalState
                    | InstructionResultDependency::HartOrPlatformState
                    | InstructionResultDependency::ConcurrentState
            )
        })
        || immediate
            .as_ref()
            .is_some_and(|immediate| !(1..=63).contains(&immediate.bits))
    {
        return None;
    }

    let tied = result_contract.reads_destination;
    let dataflow = match (sources.as_slice(), immediate.as_ref(), tied) {
        ([left, right], None, false) if left.name == "xs1" && right.name == "xs2" => {
            IntegerAluShape::Binary
        }
        ([source], None, true) if source.name == "xs2" => IntegerAluShape::Binary,
        ([source], None, false) if matches!(source.name.as_str(), "xs1" | "xs2") => {
            IntegerAluShape::Unary
        }
        ([source], Some(immediate), false)
            if source.name == "xs1"
                && placeholders == ["xd", source.name.as_str(), immediate.name.as_str()] =>
        {
            IntegerAluShape::Immediate {
                kind: immediate.kind,
                bits: immediate.bits,
            }
        }
        ([], Some(immediate), true) if placeholders == ["xd", immediate.name.as_str()] => {
            IntegerAluShape::Immediate {
                kind: immediate.kind,
                bits: immediate.bits,
            }
        }
        ([], Some(immediate), false) if placeholders == ["xd", immediate.name.as_str()] => {
            IntegerAluShape::ImmediateOnly {
                kind: immediate.kind,
                bits: immediate.bits,
            }
        }
        _ => return None,
    };
    if !plain_assembly_operand_template(instruction.name.as_str(), pattern, &placeholders) {
        return None;
    }
    Some(FocusedIntegerAluShape {
        dataflow,
        reads_destination: tied,
        destination,
        sources,
        immediate,
        assembly_operand_order: placeholders
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
    })
}

pub(super) fn integer_alu_shape(mnemonic: &str, xlen: XLen) -> Option<IntegerAluShape> {
    let instruction = checked_in_instruction_catalog()
        .iter()
        .find(|instruction| instruction.name == mnemonic)?;
    integer_alu_shape_for_instruction(instruction, xlen)
}

fn integer_alu_shape_for_instruction(
    instruction: &riscv_instruction_schema::Instruction,
    xlen: XLen,
) -> Option<IntegerAluShape> {
    let isa_base = match xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
        return None;
    };
    if instruction.memory_access.is_some()
        || !instruction.isa_bases.contains(&isa_base)
        || instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.semantics.concurrency.is_some()
        || instruction.semantics.touches_floating_point
        || instruction.semantics.touches_vector_registers
        || !instruction
            .semantics
            .floating_point_operand_formats
            .is_empty()
        || pattern.contains('(')
    {
        return None;
    }

    let placeholders = assembly_placeholders(pattern)?;
    let operand_names: BTreeSet<_> = instruction
        .operands
        .iter()
        .map(|operand| operand.name.as_str())
        .collect();
    if operand_names.len() != instruction.operands.len()
        || placeholders.len() != instruction.operands.len()
        || placeholders.iter().copied().collect::<BTreeSet<_>>() != operand_names
    {
        return None;
    }

    // The current emitter binds at most two explicit GPR inputs and one
    // scalar immediate. Use catalog operand roles instead of opcode names,
    // while retaining the normalized source names needed to prove that the
    // emitted positional operands match the catalog template.
    let mut destinations = Vec::new();
    let mut sources = Vec::new();
    let mut immediate = None;
    for operand in &instruction.operands {
        match (&operand.kind, operand.usage(instruction)) {
            (OperandKind::Register(register), OperandUsage::Destination)
                if register.bank == RegisterBank::Integer
                    && operand.name == "xd"
                    && ordinary_register_constraint_is_supported(operand, isa_base) =>
            {
                destinations.push(operand.name.as_str());
            }
            (OperandKind::Register(register), OperandUsage::Source)
                if register.bank == RegisterBank::Integer
                    && matches!(operand.name.as_str(), "xs1" | "xs2")
                    && ordinary_register_constraint_is_supported(operand, isa_base) =>
            {
                sources.push(operand.name.as_str());
            }
            (OperandKind::Immediate(spec), OperandUsage::SyntaxOnly)
                if matches!(
                    spec.kind,
                    ImmediateKind::Signed | ImmediateKind::Unsigned | ImmediateKind::ShiftAmount
                ) =>
            {
                if immediate.is_some()
                    || operand
                        .restrictions_for(isa_base)
                        .is_some_and(|restriction| restriction.has_explicit_constraints())
                {
                    return None;
                }
                immediate = Some((
                    operand.name.as_str(),
                    spec.kind,
                    operand.bit_length_for(isa_base),
                ));
            }
            _ => return None,
        }
    }
    if destinations != ["xd"] {
        return None;
    }
    let mut expected_sources = sources
        .iter()
        .map(|source| (*source).to_string())
        .collect::<BTreeSet<_>>();
    if let Some((name, _, _)) = immediate {
        expected_sources.insert(name.to_string());
    }
    let result_contract = instruction.semantics.result_contracts.get("xd")?;
    let dataflow_status = instruction.semantics.result_dataflow.get("xd");
    let reviewed_profile = result_contract.evidence
        == Some(InstructionResultContractEvidence::ReviewedInstructionProfile);
    if (dataflow_status != Some(&InstructionResultDataflowStatus::Analyzed)
        && !(reviewed_profile
            && dataflow_status == Some(&InstructionResultDataflowStatus::Unsupported)))
        || !integer_alu_result_contract_is_eligible_for_random_alu(result_contract)
        || result_contract.reads_destination
        || result_contract.source_operands != expected_sources
        || result_contract.dependencies.iter().any(|dependency| {
            matches!(
                dependency,
                InstructionResultDependency::MemoryContents
                    | InstructionResultDependency::ProgramCounter
                    | InstructionResultDependency::ArchitecturalState
                    | InstructionResultDependency::HartOrPlatformState
                    | InstructionResultDependency::ConcurrentState
            )
        })
    {
        return None;
    }

    let shape = match sources.as_slice() {
        [_, _]
            if immediate.is_none()
                && sources.contains(&"xs1")
                && sources.contains(&"xs2")
                && placeholders == ["xd", "xs1", "xs2"] =>
        {
            IntegerAluShape::Binary
        }
        [source] if immediate.is_none() && placeholders == ["xd", *source] => {
            IntegerAluShape::Unary
        }
        [source] => {
            let Some((immediate_name, kind, bits)) = immediate else {
                return None;
            };
            if !(1..=63).contains(&bits) || placeholders != ["xd", *source, immediate_name] {
                return None;
            }
            IntegerAluShape::Immediate { kind, bits }
        }
        [] => {
            let Some((immediate_name, ImmediateKind::Unsigned, bits)) = immediate else {
                return None;
            };
            if !(1..=63).contains(&bits) || placeholders != ["xd", immediate_name] {
                return None;
            }
            IntegerAluShape::ImmediateOnly {
                kind: ImmediateKind::Unsigned,
                bits,
            }
        }
        _ => return None,
    };
    plain_assembly_operand_template(instruction.name.as_str(), pattern, &placeholders)
        .then_some(shape)
}

/// Admit an ordinary randomized ALU result only when the catalog provides a
/// sourced normative uniqueness classification. A complete dependency list
/// with `Unknown` uniqueness is still unmodelled and cannot establish that two
/// conforming implementations must produce the same architectural result.
/// Conditional results are eligible only when their recorded requirements
/// are among the profile facts and explicit operands that this generator
/// actually fixes. State and concurrency dependencies are screened separately
/// by each shape classifier below.
fn integer_alu_result_contract_is_eligible_for_random_alu(
    contract: &InstructionResultContract,
) -> bool {
    let uniqueness = &contract.uniqueness;
    let requirements_are_supported = uniqueness.requirements.iter().all(|requirement| {
        matches!(
            requirement,
            InstructionResultRequirement::SameXlen
                | InstructionResultRequirement::SameIsaExtensions
                | InstructionResultRequirement::SameExplicitOperandValues
        )
    });
    contract.is_complete()
        && uniqueness.is_normatively_supported()
        && requirements_are_supported
        && match uniqueness.classification {
            InstructionResultUniquenessClass::NormativelyUnique => {
                uniqueness.requirements.is_empty()
            }
            InstructionResultUniquenessClass::ConditionallyUnique => {
                !uniqueness.requirements.is_empty()
            }
            InstructionResultUniquenessClass::Unknown
            | InstructionResultUniquenessClass::ArchitecturallyVariable => false,
        }
}

/// Require catalog-sourced semantic evidence that a width-state witness has
/// one normative result for fixed explicit operands, XLEN, and extension
/// profile. This stricter check is deliberately limited to constructing the
/// cross-width relation; it does not gate ordinary randomized ALU slots.
fn integer_alu_result_contract_is_deterministic(contract: &InstructionResultContract) -> bool {
    contract.is_complete()
        && contract.uniqueness.is_normatively_supported()
        && contract.uniqueness.requirements.iter().all(|requirement| {
            matches!(
                requirement,
                InstructionResultRequirement::SameXlen
                    | InstructionResultRequirement::SameIsaExtensions
                    | InstructionResultRequirement::SameExplicitOperandValues
            )
        })
}

/// The ordinary ALU emitter chooses GPRs from x5..x31. Admit catalog register
/// restrictions only when every register in that pool satisfies them; this
/// keeps compressed aliases such as C.MV safe without adding opcode-specific
/// register rules.
fn ordinary_register_constraint_is_supported(
    operand: &riscv_instruction_schema::Operand,
    isa_base: ISABase,
) -> bool {
    let Some(restriction) = operand.restrictions_for(isa_base) else {
        return true;
    };
    !restriction.odd_only
        && restriction.multiple_of.is_none_or(|multiple| multiple == 1)
        && restriction
            .min_max
            .is_none_or(|(minimum, maximum)| minimum <= 5 && maximum >= 31)
        && !restriction
            .forbidden_values
            .iter()
            .any(|value| (5..=31).contains(value))
}

/// Reject assembly formats with a hidden fixed operand (for example `sp`) or
/// syntax that the positional ALU binder cannot represent. Reconstructing the
/// normalized template from catalog placeholders is independent of opcode
/// spelling and makes the actual emitter contract explicit.
fn plain_assembly_operand_template(mnemonic: &str, pattern: &str, placeholders: &[&str]) -> bool {
    if placeholders.is_empty() {
        return false;
    }
    let operands = placeholders
        .iter()
        .map(|operand| format!("{{{operand}}}"))
        .collect::<Vec<_>>()
        .join(", ");
    let expected = format!("{mnemonic} {operands}");
    pattern == expected.as_str()
}

/// Extract operand placeholders from a normalized assembly format. Malformed,
/// nested, or unmatched braces fail closed instead of making a hidden syntax
/// operand look like an ordinary GPR instruction.
fn assembly_placeholders(pattern: &str) -> Option<Vec<&str>> {
    let mut placeholders = Vec::new();
    let mut chars = pattern.char_indices().peekable();
    while let Some((index, character)) = chars.next() {
        match character {
            '{' => {
                let start = index + character.len_utf8();
                let mut end = None;
                for (position, next) in chars.by_ref() {
                    match next {
                        '{' => return None,
                        '}' => {
                            end = Some(position);
                            break;
                        }
                        _ => {}
                    }
                }
                let end = end?;
                let name = pattern.get(start..end)?;
                if name.is_empty() || name.bytes().any(|byte| byte.is_ascii_whitespace()) {
                    return None;
                }
                placeholders.push(name);
            }
            '}' => return None,
            _ => {}
        }
    }
    Some(placeholders)
}

/// Whether a catalog record has the exact scalar FP dataflow shape implemented
/// by `fp-rounding`: two or three FP sources, one FP destination, and dynamic
/// rounding. Other FP instructions remain reportable but unmodelled by this
/// slot until their inputs and effects are explicitly constructed.
fn catalog_fp_rounding_shape(
    instruction: &riscv_instruction_schema::Instruction,
    xlen: XLen,
    flen_bits: Option<u16>,
) -> bool {
    let isa_base = match xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    if !instruction.isa_bases.contains(&isa_base)
        || instruction.memory_access.is_some()
        || instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.semantics.concurrency.is_some()
        || !instruction.semantics.touches_floating_point
        || instruction.semantics.touches_vector_registers
    {
        return false;
    }
    let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
        return false;
    };
    if pattern.split_whitespace().next() != Some(instruction.name.as_str()) {
        return false;
    }
    let Some(placeholders) = assembly_placeholders(pattern) else {
        return false;
    };

    let mut destination = None;
    let mut sources = BTreeSet::new();
    let mut formats = Vec::new();
    let mut round_mode = None;
    for operand in &instruction.operands {
        match (&operand.kind, operand.usage(instruction)) {
            (OperandKind::Register(register), OperandUsage::Destination)
                if register.bank == RegisterBank::FloatingPoint && destination.is_none() =>
            {
                destination = Some(operand.name.as_str());
                formats.push(
                    instruction
                        .semantics
                        .floating_point_operand_formats
                        .get(&operand.name),
                );
            }
            (OperandKind::Register(register), OperandUsage::Source)
                if register.bank == RegisterBank::FloatingPoint =>
            {
                sources.insert(operand.name.as_str());
                formats.push(
                    instruction
                        .semantics
                        .floating_point_operand_formats
                        .get(&operand.name),
                );
            }
            (OperandKind::RoundMode, _) if round_mode.is_none() => {
                round_mode = Some(operand.name.as_str());
            }
            _ => return false,
        }
    }
    let Some(destination) = destination else {
        return false;
    };
    let Some(round_mode) = round_mode else {
        return false;
    };
    if !(2..=3).contains(&sources.len())
        || placeholders.len() != sources.len() + 2
        || placeholders.first().copied() != Some(destination)
        || placeholders.last().copied() != Some(round_mode)
        || placeholders[1..placeholders.len() - 1]
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != sources
        || formats.len() != sources.len() + 1
        || formats.iter().any(Option::is_none)
    {
        return false;
    }
    let Some(format) = formats[0] else {
        return false;
    };
    if formats.iter().any(|candidate| *candidate != Some(format)) {
        return false;
    }
    match format {
        FloatingPointOperandFormat::Binary32 => matches!(flen_bits, Some(32 | 64 | 128)),
        // Zfh arithmetic uses the same observed FLEN-wide FP register file.
        // The fragment seeds exact half values through `fcvt.h.s`, so it does
        // not need an unmodeled half-register transfer path.
        FloatingPointOperandFormat::Binary16 => matches!(flen_bits, Some(32 | 64 | 128)),
        FloatingPointOperandFormat::Binary64 => matches!(flen_bits, Some(64 | 128)),
        FloatingPointOperandFormat::Binary128 => flen_bits == Some(128),
        FloatingPointOperandFormat::BFloat16 | FloatingPointOperandFormat::VectorSew => false,
    }
}

/// Whether a catalog record is a scalar `fclass.<format>` operation with one
/// ordinary GPR destination and one initialized FP source, and no other
/// operands or architectural effects. The catalog's operand-format metadata
/// is authoritative, so this also admits future catalogued formats such as
/// half and quad precision when the request and execution profile support
/// them.
fn catalog_fp_to_gpr_classification_shape(
    instruction: &riscv_instruction_schema::Instruction,
    xlen: XLen,
    flen_bits: Option<u16>,
) -> bool {
    let isa_base = match xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    if !instruction.isa_bases.contains(&isa_base)
        || instruction.memory_access.is_some()
        || instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.semantics.concurrency.is_some()
        || !instruction.semantics.touches_floating_point
        || instruction.semantics.touches_vector_registers
        || instruction.operands.len() != 2
    {
        return false;
    }
    let mut destination = None;
    let mut source = None;
    for operand in &instruction.operands {
        match (&operand.kind, operand.usage(instruction)) {
            (OperandKind::Register(register), OperandUsage::Destination)
                if register.bank == RegisterBank::Integer && destination.is_none() =>
            {
                destination = Some(operand.name.as_str());
            }
            (OperandKind::Register(register), OperandUsage::Source)
                if register.bank == RegisterBank::FloatingPoint && source.is_none() =>
            {
                source = Some(operand.name.as_str());
            }
            _ => return false,
        }
    }
    let (Some(destination), Some(source)) = (destination, source) else {
        return false;
    };
    let formats = &instruction.semantics.floating_point_operand_formats;
    if formats.len() != 1 {
        return false;
    }
    let Some(format) = formats.get(source) else {
        return false;
    };
    let minimum_flen = match format {
        FloatingPointOperandFormat::Binary16 | FloatingPointOperandFormat::BFloat16 => 32,
        FloatingPointOperandFormat::Binary32 => 32,
        FloatingPointOperandFormat::Binary64 => 64,
        FloatingPointOperandFormat::Binary128 => 128,
        FloatingPointOperandFormat::VectorSew => return false,
    };
    if flen_bits.is_none_or(|flen| flen < minimum_flen) {
        return false;
    }
    let AssemblySyntax::Format(pattern) = &instruction.assembly_syntax else {
        return false;
    };
    let Some(placeholders) = assembly_placeholders(pattern) else {
        return false;
    };
    pattern.split_whitespace().next() == Some(instruction.name.as_str())
        && placeholders.len() == 2
        && placeholders[0] == destination
        && placeholders[1] == source
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogVectorIntegerShape {
    /// Architectural operand names in the order required by the catalog's
    /// assembly template, excluding the implicit mask selector.
    assembly_operands: Vec<String>,
    required_sew: u16,
}

/// Extract the ordered architectural operands from the declarative
/// `format!` call embedded in a catalog RustCode template. This deliberately
/// accepts only simple comma-separated encoded operands plus the optional
/// trailing `vm_suffix`; all other programmatic syntax needs an explicit
/// capsule model before it can be emitted here.
fn catalog_vector_assembly_operands(
    instruction: &riscv_instruction_schema::Instruction,
) -> Option<Vec<String>> {
    let AssemblySyntax::RustCode(source) = &instruction.assembly_syntax else {
        return None;
    };
    let format_source = source.split_once("format!(\"")?.1;
    let (template, _) = format_source.split_once("\")")?;

    let mut encoded_names = BTreeMap::new();
    for line in source.lines().map(str::trim) {
        let Some(assignment) = line.strip_prefix("let ") else {
            continue;
        };
        let Some(assignment) = assignment.strip_suffix(';') else {
            continue;
        };
        let Some((encoded_name, expression)) = assignment.split_once(" = ") else {
            continue;
        };
        let Some(operand_name) = expression.strip_suffix(".encode_asm()") else {
            continue;
        };
        if encoded_name.is_empty()
            || operand_name.is_empty()
            || encoded_names
                .insert(encoded_name.to_string(), operand_name.to_string())
                .is_some()
        {
            return None;
        }
    }

    let (mnemonic, formatted_operands) = template.split_once(' ')?;
    if mnemonic != instruction.name {
        return None;
    }
    let formatted_operands = if let Some(prefix) = formatted_operands.strip_suffix("{vm_suffix}") {
        prefix
    } else {
        formatted_operands
    };
    if formatted_operands.contains("{vm_suffix}") {
        return None;
    }

    formatted_operands
        .split(',')
        .map(|operand| {
            let placeholder = operand.trim();
            let encoded_name = placeholder.strip_prefix('{')?.strip_suffix('}')?;
            if encoded_name.is_empty() {
                return None;
            }
            encoded_names.get(encoded_name).cloned()
        })
        .collect()
}

/// Classify the exact vector integer forms supported by the
/// frozen-array capsule. The operand ordering comes from the catalog's actual
/// assembly template, so less common MAC forms remain eligible when they fit
/// the same initialized register contract. Forms with hidden FP, widening, or
/// saturation-state effects remain outside this contract.
fn catalog_vector_integer_shape(
    instruction: &riscv_instruction_schema::Instruction,
    xlen: XLen,
) -> Option<CatalogVectorIntegerShape> {
    let isa_base = match xlen {
        XLen::X32 => ISABase::RV32,
        XLen::X64 => ISABase::RV64,
    };
    if !instruction.isa_bases.contains(&isa_base)
        || instruction.memory_access.is_some()
        || instruction.semantics.csr.is_some()
        || instruction.semantics.control_flow.is_some()
        || instruction.semantics.concurrency.is_some()
        || !instruction.semantics.touches_vector_registers
        || instruction.semantics.touches_floating_point
        || !instruction
            .semantics
            .floating_point_operand_formats
            .is_empty()
        || !matches!(&instruction.assembly_syntax, AssemblySyntax::RustCode(_))
    {
        return None;
    }
    let Some((_, form)) = instruction.name.rsplit_once('.') else {
        return None;
    };
    if !matches!(form, "vv" | "vx" | "vi") {
        return None;
    }
    let operation = instruction.name.split('.').next().unwrap_or_default();
    // Vector FP instructions are not consistently marked as scalar-FP effects
    // in the source catalog. Their architectural operation families still
    // identify them. Widening forms need LMUL-aware register groups, while
    // saturating forms also update vxsat, which this capsule does not expose.
    // Comparison and carry-out operations write mask destinations whose tail
    // bits are not covered by this full-vector result contract. In contrast,
    // vmul* writes ordinary vector elements and remains eligible.
    if [
        "vf", "vfw", "vfn", "vmf", "vw", "vsad", "vss", "vaad", "vas", "vsmul", "vms", "vmadc",
    ]
    .iter()
    .any(|prefix| operation.starts_with(prefix))
    {
        return None;
    }

    let mut expected = BTreeSet::from(["vd", "vs2"]);
    match form {
        "vv" => {
            expected.insert("vs1");
        }
        "vx" => {
            expected.insert("xs1");
        }
        "vi" => {
            expected.insert("imm");
        }
        _ => unreachable!(),
    }
    expected.insert("vm");
    let actual = instruction
        .operands
        .iter()
        .map(|operand| operand.name.as_str())
        .collect::<BTreeSet<_>>();
    if actual != expected || actual.len() != instruction.operands.len() {
        return None;
    }

    let is_register = |name: &str, bank, usage| {
        instruction.operands.iter().any(|operand| {
            operand.name == name
                && operand.usage(instruction) == usage
                && matches!(&operand.kind, OperandKind::Register(register) if register.bank == bank)
        })
    };
    if !is_register("vd", RegisterBank::Vector, OperandUsage::Destination)
        || !is_register("vs2", RegisterBank::Vector, OperandUsage::Source)
        || (form == "vv" && !is_register("vs1", RegisterBank::Vector, OperandUsage::Source))
        || (form == "vx" && !is_register("xs1", RegisterBank::Integer, OperandUsage::Source))
    {
        return None;
    }
    let vm_valid = instruction.operands.iter().any(|operand| {
        operand.name == "vm"
            && matches!(
                &operand.kind,
                OperandKind::Immediate(spec) if spec.kind == ImmediateKind::Unsigned
            )
            && operand.bit_length_for(isa_base) == 1
    });
    if !vm_valid {
        return None;
    }
    if form == "vi" {
        let immediate_valid = instruction.operands.iter().any(|operand| {
            operand.name == "imm"
                && matches!(
                    &operand.kind,
                    OperandKind::Immediate(spec)
                        if match spec.kind {
                            ImmediateKind::Signed => operand.bit_length_for(isa_base) >= 3,
                            ImmediateKind::Unsigned => operand.bit_length_for(isa_base) >= 2,
                            _ => false,
                        }
                )
        });
        if !immediate_valid {
            return None;
        }
    }
    let assembly_operands = catalog_vector_assembly_operands(instruction)?;
    let expected_assembly_operands = expected
        .into_iter()
        .filter(|operand| *operand != "vm")
        .map(str::to_string)
        .collect::<BTreeSet<_>>();
    if assembly_operands.iter().cloned().collect::<BTreeSet<_>>() != expected_assembly_operands
        || assembly_operands.len() != expected_assembly_operands.len()
    {
        return None;
    }

    Some(CatalogVectorIntegerShape {
        assembly_operands,
        required_sew: if operation.starts_with("vclmul") {
            64
        } else {
            32
        },
    })
}

/// Resolve deterministic GPR/immediate inputs for RV64 word-result encodings
/// where catalog encoding fields let us construct an output with bit 31 set.
/// This makes sign-extension observable to a later XLEN-wide consumer. The
/// matcher uses opcode/function categories and sourced result contracts rather
/// than mnemonic spellings; unsupported/future word encodings fail closed until
/// their result width and witness are represented.
pub(super) fn width_state_transition_input_witness(
    mnemonic: &str,
    xlen: XLen,
) -> Option<WidthStateTransitionInputWitness> {
    if xlen != XLen::X64 {
        return None;
    }
    let instruction = checked_in_instruction_catalog()
        .iter()
        .find(|instruction| instruction.name.eq_ignore_ascii_case(mnemonic))?;
    catalog_word_result_transition_input_witness(instruction)
}

fn catalog_word_result_transition_input_witness(
    instruction: &Instruction,
) -> Option<WidthStateTransitionInputWitness> {
    if !instruction.isa_bases.contains(&ISABase::RV64)
        || instruction.isa_bases.contains(&ISABase::RV32)
        || instruction.semantics.result_dataflow.get("xd")
            != Some(&InstructionResultDataflowStatus::Analyzed)
    {
        return None;
    }
    let contract = instruction.semantics.result_contracts.get("xd")?;
    if !integer_alu_result_contract_is_deterministic(contract) {
        return None;
    }
    let pattern = instruction
        .encoding
        .as_ref()?
        .form_for(ISABase::RV64)?
        .match_pattern
        .as_str();
    if pattern.len() != 32 || !pattern.bytes().all(|bit| matches!(bit, b'0' | b'1' | b'-')) {
        return None;
    }
    let opcode = &pattern[25..32];
    let funct7 = &pattern[0..7];
    let funct3 = &pattern[17..20];

    // The OP-32 encoding contract is architectural: these exact funct fields
    // have legal source patterns that make the produced low word's sign bit
    // one. Values are encoded as unsigned bit patterns; the caller emits them
    // as RV64 GPR setup values before the focused target instruction.
    let (left, right, immediate, word_result) = match (opcode, funct7, funct3) {
        // ADDW and SUBW: 0x8000_0000 +/- 0 retains the sign bit.
        ("0111011", "0000000", "000") | ("0111011", "0100000", "000") => {
            (0x8000_0000, 0, None, 0x8000_0000)
        }
        // SLLW: bit zero shifted to bit 31. SRLW/SRAW with shift zero retain
        // a set sign bit; the shift amount is read from rs2[4:0].
        ("0111011", "0000000", "001") => (1, 31, None, 0x8000_0000),
        ("0111011", "0000000", "101")
        | ("0111011", "0100000", "101")
        // ROLW/RORW with a zero shift preserve the sign bit.
        | ("0111011", "0110000", "001")
        | ("0111011", "0110000", "101") => {
            (0x8000_0000, 0, None, 0x8000_0000)
        }
        // XORW/ORW with zero and ANDW with an all-ones low word preserve the
        // input sign bit while retaining the architectural word-result form.
        ("0111011", "0000000", "100") | ("0111011", "0000000", "110") => {
            (0x8000_0000, 0, None, 0x8000_0000)
        }
        ("0111011", "0000000", "111") => {
            (0xffff_ffff, 0xffff_ffff, None, 0xffff_ffff)
        }
        // OP-IMM-32 signed add with zero, and immediate shifts chosen to
        // produce/retain bit 31. The fixed function fields distinguish these
        // architectural categories without tying the query to mnemonics.
        ("0011011", "-------", "000") => {
            (0x8000_0000, 0, Some(0), 0x8000_0000)
        }
        ("0011011", "0000000", "001") => (1, 0, Some(31), 0x8000_0000),
        ("0011011", "0000000", "101") | ("0011011", "0100000", "101") => {
            (0x8000_0000, 0, Some(0), 0x8000_0000)
        }
        // MULW and DIV[U]W retain 0x8000_0000. REM[U]W by zero returns the
        // dividend under the M-extension's architecturally defined rule.
        ("0111011", "0000001", "000") => (0x8000_0000, 1, None, 0x8000_0000),
        ("0111011", "0000001", "100" | "101") => {
            (0x8000_0000, 1, None, 0x8000_0000)
        }
        ("0111011", "0000001", "110" | "111") => {
            (0x8000_0000, 0, None, 0x8000_0000)
        }
        _ => return None,
    };
    Some(WidthStateTransitionInputWitness {
        left,
        right,
        immediate,
        word_result,
    })
}

fn all_integer_alu_operations(xlen: XLen) -> &'static [&'static str] {
    static RV32: OnceLock<Vec<&'static str>> = OnceLock::new();
    static RV64: OnceLock<Vec<&'static str>> = OnceLock::new();
    let cache = match xlen {
        XLen::X32 => &RV32,
        XLen::X64 => &RV64,
    };
    cache
        .get_or_init(|| {
            let isa_base = match xlen {
                XLen::X32 => ISABase::RV32,
                XLen::X64 => ISABase::RV64,
            };
            checked_in_instruction_catalog()
                .iter()
                .filter(|instruction| {
                    instruction.isa_bases.contains(&isa_base)
                        && (integer_alu_shape_for_instruction(instruction, xlen).is_some()
                            || focused_integer_alu_shape_for_instruction(instruction, xlen)
                                .is_some())
                })
                .map(|instruction| instruction.name.as_str())
                .collect()
        })
        .as_slice()
}

fn atomic_width_suffix(width_bytes: u8, xlen: XLen) -> Option<&'static str> {
    match (width_bytes, xlen) {
        (1, _) => Some("b"),
        (2, _) => Some("h"),
        (4, _) => Some("w"),
        (8, XLen::X64) => Some("d"),
        _ => None,
    }
}
