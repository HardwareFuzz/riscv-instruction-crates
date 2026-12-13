//! Execution semantics, sequence hints and runtime operand reflection.
//!
//! Generated instructions implement the traits in this module directly from
//! schema metadata. Consumers can inspect and rewrite operands, derive memory
//! footprints and construct semantic setup capsules without parsing formatted
//! assembly.

use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::{
    AsmDecodeWithContext, AsmEncode, ConditionalBranchControlFlowScenario,
    ConditionalBranchOperandScenario, CsrAccessScenario, CsrReadResultPortability,
    CsrSequenceOperand, DirectJumpControlFlowScenario, DirectJumpLinkScenario, FLen,
    IndirectJumpControlFlowScenario, IndirectJumpRegisterScenario, InstructionSequence,
    IntegerRegister, IsaDecodeContext, LoadImmediatePurpose, PseudoInstruction, Random,
    RandomConfig, RandomGenerationError, RegisterBank, RegisterRenderStyle, RegisterSegments,
    ScalarFloatingPointBoxingPattern, ScalarFloatingPointValuePattern, ValidatedValue, VectorLmul,
    VectorOperandValuePattern, VectorRegisterGroupRelationship, VectorTypeImmediate, XLen,
    XLenAddress, XLenImmediate, sample_scalar_floating_point_bits,
    sample_scalar_floating_point_bits_with_nan_strategy,
};

/// Generate a complete typed execution sequence for one target value.
pub trait RandomInstructionSequence {
    type Output;
    fn random_sequence_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<InstructionSequence<Self::Output>, RandomGenerationError>;
}

/// Fixed IEEE-family format interpreted from a scalar floating-point register operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarFloatingPointFormat {
    Binary16,
    BFloat16,
    Binary32,
    Binary64,
    Binary128,
}

/// Format contract for one scalar floating-point register operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FloatingPointOperandFormat {
    Fixed(ScalarFloatingPointFormat),
    /// The operand is interpreted using the active vector SEW. This is distinct from any fixed
    /// scalar suffix and must be resolved by the vector execution capsule.
    VectorSew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FloatingPointOperandFormatHint {
    pub operand_name: &'static str,
    pub format: FloatingPointOperandFormat,
}

/// Runtime hints used when assembling a safe random instruction sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CsrAccessKind {
    Swap,
    SetBits,
    ClearBits,
}

impl CsrAccessKind {
    pub const fn always_writes(self) -> bool {
        matches!(self, Self::Swap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsrWriteSequenceSetup {
    pub csr: CsrSequenceOperand,
    pub access_kind: CsrAccessKind,
    /// Register source used by CSRRW/CSRRS/CSRRC, or `None` for immediate CSR
    /// forms. Immediate forms still need the same state-preservation capsule.
    pub rs1: Option<IntegerRegister>,
    /// Encoded five-bit source used by CSRRWI/CSRRSI/CSRRCI.
    pub immediate_source: Option<u8>,
    /// Whether the encoded register/immediate source is currently zero. This
    /// suppresses set/clear writes; swap forms still write even when true.
    pub write_source_is_zero: bool,
}

/// A direct PC-relative control-flow instruction whose target is represented
/// by an encoded immediate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectControlFlowSequenceSetup {
    pub mnemonic: &'static str,
    pub offset: i32,
    pub link_register: Option<IntegerRegister>,
    pub link_operand_name: Option<&'static str>,
}

/// Architectural indirect-jump form, kept typed so sequence generation does
/// not infer link semantics or instruction length from rendered assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndirectControlFlowSequenceOperation {
    Jalr,
    CompressedJumpRegister,
    CompressedJumpAndLinkRegister,
}

impl IndirectControlFlowSequenceOperation {
    const fn mnemonic(self) -> &'static str {
        match self {
            Self::Jalr => "jalr",
            Self::CompressedJumpRegister => "c.jr",
            Self::CompressedJumpAndLinkRegister => "c.jalr",
        }
    }
}

/// Fully structured target/link metadata for one indirect control-flow target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndirectControlFlowSequenceSetup {
    pub operation: IndirectControlFlowSequenceOperation,
    pub target_register: IntegerRegister,
    pub target_operand_name: Option<&'static str>,
    pub link_register: IntegerRegister,
    pub link_operand_name: Option<&'static str>,
}

/// Operand-width and signedness class for scalar integer divide/remainder instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegerDivisionOperation {
    Signed,
    Unsigned,
    SignedWord,
    UnsignedWord,
}

/// Operation and architectural input width for scalar integer add/subtract instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerAddSubOperation {
    Add,
    Subtract,
    AddWord,
    SubtractWord,
}

impl IntegerAddSubOperation {
    const fn is_add(self) -> bool {
        matches!(self, Self::Add | Self::AddWord)
    }

    const fn is_word(self) -> bool {
        matches!(self, Self::AddWord | Self::SubtractWord)
    }

    const fn operand_bits(self, config: &RandomConfig) -> u8 {
        if self.is_word() {
            32
        } else {
            config.xlen_bits()
        }
    }
}

/// Signedness class for scalar integer less-than instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerComparisonOperation {
    Signed,
    Unsigned,
}

/// Architectural multiplication result class and operand signedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerMultiplyOperation {
    Low,
    SignedHigh,
    SignedUnsignedHigh,
    UnsignedHigh,
    LowWord,
}

impl IntegerMultiplyOperation {
    const fn is_word(self) -> bool {
        matches!(self, Self::LowWord)
    }

    const fn operand_bits(self, config: &RandomConfig) -> u8 {
        if self.is_word() {
            32
        } else {
            config.xlen_bits()
        }
    }
}

/// Operation and architectural input width for scalar register shifts, rotates,
/// and Zbs single-bit operations whose index comes from a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerShiftOperation {
    LogicalLeft,
    LogicalRight,
    ArithmeticRight,
    RotateLeft,
    RotateRight,
    LogicalLeftWord,
    LogicalRightWord,
    ArithmeticRightWord,
    RotateLeftWord,
    RotateRightWord,
    BitClear,
    BitExtract,
    BitInvert,
    BitSet,
}

impl IntegerShiftOperation {
    const fn is_word(self) -> bool {
        matches!(
            self,
            Self::LogicalLeftWord
                | Self::LogicalRightWord
                | Self::ArithmeticRightWord
                | Self::RotateLeftWord
                | Self::RotateRightWord
        )
    }

    const fn operand_bits(self, config: &RandomConfig) -> u8 {
        if self.is_word() {
            32
        } else {
            config.xlen_bits()
        }
    }
}

/// Exact architectural operation for the 16 checked-in instructions carrying
/// a `ShiftAmount` immediate operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerShamtOperation {
    RotateRight,
    RotateRightWord,
    CompressedLogicalLeft,
    CompressedLogicalRight,
    CompressedArithmeticRight,
    LogicalLeft,
    LogicalLeftWord,
    LogicalRight,
    LogicalRightWord,
    ArithmeticRight,
    ArithmeticRightWord,
    ShiftLeftUnsignedWord,
    BitClear,
    BitExtract,
    BitInvert,
    BitSet,
}

impl IntegerShamtOperation {
    const fn is_compressed(self) -> bool {
        matches!(
            self,
            Self::CompressedLogicalLeft
                | Self::CompressedLogicalRight
                | Self::CompressedArithmeticRight
        )
    }

    const fn is_word(self) -> bool {
        matches!(
            self,
            Self::RotateRightWord
                | Self::LogicalLeftWord
                | Self::LogicalRightWord
                | Self::ArithmeticRightWord
        )
    }

    const fn supports_word_high_bits_noise(self) -> bool {
        self.is_word() || matches!(self, Self::ShiftLeftUnsignedWord)
    }

    const fn amount_width(self, config: &RandomConfig) -> u8 {
        if self.is_word() {
            32
        } else {
            config.xlen_bits()
        }
    }

    const fn source_operand_name(self) -> &'static str {
        if self.is_compressed() { "xd" } else { "xs1" }
    }
}

/// Exact architectural operation for the remaining dependency-safe plain
/// two-source integer instructions with operation-specific value relationships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerBitManipOperation {
    And,
    Or,
    Xor,
    AndNot,
    OrNot,
    Xnor,
    AddUnsignedWord,
    ShiftOneAdd,
    ShiftOneAddUnsignedWord,
    ShiftTwoAdd,
    ShiftTwoAddUnsignedWord,
    ShiftThreeAdd,
    ShiftThreeAddUnsignedWord,
    MaximumSigned,
    MaximumUnsigned,
    MinimumSigned,
    MinimumUnsigned,
    CarrylessMultiplyLow,
    CarrylessMultiplyHigh,
    CarrylessMultiplyReversed,
    ConditionalZeroIfEqualZero,
    ConditionalZeroIfNotEqualZero,
}

impl IntegerBitManipOperation {
    const fn is_boolean(self) -> bool {
        matches!(
            self,
            Self::And | Self::Or | Self::Xor | Self::AndNot | Self::OrNot | Self::Xnor
        )
    }

    const fn is_address_generation(self) -> bool {
        matches!(
            self,
            Self::AddUnsignedWord
                | Self::ShiftOneAdd
                | Self::ShiftOneAddUnsignedWord
                | Self::ShiftTwoAdd
                | Self::ShiftTwoAddUnsignedWord
                | Self::ShiftThreeAdd
                | Self::ShiftThreeAddUnsignedWord
        )
    }

    const fn is_unsigned_word(self) -> bool {
        matches!(
            self,
            Self::AddUnsignedWord
                | Self::ShiftOneAddUnsignedWord
                | Self::ShiftTwoAddUnsignedWord
                | Self::ShiftThreeAddUnsignedWord
        )
    }

    const fn is_signed_minmax(self) -> bool {
        matches!(self, Self::MaximumSigned | Self::MinimumSigned)
    }

    const fn is_unsigned_minmax(self) -> bool {
        matches!(self, Self::MaximumUnsigned | Self::MinimumUnsigned)
    }

    const fn is_carryless_multiply(self) -> bool {
        matches!(
            self,
            Self::CarrylessMultiplyLow
                | Self::CarrylessMultiplyHigh
                | Self::CarrylessMultiplyReversed
        )
    }

    const fn is_conditional_zero(self) -> bool {
        matches!(
            self,
            Self::ConditionalZeroIfEqualZero | Self::ConditionalZeroIfNotEqualZero
        )
    }
}

/// Exact architectural operation for unary Zbb/Zbkb count, extension, and permutation targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerUnaryBitManipOperation {
    CountLeadingZeros,
    CountLeadingZerosWord,
    CountTrailingZeros,
    CountTrailingZerosWord,
    PopulationCount,
    PopulationCountWord,
    OrCombineBytes,
    ReverseBytes,
    SignExtendByte,
    SignExtendHalfword,
    ZeroExtendHalfword,
    ReverseBitsInBytes,
    Zip,
    Unzip,
}

impl IntegerUnaryBitManipOperation {
    const fn is_count(self) -> bool {
        matches!(
            self,
            Self::CountLeadingZeros
                | Self::CountLeadingZerosWord
                | Self::CountTrailingZeros
                | Self::CountTrailingZerosWord
                | Self::PopulationCount
                | Self::PopulationCountWord
        )
    }

    const fn is_word_count(self) -> bool {
        matches!(
            self,
            Self::CountLeadingZerosWord | Self::CountTrailingZerosWord | Self::PopulationCountWord
        )
    }

    const fn is_byte_permutation(self) -> bool {
        matches!(
            self,
            Self::OrCombineBytes | Self::ReverseBytes | Self::ReverseBitsInBytes
        )
    }

    const fn is_bit_permutation(self) -> bool {
        matches!(
            self,
            Self::ReverseBytes | Self::ReverseBitsInBytes | Self::Zip | Self::Unzip
        )
    }

    const fn is_extension(self) -> bool {
        matches!(
            self,
            Self::SignExtendByte | Self::SignExtendHalfword | Self::ZeroExtendHalfword
        )
    }

    const fn is_interleave(self) -> bool {
        matches!(self, Self::Zip | Self::Unzip)
    }
}

/// Exact scalar cryptographic building-block or hash transform operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntegerCryptoOperation {
    Pack,
    PackBytes,
    PackWord,
    CrossbarNibbles,
    CrossbarBytes,
    Sha256Sigma0,
    Sha256Sigma1,
    Sha256Sum0,
    Sha256Sum1,
    Sha512Sigma0,
    Sha512Sigma0High,
    Sha512Sigma0Low,
    Sha512Sigma1,
    Sha512Sigma1High,
    Sha512Sigma1Low,
    Sha512Sum0,
    Sha512Sum0Pair,
    Sha512Sum1,
    Sha512Sum1Pair,
    Sm3P0,
    Sm3P1,
    Aes32DecryptSubBytes,
    Aes32DecryptMixColumns,
    Aes32EncryptSubBytes,
    Aes32EncryptMixColumns,
    Aes64DecryptSubBytes,
    Aes64DecryptMixColumns,
    Aes64EncryptSubBytes,
    Aes64EncryptMixColumns,
    Aes64InverseMixColumns,
    Aes64KeySchedule1,
    Aes64KeySchedule2,
    Sm4EncryptRound,
    Sm4KeySchedule,
}

impl IntegerCryptoOperation {
    const fn is_unary(self) -> bool {
        matches!(
            self,
            Self::Sha256Sigma0
                | Self::Sha256Sigma1
                | Self::Sha256Sum0
                | Self::Sha256Sum1
                | Self::Sha512Sigma0
                | Self::Sha512Sigma1
                | Self::Sha512Sum0
                | Self::Sha512Sum1
                | Self::Sm3P0
                | Self::Sm3P1
                | Self::Aes64InverseMixColumns
                | Self::Aes64KeySchedule1
        )
    }

    const fn is_xperm(self) -> bool {
        matches!(self, Self::CrossbarNibbles | Self::CrossbarBytes)
    }

    const fn is_hash(self) -> bool {
        matches!(
            self,
            Self::Sha256Sigma0
                | Self::Sha256Sigma1
                | Self::Sha256Sum0
                | Self::Sha256Sum1
                | Self::Sha512Sigma0
                | Self::Sha512Sigma0High
                | Self::Sha512Sigma0Low
                | Self::Sha512Sigma1
                | Self::Sha512Sigma1High
                | Self::Sha512Sigma1Low
                | Self::Sha512Sum0
                | Self::Sha512Sum0Pair
                | Self::Sha512Sum1
                | Self::Sha512Sum1Pair
                | Self::Sm3P0
                | Self::Sm3P1
        )
    }

    const fn is_rv32_sha512_pair(self) -> bool {
        matches!(
            self,
            Self::Sha512Sigma0High
                | Self::Sha512Sigma0Low
                | Self::Sha512Sigma1High
                | Self::Sha512Sigma1Low
                | Self::Sha512Sum0Pair
                | Self::Sha512Sum1Pair
        )
    }

    const fn is_cipher(self) -> bool {
        matches!(
            self,
            Self::Aes32DecryptSubBytes
                | Self::Aes32DecryptMixColumns
                | Self::Aes32EncryptSubBytes
                | Self::Aes32EncryptMixColumns
                | Self::Aes64DecryptSubBytes
                | Self::Aes64DecryptMixColumns
                | Self::Aes64EncryptSubBytes
                | Self::Aes64EncryptMixColumns
                | Self::Aes64InverseMixColumns
                | Self::Aes64KeySchedule1
                | Self::Aes64KeySchedule2
                | Self::Sm4EncryptRound
                | Self::Sm4KeySchedule
        )
    }

    const fn uses_byte_select(self) -> bool {
        matches!(
            self,
            Self::Aes32DecryptSubBytes
                | Self::Aes32DecryptMixColumns
                | Self::Aes32EncryptSubBytes
                | Self::Aes32EncryptMixColumns
                | Self::Sm4EncryptRound
                | Self::Sm4KeySchedule
        )
    }

    const fn uses_aes_key_schedule_round(self) -> bool {
        matches!(self, Self::Aes64KeySchedule1)
    }

    const fn is_aes_key_schedule(self) -> bool {
        matches!(self, Self::Aes64KeySchedule1 | Self::Aes64KeySchedule2)
    }

    const fn has_rv64_word_semantics(self) -> bool {
        matches!(
            self,
            Self::PackWord
                | Self::Sha256Sigma0
                | Self::Sha256Sigma1
                | Self::Sha256Sum0
                | Self::Sha256Sum1
                | Self::Sm3P0
                | Self::Sm3P1
                | Self::Sm4EncryptRound
                | Self::Sm4KeySchedule
        )
    }
}

/// Structured operation and current encoded shamt for one immediate target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegerShamtSequenceSetup {
    pub operation: IntegerShamtOperation,
    pub amount: u32,
}

/// Semantic class of a plain scalar integer instruction whose register operands may be safely
/// rewritten by a cross-instruction dependency strategy.
///
/// This is an explicit allow-list emitted from the instruction catalog. Instructions with
/// memory, CSR, control-flow, privileged, vector, or exact setup/restore contracts deliberately
/// return no class even if they happen to expose source and destination registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScalarIntegerDependencyClass {
    Arithmetic,
    Comparison,
    Multiplication,
    Logical,
    Shift,
    BitManipulation,
    Conditional,
    Cryptography,
}

impl IntegerDivisionOperation {
    const fn is_signed(self) -> bool {
        matches!(self, Self::Signed | Self::SignedWord)
    }

    const fn is_word(self) -> bool {
        matches!(self, Self::SignedWord | Self::UnsignedWord)
    }

    const fn operand_bits(self, config: &RandomConfig) -> u8 {
        if self.is_word() {
            32
        } else {
            config.xlen_bits()
        }
    }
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

/// Typed Zalrsc operation carried from the checked-in instruction catalog into sequence
/// generation. Keeping width and operation kind structured avoids inferring LR/SC behavior from
/// rendered assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LrScSequenceOperation {
    LoadReservedWord,
    LoadReservedDoubleword,
    StoreConditionalWord,
    StoreConditionalDoubleword,
}

impl LrScSequenceOperation {
    const fn width_suffix(self) -> &'static str {
        match self {
            Self::LoadReservedWord | Self::StoreConditionalWord => "w",
            Self::LoadReservedDoubleword | Self::StoreConditionalDoubleword => "d",
        }
    }

    const fn is_load_reserved(self) -> bool {
        matches!(self, Self::LoadReservedWord | Self::LoadReservedDoubleword)
    }
}

/// Operation-level metadata shared by all scalar atomic widths and ordering
/// variants.  This mirrors the frozen catalog semantics without depending on
/// rendered mnemonic spelling in downstream testcase engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AtomicSequenceOperation {
    Swap,
    Add,
    Xor,
    And,
    Or,
    SignedMin,
    SignedMax,
    UnsignedMin,
    UnsignedMax,
    CompareAndSwap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AtomicMemoryOrdering {
    Relaxed,
    Acquire,
    Release,
    AcquireRelease,
}

/// Typed catalog profile for a scalar LR or SC target.  LR/SC is not modeled
/// as an ordinary AMO transition: its architectural outcome additionally
/// depends on a reservation and execution-environment progress contract.
/// Keeping operands, spans, width, and ordering here lets multi-hart runners
/// construct those contracts without recovering facts from mnemonic text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LrScInstructionProfile {
    pub operation: LrScSequenceOperation,
    pub access_width_bytes: u16,
    pub ordering: AtomicMemoryOrdering,
    pub address_operand: String,
    /// `None` for LR; SC supplies the value to conditionally store.
    pub data_operand: Option<String>,
    /// LR destination or SC status destination, respectively.
    pub result_operand: String,
    pub data_register_span: u8,
    pub result_register_span: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicInstructionProfile {
    pub operation: AtomicSequenceOperation,
    pub access_width_bytes: u16,
    /// `None` means ordering is carried by concrete typed aq/rl operands and
    /// must be resolved from the instruction instance, not guessed from the
    /// base catalog mnemonic.
    pub ordering: Option<AtomicMemoryOrdering>,
    pub data_register_span: u8,
    pub destination_register_span: u8,
    pub release_on_success_only: bool,
}

impl AtomicSequenceOperation {
    pub const fn is_compare_and_swap(self) -> bool {
        matches!(self, Self::CompareAndSwap)
    }

    const fn accepts_scenario(self, scenario: crate::AtomicValueScenario) -> bool {
        use crate::AtomicValueScenario as Scenario;

        if self.is_compare_and_swap() {
            return matches!(
                scenario,
                Scenario::CasMatch | Scenario::CasMismatchLowBit | Scenario::CasMismatchHighBit
            );
        }
        match scenario {
            Scenario::CasMatch | Scenario::CasMismatchLowBit | Scenario::CasMismatchHighBit => {
                false
            }
            Scenario::UnsignedWraparound | Scenario::LongCarryPropagation => {
                matches!(self, Self::Add)
            }
            Scenario::SignedMinimumVsZero | Scenario::SignedMaximumVsNegativeOne => {
                matches!(self, Self::SignedMin | Self::SignedMax)
            }
            Scenario::SignedUnsignedOrderDisagreement => matches!(
                self,
                Self::SignedMin | Self::SignedMax | Self::UnsignedMin | Self::UnsignedMax
            ),
            Scenario::EqualOperands => matches!(
                self,
                Self::Swap
                    | Self::Xor
                    | Self::And
                    | Self::Or
                    | Self::SignedMin
                    | Self::SignedMax
                    | Self::UnsignedMin
                    | Self::UnsignedMax
            ),
            Scenario::ComplementaryBits => {
                matches!(self, Self::Swap | Self::Xor | Self::And | Self::Or)
            }
            Scenario::Rv64WordHighBitsNoise
            | Scenario::ZeroIdentity
            | Scenario::AllOnes
            | Scenario::ByteLaneSentinel
            | Scenario::SeededHighEntropy => true,
        }
    }
}

/// Serializable unsigned bit-vector used by atomic planners.  It supports the
/// full AMOCAS.Q width without truncating values to u64 in reports or replay
/// artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AtomicBitValue {
    pub width_bytes: u16,
    pub low: u64,
    pub high: u64,
}

impl AtomicBitValue {
    pub fn new(width_bytes: u16, value: u128) -> Result<Self, RandomGenerationError> {
        if !matches!(width_bytes, 1 | 2 | 4 | 8 | 16) {
            return Err(RandomGenerationError::new(
                "atomic bit value",
                format!("unsupported atomic width {width_bytes} bytes"),
            ));
        }
        let value = value & atomic_width_mask(width_bytes);
        Ok(Self {
            width_bytes,
            low: value as u64,
            high: (value >> 64) as u64,
        })
    }

    pub const fn as_u128(self) -> u128 {
        (self.low as u128) | ((self.high as u128) << 64)
    }

    pub fn truncated(self, width_bytes: u16) -> Result<Self, RandomGenerationError> {
        Self::new(width_bytes, self.as_u128())
    }
}

/// Generator-side inputs for one reproducible single-RMW test.
/// `data_register` and `compare_register` retain full XLEN/pair bits while
/// the initial memory value is truncated to the actual access width. Execution
/// results come from providers and are compared by the differential runner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicTransitionPlan {
    pub operation: AtomicSequenceOperation,
    pub scenario: crate::AtomicValueScenario,
    pub access_width_bytes: u16,
    pub initial_memory: AtomicBitValue,
    pub data_register: AtomicBitValue,
    pub compare_register: Option<AtomicBitValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicRegisterPlan {
    pub relationship: crate::AtomicRegisterRelationship,
    pub address: u8,
    pub data: u8,
    pub destination: u8,
    pub data_span: u8,
    pub destination_span: u8,
}

/// Select a legal family-level register relationship without expanding either
/// configured register range.  Pair starts must be even and every physical
/// register in the span must fit the corresponding configured range.
pub fn plan_atomic_registers<R: rand::Rng>(
    data_span: u8,
    destination_span: u8,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<AtomicRegisterPlan, RandomGenerationError> {
    let memory_base_segments = &config
        .memory_access_config
        .memory_base_register_number_ranges;
    let integer_segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let bases = memory_base_segments
        .numbers()
        .filter(|number| *number != 0)
        .collect::<Vec<_>>();
    let mut data = atomic_register_starts_in_segments(integer_segments, data_span)
        .into_iter()
        .filter(|start| {
            (*start..start.saturating_add(data_span))
                .all(|number| config.integer_register_is_comparable(number))
        })
        .collect::<Vec<_>>();
    if data_span == 1 {
        // x0 is a named architectural constant source for the explicit
        // DataIsZero relationship, not an ordinary value-carrying register.
        data.insert(0, 0);
    }
    let mut destinations = atomic_register_starts_in_segments(integer_segments, destination_span)
        .into_iter()
        .filter(|start| {
            (*start..start.saturating_add(destination_span))
                .all(|number| config.integer_register_is_comparable(number))
        })
        .collect::<Vec<_>>();
    if destination_span == 1 {
        // Likewise, discarding an atomic result into x0 is an explicit
        // DestinationIsZero relationship outside the ordinary writable range.
        destinations.insert(0, 0);
    }
    let mut feasible = Vec::new();

    for relationship in &config.atomic_execution_config.register_relationships {
        for &address in &bases {
            for &data_register in &data {
                for &destination in &destinations {
                    let selected = match relationship {
                        crate::AtomicRegisterRelationship::AllDistinct => {
                            // x0 is a separate requested relationship.  Do
                            // not let an ordinary all-distinct draw consume
                            // it accidentally: its immutable zero value can
                            // make an independently selected nonzero atomic
                            // value scenario unsatisfiable.
                            data_register != 0
                                && destination != 0
                                && !register_spans_overlap(address, 1, data_register, data_span)
                                && !register_spans_overlap(
                                    address,
                                    1,
                                    destination,
                                    destination_span,
                                )
                                && !register_spans_overlap(
                                    data_register,
                                    data_span,
                                    destination,
                                    destination_span,
                                )
                        }
                        crate::AtomicRegisterRelationship::DestinationAliasesData => {
                            data_register != 0
                                && destination == data_register
                                && destination_span == data_span
                        }
                        crate::AtomicRegisterRelationship::DestinationAliasesAddress => {
                            destination == address
                        }
                        crate::AtomicRegisterRelationship::DataAliasesAddress => {
                            data_register == address
                        }
                        crate::AtomicRegisterRelationship::DestinationIsZero => destination == 0,
                        crate::AtomicRegisterRelationship::DataIsZero => data_register == 0,
                        crate::AtomicRegisterRelationship::LowestConfiguredRegisters => {
                            address == *bases.first().unwrap_or(&u8::MAX)
                                && data_register == *data.first().unwrap_or(&u8::MAX)
                                && destination == *destinations.first().unwrap_or(&u8::MAX)
                        }
                        crate::AtomicRegisterRelationship::HighestConfiguredRegisters => {
                            address == *bases.last().unwrap_or(&u8::MAX)
                                && data_register == *data.last().unwrap_or(&u8::MAX)
                                && destination == *destinations.last().unwrap_or(&u8::MAX)
                        }
                    };
                    if selected {
                        feasible.push(AtomicRegisterPlan {
                            relationship: *relationship,
                            address,
                            data: data_register,
                            destination,
                            data_span,
                            destination_span,
                        });
                    }
                }
            }
        }
    }
    if feasible.is_empty() {
        return Err(RandomGenerationError::new(
            "atomic register planner",
            format!(
                "configured base segments {:?}, operand segments {:?}, data span {data_span}, destination span {destination_span}, and relationship domain {:?} contain no legal assignment",
                memory_base_segments.as_slice(),
                integer_segments.as_slice(),
                config.atomic_execution_config.register_relationships
            ),
        ));
    }
    let index = crate::choose_generation_candidate_index(
        rng,
        config,
        feasible.len(),
        "atomic-register-relationship",
    );
    Ok(feasible[index])
}

fn atomic_register_starts_in_segments(segments: &RegisterSegments, span: u8) -> Vec<u8> {
    if span == 0 {
        return Vec::new();
    }
    let mut starts = Vec::new();
    for (lo, hi) in segments.as_slice() {
        for start in *lo..=*hi {
            if (span == 1 || start % 2 == 0)
                && start
                    .checked_add(span - 1)
                    .is_some_and(|end| end <= *hi && end <= 31)
            {
                starts.push(start);
            }
        }
    }
    starts
}

fn register_spans_overlap(left: u8, left_span: u8, right: u8, right_span: u8) -> bool {
    let left_end = left.saturating_add(left_span.saturating_sub(1));
    let right_end = right.saturating_add(right_span.saturating_sub(1));
    left <= right_end && right <= left_end
}

/// Select and construct one legal atomic value relationship from the caller's
/// explicit domain.  Empty compatible domains are errors and never fall back
/// to anonymous random values or a different operation.
pub fn plan_atomic_transition<R: rand::Rng>(
    operation: AtomicSequenceOperation,
    access_width_bytes: u16,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<AtomicTransitionPlan, RandomGenerationError> {
    let xlen_bytes = u16::from(config.xlen_bits() / 8);
    if access_width_bytes > 16 || !matches!(access_width_bytes, 1 | 2 | 4 | 8 | 16) {
        return Err(RandomGenerationError::new(
            "atomic transition planner",
            format!("unsupported access width {access_width_bytes} bytes"),
        ));
    }
    let compatible = config
        .atomic_execution_config
        .value_scenarios
        .iter()
        .copied()
        .filter(|scenario| {
            operation.accepts_scenario(*scenario)
                && (!matches!(scenario, crate::AtomicValueScenario::Rv64WordHighBitsNoise)
                    || (config.is_rv64() && access_width_bytes == 4))
        })
        .collect::<Vec<_>>();
    if compatible.is_empty() {
        return Err(RandomGenerationError::new(
            "atomic transition planner",
            format!(
                "no configured atomic value scenario is compatible with {operation:?}, width={access_width_bytes}, XLEN={}",
                config.xlen_bits()
            ),
        ));
    }
    let scenario = compatible[crate::choose_generation_candidate_index(
        rng,
        config,
        compatible.len(),
        "atomic-value-scenario",
    )];
    build_atomic_transition(operation, access_width_bytes, xlen_bytes, scenario, rng)
}

pub fn build_atomic_transition<R: rand::Rng>(
    operation: AtomicSequenceOperation,
    access_width_bytes: u16,
    xlen_bytes: u16,
    scenario: crate::AtomicValueScenario,
    rng: &mut R,
) -> Result<AtomicTransitionPlan, RandomGenerationError> {
    if !operation.accepts_scenario(scenario)
        || (matches!(scenario, crate::AtomicValueScenario::Rv64WordHighBitsNoise)
            && !(xlen_bytes == 8 && access_width_bytes == 4))
    {
        return Err(RandomGenerationError::new(
            "atomic transition planner",
            format!(
                "scenario {scenario:?} is incompatible with {operation:?}, access width {access_width_bytes}, XLEN bytes {xlen_bytes}"
            ),
        ));
    }
    let access_mask = atomic_width_mask(access_width_bytes);
    let access_bits = u32::from(access_width_bytes) * 8;
    let register_width_bytes = access_width_bytes.max(xlen_bytes);
    let sign_bit = 1u128 << (access_bits - 1);
    let alternating = alternating_atomic_bits(access_width_bytes);
    let random_access = random_atomic_u128(rng) & access_mask;

    use crate::AtomicValueScenario as Scenario;
    let (initial, data_low, compare_low) = match scenario {
        Scenario::ZeroIdentity => (0, 0, None),
        Scenario::AllOnes => (access_mask, access_mask, None),
        Scenario::UnsignedWraparound => (access_mask, 1, None),
        Scenario::LongCarryPropagation => (sign_bit - 1, 1, None),
        Scenario::SignedMinimumVsZero => (sign_bit, 0, None),
        Scenario::SignedMaximumVsNegativeOne => (sign_bit - 1, access_mask, None),
        Scenario::SignedUnsignedOrderDisagreement => (sign_bit, 1, None),
        Scenario::EqualOperands => (alternating, alternating, None),
        Scenario::ComplementaryBits => (alternating, (!alternating) & access_mask, None),
        Scenario::ByteLaneSentinel => {
            let sentinel = atomic_byte_lane_sentinel(access_width_bytes);
            (sentinel, sentinel.rotate_left(8) & access_mask, None)
        }
        Scenario::CasMatch => {
            let initial = alternating;
            (initial, (!initial) & access_mask, Some(initial))
        }
        Scenario::CasMismatchLowBit => {
            let initial = alternating;
            (initial, (!initial) & access_mask, Some(initial ^ 1))
        }
        Scenario::CasMismatchHighBit => {
            let initial = alternating;
            (initial, (!initial) & access_mask, Some(initial ^ sign_bit))
        }
        Scenario::SeededHighEntropy => (random_access, random_atomic_u128(rng) & access_mask, None),
        Scenario::Rv64WordHighBitsNoise => (alternating, (!alternating) & access_mask, None),
    };

    let high_noise = if matches!(scenario, Scenario::Rv64WordHighBitsNoise) {
        0xa5a5_5a5au128 << 32
    } else {
        0
    };
    let data_register = AtomicBitValue::new(register_width_bytes, data_low | high_noise)?;
    let compare_register = compare_low
        .map(|value| AtomicBitValue::new(register_width_bytes, value | high_noise))
        .transpose()?;
    let initial_memory = AtomicBitValue::new(access_width_bytes, initial)?;
    Ok(AtomicTransitionPlan {
        operation,
        scenario,
        access_width_bytes,
        initial_memory,
        data_register,
        compare_register,
    })
}

/// One hart's atomic instruction inputs for a generated multi-hart workload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicOperationInput {
    pub operation: AtomicSequenceOperation,
    pub access_width_bytes: u16,
    pub data: AtomicBitValue,
    /// Present only for AMOCAS.  Other atomic operations ignore this field.
    pub compare: Option<AtomicBitValue>,
}

fn atomic_width_mask(width_bytes: u16) -> u128 {
    let bits = u32::from(width_bytes) * 8;
    if bits == 128 {
        u128::MAX
    } else {
        (1u128 << bits) - 1
    }
}

fn random_atomic_u128<R: rand::Rng>(rng: &mut R) -> u128 {
    u128::from(rng.random::<u64>()) | (u128::from(rng.random::<u64>()) << 64)
}

fn alternating_atomic_bits(width_bytes: u16) -> u128 {
    0xa5a5_a5a5_a5a5_a5a5_a5a5_a5a5_a5a5_a5a5u128 & atomic_width_mask(width_bytes)
}

fn atomic_byte_lane_sentinel(width_bytes: u16) -> u128 {
    let mut value = 0u128;
    for byte in 0..width_bytes {
        value |=
            u128::from((byte as u8).wrapping_mul(0x31).wrapping_add(0x07)) << (u32::from(byte) * 8);
    }
    value
}

/// Structured sequence-generation metadata for generated instructions and wrappers.
/// Schema-derived hints used to synthesize setup and observation helpers.
///
/// Wrapper enums delegate to their inner instruction. Default methods represent
/// the absence of a semantic feature, never a request to infer it from text.
pub trait InstructionSequenceHints {
    /// Exact canonical mnemonic of the concrete typed catalog variant.
    ///
    /// This remains distinct from rendered assembly because GNU aliases and fixed-operand
    /// spellings can render differently while the requested typed opcode must stay identifiable.
    fn sequence_catalog_instruction_name(&self) -> Option<&'static str> {
        None
    }

    /// Normative result uniqueness classification copied from the checked-in
    /// instruction schema. Unknown is the fail-closed default; operation-body
    /// screening metadata is never exposed through this method.
    fn sequence_result_uniqueness_class(
        &self,
        result_operand: &str,
    ) -> riscv_instruction_schema::InstructionResultUniquenessClass {
        let _ = result_operand;
        riscv_instruction_schema::InstructionResultUniquenessClass::Unknown
    }

    /// Requirements attached to a reviewed conditional-uniqueness contract.
    fn sequence_result_uniqueness_requirements(
        &self,
        result_operand: &str,
    ) -> &'static [riscv_instruction_schema::InstructionResultRequirement] {
        let _ = result_operand;
        &[]
    }

    /// Human-auditable normative citation rendered by the generator from the
    /// schema provenance. `None` means no reviewed source is available.
    fn sequence_result_normative_reference(&self, result_operand: &str) -> Option<&'static str> {
        let _ = result_operand;
        None
    }

    /// Typed, per-output contract copied from the checked-in instruction
    /// schema. The default is fail-closed and contains no claimed effects.
    /// The contract describes inputs/effects and normative provenance; it
    /// never contains or predicts the numeric result.
    fn sequence_result_spec(
        &self,
        result_operand: &str,
    ) -> riscv_instruction_schema::InstructionResultSpec {
        let _ = result_operand;
        riscv_instruction_schema::InstructionResultSpec::default()
    }

    /// Mutable integer destination reserved for a value whose raw bits are not
    /// portable across otherwise equivalent executions.
    fn sequence_record_only_result_operand_name(&self) -> Option<&'static str> {
        None
    }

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

    /// Rewrite the encoded register number or immediate CSR source. Register
    /// callers pass an explicitly configured architectural register number;
    /// immediate callers pass a value in 0..=31.
    fn sequence_set_csr_source_encoded_value(
        &mut self,
        _value: u8,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::new(
            "CSR source operand",
            "instruction does not expose a mutable CSR source",
        ))
    }

    fn sequence_pc_relative_register(&self) -> Option<IntegerRegister> {
        None
    }

    /// Name of the mutable register operand used as an indirect control-flow
    /// target. Fixed architectural target registers return `None`.
    fn sequence_pc_relative_register_operand_name(&self) -> Option<&'static str> {
        None
    }

    fn sequence_direct_control_flow_setup(&self) -> Option<DirectControlFlowSequenceSetup> {
        None
    }

    fn sequence_set_direct_control_flow_offset(
        &mut self,
        _offset: i32,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::new(
            "direct control-flow sequence",
            "instruction does not expose a mutable direct-control-flow offset",
        ))
    }

    fn sequence_indirect_control_flow_setup(&self) -> Option<IndirectControlFlowSequenceSetup> {
        None
    }

    fn sequence_integer_division_operation(&self) -> Option<IntegerDivisionOperation> {
        None
    }

    fn sequence_integer_add_sub_operation(&self) -> Option<IntegerAddSubOperation> {
        None
    }

    fn sequence_integer_comparison_operation(&self) -> Option<IntegerComparisonOperation> {
        None
    }

    fn sequence_integer_multiply_operation(&self) -> Option<IntegerMultiplyOperation> {
        None
    }

    fn sequence_integer_shift_operation(&self) -> Option<IntegerShiftOperation> {
        None
    }

    fn sequence_integer_shamt_setup(&self) -> Option<IntegerShamtSequenceSetup> {
        None
    }

    fn sequence_integer_bitmanip_operation(&self) -> Option<IntegerBitManipOperation> {
        None
    }

    fn sequence_integer_unary_bitmanip_operation(&self) -> Option<IntegerUnaryBitManipOperation> {
        None
    }

    fn sequence_integer_crypto_operation(&self) -> Option<IntegerCryptoOperation> {
        None
    }

    fn sequence_integer_crypto_immediate(&self) -> Option<u8> {
        None
    }

    fn sequence_set_integer_crypto_immediate(
        &mut self,
        _value: u8,
    ) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::new(
            "integer crypto sequence",
            "instruction does not expose a mutable crypto immediate operand",
        ))
    }

    fn sequence_set_integer_shamt(&mut self, _amount: u32) -> Result<bool, OperandAccessError> {
        Err(OperandAccessError::new(
            "integer shamt sequence",
            "instruction does not expose a mutable shamt operand",
        ))
    }

    fn sequence_scalar_integer_dependency_class(&self) -> Option<ScalarIntegerDependencyClass> {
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

    fn sequence_lr_sc_operation(&self) -> Option<LrScSequenceOperation> {
        None
    }

    fn sequence_table_jump_index(&self) -> Option<u16> {
        None
    }

    fn sequence_touches_floating_point(&self) -> bool {
        false
    }

    /// Per-operand scalar floating-point register formats from the checked-in instruction
    /// catalog. Conversion instructions may report different source and destination formats.
    fn sequence_floating_point_operand_formats(&self) -> &'static [FloatingPointOperandFormatHint] {
        &[]
    }

    /// Encoded scalar floating-point rounding mode, or `None` when the instruction has no `rm`
    /// operand. Encoding 7 means dynamic rounding through `frm`.
    fn sequence_floating_rounding_mode(&self) -> Option<u8> {
        None
    }

    /// Canonical architectural mnemonic for an instruction whose legality
    /// depends on vector state. VSET* instructions are included even though
    /// they do not expose a vector-register operand.
    fn sequence_vector_instruction_name(&self) -> Option<&'static str> {
        None
    }

    /// Structured `vtypei` carried by VSETVLI/VSETIVLI helpers. Sequence consumers use this
    /// instead of parsing rendered assembly when they need the active SEW/LMUL contract.
    fn sequence_vector_type_immediate(&self) -> Option<VectorTypeImmediate> {
        None
    }

    /// Immediate AVL selected by a typed VSETIVLI helper.  This is kept
    /// separate from `vtypei` so sequence consumers can recover the exact
    /// active `vl` without parsing rendered assembly.
    fn sequence_vector_length_immediate(&self) -> Option<u32> {
        None
    }

    /// Concrete encoded masking state for instructions with a mutable `vm` field. `Some(true)`
    /// means the instruction reads architectural `v0` as its source mask.
    fn sequence_vector_masked(&self) -> Option<bool> {
        None
    }

    /// Select masked (`vm=0`) or unmasked (`vm=1`) execution for instructions
    /// that expose the encoded `vm` bit. Returns `None` for instructions with
    /// an implicit/fixed mask behavior.
    fn sequence_set_vector_masked(&mut self, _masked: bool) -> Option<bool> {
        None
    }

    /// Whether the instruction always reads architectural `v0` even though it
    /// has no encoded `vm` field (for example `vadc.*` or `vmerge.*`).
    fn sequence_uses_implicit_vector_mask_register(&self) -> bool {
        false
    }
}

/// Access to pseudo-instruction state when a sequence is stored as a uniform instruction type.
/// Common interface implemented by real and pseudo instruction wrappers.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScalarMemoryAddressDomain {
    first_base: u64,
    last_base: u64,
    offset: i64,
    footprint: u64,
    alignment: u64,
}

impl ScalarMemoryAddressDomain {
    fn first_effective(self) -> u64 {
        scalar_effective_address(self.first_base, self.offset)
            .expect("validated scalar memory domain has a first effective address")
    }

    fn last_effective(self) -> u64 {
        scalar_effective_address(self.last_base, self.offset)
            .expect("validated scalar memory domain has a last effective address")
    }

    fn contains_base(self, base: u64) -> bool {
        base >= self.first_base && base <= self.last_base
    }

    fn aligned_base_bounds(self) -> Option<(u64, u64)> {
        let alignment = i128::from(self.alignment);
        let offset = i128::from(self.offset);
        let first_effective_unaligned = i128::from(self.first_effective());
        let first_remainder = first_effective_unaligned.rem_euclid(alignment);
        let first_effective = if first_remainder == 0 {
            first_effective_unaligned
        } else {
            first_effective_unaligned + alignment - first_remainder
        };
        let last_effective_unaligned = i128::from(self.last_effective());
        let last_effective =
            last_effective_unaligned - last_effective_unaligned.rem_euclid(alignment);
        let first_base = first_effective - offset;
        let last_base = last_effective - offset;
        if first_base > last_base {
            return None;
        }
        Some((
            u64::try_from(first_base).ok()?,
            u64::try_from(last_base).ok()?,
        ))
    }
}

fn scalar_effective_address(base: u64, offset: i64) -> Option<u64> {
    if offset >= 0 {
        base.checked_add(offset as u64)
    } else {
        base.checked_sub(offset.unsigned_abs())
    }
}

fn scalar_memory_footprint(
    access: RuntimeMemoryAccess,
    config: &RandomConfig,
) -> Result<(u64, u64), RandomGenerationError> {
    let bytes = match access {
        RuntimeMemoryAccess::Fixed { bytes } => u64::from(bytes),
        RuntimeMemoryAccess::CacheBlock => u64::from(
            config
                .memory_access_config
                .cache_block_size_bytes
                .ok_or_else(|| {
                    RandomGenerationError::new(
                        "scalar memory sequence",
                        "cache-block instruction requires memory_access_config.cache_block_size_bytes",
                    )
                })?,
        ),
        RuntimeMemoryAccess::Prefetch => 1,
        RuntimeMemoryAccess::Vector => {
            return Err(RandomGenerationError::new(
                "scalar memory sequence",
                "vector memory footprint reached scalar address setup",
            ));
        }
    };
    if bytes == 0 || !bytes.is_power_of_two() {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            format!("invalid non-power-of-two scalar memory footprint {bytes}"),
        ));
    }
    Ok((bytes, bytes))
}

fn scalar_memory_address_domain(
    offset: i64,
    footprint: u64,
    alignment: u64,
    config: &RandomConfig,
) -> Result<ScalarMemoryAddressDomain, RandomGenerationError> {
    let (minimum, maximum) = config.memory_access_config.memory_base_address_range;
    let minimum = i128::from(minimum);
    let maximum = i128::from(maximum);
    let offset = i128::from(offset);
    let footprint_tail = i128::from(footprint.saturating_sub(1));

    // Both the injected base value and the complete effective access must
    // remain in the caller-provided inclusive window. Arithmetic is performed
    // without XLEN wrapping; wraparound is a separate fault scenario.
    let base_minimum = minimum.max(minimum - offset);
    let base_maximum = maximum.min(maximum - footprint_tail - offset);
    if base_minimum > base_maximum {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            format!(
                "memory range {minimum:#x}..={maximum:#x} has no base for offset {offset}, footprint {footprint}, alignment {alignment}"
            ),
        ));
    }

    let first_base = u64::try_from(base_minimum).map_err(|_| {
        RandomGenerationError::new("scalar memory sequence", "first scalar base exceeds u64")
    })?;
    let last_base = u64::try_from(base_maximum).map_err(|_| {
        RandomGenerationError::new("scalar memory sequence", "last scalar base exceeds u64")
    })?;
    Ok(ScalarMemoryAddressDomain {
        first_base,
        last_base,
        offset: i64::try_from(offset).expect("offset originated as i64"),
        footprint,
        alignment,
    })
}

fn scalar_boundary_base_candidates<R: rand::Rng>(
    domain: ScalarMemoryAddressDomain,
    boundary_size: u64,
    rng: &mut R,
) -> Vec<u64> {
    let Some((first_base, last_base)) = domain.aligned_base_bounds() else {
        return Vec::new();
    };
    let Some(effective_minimum) = scalar_effective_address(first_base, domain.offset) else {
        return Vec::new();
    };
    let Some(effective_maximum) = scalar_effective_address(last_base, domain.offset) else {
        return Vec::new();
    };
    let touched_maximum = effective_maximum.saturating_add(domain.footprint.saturating_sub(1));
    let first_boundary = effective_minimum
        .div_ceil(boundary_size)
        .saturating_mul(boundary_size);
    let last_boundary = (touched_maximum / boundary_size).saturating_mul(boundary_size);
    if first_boundary > touched_maximum || first_boundary > last_boundary {
        return Vec::new();
    }
    let boundary_slots = (last_boundary - first_boundary) / boundary_size;
    let random_boundary = first_boundary.saturating_add(
        rng.random_range(0..=boundary_slots)
            .saturating_mul(boundary_size),
    );
    let mut bases = Vec::new();
    for boundary in [first_boundary, last_boundary, random_boundary] {
        let candidates = [Some(boundary), boundary.checked_sub(domain.footprint)];
        for effective in candidates.into_iter().flatten() {
            if effective < effective_minimum
                || effective > effective_maximum
                || !effective.is_multiple_of(domain.alignment)
            {
                continue;
            }
            let base = if domain.offset >= 0 {
                effective.checked_sub(domain.offset as u64)
            } else {
                effective.checked_add(domain.offset.unsigned_abs())
            };
            if let Some(base) = base
                && domain.contains_base(base)
            {
                bases.push(base);
            }
        }
    }
    bases.sort_unstable();
    bases.dedup();
    bases
}

fn scalar_misaligned_base_candidate<R: rand::Rng>(
    domain: ScalarMemoryAddressDomain,
    rng: &mut R,
) -> Option<u64> {
    if domain.alignment <= 1 {
        return None;
    }
    let slots = domain.last_base.checked_sub(domain.first_base)?;
    let mut base = domain.first_base.checked_add(rng.random_range(0..=slots))?;
    if scalar_effective_address(base, domain.offset)?.is_multiple_of(domain.alignment) {
        if base < domain.last_base {
            base += 1;
        } else if base > domain.first_base {
            base -= 1;
        } else {
            return None;
        }
    }
    (!scalar_effective_address(base, domain.offset)?.is_multiple_of(domain.alignment))
        .then_some(base)
}

fn scalar_split_base_candidates<R: rand::Rng>(
    domain: ScalarMemoryAddressDomain,
    boundary_size: u64,
    rng: &mut R,
) -> Vec<u64> {
    if domain.alignment <= 1 || domain.footprint <= 1 {
        return Vec::new();
    }
    let effective_minimum = domain.first_effective();
    let effective_maximum = domain.last_effective();
    let touched_maximum = effective_maximum.saturating_add(domain.footprint.saturating_sub(1));
    let first_boundary = effective_minimum
        .div_ceil(boundary_size)
        .saturating_mul(boundary_size);
    let last_boundary = (touched_maximum / boundary_size).saturating_mul(boundary_size);
    if first_boundary > touched_maximum || first_boundary > last_boundary {
        return Vec::new();
    }
    let boundary_slots = (last_boundary - first_boundary) / boundary_size;
    let random_boundary = first_boundary.saturating_add(
        rng.random_range(0..=boundary_slots)
            .saturating_mul(boundary_size),
    );
    let random_prefix = rng.random_range(1..domain.footprint);
    let mut bases = Vec::new();
    for boundary in [first_boundary, last_boundary, random_boundary] {
        for bytes_before_boundary in [1, domain.footprint - 1, random_prefix] {
            let Some(effective) = boundary.checked_sub(bytes_before_boundary) else {
                continue;
            };
            if effective < effective_minimum
                || effective > effective_maximum
                || effective.is_multiple_of(domain.alignment)
            {
                continue;
            }
            let base = if domain.offset >= 0 {
                effective.checked_sub(domain.offset as u64)
            } else {
                effective.checked_add(domain.offset.unsigned_abs())
            };
            if let Some(base) = base
                && domain.contains_base(base)
            {
                bases.push(base);
            }
        }
    }
    bases.sort_unstable();
    bases.dedup();
    bases
}

fn scalar_memory_base_candidates<R: rand::Rng>(
    domain: ScalarMemoryAddressDomain,
    allow_misaligned: bool,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<u64>, RandomGenerationError> {
    use crate::MemoryAddressPattern;

    let patterns = &config.memory_access_config.address_patterns;
    if patterns.is_empty() {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            "non-vector memory instruction requires memory_access_config.address_patterns",
        ));
    }
    let mut candidates = Vec::new();
    for pattern in patterns {
        match pattern {
            MemoryAddressPattern::AlignedInterior => {
                if let Some((first, last)) = domain.aligned_base_bounds() {
                    let slots = (last - first) / domain.alignment;
                    candidates
                        .push(first + rng.random_range(0..=slots).saturating_mul(domain.alignment));
                }
            }
            MemoryAddressPattern::AlignedLowest => {
                if let Some((first, _)) = domain.aligned_base_bounds() {
                    candidates.push(first);
                }
            }
            MemoryAddressPattern::AlignedHighest => {
                if let Some((_, last)) = domain.aligned_base_bounds() {
                    candidates.push(last);
                }
            }
            MemoryAddressPattern::CacheLineEdge => {
                candidates.extend(scalar_boundary_base_candidates(domain, 64, rng));
            }
            MemoryAddressPattern::PageEdge => {
                candidates.extend(scalar_boundary_base_candidates(domain, 4096, rng));
            }
            MemoryAddressPattern::MisalignedInterior => {
                if allow_misaligned
                    && let Some(base) = scalar_misaligned_base_candidate(domain, rng)
                {
                    candidates.push(base);
                }
            }
            MemoryAddressPattern::CacheLineSplit => {
                if allow_misaligned {
                    candidates.extend(scalar_split_base_candidates(domain, 64, rng));
                }
            }
            MemoryAddressPattern::PageSplit => {
                if allow_misaligned {
                    candidates.extend(scalar_split_base_candidates(domain, 4096, rng));
                }
            }
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            format!(
                "configured address_patterns={patterns:?} have no legal base in {:#x}..={:#x} for offset {}, footprint {}, alignment {}",
                domain.first_base,
                domain.last_base,
                domain.offset,
                domain.footprint,
                domain.alignment
            ),
        ));
    }
    Ok(candidates)
}

fn assign_scalar_memory_base_register<T, R>(
    main_instruction: &mut T,
    memory: &RuntimeMemoryOperand,
    rng: &mut R,
    config: &RandomConfig,
    excluded_registers: &[u8],
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let runtime_register = memory
        .base_register
        .as_ref()
        .map(|operand| operand.register)
        .or_else(|| match memory.fixed_base {
            Some(RuntimeMemoryBase::Register(register)) => Some(register),
            Some(RuntimeMemoryBase::ProgramCounter) | None => None,
        })
        .ok_or_else(|| {
            RandomGenerationError::new(
                "scalar memory sequence",
                "memory instruction has no controllable integer base register",
            )
        })?;
    if runtime_register.bank != RegisterBank::Integer {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            format!("memory base {runtime_register} is not an integer register"),
        ));
    }
    if runtime_register.physical_number != 0 {
        return IntegerRegister::new(runtime_register.physical_number).map_err(|error| {
            RandomGenerationError::new(
                "scalar memory sequence",
                format!("invalid memory base register: {error}"),
            )
        });
    }

    let Some(operand_name) = memory.base_register_operand_name else {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            "fixed x0 memory base cannot be initialized to a safe address",
        ));
    };
    let memory_base_segments = &config
        .memory_access_config
        .memory_base_register_number_ranges;
    let candidates = memory_base_segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| !excluded_registers.contains(number))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "scalar memory sequence",
            format!(
                "memory base register segments {:?} contain no nonzero register for {operand_name} after excluding {excluded_registers:?}",
                memory_base_segments.as_slice()
            ),
        ));
    }
    let number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "scalar-memory-base-register",
    )];
    main_instruction
        .set_memory_base_register(
            memory.index,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "scalar memory sequence",
                format!("failed to assign {operand_name}=x{number}: {error}"),
            )
        })?;
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "scalar memory sequence",
            format!("invalid rewritten memory base x{number}: {error}"),
        )
    })
}

fn indexed_memory_value<R: rand::Rng>(
    memory: &RuntimeMemoryOperand,
    rng: &mut R,
    config: &RandomConfig,
) -> u64 {
    // Keep the initial index values small enough to remain inside the mapped
    // memory window after scaling.  The coverage cycle still rotates these
    // values; zero is deliberately included because it exercises the exact
    // base-address path and exposes accidental index omission.
    let candidates = [0_u64, 1, 2, 3];
    let index = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "indexed-memory-index-value",
    )];
    if memory.index_zero_extend_32 {
        index & u64::from(u32::MAX)
    } else {
        index
    }
}

fn indexed_memory_offset(
    memory: &RuntimeMemoryOperand,
    index_value: u64,
) -> Result<i64, RandomGenerationError> {
    let scale = memory.index_scale_log2;
    let scaled = index_value.checked_shl(u32::from(scale)).ok_or_else(|| {
        RandomGenerationError::new(
            "indexed scalar memory sequence",
            format!("index scale {scale} overflows value {index_value:#x}"),
        )
    })?;
    let scaled = i64::try_from(scaled).map_err(|_| {
        RandomGenerationError::new(
            "indexed scalar memory sequence",
            format!("scaled index {scaled:#x} exceeds signed setup range"),
        )
    })?;
    memory
        .offset_value
        .unwrap_or(0)
        .checked_add(scaled)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "indexed scalar memory sequence",
                "indexed offset overflows the signed setup range",
            )
        })
}

fn indexed_memory_alias_register_value<R: rand::Rng>(
    memory: &RuntimeMemoryOperand,
    footprint: u64,
    alignment: u64,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<u64, RandomGenerationError> {
    let (minimum, maximum) = config.memory_access_config.memory_base_address_range;
    let maximum_effective = maximum
        .checked_sub(footprint.saturating_sub(1))
        .ok_or_else(|| {
            RandomGenerationError::new(
                "indexed scalar memory sequence",
                "configured memory range is smaller than the indexed footprint",
            )
        })?;
    if minimum > maximum_effective {
        return Err(RandomGenerationError::new(
            "indexed scalar memory sequence",
            "configured memory range has no legal indexed effective address",
        ));
    }
    let scale = memory.index_scale_log2;
    let coefficient = 1_u128
        .checked_add(1_u128.checked_shl(u32::from(scale)).ok_or_else(|| {
            RandomGenerationError::new(
                "indexed scalar memory sequence",
                format!("index scale {scale} is too large"),
            )
        })?)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "indexed scalar memory sequence",
                "indexed alias coefficient overflowed",
            )
        })?;
    let coefficient = i128::try_from(coefficient).map_err(|_| {
        RandomGenerationError::new(
            "indexed scalar memory sequence",
            "indexed alias coefficient exceeds signed setup range",
        )
    })?;
    let offset = i128::from(memory.offset_value.unwrap_or(0));
    let lower_numerator = i128::from(minimum) - offset;
    let upper_numerator = i128::from(maximum_effective) - offset;
    if upper_numerator < 0 {
        return Err(RandomGenerationError::new(
            "indexed scalar memory sequence",
            "configured memory range has no nonnegative indexed alias value",
        ));
    }

    // Solve the alias equation directly instead of selecting an arbitrary
    // aligned target and occasionally discovering that `target - offset` is
    // not divisible by the indexed coefficient.  The legal values are an
    // interval, further filtered by the natural-alignment congruence.  The
    // congruence repeats every `alignment`, so at most alignment residues have
    // to be inspected and generation is never rejected merely because a
    // random target was unrepresentable.
    let lower = if lower_numerator <= 0 {
        0_u128
    } else {
        ((lower_numerator as u128) + coefficient as u128 - 1) / coefficient as u128
    };
    let mut upper = (upper_numerator as u128 / coefficient as u128).min(u128::from(u64::MAX));
    if memory.index_zero_extend_32 {
        upper = upper.min(u128::from(u32::MAX));
    }
    if lower > upper {
        return Err(RandomGenerationError::new(
            "indexed scalar memory sequence",
            format!(
                "base/index alias has no value in the mapped range for offset {} and scale {scale}",
                memory.offset_value.unwrap_or(0)
            ),
        ));
    }

    let alignment = alignment.max(1);
    let modulus = u128::from(alignment);
    let mut residue_ranges = Vec::new();
    for delta in 0..alignment {
        let first = lower.saturating_add(u128::from(delta));
        if first > upper {
            break;
        }
        let effective = offset
            + coefficient
                * i128::try_from(first).map_err(|_| {
                    RandomGenerationError::new(
                        "indexed scalar memory sequence",
                        "indexed alias value exceeds signed setup range",
                    )
                })?;
        if effective.rem_euclid(i128::from(alignment)) == 0 {
            let last = first + ((upper - first) / modulus) * modulus;
            residue_ranges.push((first, last));
        }
    }
    if residue_ranges.is_empty() {
        return Err(RandomGenerationError::new(
            "indexed scalar memory sequence",
            format!(
                "base/index alias cannot satisfy natural alignment for offset {} and scale {scale}",
                memory.offset_value.unwrap_or(0)
            ),
        ));
    }

    let residue_index = crate::choose_generation_candidate_index(
        rng,
        config,
        residue_ranges.len(),
        "indexed-memory-alias-residue",
    );
    let (first, last) = residue_ranges[residue_index];
    let slots = (last - first) / modulus;
    let selected = if slots == 0 {
        0
    } else {
        rng.random_range(0..=slots)
    };
    let value = first + selected * modulus;
    u64::try_from(value).map_err(|_| {
        RandomGenerationError::new(
            "indexed scalar memory sequence",
            "indexed alias value does not fit the configured XLEN",
        )
    })
}

fn append_scalar_memory_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let memories = main_instruction.memory_operands();
    if memories.is_empty() {
        return Ok(());
    }
    if memories
        .iter()
        .any(|memory| memory.access == RuntimeMemoryAccess::Vector)
    {
        if memories
            .iter()
            .any(|memory| memory.access != RuntimeMemoryAccess::Vector)
        {
            return Err(RandomGenerationError::new(
                "scalar memory sequence",
                "one instruction mixes scalar and vector memory operands",
            ));
        }
        return Ok(());
    }

    for memory in memories {
        let index_register = memory
            .index_register
            .as_ref()
            .map(|operand| operand.register);
        let base_register = memory
            .base_register
            .as_ref()
            .map(|operand| operand.register);
        let indexed_alias = index_register
            .zip(base_register)
            .is_some_and(|(index, base)| index.physical_number == base.physical_number);
        let footprint_alignment = scalar_memory_footprint(memory.access, config)?;
        let (footprint, alignment) = footprint_alignment;

        if indexed_alias {
            let Some(index_register) = index_register else {
                unreachable!("indexed alias requires an index register");
            };
            if index_register.physical_number == 0 {
                return Err(RandomGenerationError::new(
                    "indexed scalar memory sequence",
                    "base/index alias on x0 cannot form a mapped effective address",
                ));
            }
            let value =
                indexed_memory_alias_register_value(&memory, footprint, alignment, rng, config)?;
            let rd = IntegerRegister::new(index_register.physical_number).map_err(|error| {
                RandomGenerationError::new(
                    "indexed scalar memory sequence",
                    format!("invalid aliased base/index register: {error}"),
                )
            })?;
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd,
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, value),
                purpose: LoadImmediatePurpose::Generic,
            }));
            continue;
        }

        let excluded = index_register
            .filter(|register| register.physical_number != 0)
            .map(|register| [register.physical_number]);
        let excluded_slice = excluded
            .as_ref()
            .map(|registers| registers.as_slice())
            .unwrap_or(&[]);
        let rd = assign_scalar_memory_base_register(
            main_instruction,
            &memory,
            rng,
            config,
            excluded_slice,
        )?;
        let index_value = index_register
            .filter(|register| register.physical_number != 0)
            .map(|_| indexed_memory_value(&memory, rng, config));
        let effective_offset = if let Some(index_value) = index_value {
            indexed_memory_offset(&memory, index_value)?
        } else {
            memory.offset_value.unwrap_or(0)
        };
        let domain = scalar_memory_address_domain(effective_offset, footprint, alignment, config)?;
        let allow_misaligned = matches!(
            memory.access,
            RuntimeMemoryAccess::Fixed { bytes } if bytes > 1
        );
        let candidates = scalar_memory_base_candidates(domain, allow_misaligned, rng, config)?;
        let index = crate::choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "scalar-memory-address",
        );
        let address = XLenAddress::from_u64_for(config.isa_profile, candidates[index])?;
        if let (Some(index_register), Some(index_value)) = (index_register, index_value) {
            let index_register =
                IntegerRegister::new(index_register.physical_number).map_err(|error| {
                    RandomGenerationError::new(
                        "indexed scalar memory sequence",
                        format!("invalid indexed register: {error}"),
                    )
                })?;
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: index_register,
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, index_value),
                purpose: LoadImmediatePurpose::Generic,
            }));
        }
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd,
            immediate: XLenImmediate::from_address(address),
            purpose: LoadImmediatePurpose::BaseAddress,
        }));
    }
    Ok(())
}

fn lr_sc_single_memory_base<T>(
    main_instruction: &T,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: InstructionSequenceHints,
{
    let bases = main_instruction.sequence_memory_base_registers();
    if bases.len() != 1 {
        return Err(RandomGenerationError::new(
            "LR/SC sequence",
            format!(
                "an LR/SC instruction must expose exactly one integer memory base, found {}",
                bases.len()
            ),
        ));
    }
    Ok(bases[0])
}

fn assign_store_conditional_status_register<T, R>(
    main_instruction: &mut T,
    base: IntegerRegister,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let mut excluded = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.usage == RuntimeOperandUsage::Source
                && operand.register.bank == RegisterBank::Integer
        })
        .map(|operand| operand.register.physical_number)
        .collect::<std::collections::BTreeSet<_>>();
    excluded.insert(ValidatedValue::get(&base));

    if let Some(status) = main_instruction
        .register_operands()
        .into_iter()
        .find(|operand| {
            operand.name == "xd"
                && operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == RegisterBank::Integer
                && operand.register.physical_number != 0
                && config
                    .register_operand_config
                    .integer_register_is_record_only(operand.register.physical_number)
                && !excluded.contains(&operand.register.physical_number)
        })
    {
        return IntegerRegister::new(status.register.physical_number).map_err(|error| {
            RandomGenerationError::new(
                "LR/SC constrained success sequence",
                format!("invalid SC status destination: {error}"),
            )
        });
    }

    let segments = &config
        .register_operand_config
        .record_only_integer_register_number_ranges;
    let candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| {
            config
                .register_operand_config
                .integer_register_is_record_only(*number)
        })
        .filter(|number| !excluded.contains(number))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "LR/SC constrained success sequence",
            format!(
                "SC retry status requires one nonzero integer destination disjoint from every source, but configured segments {:?} have no candidate outside {excluded:?}",
                segments.as_slice()
            ),
        ));
    }
    let number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "store-conditional-status-register",
    )];
    main_instruction
        .set_register_operand(
            "xd",
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "LR/SC constrained success sequence",
                format!("failed to assign SC status destination xd=x{number}: {error}"),
            )
        })?;
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "LR/SC constrained success sequence",
            format!("invalid SC status destination x{number}: {error}"),
        )
    })
}

/// Seed the value consumed by a generated store-conditional with an ordinary,
/// traceable architectural write.
///
/// The SC target is intentionally sampled as a normal instruction operand, so
/// its source register may otherwise contain whatever value happened to be left
/// by an earlier random instruction.  That is legal ISA behaviour, but it
/// makes a streaming provider which has not emitted every preceding terminal
/// unable to reconstruct the SC source value.  The strict LR/SC evidence check
/// would then report a false status/memory mismatch using stale context.  A
/// width-masked, non-zero seed immediately before the retry capsule gives both
/// providers an unambiguous source write while keeping the source in the
/// ordinary comparable register range (it is deliberately not record-only).
fn append_store_conditional_data_seed<T>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: LrScSequenceOperation,
    base: IntegerRegister,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: RuntimeOperandAccess + From<PseudoInstruction>,
{
    let base_number = ValidatedValue::get(&base);
    let operands = main_instruction.register_operands();
    let mut data_operands = operands.iter().filter(|operand| {
        operand.usage == RuntimeOperandUsage::Source
            && operand.register.bank == RegisterBank::Integer
    });
    let Some(data_operand) = data_operands.next() else {
        return Err(RandomGenerationError::new(
            "LR/SC data setup",
            format!(
                "store-conditional target does not expose an integer data source: base=x{base_number}, operands={operands:?}"
            ),
        ));
    };
    if data_operands.next().is_some() {
        return Err(RandomGenerationError::new(
            "LR/SC data setup",
            "store-conditional target exposes more than one distinct integer data source",
        ));
    }

    let mut data_register =
        IntegerRegister::new(data_operand.register.physical_number).map_err(|error| {
            RandomGenerationError::new(
                "LR/SC data setup",
                format!("invalid store-conditional data register: {error}"),
            )
        })?;
    // x0 is already an architectural constant and does not need a synthetic
    // write.  Every other SC source receives an ordinary Generic li so it is
    // visible to and comparable by the differential trace.
    if data_operand.register.physical_number == 0 {
        return Ok(());
    }
    if data_operand.register.physical_number == base_number {
        // A random SC may alias its data and address operands.  Reassign only
        // the data operand to a free ordinary register before seeding it; a
        // seed in the base register would silently move the target address.
        let used = operands
            .iter()
            .filter(|operand| operand.register.bank == RegisterBank::Integer)
            .map(|operand| operand.register.physical_number)
            .collect::<std::collections::BTreeSet<_>>();
        let replacement = config
            .register_operand_config
            .integer_register_number_ranges
            .numbers()
            .filter(|number| *number != 0)
            .filter(|number| config.integer_register_is_comparable(*number))
            .find(|number| !used.contains(number))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "LR/SC data setup",
                    format!(
                        "cannot separate aliased SC data/base register x{base_number}; ordinary register domain {:?} has no free candidate",
                        config
                            .register_operand_config
                            .integer_register_number_ranges
                            .as_slice()
                    ),
                )
            })?;
        main_instruction
            .set_register_operand(
                data_operand.name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: replacement,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "LR/SC data setup",
                    format!(
                        "failed to separate aliased SC data operand `{}` from base x{base_number}: {error}",
                        data_operand.name
                    ),
                )
            })?;
        data_register = IntegerRegister::new(replacement).map_err(|error| {
            RandomGenerationError::new(
                "LR/SC data setup",
                format!("invalid replacement SC data register x{replacement}: {error}"),
            )
        })?;
    }
    let seed = match operation {
        LrScSequenceOperation::StoreConditionalWord => 0xa5a5_a5a5,
        LrScSequenceOperation::StoreConditionalDoubleword => 0xa5a5_a5a5_a5a5_a5a5,
        LrScSequenceOperation::LoadReservedWord | LrScSequenceOperation::LoadReservedDoubleword => {
            return Err(RandomGenerationError::new(
                "LR/SC data setup",
                "a store-conditional data seed was requested for a load-reserved operation",
            ));
        }
    };
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: data_register,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, seed),
        purpose: LoadImmediatePurpose::Generic,
    }));
    Ok(())
}

fn append_lr_sc_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: InstructionSequenceHints
        + From<PseudoInstruction>
        + RuntimeOperandAccess
        + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(operation) = main_instruction.sequence_lr_sc_operation() else {
        return Ok(Vec::new());
    };
    let base = lr_sc_single_memory_base(main_instruction)?;
    let base_number = ValidatedValue::get(&base);
    let suffix = operation.width_suffix();
    let lr = format!("lr.{suffix} x0, (x{base_number})");
    let clearing_sc = format!("sc.{suffix} x0, x0, (x{base_number})");

    if operation.is_load_reserved() {
        // Every SC invalidates the executing hart's reservation whether it succeeds or fails.
        // Pairing the target LR with this helper prevents reservation state from leaking into the
        // following logical instruction sequence.
        return Ok(vec![decode_sequence_instruction(&clearing_sc, config)?]);
    }

    let scenarios = &config.lr_sc_execution_config.store_conditional_scenarios;
    if scenarios.is_empty() {
        return Err(RandomGenerationError::new(
            "store-conditional sequence",
            "lr_sc_execution_config.store_conditional_scenarios is empty; SC requires an explicit success or forced-failure outcome contract",
        ));
    }
    let scenario = scenarios[crate::choose_generation_candidate_index(
        rng,
        config,
        scenarios.len(),
        "store-conditional-scenario",
    )];
    append_store_conditional_data_seed(
        pre_instructions,
        main_instruction,
        operation,
        base,
        config,
    )?;
    match scenario {
        crate::StoreConditionalScenario::ConstrainedLoopEventuallySucceeds => {
            if !config.lr_sc_execution_config.eventuality_region
                || !config
                    .lr_sc_execution_config
                    .reservation_set_has_no_external_writers
            {
                return Err(RandomGenerationError::new(
                    "LR/SC constrained success sequence",
                    "ConstrainedLoopEventuallySucceeds requires an eventuality region with no external reservation-set writers",
                ));
            }
            let status =
                assign_store_conditional_status_register(main_instruction, base, rng, config)?;
            let retry_budget = config
                .lr_sc_execution_config
                .constrained_loop_retry_budget
                .ok_or_else(|| {
                    RandomGenerationError::new(
                        "LR/SC constrained success sequence",
                        "missing explicit constrained_loop_retry_budget",
                    )
                })?;
            let counter = lease_record_only_integer_registers_for_instruction(
                main_instruction,
                config,
                1,
                "LR/SC constrained success sequence",
                "finite retry counter",
            )?
            .into_iter()
            .next()
            .expect("one requested retry counter");
            let suffix = rng.random::<u64>();
            let retry_label = format!(".Lriscv_lrsc_retry_{suffix:016x}");
            let failed_attempt_label = format!(".Lriscv_lrsc_retry_failed_{suffix:016x}");
            let success_label = format!(".Lriscv_lrsc_retry_success_{suffix:016x}");
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: counter,
                immediate: XLenImmediate::from_i64_for(
                    config.isa_profile,
                    i64::from(retry_budget),
                )?,
                purpose: LoadImmediatePurpose::LrScRetryCounter { retry_budget },
            }));
            pre_instructions.push(T::from(PseudoInstruction::Label {
                name: retry_label.clone(),
            }));
            pre_instructions.push(decode_sequence_instruction(&lr, config)?);
            let counter_number = ValidatedValue::get(&counter);
            let decrement = format!("addi x{counter_number}, x{counter_number}, -1");
            Ok(vec![
                T::from(PseudoInstruction::BranchNotZero {
                    rs: status,
                    label: failed_attempt_label.clone(),
                }),
                T::from(PseudoInstruction::Jump {
                    label: success_label.clone(),
                }),
                T::from(PseudoInstruction::Label {
                    name: failed_attempt_label,
                }),
                decode_sequence_instruction(&decrement, config)?,
                T::from(PseudoInstruction::BranchNotZero {
                    rs: counter,
                    label: retry_label,
                }),
                decode_sequence_instruction("ebreak", config)?,
                T::from(PseudoInstruction::Label {
                    name: success_label,
                }),
            ])
        }
        crate::StoreConditionalScenario::ForcedFailureByInterveningSc => {
            if !config
                .lr_sc_execution_config
                .trap_handlers_preserve_forced_failure
            {
                return Err(RandomGenerationError::new(
                    "LR/SC forced-failure sequence",
                    "ForcedFailureByInterveningSc requires trap_handlers_preserve_forced_failure=true",
                ));
            }
            // The helper SC is after the latest LR and before the generated SC. The Zalrsc
            // failure rule therefore requires the generated SC to fail, regardless of whether
            // the helper itself succeeds. Both SCs also invalidate the local reservation.
            pre_instructions.push(decode_sequence_instruction(&lr, config)?);
            pre_instructions.push(decode_sequence_instruction(&clearing_sc, config)?);
            Ok(Vec::new())
        }
    }
}

fn division_scenario_is_compatible(
    scenario: crate::IntegerDivisionScenario,
    operation: IntegerDivisionOperation,
) -> bool {
    use crate::IntegerDivisionScenario;

    match scenario {
        IntegerDivisionScenario::SignedOverflow
        | IntegerDivisionScenario::SignedExtremes
        | IntegerDivisionScenario::NegativeOneDivisor
        | IntegerDivisionScenario::OppositeSigns => operation.is_signed(),
        IntegerDivisionScenario::UnsignedExtremes => !operation.is_signed(),
        IntegerDivisionScenario::WordHighBitsNoise => operation.is_word(),
        IntegerDivisionScenario::ZeroDividend
        | IntegerDivisionScenario::ZeroDivisor
        | IntegerDivisionScenario::EqualNonzero
        | IntegerDivisionScenario::DividendLessThanDivisor
        | IntegerDivisionScenario::UnitDivisor
        | IntegerDivisionScenario::ExactMultiple
        | IntegerDivisionScenario::NonzeroRemainder
        | IntegerDivisionScenario::AlternatingBits => true,
    }
}

fn widen_division_operand(low_bits: u64, width: u8, signed: bool, xlen_bits: u8) -> u64 {
    if width == xlen_bits {
        return low_bits;
    }
    debug_assert_eq!(width, 32);
    debug_assert_eq!(xlen_bits, 64);
    if signed && low_bits & (1u64 << 31) != 0 {
        low_bits | !u64::from(u32::MAX)
    } else {
        low_bits
    }
}

fn division_scenario_operands(
    scenario: crate::IntegerDivisionScenario,
    operation: IntegerDivisionOperation,
    config: &RandomConfig,
) -> (u64, u64, bool) {
    use crate::IntegerDivisionScenario;

    let width = operation.operand_bits(config);
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let signed_min = 1u64 << (width - 1);
    let signed_max = signed_min - 1;
    let alternating = 0xaaaa_aaaa_aaaa_aaaau64 & mask;

    if scenario == IntegerDivisionScenario::WordHighBitsNoise {
        return (0xaaaa_aaaa_8000_0000, 0x5555_5555_0000_0003, false);
    }

    let (dividend, divisor, alias_sources) = match scenario {
        IntegerDivisionScenario::ZeroDividend => (0, 3, false),
        IntegerDivisionScenario::ZeroDivisor => (0xa5a5_5a5a_a5a5_5a5au64 & mask, 0, false),
        IntegerDivisionScenario::EqualNonzero => (3, 3, true),
        IntegerDivisionScenario::DividendLessThanDivisor => (2, 3, false),
        IntegerDivisionScenario::UnitDivisor => (alternating, 1, false),
        IntegerDivisionScenario::NegativeOneDivisor => (signed_max, mask, false),
        IntegerDivisionScenario::ExactMultiple => (0x1234 * 17, 17, false),
        IntegerDivisionScenario::NonzeroRemainder => (0x1234 * 17 + 5, 17, false),
        IntegerDivisionScenario::OppositeSigns => {
            (mask.wrapping_add(1).wrapping_sub(12_345), 37, false)
        }
        IntegerDivisionScenario::SignedOverflow => (signed_min, mask, false),
        IntegerDivisionScenario::SignedExtremes => (signed_max, signed_min, false),
        IntegerDivisionScenario::UnsignedExtremes => (mask, signed_min, false),
        IntegerDivisionScenario::AlternatingBits => (alternating, 3, false),
        IntegerDivisionScenario::WordHighBitsNoise => unreachable!(),
    };
    (
        widen_division_operand(dividend, width, operation.is_signed(), config.xlen_bits()),
        widen_division_operand(divisor, width, operation.is_signed(), config.xlen_bits()),
        alias_sources,
    )
}

fn add_sub_scenario_is_compatible(
    scenario: crate::IntegerAddSubScenario,
    operation: IntegerAddSubOperation,
) -> bool {
    use crate::IntegerAddSubScenario;

    match scenario {
        IntegerAddSubScenario::UnsignedCarryOut => operation.is_add(),
        IntegerAddSubScenario::UnsignedBorrow => !operation.is_add(),
        IntegerAddSubScenario::LongCarryPropagation => operation.is_add(),
        IntegerAddSubScenario::LongBorrowPropagation => !operation.is_add(),
        IntegerAddSubScenario::WordHighBitsNoise => operation.is_word(),
        IntegerAddSubScenario::ZeroIdentity
        | IntegerAddSubScenario::EqualNonzero
        | IntegerAddSubScenario::NoCarryOrBorrow
        | IntegerAddSubScenario::SignBitTransition
        | IntegerAddSubScenario::CancellationToZero
        | IntegerAddSubScenario::SignedPositiveOverflow
        | IntegerAddSubScenario::SignedNegativeOverflow
        | IntegerAddSubScenario::AlternatingBits => true,
    }
}

fn add_sub_scenario_operands(
    scenario: crate::IntegerAddSubScenario,
    operation: IntegerAddSubOperation,
    config: &RandomConfig,
) -> (u64, u64, bool) {
    use crate::IntegerAddSubScenario;

    let width = operation.operand_bits(config);
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let signed_min = 1u64 << (width - 1);
    let signed_max = signed_min - 1;
    let internal_boundary = if width == 64 { 48 } else { 24 };
    let internal_first_clear = 1u64 << internal_boundary;

    if scenario == IntegerAddSubScenario::WordHighBitsNoise {
        return if operation.is_add() {
            (0xaaaa_aaaa_ffff_ffff, 0x5555_5555_0000_0001, false)
        } else {
            (0xaaaa_aaaa_0000_0000, 0x5555_5555_0000_0001, false)
        };
    }

    let (lhs, rhs, alias_sources) = match scenario {
        IntegerAddSubScenario::ZeroIdentity => (0xa5a5_5a5a_a5a5_5a5au64 & mask, 0, false),
        IntegerAddSubScenario::EqualNonzero => (3, 3, true),
        IntegerAddSubScenario::UnsignedCarryOut => (mask, 1, false),
        IntegerAddSubScenario::UnsignedBorrow => (0, 1, false),
        IntegerAddSubScenario::NoCarryOrBorrow if operation.is_add() => (mask - 1, 1, false),
        IntegerAddSubScenario::NoCarryOrBorrow => (mask, 1, false),
        IntegerAddSubScenario::LongCarryPropagation => (internal_first_clear - 1, 1, false),
        IntegerAddSubScenario::LongBorrowPropagation => (internal_first_clear, 1, false),
        IntegerAddSubScenario::SignBitTransition if operation.is_add() => {
            (signed_min, signed_max, false)
        }
        IntegerAddSubScenario::SignBitTransition => (signed_max, signed_min, false),
        IntegerAddSubScenario::CancellationToZero if operation.is_add() => {
            (0x1234, mask.wrapping_add(1).wrapping_sub(0x1234), false)
        }
        IntegerAddSubScenario::CancellationToZero => (0x1234, 0x1234, true),
        IntegerAddSubScenario::SignedPositiveOverflow if operation.is_add() => {
            (signed_max, 1, false)
        }
        IntegerAddSubScenario::SignedPositiveOverflow => (signed_max, mask, false),
        IntegerAddSubScenario::SignedNegativeOverflow if operation.is_add() => {
            (signed_min, mask, false)
        }
        IntegerAddSubScenario::SignedNegativeOverflow => (signed_min, 1, false),
        IntegerAddSubScenario::AlternatingBits => (
            0xaaaa_aaaa_aaaa_aaaau64 & mask,
            0x5555_5555_5555_5555u64 & mask,
            false,
        ),
        IntegerAddSubScenario::WordHighBitsNoise => unreachable!(),
    };
    (lhs, rhs, alias_sources)
}

fn comparison_scenario_operands(
    scenario: crate::IntegerComparisonScenario,
    config: &RandomConfig,
) -> (u64, u64, bool) {
    use crate::IntegerComparisonScenario;

    let width = config.xlen_bits();
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let signed_min = 1u64 << (width - 1);
    let signed_max = signed_min - 1;
    match scenario {
        IntegerComparisonScenario::EqualNonzero => (3, 3, true),
        IntegerComparisonScenario::LowAscending => (0, 1, false),
        IntegerComparisonScenario::LowDescending => (1, 0, false),
        IntegerComparisonScenario::SignBitVsZero => (signed_min, 0, false),
        IntegerComparisonScenario::ZeroVsSignBit => (0, signed_min, false),
        IntegerComparisonScenario::SignedMaxVsSignedMin => (signed_max, signed_min, false),
        IntegerComparisonScenario::SignedMinVsSignedMax => (signed_min, signed_max, false),
        IntegerComparisonScenario::AlternatingBits => (
            0xaaaa_aaaa_aaaa_aaaau64 & mask,
            0x5555_5555_5555_5555u64 & mask,
            false,
        ),
    }
}

fn multiply_scenario_is_compatible(
    scenario: crate::IntegerMultiplyScenario,
    operation: IntegerMultiplyOperation,
) -> bool {
    use crate::IntegerMultiplyScenario;

    match scenario {
        IntegerMultiplyScenario::SignedMinTimesNegativeOne
        | IntegerMultiplyScenario::SignedMinSquared => {
            operation == IntegerMultiplyOperation::SignedHigh
        }
        IntegerMultiplyScenario::SignedNegativeTimesUnsignedMax => {
            operation == IntegerMultiplyOperation::SignedUnsignedHigh
        }
        IntegerMultiplyScenario::UnsignedMaxSquared => {
            operation == IntegerMultiplyOperation::UnsignedHigh
        }
        IntegerMultiplyScenario::WordHighBitsNoise => operation.is_word(),
        IntegerMultiplyScenario::ZeroProduct
        | IntegerMultiplyScenario::OneIdentity
        | IntegerMultiplyScenario::EqualNonzero
        | IntegerMultiplyScenario::PowerOfTwoCrossTerm
        | IntegerMultiplyScenario::AlternatingBits => true,
    }
}

fn multiply_scenario_operands(
    scenario: crate::IntegerMultiplyScenario,
    operation: IntegerMultiplyOperation,
    config: &RandomConfig,
) -> (u64, u64, bool) {
    use crate::IntegerMultiplyScenario;

    let width = operation.operand_bits(config);
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let signed_min = 1u64 << (width - 1);

    if scenario == IntegerMultiplyScenario::WordHighBitsNoise {
        return (0xaaaa_aaaa_ffff_ffff, 0x5555_5555_0000_0002, false);
    }

    match scenario {
        IntegerMultiplyScenario::ZeroProduct => (0, 0xa5a5_5a5a_a5a5_5a5au64 & mask, false),
        IntegerMultiplyScenario::OneIdentity => (1, 0xa5a5_5a5a_a5a5_5a5au64 & mask, false),
        IntegerMultiplyScenario::EqualNonzero => (3, 3, true),
        IntegerMultiplyScenario::PowerOfTwoCrossTerm => (signed_min, 2, false),
        IntegerMultiplyScenario::SignedMinTimesNegativeOne => (signed_min, mask, false),
        IntegerMultiplyScenario::SignedMinSquared => (signed_min, signed_min, false),
        IntegerMultiplyScenario::SignedNegativeTimesUnsignedMax => (mask, mask, false),
        IntegerMultiplyScenario::UnsignedMaxSquared => (mask, mask, false),
        IntegerMultiplyScenario::AlternatingBits => (
            0xaaaa_aaaa_aaaa_aaaau64 & mask,
            0x5555_5555_5555_5555u64 & mask,
            false,
        ),
        IntegerMultiplyScenario::WordHighBitsNoise => unreachable!(),
    }
}

fn directed_integer_register_candidates(
    desired_bits: u64,
    excluded: &[u8],
    config: &RandomConfig,
) -> Vec<u8> {
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    segments
        .numbers()
        .filter(|number| config.integer_register_is_comparable(*number))
        .filter(|number| (desired_bits == 0 || *number != 0) && !excluded.contains(number))
        .collect()
}

fn choose_directed_integer_source_register<R: rand::Rng, S: fmt::Debug>(
    sequence_type: &'static str,
    operand_name: &str,
    desired_bits: u64,
    excluded: &[u8],
    scenario: S,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<u8, RandomGenerationError> {
    let candidates = directed_integer_register_candidates(desired_bits, excluded, config);
    if candidates.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            sequence_type,
            format!(
                "{scenario:?} cannot assign {operand_name}={desired_bits:#x} from integer register segments {:?} outside {excluded:?}",
                segments.as_slice()
            ),
        ));
    }
    Ok(candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "directed-integer-source-register",
    )])
}

fn append_directed_binary_integer_setup<T, R, S>(
    sequence_type: &'static str,
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    lhs: u64,
    rhs: u64,
    alias_sources: bool,
    scenario: S,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
    S: Copy + fmt::Debug,
{
    let xs1 = choose_directed_integer_source_register(
        sequence_type,
        "xs1",
        lhs,
        &[],
        scenario,
        rng,
        config,
    )?;
    let xs2 = if alias_sources {
        xs1
    } else {
        choose_directed_integer_source_register(
            sequence_type,
            "xs2",
            rhs,
            &[xs1],
            scenario,
            rng,
            config,
        )?
    };
    for (operand_name, register_number) in [("xs1", xs1), ("xs2", xs2)] {
        main_instruction
            .set_register_operand(
                operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: register_number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    sequence_type,
                    format!("failed to assign {operand_name}=x{register_number}: {error}"),
                )
            })?;
    }

    let profile = config.isa_profile;
    let mut initialized = Vec::new();
    for (register_number, value) in [(xs1, lhs), (xs2, rhs)] {
        if register_number == 0 || initialized.contains(&register_number) {
            continue;
        }
        initialized.push(register_number);
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(register_number).map_err(|error| {
                RandomGenerationError::new(
                    sequence_type,
                    format!("invalid source register x{register_number}: {error}"),
                )
            })?,
            immediate: XLenImmediate::from_unsigned_bits_for(profile, value),
            purpose: LoadImmediatePurpose::Generic,
        }));
    }
    Ok(())
}

fn append_integer_add_sub_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerAddSubOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let configured = &config.scalar_integer_execution_config.add_sub_scenarios;
    if configured.is_empty() {
        return Ok(());
    }
    let compatible = configured
        .iter()
        .copied()
        .filter(|scenario| add_sub_scenario_is_compatible(*scenario, operation))
        .collect::<Vec<_>>();
    if compatible.is_empty() {
        return Err(RandomGenerationError::new(
            "integer add/sub sequence",
            format!(
                "add_sub_scenarios {configured:?} contains no scenario compatible with {operation:?}"
            ),
        ));
    }
    let scenario = compatible[crate::choose_generation_candidate_index(
        rng,
        config,
        compatible.len(),
        "integer-add-sub-scenario",
    )];
    let (lhs, rhs, alias_sources) = add_sub_scenario_operands(scenario, operation, config);
    append_directed_binary_integer_setup(
        "integer add/sub sequence",
        pre_instructions,
        main_instruction,
        lhs,
        rhs,
        alias_sources,
        scenario,
        rng,
        config,
    )
}

fn append_integer_comparison_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerComparisonOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let configured = &config.scalar_integer_execution_config.comparison_scenarios;
    if configured.is_empty() {
        return Ok(());
    }
    let scenario = configured[crate::choose_generation_candidate_index(
        rng,
        config,
        configured.len(),
        "integer-comparison-scenario",
    )];
    let (lhs, rhs, alias_sources) = comparison_scenario_operands(scenario, config);
    append_directed_binary_integer_setup(
        "integer comparison sequence",
        pre_instructions,
        main_instruction,
        lhs,
        rhs,
        alias_sources,
        scenario,
        rng,
        config,
    )
    .map_err(|error| error.with_context(format!("operation={operation:?}")))
}

fn append_integer_multiply_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerMultiplyOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let configured = &config.scalar_integer_execution_config.multiply_scenarios;
    if configured.is_empty() {
        return Ok(());
    }
    let compatible = configured
        .iter()
        .copied()
        .filter(|scenario| multiply_scenario_is_compatible(*scenario, operation))
        .collect::<Vec<_>>();
    if compatible.is_empty() {
        return Err(RandomGenerationError::new(
            "integer multiply sequence",
            format!(
                "multiply_scenarios {configured:?} contains no scenario compatible with {operation:?}"
            ),
        ));
    }
    let scenario = compatible[crate::choose_generation_candidate_index(
        rng,
        config,
        compatible.len(),
        "integer-multiply-scenario",
    )];
    let (lhs, rhs, alias_sources) = multiply_scenario_operands(scenario, operation, config);
    append_directed_binary_integer_setup(
        "integer multiply sequence",
        pre_instructions,
        main_instruction,
        lhs,
        rhs,
        alias_sources,
        scenario,
        rng,
        config,
    )
}

fn shift_scenario_is_compatible(
    scenario: crate::IntegerShiftScenario,
    operation: IntegerShiftOperation,
) -> bool {
    match scenario {
        crate::IntegerShiftScenario::WordHighBitsNoise => operation.is_word(),
        crate::IntegerShiftScenario::ZeroAmountIdentity
        | crate::IntegerShiftScenario::OneBitBoundary
        | crate::IntegerShiftScenario::MaximumEffectiveAmount
        | crate::IntegerShiftScenario::MaskedWidthAmount
        | crate::IntegerShiftScenario::MaskedWidthPlusOne
        | crate::IntegerShiftScenario::AllOnesAmount
        | crate::IntegerShiftScenario::EqualNonzero => true,
    }
}

fn shift_scenario_operands(
    scenario: crate::IntegerShiftScenario,
    operation: IntegerShiftOperation,
    config: &RandomConfig,
) -> (u64, u64, bool) {
    use crate::IntegerShiftScenario;

    let width = operation.operand_bits(config);
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let sign_bit = 1u64 << (width - 1);
    let alternating = 0xaaaa_aaaa_aaaa_aaaau64 & mask;

    if scenario == IntegerShiftScenario::EqualNonzero {
        return (3, 3, true);
    }
    if scenario == IntegerShiftScenario::WordHighBitsNoise {
        return (0xaaaa_aaaa_8000_0001, 0x5555_5555_0000_0021, false);
    }

    let amount = match scenario {
        IntegerShiftScenario::ZeroAmountIdentity => 0,
        IntegerShiftScenario::OneBitBoundary => 1,
        IntegerShiftScenario::MaximumEffectiveAmount => u64::from(width - 1),
        IntegerShiftScenario::MaskedWidthAmount => u64::from(width),
        IntegerShiftScenario::MaskedWidthPlusOne => u64::from(width) + 1,
        IntegerShiftScenario::AllOnesAmount => u64::MAX,
        IntegerShiftScenario::EqualNonzero | IntegerShiftScenario::WordHighBitsNoise => {
            unreachable!("handled before operation-specific source construction")
        }
    };
    let effective_index = amount & u64::from(width - 1);
    let value = match operation {
        IntegerShiftOperation::BitClear => mask,
        IntegerShiftOperation::BitExtract => 1u64 << effective_index,
        IntegerShiftOperation::BitInvert => alternating,
        IntegerShiftOperation::BitSet => 0,
        _ => match scenario {
            IntegerShiftScenario::ZeroAmountIdentity => alternating,
            IntegerShiftScenario::OneBitBoundary | IntegerShiftScenario::MaskedWidthPlusOne => {
                sign_bit | 1
            }
            IntegerShiftScenario::MaximumEffectiveAmount => mask,
            IntegerShiftScenario::MaskedWidthAmount | IntegerShiftScenario::AllOnesAmount => {
                alternating
            }
            IntegerShiftScenario::EqualNonzero | IntegerShiftScenario::WordHighBitsNoise => {
                unreachable!("handled before operation-specific source construction")
            }
        },
    };
    (value, amount, false)
}

fn append_integer_shift_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerShiftOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let configured = &config.scalar_integer_execution_config.shift_scenarios;
    if configured.is_empty() {
        return Ok(());
    }
    let compatible = configured
        .iter()
        .copied()
        .filter(|scenario| shift_scenario_is_compatible(*scenario, operation))
        .collect::<Vec<_>>();
    if compatible.is_empty() {
        return Err(RandomGenerationError::new(
            "integer shift/rotate sequence",
            format!(
                "shift_scenarios {configured:?} contains no scenario compatible with {operation:?}"
            ),
        ));
    }
    let scenario = compatible[crate::choose_generation_candidate_index(
        rng,
        config,
        compatible.len(),
        "integer-shift-scenario",
    )];
    let (value, amount, alias_sources) = shift_scenario_operands(scenario, operation, config);
    append_directed_binary_integer_setup(
        "integer shift/rotate sequence",
        pre_instructions,
        main_instruction,
        value,
        amount,
        alias_sources,
        scenario,
        rng,
        config,
    )
}

fn shamt_scenario_is_compatible(
    scenario: crate::IntegerShamtScenario,
    operation: IntegerShamtOperation,
) -> bool {
    match scenario {
        crate::IntegerShamtScenario::ZeroAmountIdentity => !operation.is_compressed(),
        crate::IntegerShamtScenario::WordHighBitsNoise => operation.supports_word_high_bits_noise(),
        crate::IntegerShamtScenario::OneBitBoundary
        | crate::IntegerShamtScenario::MidpointAmount
        | crate::IntegerShamtScenario::MaximumAmount
        | crate::IntegerShamtScenario::AlternatingBits => true,
    }
}

fn shamt_scenario_amount(
    scenario: crate::IntegerShamtScenario,
    operation: IntegerShamtOperation,
    config: &RandomConfig,
) -> u32 {
    let width = u32::from(operation.amount_width(config));
    match scenario {
        crate::IntegerShamtScenario::ZeroAmountIdentity => 0,
        crate::IntegerShamtScenario::OneBitBoundary => 1,
        crate::IntegerShamtScenario::MidpointAmount => width / 2,
        crate::IntegerShamtScenario::MaximumAmount => width - 1,
        crate::IntegerShamtScenario::AlternatingBits => (width / 3).max(1),
        crate::IntegerShamtScenario::WordHighBitsNoise => 1,
    }
}

fn shamt_scenario_source_bits(
    scenario: crate::IntegerShamtScenario,
    operation: IntegerShamtOperation,
    amount: u32,
    config: &RandomConfig,
) -> u64 {
    let width = operation.amount_width(config);
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let alternating = 0xaaaa_aaaa_aaaa_aaaau64 & mask;
    match operation {
        IntegerShamtOperation::BitClear => mask,
        IntegerShamtOperation::BitExtract => 1u64 << amount,
        IntegerShamtOperation::BitInvert => alternating,
        IntegerShamtOperation::BitSet => 0,
        _ => match scenario {
            crate::IntegerShamtScenario::ZeroAmountIdentity => alternating,
            crate::IntegerShamtScenario::OneBitBoundary => (1u64 << (width - 1)) | 1,
            crate::IntegerShamtScenario::MidpointAmount => 0xf0f0_0f0f_f0f0_0f0fu64 & mask,
            crate::IntegerShamtScenario::MaximumAmount => (1u64 << (width - 1)) | 1,
            crate::IntegerShamtScenario::AlternatingBits => alternating,
            crate::IntegerShamtScenario::WordHighBitsNoise => 0xaaaa_aaaa_8000_0001,
        },
    }
}

fn shamt_register_pairs(
    operation: IntegerShamtOperation,
    relationship: crate::IntegerShamtRegisterScenario,
    config: &RandomConfig,
) -> Vec<(u8, u8)> {
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let source_candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .filter(|number| match operation {
            IntegerShamtOperation::CompressedLogicalRight
            | IntegerShamtOperation::CompressedArithmeticRight => (8..=15).contains(number),
            _ => true,
        });
    let destination_candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .collect::<Vec<_>>();
    let mut pairs = Vec::new();
    for source in source_candidates {
        if operation.is_compressed() {
            if relationship == crate::IntegerShamtRegisterScenario::SourceAliasesDestination {
                pairs.push((source, source));
            }
            continue;
        }
        for &destination in &destination_candidates {
            let matches = match relationship {
                crate::IntegerShamtRegisterScenario::DistinctSourceDestination => {
                    source != destination
                }
                crate::IntegerShamtRegisterScenario::SourceAliasesDestination => {
                    source == destination
                }
            };
            if matches {
                pairs.push((source, destination));
            }
        }
    }
    pairs
}

fn ordered_unique<T: Copy + PartialEq>(values: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut unique = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

fn append_integer_shamt_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    setup: Option<IntegerShamtSequenceSetup>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess + InstructionSequenceHints,
    R: rand::Rng,
{
    let Some(setup) = setup else {
        return Ok(());
    };
    let scenarios = &config.scalar_integer_execution_config.shamt_scenarios;
    let relationships = &config
        .scalar_integer_execution_config
        .shamt_register_scenarios;
    if scenarios.is_empty() && relationships.is_empty() {
        return Ok(());
    }
    if scenarios.is_empty() || relationships.is_empty() {
        return Err(RandomGenerationError::new(
            "integer shamt sequence",
            "shamt_scenarios and shamt_register_scenarios must both be nonempty for a directed immediate target",
        ));
    }

    let mut feasible = Vec::new();
    for scenario in scenarios
        .iter()
        .copied()
        .filter(|scenario| shamt_scenario_is_compatible(*scenario, setup.operation))
    {
        let amount = shamt_scenario_amount(scenario, setup.operation, config);
        let source_bits = shamt_scenario_source_bits(scenario, setup.operation, amount, config);
        for relationship in relationships.iter().copied() {
            let pairs = shamt_register_pairs(setup.operation, relationship, config);
            if !pairs.is_empty() {
                feasible.push((scenario, relationship, amount, source_bits, pairs));
            }
        }
    }
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "integer shamt sequence",
            format!(
                "{:#?} cannot realize configured shamt scenarios {scenarios:?} and register relationships {relationships:?} inside integer register domain {:?}",
                setup.operation,
                segments.as_slice()
            ),
        ));
    }

    let scenario_candidates = ordered_unique(feasible.iter().map(|candidate| candidate.0));
    let selected_scenario = scenario_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        scenario_candidates.len(),
        "integer-shamt-scenario",
    )];
    let relationship_candidates = ordered_unique(
        feasible
            .iter()
            .filter(|candidate| candidate.0 == selected_scenario)
            .map(|candidate| candidate.1),
    );
    let selected_relationship = relationship_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        relationship_candidates.len(),
        "integer-shamt-register-relationship",
    )];
    let matching = feasible
        .iter()
        .filter(|candidate| {
            candidate.0 == selected_scenario && candidate.1 == selected_relationship
        })
        .collect::<Vec<_>>();
    let (_, _, amount, source_bits, pairs) = matching[crate::choose_generation_candidate_index(
        rng,
        config,
        matching.len(),
        "integer-shamt-matching-case",
    )];
    let (source_number, destination_number) = pairs[crate::choose_generation_candidate_index(
        rng,
        config,
        pairs.len(),
        "integer-shamt-register-pair",
    )];
    let source_operand_name = setup.operation.source_operand_name();
    main_instruction
        .set_register_operand(
            source_operand_name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number: source_number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "integer shamt sequence",
                format!(
                    "failed to assign {source_operand_name}=x{source_number} for {:?}: {error}",
                    setup.operation
                ),
            )
        })?;
    if source_operand_name != "xd" {
        main_instruction
            .set_register_operand(
                "xd",
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: destination_number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "integer shamt sequence",
                    format!(
                        "failed to assign xd=x{destination_number} for {:?}: {error}",
                        setup.operation
                    ),
                )
            })?;
    }
    main_instruction
        .sequence_set_integer_shamt(*amount)
        .map_err(|error| {
            RandomGenerationError::new(
                "integer shamt sequence",
                format!(
                    "failed to assign shamt={amount} for {:?}: {error}",
                    setup.operation
                ),
            )
        })?;
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(source_number).map_err(|error| {
            RandomGenerationError::new(
                "integer shamt sequence",
                format!("invalid source register x{source_number}: {error}"),
            )
        })?,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, *source_bits),
        purpose: LoadImmediatePurpose::Generic,
    }));
    Ok(())
}

fn bitmanip_scenario_is_compatible(
    scenario: crate::IntegerBitManipScenario,
    operation: IntegerBitManipOperation,
) -> bool {
    use crate::IntegerBitManipScenario;

    match scenario {
        IntegerBitManipScenario::ZeroBoundary | IntegerBitManipScenario::OnesBoundary => {
            operation.is_boolean()
                || operation.is_address_generation()
                || operation.is_carryless_multiply()
        }
        IntegerBitManipScenario::AlternatingBits => {
            operation.is_boolean()
                || operation.is_address_generation()
                || operation.is_signed_minmax()
                || operation.is_unsigned_minmax()
                || operation.is_carryless_multiply()
        }
        IntegerBitManipScenario::EqualNonzero => true,
        IntegerBitManipScenario::SignedExtremes => operation.is_signed_minmax(),
        IntegerBitManipScenario::UnsignedExtremes => operation.is_unsigned_minmax(),
        IntegerBitManipScenario::CarrylessCrossHalf => operation.is_carryless_multiply(),
        IntegerBitManipScenario::ConditionalZero | IntegerBitManipScenario::ConditionalNonzero => {
            operation.is_conditional_zero()
        }
        IntegerBitManipScenario::WordHighBitsNoise => operation.is_unsigned_word(),
    }
}

fn bitmanip_scenario_operands(
    scenario: crate::IntegerBitManipScenario,
    operation: IntegerBitManipOperation,
    config: &RandomConfig,
) -> (u64, u64) {
    use crate::IntegerBitManipScenario;

    let width = config.xlen_bits();
    let mask = if width == 64 {
        u64::MAX
    } else {
        u64::from(u32::MAX)
    };
    let sign_bit = 1u64 << (width - 1);
    let alternating_high = 0xaaaa_aaaa_aaaa_aaaau64 & mask;
    let alternating_low = 0x5555_5555_5555_5555u64 & mask;

    match scenario {
        IntegerBitManipScenario::ZeroBoundary if operation.is_boolean() => (0, alternating_high),
        IntegerBitManipScenario::ZeroBoundary => (alternating_high, 0),
        IntegerBitManipScenario::OnesBoundary => {
            if operation.is_carryless_multiply() {
                (alternating_high, 1)
            } else if operation.is_address_generation() {
                (mask, 1)
            } else {
                (alternating_high, mask)
            }
        }
        IntegerBitManipScenario::AlternatingBits => {
            if operation.is_boolean() {
                (alternating_high, 0x3333_3333_3333_3333u64 & mask)
            } else {
                (alternating_high, alternating_low)
            }
        }
        IntegerBitManipScenario::EqualNonzero => (3, 3),
        IntegerBitManipScenario::SignedExtremes => (sign_bit, sign_bit - 1),
        IntegerBitManipScenario::UnsignedExtremes => (mask, 0),
        IntegerBitManipScenario::CarrylessCrossHalf => (sign_bit | 1, 3),
        IntegerBitManipScenario::ConditionalZero => (alternating_high, 0),
        IntegerBitManipScenario::ConditionalNonzero => (alternating_high, 3),
        IntegerBitManipScenario::WordHighBitsNoise => {
            (0xaaaa_aaaa_8000_0001, 0x5555_5555_0000_0003)
        }
    }
}

fn bitmanip_relationship_is_feasible(
    relationship: crate::IntegerBitManipRegisterScenario,
    lhs: u64,
    rhs: u64,
    config: &RandomConfig,
) -> bool {
    use crate::IntegerBitManipRegisterScenario;

    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let nonzero_count = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .count();
    // x0 is an architectural constant source, not an ordinary value-carrying
    // register. An explicitly requested x0 relationship may therefore use it
    // outside the configurable ordinary writable-register range.
    let includes_x0 = true;
    match relationship {
        IntegerBitManipRegisterScenario::AllDistinct => nonzero_count >= 3,
        IntegerBitManipRegisterScenario::DestinationAliasesSource1
        | IntegerBitManipRegisterScenario::DestinationAliasesSource2 => nonzero_count >= 2,
        IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct => {
            lhs == rhs && nonzero_count >= 2
        }
        IntegerBitManipRegisterScenario::AllAlias => lhs == rhs && nonzero_count >= 1,
        IntegerBitManipRegisterScenario::Source1IsZeroRegister => {
            lhs == 0 && includes_x0 && nonzero_count >= 2
        }
        IntegerBitManipRegisterScenario::Source2IsZeroRegister => {
            rhs == 0 && includes_x0 && nonzero_count >= 2
        }
    }
}

fn bitmanip_register_triples(
    relationship: crate::IntegerBitManipRegisterScenario,
    lhs: u64,
    rhs: u64,
    config: &RandomConfig,
) -> Vec<(u8, u8, u8)> {
    use crate::IntegerBitManipRegisterScenario;

    if !bitmanip_relationship_is_feasible(relationship, lhs, rhs, config) {
        return Vec::new();
    }
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let nonzero = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .collect::<Vec<_>>();
    let mut triples = Vec::new();
    match relationship {
        IntegerBitManipRegisterScenario::AllDistinct => {
            for &xs1 in &nonzero {
                for &xs2 in &nonzero {
                    for &xd in &nonzero {
                        if xs1 != xs2 && xs1 != xd && xs2 != xd {
                            triples.push((xs1, xs2, xd));
                        }
                    }
                }
            }
        }
        IntegerBitManipRegisterScenario::DestinationAliasesSource1 => {
            for &xs1 in &nonzero {
                for &xs2 in &nonzero {
                    if xs1 != xs2 {
                        triples.push((xs1, xs2, xs1));
                    }
                }
            }
        }
        IntegerBitManipRegisterScenario::DestinationAliasesSource2 => {
            for &xs1 in &nonzero {
                for &xs2 in &nonzero {
                    if xs1 != xs2 {
                        triples.push((xs1, xs2, xs2));
                    }
                }
            }
        }
        IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct => {
            for &source in &nonzero {
                for &xd in &nonzero {
                    if source != xd {
                        triples.push((source, source, xd));
                    }
                }
            }
        }
        IntegerBitManipRegisterScenario::AllAlias => {
            triples.extend(
                nonzero
                    .iter()
                    .copied()
                    .map(|register| (register, register, register)),
            );
        }
        IntegerBitManipRegisterScenario::Source1IsZeroRegister => {
            for &xs2 in &nonzero {
                for &xd in &nonzero {
                    if xs2 != xd {
                        triples.push((0, xs2, xd));
                    }
                }
            }
        }
        IntegerBitManipRegisterScenario::Source2IsZeroRegister => {
            for &xs1 in &nonzero {
                for &xd in &nonzero {
                    if xs1 != xd {
                        triples.push((xs1, 0, xd));
                    }
                }
            }
        }
    }
    triples
}

fn append_integer_bitmanip_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerBitManipOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let scenarios = &config.scalar_integer_execution_config.bitmanip_scenarios;
    let relationships = &config
        .scalar_integer_execution_config
        .bitmanip_register_scenarios;
    if scenarios.is_empty() && relationships.is_empty() {
        return Ok(());
    }
    if scenarios.is_empty() || relationships.is_empty() {
        return Err(RandomGenerationError::new(
            "integer bit-manipulation sequence",
            "bitmanip_scenarios and bitmanip_register_scenarios must both be nonempty for a directed target",
        ));
    }

    let mut feasible = Vec::new();
    for scenario in scenarios
        .iter()
        .copied()
        .filter(|scenario| bitmanip_scenario_is_compatible(*scenario, operation))
    {
        let (lhs, rhs) = bitmanip_scenario_operands(scenario, operation, config);
        for relationship in relationships.iter().copied() {
            if bitmanip_relationship_is_feasible(relationship, lhs, rhs, config) {
                feasible.push((scenario, relationship, lhs, rhs));
            }
        }
    }
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "integer bit-manipulation sequence",
            format!(
                "{operation:?} cannot realize configured bitmanip scenarios {scenarios:?} and register relationships {relationships:?} inside integer register domain {:?}",
                segments.as_slice()
            ),
        ));
    }

    let scenario_candidates = ordered_unique(feasible.iter().map(|candidate| candidate.0));
    let scenario = scenario_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        scenario_candidates.len(),
        "integer-bitmanip-scenario",
    )];
    let relationship_candidates = ordered_unique(
        feasible
            .iter()
            .filter(|candidate| candidate.0 == scenario)
            .map(|candidate| candidate.1),
    );
    let relationship = relationship_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        relationship_candidates.len(),
        "integer-bitmanip-register-relationship",
    )];
    let matching = feasible
        .iter()
        .filter(|candidate| candidate.0 == scenario && candidate.1 == relationship)
        .collect::<Vec<_>>();
    let (_, _, lhs, rhs) = *matching[crate::choose_generation_candidate_index(
        rng,
        config,
        matching.len(),
        "integer-bitmanip-matching-case",
    )];
    let triples = bitmanip_register_triples(relationship, lhs, rhs, config);
    let (xs1, xs2, xd) = triples[crate::choose_generation_candidate_index(
        rng,
        config,
        triples.len(),
        "integer-bitmanip-register-triple",
    )];
    for (operand_name, register_number) in [("xs1", xs1), ("xs2", xs2), ("xd", xd)] {
        main_instruction
            .set_register_operand(
                operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: register_number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "integer bit-manipulation sequence",
                    format!(
                        "failed to assign {operand_name}=x{register_number} for {operation:?} {scenario:?} {relationship:?}: {error}"
                    ),
                )
            })?;
    }

    let mut initialized = Vec::new();
    for (register_number, value) in [(xs1, lhs), (xs2, rhs)] {
        if register_number == 0 || initialized.contains(&register_number) {
            continue;
        }
        initialized.push(register_number);
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(register_number).map_err(|error| {
                RandomGenerationError::new(
                    "integer bit-manipulation sequence",
                    format!("invalid source register x{register_number}: {error}"),
                )
            })?,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, value),
            purpose: LoadImmediatePurpose::Generic,
        }));
    }
    Ok(())
}

fn unary_bitmanip_scenario_is_compatible(
    scenario: crate::IntegerUnaryBitManipScenario,
    operation: IntegerUnaryBitManipOperation,
) -> bool {
    use crate::IntegerUnaryBitManipScenario;

    match scenario {
        IntegerUnaryBitManipScenario::Zero
        | IntegerUnaryBitManipScenario::AllOnes
        | IntegerUnaryBitManipScenario::AlternatingBits => true,
        IntegerUnaryBitManipScenario::LeastSignificantOne
        | IntegerUnaryBitManipScenario::MostSignificantOne => {
            operation.is_count() || operation.is_bit_permutation()
        }
        IntegerUnaryBitManipScenario::SparseBytes => operation.is_byte_permutation(),
        IntegerUnaryBitManipScenario::PositiveExtensionBoundary
        | IntegerUnaryBitManipScenario::NegativeExtensionBoundary => operation.is_extension(),
        IntegerUnaryBitManipScenario::WordHighBitsNoise => operation.is_word_count(),
        IntegerUnaryBitManipScenario::InterleaveHalves => operation.is_interleave(),
    }
}

fn unary_bitmanip_scenario_source(
    scenario: crate::IntegerUnaryBitManipScenario,
    operation: IntegerUnaryBitManipOperation,
    config: &RandomConfig,
) -> u64 {
    use crate::IntegerUnaryBitManipScenario;

    let xlen = config.xlen_bits();
    let mask = if xlen == 64 {
        u64::MAX
    } else {
        u64::from(u32::MAX)
    };
    let operand_width = if operation.is_word_count() { 32 } else { xlen };
    match scenario {
        IntegerUnaryBitManipScenario::Zero => 0,
        IntegerUnaryBitManipScenario::AllOnes => mask,
        IntegerUnaryBitManipScenario::LeastSignificantOne => 1,
        IntegerUnaryBitManipScenario::MostSignificantOne => 1u64 << (operand_width - 1),
        IntegerUnaryBitManipScenario::AlternatingBits => 0xaaaa_aaaa_aaaa_aaaa & mask,
        IntegerUnaryBitManipScenario::SparseBytes => 0x0200_8001_8000_0140 & mask,
        IntegerUnaryBitManipScenario::PositiveExtensionBoundary => match operation {
            IntegerUnaryBitManipOperation::SignExtendByte => (0xa5a5_5a5a_a5a5_5a00 | 0x7f) & mask,
            IntegerUnaryBitManipOperation::SignExtendHalfword
            | IntegerUnaryBitManipOperation::ZeroExtendHalfword => {
                (0xa5a5_5a5a_a5a5_0000 | 0x7fff) & mask
            }
            _ => unreachable!("extension scenario was filtered by operation compatibility"),
        },
        IntegerUnaryBitManipScenario::NegativeExtensionBoundary => match operation {
            IntegerUnaryBitManipOperation::SignExtendByte => (0x5a5a_a5a5_5a5a_a500 | 0x80) & mask,
            IntegerUnaryBitManipOperation::SignExtendHalfword
            | IntegerUnaryBitManipOperation::ZeroExtendHalfword => {
                (0x5a5a_a5a5_5a5a_0000 | 0x8000) & mask
            }
            _ => unreachable!("extension scenario was filtered by operation compatibility"),
        },
        IntegerUnaryBitManipScenario::WordHighBitsNoise => 0xa5a5_5a5a_8001_0080,
        IntegerUnaryBitManipScenario::InterleaveHalves => 0xa5c3_5a3c,
    }
}

fn unary_bitmanip_register_pairs(
    relationship: crate::IntegerUnaryBitManipRegisterScenario,
    source: u64,
    config: &RandomConfig,
) -> Vec<(u8, u8)> {
    use crate::IntegerUnaryBitManipRegisterScenario;

    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let nonzero = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .collect::<Vec<_>>();
    match relationship {
        IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination => nonzero
            .iter()
            .flat_map(|&xs1| {
                nonzero
                    .iter()
                    .copied()
                    .filter(move |&xd| xs1 != xd)
                    .map(move |xd| (xs1, xd))
            })
            .collect(),
        IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination => nonzero
            .into_iter()
            .map(|register| (register, register))
            .collect(),
        IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister if source == 0 => {
            nonzero.into_iter().map(|xd| (0, xd)).collect()
        }
        IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister => Vec::new(),
    }
}

fn append_integer_unary_bitmanip_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerUnaryBitManipOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let scenarios = &config
        .scalar_integer_execution_config
        .unary_bitmanip_scenarios;
    let relationships = &config
        .scalar_integer_execution_config
        .unary_bitmanip_register_scenarios;
    if scenarios.is_empty() && relationships.is_empty() {
        return Ok(());
    }
    if scenarios.is_empty() || relationships.is_empty() {
        return Err(RandomGenerationError::new(
            "integer unary bit-manipulation sequence",
            "unary_bitmanip_scenarios and unary_bitmanip_register_scenarios must both be nonempty for a directed target",
        ));
    }

    let mut feasible = Vec::new();
    for scenario in scenarios
        .iter()
        .copied()
        .filter(|scenario| unary_bitmanip_scenario_is_compatible(*scenario, operation))
    {
        let source = unary_bitmanip_scenario_source(scenario, operation, config);
        for relationship in relationships.iter().copied() {
            let pairs = unary_bitmanip_register_pairs(relationship, source, config);
            if !pairs.is_empty() {
                feasible.push((scenario, relationship, source, pairs));
            }
        }
    }
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "integer unary bit-manipulation sequence",
            format!(
                "{operation:?} cannot realize configured unary bitmanip scenarios {scenarios:?} and register relationships {relationships:?} inside integer register domain {:?}",
                segments.as_slice()
            ),
        ));
    }

    let scenario_candidates = ordered_unique(feasible.iter().map(|candidate| candidate.0));
    let selected_scenario = scenario_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        scenario_candidates.len(),
        "integer-unary-bitmanip-scenario",
    )];
    let relationship_candidates = ordered_unique(
        feasible
            .iter()
            .filter(|candidate| candidate.0 == selected_scenario)
            .map(|candidate| candidate.1),
    );
    let selected_relationship = relationship_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        relationship_candidates.len(),
        "integer-unary-bitmanip-register-relationship",
    )];
    let matching = feasible
        .iter()
        .filter(|candidate| {
            candidate.0 == selected_scenario && candidate.1 == selected_relationship
        })
        .collect::<Vec<_>>();
    let (scenario, relationship, source, pairs) = matching
        [crate::choose_generation_candidate_index(
            rng,
            config,
            matching.len(),
            "integer-unary-bitmanip-matching-case",
        )];
    let (xs1, xd) = pairs[crate::choose_generation_candidate_index(
        rng,
        config,
        pairs.len(),
        "integer-unary-bitmanip-register-pair",
    )];
    for (operand_name, register_number) in [("xs1", xs1), ("xd", xd)] {
        main_instruction
            .set_register_operand(
                operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: register_number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "integer unary bit-manipulation sequence",
                    format!(
                        "failed to assign {operand_name}=x{register_number} for {operation:?} {scenario:?} {relationship:?}: {error}"
                    ),
                )
            })?;
    }

    if xs1 != 0 {
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(xs1).map_err(|error| {
                RandomGenerationError::new(
                    "integer unary bit-manipulation sequence",
                    format!("invalid source register x{xs1}: {error}"),
                )
            })?,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, *source),
            purpose: LoadImmediatePurpose::Generic,
        }));
    }
    Ok(())
}

fn crypto_scenario_is_compatible(
    scenario: crate::IntegerCryptoScenario,
    operation: IntegerCryptoOperation,
    config: &RandomConfig,
) -> bool {
    use crate::IntegerCryptoScenario;

    match scenario {
        IntegerCryptoScenario::Zero
        | IntegerCryptoScenario::AllOnes
        | IntegerCryptoScenario::AlternatingBits
        | IntegerCryptoScenario::LeastSignificantOne
        | IntegerCryptoScenario::MostSignificantOne => true,
        IntegerCryptoScenario::EqualNonzero => !operation.is_unary(),
        IntegerCryptoScenario::PackHalfwordBoundaries => {
            matches!(
                operation,
                IntegerCryptoOperation::Pack | IntegerCryptoOperation::PackWord
            )
        }
        IntegerCryptoScenario::PackByteBoundaries => operation == IntegerCryptoOperation::PackBytes,
        IntegerCryptoScenario::XpermIdentity | IntegerCryptoScenario::XpermReverse => {
            operation.is_xperm()
        }
        IntegerCryptoScenario::XpermOutOfRange => {
            operation == IntegerCryptoOperation::CrossbarBytes
                || (operation == IntegerCryptoOperation::CrossbarNibbles && config.is_rv32())
        }
        IntegerCryptoScenario::HashKnownPattern => operation.is_hash(),
        IntegerCryptoScenario::WordHighBitsNoise => {
            config.is_rv64() && operation.has_rv64_word_semantics()
        }
        IntegerCryptoScenario::Sha512CrossWord => {
            config.is_rv32() && operation.is_rv32_sha512_pair()
        }
        IntegerCryptoScenario::CipherKnownPattern => operation.is_cipher(),
        IntegerCryptoScenario::ByteSelectDistinct => operation.uses_byte_select(),
        IntegerCryptoScenario::AesKeyScheduleKnownPattern => operation.is_aes_key_schedule(),
    }
}

fn xperm_table_and_control(
    operation: IntegerCryptoOperation,
    scenario: crate::IntegerCryptoScenario,
    config: &RandomConfig,
) -> (u64, u64) {
    use crate::IntegerCryptoScenario;

    match (operation, config.xlen_bits(), scenario) {
        (IntegerCryptoOperation::CrossbarNibbles, 32, IntegerCryptoScenario::XpermIdentity) => {
            (0x7654_3210, 0x7654_3210)
        }
        (IntegerCryptoOperation::CrossbarNibbles, 64, IntegerCryptoScenario::XpermIdentity) => {
            (0xfedc_ba98_7654_3210, 0xfedc_ba98_7654_3210)
        }
        (IntegerCryptoOperation::CrossbarNibbles, 32, IntegerCryptoScenario::XpermReverse) => {
            (0x7654_3210, 0x0123_4567)
        }
        (IntegerCryptoOperation::CrossbarNibbles, 64, IntegerCryptoScenario::XpermReverse) => {
            (0xfedc_ba98_7654_3210, 0x0123_4567_89ab_cdef)
        }
        (IntegerCryptoOperation::CrossbarNibbles, 32, IntegerCryptoScenario::XpermOutOfRange) => {
            (0x7654_3210, 0x8888_8888)
        }
        (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermIdentity) => {
            (0x3322_1100, 0x0302_0100)
        }
        (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermIdentity) => {
            (0x7766_5544_3322_1100, 0x0706_0504_0302_0100)
        }
        (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermReverse) => {
            (0x3322_1100, 0x0001_0203)
        }
        (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermReverse) => {
            (0x7766_5544_3322_1100, 0x0001_0203_0405_0607)
        }
        (IntegerCryptoOperation::CrossbarBytes, 32, IntegerCryptoScenario::XpermOutOfRange) => {
            (0x3322_1100, 0x0404_0404)
        }
        (IntegerCryptoOperation::CrossbarBytes, 64, IntegerCryptoScenario::XpermOutOfRange) => {
            (0x7766_5544_3322_1100, 0x0808_0808_0808_0808)
        }
        _ => unreachable!("xperm scenario was filtered by operation and XLEN compatibility"),
    }
}

fn crypto_scenario_operands(
    scenario: crate::IntegerCryptoScenario,
    operation: IntegerCryptoOperation,
    config: &RandomConfig,
) -> (u64, u64) {
    use crate::IntegerCryptoScenario;

    let width = config.xlen_bits();
    let mask = if width == 64 {
        u64::MAX
    } else {
        u64::from(u32::MAX)
    };
    let high_bit = 1u64 << (width - 1);
    let alternating_high = 0xaaaa_aaaa_aaaa_aaaa & mask;
    let alternating_low = 0x5555_5555_5555_5555 & mask;
    match scenario {
        IntegerCryptoScenario::Zero => (0, 0),
        IntegerCryptoScenario::AllOnes => (mask, mask),
        IntegerCryptoScenario::AlternatingBits if operation.is_unary() => (alternating_high, 0),
        IntegerCryptoScenario::AlternatingBits => (alternating_high, alternating_low),
        IntegerCryptoScenario::LeastSignificantOne if operation.is_unary() => (1, 0),
        IntegerCryptoScenario::LeastSignificantOne => (1, 2),
        IntegerCryptoScenario::MostSignificantOne if operation.is_unary() => (high_bit, 0),
        IntegerCryptoScenario::MostSignificantOne => (high_bit, high_bit >> 1),
        IntegerCryptoScenario::EqualNonzero => (3, 3),
        IntegerCryptoScenario::PackHalfwordBoundaries => {
            (0xa5a5_5a5a_89ab_cdef & mask, 0x5a5a_a5a5_7654_1234 & mask)
        }
        IntegerCryptoScenario::PackByteBoundaries => {
            (0xa5a5_5a5a_89ab_cd5a & mask, 0x5a5a_a5a5_7654_12a5 & mask)
        }
        IntegerCryptoScenario::XpermIdentity
        | IntegerCryptoScenario::XpermReverse
        | IntegerCryptoScenario::XpermOutOfRange => {
            xperm_table_and_control(operation, scenario, config)
        }
        IntegerCryptoScenario::HashKnownPattern if operation.is_unary() => {
            (0x0123_4567_89ab_cdef & mask, 0)
        }
        IntegerCryptoScenario::HashKnownPattern => (0x0123_4567, 0x89ab_cdef),
        IntegerCryptoScenario::WordHighBitsNoise if operation.is_unary() => {
            (0xa5a5_5a5a_8001_0080, 0)
        }
        IntegerCryptoScenario::WordHighBitsNoise => (0xa5a5_5a5a_89ab_cdef, 0x5a5a_a5a5_7654_1234),
        IntegerCryptoScenario::Sha512CrossWord => (0x0123_4567, 0x89ab_cdef),
        IntegerCryptoScenario::CipherKnownPattern if width == 64 => {
            (0x0011_2233_4455_6677, 0x8899_aabb_ccdd_eeff)
        }
        IntegerCryptoScenario::CipherKnownPattern => (0x1357_9bdf, 0xff7f_5300),
        IntegerCryptoScenario::ByteSelectDistinct if width == 64 => {
            (0xa5a5_5a5a_1357_9bdf, 0x5a5a_a5a5_ff7f_5300)
        }
        IntegerCryptoScenario::ByteSelectDistinct => (0x1357_9bdf, 0xff7f_5300),
        IntegerCryptoScenario::AesKeyScheduleKnownPattern => {
            (0x0001_0203_0405_0607, 0x0809_0a0b_0c0d_0e0f)
        }
    }
}

fn crypto_immediate_values(
    operation: IntegerCryptoOperation,
    config: &RandomConfig,
) -> Result<Vec<Option<u8>>, RandomGenerationError> {
    if operation.uses_byte_select() {
        let values = &config
            .scalar_integer_execution_config
            .crypto_byte_select_values;
        if values.is_empty() {
            return Err(RandomGenerationError::new(
                "integer crypto sequence",
                format!(
                    "{operation:?} requires nonempty crypto_byte_select_values; the generator will not keep a random bs encoding or invent a byte selector"
                ),
            ));
        }
        return Ok(values.iter().copied().map(Some).collect());
    }
    if operation.uses_aes_key_schedule_round() {
        let values = &config
            .scalar_integer_execution_config
            .aes_key_schedule_round_numbers;
        if values.is_empty() {
            return Err(RandomGenerationError::new(
                "integer crypto sequence",
                "Aes64KeySchedule1 requires nonempty aes_key_schedule_round_numbers; the generator will not keep a random rnum encoding or invent a round number",
            ));
        }
        return Ok(values.iter().copied().map(Some).collect());
    }
    Ok(vec![None])
}

fn crypto_register_assignments(
    relationship: crate::IntegerCryptoRegisterScenario,
    operation: IntegerCryptoOperation,
    lhs: u64,
    rhs: u64,
    config: &RandomConfig,
) -> Vec<(u8, Option<u8>, u8)> {
    use crate::{
        IntegerBitManipRegisterScenario, IntegerCryptoRegisterScenario,
        IntegerUnaryBitManipRegisterScenario,
    };

    if operation.is_unary() {
        let unary = match relationship {
            IntegerCryptoRegisterScenario::UnaryDistinctSourceDestination => {
                IntegerUnaryBitManipRegisterScenario::DistinctSourceDestination
            }
            IntegerCryptoRegisterScenario::UnarySourceAliasesDestination => {
                IntegerUnaryBitManipRegisterScenario::SourceAliasesDestination
            }
            IntegerCryptoRegisterScenario::UnarySourceIsZeroRegister => {
                IntegerUnaryBitManipRegisterScenario::SourceIsZeroRegister
            }
            _ => return Vec::new(),
        };
        return unary_bitmanip_register_pairs(unary, lhs, config)
            .into_iter()
            .map(|(xs1, xd)| (xs1, None, xd))
            .collect();
    }

    let binary = match relationship {
        IntegerCryptoRegisterScenario::BinaryAllDistinct => {
            IntegerBitManipRegisterScenario::AllDistinct
        }
        IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource1 => {
            IntegerBitManipRegisterScenario::DestinationAliasesSource1
        }
        IntegerCryptoRegisterScenario::BinaryDestinationAliasesSource2 => {
            IntegerBitManipRegisterScenario::DestinationAliasesSource2
        }
        IntegerCryptoRegisterScenario::BinarySourcesAliasDestinationDistinct => {
            IntegerBitManipRegisterScenario::SourcesAliasDestinationDistinct
        }
        IntegerCryptoRegisterScenario::BinaryAllAlias => IntegerBitManipRegisterScenario::AllAlias,
        IntegerCryptoRegisterScenario::BinarySource1IsZeroRegister => {
            IntegerBitManipRegisterScenario::Source1IsZeroRegister
        }
        IntegerCryptoRegisterScenario::BinarySource2IsZeroRegister => {
            IntegerBitManipRegisterScenario::Source2IsZeroRegister
        }
        _ => return Vec::new(),
    };
    bitmanip_register_triples(binary, lhs, rhs, config)
        .into_iter()
        .map(|(xs1, xs2, xd)| (xs1, Some(xs2), xd))
        .collect()
}

fn append_integer_crypto_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerCryptoOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let scenarios = &config.scalar_integer_execution_config.crypto_scenarios;
    let relationships = &config
        .scalar_integer_execution_config
        .crypto_register_scenarios;
    if scenarios.is_empty() && relationships.is_empty() {
        return Ok(());
    }
    if scenarios.is_empty() || relationships.is_empty() {
        return Err(RandomGenerationError::new(
            "integer crypto sequence",
            "crypto_scenarios and crypto_register_scenarios must both be nonempty for a directed target",
        ));
    }

    let immediate_values = crypto_immediate_values(operation, config)?;
    let mut feasible = Vec::new();
    for scenario in scenarios
        .iter()
        .copied()
        .filter(|scenario| crypto_scenario_is_compatible(*scenario, operation, config))
    {
        let (lhs, rhs) = crypto_scenario_operands(scenario, operation, config);
        for relationship in relationships.iter().copied() {
            let assignments =
                crypto_register_assignments(relationship, operation, lhs, rhs, config);
            for immediate in immediate_values.iter().copied() {
                if !assignments.is_empty() {
                    feasible.push((
                        scenario,
                        relationship,
                        lhs,
                        rhs,
                        immediate,
                        assignments.clone(),
                    ));
                }
            }
        }
    }
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "integer crypto sequence",
            format!(
                "{operation:?} cannot realize configured crypto scenarios {scenarios:?} and register relationships {relationships:?} inside integer register domain {:?}",
                segments.as_slice()
            ),
        ));
    }

    let scenario_candidates = ordered_unique(feasible.iter().map(|candidate| candidate.0));
    let selected_scenario = scenario_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        scenario_candidates.len(),
        "integer-crypto-scenario",
    )];
    let relationship_candidates = ordered_unique(
        feasible
            .iter()
            .filter(|candidate| candidate.0 == selected_scenario)
            .map(|candidate| candidate.1),
    );
    let selected_relationship = relationship_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        relationship_candidates.len(),
        "integer-crypto-register-relationship",
    )];
    let immediate_candidates = ordered_unique(
        feasible
            .iter()
            .filter(|candidate| {
                candidate.0 == selected_scenario && candidate.1 == selected_relationship
            })
            .map(|candidate| candidate.4),
    );
    let selected_immediate = immediate_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        immediate_candidates.len(),
        "integer-crypto-immediate",
    )];
    let matching = feasible
        .iter()
        .filter(|candidate| {
            candidate.0 == selected_scenario
                && candidate.1 == selected_relationship
                && candidate.4 == selected_immediate
        })
        .collect::<Vec<_>>();
    let (scenario, relationship, lhs, rhs, immediate, assignments) = matching
        [crate::choose_generation_candidate_index(
            rng,
            config,
            matching.len(),
            "integer-crypto-matching-case",
        )];
    let (xs1, xs2, xd) = assignments[crate::choose_generation_candidate_index(
        rng,
        config,
        assignments.len(),
        "integer-crypto-register-assignment",
    )];
    let mut registers = vec![("xs1", xs1), ("xd", xd)];
    if let Some(xs2) = xs2 {
        registers.push(("xs2", xs2));
    }
    for (operand_name, register_number) in registers {
        main_instruction
            .set_register_operand(
                operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: register_number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "integer crypto sequence",
                    format!(
                        "failed to assign {operand_name}=x{register_number} for {operation:?} {scenario:?} {relationship:?}: {error}"
                    ),
                )
            })?;
    }

    if let Some(immediate) = immediate {
        main_instruction
            .sequence_set_integer_crypto_immediate(*immediate)
            .map_err(|error| {
                RandomGenerationError::new(
                    "integer crypto sequence",
                    format!(
                        "failed to assign crypto immediate {immediate} for {operation:?} {scenario:?} {relationship:?}: {error}"
                    ),
                )
            })?;
        if main_instruction.sequence_integer_crypto_immediate() != Some(*immediate) {
            return Err(RandomGenerationError::new(
                "integer crypto sequence",
                format!(
                    "crypto immediate setter did not preserve requested value {immediate} for {operation:?}"
                ),
            ));
        }
    } else if operation.uses_byte_select() || operation.uses_aes_key_schedule_round() {
        return Err(RandomGenerationError::new(
            "integer crypto sequence",
            format!("{operation:?} requires a directed immediate value"),
        ));
    }

    let mut initialized = Vec::new();
    for (register_number, value) in [(xs1, *lhs), (xs2.unwrap_or(0), *rhs)] {
        if register_number == 0 || initialized.contains(&register_number) {
            continue;
        }
        initialized.push(register_number);
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: IntegerRegister::new(register_number).map_err(|error| {
                RandomGenerationError::new(
                    "integer crypto sequence",
                    format!("invalid source register x{register_number}: {error}"),
                )
            })?,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, value),
            purpose: LoadImmediatePurpose::Generic,
        }));
    }
    Ok(())
}

fn append_integer_division_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    operation: Option<IntegerDivisionOperation>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(operation) = operation else {
        return Ok(());
    };
    let configured = &config.scalar_integer_execution_config.division_scenarios;
    if configured.is_empty() {
        return Ok(());
    }
    let compatible = configured
        .iter()
        .copied()
        .filter(|scenario| division_scenario_is_compatible(*scenario, operation))
        .collect::<Vec<_>>();
    if compatible.is_empty() {
        return Err(RandomGenerationError::new(
            "integer division sequence",
            format!(
                "division_scenarios {configured:?} contains no scenario compatible with {operation:?}"
            ),
        ));
    }
    let scenario = compatible[crate::choose_generation_candidate_index(
        rng,
        config,
        compatible.len(),
        "integer-division-scenario",
    )];
    let (dividend, divisor, alias_sources) =
        division_scenario_operands(scenario, operation, config);

    append_directed_binary_integer_setup(
        "integer division sequence",
        pre_instructions,
        main_instruction,
        dividend,
        divisor,
        alias_sources,
        scenario,
        rng,
        config,
    )
}

fn lease_comparable_integer_registers(
    config: &RandomConfig,
    excluded: &std::collections::BTreeSet<u8>,
    required: usize,
    sequence_kind: &'static str,
    purpose: &str,
) -> Result<Vec<IntegerRegister>, RandomGenerationError> {
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let preferred = [28u8, 29, 30, 31];
    let all_numbers = segments
        .numbers()
        .filter(|number| *number <= 31)
        .collect::<Vec<_>>();
    let available = preferred
        .into_iter()
        .filter(|number| segments.contains(*number))
        .chain(
            all_numbers
                .iter()
                .rev()
                .copied()
                .filter(|number| !preferred.contains(number)),
        )
        .filter(|number| *number != 0)
        .filter(|number| config.integer_register_is_comparable(*number))
        .filter(|number| !excluded.contains(number))
        .take(required)
        .map(|number| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    sequence_kind,
                    format!("invalid leased helper register x{number}: {error}"),
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if available.len() != required {
        return Err(RandomGenerationError::new(
            sequence_kind,
            format!(
                "{purpose} requires {required} unused nonzero comparable integer registers from register_operand_config.integer_register_number_ranges after excluding the record-only segments and live operands, but only {} are available",
                available.len(),
            ),
        ));
    }
    Ok(available)
}

fn lease_comparable_integer_registers_for_instruction<T>(
    main_instruction: &T,
    config: &RandomConfig,
    required: usize,
    sequence_kind: &'static str,
    purpose: &str,
) -> Result<Vec<IntegerRegister>, RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    let used = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Integer)
        .map(|operand| operand.register.physical_number)
        .collect::<std::collections::BTreeSet<_>>();
    lease_comparable_integer_registers(config, &used, required, sequence_kind, purpose)
}

fn append_dynamic_floating_rounding_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    rng: &mut R,
    config: &RandomConfig,
    dynamic_modes: &[u8],
    sequence_kind: &'static str,
    contract_description: &str,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: AsmDecodeWithContext + InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    if !config.csr_execution_config.floating_state_enabled {
        return Err(RandomGenerationError::new(
            sequence_kind,
            format!(
                "{contract_description} requires csr_execution_config.floating_state_enabled=true so frm is accessible"
            ),
        ));
    }
    if dynamic_modes.is_empty() {
        return Err(RandomGenerationError::new(
            sequence_kind,
            format!(
                "{contract_description} requires a nonempty floating_point_execution_config.dynamic_rounding_modes contract"
            ),
        ));
    }

    let scratch_number = lease_record_only_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        sequence_kind,
        "floating-state capsule",
    )?[0]
        .physical_index();
    let selected_frm = dynamic_modes[crate::choose_generation_candidate_index(
        rng,
        config,
        dynamic_modes.len(),
        "floating-dynamic-rounding-mode",
    )];
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                sequence_kind,
                format!("failed to build dynamic rounding helper `{asm}`: {error}"),
            )
        })
    };
    pre_instructions.push(decode(&format!("csrrs x{scratch_number}, frm, x0"))?);
    pre_instructions.push(decode(&format!("csrrwi x0, frm, {selected_frm}"))?);
    Ok(vec![decode(&format!("csrrw x0, frm, x{scratch_number}"))?])
}

fn append_scalar_floating_rounding_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: AsmDecodeWithContext + InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(rounding_mode) = main_instruction.sequence_floating_rounding_mode() else {
        return Ok(Vec::new());
    };
    if rounding_mode != 7 {
        return Ok(Vec::new());
    }
    append_dynamic_floating_rounding_setup(
        pre_instructions,
        main_instruction,
        rng,
        config,
        &config
            .floating_point_execution_config
            .dynamic_rounding_modes,
        "scalar floating-point sequence",
        "rm=dyn",
    )
}

fn floating_instruction_uses_dynamic_frm<T>(main_instruction: &T) -> bool
where
    T: InstructionSequenceHints,
{
    main_instruction.sequence_floating_rounding_mode() == Some(7)
        || main_instruction
            .sequence_vector_instruction_name()
            .is_some_and(vector_instruction_is_float)
}

fn append_floating_fflags_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: AsmDecodeWithContext + InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    let vector_float = main_instruction
        .sequence_vector_instruction_name()
        .is_some_and(vector_instruction_is_float);
    if !main_instruction.sequence_touches_floating_point() && !vector_float {
        return Ok(Vec::new());
    }
    if !config.csr_execution_config.floating_state_enabled {
        return Err(RandomGenerationError::new(
            "floating-point fflags sequence",
            "floating-point execution requires csr_execution_config.floating_state_enabled=true so fflags is accessible",
        ));
    }
    let initial_values = &config.floating_point_execution_config.fflags_initial_values;
    if initial_values.is_empty() {
        return Err(RandomGenerationError::new(
            "floating-point fflags sequence",
            "floating-point execution requires a nonempty floating_point_execution_config.fflags_initial_values contract",
        ));
    }

    let frm_scratch_count = usize::from(floating_instruction_uses_dynamic_frm(main_instruction));
    // A dynamic-frm capsule already owns the first record-only slot until its
    // post-target restore. Reserve that slot here before saving the ambient
    // fflags value so the two saved CSR values cannot overwrite each other.
    let saved_scratch = lease_record_only_integer_registers_for_instruction(
        main_instruction,
        config,
        frm_scratch_count + 1,
        "floating-point fflags sequence",
        "fflags ambient-state save capsule",
    )?;
    let captured_register = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        "floating-point fflags sequence",
        "fflags semantic readback capsule",
    )?[0]
        .physical_index();
    let saved_register = saved_scratch[frm_scratch_count].physical_index();
    let initial_fflags = initial_values[crate::choose_generation_candidate_index(
        rng,
        config,
        initial_values.len(),
        "floating-initial-fflags",
    )];
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "floating-point fflags sequence",
                format!("failed to build fflags helper `{asm}`: {error}"),
            )
        })
    };
    pre_instructions.push(decode(&format!("csrrs x{saved_register}, fflags, x0"))?);
    pre_instructions.push(decode(&format!("csrrwi x0, fflags, {initial_fflags}"))?);
    Ok(vec![decode(&format!(
        "csrrw x{captured_register}, fflags, x{saved_register}"
    ))?])
}

fn scalar_floating_format_for_vector_sew(
    sew: u16,
) -> Result<ScalarFloatingPointFormat, RandomGenerationError> {
    match sew {
        16 => Ok(ScalarFloatingPointFormat::Binary16),
        32 => Ok(ScalarFloatingPointFormat::Binary32),
        64 => Ok(ScalarFloatingPointFormat::Binary64),
        _ => Err(RandomGenerationError::new(
            "vector floating source sequence",
            format!(
                "active vector SEW={sew} has no scalar floating-point register format; expected 16, 32, or 64"
            ),
        )),
    }
}

fn collect_scalar_floating_sources<T>(
    main_instruction: &T,
    active_vector_sew: Option<u16>,
    sequence_kind: &'static str,
) -> Result<std::collections::BTreeMap<u8, ScalarFloatingPointFormat>, RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let formats = main_instruction
        .sequence_floating_point_operand_formats()
        .iter()
        .map(|hint| (hint.operand_name, hint.format))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut sources = std::collections::BTreeMap::<u8, ScalarFloatingPointFormat>::new();
    for operand in main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| {
            operand.register.bank == RegisterBank::FloatingPoint
                && operand.usage == RuntimeOperandUsage::Source
        })
    {
        let hinted_format = formats.get(operand.name).ok_or_else(|| {
            RandomGenerationError::new(
                sequence_kind,
                format!(
                    "floating-point source operand `{}` has no catalog format metadata",
                    operand.name
                ),
            )
        })?;
        let format = match hinted_format {
            FloatingPointOperandFormat::Fixed(format) => {
                if active_vector_sew.is_some()
                    && *format == ScalarFloatingPointFormat::BFloat16
                    && active_vector_sew != Some(16)
                {
                    return Err(RandomGenerationError::new(
                        sequence_kind,
                        format!(
                            "vector BFloat16 source operand `{}` requires active SEW=16, got {:?}",
                            operand.name, active_vector_sew
                        ),
                    ));
                }
                *format
            }
            FloatingPointOperandFormat::VectorSew => {
                let sew = active_vector_sew.ok_or_else(|| {
                    RandomGenerationError::new(
                        sequence_kind,
                        format!(
                            "floating-point source operand `{}` uses VectorSew outside a selected vector context",
                            operand.name
                        ),
                    )
                })?;
                scalar_floating_format_for_vector_sew(sew)?
            }
        };
        if let Some(previous) = sources.insert(operand.register.physical_number, format)
            && previous != format
        {
            return Err(RandomGenerationError::new(
                sequence_kind,
                format!(
                    "physical f{} is shared by incompatible source formats {previous:?} and {format:?}",
                    operand.register.physical_number
                ),
            ));
        }
    }
    Ok(sources)
}

const fn scalar_floating_format_width_bits(format: ScalarFloatingPointFormat) -> u32 {
    match format {
        ScalarFloatingPointFormat::Binary16 | ScalarFloatingPointFormat::BFloat16 => 16,
        ScalarFloatingPointFormat::Binary32 => 32,
        ScalarFloatingPointFormat::Binary64 => 64,
        ScalarFloatingPointFormat::Binary128 => 128,
    }
}

const fn scalar_floating_valid_transfer(
    xlen: XLen,
    format: ScalarFloatingPointFormat,
) -> (u32, &'static str, u32, &'static str) {
    match (xlen, format) {
        (_, ScalarFloatingPointFormat::Binary16) => (16, "sh", 1, "flh"),
        (_, ScalarFloatingPointFormat::BFloat16 | ScalarFloatingPointFormat::Binary32) => {
            (32, "sw", 1, "flw")
        }
        (XLen::X32, ScalarFloatingPointFormat::Binary64) => (32, "sw", 2, "fld"),
        (XLen::X64, ScalarFloatingPointFormat::Binary64) => (64, "sd", 1, "fld"),
        (XLen::X32, ScalarFloatingPointFormat::Binary128) => (32, "sw", 4, "flq"),
        (XLen::X64, ScalarFloatingPointFormat::Binary128) => (64, "sd", 2, "flq"),
    }
}

const fn scalar_floating_full_flen_transfer(
    xlen: XLen,
    flen: FLen,
) -> (u32, &'static str, u32, &'static str) {
    match (xlen, flen) {
        (_, FLen::F32) => (32, "sw", 1, "flw"),
        (XLen::X32, FLen::F64) => (32, "sw", 2, "fld"),
        (XLen::X64, FLen::F64) => (64, "sd", 1, "fld"),
        (XLen::X32, FLen::F128) => (32, "sw", 4, "flq"),
        (XLen::X64, FLen::F128) => (64, "sd", 2, "flq"),
    }
}

fn scalar_floating_invalid_box_storage_bits<R: rand::Rng>(
    rng: &mut R,
    raw_bits: u128,
    format_width: u32,
    flen_width: u32,
    pattern: ScalarFloatingPointBoxingPattern,
) -> u128 {
    debug_assert!(format_width < flen_width);
    debug_assert!(pattern != ScalarFloatingPointBoxingPattern::Valid);
    let full_mask = if flen_width == 128 {
        u128::MAX
    } else {
        (1u128 << flen_width) - 1
    };
    let upper_mask = full_mask >> format_width;
    let upper_bits = match pattern {
        ScalarFloatingPointBoxingPattern::Valid => unreachable!("invalid boxing helper"),
        ScalarFloatingPointBoxingPattern::InvalidUpperZero => 0,
        ScalarFloatingPointBoxingPattern::InvalidUpperAlternating => {
            0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaau128 & upper_mask
        }
        ScalarFloatingPointBoxingPattern::InvalidUpperRandom => {
            let mut sampled = rng.random::<u128>() & upper_mask;
            if sampled == upper_mask {
                sampled &= !1;
            }
            sampled
        }
    };
    debug_assert_ne!(upper_bits, upper_mask);
    (raw_bits | (upper_bits << format_width)) & full_mask
}

fn append_scalar_floating_source_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    sources: std::collections::BTreeMap<u8, ScalarFloatingPointFormat>,
    rng: &mut R,
    config: &RandomConfig,
    sequence_kind: &'static str,
) -> Result<(), RandomGenerationError>
where
    T: AsmDecodeWithContext
        + From<PseudoInstruction>
        + InstructionSequenceHints
        + RuntimeOperandAccess,
    R: rand::Rng,
{
    if sources.is_empty() {
        return Ok(());
    }
    if !config.csr_execution_config.floating_state_enabled {
        return Err(RandomGenerationError::new(
            sequence_kind,
            "floating-point sources require csr_execution_config.floating_state_enabled=true",
        ));
    }

    let floating = &config.floating_point_execution_config;
    if floating.source_value_patterns.is_empty() {
        return Err(RandomGenerationError::new(
            sequence_kind,
            "floating-point sources require a nonempty floating_point_execution_config.source_value_patterns contract",
        ));
    }
    let (scratch_address, _) = floating
        .source_scratch_memory_address_range
        .ok_or_else(|| {
            RandomGenerationError::new(
                sequence_kind,
                "floating-point sources require floating_point_execution_config.source_scratch_memory_address_range",
            )
        })?;

    // The source buffer is mapped independently by each execution provider.
    // Its absolute address is therefore diagnostic-only and must not occupy a
    // comparable GPR. The data chunk itself stays in an ordinary scratch GPR:
    // it is generated identically and only feeds the private setup stores.
    let base_register = lease_record_only_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        sequence_kind,
        "floating-point source address",
    )?[0]
        .physical_index();
    let value_register = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        sequence_kind,
        "floating-point source initialization value",
    )?[0]
        .physical_index();
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                sequence_kind,
                format!("failed to build source helper `{asm}`: {error}"),
            )
        })
    };
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: IntegerRegister::new(base_register).expect("validated nonzero scratch register"),
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, scratch_address),
        purpose: LoadImmediatePurpose::FloatingPointSourceAddress,
    }));

    for (floating_register, format) in sources {
        let required_flen = match format {
            ScalarFloatingPointFormat::Binary16
            | ScalarFloatingPointFormat::BFloat16
            | ScalarFloatingPointFormat::Binary32 => FLen::F32,
            ScalarFloatingPointFormat::Binary64 => FLen::F64,
            ScalarFloatingPointFormat::Binary128 => FLen::F128,
        };
        if !config.isa_profile.supports_flen(required_flen) {
            return Err(RandomGenerationError::new(
                sequence_kind,
                format!(
                    "source format {format:?} requires FLEN >= {}, but isa_profile is {:?}",
                    required_flen.bits(),
                    config.isa_profile
                ),
            ));
        }
        let flen = config
            .isa_profile
            .flen
            .expect("source format support requires an active FLEN");
        let format_width = scalar_floating_format_width_bits(format);
        let compatible_boxing_patterns = floating
            .source_boxing_patterns
            .iter()
            .copied()
            .filter(|pattern| {
                *pattern == ScalarFloatingPointBoxingPattern::Valid
                    || format_width < u32::from(flen.bits())
            })
            .collect::<Vec<_>>();
        if compatible_boxing_patterns.is_empty() {
            return Err(RandomGenerationError::new(
                sequence_kind,
                format!(
                    "source format {format:?} has width {format_width}=FLEN {}, so none of configured source_boxing_patterns={:?} can create an invalid NaN-box; include Valid or select a narrower source format",
                    flen.bits(),
                    floating.source_boxing_patterns
                ),
            ));
        }
        let pattern: ScalarFloatingPointValuePattern = floating.source_value_patterns
            [crate::choose_generation_candidate_index(
                rng,
                config,
                floating.source_value_patterns.len(),
                "floating-source-value-pattern",
            )];
        let raw_bits = if pattern.is_nan() {
            if floating.source_nan_payload_patterns.is_empty() {
                return Err(RandomGenerationError::new(
                    sequence_kind,
                    "directed NaN source selected but floating_point_execution_config.source_nan_payload_patterns is empty",
                ));
            }
            if floating.source_nan_signs.is_empty() {
                return Err(RandomGenerationError::new(
                    sequence_kind,
                    "directed NaN source selected but floating_point_execution_config.source_nan_signs is empty",
                ));
            }
            let payload_pattern = floating.source_nan_payload_patterns
                [crate::choose_generation_candidate_index(
                    rng,
                    config,
                    floating.source_nan_payload_patterns.len(),
                    "floating-nan-payload-pattern",
                )];
            let nan_sign = floating.source_nan_signs[crate::choose_generation_candidate_index(
                rng,
                config,
                floating.source_nan_signs.len(),
                "floating-nan-sign",
            )];
            sample_scalar_floating_point_bits_with_nan_strategy(
                rng,
                format,
                pattern,
                payload_pattern,
                nan_sign,
            )
        } else {
            sample_scalar_floating_point_bits(rng, format, pattern)
        };
        let boxing_pattern = compatible_boxing_patterns[crate::choose_generation_candidate_index(
            rng,
            config,
            compatible_boxing_patterns.len(),
            "floating-boxing-pattern",
        )];
        let (storage_bits, (chunk_bits, store, chunk_count, load)) =
            if boxing_pattern == ScalarFloatingPointBoxingPattern::Valid {
                // Zfbfmin depends on F, not Zfhmin. Construct a BF16 NaN-box with SW/FLW so a
                // caller that selected only the formal dependency closure never needs FLH.
                let storage_bits = if format == ScalarFloatingPointFormat::BFloat16 {
                    raw_bits | (u128::from(u16::MAX) << 16)
                } else {
                    raw_bits
                };
                (
                    storage_bits,
                    scalar_floating_valid_transfer(config.isa_profile.xlen, format),
                )
            } else {
                (
                    scalar_floating_invalid_box_storage_bits(
                        rng,
                        raw_bits,
                        format_width,
                        u32::from(flen.bits()),
                        boxing_pattern,
                    ),
                    scalar_floating_full_flen_transfer(config.isa_profile.xlen, flen),
                )
            };
        let chunk_mask = if chunk_bits == 64 {
            u128::from(u64::MAX)
        } else {
            (1u128 << chunk_bits) - 1
        };
        for chunk_index in 0..chunk_count {
            let chunk = ((storage_bits >> (chunk_index * chunk_bits)) & chunk_mask) as u64;
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: IntegerRegister::new(value_register)
                    .expect("validated nonzero scratch register"),
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, chunk),
                purpose: LoadImmediatePurpose::Generic,
            }));
            let byte_offset = chunk_index * (chunk_bits / 8);
            pre_instructions.push(decode(&format!(
                "{store} x{value_register}, {byte_offset}(x{base_register})"
            ))?);
        }
        pre_instructions.push(decode(&format!(
            "{load} f{floating_register}, 0(x{base_register})"
        ))?);
    }
    Ok(())
}

fn append_fixed_scalar_floating_source_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: AsmDecodeWithContext
        + From<PseudoInstruction>
        + InstructionSequenceHints
        + RuntimeOperandAccess,
    R: rand::Rng,
{
    if main_instruction
        .sequence_vector_instruction_name()
        .is_some()
    {
        return Ok(());
    }
    let sources = collect_scalar_floating_sources(
        main_instruction,
        None,
        "scalar floating-point source sequence",
    )?;
    append_scalar_floating_source_setup(
        pre_instructions,
        main_instruction,
        sources,
        rng,
        config,
        "scalar floating-point source sequence",
    )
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
    config.validate()?;
    let mut pre_instructions = Vec::new();

    route_record_only_instruction_result_with_valid_config(&mut main_instruction, rng, config)?;

    let integer_add_sub_operation = main_instruction.sequence_integer_add_sub_operation();
    append_integer_add_sub_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_add_sub_operation,
        rng,
        config,
    )?;

    let integer_comparison_operation = main_instruction.sequence_integer_comparison_operation();
    append_integer_comparison_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_comparison_operation,
        rng,
        config,
    )?;

    let integer_multiply_operation = main_instruction.sequence_integer_multiply_operation();
    append_integer_multiply_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_multiply_operation,
        rng,
        config,
    )?;

    let integer_shift_operation = main_instruction.sequence_integer_shift_operation();
    append_integer_shift_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_shift_operation,
        rng,
        config,
    )?;

    let integer_shamt_setup = main_instruction.sequence_integer_shamt_setup();
    append_integer_shamt_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_shamt_setup,
        rng,
        config,
    )?;

    let integer_bitmanip_operation = main_instruction.sequence_integer_bitmanip_operation();
    append_integer_bitmanip_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_bitmanip_operation,
        rng,
        config,
    )?;

    let integer_unary_bitmanip_operation =
        main_instruction.sequence_integer_unary_bitmanip_operation();
    append_integer_unary_bitmanip_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_unary_bitmanip_operation,
        rng,
        config,
    )?;

    let integer_crypto_operation = main_instruction.sequence_integer_crypto_operation();
    append_integer_crypto_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_crypto_operation,
        rng,
        config,
    )?;

    let integer_division_operation = main_instruction.sequence_integer_division_operation();
    append_integer_division_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        integer_division_operation,
        rng,
        config,
    )?;

    append_fixed_scalar_floating_source_setup(
        &mut pre_instructions,
        &main_instruction,
        rng,
        config,
    )?;

    let mut floating_rounding_post = append_scalar_floating_rounding_setup(
        &mut pre_instructions,
        &main_instruction,
        rng,
        config,
    )?;

    append_scalar_memory_sequence_setup(&mut pre_instructions, &mut main_instruction, rng, config)?;

    // Scalar memory setup must first choose the concrete safe base used by the LR/SC helpers.
    // The returned retry/cleanup instruction is placed first after the target below.
    let mut lr_sc_post =
        append_lr_sc_sequence_setup(&mut pre_instructions, &mut main_instruction, rng, config)?;

    // Vector memory needs the complete active footprint, not merely one legal
    // scalar address, so its dedicated setup owns the base initialization.
    let mut vector_post =
        append_vector_sequence_setup(&mut pre_instructions, &mut main_instruction, rng, config)?;

    let mut csr_write_setup = main_instruction.sequence_csr_write_setup();
    // A CSR instruction always returns the old CSR value in its `rd`.  Keep
    // implementation/platform-dynamic values in a private record-only
    // register range, including write forms, so a normal differential result
    // chain can never consume an equality that the ISA does not promise.
    let mut csr_pure_read_seed = None;
    if let Some(initial_setup) = csr_write_setup {
        initial_setup.csr.validate_read_execution(config)?;
        // Dynamic Unified DB catalog operands deliberately have no writable
        // view even when their architectural CSR is writable. Unknown CSR
        // write semantics are never inferred from an address-level catalog;
        // only typed WritableCsr operands may enter the save/readback/restore
        // capsule.
        let writable_csr = initial_setup.csr.writable();
        let immediate_form = initial_setup.rs1.is_none();
        // A set/clear immediate can only affect CSR bits 4:0. Some writable
        // CSRs, such as the RV32 Smcntrpmf high-half aliases, expose writable
        // fields only above that window. Treat WRITE as infeasible for that
        // exact opcode/CSR/pattern combination instead of selecting it and
        // failing after the scenario choice. PURE_READ remains an explicit
        // legal scenario when configured; a WRITE-only request still returns
        // a structured error below.
        let write_candidates = writable_csr
            .map(|writable_csr| {
                config
                    .csr_execution_config
                    .write_value_patterns
                    .iter()
                    .copied()
                    .filter_map(|pattern| {
                        let full_value = writable_csr.value_for_pattern(pattern, rng, config);
                        let source_value = if immediate_form {
                            full_value & 0x1f
                        } else {
                            full_value
                        };
                        (initial_setup.access_kind.always_writes() || source_value != 0)
                            .then_some((pattern, source_value))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let write_eligible = writable_csr.is_some() && !write_candidates.is_empty();
        // Register-form CSRRS/CSRRC encode a pure read with architectural x0.
        // x0 is a fixed constant source rather than a value-carrying ordinary
        // register, so this does not require x0 inside the configurable
        // ordinary integer range.
        let pure_read_encodable = true;
        let compatible_scenarios = config
            .csr_execution_config
            .access_scenarios
            .iter()
            .copied()
            .filter(|scenario| match scenario {
                CsrAccessScenario::PureRead => {
                    !initial_setup.access_kind.always_writes() && pure_read_encodable
                }
                CsrAccessScenario::Write => write_eligible,
            })
            .collect::<Vec<_>>();
        if compatible_scenarios.is_empty() {
            let detail = if writable_csr.is_none()
                && !config
                    .csr_execution_config
                    .access_scenarios
                    .contains(&CsrAccessScenario::PureRead)
            {
                "the selected CSR operand is read-only or a catalog probe and requires PURE_READ in csr_execution_config.access_scenarios"
            } else if writable_csr.is_some() && write_candidates.is_empty() {
                "the selected CSR opcode has no effective nonzero source compatible with csr_execution_config.write_value_patterns; configure PURE_READ or a legal write-capable opcode/pattern"
            } else {
                "no configured CSR access scenario is compatible with the selected opcode and CSR address"
            };
            return Err(RandomGenerationError::new("CSR access scenario", detail));
        }
        let scenario = compatible_scenarios[crate::choose_generation_candidate_index(
            rng,
            config,
            compatible_scenarios.len(),
            "csr-access-scenario",
        )];

        match scenario {
            CsrAccessScenario::PureRead => {
                main_instruction
                    .sequence_set_csr_source_encoded_value(0)
                    .map_err(|error| {
                        RandomGenerationError::new(
                            "CSR read sequence",
                            format!("failed to select the architectural zero source: {error}"),
                        )
                    })?;
            }
            CsrAccessScenario::Write => {
                initial_setup.csr.writable().ok_or_else(|| {
                    RandomGenerationError::new(
                        "CSR write sequence",
                        "a WRITE scenario cannot target an architecturally read-only CSR",
                    )
                })?;
                let (pattern, source_value) = write_candidates
                    [crate::choose_generation_candidate_index(
                        rng,
                        config,
                        write_candidates.len(),
                        "csr-write-value-pattern",
                    )];
                if immediate_form {
                    main_instruction
                        .sequence_set_csr_source_encoded_value(source_value as u8)
                        .map_err(|error| {
                            RandomGenerationError::new(
                                "CSR write sequence",
                                format!("failed to set immediate CSR source: {error}"),
                            )
                        })?;
                    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                        rd: IntegerRegister::new(0)
                            .expect("x0 is an architectural integer register"),
                        immediate: XLenImmediate::from_unsigned_bits_for(
                            config.isa_profile,
                            source_value,
                        ),
                        purpose: LoadImmediatePurpose::CsrOperandValue { pattern },
                    }));
                } else {
                    if initial_setup
                        .rs1
                        .is_some_and(|rs1| ValidatedValue::get(&rs1) == 0)
                    {
                        let rs1 = random_nonzero_integer_register(rng, config)?;
                        main_instruction
                            .sequence_set_csr_source_encoded_value(ValidatedValue::get(&rs1))
                            .map_err(|error| {
                                RandomGenerationError::new(
                                    "CSR write sequence",
                                    format!(
                                        "failed to select a nonzero CSR source register: {error}"
                                    ),
                                )
                            })?;
                    }
                    let selected_setup = main_instruction
                        .sequence_csr_write_setup()
                        .expect("rewriting a CSR source must preserve its typed setup");
                    let rs1 = selected_setup.rs1.expect("register form must retain rs1");
                    let immediate =
                        XLenImmediate::from_unsigned_bits_for(config.isa_profile, source_value);
                    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                        rd: rs1,
                        immediate,
                        purpose: LoadImmediatePurpose::CsrOperandValue { pattern },
                    }));
                }
            }
        }
        csr_write_setup = main_instruction.sequence_csr_write_setup();
        if !csr_write_setup.is_some_and(|setup| match scenario {
            CsrAccessScenario::PureRead => setup.write_source_is_zero,
            CsrAccessScenario::Write => {
                setup.access_kind.always_writes() || !setup.write_source_is_zero
            }
        }) {
            return Err(RandomGenerationError::new(
                "CSR access scenario",
                "typed CSR source rewrite did not preserve the requested read/write semantics",
            ));
        }
        let setup = csr_write_setup.expect("typed CSR setup must survive source rewriting");
        if scenario == CsrAccessScenario::PureRead
            && config.csr_execution_config.seed_comparable_pure_reads
            && let Some(writable_csr) = setup.csr.pure_read_seedable(config)
        {
            let patterns = config
                .csr_execution_config
                .write_value_patterns
                .iter()
                .copied()
                .filter(|pattern| *pattern != crate::CsrValuePattern::WarlCoercionProbe)
                .collect::<Vec<_>>();
            let pattern = if patterns.is_empty() {
                crate::CsrValuePattern::SeededLegal
            } else {
                patterns[crate::choose_generation_candidate_index(
                    rng,
                    config,
                    patterns.len(),
                    "csr-pure-read-seed-pattern",
                )]
            };
            csr_pure_read_seed = Some((
                writable_csr,
                pattern,
                writable_csr.value_for_pattern(pattern, rng, config),
            ));
        }
        // Every effective CSR write returns the incoming ambient CSR value,
        // which is never a portable equality input. A pure read is comparable
        // only when this sequence actually installed a common exact seed.
        let result_is_record_only = setup.csr.access_result_portability(
            scenario == CsrAccessScenario::Write,
            csr_pure_read_seed.is_some(),
        ) == CsrReadResultPortability::RecordOnly;
        if result_is_record_only {
            assign_record_only_integer_result_destination(
                &mut main_instruction,
                None,
                rng,
                config,
                "CSR record-only result",
                "csr-record-only-result-register",
            )?;
        }
    }

    let mut csr_write_post = append_csr_write_sequence_setup(
        &mut pre_instructions,
        &main_instruction,
        csr_write_setup,
        config,
    )?;
    if let Some((writable_csr, pattern, value)) = csr_pure_read_seed {
        let mut restore = append_csr_pure_read_seed_setup(
            &mut pre_instructions,
            &main_instruction,
            writable_csr,
            pattern,
            value,
            config,
        )?;
        // The CSR restore must execute immediately after the pure-read target,
        // before unrelated post-target helpers can observe the temporary seed.
        restore.append(&mut csr_write_post);
        csr_write_post = restore;
    }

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
    let direct_control_flow_setup = main_instruction.sequence_direct_control_flow_setup();
    let mut direct_control_flow_post = append_direct_control_flow_sequence_setup(
        &mut pre_instructions,
        &mut main_instruction,
        direct_control_flow_setup,
        rng,
        config,
    )?;
    if !direct_control_flow_post.is_empty() && (pc_label.is_some() || used_privileged_wait) {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            "one instruction cannot use both a direct redirection capsule and another continuation capsule",
        ));
    }

    let indirect_control_flow_setup = main_instruction.sequence_indirect_control_flow_setup();
    let (indirect_control_flow_label, mut indirect_control_flow_post) =
        append_indirect_control_flow_sequence_setup(
            &mut pre_instructions,
            &mut main_instruction,
            indirect_control_flow_setup,
            rng,
            config,
        )?;
    if let Some(label) = indirect_control_flow_label {
        if pc_label.is_some() || used_privileged_wait || !direct_control_flow_post.is_empty() {
            return Err(RandomGenerationError::new(
                "indirect control-flow sequence",
                "one instruction cannot use both an indirect redirection capsule and another continuation capsule",
            ));
        }
        pc_label = Some(label);
    }
    if !indirect_control_flow_post.is_empty()
        && (pc_label.is_some() || used_privileged_wait || !direct_control_flow_post.is_empty())
    {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            "one instruction cannot use both an indirect fault-resume capsule and another continuation capsule",
        ));
    }

    if indirect_control_flow_setup.is_none()
        && stack_frame_setup
            .is_none_or(|setup| setup.operation != StackFrameSequenceOperation::PopReturn)
        && main_instruction.sequence_pc_relative_register().is_some()
    {
        let operand_name = main_instruction
            .sequence_pc_relative_register_operand_name()
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "indirect control-flow target",
                    "fixed target register cannot carry a record-only continuation address",
                )
            })?;
        let target_reg =
            select_record_only_integer_register(rng, config, "pc-relative-target-register")?;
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
                    format!(
                        "failed to assign record-only continuation target `{operand_name}`: {error}"
                    ),
                )
            })?;

        let label = format!(".Lriscv_jalr_{:016x}", rng.random::<u64>());
        pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
            rd: target_reg,
            label: label.clone(),
        }));
        pc_label = Some(label);
    }

    // Install the selected sticky-flag baseline after every other helper, so only the generated
    // target can change it. The returned atomic CSRRW must be the first post instruction: it
    // captures the target result and restores the ambient flags in one architectural operation.
    let mut floating_fflags_post =
        append_floating_fflags_setup(&mut pre_instructions, &main_instruction, rng, config)?;

    let mut post_instructions = Vec::new();

    // A constrained success retry branch must immediately follow its generated SC. Likewise,
    // the cleanup SC for an LR should run before unrelated helpers can establish new state.
    post_instructions.append(&mut lr_sc_post);

    post_instructions.append(&mut floating_fflags_post);

    // A CSR restoration must be the first instruction after the generated CSR
    // operation. In particular, no unrelated helper may observe a temporary
    // mstatus/mie/PMP/translation configuration.
    post_instructions.append(&mut csr_write_post);

    // Restore dynamic frm after the atomic fflags capture/restore. Accessing fflags does not alter
    // frm, and no unrelated instruction can observe the temporary concrete rounding mode.
    post_instructions.append(&mut floating_rounding_post);

    // Vector saturation readback must immediately observe the generated
    // instruction before any later helper can change vector CSR state.
    post_instructions.append(&mut vector_post);

    post_instructions.append(&mut direct_control_flow_post);
    post_instructions.append(&mut indirect_control_flow_post);

    if let Some(label) = pc_label {
        // Every indirect/return/table continuation skips a real fallthrough
        // instruction. This exercises an actual PC redirect while both the
        // correct target and an erroneous fallthrough still converge on the
        // following logical sequence.
        post_instructions.push(T::from(PseudoInstruction::Nop));
        post_instructions.push(T::from(PseudoInstruction::Label { name: label }));
    }
    post_instructions.append(&mut privileged_return_post);
    post_instructions.append(&mut table_jump_post);
    post_instructions.append(&mut privileged_wait_post);

    let sequence = InstructionSequence {
        pre_instructions,
        instruction: main_instruction,
        post_instructions,
    };
    sequence.validate_for_profile(config.isa_profile)?;
    Ok(sequence)
}

#[derive(Debug, Clone, Copy)]
struct VectorSequenceContext {
    vtype: VectorTypeImmediate,
    vl: u32,
}

fn vector_probability<R: rand::Rng>(rng: &mut R, value: f64) -> bool {
    if value <= 0.0 {
        false
    } else if value >= 1.0 {
        true
    } else {
        rng.random_range(0.0..1.0) < value
    }
}

fn vector_mask_initialization<R: rand::Rng>(
    name: &str,
    context: VectorSequenceContext,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<String>, RandomGenerationError> {
    let patterns = &config.vector_execution_config.mask_patterns;
    if patterns.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} reads v0 but vector_execution_config.mask_patterns is empty; provide at least one explicit mask initialization strategy"
            ),
        ));
    }

    let index = crate::choose_generation_candidate_index(
        rng,
        config,
        patterns.len(),
        "vector-mask-pattern",
    );

    // A mask occupies one bit per active element, independent of SEW and
    // LMUL. Initialize the corresponding bytes under an e8,m1 VTYPE so the
    // helper writes only physical v0. Running `vmv.v.i v0, ...` under the
    // target's VTYPE is unsafe when LMUL > 1 because it treats v0 as a data
    // register group and can overwrite v1 (which is a legal indexed-memory
    // offset register).
    let mask_byte_count = context.vl.div_ceil(8);
    if !(1..=31).contains(&mask_byte_count) {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires {mask_byte_count} mask bytes for VL={}, which cannot be encoded by the vsetivli mask initialization helper",
                context.vl
            ),
        ));
    }
    let mask_vtype = VectorTypeImmediate::from_fields(8, VectorLmul::M1, false, false)
        .map_err(|error| RandomGenerationError::new("vector instruction sequence", error))?;

    Ok(vec![
        format!(
            "vsetivli x0, {mask_byte_count}, {}",
            mask_vtype.encode_asm()
        ),
        format!("vmv.v.i v0, {}", patterns[index].vmv_immediate()),
        format!(
            "vsetivli x0, {}, {}",
            context.vl,
            context.vtype.encode_asm()
        ),
    ])
}

fn vector_instruction_is_float(name: &str) -> bool {
    (name.starts_with("vf") && name != "vfirst.m") || name.starts_with("vmf")
}

fn vector_instruction_is_crypto(name: &str) -> bool {
    ["vaes", "vclmul", "vghsh", "vgmul", "vsha2", "vsm3", "vsm4"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn vector_instruction_is_bfloat(name: &str) -> bool {
    name.contains("bf16")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VectorMemoryStrategy {
    None,
    Index(crate::VectorIndexPattern),
    Stride(crate::VectorStridePattern),
}

fn select_vector_memory_strategy<R: rand::Rng>(
    name: &str,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<VectorMemoryStrategy, RandomGenerationError> {
    if vector_memory_is_indexed(name) {
        let patterns = &config.vector_execution_config.index_patterns;
        if patterns.is_empty() {
            return Err(RandomGenerationError::new(
                "vector memory sequence",
                format!(
                    "{name} requires vector_execution_config.index_patterns to explicitly describe indexed offsets"
                ),
            ));
        }
        return Ok(VectorMemoryStrategy::Index(
            patterns[choose_vector_state_index(patterns.len(), rng, config)],
        ));
    }
    if vector_memory_is_strided(name) {
        let patterns = &config.vector_execution_config.stride_patterns;
        if patterns.is_empty() {
            return Err(RandomGenerationError::new(
                "vector memory sequence",
                format!(
                    "{name} requires vector_execution_config.stride_patterns to explicitly describe byte strides"
                ),
            ));
        }
        return Ok(VectorMemoryStrategy::Stride(
            patterns[choose_vector_state_index(patterns.len(), rng, config)],
        ));
    }
    Ok(VectorMemoryStrategy::None)
}

fn vector_fixed_vl(name: &str, memory_strategy: VectorMemoryStrategy) -> Option<u32> {
    if name.starts_with("vsm3") {
        Some(8)
    } else if vector_instruction_is_crypto(name) && !name.starts_with("vclmul") {
        Some(4)
    } else if matches!(
        memory_strategy,
        VectorMemoryStrategy::Index(crate::VectorIndexPattern::SingleElementZero)
            | VectorMemoryStrategy::Stride(crate::VectorStridePattern::SingleElementZero)
    ) {
        Some(1)
    } else {
        None
    }
}

fn vector_memory_maximum_vl(name: &str, sew: u16, memory_strategy: VectorMemoryStrategy) -> u64 {
    if !matches!(
        memory_strategy,
        VectorMemoryStrategy::Index(
            crate::VectorIndexPattern::ElementStride
                | crate::VectorIndexPattern::ReverseElementStride
        )
    ) {
        return u64::MAX;
    }

    let Some(index_eew) = vector_index_element_bits(name) else {
        return 0;
    };
    let index_maximum = if index_eew == 64 {
        u64::MAX
    } else {
        (1u64 << index_eew) - 1
    };
    let element_bytes = u64::from(sew.div_ceil(8)).max(1);
    let fields = u64::from(vector_segment_field_count(name).unwrap_or(1));
    let element_span = fields.saturating_mul(element_bytes);
    (index_maximum / element_span.max(1)).saturating_add(1)
}

fn vector_candidate_sews<'a>(
    name: &str,
    config: &'a RandomConfig,
) -> Result<&'a [u16], RandomGenerationError> {
    let vector = &config.vector_execution_config;
    if vector_instruction_is_bfloat(name) {
        if vector.sew_bits.contains(&16) {
            return Ok(std::slice::from_ref(
                vector
                    .sew_bits
                    .iter()
                    .find(|&&sew| sew == 16)
                    .expect("SEW=16 was checked"),
            ));
        }
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires SEW=16, absent from vector_execution_config.sew_bits={:?}",
                vector.sew_bits
            ),
        ));
    }
    if vector_instruction_is_crypto(name) {
        let required = if name.starts_with("vclmul") { 64 } else { 32 };
        if let Some(sew) = vector.sew_bits.iter().find(|&&sew| sew == required) {
            return Ok(std::slice::from_ref(sew));
        }
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires SEW={required}, absent from vector_execution_config.sew_bits={:?}",
                vector.sew_bits
            ),
        ));
    }
    if vector_instruction_is_float(name) {
        if vector.floating_sew_bits.is_empty() {
            return Err(RandomGenerationError::new(
                "vector instruction sequence",
                format!(
                    "{name} requires vector_execution_config.floating_sew_bits to explicitly describe supported vector floating widths"
                ),
            ));
        }
        return Ok(&vector.floating_sew_bits);
    }
    Ok(&vector.sew_bits)
}

fn vector_context_for_instruction<R: rand::Rng>(
    name: &str,
    vector_operand_names: &[&'static str],
    memory_strategy: VectorMemoryStrategy,
    uses_source_mask: bool,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<VectorSequenceContext, RandomGenerationError> {
    // Reuse VectorTypeImmediate's strict execution-contract validation, then
    // select only contexts that satisfy this instruction's EEW/EMUL and
    // register-group contract.
    let _ = VectorTypeImmediate::random_with_rng(rng, config)?;
    let vector = &config.vector_execution_config;
    let is_float = vector_instruction_is_float(name);
    if !vector_operand_names.is_empty() && vector.register_group_relationships.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires a nonempty vector_execution_config.register_group_relationships domain"
            ),
        ));
    }

    if vector_memory_fixed_element_bits(name).is_some_and(|eew| eew > vector.elen_bits)
        || vector_whole_register_element_bits(name).is_some_and(|eew| eew > vector.elen_bits)
    {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} has a fixed EEW wider than ELEN {}",
                vector.elen_bits
            ),
        ));
    }
    let minimum_crypto_vlen = if name.starts_with("vclmul") { 64 } else { 128 };
    if vector_instruction_is_crypto(name) && vector.vlen_bits < minimum_crypto_vlen {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires VLEN >= {minimum_crypto_vlen}, got {}",
                vector.vlen_bits
            ),
        ));
    }

    let fixed_vl = vector_fixed_vl(name, memory_strategy);
    let (configured_min, configured_max) = vector.active_element_count_range;
    let register_segments = &config.register_operand_config.vector_register_number_ranges;
    let mut candidates = Vec::new();
    let candidate_sews = vector_candidate_sews(name, config)?;
    if is_float
        && candidate_sews
            .iter()
            .all(|&sew| !config.supports_float_width(sew as u8))
    {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} configured floating SEWs {candidate_sews:?} are wider than isa_profile FLEN {:?}",
                config.isa_profile.flen
            ),
        ));
    }
    for &sew in candidate_sews {
        if is_float && !config.supports_float_width(sew as u8) {
            continue;
        }
        if vector_instruction_has_wide_operands(name)
            && sew
                .checked_mul(2)
                .is_none_or(|wide| wide > vector.elen_bits)
        {
            continue;
        }
        if vector_instruction_is_float(name)
            && !vector_instruction_is_bfloat(name)
            && vector_instruction_has_wide_operands(name)
            && !vector.floating_sew_bits.contains(&(sew * 2))
        {
            continue;
        }
        if vector_extension_source_factor(name).is_some_and(|factor| sew < u16::from(factor) * 8) {
            continue;
        }

        for &lmul in &vector.lmul_values {
            let (numerator, denominator) = lmul.ratio();
            if u64::from(sew) * u64::from(denominator)
                > u64::from(vector.elen_bits) * u64::from(numerator)
            {
                continue;
            }
            if name.starts_with("vsm3")
                && u64::from(vector.vlen_bits) * u64::from(numerator) < 256 * u64::from(denominator)
            {
                continue;
            }
            if vector_instruction_is_crypto(name)
                && !name.starts_with("vclmul")
                && u64::from(vector.vlen_bits) * u64::from(numerator) < 128 * u64::from(denominator)
            {
                continue;
            }
            let Some(specs) = vector_operand_group_specs(name, vector_operand_names, sew, lmul)
            else {
                continue;
            };
            if !vector_group_layout_possible(
                name,
                &specs,
                &vector.register_group_relationships,
                register_segments,
                uses_source_mask,
            ) {
                continue;
            }

            let vlmax = u64::from(vector.vlen_bits) * u64::from(numerator)
                / (u64::from(sew) * u64::from(denominator));
            let allowed_min = u64::from(configured_min);
            let allowed_max = u64::from(configured_max)
                .min(vlmax)
                .min(31)
                .min(vector_memory_maximum_vl(name, sew, memory_strategy));
            if allowed_min > allowed_max
                || fixed_vl.is_some_and(|required| {
                    u64::from(required) < allowed_min || u64::from(required) > allowed_max
                })
            {
                continue;
            }
            candidates.push((sew, lmul, allowed_min as u32, allowed_max as u32));
        }
    }

    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} has no legal configured SEW/LMUL/VL and requested EEW/EMUL register-group relationship; sew_bits={:?}, floating_sew_bits={:?}, lmul_values={:?}, relationships={:?}, VL={}..={}, vector_registers={:?}",
                vector.sew_bits,
                vector.floating_sew_bits,
                vector.lmul_values,
                vector.register_group_relationships,
                configured_min,
                configured_max,
                register_segments.as_slice(),
            ),
        ));
    }

    let candidate_index = crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "vector-sew-lmul-vl-candidate",
    );
    let (sew, lmul, allowed_min, allowed_max) = candidates[candidate_index];

    let vtype = VectorTypeImmediate::from_fields(
        sew,
        lmul,
        vector_probability(rng, vector.tail_agnostic_probability),
        vector_probability(rng, vector.mask_agnostic_probability),
    )
    .map_err(|error| RandomGenerationError::new("vector instruction sequence", error))?;
    let vl = if let Some(required) = fixed_vl {
        required
    } else if allowed_min == allowed_max {
        allowed_min
    } else if crate::should_prefer_edge_case(rng, config, true) {
        if rng.random::<bool>() {
            allowed_min
        } else {
            allowed_max
        }
    } else {
        rng.random_range(allowed_min..=allowed_max)
    };

    Ok(VectorSequenceContext { vtype, vl })
}

fn decode_sequence_instruction<T>(
    asm: &str,
    config: &RandomConfig,
) -> Result<T, RandomGenerationError>
where
    T: AsmDecodeWithContext,
{
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    T::decode_asm_with_context(asm, ctx).map_err(|error| {
        RandomGenerationError::new(
            "vector instruction sequence",
            format!("failed to build `{asm}`: {error}"),
        )
    })
}

fn vector_whole_register_count(name: &str) -> Option<u8> {
    for prefix in ["vmv", "vl", "vs"] {
        if let Some(rest) = name.strip_prefix(prefix)
            && let Some(count) = rest.as_bytes().first().copied()
            && matches!(count, b'1' | b'2' | b'4' | b'8')
            && (rest.contains('r') || rest.contains("re"))
        {
            return Some(count - b'0');
        }
    }
    None
}

fn vector_segment_field_count(name: &str) -> Option<u8> {
    let rest = name.split_once("seg")?.1;
    let value = rest.as_bytes().first().copied()?;
    matches!(value, b'2'..=b'8').then_some(value - b'0')
}

fn vector_encoded_element_bits(name: &str) -> Option<u16> {
    for (index, byte) in name.as_bytes().iter().copied().enumerate() {
        if byte != b'e' {
            continue;
        }
        let digits = name[index + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>();
        if let Ok(bits) = digits.parse::<u16>()
            && matches!(bits, 8 | 16 | 32 | 64)
        {
            return Some(bits);
        }
    }
    None
}

fn vector_whole_register_element_bits(name: &str) -> Option<u16> {
    (name.starts_with("vl") && vector_whole_register_count(name).is_some())
        .then(|| vector_encoded_element_bits(name))
        .flatten()
}

fn vector_memory_fixed_element_bits(name: &str) -> Option<u16> {
    if vector_memory_is_indexed(name) || vector_whole_register_count(name).is_some() {
        return None;
    }
    let looks_like_memory = name.starts_with("vle")
        || name.starts_with("vse")
        || name.starts_with("vlse")
        || name.starts_with("vsse")
        || name.starts_with("vlseg")
        || name.starts_with("vsseg")
        || name.starts_with("vlsseg")
        || name.starts_with("vssseg");
    looks_like_memory
        .then(|| vector_encoded_element_bits(name))
        .flatten()
}

fn vector_index_element_bits(name: &str) -> Option<u16> {
    let (_, suffix) = name.rsplit_once("ei")?;
    let digits = suffix
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    digits
        .parse::<u16>()
        .ok()
        .filter(|bits| matches!(bits, 8 | 16 | 32 | 64))
}

fn vector_extension_source_factor(name: &str) -> Option<u8> {
    [2u8, 4, 8]
        .into_iter()
        .find(|factor| name.ends_with(&format!(".vf{factor}")))
}

fn vector_instruction_is_reduction(name: &str) -> bool {
    ["vred", "vfred", "vwred", "vfwred"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn vector_instruction_is_widening(name: &str) -> bool {
    (name.starts_with("vw") && !name.starts_with("vwred"))
        || (name.starts_with("vfw") && !name.starts_with("vfwred"))
}

fn vector_instruction_is_narrowing(name: &str) -> bool {
    ["vnclip", "vnclipu", "vnsra", "vnsrl", "vfncvt"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn vector_instruction_has_wide_operands(name: &str) -> bool {
    vector_instruction_is_widening(name)
        || vector_instruction_is_narrowing(name)
        || name.starts_with("vwred")
        || name.starts_with("vfwred")
}

fn vector_operand_is_mask_register(name: &str, operand_name: &str) -> bool {
    if name.ends_with(".mm") {
        return true;
    }
    if matches!(name, "vcpop.m" | "vfirst.m") {
        return operand_name == "vs2";
    }
    if matches!(name, "vmsbf.m" | "vmsif.m" | "vmsof.m") {
        return matches!(operand_name, "vs2" | "vd");
    }
    if name == "viota.m" {
        return operand_name == "vs2";
    }
    if name == "vcompress.vm" {
        return operand_name == "vs1";
    }
    let mask_destination = [
        "vmadc", "vmsbc", "vmseq", "vmsne", "vmslt", "vmsle", "vmsgt", "vmfeq", "vmfne", "vmflt",
        "vmfle", "vmfgt", "vmfge",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix));
    mask_destination && operand_name == "vd"
}

fn vector_operand_is_scalar_register(name: &str, operand_name: &str) -> bool {
    (vector_instruction_is_reduction(name) && matches!(operand_name, "vd" | "vs1"))
        || (vector_instruction_is_crypto(name) && name.ends_with(".vs") && operand_name == "vs2")
        || (matches!(name, "vmv.x.s" | "vfmv.f.s") && operand_name == "vs2")
        || (matches!(name, "vmv.s.x" | "vfmv.s.f") && operand_name == "vd")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VectorEmul {
    numerator: u32,
    denominator: u32,
}

impl VectorEmul {
    fn new(mut numerator: u32, mut denominator: u32) -> Self {
        let mut left = numerator;
        let mut right = denominator;
        while right != 0 {
            let remainder = left % right;
            left = right;
            right = remainder;
        }
        let divisor = left.max(1);
        numerator /= divisor;
        denominator /= divisor;
        Self {
            numerator,
            denominator,
        }
    }

    fn from_lmul(lmul: VectorLmul) -> Self {
        let (numerator, denominator) = lmul.ratio();
        Self::new(u32::from(numerator), u32::from(denominator))
    }

    fn scaled(self, numerator: u32, denominator: u32) -> Self {
        Self::new(
            self.numerator.saturating_mul(numerator),
            self.denominator.saturating_mul(denominator),
        )
    }

    fn is_architecturally_legal(self) -> bool {
        self.numerator.saturating_mul(8) >= self.denominator
            && self.numerator <= self.denominator.saturating_mul(8)
    }

    fn physical_register_count(self) -> Option<u8> {
        self.is_architecturally_legal()
            .then(|| self.numerator.div_ceil(self.denominator).max(1))
            .and_then(|count| u8::try_from(count).ok())
    }

    fn alignment(self) -> Option<u8> {
        let count = self.physical_register_count()?;
        Some(if self.numerator >= self.denominator {
            count
        } else {
            1
        })
    }

    fn segment_is_legal(self, fields: u8) -> bool {
        self.numerator.saturating_mul(u32::from(fields)) <= self.denominator.saturating_mul(8)
    }

    fn as_lmul(self) -> Option<VectorLmul> {
        match (self.numerator, self.denominator) {
            (1, 8) => Some(VectorLmul::Mf8),
            (1, 4) => Some(VectorLmul::Mf4),
            (1, 2) => Some(VectorLmul::Mf2),
            (1, 1) => Some(VectorLmul::M1),
            (2, 1) => Some(VectorLmul::M2),
            (4, 1) => Some(VectorLmul::M4),
            (8, 1) => Some(VectorLmul::M8),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VectorOperandGroupSpec {
    operand_name: &'static str,
    size: u8,
    alignment: u8,
    element_bits: u16,
    emul_at_least_one: bool,
    is_destination: bool,
}

/// Concrete encoded vector-register group under one active `vtype`.
///
/// This is sequence metadata, not a second allocator. The values are reconstructed from the
/// generated instruction's typed operands plus the structured VSET `vtypei`, allowing downstream
/// testcase builders to form cross-instruction dependencies without parsing assembly text or
/// guessing EEW/EMUL from an opcode spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VectorRegisterGroupOperand {
    pub operand_name: &'static str,
    pub start_register: u8,
    pub register_count: u8,
    pub element_bits: u16,
    pub is_destination: bool,
}

fn vector_data_operand_emul(
    name: &str,
    operand_name: &str,
    sew: u16,
    lmul: VectorLmul,
) -> Option<VectorEmul> {
    let base = VectorEmul::from_lmul(lmul);
    if vector_memory_is_indexed(name) && operand_name == "vs2" {
        let index_eew = vector_index_element_bits(name)?;
        return Some(base.scaled(u32::from(index_eew), u32::from(sew)));
    }
    if vector_memory_is_indexed(name) {
        return Some(base);
    }
    if let Some(eew) = vector_memory_fixed_element_bits(name) {
        return Some(base.scaled(u32::from(eew), u32::from(sew)));
    }
    if name == "vrgatherei16.vv" && operand_name == "vs1" {
        return Some(base.scaled(16, u32::from(sew)));
    }
    if vector_extension_source_factor(name).is_some_and(|_| operand_name == "vs2") {
        return Some(base.scaled(
            1,
            u32::from(vector_extension_source_factor(name).expect("factor was checked")),
        ));
    }
    if vector_instruction_is_narrowing(name) && operand_name == "vs2" {
        return Some(base.scaled(2, 1));
    }
    if vector_instruction_is_widening(name) {
        if operand_name == "vd" {
            return Some(base.scaled(2, 1));
        }
        let form = name.split_once('.').map(|(_, form)| form).unwrap_or("");
        if operand_name == "vs2" && form.starts_with('w') {
            return Some(base.scaled(2, 1));
        }
    }
    Some(base)
}

fn vector_operand_group_specs(
    name: &str,
    operand_names: &[&'static str],
    sew: u16,
    lmul: VectorLmul,
) -> Option<Vec<VectorOperandGroupSpec>> {
    let whole_count = vector_whole_register_count(name);
    let segment_count = vector_segment_field_count(name);
    let mut specs = Vec::with_capacity(operand_names.len());
    for &operand_name in operand_names {
        let (size, alignment, emul_at_least_one) = if let Some(count) = whole_count {
            (count, count, true)
        } else if matches!(name, "vlm.v" | "vsm.v")
            || vector_operand_is_mask_register(name, operand_name)
            || vector_operand_is_scalar_register(name, operand_name)
        {
            (1, 1, true)
        } else {
            let emul = vector_data_operand_emul(name, operand_name, sew, lmul)?;
            let fields = if segment_count.is_some() && matches!(operand_name, "vd" | "vs3") {
                segment_count.expect("segment count was checked")
            } else {
                1
            };
            if !emul.segment_is_legal(fields) {
                return None;
            }
            let size = emul.physical_register_count()?.checked_mul(fields)?;
            (size, emul.alignment()?, emul.numerator >= emul.denominator)
        };
        if size == 0 || size > 8 || alignment == 0 || alignment > 8 {
            return None;
        }
        specs.push(VectorOperandGroupSpec {
            operand_name,
            size,
            alignment,
            element_bits: vector_operand_element_bits(name, operand_name, sew)?,
            emul_at_least_one,
            is_destination: operand_name == "vd",
        });
    }
    specs.sort_by(|left, right| {
        right
            .size
            .cmp(&left.size)
            .then_with(|| right.alignment.cmp(&left.alignment))
            .then_with(|| left.operand_name.cmp(right.operand_name))
    });
    Some(specs)
}

fn existing_vector_group_layout<T>(
    instruction: &T,
    vtype: VectorTypeImmediate,
) -> Result<(&'static str, Vec<VectorOperandGroupSpec>, Vec<u8>), RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let name = instruction
        .sequence_vector_instruction_name()
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector register groups",
                "instruction does not carry vector sequence metadata",
            )
        })?;
    let operands = instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Vector)
        .collect::<Vec<_>>();
    if operands.is_empty() {
        return Err(RandomGenerationError::new(
            "vector register groups",
            format!("{name} has no encoded vector-register operand"),
        ));
    }
    let operand_names = operands
        .iter()
        .map(|operand| operand.name)
        .collect::<Vec<_>>();
    let specs = vector_operand_group_specs(name, &operand_names, vtype.sew_bits(), vtype.lmul())
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector register groups",
                format!(
                    "{name} has no legal operand groups under SEW={} and LMUL={}",
                    vtype.sew_bits(),
                    vtype.lmul().mnemonic()
                ),
            )
        })?;
    let mut starts = Vec::with_capacity(specs.len());
    for spec in &specs {
        let start = operands
            .iter()
            .find(|operand| operand.name == spec.operand_name)
            .expect("group spec was derived from the instruction's vector operands")
            .register
            .physical_number;
        let end = start.checked_add(spec.size - 1).ok_or_else(|| {
            RandomGenerationError::new(
                "vector register groups",
                format!("{name}.{} group end overflowed", spec.operand_name),
            )
        })?;
        if start > 31 || end > 31 || start % spec.alignment != 0 {
            return Err(RandomGenerationError::new(
                "vector register groups",
                format!(
                    "{name}.{}=v{start} is not an aligned {}-register group",
                    spec.operand_name, spec.size
                ),
            ));
        }
        starts.push(start);
    }
    Ok((name, specs, starts))
}

/// Return the exact encoded vector groups for a generated instruction and active `vtype`.
pub fn vector_register_group_operands<T>(
    instruction: &T,
    vtype: VectorTypeImmediate,
) -> Result<Vec<VectorRegisterGroupOperand>, RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let (_, specs, starts) = existing_vector_group_layout(instruction, vtype)?;
    Ok(specs
        .into_iter()
        .zip(starts)
        .map(|(spec, start_register)| VectorRegisterGroupOperand {
            operand_name: spec.operand_name,
            start_register,
            register_count: spec.size,
            element_bits: spec.element_bits,
            is_destination: spec.is_destination,
        })
        .collect())
}

fn vector_group_candidates(
    spec: VectorOperandGroupSpec,
    segments: &RegisterSegments,
    destination_v0: bool,
) -> Vec<u8> {
    if destination_v0 && spec.is_destination {
        return segments
            .as_slice()
            .iter()
            .any(|(lo, hi)| *lo == 0 && spec.size.saturating_sub(1) <= *hi && spec.size <= 32)
            .then_some(0)
            .into_iter()
            .collect();
    }
    let mut candidates = Vec::new();
    for (lo, hi) in segments.as_slice() {
        let hi = (*hi).min(31);
        for start in (*lo).max(1)..=hi {
            if start % spec.alignment == 0
                && start
                    .checked_add(spec.size - 1)
                    .is_some_and(|end| end <= hi && end <= 31)
            {
                candidates.push(start);
            }
        }
    }
    candidates
}

fn vector_groups_overlap(
    left: VectorOperandGroupSpec,
    left_start: u8,
    right: VectorOperandGroupSpec,
    right_start: u8,
) -> bool {
    left_start <= right_start + right.size - 1 && right_start <= left_start + left.size - 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VectorGroupRelationshipPlan {
    relationship: VectorRegisterGroupRelationship,
    first: Option<usize>,
    second: Option<usize>,
    reduction_any_overlap: bool,
    sources_partial_overlap: bool,
    all_operands_alias: bool,
    destination_v0: bool,
}

fn vector_destination_v0_allowed(
    name: &str,
    destination: VectorOperandGroupSpec,
    uses_source_mask: bool,
) -> bool {
    debug_assert!(destination.is_destination);
    if !uses_source_mask {
        return true;
    }
    if matches!(name, "vmsbf.m" | "vmsif.m" | "vmsof.m") {
        return false;
    }
    destination.element_bits == 1 || vector_instruction_is_reduction(name)
}

fn vector_destination_source_overlap_forbidden(
    name: &str,
    destination: VectorOperandGroupSpec,
    source: VectorOperandGroupSpec,
) -> bool {
    debug_assert!(destination.is_destination);
    debug_assert!(!source.is_destination);

    if vector_instruction_is_reduction(name) {
        return false;
    }
    if vector_memory_is_indexed(name)
        && vector_segment_field_count(name).is_some()
        && name.starts_with("vl")
    {
        return true;
    }
    if matches!(
        name,
        "vmsbf.m" | "vmsif.m" | "vmsof.m" | "viota.m" | "vcompress.vm"
    ) || name.starts_with("vslideup")
        || name.starts_with("vslide1up")
        || name.starts_with("vfslide1up")
        || name.starts_with("vrgather")
    {
        return true;
    }
    if vector_instruction_is_crypto(name) {
        if name.ends_with(".vs") && source.operand_name == "vs2" {
            return true;
        }
        if (name.starts_with("vsha2ch")
            || name.starts_with("vsha2cl")
            || name.starts_with("vsha2ms"))
            && matches!(source.operand_name, "vs1" | "vs2")
        {
            return true;
        }
        if (name.starts_with("vsm3c") || name.starts_with("vsm3me")) && source.operand_name == "vs2"
        {
            return true;
        }
    }
    false
}

fn vector_group_relationship_plans(
    name: &str,
    specs: &[VectorOperandGroupSpec],
    configured: &[VectorRegisterGroupRelationship],
    uses_source_mask: bool,
) -> Vec<VectorGroupRelationshipPlan> {
    let mut plans = Vec::new();
    for &relationship in configured {
        match relationship {
            VectorRegisterGroupRelationship::Disjoint => {
                plans.push(VectorGroupRelationshipPlan {
                    relationship,
                    first: None,
                    second: None,
                    reduction_any_overlap: false,
                    sources_partial_overlap: false,
                    all_operands_alias: false,
                    destination_v0: false,
                });
            }
            VectorRegisterGroupRelationship::SourcesAlias => {
                for first in 0..specs.len() {
                    for second in first + 1..specs.len() {
                        let left = specs[first];
                        let right = specs[second];
                        if !left.is_destination
                            && !right.is_destination
                            && left.element_bits == right.element_bits
                            && left.size == right.size
                        {
                            plans.push(VectorGroupRelationshipPlan {
                                relationship,
                                first: Some(first),
                                second: Some(second),
                                reduction_any_overlap: false,
                                sources_partial_overlap: false,
                                all_operands_alias: false,
                                destination_v0: false,
                            });
                        }
                    }
                }
            }
            VectorRegisterGroupRelationship::SourcesOverlap => {
                for first in 0..specs.len() {
                    for second in first + 1..specs.len() {
                        let left = specs[first];
                        let right = specs[second];
                        if !left.is_destination
                            && !right.is_destination
                            && left.element_bits == right.element_bits
                        {
                            plans.push(VectorGroupRelationshipPlan {
                                relationship,
                                first: Some(first),
                                second: Some(second),
                                reduction_any_overlap: false,
                                sources_partial_overlap: true,
                                all_operands_alias: false,
                                destination_v0: false,
                            });
                        }
                    }
                }
            }
            VectorRegisterGroupRelationship::AllOperandsAlias => {
                let Some(first) = specs.first().copied() else {
                    continue;
                };
                let same_shape = specs
                    .iter()
                    .all(|spec| spec.element_bits == first.element_bits && spec.size == first.size);
                let destination_rules_allow =
                    specs
                        .iter()
                        .filter(|spec| spec.is_destination)
                        .all(|destination| {
                            specs
                                .iter()
                                .filter(|spec| !spec.is_destination)
                                .all(|source| {
                                    !vector_destination_source_overlap_forbidden(
                                        name,
                                        *destination,
                                        *source,
                                    )
                                })
                        });
                if specs.len() >= 2 && same_shape && destination_rules_allow {
                    plans.push(VectorGroupRelationshipPlan {
                        relationship,
                        first: None,
                        second: None,
                        reduction_any_overlap: false,
                        sources_partial_overlap: false,
                        all_operands_alias: true,
                        destination_v0: false,
                    });
                }
            }
            VectorRegisterGroupRelationship::DestinationAliasesSource
            | VectorRegisterGroupRelationship::DestinationOverlapsLowSource
            | VectorRegisterGroupRelationship::DestinationOverlapsHighSource => {
                for destination_index in 0..specs.len() {
                    let destination = specs[destination_index];
                    if !destination.is_destination {
                        continue;
                    }
                    for source_index in 0..specs.len() {
                        let source = specs[source_index];
                        if source.is_destination
                            || vector_destination_source_overlap_forbidden(
                                name,
                                destination,
                                source,
                            )
                        {
                            continue;
                        }
                        let relationship_is_legal = match relationship {
                            VectorRegisterGroupRelationship::DestinationAliasesSource => {
                                vector_instruction_is_reduction(name)
                                    || (destination.element_bits == source.element_bits
                                        && destination.size == source.size)
                            }
                            VectorRegisterGroupRelationship::DestinationOverlapsLowSource => {
                                !vector_instruction_is_reduction(name)
                                    && destination.element_bits < source.element_bits
                                    && destination.size <= source.size
                            }
                            VectorRegisterGroupRelationship::DestinationOverlapsHighSource => {
                                !vector_instruction_is_reduction(name)
                                    && destination.element_bits > source.element_bits
                                    && source.emul_at_least_one
                                    && destination.size >= source.size
                            }
                            _ => unreachable!("destination/source relationship was matched"),
                        };
                        if relationship_is_legal {
                            plans.push(VectorGroupRelationshipPlan {
                                relationship,
                                first: Some(destination_index),
                                second: Some(source_index),
                                reduction_any_overlap: relationship
                                    == VectorRegisterGroupRelationship::DestinationAliasesSource
                                    && vector_instruction_is_reduction(name),
                                sources_partial_overlap: false,
                                all_operands_alias: false,
                                destination_v0: false,
                            });
                        }
                    }
                }
            }
            VectorRegisterGroupRelationship::DestinationIsV0 => {
                if specs.iter().filter(|spec| spec.is_destination).count() == 1
                    && let Some(destination) = specs.iter().find(|spec| spec.is_destination)
                    && vector_destination_v0_allowed(name, *destination, uses_source_mask)
                {
                    plans.push(VectorGroupRelationshipPlan {
                        relationship,
                        first: None,
                        second: None,
                        reduction_any_overlap: false,
                        sources_partial_overlap: false,
                        all_operands_alias: false,
                        destination_v0: true,
                    });
                }
            }
        }
    }
    plans
}

fn vector_relationship_pair_starts_valid(
    specs: &[VectorOperandGroupSpec],
    starts: &[Option<u8>],
    plan: VectorGroupRelationshipPlan,
) -> bool {
    if plan.destination_v0 {
        let Some(destination_index) = specs.iter().position(|spec| spec.is_destination) else {
            return false;
        };
        if let Some(start) = starts[destination_index] {
            return start == 0;
        }
        return true;
    }
    let (Some(first), Some(second)) = (plan.first, plan.second) else {
        if plan.all_operands_alias {
            let mut assigned = starts.iter().flatten();
            let Some(first_start) = assigned.next() else {
                return true;
            };
            return assigned.all(|start| start == first_start);
        }
        return true;
    };
    let (Some(first_start), Some(second_start)) = (starts[first], starts[second]) else {
        return true;
    };
    match plan.relationship {
        VectorRegisterGroupRelationship::Disjoint => true,
        VectorRegisterGroupRelationship::SourcesAlias
        | VectorRegisterGroupRelationship::DestinationOverlapsLowSource => {
            first_start == second_start
        }
        VectorRegisterGroupRelationship::SourcesOverlap => {
            vector_groups_overlap(specs[first], first_start, specs[second], second_start)
                && (!plan.sources_partial_overlap
                    || first_start != second_start
                    || specs[first].size != specs[second].size)
        }
        VectorRegisterGroupRelationship::AllOperandsAlias => {
            unreachable!("all-operand alias has no selected pair")
        }
        VectorRegisterGroupRelationship::DestinationAliasesSource => {
            if plan.reduction_any_overlap {
                vector_groups_overlap(specs[first], first_start, specs[second], second_start)
            } else {
                first_start == second_start
            }
        }
        VectorRegisterGroupRelationship::DestinationOverlapsHighSource => {
            first_start + specs[first].size - 1 == second_start + specs[second].size - 1
        }
        VectorRegisterGroupRelationship::DestinationIsV0 => {
            unreachable!("destination-v0 plan has no selected pair")
        }
    }
}

fn vector_layout_candidate_is_legal(
    specs: &[VectorOperandGroupSpec],
    starts: &[Option<u8>],
    index: usize,
    start: u8,
    plan: VectorGroupRelationshipPlan,
) -> bool {
    let mut next = starts.to_vec();
    next[index] = Some(start);
    if !vector_relationship_pair_starts_valid(specs, &next, plan) {
        return false;
    }
    for other in 0..specs.len() {
        let Some(other_start) = next[other] else {
            continue;
        };
        if other == index || !vector_groups_overlap(specs[index], start, specs[other], other_start)
        {
            continue;
        }
        let is_selected_pair = plan.all_operands_alias
            || matches!((plan.first, plan.second), (Some(first), Some(second)) if (index == first && other == second) || (index == second && other == first));
        if !is_selected_pair {
            return false;
        }
    }
    true
}

fn vector_group_layout_possible_from(
    specs: &[VectorOperandGroupSpec],
    index: usize,
    starts: &mut [Option<u8>],
    plan: VectorGroupRelationshipPlan,
    register_segments: &RegisterSegments,
) -> bool {
    if index == specs.len() {
        return vector_relationship_pair_starts_valid(specs, starts, plan);
    }
    for start in vector_group_candidates(specs[index], register_segments, plan.destination_v0) {
        if !vector_layout_candidate_is_legal(specs, starts, index, start, plan) {
            continue;
        }
        starts[index] = Some(start);
        if vector_group_layout_possible_from(specs, index + 1, starts, plan, register_segments) {
            starts[index] = None;
            return true;
        }
        starts[index] = None;
    }
    false
}

fn vector_group_layout_possible(
    name: &str,
    specs: &[VectorOperandGroupSpec],
    relationships: &[VectorRegisterGroupRelationship],
    register_segments: &RegisterSegments,
    uses_source_mask: bool,
) -> bool {
    if specs.is_empty() {
        return true;
    }
    vector_group_relationship_plans(name, specs, relationships, uses_source_mask)
        .into_iter()
        .any(|plan| {
            vector_group_layout_possible_from(
                specs,
                0,
                &mut vec![None; specs.len()],
                plan,
                register_segments,
            )
        })
}

fn existing_vector_layout_matches_plan(
    specs: &[VectorOperandGroupSpec],
    starts: &[u8],
    plan: VectorGroupRelationshipPlan,
) -> bool {
    let mut assigned = vec![None; specs.len()];
    for (index, &start) in starts.iter().enumerate() {
        if !vector_layout_candidate_is_legal(specs, &assigned, index, start, plan) {
            return false;
        }
        assigned[index] = Some(start);
    }
    vector_relationship_pair_starts_valid(specs, &assigned, plan)
}

/// Check a concrete typed vector-register layout against the caller's explicit within-instruction
/// relationship domain. This applies the same EEW/EMUL, alignment, overlap, and opcode-specific
/// reserved-encoding rules used by random allocation.
pub fn vector_register_group_layout_is_legal<T>(
    instruction: &T,
    vtype: VectorTypeImmediate,
    relationships: &[VectorRegisterGroupRelationship],
) -> Result<bool, RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
{
    let (name, specs, starts) = existing_vector_group_layout(instruction, vtype)?;
    let uses_source_mask = instruction.sequence_vector_masked() == Some(true)
        || instruction.sequence_uses_implicit_vector_mask_register();
    Ok(
        vector_group_relationship_plans(name, &specs, relationships, uses_source_mask)
            .into_iter()
            .any(|plan| existing_vector_layout_matches_plan(&specs, &starts, plan)),
    )
}

fn allocate_vector_register_groups<T, R>(
    main_instruction: &mut T,
    name: &str,
    context: VectorSequenceContext,
    uses_source_mask: bool,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let vector_segments = &config.register_operand_config.vector_register_number_ranges;
    if vector_segments.max().is_none_or(|maximum| maximum > 31) {
        return Err(RandomGenerationError::new(
            "vector register groups",
            format!(
                "invalid vector register segments {:?}; expected architectural v0-v31",
                vector_segments.as_slice()
            ),
        ));
    }
    let operand_names = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Vector)
        .map(|operand| operand.name)
        .collect::<Vec<_>>();
    let specs = vector_operand_group_specs(
        name,
        &operand_names,
        context.vtype.sew_bits(),
        context.vtype.lmul(),
    )
    .ok_or_else(|| {
        RandomGenerationError::new(
            "vector register groups",
            format!(
                "{name} has an illegal EEW/EMUL group under SEW={} and LMUL={}",
                context.vtype.sew_bits(),
                context.vtype.lmul().mnemonic()
            ),
        )
    })?;

    let plans = vector_group_relationship_plans(
        name,
        &specs,
        &config.vector_execution_config.register_group_relationships,
        uses_source_mask,
    )
    .into_iter()
    .filter(|&plan| {
        vector_group_layout_possible_from(
            &specs,
            0,
            &mut vec![None; specs.len()],
            plan,
            vector_segments,
        )
    })
    .collect::<Vec<_>>();
    if plans.is_empty() {
        return Err(RandomGenerationError::new(
            "vector register groups",
            format!(
                "cannot realize any configured vector register relationship {:?} for {name} inside {:?}",
                config.vector_execution_config.register_group_relationships,
                vector_segments.as_slice()
            ),
        ));
    }
    let plan = plans[choose_vector_state_index(plans.len(), rng, config)];

    let mut starts = vec![None; specs.len()];
    for index in 0..specs.len() {
        let candidates =
            vector_group_candidates(specs[index], vector_segments, plan.destination_v0)
                .into_iter()
                .filter(|start| {
                    if !vector_layout_candidate_is_legal(&specs, &starts, index, *start, plan) {
                        return false;
                    }
                    let mut next = starts.clone();
                    next[index] = Some(*start);
                    vector_group_layout_possible_from(
                        &specs,
                        index + 1,
                        &mut next,
                        plan,
                        vector_segments,
                    )
                })
                .collect::<Vec<_>>();
        if candidates.is_empty() {
            return Err(RandomGenerationError::new(
                "vector register groups",
                format!(
                    "cannot allocate relationship {:?} for aligned {}-register EEW/EMUL group {name}.{} inside configured {:?} with v0 reserved except by DestinationIsV0",
                    plan.relationship,
                    specs[index].size,
                    specs[index].operand_name,
                    vector_segments.as_slice()
                ),
            ));
        }
        let start = candidates[crate::choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "vector-register-group-start",
        )];
        starts[index] = Some(start);
    }

    for (spec, number) in specs.iter().zip(starts.into_iter()) {
        let number = number.expect("every vector group received an assignment");
        main_instruction
            .set_register_operand(
                spec.operand_name,
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Vector,
                    number,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "vector register groups",
                    format!(
                        "failed to assign {name}.{}=v{number}: {error}",
                        spec.operand_name
                    ),
                )
            })?;
    }
    Ok(())
}

fn vector_operand_element_bits(name: &str, operand_name: &str, sew: u16) -> Option<u16> {
    if vector_operand_is_mask_register(name, operand_name) {
        return Some(1);
    }
    if vector_memory_is_indexed(name) && operand_name == "vs2" {
        return vector_index_element_bits(name);
    }
    if let Some(eew) = vector_memory_fixed_element_bits(name) {
        return Some(eew);
    }
    if name == "vrgatherei16.vv" && operand_name == "vs1" {
        return Some(16);
    }
    if let Some(factor) = vector_extension_source_factor(name)
        && operand_name == "vs2"
    {
        return sew.checked_div(u16::from(factor));
    }
    if vector_instruction_is_narrowing(name) && operand_name == "vs2" {
        return sew.checked_mul(2);
    }
    if (name.starts_with("vwred") || name.starts_with("vfwred"))
        && matches!(operand_name, "vd" | "vs1")
    {
        return sew.checked_mul(2);
    }
    if vector_instruction_is_widening(name) {
        if operand_name == "vd" {
            return sew.checked_mul(2);
        }
        let form = name.split_once('.').map(|(_, form)| form).unwrap_or("");
        if operand_name == "vs2" && form.starts_with('w') {
            return sew.checked_mul(2);
        }
    }
    Some(sew)
}

fn vector_operand_pattern_value<R: rand::Rng>(
    pattern: VectorOperandValuePattern,
    element_bits: u16,
    lane: u64,
    lane_count: u64,
    rng: &mut R,
) -> u128 {
    debug_assert!((1..=128).contains(&element_bits));
    let mask = if element_bits == 128 {
        u128::MAX
    } else {
        (1u128 << element_bits) - 1
    };
    let high_bit = 1u128 << (element_bits - 1);
    let walking_bit = 1u128 << (lane % u64::from(element_bits));
    let tie = (1u128 << u32::from(element_bits / 2).max(1)) | 1;
    let value = match pattern {
        VectorOperandValuePattern::Zero => 0,
        VectorOperandValuePattern::One => 1,
        VectorOperandValuePattern::AllOnes => mask,
        VectorOperandValuePattern::SignedMinimum => high_bit,
        VectorOperandValuePattern::SignedMaximum => high_bit - 1,
        VectorOperandValuePattern::AlternatingBitsLow => 0x5555_5555_5555_5555_5555_5555_5555_5555,
        VectorOperandValuePattern::AlternatingBitsHigh => 0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa,
        VectorOperandValuePattern::LaneIndex => u128::from(lane),
        VectorOperandValuePattern::ReverseLaneIndex => {
            u128::from(lane_count.saturating_sub(1).saturating_sub(lane))
        }
        VectorOperandValuePattern::WalkingOne => walking_bit,
        VectorOperandValuePattern::WalkingZero => mask ^ walking_bit,
        VectorOperandValuePattern::SmallSignedCycle => match lane % 5 {
            0 => mask.wrapping_sub(1),
            1 => mask,
            2 => 0,
            3 => 1,
            _ => 2,
        },
        VectorOperandValuePattern::ByteLaneSentinel => [
            0x0001_0203_0405_0607u128,
            0x0706_0504_0302_0100,
            0x0123_4567_89ab_cdef,
            0xfedc_ba98_7654_3210,
        ][usize::try_from(lane % 4).expect("lane sentinel index fits usize")],
        VectorOperandValuePattern::CarryPropagation => {
            let run_bits = 1 + (lane % u64::from(element_bits.saturating_sub(1).max(1)));
            (1u128 << run_bits) - 1
        }
        VectorOperandValuePattern::RoundingTie => tie,
        VectorOperandValuePattern::RoundingTieMinusOne => tie.saturating_sub(1),
        VectorOperandValuePattern::RoundingTiePlusOne => tie.wrapping_add(1),
        VectorOperandValuePattern::RandomBits => rng.random::<u128>(),
    };
    value & mask
}

fn vector_operand_register_bytes<R: rand::Rng>(
    pattern: VectorOperandValuePattern,
    element_bits: u16,
    physical_register_index: u8,
    physical_register_count: u8,
    vlen_bits: u32,
    rng: &mut R,
) -> Result<Vec<u8>, RandomGenerationError> {
    if element_bits == 0 || element_bits > 128 || !element_bits.is_multiple_of(8) {
        return Err(RandomGenerationError::new(
            "vector operand initialization",
            format!("unsupported vector operand EEW {element_bits}; expected 8..=128 in bytes"),
        ));
    }
    if vlen_bits == 0 || !vlen_bits.is_multiple_of(u32::from(element_bits)) {
        return Err(RandomGenerationError::new(
            "vector operand initialization",
            format!("VLEN {vlen_bits} is not a nonzero multiple of operand EEW {element_bits}"),
        ));
    }
    let register_bytes = usize::try_from(vlen_bits / 8).map_err(|_| {
        RandomGenerationError::new(
            "vector operand initialization",
            format!("VLEN {vlen_bits} byte count does not fit usize"),
        )
    })?;
    let element_bytes = usize::from(element_bits / 8);
    let lanes_per_register = u64::from(vlen_bits / u32::from(element_bits));
    let lane_count = lanes_per_register * u64::from(physical_register_count);
    let first_lane = lanes_per_register * u64::from(physical_register_index);
    let mut bytes = vec![0u8; register_bytes];
    for (local_lane, element) in bytes.chunks_exact_mut(element_bytes).enumerate() {
        let lane = first_lane + local_lane as u64;
        let value = vector_operand_pattern_value(pattern, element_bits, lane, lane_count, rng);
        let encoded = value.to_le_bytes();
        element.copy_from_slice(&encoded[..element_bytes]);
    }
    Ok(bytes)
}

fn vector_operand_setup_scratch_registers<T>(
    main_instruction: &T,
    config: &RandomConfig,
) -> Result<(IntegerRegister, IntegerRegister), RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    let registers = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        2,
        "vector operand initialization",
        "vector operand initialization",
    )?;
    Ok((registers[0], registers[1]))
}

fn append_vector_operand_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    name: &str,
    context: VectorSequenceContext,
    memory_strategy: VectorMemoryStrategy,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess + AsmDecodeWithContext,
    R: rand::Rng,
{
    let operands = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Vector)
        .collect::<Vec<_>>();
    if operands.is_empty() {
        return Ok(());
    }
    let operand_names = operands
        .iter()
        .map(|operand| operand.name)
        .collect::<Vec<_>>();
    let specs = vector_operand_group_specs(
        name,
        &operand_names,
        context.vtype.sew_bits(),
        context.vtype.lmul(),
    )
    .ok_or_else(|| {
        RandomGenerationError::new(
            "vector operand initialization",
            format!(
                "{name} has no legal operand group specification under SEW={} and LMUL={}",
                context.vtype.sew_bits(),
                context.vtype.lmul().mnemonic()
            ),
        )
    })?;
    let vector = &config.vector_execution_config;
    if vector.operand_value_patterns.is_empty() {
        return Err(RandomGenerationError::new(
            "vector operand initialization",
            format!(
                "{name} has explicit vector operands but vector_execution_config.operand_value_patterns is empty"
            ),
        ));
    }
    let (scratch_start, scratch_end) =
        vector.operand_scratch_memory_address_range.ok_or_else(|| {
            RandomGenerationError::new(
                "vector operand initialization",
                format!(
                    "{name} requires vector_execution_config.operand_scratch_memory_address_range"
                ),
            )
        })?;
    let register_bytes = u64::from(vector.vlen_bits / 8);
    if register_bytes == 0
        || scratch_end
            .checked_sub(scratch_start)
            .and_then(|difference| difference.checked_add(1))
            .is_none_or(|available| available < register_bytes)
    {
        return Err(RandomGenerationError::new(
            "vector operand initialization",
            format!(
                "{name} requires one VLEN-sized ({register_bytes}-byte) scratch slice, got {scratch_start:#x}..={scratch_end:#x}"
            ),
        ));
    }
    let (base_register, value_register) =
        vector_operand_setup_scratch_registers(main_instruction, config)?;
    let store_bytes = match config.isa_profile.xlen {
        XLen::X32 => 4usize,
        XLen::X64 if register_bytes >= 8 => 8,
        XLen::X64 => 4,
    };
    let store = if store_bytes == 8 { "sd" } else { "sw" };
    let hart_stride_bytes = u32::try_from(register_bytes).map_err(|_| {
        RandomGenerationError::new(
            "vector operand initialization",
            format!("VLEN scratch stride {register_bytes} does not fit u32"),
        )
    })?;
    let make_address = |address| {
        T::from(PseudoInstruction::LoadImmediate {
            rd: base_register,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, address),
            purpose: LoadImmediatePurpose::VectorOperandSourceAddress { hart_stride_bytes },
        })
    };

    let mut initialized_registers = [false; 32];
    for spec in specs {
        if matches!(memory_strategy, VectorMemoryStrategy::Index(_)) && spec.operand_name == "vs2" {
            // Indexed offsets have their own semantic pattern and setup.
            continue;
        }
        let operand = operands
            .iter()
            .find(|operand| operand.name == spec.operand_name)
            .expect("group spec came from this instruction's vector operands");
        let is_mask = vector_operand_is_mask_register(name, spec.operand_name);
        let mask_pattern = if is_mask {
            if vector.mask_patterns.is_empty() {
                return Err(RandomGenerationError::new(
                    "vector operand initialization",
                    format!(
                        "{name}.{} is a mask operand but vector_execution_config.mask_patterns is empty",
                        spec.operand_name
                    ),
                ));
            }
            Some(
                vector.mask_patterns
                    [choose_vector_state_index(vector.mask_patterns.len(), rng, config)],
            )
        } else {
            None
        };
        let value_pattern = (!is_mask).then(|| {
            vector.operand_value_patterns
                [choose_vector_state_index(vector.operand_value_patterns.len(), rng, config)]
        });
        let element_bits =
            vector_operand_element_bits(name, spec.operand_name, context.vtype.sew_bits())
                .ok_or_else(|| {
                    RandomGenerationError::new(
                        "vector operand initialization",
                        format!("cannot determine {name}.{} EEW", spec.operand_name),
                    )
                })?;

        for physical_index in 0..spec.size {
            let register = operand.register.physical_number + physical_index;
            if initialized_registers[usize::from(register)] {
                // Legal alias/overlap relationships name the same physical
                // storage through multiple operands. One raw register image
                // must be established, not overwritten by an independently
                // sampled second image.
                continue;
            }
            initialized_registers[usize::from(register)] = true;
            let bytes = if let Some(mask_pattern) = mask_pattern {
                vec![mask_pattern.raw_byte(); register_bytes as usize]
            } else {
                vector_operand_register_bytes(
                    value_pattern.expect("non-mask operand has a value pattern"),
                    element_bits,
                    physical_index,
                    spec.size,
                    vector.vlen_bits,
                    rng,
                )?
            };
            let mut loaded_window = None;
            for (chunk_index, chunk) in bytes.chunks_exact(store_bytes).enumerate() {
                let offset = u64::try_from(chunk_index * store_bytes).expect("chunk offset fits");
                // Keep each store displacement inside the signed 12-bit
                // immediate. A normal VLEN=128 register needs one base load;
                // the architectural VLEN maximum needs four 2-KiB windows.
                let window_offset = (offset / 2048) * 2048;
                if loaded_window != Some(window_offset) {
                    let address = scratch_start.checked_add(window_offset).ok_or_else(|| {
                        RandomGenerationError::new(
                            "vector operand initialization",
                            format!("{name} scratch address overflowed"),
                        )
                    })?;
                    pre_instructions.push(make_address(address));
                    loaded_window = Some(window_offset);
                }
                let mut raw = [0u8; 8];
                raw[..store_bytes].copy_from_slice(chunk);
                pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                    rd: value_register,
                    immediate: XLenImmediate::from_unsigned_bits_for(
                        config.isa_profile,
                        u64::from_le_bytes(raw),
                    ),
                    purpose: LoadImmediatePurpose::Generic,
                }));
                pre_instructions.push(decode_sequence_instruction(
                    &format!(
                        "{store} {}, {}({})",
                        value_register.encode_asm(),
                        offset - window_offset,
                        base_register.encode_asm()
                    ),
                    config,
                )?);
            }
            if loaded_window != Some(0) {
                pre_instructions.push(make_address(scratch_start));
            }
            pre_instructions.push(decode_sequence_instruction(
                &format!("vl1re8.v v{register}, ({})", base_register.encode_asm()),
                config,
            )?);
        }
    }
    Ok(())
}

fn vector_memory_is_indexed(name: &str) -> bool {
    ["vlux", "vlox", "vsux", "vsox"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn vector_memory_is_strided(name: &str) -> bool {
    name.starts_with("vlsseg")
        || name.starts_with("vssseg")
        || (name.starts_with("vlse") && !name.starts_with("vlseg"))
        || (name.starts_with("vsse") && !name.starts_with("vsseg"))
}

fn vector_memory_element_bits(name: &str, sew: u16) -> u16 {
    if vector_memory_is_indexed(name) {
        return sew;
    }
    for (index, byte) in name.as_bytes().iter().copied().enumerate() {
        if byte != b'e' {
            continue;
        }
        let digits = name[index + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>();
        if let Ok(bits) = digits.parse::<u16>()
            && matches!(bits, 8 | 16 | 32 | 64)
        {
            return bits;
        }
    }
    sew
}

fn vector_memory_element_span(name: &str, context: VectorSequenceContext) -> u64 {
    let element_bits = vector_memory_element_bits(name, context.vtype.sew_bits());
    let element_bytes = u64::from(element_bits / 8).max(1);
    let fields = u64::from(vector_segment_field_count(name).unwrap_or(1));
    fields * element_bytes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VectorMemoryOffsetPlan {
    access_bytes: u64,
    minimum_offset: i64,
    maximum_offset: i64,
    alignment: u64,
}

fn vector_memory_offset_plan(
    name: &str,
    context: VectorSequenceContext,
    strategy: VectorMemoryStrategy,
    config: &RandomConfig,
) -> Result<VectorMemoryOffsetPlan, RandomGenerationError> {
    if matches!(strategy, VectorMemoryStrategy::None) {
        let (footprint, alignment) = vector_memory_footprint(name, context, config)?;
        return Ok(VectorMemoryOffsetPlan {
            access_bytes: footprint,
            minimum_offset: 0,
            maximum_offset: 0,
            alignment,
        });
    }

    let access_bytes = vector_memory_element_span(name, context);
    let alignment = u64::from(
        vector_memory_element_bits(name, context.vtype.sew_bits())
            .div_ceil(8)
            .min(8),
    )
    .max(1);
    let repeated = u64::from(context.vl.saturating_sub(1));
    let maximum_displacement = repeated.checked_mul(access_bytes).ok_or_else(|| {
        RandomGenerationError::new(
            "vector memory sequence",
            format!("{name} address displacement overflowed"),
        )
    })?;
    let maximum_displacement = i64::try_from(maximum_displacement).map_err(|_| {
        RandomGenerationError::new(
            "vector memory sequence",
            format!("{name} address displacement exceeds i64"),
        )
    })?;

    let (minimum_offset, maximum_offset) = match strategy {
        VectorMemoryStrategy::Index(crate::VectorIndexPattern::SingleElementZero)
        | VectorMemoryStrategy::Stride(crate::VectorStridePattern::SingleElementZero) => (0, 0),
        VectorMemoryStrategy::Index(
            crate::VectorIndexPattern::ElementStride
            | crate::VectorIndexPattern::ReverseElementStride,
        )
        | VectorMemoryStrategy::Stride(crate::VectorStridePattern::PositiveElementStride) => {
            (0, maximum_displacement)
        }
        VectorMemoryStrategy::Stride(crate::VectorStridePattern::NegativeElementStride) => {
            (-maximum_displacement, 0)
        }
        VectorMemoryStrategy::None => unreachable!("handled above"),
    };
    Ok(VectorMemoryOffsetPlan {
        access_bytes,
        minimum_offset,
        maximum_offset,
        alignment,
    })
}

fn vector_memory_footprint(
    name: &str,
    context: VectorSequenceContext,
    config: &RandomConfig,
) -> Result<(u64, u64), RandomGenerationError> {
    let whole_count = vector_whole_register_count(name);
    if let Some(count) = whole_count {
        let bytes = u64::from(config.vector_execution_config.vlen_bits / 8)
            .checked_mul(u64::from(count))
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "vector memory sequence",
                    "whole-register memory footprint overflowed",
                )
            })?;
        return Ok((bytes, 8));
    }
    if matches!(name, "vlm.v" | "vsm.v") {
        return Ok((u64::from(context.vl).div_ceil(8), 1));
    }

    let element_bits = vector_memory_element_bits(name, context.vtype.sew_bits());
    let element_bytes = u64::from(element_bits / 8).max(1);
    let fields = u64::from(vector_segment_field_count(name).unwrap_or(1));
    let repeated = if vector_memory_is_indexed(name) || vector_memory_is_strided(name) {
        1
    } else {
        u64::from(context.vl)
    };
    let bytes = fields
        .checked_mul(element_bytes)
        .and_then(|value| value.checked_mul(repeated))
        .ok_or_else(|| {
            RandomGenerationError::new("vector memory sequence", "memory footprint overflowed")
        })?;
    Ok((bytes.max(1), element_bytes.min(8)))
}

fn vector_safe_base_address<R: rand::Rng>(
    footprint: u64,
    alignment: u64,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<XLenAddress, RandomGenerationError> {
    let (minimum, maximum) = config.memory_access_config.memory_base_address_range;
    if minimum > maximum {
        return Err(RandomGenerationError::new(
            "vector memory sequence",
            format!("invalid memory range {minimum:#x}..={maximum:#x}"),
        ));
    }
    let last = maximum
        .checked_sub(footprint.saturating_sub(1))
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector memory sequence",
                format!(
                    "memory range {minimum:#x}..={maximum:#x} is smaller than {footprint}-byte vector footprint"
                ),
            )
        })?;
    let first = minimum
        .div_ceil(alignment)
        .checked_mul(alignment)
        .ok_or_else(|| {
            RandomGenerationError::new("vector memory sequence", "aligned base overflowed")
        })?;
    let last = (last / alignment) * alignment;
    if first > last {
        return Err(RandomGenerationError::new(
            "vector memory sequence",
            format!(
                "memory range {minimum:#x}..={maximum:#x} contains no {alignment}-byte aligned base for a {footprint}-byte vector footprint"
            ),
        ));
    }
    let slots = (last - first) / alignment;
    let address = if crate::should_prefer_edge_case(rng, config, first != last) {
        let mut candidates = vec![first, last];
        let search_last = last.saturating_add(footprint.saturating_sub(1));
        for boundary_size in [64u64, 4096, 2 * 1024 * 1024] {
            let first_boundary = first.div_ceil(boundary_size).saturating_mul(boundary_size);
            let last_boundary = (search_last / boundary_size).saturating_mul(boundary_size);
            if first_boundary > search_last
                || last_boundary < first
                || first_boundary > last_boundary
            {
                continue;
            }
            let boundary_slots = (last_boundary - first_boundary) / boundary_size;
            let random_boundary = first_boundary.saturating_add(
                rng.random_range(0..=boundary_slots)
                    .saturating_mul(boundary_size),
            );
            for boundary in [first_boundary, last_boundary, random_boundary] {
                let mut raw_candidates = vec![boundary];
                if let Some(value) = boundary.checked_sub(footprint) {
                    // The final byte is immediately before the boundary.
                    raw_candidates.push(value);
                }
                if footprint > alignment
                    && let Some(value) = boundary.checked_sub(alignment)
                {
                    // The footprint crosses the boundary while remaining in
                    // the caller-provided mapped range.
                    raw_candidates.push(value);
                }
                if let Some(value) = boundary.checked_add(alignment) {
                    raw_candidates.push(value);
                }
                for raw in raw_candidates {
                    for aligned in [
                        (raw / alignment).saturating_mul(alignment),
                        raw.div_ceil(alignment).saturating_mul(alignment),
                    ] {
                        if aligned >= first && aligned <= last {
                            candidates.push(aligned);
                        }
                    }
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates[crate::choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "vector-memory-boundary-address",
        )]
    } else {
        first + rng.random_range(0..=slots) * alignment
    };
    XLenAddress::from_u64_for(config.isa_profile, address)
}

fn vector_safe_base_address_for_offsets<R: rand::Rng>(
    plan: VectorMemoryOffsetPlan,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<XLenAddress, RandomGenerationError> {
    let displacement_span = plan
        .maximum_offset
        .checked_sub(plan.minimum_offset)
        .and_then(|value| u64::try_from(value).ok())
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector memory sequence",
                "invalid signed vector memory displacement range",
            )
        })?;
    let footprint = displacement_span
        .checked_add(plan.access_bytes)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector memory sequence",
                "vector memory footprint overflowed",
            )
        })?;
    let lowest_address = vector_safe_base_address(footprint, plan.alignment, rng, config)?.as_u64();
    let base = if plan.minimum_offset < 0 {
        lowest_address
            .checked_add(plan.minimum_offset.unsigned_abs())
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "vector memory sequence",
                    "negative-stride base address overflowed",
                )
            })?
    } else {
        lowest_address
            .checked_sub(plan.minimum_offset as u64)
            .ok_or_else(|| {
                RandomGenerationError::new(
                    "vector memory sequence",
                    "positive-offset base address underflowed",
                )
            })?
    };
    XLenAddress::from_u64_for(config.isa_profile, base)
}

fn assign_nonzero_integer_operand<T, R>(
    main_instruction: &mut T,
    operand_name: &'static str,
    excluded: &[u8],
    rng: &mut R,
    config: &RandomConfig,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .filter(|number| !excluded.contains(number))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "vector configuration sequence",
            format!(
                "integer register segments {:?} contain no nonzero register for {operand_name} outside {excluded:?}",
                segments.as_slice()
            ),
        ));
    }
    let number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "vector-integer-helper-register",
    )];
    main_instruction
        .set_register_operand(
            operand_name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "vector configuration sequence",
                format!("failed to assign {operand_name}=x{number}: {error}"),
            )
        })?;
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "vector configuration sequence",
            format!("invalid helper x{number}: {error}"),
        )
    })
}

fn vector_instruction_reads_vxrm(name: &str) -> bool {
    [
        "vaadd", "vaaddu", "vasub", "vasubu", "vnclip", "vnclipu", "vsmul", "vssra", "vssrl",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

fn vector_instruction_sets_vxsat(name: &str) -> bool {
    [
        "vnclip", "vnclipu", "vsadd", "vsaddu", "vsmul", "vssub", "vssubu",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

fn vector_instruction_requires_zero_vstart(name: &str) -> bool {
    vector_instruction_is_crypto(name)
        || vector_instruction_is_reduction(name)
        || matches!(
            name,
            "vcompress.vm"
                | "vcpop.m"
                | "vfirst.m"
                | "viota.m"
                | "vmsbf.m"
                | "vmsif.m"
                | "vmsof.m"
                | "vmv.x.s"
                | "vmv.s.x"
                | "vfmv.f.s"
                | "vfmv.s.f"
        )
}

fn choose_vector_state_index<R: rand::Rng>(
    candidate_count: usize,
    rng: &mut R,
    config: &RandomConfig,
) -> usize {
    crate::choose_generation_candidate_index(rng, config, candidate_count, "vector-state-candidate")
}

fn vector_vstart_value<R: rand::Rng>(
    name: &str,
    vl: u32,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<u32, RandomGenerationError> {
    use crate::VectorStartStrategy;

    let strategies = &config.vector_execution_config.vstart_strategies;
    if strategies.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires vector_execution_config.vstart_strategies to explicitly describe restart positions"
            ),
        ));
    }
    let requires_zero = vector_instruction_requires_zero_vstart(name);
    let candidates = strategies
        .iter()
        .filter_map(|strategy| match strategy {
            VectorStartStrategy::Zero => Some(0),
            VectorStartStrategy::FirstNonzero if !requires_zero && vl > 1 => Some(1),
            VectorStartStrategy::MiddleActive if !requires_zero && vl > 1 => Some(vl / 2),
            VectorStartStrategy::LastActive if !requires_zero && vl > 1 => Some(vl - 1),
            VectorStartStrategy::FirstNonzero
            | VectorStartStrategy::MiddleActive
            | VectorStartStrategy::LastActive => None,
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} has no legal configured vstart for VL={vl}; zero_required={requires_zero}, strategies={strategies:?}"
            ),
        ));
    }
    Ok(candidates[choose_vector_state_index(candidates.len(), rng, config)])
}

fn configured_vxrm_value<R: rand::Rng>(
    name: &str,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<u8, RandomGenerationError> {
    let values = &config.vector_execution_config.vxrm_values;
    if values.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!("{name} reads vxrm but vector_execution_config.vxrm_values is empty"),
        ));
    }
    Ok(values[choose_vector_state_index(values.len(), rng, config)])
}

fn configured_vxsat_value<R: rand::Rng>(
    name: &str,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<bool, RandomGenerationError> {
    let values = &config.vector_execution_config.vxsat_values;
    if values.is_empty() {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!("{name} can set vxsat but vector_execution_config.vxsat_values is empty"),
        ));
    }
    Ok(values[choose_vector_state_index(values.len(), rng, config)])
}

fn vector_vxsat_readback<T>(
    main_instruction: &T,
    config: &RandomConfig,
) -> Result<T, RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess + AsmDecodeWithContext,
{
    let number = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        "vector saturation readback",
        "vxsat readback",
    )?[0]
        .physical_index();
    decode_sequence_instruction(&format!("csrrs x{number}, vxsat, x0"), config)
}

fn vector_setup_scratch_register<T>(
    main_instruction: &T,
    purpose: &str,
    config: &RandomConfig,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    Ok(lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        "vector memory sequence",
        purpose,
    )?[0])
}

fn append_vector_index_setup<T>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    name: &str,
    context: VectorSequenceContext,
    pattern: crate::VectorIndexPattern,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess + AsmDecodeWithContext,
{
    let index = main_instruction
        .register_operands()
        .into_iter()
        .find(|operand| operand.name == "vs2" && operand.register.bank == RegisterBank::Vector)
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector memory sequence",
                format!("indexed instruction {name} has no vector vs2 operand"),
            )
        })?;
    let index_eew = vector_index_element_bits(name).ok_or_else(|| {
        RandomGenerationError::new(
            "vector memory sequence",
            format!("indexed instruction {name} has no encoded index EEW"),
        )
    })?;
    let index_lmul = VectorEmul::from_lmul(context.vtype.lmul())
        .scaled(u32::from(index_eew), u32::from(context.vtype.sew_bits()))
        .as_lmul()
        .ok_or_else(|| {
            RandomGenerationError::new(
                "vector memory sequence",
                format!(
                    "{name} has no encodable index LMUL for index EEW={index_eew}, SEW={}, LMUL={}",
                    context.vtype.sew_bits(),
                    context.vtype.lmul().mnemonic()
                ),
            )
        })?;
    let index_vtype = VectorTypeImmediate::from_fields(index_eew, index_lmul, false, false)
        .map_err(|error| RandomGenerationError::new("vector memory sequence", error))?;
    pre_instructions.push(decode_sequence_instruction(
        &format!("vsetivli x0, {}, {}", context.vl, index_vtype.encode_asm()),
        config,
    )?);

    match pattern {
        crate::VectorIndexPattern::SingleElementZero => {
            pre_instructions.push(decode_sequence_instruction(
                &format!("vmv.v.i {}, 0", index.register),
                config,
            )?);
        }
        crate::VectorIndexPattern::ElementStride
        | crate::VectorIndexPattern::ReverseElementStride => {
            pre_instructions.push(decode_sequence_instruction(
                &format!("vid.v {}", index.register),
                config,
            )?);
            let scratch = vector_setup_scratch_register(main_instruction, "index setup", config)?;
            if pattern == crate::VectorIndexPattern::ReverseElementStride {
                pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                    rd: scratch,
                    immediate: XLenImmediate::from_unsigned_bits_for(
                        config.isa_profile,
                        u64::from(context.vl - 1),
                    ),
                    purpose: LoadImmediatePurpose::Generic,
                }));
                pre_instructions.push(decode_sequence_instruction(
                    &format!(
                        "vrsub.vx {}, {}, {}",
                        index.register,
                        index.register,
                        scratch.encode_asm()
                    ),
                    config,
                )?);
            }
            let element_span = vector_memory_element_span(name, context);
            if element_span > 1 {
                pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                    rd: scratch,
                    immediate: XLenImmediate::from_unsigned_bits_for(
                        config.isa_profile,
                        element_span,
                    ),
                    purpose: LoadImmediatePurpose::Generic,
                }));
                pre_instructions.push(decode_sequence_instruction(
                    &format!(
                        "vmul.vx {}, {}, {}",
                        index.register,
                        index.register,
                        scratch.encode_asm()
                    ),
                    config,
                )?);
            }
        }
    }

    pre_instructions.push(decode_sequence_instruction(
        &format!(
            "vsetivli x0, {}, {}",
            context.vl,
            context.vtype.encode_asm()
        ),
        config,
    )?);
    Ok(())
}

fn append_vector_stride_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    name: &str,
    context: VectorSequenceContext,
    pattern: crate::VectorStridePattern,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: InstructionSequenceHints + From<PseudoInstruction> + RuntimeOperandAccess,
    R: rand::Rng,
{
    let element_span = i64::try_from(vector_memory_element_span(name, context))
        .expect("vector element span fits i64");
    let stride = match pattern {
        crate::VectorStridePattern::SingleElementZero => 0,
        crate::VectorStridePattern::PositiveElementStride => element_span,
        crate::VectorStridePattern::NegativeElementStride => -element_span,
    };
    let excluded = main_instruction
        .sequence_memory_base_registers()
        .into_iter()
        .map(|register| ValidatedValue::get(&register))
        .collect::<Vec<_>>();
    let rd = if stride == 0 && config.integer_register_is_comparable(0) {
        main_instruction
            .set_register_operand(
                "xs2",
                RuntimeRegisterAssignment {
                    bank: RegisterBank::Integer,
                    number: 0,
                    numbering: RegisterNumbering::Physical,
                },
            )
            .map_err(|error| {
                RandomGenerationError::new(
                    "vector memory sequence",
                    format!("failed to assign {name}.xs2=x0: {error}"),
                )
            })?;
        IntegerRegister::new(0).expect("x0 is valid")
    } else {
        assign_nonzero_integer_operand(main_instruction, "xs2", &excluded, rng, config)?
    };
    if ValidatedValue::get(&rd) != 0 {
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd,
            immediate: XLenImmediate::from_i64_for(config.isa_profile, stride).map_err(
                |error| {
                    RandomGenerationError::new(
                        "vector memory sequence",
                        format!("{name} stride {stride} does not fit XLEN: {error}"),
                    )
                },
            )?,
            purpose: LoadImmediatePurpose::Generic,
        }));
    }
    Ok(())
}

fn append_vector_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: InstructionSequenceHints
        + From<PseudoInstruction>
        + RuntimeOperandAccess
        + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(name) = main_instruction.sequence_vector_instruction_name() else {
        return Ok(Vec::new());
    };
    if !config.vector_execution_config.state_enabled {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires vector_execution_config.state_enabled=true; vector ISA selection alone is not a runtime state contract"
            ),
        ));
    }
    let is_float = vector_instruction_is_float(name);
    if is_float && !config.csr_execution_config.floating_state_enabled {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} requires csr_execution_config.floating_state_enabled=true; vector state alone does not enable the floating-point register file"
            ),
        ));
    }
    if is_float
        && config
            .floating_point_execution_config
            .dynamic_rounding_modes
            .is_empty()
    {
        return Err(RandomGenerationError::new(
            "vector instruction sequence",
            format!(
                "{name} implicitly reads frm and requires a nonempty floating_point_execution_config.dynamic_rounding_modes contract"
            ),
        ));
    }

    if name == "vsetivli" {
        // Its structured VectorTypeImmediate field already validated the
        // explicit VLEN/ELEN/SEW/LMUL contract during main-instruction randomization.
        return Ok(Vec::new());
    }
    if name == "vsetvli" {
        let xs1 = assign_nonzero_integer_operand(main_instruction, "xs1", &[], rng, config)?;
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: xs1,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 1),
            purpose: LoadImmediatePurpose::Generic,
        }));
        return Ok(Vec::new());
    }
    if name == "vsetvl" {
        let context = vector_context_for_instruction(
            name,
            &[],
            VectorMemoryStrategy::None,
            false,
            rng,
            config,
        )?;
        let xs1 = assign_nonzero_integer_operand(main_instruction, "xs1", &[], rng, config)?;
        let xs2 = assign_nonzero_integer_operand(
            main_instruction,
            "xs2",
            &[ValidatedValue::get(&xs1)],
            rng,
            config,
        )?;
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: xs1,
            immediate: XLenImmediate::from_unsigned_bits_for(
                config.isa_profile,
                u64::from(context.vl),
            ),
            purpose: LoadImmediatePurpose::Generic,
        }));
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: xs2,
            immediate: XLenImmediate::from_unsigned_bits_for(
                config.isa_profile,
                u64::from(context.vtype.get()),
            ),
            purpose: LoadImmediatePurpose::Generic,
        }));
        return Ok(Vec::new());
    }

    let vector_operand_names = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Vector)
        .map(|operand| operand.name)
        .collect::<Vec<_>>();
    let masked = vector_probability(
        rng,
        config.vector_execution_config.masked_operation_probability,
    );
    let mask_field_present = main_instruction
        .sequence_set_vector_masked(masked)
        .is_some();
    let uses_implicit_v0 = main_instruction.sequence_uses_implicit_vector_mask_register();
    let uses_source_mask = (masked && mask_field_present) || uses_implicit_v0;
    let memory_strategy = select_vector_memory_strategy(name, rng, config)?;
    let context = vector_context_for_instruction(
        name,
        &vector_operand_names,
        memory_strategy,
        uses_source_mask,
        rng,
        config,
    )?;
    allocate_vector_register_groups(
        main_instruction,
        name,
        context,
        uses_source_mask,
        rng,
        config,
    )?;
    // Stage ordinary vector storage before indexed offsets. A legal
    // source/source relationship can make an indexed-store data group share
    // physical registers with its index group; installing the semantic index
    // pattern last preserves both the requested alias and a safe address set.
    append_vector_operand_setup(
        pre_instructions,
        main_instruction,
        name,
        context,
        memory_strategy,
        rng,
        config,
    )?;
    match memory_strategy {
        VectorMemoryStrategy::Index(pattern) => append_vector_index_setup(
            pre_instructions,
            main_instruction,
            name,
            context,
            pattern,
            config,
        )?,
        VectorMemoryStrategy::None | VectorMemoryStrategy::Stride(_) => {
            pre_instructions.push(decode_sequence_instruction(
                &format!(
                    "vsetivli x0, {}, {}",
                    context.vl,
                    context.vtype.encode_asm()
                ),
                config,
            )?);
        }
    }
    if (masked && mask_field_present) || uses_implicit_v0 {
        for initialization in vector_mask_initialization(name, context, rng, config)? {
            pre_instructions.push(decode_sequence_instruction(&initialization, config)?);
        }
    }

    let floating_sources = collect_scalar_floating_sources(
        main_instruction,
        Some(context.vtype.sew_bits()),
        "vector floating source sequence",
    )?;
    append_scalar_floating_source_setup(
        pre_instructions,
        main_instruction,
        floating_sources,
        rng,
        config,
        "vector floating source sequence",
    )?;

    if let VectorMemoryStrategy::Stride(pattern) = memory_strategy {
        append_vector_stride_setup(
            pre_instructions,
            main_instruction,
            name,
            context,
            pattern,
            rng,
            config,
        )?;
    }

    let mut vector_memory_bases = main_instruction.sequence_memory_base_registers();
    for memory in main_instruction.memory_operands() {
        if let Some(base) = memory.base_register
            && base.register.bank == RegisterBank::Integer
            && let Ok(register) = IntegerRegister::new(base.register.physical_number)
            && !vector_memory_bases
                .iter()
                .any(|existing| ValidatedValue::get(existing) == ValidatedValue::get(&register))
        {
            vector_memory_bases.push(register);
        }
    }
    if !vector_memory_bases.is_empty() {
        let plan = vector_memory_offset_plan(name, context, memory_strategy, config)?;
        let address = vector_safe_base_address_for_offsets(plan, rng, config)?;
        for rd in vector_memory_bases {
            if ValidatedValue::get(&rd) != 0 {
                pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                    rd,
                    immediate: XLenImmediate::from_address(address),
                    purpose: LoadImmediatePurpose::BaseAddress,
                }));
            }
        }
    }

    if vector_instruction_reads_vxrm(name) {
        let vxrm = configured_vxrm_value(name, rng, config)?;
        pre_instructions.push(decode_sequence_instruction(
            &format!("csrrwi x0, vxrm, {vxrm}"),
            config,
        )?);
    }
    let sets_vxsat = vector_instruction_sets_vxsat(name);
    if sets_vxsat {
        let vxsat = u8::from(configured_vxsat_value(name, rng, config)?);
        pre_instructions.push(decode_sequence_instruction(
            &format!("csrrwi x0, vxsat, {vxsat}"),
            config,
        )?);
    }

    // VSET* and every helper vector instruction above reset vstart to zero on
    // successful completion. Write the requested restart position after the
    // last vector helper so it applies only to the generated main instruction
    // and cannot truncate mask or indexed-offset initialization. A following
    // scalar CSR helper may select frm without changing vstart.
    let vstart = vector_vstart_value(name, context.vl, rng, config)?;
    pre_instructions.push(decode_sequence_instruction(
        &format!("csrrwi x0, vstart, {vstart}"),
        config,
    )?);

    let mut post_instructions = if is_float {
        append_dynamic_floating_rounding_setup(
            pre_instructions,
            main_instruction,
            rng,
            config,
            &config
                .floating_point_execution_config
                .dynamic_rounding_modes,
            "vector floating-point sequence",
            name,
        )?
    } else {
        Vec::new()
    };
    if sets_vxsat && config.vector_execution_config.append_vxsat_readback {
        post_instructions.push(vector_vxsat_readback(main_instruction, config)?);
    }
    Ok(post_instructions)
}

fn assign_indirect_control_flow_register<T>(
    main_instruction: &mut T,
    operand_name: &'static str,
    number: u8,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    main_instruction
        .set_register_operand(
            operand_name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "indirect control-flow sequence",
                format!("failed to assign {operand_name}=x{number}: {error}"),
            )
        })?;
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "indirect control-flow sequence",
            format!("invalid indirect-jump register x{number}: {error}"),
        )
    })
}

fn indirect_jump_scenario_is_compatible(
    operation: IndirectControlFlowSequenceOperation,
    scenario: IndirectJumpRegisterScenario,
) -> bool {
    match operation {
        IndirectControlFlowSequenceOperation::Jalr => true,
        IndirectControlFlowSequenceOperation::CompressedJumpRegister => matches!(
            scenario,
            IndirectJumpRegisterScenario::DiscardLinkDistinctTarget
        ),
        IndirectControlFlowSequenceOperation::CompressedJumpAndLinkRegister => matches!(
            scenario,
            IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget
                | IndirectJumpRegisterScenario::LinkAliasesTarget
        ),
    }
}

fn indirect_jump_register_pairs(
    setup: IndirectControlFlowSequenceSetup,
    scenario: IndirectJumpRegisterScenario,
    config: &RandomConfig,
    uses_local_label_target: bool,
) -> Vec<(u8, u8)> {
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let ordinary_register_is_available =
        |number: u8, operand_name: Option<&'static str>, fixed: u8| {
            operand_name
                .map(|_| segments.contains(number) && config.integer_register_is_comparable(number))
                .unwrap_or(number == fixed)
        };
    let target_fixed = ValidatedValue::get(&setup.target_register);
    let link_fixed = ValidatedValue::get(&setup.link_register);
    let mut pairs = Vec::new();

    for target in 1..=31 {
        for link in 0..=31 {
            let relationship_matches = match scenario {
                IndirectJumpRegisterScenario::DiscardLinkDistinctTarget => link == 0,
                IndirectJumpRegisterScenario::ReturnAddressLinkDistinctTarget => {
                    link == 1 && target != link
                }
                IndirectJumpRegisterScenario::AlternateLinkDistinctTarget => {
                    link > 1 && target != link
                }
                IndirectJumpRegisterScenario::LinkAliasesTarget => target == link,
            };
            let named_link_is_available = setup
                .link_operand_name
                .map(|_| {
                    link <= 1
                        || config
                            .register_operand_config
                            .integer_register_is_record_only(link)
                })
                .unwrap_or(link == link_fixed);
            let named_alias_target_is_available = scenario
                == IndirectJumpRegisterScenario::LinkAliasesTarget
                && ((!uses_local_label_target && target == 1)
                    || (setup.link_operand_name.is_none() && target == 1)
                    || config
                        .register_operand_config
                        .integer_register_is_record_only(target))
                && setup.target_operand_name.is_some();
            let named_local_target_is_available = uses_local_label_target
                && config
                    .register_operand_config
                    .integer_register_is_record_only(target)
                && setup.target_operand_name.is_some();
            if relationship_matches
                && (named_alias_target_is_available
                    || named_local_target_is_available
                    || (!uses_local_label_target
                        && ordinary_register_is_available(
                            target,
                            setup.target_operand_name,
                            target_fixed,
                        )))
                && named_link_is_available
            {
                pairs.push((target, link));
            }
        }
    }
    pairs
}

fn append_indirect_control_flow_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    setup: Option<IndirectControlFlowSequenceSetup>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(Option<String>, Vec<T>), RandomGenerationError>
where
    T: From<PseudoInstruction> + RuntimeOperandAccess + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(setup) = setup else {
        return Ok((None, Vec::new()));
    };
    let semantic_contract_is_valid = match setup.operation {
        IndirectControlFlowSequenceOperation::Jalr => {
            setup.target_operand_name.is_some() && setup.link_operand_name.is_some()
        }
        IndirectControlFlowSequenceOperation::CompressedJumpRegister => {
            setup.target_operand_name.is_some()
                && setup.link_operand_name.is_none()
                && ValidatedValue::get(&setup.link_register) == 0
        }
        IndirectControlFlowSequenceOperation::CompressedJumpAndLinkRegister => {
            setup.target_operand_name.is_some()
                && setup.link_operand_name.is_none()
                && ValidatedValue::get(&setup.link_register) == 1
        }
    };
    if !semantic_contract_is_valid {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} has inconsistent structured target/link metadata",
                setup.operation.mnemonic()
            ),
        ));
    }

    let normal_control_flow_scenarios = &config
        .control_flow_execution_config
        .indirect_jump_control_flow_scenarios;
    let fault_scenarios = &config.instruction_fetch_fault_config.scenarios;
    if !fault_scenarios.is_empty() && !normal_control_flow_scenarios.is_empty() {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            "normal indirect-jump capsules and intentional instruction-fetch-fault capsules are mutually exclusive",
        ));
    }
    if fault_scenarios.is_empty() && normal_control_flow_scenarios.is_empty() {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} requires either a nonempty normal indirect-jump topology domain or an explicit instruction-fetch-fault scenario",
                setup.operation.mnemonic()
            ),
        ));
    }
    let uses_local_label_target = fault_scenarios.is_empty();

    let scenarios = &config
        .control_flow_execution_config
        .indirect_jump_register_scenarios;
    if scenarios.is_empty() {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} requires a nonempty control_flow_execution_config.indirect_jump_register_scenarios contract",
                setup.operation.mnemonic()
            ),
        ));
    }

    let feasible = scenarios
        .iter()
        .copied()
        .filter(|scenario| indirect_jump_scenario_is_compatible(setup.operation, *scenario))
        .filter_map(|scenario| {
            let pairs =
                indirect_jump_register_pairs(setup, scenario, config, uses_local_label_target);
            (!pairs.is_empty()).then_some((scenario, pairs))
        })
        .collect::<Vec<_>>();
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} cannot realize any configured indirect-jump scenario {:?} inside integer register domain {:?}",
                setup.operation.mnemonic(),
                scenarios,
                segments.as_slice()
            ),
        ));
    }

    let (_, pairs) = &feasible[crate::choose_generation_candidate_index(
        rng,
        config,
        feasible.len(),
        "indirect-jump-feasible-case",
    )];
    let (target_number, link_number) = pairs[crate::choose_generation_candidate_index(
        rng,
        config,
        pairs.len(),
        "indirect-jump-register-pair",
    )];
    let target_register = if let Some(operand_name) = setup.target_operand_name {
        assign_indirect_control_flow_register(main_instruction, operand_name, target_number)?
    } else {
        setup.target_register
    };
    if let Some(operand_name) = setup.link_operand_name {
        assign_indirect_control_flow_register(main_instruction, operand_name, link_number)?;
    }

    if fault_scenarios.is_empty() {
        let control_flow_scenario = normal_control_flow_scenarios
            [crate::choose_generation_candidate_index(
                rng,
                config,
                normal_control_flow_scenarios.len(),
                "indirect-jump-control-flow-scenario",
            )];
        match control_flow_scenario {
            IndirectJumpControlFlowScenario::LocalContinuation
            | IndirectJumpControlFlowScenario::LocalContinuationWithClearedLowBit => {
                let label = format!(".Lriscv_indirect_{:016x}", rng.random::<u64>());
                pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                    rd: target_register,
                    label: label.clone(),
                }));
                if control_flow_scenario
                    == IndirectJumpControlFlowScenario::LocalContinuationWithClearedLowBit
                {
                    let ctx = match config.isa_profile.xlen {
                        XLen::X32 => IsaDecodeContext::RV32,
                        XLen::X64 => IsaDecodeContext::RV64,
                    };
                    let add_one = format!(
                        "addi {}, {}, 1",
                        target_register.encode_asm(),
                        target_register.encode_asm()
                    );
                    pre_instructions.push(
                        T::decode_asm_with_context(&add_one, ctx).map_err(|error| {
                            RandomGenerationError::new(
                                "indirect control-flow sequence",
                                format!(
                                    "failed to build local bit-zero-clearing helper `{add_one}`: {error}"
                                ),
                            )
                        })?,
                    );
                }
                return Ok((Some(label), Vec::new()));
            }
            IndirectJumpControlFlowScenario::LocalBackwardTrampoline => {
                let suffix = rng.random::<u64>();
                let backward_label = format!(".Lriscv_indirect_back_{suffix:016x}");
                let main_label = format!(".Lriscv_indirect_main_{suffix:016x}");
                let continuation_label = format!(".Lriscv_indirect_continue_{suffix:016x}");
                let compressed = matches!(
                    setup.operation,
                    IndirectControlFlowSequenceOperation::CompressedJumpRegister
                        | IndirectControlFlowSequenceOperation::CompressedJumpAndLinkRegister
                );
                pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                    rd: target_register,
                    label: backward_label.clone(),
                }));
                pre_instructions.push(T::from(PseudoInstruction::OptionPush));
                pre_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
                pre_instructions.push(T::from(PseudoInstruction::Jump {
                    label: main_label.clone(),
                }));
                pre_instructions.push(T::from(PseudoInstruction::Label {
                    name: backward_label,
                }));
                pre_instructions.push(T::from(PseudoInstruction::Jump {
                    label: continuation_label.clone(),
                }));
                pre_instructions.push(T::from(PseudoInstruction::Label { name: main_label }));
                if compressed {
                    pre_instructions.push(T::from(PseudoInstruction::OptionRvc));
                }
                let mut post_instructions = Vec::new();
                if compressed {
                    post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
                }
                post_instructions.push(T::from(PseudoInstruction::Nop));
                post_instructions.push(T::from(PseudoInstruction::Label {
                    name: continuation_label,
                }));
                post_instructions.push(T::from(PseudoInstruction::OptionPop));
                return Ok((None, post_instructions));
            }
        }
    }

    let fault_scenario = fault_scenarios[crate::choose_generation_candidate_index(
        rng,
        config,
        fault_scenarios.len(),
        "intentional-instruction-fetch-fault-scenario",
    )];
    if fault_scenario
        != crate::IntentionalInstructionFetchFaultScenario::InstructionAccessFaultAndResume
    {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            "unsupported intentional instruction-fetch-fault scenario",
        ));
    }
    let fault = &config.instruction_fetch_fault_config;
    if !fault.machine_mode_csr_access {
        return Err(RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} InstructionAccessFaultAndResume requires instruction_fetch_fault_config.machine_mode_csr_access=true",
                setup.operation.mnemonic()
            ),
        ));
    }
    let target_address = fault.inaccessible_target_address.ok_or_else(|| {
        RandomGenerationError::new(
            "indirect control-flow sequence",
            format!(
                "{} InstructionAccessFaultAndResume requires instruction_fetch_fault_config.inaccessible_target_address",
                setup.operation.mnemonic()
            ),
        )
    })?;
    let saved_scratch = lease_record_only_integer_registers_for_instruction(
        main_instruction,
        config,
        6,
        "indirect control-flow sequence",
        "intentional instruction-fetch-fault ambient-state capsule",
    )?;
    let saved_mstatus = saved_scratch[0];
    let saved_mtvec = saved_scratch[1];
    let saved_mepc = saved_scratch[2];
    let saved_mcause = saved_scratch[3];
    let saved_mtval = saved_scratch[4];
    let record_only_address = saved_scratch[5];
    let semantic_scratch = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        2,
        "indirect control-flow sequence",
        "intentional instruction-fetch-fault semantic capsule",
    )?;
    let cause = semantic_scratch[0];
    let temporary = semantic_scratch[1];
    let compressed = matches!(
        setup.operation,
        IndirectControlFlowSequenceOperation::CompressedJumpRegister
            | IndirectControlFlowSequenceOperation::CompressedJumpAndLinkRegister
    );
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "indirect control-flow sequence",
                format!("failed to build instruction-access-fault helper `{asm}`: {error}"),
            )
        })
    };
    let suffix = rng.random::<u64>();
    let main_label = format!(".Lriscv_fetch_fault_main_{suffix:016x}");
    let handler_label = format!(".Lriscv_fetch_fault_handler_{suffix:016x}");
    let handler_resume_label = format!(".Lriscv_fetch_fault_handler_resume_{suffix:016x}");
    let delegate_label = format!(".Lriscv_fetch_fault_delegate_{suffix:016x}");
    let continuation_label = format!(".Lriscv_fetch_fault_continue_{suffix:016x}");

    pre_instructions.push(T::from(PseudoInstruction::OptionPush));
    pre_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
    pre_instructions.push(decode(&format!(
        "csrrci {}, mstatus, 8",
        saved_mstatus.encode_asm()
    ))?);
    for (csr, destination) in [
        ("mtvec", saved_mtvec),
        ("mepc", saved_mepc),
        ("mcause", saved_mcause),
        ("mtval", saved_mtval),
    ] {
        pre_instructions.push(decode(&format!(
            "csrrs {}, {csr}, x0",
            destination.encode_asm()
        ))?);
    }
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: record_only_address,
        label: handler_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mtvec, {}",
        record_only_address.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: target_register,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, target_address),
        purpose: LoadImmediatePurpose::Generic,
    }));
    pre_instructions.push(T::from(PseudoInstruction::Jump {
        label: main_label.clone(),
    }));
    pre_instructions.push(T::from(PseudoInstruction::Align { bytes: 4 }));
    pre_instructions.push(T::from(PseudoInstruction::Label {
        name: handler_label,
    }));
    pre_instructions.push(decode(&format!(
        "csrrs {}, mcause, x0",
        cause.encode_asm()
    ))?);
    pre_instructions.push(decode(&format!(
        "addi {}, {}, -1",
        temporary.encode_asm(),
        cause.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::BranchNotZero {
        rs: temporary,
        label: delegate_label.clone(),
    }));
    pre_instructions.push(T::from(PseudoInstruction::Label {
        name: handler_resume_label,
    }));
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: record_only_address,
        label: continuation_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mepc, {}",
        record_only_address.encode_asm()
    ))?);
    pre_instructions.push(decode("mret")?);
    pre_instructions.push(T::from(PseudoInstruction::Label {
        name: delegate_label,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mtvec, {}",
        saved_mtvec.encode_asm()
    ))?);
    pre_instructions.push(decode(&format!(
        "andi {}, {}, -4",
        temporary.encode_asm(),
        saved_mtvec.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::JumpRegister { rs: temporary }));
    if compressed {
        pre_instructions.push(T::from(PseudoInstruction::OptionRvc));
    }
    pre_instructions.push(T::from(PseudoInstruction::Label { name: main_label }));

    let mut post_instructions = Vec::new();
    if compressed {
        post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
    }
    post_instructions.push(T::from(PseudoInstruction::Nop));
    post_instructions.push(T::from(PseudoInstruction::Jump {
        label: continuation_label.clone(),
    }));
    post_instructions.push(T::from(PseudoInstruction::Label {
        name: continuation_label,
    }));
    for (csr, source) in [
        ("mtval", saved_mtval),
        ("mcause", saved_mcause),
        ("mepc", saved_mepc),
        ("mtvec", saved_mtvec),
        ("mstatus", saved_mstatus),
    ] {
        post_instructions.push(decode(&format!(
            "csrrw x0, {csr}, {}",
            source.encode_asm()
        ))?);
    }
    post_instructions.push(T::from(PseudoInstruction::OptionPop));
    Ok((None, post_instructions))
}

fn assign_direct_control_flow_register<T>(
    main_instruction: &mut T,
    operand_name: &'static str,
    number: u8,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    main_instruction
        .set_register_operand(
            operand_name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                "direct control-flow sequence",
                format!("failed to assign {operand_name}=x{number}: {error}"),
            )
        })?;
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "direct control-flow sequence",
            format!("invalid branch source x{number}: {error}"),
        )
    })
}

fn select_conditional_branch_loop_counter<R: rand::Rng>(
    mnemonic: &str,
    branch_sources: &[IntegerRegister],
    rng: &mut R,
    config: &RandomConfig,
) -> Result<IntegerRegister, RandomGenerationError> {
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .filter(|number| {
            branch_sources
                .iter()
                .all(|register| register.get() != *number)
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "{mnemonic} backward loop needs one configured nonzero counter register distinct from branch sources {:?}, but segments {:?} provide none",
                branch_sources
                    .iter()
                    .map(|register| register.get())
                    .collect::<Vec<_>>(),
                segments.as_slice(),
            ),
        ));
    }
    let number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "table-jump-scratch-register",
    )];
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "direct control-flow sequence",
            format!("invalid backward-loop counter register x{number}: {error}"),
        )
    })
}

fn conditional_branch_scenario_bits<R: rand::Rng>(
    scenario: ConditionalBranchOperandScenario,
    rng: &mut R,
    xlen: XLen,
) -> (u64, u64, u64) {
    let mask = match xlen {
        XLen::X32 => u64::from(u32::MAX),
        XLen::X64 => u64::MAX,
    };
    let sign_bit = 1u64 << (xlen.bits() - 1);
    let alternating_high = 0xaaaa_aaaa_aaaa_aaaa & mask;
    let alternating_low = 0x5555_5555_5555_5555 & mask;

    match scenario {
        ConditionalBranchOperandScenario::SmallConstants => (0, 1, mask),
        ConditionalBranchOperandScenario::SignedExtremes => (sign_bit, sign_bit - 1, sign_bit),
        ConditionalBranchOperandScenario::UnsignedExtremes => (0, mask, mask),
        ConditionalBranchOperandScenario::AlternatingBits => {
            (alternating_high, alternating_low, alternating_high)
        }
        ConditionalBranchOperandScenario::RandomHighEntropy => {
            let first = rng.random::<u64>() & mask;
            let mut second = rng.random::<u64>() & mask;
            if second == first {
                second = (first ^ 1) & mask;
            }
            let equal_nonzero = (first | sign_bit | 1) & mask;
            (first, second, equal_nonzero)
        }
    }
}

fn conditional_branch_bits_are_less(left: u64, right: u64, signed: bool, xlen: XLen) -> bool {
    if !signed {
        return left < right;
    }
    match xlen {
        XLen::X32 => (left as u32 as i32) < (right as u32 as i32),
        XLen::X64 => (left as i64) < (right as i64),
    }
}

fn conditional_branch_outcome(mnemonic: &str, left: u64, right: Option<u64>, xlen: XLen) -> bool {
    match mnemonic {
        "c.beqz" => left == 0,
        "c.bnez" => left != 0,
        "beq" => left == right.expect("BEQ has two sources"),
        "bne" => left != right.expect("BNE has two sources"),
        "blt" => {
            conditional_branch_bits_are_less(left, right.expect("BLT has two sources"), true, xlen)
        }
        "bge" => {
            !conditional_branch_bits_are_less(left, right.expect("BGE has two sources"), true, xlen)
        }
        "bltu" => conditional_branch_bits_are_less(
            left,
            right.expect("BLTU has two sources"),
            false,
            xlen,
        ),
        "bgeu" => !conditional_branch_bits_are_less(
            left,
            right.expect("BGEU has two sources"),
            false,
            xlen,
        ),
        _ => unreachable!("conditional mnemonic was validated before outcome evaluation"),
    }
}

fn conditional_branch_operand_bits<R: rand::Rng>(
    mnemonic: &str,
    taken: bool,
    scenario: ConditionalBranchOperandScenario,
    rng: &mut R,
    xlen: XLen,
) -> (u64, Option<u64>) {
    let (mut first, mut second, equal_nonzero) =
        conditional_branch_scenario_bits(scenario, rng, xlen);

    match mnemonic {
        "c.beqz" => (if taken { 0 } else { equal_nonzero }, None),
        "c.bnez" => (if taken { equal_nonzero } else { 0 }, None),
        "beq" | "bne" => {
            let wants_equal = if mnemonic == "beq" { taken } else { !taken };
            if wants_equal {
                (equal_nonzero, Some(equal_nonzero))
            } else {
                debug_assert_ne!(first, second);
                (first, Some(second))
            }
        }
        "blt" | "bge" | "bltu" | "bgeu" => {
            let signed = matches!(mnemonic, "blt" | "bge");
            let wants_less = if matches!(mnemonic, "blt" | "bltu") {
                taken
            } else {
                !taken
            };
            if conditional_branch_bits_are_less(first, second, signed, xlen) != wants_less {
                std::mem::swap(&mut first, &mut second);
            }
            debug_assert_eq!(
                conditional_branch_bits_are_less(first, second, signed, xlen),
                wants_less
            );
            (first, Some(second))
        }
        _ => unreachable!("conditional mnemonic was validated before operand construction"),
    }
}

fn direct_jump_link_scenario_is_compatible(
    mnemonic: &str,
    scenario: DirectJumpLinkScenario,
) -> bool {
    match mnemonic {
        "jal" => true,
        "c.j" => matches!(scenario, DirectJumpLinkScenario::DiscardLink),
        "c.jal" => matches!(scenario, DirectJumpLinkScenario::ReturnAddressLink),
        _ => false,
    }
}

fn direct_jump_link_candidates(
    setup: DirectControlFlowSequenceSetup,
    scenario: DirectJumpLinkScenario,
    config: &RandomConfig,
) -> Vec<u8> {
    let record_only_segments = &config
        .register_operand_config
        .record_only_integer_register_number_ranges;
    let alternate_links = record_only_segments
        .numbers()
        .filter(|number| *number >= 2 && *number <= 31)
        .collect::<Vec<_>>();
    let candidates = match scenario {
        DirectJumpLinkScenario::DiscardLink => vec![0],
        DirectJumpLinkScenario::ReturnAddressLink => vec![1],
        DirectJumpLinkScenario::LowestAlternateLink => {
            alternate_links.first().copied().into_iter().collect()
        }
        DirectJumpLinkScenario::HighestAlternateLink => {
            alternate_links.last().copied().into_iter().collect()
        }
        DirectJumpLinkScenario::RandomAlternateLink => alternate_links,
    };
    let fixed = setup.link_register.map(|register| register.get());
    candidates
        .into_iter()
        .filter(|number| {
            setup.link_operand_name.map_or(fixed == Some(*number), |_| {
                matches!(scenario, DirectJumpLinkScenario::DiscardLink) && *number == 0
                    || matches!(scenario, DirectJumpLinkScenario::ReturnAddressLink) && *number == 1
                    || config
                        .register_operand_config
                        .integer_register_is_record_only(*number)
            })
        })
        .collect()
}

fn feasible_direct_jump_links(
    setup: DirectControlFlowSequenceSetup,
    config: &RandomConfig,
    require_nonzero: bool,
) -> Result<Vec<(DirectJumpLinkScenario, Vec<u8>)>, RandomGenerationError> {
    let expected_metadata = match setup.mnemonic {
        "jal" => setup.link_register.is_some() && setup.link_operand_name.is_some(),
        "c.j" => {
            setup
                .link_register
                .is_some_and(|register| register.get() == 0)
                && setup.link_operand_name.is_none()
        }
        "c.jal" => {
            setup
                .link_register
                .is_some_and(|register| register.get() == 1)
                && setup.link_operand_name.is_none()
        }
        _ => false,
    };
    if !expected_metadata {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "{} has inconsistent structured link metadata",
                setup.mnemonic
            ),
        ));
    }

    let scenarios = &config
        .control_flow_execution_config
        .direct_jump_link_scenarios;
    if scenarios.is_empty() {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "{} requires a nonempty control_flow_execution_config.direct_jump_link_scenarios contract",
                setup.mnemonic
            ),
        ));
    }
    Ok(scenarios
        .iter()
        .copied()
        .filter(|scenario| direct_jump_link_scenario_is_compatible(setup.mnemonic, *scenario))
        .filter_map(|scenario| {
            let candidates = direct_jump_link_candidates(setup, scenario, config)
                .into_iter()
                .filter(|number| !require_nonzero || *number != 0)
                .collect::<Vec<_>>();
            (!candidates.is_empty()).then_some((scenario, candidates))
        })
        .collect())
}

fn assign_direct_jump_link<T, R>(
    main_instruction: &mut T,
    setup: DirectControlFlowSequenceSetup,
    rng: &mut R,
    config: &RandomConfig,
    require_nonzero: bool,
) -> Result<IntegerRegister, RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let feasible = feasible_direct_jump_links(setup, config, require_nonzero)?;
    if feasible.is_empty() {
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "{} cannot realize any configured direct-jump link scenario {:?} inside integer register domain {:?}",
                setup.mnemonic,
                config
                    .control_flow_execution_config
                    .direct_jump_link_scenarios,
                segments.as_slice()
            ),
        ));
    }

    let (_, candidates) = &feasible[crate::choose_generation_candidate_index(
        rng,
        config,
        feasible.len(),
        "direct-jump-link-feasible-case",
    )];
    let link_number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "direct-jump-link-register",
    )];
    if let Some(operand_name) = setup.link_operand_name {
        assign_direct_control_flow_register(main_instruction, operand_name, link_number)?;
    }
    IntegerRegister::new(link_number).map_err(|error| {
        RandomGenerationError::new(
            "direct control-flow sequence",
            format!("invalid direct-jump link register x{link_number}: {error}"),
        )
    })
}

fn direct_jump_control_flow_is_compatible(
    mnemonic: &str,
    scenario: DirectJumpControlFlowScenario,
) -> bool {
    match mnemonic {
        "jal" | "c.jal" => true,
        "c.j" => matches!(
            scenario,
            DirectJumpControlFlowScenario::SkipFallthroughSentinel
        ),
        _ => false,
    }
}

fn append_direct_control_flow_sequence_setup<T, R>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &mut T,
    setup: Option<DirectControlFlowSequenceSetup>,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: From<PseudoInstruction>
        + RuntimeOperandAccess
        + InstructionSequenceHints
        + AsmDecodeWithContext,
    R: rand::Rng,
{
    let Some(setup) = setup else {
        return Ok(Vec::new());
    };
    let compressed = matches!(setup.mnemonic, "c.beqz" | "c.bnez" | "c.j" | "c.jal");
    let conditional = matches!(
        setup.mnemonic,
        "beq" | "bne" | "blt" | "bge" | "bltu" | "bgeu" | "c.beqz" | "c.bnez"
    );
    if !conditional && !matches!(setup.mnemonic, "jal" | "c.j" | "c.jal") {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "unsupported direct control-flow mnemonic {}",
                setup.mnemonic
            ),
        ));
    }

    if conditional {
        if setup.link_register.is_some() || setup.link_operand_name.is_some() {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "conditional branch {} must not define a link register",
                    setup.mnemonic
                ),
            ));
        }
    }
    let (direct_jump_control_flow_scenario, direct_jump_link) = if conditional {
        (None, None)
    } else {
        let scenarios = &config
            .control_flow_execution_config
            .direct_jump_control_flow_scenarios;
        if scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} requires a nonempty control_flow_execution_config.direct_jump_control_flow_scenarios contract",
                    setup.mnemonic
                ),
            ));
        }
        let mut feasible = Vec::new();
        for scenario in scenarios
            .iter()
            .copied()
            .filter(|scenario| direct_jump_control_flow_is_compatible(setup.mnemonic, *scenario))
        {
            let require_nonzero = matches!(
                scenario,
                DirectJumpControlFlowScenario::CallAndReturn
                    | DirectJumpControlFlowScenario::NestedCallAndReturn
            );
            if !feasible_direct_jump_links(setup, config, require_nonzero)?.is_empty() {
                feasible.push(scenario);
            }
        }
        if feasible.is_empty() {
            let segments = &config
                .register_operand_config
                .integer_register_number_ranges;
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} cannot realize any configured direct-jump control-flow scenario {:?} with link scenarios {:?} inside integer register domain {:?}",
                    setup.mnemonic,
                    scenarios,
                    config
                        .control_flow_execution_config
                        .direct_jump_link_scenarios,
                    segments.as_slice(),
                ),
            ));
        }
        let scenario = feasible[crate::choose_generation_candidate_index(
            rng,
            config,
            feasible.len(),
            "direct-jump-control-flow-scenario",
        )];
        let require_nonzero = matches!(
            scenario,
            DirectJumpControlFlowScenario::CallAndReturn
                | DirectJumpControlFlowScenario::NestedCallAndReturn
        );
        let link = assign_direct_jump_link(main_instruction, setup, rng, config, require_nonzero)?;
        (Some(scenario), Some(link))
    };

    let expected_offset = if compressed { 6 } else { 8 };
    let branch_control_flow_scenario = if conditional {
        let scenarios = &config
            .control_flow_execution_config
            .conditional_branch_control_flow_scenarios;
        if scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} requires a nonempty control_flow_execution_config.conditional_branch_control_flow_scenarios contract",
                    setup.mnemonic
                ),
            ));
        }
        Some(
            scenarios[crate::choose_generation_candidate_index(
                rng,
                config,
                scenarios.len(),
                "conditional-branch-control-flow-scenario",
            )],
        )
    } else {
        None
    };
    let backward_redirect = matches!(
        branch_control_flow_scenario,
        Some(ConditionalBranchControlFlowScenario::BackwardRedirectOnce)
    );
    let backward_loop_counted = matches!(
        branch_control_flow_scenario,
        Some(ConditionalBranchControlFlowScenario::BackwardLoopCounted)
    );
    let backward_loop_operand_exit = matches!(
        branch_control_flow_scenario,
        Some(ConditionalBranchControlFlowScenario::BackwardLoopOperandExit)
    );
    let negative_branch_offset = if backward_redirect {
        Some(-4)
    } else if backward_loop_counted {
        Some(-12)
    } else {
        None
    };
    if let Some(offset) = negative_branch_offset {
        main_instruction
            .sequence_set_direct_control_flow_offset(offset)
            .map_err(|error| {
                RandomGenerationError::new(
                    "direct control-flow sequence",
                    format!(
                        "failed to assign {} negative branch offset {offset}: {error}",
                        setup.mnemonic,
                    ),
                )
            })?;
    } else if !backward_loop_operand_exit && setup.offset != expected_offset {
        return Err(RandomGenerationError::new(
            "direct control-flow sequence",
            format!(
                "{} must use local fallthrough-sentinel offset {expected_offset}, got {}",
                setup.mnemonic, setup.offset
            ),
        ));
    }

    let mut branch_source_registers = Vec::new();
    let mut branch_source_values = Vec::new();
    if conditional {
        let taken = if backward_redirect || backward_loop_counted || backward_loop_operand_exit {
            true
        } else {
            let probability = config
                .control_flow_execution_config
                .conditional_branch_taken_probability;
            if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
                return Err(RandomGenerationError::new(
                    "direct control-flow sequence",
                    format!(
                        "control_flow_execution_config.conditional_branch_taken_probability must be finite and in [0, 1], got {probability}"
                    ),
                ));
            }
            if probability <= 0.0 {
                false
            } else if probability >= 1.0 {
                true
            } else {
                rng.random_range(0.0..1.0) < probability
            }
        };
        let scenarios = &config
            .control_flow_execution_config
            .conditional_branch_operand_scenarios;
        if scenarios.is_empty() {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} requires a nonempty control_flow_execution_config.conditional_branch_operand_scenarios contract",
                    setup.mnemonic
                ),
            ));
        }
        let scenario = scenarios[crate::choose_generation_candidate_index(
            rng,
            config,
            scenarios.len(),
            "conditional-branch-operand-scenario",
        )];
        let segments = &config
            .register_operand_config
            .integer_register_number_ranges;
        let mut candidates = segments
            .numbers()
            .filter(|number| *number != 0 && *number <= 31)
            .filter(|number| config.integer_register_is_comparable(*number))
            .filter(|number| !compressed || (8..=15).contains(number))
            .collect::<Vec<_>>();
        let required = if compressed { 1 } else { 2 };
        if candidates.len() < required {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} needs {required} writable branch source register(s), but configured segments {:?} provide {}",
                    setup.mnemonic,
                    segments.as_slice(),
                    candidates.len()
                ),
            ));
        }
        let first_index = crate::choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "conditional-branch-first-register",
        );
        let first_number = candidates.swap_remove(first_index);
        let first = assign_direct_control_flow_register(main_instruction, "xs1", first_number)?;
        branch_source_registers.push(first);

        let values = conditional_branch_operand_bits(
            setup.mnemonic,
            taken,
            scenario,
            rng,
            config.isa_profile.xlen,
        );
        branch_source_values.push(values.0);
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: first,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, values.0),
            purpose: LoadImmediatePurpose::Generic,
        }));
        if let Some(second_value) = values.1 {
            branch_source_values.push(second_value);
            let second_number = candidates[crate::choose_generation_candidate_index(
                rng,
                config,
                candidates.len(),
                "conditional-branch-second-register",
            )];
            let second =
                assign_direct_control_flow_register(main_instruction, "xs2", second_number)?;
            branch_source_registers.push(second);
            pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
                rd: second,
                immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, second_value),
                purpose: LoadImmediatePurpose::Generic,
            }));
        }
    }

    if matches!(
        direct_jump_control_flow_scenario,
        Some(DirectJumpControlFlowScenario::NestedCallAndReturn)
    ) {
        let link = direct_jump_link.ok_or_else(|| {
            RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} nested call has no selected link register",
                    setup.mnemonic
                ),
            )
        })?;
        if link.get() == 0 {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} nested call requires a nonzero link register, got x{}",
                    setup.mnemonic,
                    link.get(),
                ),
            ));
        }
        let inner_link = if link.get() == 1 {
            select_record_only_integer_register(rng, config, "nested-inner-link-register")?
        } else {
            IntegerRegister::new(1).expect("x1 is the architectural return-address register")
        };
        let outer_callee_label = format!(".Lriscv_outer_callee_{:016x}", rng.random::<u64>());
        let inner_return_label = format!(".Lriscv_inner_return_{:016x}", rng.random::<u64>());
        let inner_callee_label = format!(".Lriscv_inner_callee_{:016x}", rng.random::<u64>());
        let continuation_label = format!(".Lriscv_nested_continue_{:016x}", rng.random::<u64>());
        let ctx = match config.isa_profile.xlen {
            XLen::X32 => IsaDecodeContext::RV32,
            XLen::X64 => IsaDecodeContext::RV64,
        };
        let inner_call_asm = format!("jal {}, . + 8", inner_link.encode_asm());
        let inner_call = T::decode_asm_with_context(&inner_call_asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "direct control-flow sequence",
                format!("failed to build nested inner call `{inner_call_asm}`: {error}"),
            )
        })?;

        pre_instructions.push(T::from(PseudoInstruction::OptionPush));
        pre_instructions.push(T::from(if compressed {
            PseudoInstruction::OptionRvc
        } else {
            PseudoInstruction::OptionNoRvc
        }));

        let mut post_instructions = Vec::new();
        if compressed {
            post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        }
        post_instructions.push(T::from(PseudoInstruction::Jump {
            label: continuation_label.clone(),
        }));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: outer_callee_label,
        }));
        post_instructions.push(inner_call);
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: inner_return_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::JumpRegister { rs: link }));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: inner_callee_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::JumpRegister { rs: inner_link }));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: continuation_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::OptionPop));
        return Ok(post_instructions);
    }

    if matches!(
        direct_jump_control_flow_scenario,
        Some(DirectJumpControlFlowScenario::CallAndReturn)
    ) {
        let link = direct_jump_link.expect("call-and-return feasibility requires a link register");
        if link.get() == 0 {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} call-and-return requires a nonzero link register",
                    setup.mnemonic
                ),
            ));
        }
        let callee_label = format!(".Lriscv_callee_{:016x}", rng.random::<u64>());
        let continuation_label = format!(".Lriscv_return_continue_{:016x}", rng.random::<u64>());
        pre_instructions.push(T::from(PseudoInstruction::OptionPush));
        pre_instructions.push(T::from(if compressed {
            PseudoInstruction::OptionRvc
        } else {
            PseudoInstruction::OptionNoRvc
        }));

        let mut post_instructions = Vec::new();
        if compressed {
            post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        }
        post_instructions.push(T::from(PseudoInstruction::Jump {
            label: continuation_label.clone(),
        }));
        post_instructions.push(T::from(PseudoInstruction::Label { name: callee_label }));
        post_instructions.push(T::from(PseudoInstruction::JumpRegister { rs: link }));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: continuation_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::OptionPop));
        return Ok(post_instructions);
    }

    if backward_loop_operand_exit {
        let counter = select_conditional_branch_loop_counter(
            setup.mnemonic,
            &branch_source_registers,
            rng,
            config,
        )?;
        let (minimum_iterations, maximum_iterations) = config
            .control_flow_execution_config
            .conditional_branch_loop_iteration_count_range;
        let iterations = rng.random_range(minimum_iterations..=maximum_iterations);
        let first = *branch_source_registers.first().ok_or_else(|| {
            RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} operand-exit loop has no first branch source",
                    setup.mnemonic
                ),
            )
        })?;
        let second = branch_source_registers.get(1).copied();
        let ctx = match config.isa_profile.xlen {
            XLen::X32 => IsaDecodeContext::RV32,
            XLen::X64 => IsaDecodeContext::RV64,
        };
        let decode_addi = |rd: IntegerRegister, rs: IntegerRegister, immediate: i32| {
            let asm = format!("addi {}, {}, {immediate}", rd.encode_asm(), rs.encode_asm());
            T::decode_asm_with_context(&asm, ctx).map_err(|error| {
                RandomGenerationError::new(
                    "direct control-flow sequence",
                    format!("failed to build operand-exit helper `{asm}`: {error}"),
                )
            })
        };
        let mut exit_mutations = Vec::new();
        let mask = match config.isa_profile.xlen {
            XLen::X32 => u64::from(u32::MAX),
            XLen::X64 => u64::MAX,
        };
        let mut exit_values = (
            *branch_source_values
                .first()
                .expect("branch source value exists"),
            branch_source_values.get(1).copied(),
        );
        match setup.mnemonic {
            "beq" | "c.beqz" => {
                exit_mutations.push(decode_addi(first, first, 1)?);
                exit_values.0 = exit_values.0.wrapping_add(1) & mask;
            }
            "bne" | "blt" | "bltu" => {
                let second = second.expect("standard two-source branch exposes xs2");
                exit_mutations.push(T::from(PseudoInstruction::Move {
                    rd: first,
                    rs: second,
                }));
                exit_values.0 = exit_values.1.expect("standard branch has second value");
            }
            "bge" | "bgeu" => {
                let second = second.expect("standard two-source branch exposes xs2");
                let second_value = exit_values.1.expect("standard branch has second value");
                let maximum = if setup.mnemonic == "bge" {
                    (1u64 << (config.isa_profile.xlen.bits() - 1)) - 1
                } else {
                    mask
                };
                if second_value == maximum {
                    exit_mutations.push(decode_addi(first, first, -1)?);
                    exit_values.0 = exit_values.0.wrapping_sub(1) & mask;
                } else {
                    exit_mutations.push(T::from(PseudoInstruction::Move {
                        rd: first,
                        rs: second,
                    }));
                    exit_mutations.push(decode_addi(second, second, 1)?);
                    exit_values.0 = second_value;
                    exit_values.1 = Some(second_value.wrapping_add(1) & mask);
                }
            }
            "c.bnez" => {
                exit_mutations.push(T::from(PseudoInstruction::Move {
                    rd: first,
                    rs: IntegerRegister::new(0).expect("x0 is architectural"),
                }));
                exit_values.0 = 0;
            }
            _ => unreachable!("conditional mnemonic was validated before loop construction"),
        }
        if conditional_branch_outcome(
            setup.mnemonic,
            exit_values.0,
            exit_values.1,
            config.isa_profile.xlen,
        ) {
            return Err(RandomGenerationError::new(
                "direct control-flow sequence",
                format!(
                    "{} operand-exit mutation failed to construct a final not-taken relation from initial values {:?}",
                    setup.mnemonic, branch_source_values
                ),
            ));
        }
        let helper_bytes = i32::try_from((2 + exit_mutations.len()) * 4).map_err(|_| {
            RandomGenerationError::new(
                "direct control-flow sequence",
                "operand-exit helper block does not fit a signed branch offset",
            )
        })?;
        let branch_offset = -helper_bytes;
        main_instruction
            .sequence_set_direct_control_flow_offset(branch_offset)
            .map_err(|error| {
                RandomGenerationError::new(
                    "direct control-flow sequence",
                    format!(
                        "failed to assign {} operand-exit branch offset {branch_offset}: {error}",
                        setup.mnemonic,
                    ),
                )
            })?;

        let backward_label = format!(".Lriscv_branch_operand_back_{:016x}", rng.random::<u64>());
        let main_label = format!(".Lriscv_branch_operand_main_{:016x}", rng.random::<u64>());
        let continuation_label = format!(
            ".Lriscv_branch_operand_continue_{:016x}",
            rng.random::<u64>()
        );
        pre_instructions.push(T::from(PseudoInstruction::OptionPush));
        pre_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: counter,
            immediate: XLenImmediate::from_i64_for(config.isa_profile, i64::from(iterations - 1))?,
            purpose: LoadImmediatePurpose::Generic,
        }));
        pre_instructions.push(T::from(PseudoInstruction::Jump {
            label: main_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Label {
            name: backward_label,
        }));
        pre_instructions.push(decode_addi(counter, counter, -1)?);
        pre_instructions.push(T::from(PseudoInstruction::BranchNotZero {
            rs: counter,
            label: main_label.clone(),
        }));
        pre_instructions.extend(exit_mutations);
        pre_instructions.push(T::from(PseudoInstruction::Label { name: main_label }));
        if compressed {
            pre_instructions.push(T::from(PseudoInstruction::OptionRvc));
        }

        let mut post_instructions = Vec::new();
        if compressed {
            post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        }
        post_instructions.push(T::from(PseudoInstruction::Jump {
            label: continuation_label.clone(),
        }));
        post_instructions.push(T::from(PseudoInstruction::Nop));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: continuation_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::OptionPop));
        return Ok(post_instructions);
    }

    if backward_loop_counted {
        let counter = select_conditional_branch_loop_counter(
            setup.mnemonic,
            &branch_source_registers,
            rng,
            config,
        )?;
        let (minimum_iterations, maximum_iterations) = config
            .control_flow_execution_config
            .conditional_branch_loop_iteration_count_range;
        let iterations = rng.random_range(minimum_iterations..=maximum_iterations);
        let backward_label = format!(".Lriscv_branch_loop_back_{:016x}", rng.random::<u64>());
        let main_label = format!(".Lriscv_branch_loop_main_{:016x}", rng.random::<u64>());
        let continuation_label =
            format!(".Lriscv_branch_loop_continue_{:016x}", rng.random::<u64>());

        pre_instructions.push(T::from(PseudoInstruction::OptionPush));
        pre_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
            rd: counter,
            immediate: XLenImmediate::from_i64_for(config.isa_profile, i64::from(iterations))?,
            purpose: LoadImmediatePurpose::Generic,
        }));
        pre_instructions.push(T::from(PseudoInstruction::Jump {
            label: main_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Label {
            name: backward_label,
        }));
        let ctx = match config.isa_profile.xlen {
            XLen::X32 => IsaDecodeContext::RV32,
            XLen::X64 => IsaDecodeContext::RV64,
        };
        let decrement_asm = format!(
            "addi {}, {}, -1",
            counter.encode_asm(),
            counter.encode_asm()
        );
        pre_instructions.push(T::decode_asm_with_context(&decrement_asm, ctx).map_err(
            |error| {
                RandomGenerationError::new(
                    "direct control-flow sequence",
                    format!("failed to build counted-loop helper `{decrement_asm}`: {error}"),
                )
            },
        )?);
        pre_instructions.push(T::from(PseudoInstruction::BranchNotZero {
            rs: counter,
            label: main_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Jump {
            label: continuation_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Label { name: main_label }));
        if compressed {
            pre_instructions.push(T::from(PseudoInstruction::OptionRvc));
        }

        let mut post_instructions = Vec::new();
        if compressed {
            post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        }
        post_instructions.push(T::from(PseudoInstruction::Nop));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: continuation_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::OptionPop));
        return Ok(post_instructions);
    }

    if backward_redirect {
        let trampoline_label = format!(".Lriscv_branch_back_{:016x}", rng.random::<u64>());
        let main_label = format!(".Lriscv_branch_main_{:016x}", rng.random::<u64>());
        let continuation_label = format!(".Lriscv_branch_continue_{:016x}", rng.random::<u64>());
        pre_instructions.push(T::from(PseudoInstruction::OptionPush));
        pre_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        pre_instructions.push(T::from(PseudoInstruction::Jump {
            label: main_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Label {
            name: trampoline_label,
        }));
        pre_instructions.push(T::from(PseudoInstruction::Jump {
            label: continuation_label.clone(),
        }));
        pre_instructions.push(T::from(PseudoInstruction::Label { name: main_label }));
        if compressed {
            pre_instructions.push(T::from(PseudoInstruction::OptionRvc));
        }

        let mut post_instructions = Vec::new();
        if compressed {
            post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
        }
        post_instructions.push(T::from(PseudoInstruction::Nop));
        post_instructions.push(T::from(PseudoInstruction::Label {
            name: continuation_label,
        }));
        post_instructions.push(T::from(PseudoInstruction::OptionPop));
        return Ok(post_instructions);
    }

    pre_instructions.push(T::from(PseudoInstruction::OptionPush));
    pre_instructions.push(T::from(if compressed {
        PseudoInstruction::OptionRvc
    } else {
        PseudoInstruction::OptionNoRvc
    }));
    let mut post_instructions = Vec::new();
    if compressed {
        post_instructions.push(T::from(PseudoInstruction::OptionNoRvc));
    }
    post_instructions.push(T::from(PseudoInstruction::Nop));
    post_instructions.push(T::from(PseudoInstruction::OptionPop));
    Ok(post_instructions)
}

/// Move an expressly non-portable result into the private record-only range.
/// The target remains the original typed opcode; only its otherwise
/// unconstrained integer destination changes.
///
/// Callers that generate a complete sequence should use
/// [`build_instruction_sequence`]. This narrower helper is for public
/// single-instruction generation paths that intentionally omit setup and
/// cleanup instructions but still need to keep non-portable results out of
/// the ordinary comparable register range.
pub fn route_record_only_instruction_result<T, R>(
    instruction: &mut T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    config.validate()?;
    route_record_only_instruction_result_with_valid_config(instruction, rng, config)
}

fn route_record_only_instruction_result_with_valid_config<T, R>(
    instruction: &mut T,
    rng: &mut R,
    config: &RandomConfig,
) -> Result<(), RandomGenerationError>
where
    T: InstructionSequenceHints + RuntimeOperandAccess,
    R: rand::Rng,
{
    let Some(destination_name) = instruction.sequence_record_only_result_operand_name() else {
        return Ok(());
    };
    assign_record_only_integer_result_destination(
        instruction,
        Some(destination_name),
        rng,
        config,
        "record-only instruction result",
        "record-only-result-register",
    )
}

fn assign_record_only_integer_result_destination<T, R>(
    main_instruction: &mut T,
    destination_name: Option<&'static str>,
    rng: &mut R,
    config: &RandomConfig,
    sequence_kind: &'static str,
    candidate_key: &'static str,
) -> Result<(), RandomGenerationError>
where
    T: RuntimeOperandAccess,
    R: rand::Rng,
{
    let record_only_segments = &config
        .register_operand_config
        .record_only_integer_register_number_ranges;
    let destination = main_instruction
        .register_operands()
        .into_iter()
        .find(|operand| {
            destination_name.is_none_or(|name| operand.name == name)
                && operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == RegisterBank::Integer
        })
        .ok_or_else(|| {
            RandomGenerationError::new(
                sequence_kind,
                match destination_name {
                    Some(name) => format!(
                        "typed instruction does not expose `{name}` as an integer result destination"
                    ),
                    None => "typed instruction does not expose an integer result destination"
                        .to_string(),
                },
            )
    })?;
    let record_only_candidates = record_only_segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .collect::<Vec<_>>();
    if record_only_candidates.is_empty() {
        return Err(RandomGenerationError::new(
            sequence_kind,
            format!(
                "{sequence_kind} requires an integer result destination in the configured record-only register segments, but {:?} is empty",
                record_only_segments.as_slice(),
            ),
        ));
    }
    let number = record_only_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        record_only_candidates.len(),
        candidate_key,
    )];
    main_instruction
        .set_register_operand(
            destination.name,
            RuntimeRegisterAssignment {
                bank: RegisterBank::Integer,
                number,
                numbering: RegisterNumbering::Physical,
            },
        )
        .map_err(|error| {
            RandomGenerationError::new(
                sequence_kind,
                format!(
                    "failed to assign dedicated result register x{number} to `{}`: {error}",
                    destination.name
                ),
            )
        })?;
    Ok(())
}

fn select_record_only_integer_register<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig,
    candidate_key: &'static str,
) -> Result<IntegerRegister, RandomGenerationError> {
    let record_only_candidates = config
        .register_operand_config
        .record_only_integer_register_number_ranges
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .collect::<Vec<_>>();
    if record_only_candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "record-only register selection",
            format!(
                "{candidate_key} requires a nonempty record-only integer register domain, but the configured segments are empty"
            ),
        ));
    }
    let number = record_only_candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        record_only_candidates.len(),
        candidate_key,
    )];
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "record-only register selection",
            format!("configured record-only register x{number} is invalid: {error}"),
        )
    })
}

/// Lease private record-only registers without allowing any live ordinary
/// operand of the target instruction to overlap them.
fn lease_record_only_integer_registers_for_instruction<T>(
    main_instruction: &T,
    config: &RandomConfig,
    required: usize,
    sequence_kind: &'static str,
    purpose: &str,
) -> Result<Vec<IntegerRegister>, RandomGenerationError>
where
    T: RuntimeOperandAccess,
{
    let used = main_instruction
        .register_operands()
        .into_iter()
        .filter(|operand| operand.register.bank == RegisterBank::Integer)
        .map(|operand| operand.register.physical_number)
        .collect::<std::collections::BTreeSet<_>>();
    lease_record_only_integer_registers(config, &used, required, sequence_kind, purpose)
}

/// Lease private record-only registers for a capsule that has no typed target
/// operands. Saved ambient CSR values and local code addresses belong here so
/// they are available for restoration without becoming differential oracles.
fn lease_record_only_integer_registers(
    config: &RandomConfig,
    excluded: &std::collections::BTreeSet<u8>,
    required: usize,
    sequence_kind: &'static str,
    purpose: &str,
) -> Result<Vec<IntegerRegister>, RandomGenerationError> {
    let record_only_segments = &config
        .register_operand_config
        .record_only_integer_register_number_ranges;
    let available = record_only_segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| !excluded.contains(number))
        .take(required)
        .map(|number| {
            IntegerRegister::new(number).map_err(|error| {
                RandomGenerationError::new(
                    sequence_kind,
                    format!("invalid leased record-only register x{number}: {error}"),
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if available.len() != required {
        return Err(RandomGenerationError::new(
            sequence_kind,
            format!(
                "{purpose} requires {required} unused record-only integer registers from register_operand_config.record_only_integer_register_number_ranges after exclusions, but only {} are available",
                available.len(),
            ),
        ));
    }
    Ok(available)
}

/// Install an identical typed seed before a comparable pure CSR read, then
/// restore the ambient CSR state immediately after the original target.  This
/// is intentionally a separate capsule from a CSR write target: source zero
/// and the target opcode remain untouched.
fn append_csr_pure_read_seed_setup<T>(
    pre_instructions: &mut Vec<T>,
    main_instruction: &T,
    writable_csr: crate::WritableCsr,
    pattern: crate::CsrValuePattern,
    value: u64,
    config: &RandomConfig,
) -> Result<Vec<T>, RandomGenerationError>
where
    T: From<PseudoInstruction> + AsmDecodeWithContext + RuntimeOperandAccess,
{
    let record_only_required = if config
        .csr_execution_config
        .machine_interrupts_initially_disabled
    {
        1
    } else {
        3
    };
    let record_only = lease_record_only_integer_registers_for_instruction(
        main_instruction,
        config,
        record_only_required,
        "CSR pure-read seed",
        "CSR pure-read seed capsule",
    )?;
    let scratch = lease_comparable_integer_registers_for_instruction(
        main_instruction,
        config,
        1,
        "CSR pure-read seed",
        "CSR pure-read seed value",
    )?;
    let ctx = match config.isa_profile.xlen {
        XLen::X32 => IsaDecodeContext::RV32,
        XLen::X64 => IsaDecodeContext::RV64,
    };
    let decode = |asm: &str| {
        T::decode_asm_with_context(asm, ctx).map_err(|error| {
            RandomGenerationError::new(
                "CSR pure-read seed",
                format!("failed to build `{asm}`: {error}"),
            )
        })
    };
    let (saved_mstatus, saved_mie, saved_csr) = if config
        .csr_execution_config
        .machine_interrupts_initially_disabled
    {
        (None, None, record_only[0])
    } else {
        (Some(record_only[0]), Some(record_only[1]), record_only[2])
    };
    let seed = scratch[0];
    let csr = writable_csr.encode_asm();
    pre_instructions.push(decode(&format!(
        "csrrci {}, mstatus, 8",
        saved_mstatus.map_or_else(|| "x0".to_string(), |register| register.encode_asm())
    ))?);
    pre_instructions.push(decode(&format!(
        "csrrw {}, mie, x0",
        saved_mie.map_or_else(|| "x0".to_string(), |register| register.encode_asm())
    ))?);
    pre_instructions.push(decode(&format!(
        "csrrs {}, {csr}, x0",
        saved_csr.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: seed,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, value),
        purpose: LoadImmediatePurpose::CsrPureReadSeed { pattern },
    }));
    pre_instructions.push(decode(&format!("csrrw x0, {csr}, {}", seed.encode_asm()))?);
    let mut restore = vec![decode(&format!(
        "csrrw x0, {csr}, {}",
        saved_csr.encode_asm()
    ))?];
    if let (Some(saved_mstatus), Some(saved_mie)) = (saved_mstatus, saved_mie) {
        restore.push(decode(&format!(
            "csrrw x0, mie, {}",
            saved_mie.encode_asm()
        ))?);
        restore.push(decode(&format!(
            "csrrw x0, mstatus, {}",
            saved_mstatus.encode_asm()
        ))?);
    }
    Ok(restore)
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
    if !setup.access_kind.always_writes() && setup.write_source_is_zero {
        return Ok(Vec::new());
    }
    let Some(writable_csr) = setup.csr.writable() else {
        return Ok(Vec::new());
    };
    writable_csr.validate_write_execution(config)?;

    let destination = main_instruction
        .register_operands()
        .into_iter()
        .find(|operand| {
            operand.usage == RuntimeOperandUsage::Destination
                && operand.register.bank == RegisterBank::Integer
        })
        .ok_or_else(|| {
            RandomGenerationError::new(
                "CSR write sequence",
                "CSR write target does not expose an integer result destination",
            )
        })?;
    let number = destination.register.physical_number;
    if !config
        .register_operand_config
        .integer_register_is_record_only(number)
    {
        return Err(RandomGenerationError::new(
            "CSR write sequence",
            format!(
                "CSR write target result x{number} is outside register_operand_config.record_only_integer_register_number_ranges",
            ),
        ));
    }
    let record_only_result = IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "CSR write sequence",
            format!("invalid record-only CSR result register x{number}: {error}"),
        )
    })?;
    let interrupt_state = if config
        .csr_execution_config
        .machine_interrupts_initially_disabled
    {
        None
    } else {
        let helpers = lease_record_only_integer_registers_for_instruction(
            main_instruction,
            config,
            2,
            "CSR write sequence",
            "CSR write capsule with arbitrary incoming machine-interrupt state",
        )?;
        Some((helpers[0], helpers[1]))
    };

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

    // Close MIE atomically, then clear every individually enabled machine
    // interrupt. Under the normal harness contract both values are already
    // zero, so rd=x0 prevents implementation-specific state from entering a
    // comparable register. A caller with arbitrary incoming interrupt state
    // supplies two additional record-only registers and receives exact
    // save/restore behavior instead.
    pre_instructions.push(decode(&format!(
        "csrrci {}, mstatus, 8",
        interrupt_state.map_or_else(|| "x0".to_string(), |state| state.0.encode_asm())
    ))?);
    pre_instructions.push(decode(&format!(
        "csrrw {}, mie, x0",
        interrupt_state.map_or_else(|| "x0".to_string(), |state| state.1.encode_asm())
    ))?);

    // CSRRW snapshots rs1 before updating rd, so rd=rs1 safely restores the
    // incoming value while keeping an optional post-write observation inside
    // the same record-only register.
    let restore_csr = decode(&format!(
        "csrrw {}, {csr}, {}",
        if config.csr_execution_config.capture_write_readback {
            record_only_result.encode_asm()
        } else {
            "x0".to_string()
        },
        record_only_result.encode_asm(),
    ))?;

    let mut restore = vec![restore_csr];
    if let Some((saved_mstatus, saved_mie)) = interrupt_state {
        restore.push(decode(&format!(
            "csrrw x0, mie, {}",
            saved_mie.encode_asm()
        ))?);
        // Restore mstatus last. If MIE was originally set, all other CSR state
        // and the original mie mask are already back in place before an
        // interrupt can be taken.
        restore.push(decode(&format!(
            "csrrw x0, mstatus, {}",
            saved_mstatus.encode_asm()
        ))?);
    }
    Ok(restore)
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
    if !config.wait_config.supervisor_pmp_entry0_unlocked {
        return Err(RandomGenerationError::new(
            "privileged wait sequence",
            "wfi/wrs.nto S-mode capsules require wait_config.supervisor_pmp_entry0_unlocked=true so executable PMP state can be installed and restored",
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

    let saved_scratch = lease_record_only_integer_registers(
        config,
        &std::collections::BTreeSet::new(),
        9,
        "privileged wait sequence",
        "bounded privileged-wait ambient-state capsule",
    )?;
    let saved_status = saved_scratch[0];
    let saved_mtvec = saved_scratch[1];
    let saved_medeleg = saved_scratch[2];
    let saved_mepc = saved_scratch[3];
    let saved_mcause = saved_scratch[4];
    let saved_mtval = saved_scratch[5];
    let record_only_address = saved_scratch[6];
    let saved_pmpcfg0 = saved_scratch[7];
    let saved_pmpaddr0 = saved_scratch[8];
    let controlled_status = lease_comparable_integer_registers(
        config,
        &std::collections::BTreeSet::new(),
        1,
        "privileged wait sequence",
        "bounded privileged-wait controlled-state capsule",
    )?[0];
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
        ("pmpcfg0", saved_pmpcfg0),
        ("pmpaddr0", saved_pmpaddr0),
    ] {
        pre_instructions.push(decode(&format!("csrrs {}, {csr}, x0", saved.encode_asm()))?);
    }
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: record_only_address,
        label: wait_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mepc, {}",
        record_only_address.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
        rd: record_only_address,
        label: trap_label.clone(),
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, mtvec, {}",
        record_only_address.encode_asm()
    ))?);
    pre_instructions.push(decode("csrrw x0, medeleg, x0")?);
    // The wait instruction executes in S-mode.  Platforms with any PMP
    // entries implemented deny unmatched lower-privilege accesses, whereas a
    // platform with no PMP entries permits them.  Make that platform
    // difference irrelevant by installing a temporary entry-zero NAPOT region
    // covering the complete physical address space.  Disable the old entry
    // before changing its address so an existing unlocked configuration never
    // describes a transient range.
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: controlled_status,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0),
        purpose: LoadImmediatePurpose::CsrValue,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, pmpcfg0, {}",
        controlled_status.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: controlled_status,
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, u64::MAX),
        purpose: LoadImmediatePurpose::CsrValue,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, pmpaddr0, {}",
        controlled_status.encode_asm()
    ))?);
    pre_instructions.push(T::from(PseudoInstruction::LoadImmediate {
        rd: controlled_status,
        // Entry zero: all-address NAPOT plus read/write/execute permission.
        immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0x1f),
        purpose: LoadImmediatePurpose::CsrValue,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw x0, pmpcfg0, {}",
        controlled_status.encode_asm()
    ))?);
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
            rd: record_only_address,
            label: resume_label.clone(),
        }),
        decode(&format!(
            "csrrw x0, mepc, {}",
            record_only_address.encode_asm()
        ))?,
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
        // Restore PMP only after the capsule is back in M-mode.  Clear entry
        // zero before restoring its address, then reapply the exact saved
        // configuration so no temporary lower-privilege mapping survives.
        T::from(PseudoInstruction::LoadImmediate {
            rd: controlled_status,
            immediate: XLenImmediate::from_unsigned_bits_for(config.isa_profile, 0),
            purpose: LoadImmediatePurpose::CsrValue,
        }),
        decode(&format!(
            "csrrw x0, pmpcfg0, {}",
            controlled_status.encode_asm()
        ))?,
        decode(&format!(
            "csrrw x0, pmpaddr0, {}",
            saved_pmpaddr0.encode_asm()
        ))?,
        decode(&format!(
            "csrrw x0, pmpcfg0, {}",
            saved_pmpcfg0.encode_asm()
        ))?,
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
    let scratch = lease_record_only_integer_registers(
        config,
        &std::collections::BTreeSet::new(),
        2,
        "table jump sequence",
        "table-jump ambient-state capsule",
    )?;
    let saved_jvt = scratch[0];
    let record_only_table_base = scratch[1];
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
        rd: record_only_table_base,
        label: table_label,
    }));
    pre_instructions.push(decode(&format!(
        "csrrw {}, jvt, {}",
        saved_jvt.encode_asm(),
        record_only_table_base.encode_asm()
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
            let saved_scratch = lease_record_only_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                3,
                "privileged return sequence",
                "MRET ambient-state capsule",
            )?;
            let saved_status = saved_scratch[0];
            let saved_epc = saved_scratch[1];
            let target = saved_scratch[2];
            let controlled_status = lease_comparable_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                1,
                "privileged return sequence",
                "MRET controlled-state capsule",
            )?[0];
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
            let saved_scratch = lease_record_only_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                3,
                "privileged return sequence",
                "MNRET ambient-state capsule",
            )?;
            let saved_status = saved_scratch[0];
            let saved_epc = saved_scratch[1];
            let target = saved_scratch[2];
            let controlled_status = lease_comparable_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                1,
                "privileged return sequence",
                "MNRET controlled-state capsule",
            )?[0];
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
            // continuation in the record-only range and deliberately enter Debug Mode through
            // the preceding EBREAK. The external controller copies that continuation into dpc
            // and uses x31 to jump to the generated DRET from its Program Buffer. DRET then
            // returns through dpc to this label. Both x24's continuation and x31's generated
            // DRET PC are code addresses, so the complete fixed protocol stays record-only.
            if !config
                .register_operand_config
                .integer_register_is_record_only(24)
                || !config
                    .register_operand_config
                    .integer_register_is_record_only(31)
            {
                return Err(RandomGenerationError::new(
                    "privileged return sequence",
                    "DRET external-debug protocol requires x24 and x31 inside register_operand_config.record_only_integer_register_number_ranges",
                ));
            }
            let continuation =
                IntegerRegister::new(24).expect("x24 is the fixed record-only debug register");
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
            let saved_scratch = lease_record_only_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                8,
                "privileged return sequence",
                "SRET ambient-state capsule",
            )?;
            let saved_status = saved_scratch[0];
            let saved_sepc = saved_scratch[1];
            let saved_mtvec = saved_scratch[2];
            let saved_medeleg = saved_scratch[3];
            let saved_mepc = saved_scratch[4];
            let saved_mcause = saved_scratch[5];
            let saved_mtval = saved_scratch[6];
            let record_only_address = saved_scratch[7];
            let controlled_status = lease_comparable_integer_registers(
                config,
                &std::collections::BTreeSet::new(),
                1,
                "privileged return sequence",
                "SRET controlled-state capsule",
            )?[0];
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
                rd: record_only_address,
                label: supervisor_label.clone(),
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, sepc, {}",
                record_only_address.encode_asm()
            ))?);
            pre_instructions.push(T::from(PseudoInstruction::LoadLabelAddress {
                rd: record_only_address,
                label: trap_label.clone(),
            }));
            pre_instructions.push(decode(&format!(
                "csrrw x0, mtvec, {}",
                record_only_address.encode_asm()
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
                    rd: record_only_address,
                    label: resume_label.clone(),
                }),
                decode(&format!(
                    "csrrw x0, mepc, {}",
                    record_only_address.encode_asm()
                ))?,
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

    let scratch =
        select_record_only_integer_register(rng, config, "stack-return-label-address-register")?;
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
    let segments = &config
        .register_operand_config
        .integer_register_number_ranges;
    let candidates = segments
        .numbers()
        .filter(|number| *number != 0 && *number <= 31)
        .filter(|number| config.integer_register_is_comparable(*number))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "indirect control-flow target",
            format!(
                "integer register segments {:?} contain no nonzero architectural register",
                segments.as_slice()
            ),
        ));
    }

    let number = candidates[crate::choose_generation_candidate_index(
        rng,
        config,
        candidates.len(),
        "nonzero-integer-register",
    )];
    IntegerRegister::new(number).map_err(|error| {
        RandomGenerationError::new(
            "indirect control-flow target",
            format!("failed to construct a nonzero target register: {error}"),
        )
    })
}

/// Trait for types that have a memory-aware const generic parameter
/// Const-level marker for operands whose sampling is constrained by memory policy.
pub trait MemoryAware {
    /// Returns true if this type is memory-aware (needs immediate range constraints)
    fn is_memory_aware() -> bool;
}

/// Trait implemented by instruction structs and enums that describe memory accesses.
///
/// Implementors can return the runtime value of their offset operand (if any).
/// Runtime access to a generated instruction's encoded displacement operand.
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

/// Runtime architectural footprint category for a memory operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeMemoryAccess {
    Fixed { bytes: u16 },
    Vector,
    CacheBlock,
    Prefetch,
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
    pub index_register_operand_name: Option<&'static str>,
    pub index_register: Option<RuntimeRegisterOperand>,
    pub index_scale_log2: u8,
    pub index_zero_extend_32: bool,
    pub access: RuntimeMemoryAccess,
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

    /// Compute the effective address for an indexed form without silently
    /// truncating or wrapping the configured index.  The caller can use this
    /// helper to validate a candidate address before emitting a sequence.
    pub fn effective_address_from_base_and_index(
        &self,
        base_value: u64,
        index_value: u64,
    ) -> Option<u64> {
        let index_value = if self.index_zero_extend_32 {
            index_value & u64::from(u32::MAX)
        } else {
            index_value
        };
        let scaled_index = index_value.checked_shl(u32::from(self.index_scale_log2))?;
        let indexed = base_value.checked_add(scaled_index)?;
        let offset = self.offset_value.unwrap_or(0);
        if offset >= 0 {
            indexed.checked_add(offset as u64)
        } else {
            indexed.checked_sub(offset.unsigned_abs())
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
    pub index_register: Option<RuntimeRegisterAssignment>,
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
/// Structured inspection and validated mutation of generated operands.
///
/// Implementations expose architectural numbers and roles, not Rust field-name
/// heuristics. Failed assignments leave the instruction unchanged.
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
                index_register: None,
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
                index_register: None,
            },
        )
    }

    fn set_memory_index_register(
        &mut self,
        index: usize,
        register: RuntimeRegisterAssignment,
    ) -> Result<bool, OperandAccessError> {
        self.set_memory_operand(
            index,
            RuntimeMemoryOperandPatch {
                base_register: None,
                offset_value: None,
                index_register: Some(register),
            },
        )
    }
}

/// Trait for mutating numeric operands while keeping register numbers stable.
/// Replace or resample numeric operands without changing instruction identity.
pub trait NumericOperandMutation {
    /// Attempt to mutate one or more numeric operands in-place.
    /// Returns true if any operand was changed.
    fn mutate_numeric_operands<R: rand::Rng>(&mut self, rng: &mut R, config: &RandomConfig)
    -> bool;
}

