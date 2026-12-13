//! Encoded vector type (`vtype`) values and LMUL/SEW reconstruction.

use rand::seq::IndexedRandom as _;
use serde::{Deserialize, Serialize};

use crate::{
    AsmDecode, AsmEncode, AsmParseError, MemoryAware, NumericOperandMutation, Random, RandomConfig,
    RandomGenerationError, ValidatedValue, VectorLmul, should_prefer_edge_case,
};

/// A structurally legal `vtypei` operand for VSETVLI/VSETIVLI.
///
/// This type rejects reserved high bits, reserved VSEW encodings, and the
/// reserved VLMUL encoding. Target-dependent legality (ELEN, VLEN and VLMAX)
/// is enforced by its random generator using [`crate::VectorExecutionConfig`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Validated immediate encoding of SEW, LMUL and tail/mask policy.
pub struct VectorTypeImmediate(u32);

impl VectorTypeImmediate {
    pub const fn vsew_encoding(self) -> u8 {
        ((self.0 >> 3) & 0b111) as u8
    }

    pub const fn sew_bits(self) -> u16 {
        8u16 << self.vsew_encoding()
    }

    pub const fn vlmul_encoding(self) -> u8 {
        (self.0 & 0b111) as u8
    }

    pub const fn tail_agnostic(self) -> bool {
        (self.0 & (1 << 6)) != 0
    }

    pub const fn mask_agnostic(self) -> bool {
        (self.0 & (1 << 7)) != 0
    }

    pub fn lmul(self) -> VectorLmul {
        match self.vlmul_encoding() {
            0b000 => VectorLmul::M1,
            0b001 => VectorLmul::M2,
            0b010 => VectorLmul::M4,
            0b011 => VectorLmul::M8,
            0b101 => VectorLmul::Mf8,
            0b110 => VectorLmul::Mf4,
            0b111 => VectorLmul::Mf2,
            0b100 => unreachable!("VectorTypeImmediate rejects reserved VLMUL=0b100"),
            _ => unreachable!(),
        }
    }

    pub fn from_fields(
        sew_bits: u16,
        lmul: VectorLmul,
        tail_agnostic: bool,
        mask_agnostic: bool,
    ) -> Result<Self, String> {
        let vsew = match sew_bits {
            8 => 0,
            16 => 1,
            32 => 2,
            64 => 3,
            other => {
                return Err(format!(
                    "unsupported SEW {other}; ratified vtypei encodes 8, 16, 32, or 64 bits"
                ));
            }
        };
        let raw = (u32::from(mask_agnostic) << 7)
            | (u32::from(tail_agnostic) << 6)
            | ((vsew as u32) << 3)
            | u32::from(lmul.encoding());
        Self::new(raw)
    }
}

impl ValidatedValue<u32> for VectorTypeImmediate {
    const MIN: u32 = 0;
    const MAX: u32 = 0xff;
    type Error = String;

    fn new(value: u32) -> Result<Self, Self::Error> {
        if value > Self::MAX {
            return Err(format!(
                "vtypei {value:#x} sets reserved bits above architectural bit 7"
            ));
        }
        let vsew = (value >> 3) & 0b111;
        if vsew > 0b011 {
            return Err(format!("vtypei {value:#x} uses reserved VSEW={vsew:03b}"));
        }
        let vlmul = value & 0b111;
        if vlmul == 0b100 {
            return Err(format!("vtypei {value:#x} uses reserved VLMUL=0b100"));
        }
        Ok(Self(value))
    }

    fn get(&self) -> u32 {
        self.0
    }

    fn set(&mut self, value: u32) -> Result<(), Self::Error> {
        *self = Self::new(value)?;
        Ok(())
    }
}

impl MemoryAware for VectorTypeImmediate {
    fn is_memory_aware() -> bool {
        false
    }
}

fn probability<R: rand::Rng>(rng: &mut R, value: f64) -> bool {
    if !value.is_finite() || value <= 0.0 {
        false
    } else if value >= 1.0 {
        true
    } else {
        rng.random_range(0.0..1.0) < value
    }
}

fn validate_vector_config(config: &RandomConfig) -> Result<(), RandomGenerationError> {
    let vector = &config.vector_execution_config;
    if !vector.state_enabled {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            "vector_execution_config.state_enabled must be true",
        ));
    }
    if vector.vlen_bits < 32 || !vector.vlen_bits.is_power_of_two() {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            format!(
                "vector_execution_config.vlen_bits={} must be a power of two of at least 32",
                vector.vlen_bits
            ),
        ));
    }
    if !matches!(vector.elen_bits, 8 | 16 | 32 | 64) {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            format!(
                "vector_execution_config.elen_bits={} must be one of 8, 16, 32, or 64",
                vector.elen_bits
            ),
        ));
    }
    if vector.vlen_bits < u32::from(vector.elen_bits) {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            format!(
                "VLEN {} is smaller than ELEN {}",
                vector.vlen_bits, vector.elen_bits
            ),
        ));
    }
    if vector.sew_bits.is_empty() {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            "vector_execution_config.sew_bits must explicitly list at least one SEW",
        ));
    }
    if vector.lmul_values.is_empty() {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            "vector_execution_config.lmul_values must explicitly list at least one LMUL",
        ));
    }
    let (min_vl, max_vl) = vector.active_element_count_range;
    if min_vl > max_vl || min_vl == 0 {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            format!(
                "vector_execution_config.active_element_count_range={min_vl}..={max_vl} must satisfy 1 <= min <= max"
            ),
        ));
    }
    for (field, value) in [
        (
            "tail_agnostic_probability",
            vector.tail_agnostic_probability,
        ),
        (
            "mask_agnostic_probability",
            vector.mask_agnostic_probability,
        ),
        (
            "masked_operation_probability",
            vector.masked_operation_probability,
        ),
    ] {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(RandomGenerationError::new(
                "VectorTypeImmediate",
                format!(
                    "vector_execution_config.{field} must be finite and in [0, 1], got {value}"
                ),
            ));
        }
    }
    Ok(())
}

fn legal_candidates(
    config: &RandomConfig,
) -> Result<Vec<(u16, VectorLmul)>, RandomGenerationError> {
    validate_vector_config(config)?;
    let vector = &config.vector_execution_config;
    let min_vl = u64::from(vector.active_element_count_range.0);
    let mut candidates = Vec::new();
    for &sew in &vector.sew_bits {
        if !matches!(sew, 8 | 16 | 32 | 64) || sew > vector.elen_bits {
            continue;
        }
        for &lmul in &vector.lmul_values {
            let (numerator, denominator) = lmul.ratio();
            // Fractional LMUL values below SEW_MIN/ELEN are reserved. With
            // SEW_MIN=8 this is equivalent to LMUL >= SEW/ELEN for the active
            // SEW and is the stronger condition needed for a nonzero VLMAX.
            if u64::from(sew) * u64::from(denominator)
                > u64::from(vector.elen_bits) * u64::from(numerator)
            {
                continue;
            }
            let vlmax = u64::from(vector.vlen_bits) * u64::from(numerator)
                / (u64::from(sew) * u64::from(denominator));
            if vlmax >= min_vl {
                candidates.push((sew, lmul));
            }
        }
    }
    candidates.sort_by_key(|(sew, lmul)| (*sew, lmul.encoding()));
    candidates.dedup();
    if candidates.is_empty() {
        return Err(RandomGenerationError::new(
            "VectorTypeImmediate",
            format!(
                "no legal SEW/LMUL pair satisfies VLEN={}, ELEN={}, requested SEW={:?}, LMUL={:?}, and minimum VL={}",
                vector.vlen_bits,
                vector.elen_bits,
                vector.sew_bits,
                vector.lmul_values,
                vector.active_element_count_range.0
            ),
        ));
    }
    Ok(candidates)
}

impl Random for VectorTypeImmediate {
    type Output = Self;

    fn random_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<Self::Output, RandomGenerationError> {
        config.validate()?;
        let candidates = legal_candidates(config)?;
        let (sew, lmul) = if should_prefer_edge_case(rng, config, candidates.len() > 1) {
            if rng.random::<bool>() {
                candidates[0]
            } else {
                *candidates.last().expect("nonempty vector candidate set")
            }
        } else {
            *candidates
                .choose(rng)
                .expect("nonempty vector candidate set")
        };
        let vector = &config.vector_execution_config;
        Self::from_fields(
            sew,
            lmul,
            probability(rng, vector.tail_agnostic_probability),
            probability(rng, vector.mask_agnostic_probability),
        )
        .map_err(|error| RandomGenerationError::new("VectorTypeImmediate", error))
    }
}

impl NumericOperandMutation for VectorTypeImmediate {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> bool {
        let Ok(next) = Self::random_with_rng(rng, config) else {
            return false;
        };
        let changed = *self != next;
        *self = next;
        changed
    }
}

impl AsmEncode for VectorTypeImmediate {
    fn encode_asm(&self) -> String {
        format!(
            "e{}, {}, {}, {}",
            self.sew_bits(),
            self.lmul().mnemonic(),
            if self.tail_agnostic() { "ta" } else { "tu" },
            if self.mask_agnostic() { "ma" } else { "mu" },
        )
    }
}

impl AsmDecode for VectorTypeImmediate {
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        let trimmed = input.trim();
        if !trimmed.contains(',') {
            if let Ok(raw) = crate::parse_asm_u64_literal(trimmed) {
                let raw = u32::try_from(raw).map_err(|_| {
                    AsmParseError::invalid_operand(
                        "VectorTypeImmediate",
                        format!("numeric vtypei `{trimmed}` does not fit u32"),
                    )
                })?;
                return Self::new(raw)
                    .map_err(|error| AsmParseError::invalid_operand("VectorTypeImmediate", error));
            }
        }

        let parts = trimmed
            .split(',')
            .map(|part| part.trim().to_ascii_lowercase())
            .collect::<Vec<_>>();
        if parts.len() != 4 {
            return Err(AsmParseError::invalid_operand(
                "VectorTypeImmediate",
                format!("expected `e<SEW>, m<LMUL>, ta|tu, ma|mu`, got `{trimmed}`"),
            ));
        }
        let sew = parts[0]
            .strip_prefix('e')
            .and_then(|value| value.parse::<u16>().ok())
            .ok_or_else(|| {
                AsmParseError::invalid_operand(
                    "VectorTypeImmediate",
                    format!("invalid SEW token `{}`", parts[0]),
                )
            })?;
        let lmul = match parts[1].as_str() {
            "mf8" => VectorLmul::Mf8,
            "mf4" => VectorLmul::Mf4,
            "mf2" => VectorLmul::Mf2,
            "m1" => VectorLmul::M1,
            "m2" => VectorLmul::M2,
            "m4" => VectorLmul::M4,
            "m8" => VectorLmul::M8,
            other => {
                return Err(AsmParseError::invalid_operand(
                    "VectorTypeImmediate",
                    format!("invalid LMUL token `{other}`"),
                ));
            }
        };
        let tail_agnostic = match parts[2].as_str() {
            "ta" => true,
            "tu" => false,
            other => {
                return Err(AsmParseError::invalid_operand(
                    "VectorTypeImmediate",
                    format!("invalid tail policy `{other}`"),
                ));
            }
        };
        let mask_agnostic = match parts[3].as_str() {
            "ma" => true,
            "mu" => false,
            other => {
                return Err(AsmParseError::invalid_operand(
                    "VectorTypeImmediate",
                    format!("invalid mask policy `{other}`"),
                ));
            }
        };
        Self::from_fields(sew, lmul, tail_agnostic, mask_agnostic)
            .map_err(|error| AsmParseError::invalid_operand("VectorTypeImmediate", error))
    }
}

impl std::fmt::Display for VectorTypeImmediate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl std::str::FromStr for VectorTypeImmediate {
    type Err = AsmParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::decode_asm(s)
    }
}
