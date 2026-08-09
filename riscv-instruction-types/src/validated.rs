//! Shared validated-value sampling and numeric-mutation algorithms.
//!
//! Derive-generated and handwritten operand types use these helpers so edge
//! bias, configured range intersection, forbidden values and mutation behavior
//! remain consistent across the public type system.

use rand::seq::IndexedRandom as _;

use crate::{
    GenerationSelectionMode, NumericOperandMutation, RandomConfig, RandomGenerationError,
    ScalarFloatingPointFormat, ScalarFloatingPointNanPayloadPattern, ScalarFloatingPointNanSign,
    ScalarFloatingPointValuePattern, ScalarIntegerValuePattern,
};

fn stable_domain_salt(domain: &str) -> u64 {
    domain.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Select one member from a semantic candidate domain.
///
/// In random mode this consumes the caller's seeded RNG. In coverage-cycle mode the result is a
/// stable permutation of `cycle_index % candidate_count`, so consecutive audit attempts cover
/// every candidate in a domain without relying on probabilistic sampling.
pub fn choose_generation_candidate_index<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig,
    candidate_count: usize,
    domain: &str,
) -> usize {
    assert!(candidate_count > 0, "candidate domains must be nonempty");
    match config.generation_coverage_config.selection_mode {
        GenerationSelectionMode::Random => rng.random_range(0..candidate_count),
        GenerationSelectionMode::CoverageCycle => {
            let count = u64::try_from(candidate_count).expect("candidate count must fit u64");
            let offset = stable_domain_salt(domain) % count;
            usize::try_from(
                config
                    .generation_coverage_config
                    .cycle_index
                    .wrapping_add(offset)
                    % count,
            )
            .expect("coverage candidate index must fit usize")
        }
    }
}

impl NumericOperandMutation for bool {
    fn mutate_numeric_operands<R: rand::Rng>(
        &mut self,
        rng: &mut R,
        _config: &RandomConfig,
    ) -> bool {
        let original = *self;
        *self = rng.random();
        *self != original
    }
}

pub fn should_prefer_edge_case<R: rand::Rng>(
    rng: &mut R,
    config: &RandomConfig,
    candidates_available: bool,
) -> bool {
    if !candidates_available {
        return false;
    }

    let probability = config.edge_case_probability;
    if !probability.is_finite() || probability <= 0.0 {
        false
    } else if probability >= 1.0 {
        true
    } else {
        rng.random_range(0.0..1.0) < probability
    }
}

pub fn sample_signed_value<R: rand::Rng>(
    rng: &mut R,
    min: i64,
    max: i64,
    bits: u8,
    config: &RandomConfig,
) -> i64 {
    let patterns = signed_pattern_candidates(min, max, bits, config);
    if should_prefer_edge_case(rng, config, !patterns.is_empty()) {
        let pattern_index = choose_generation_candidate_index(
            rng,
            config,
            patterns.len(),
            "scalar-signed-value-pattern",
        );
        let (pattern, candidates) = &patterns[pattern_index];
        if *pattern == ScalarIntegerValuePattern::SeededHighEntropy {
            return random_signed_inclusive(rng, min, max);
        }
        let value_index = choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "scalar-signed-value-within-pattern",
        );
        return candidates[value_index];
    }
    random_signed_inclusive(rng, min, max)
}

pub fn sample_unsigned_value<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> u64 {
    let patterns = unsigned_pattern_candidates(min, max, bits, config);
    if should_prefer_edge_case(rng, config, !patterns.is_empty()) {
        let pattern_index = choose_generation_candidate_index(
            rng,
            config,
            patterns.len(),
            "scalar-unsigned-value-pattern",
        );
        let (pattern, candidates) = &patterns[pattern_index];
        if *pattern == ScalarIntegerValuePattern::SeededHighEntropy {
            return random_unsigned_inclusive(rng, min, max);
        }
        let value_index = choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "scalar-unsigned-value-within-pattern",
        );
        return candidates[value_index];
    }
    random_unsigned_inclusive(rng, min, max)
}

fn random_signed_inclusive<R: rand::Rng>(rng: &mut R, min: i64, max: i64) -> i64 {
    if min == max {
        min
    } else {
        rng.random_range(min..=max)
    }
}

fn random_unsigned_inclusive<R: rand::Rng>(rng: &mut R, min: u64, max: u64) -> u64 {
    if min == max {
        min
    } else {
        rng.random_range(min..=max)
    }
}

fn integer_width_mask(bits: u8) -> u64 {
    match bits {
        0 => 0,
        64.. => u64::MAX,
        _ => (1u64 << bits) - 1,
    }
}

fn architectural_power_boundaries(bits: u8) -> impl Iterator<Item = u8> {
    [1u8, 2, 3, 4, 5, 6, 7, 8, 11, 12, 15, 16, 31, 32, 63]
        .into_iter()
        .filter(move |exponent| *exponent < bits)
}

fn sign_extend_narrow_to_width(value: u64, narrow_bits: u8, width_bits: u8) -> Option<u64> {
    if narrow_bits == 0 || narrow_bits > width_bits || width_bits == 0 {
        return None;
    }
    let narrow_mask = integer_width_mask(narrow_bits);
    let width_mask = integer_width_mask(width_bits);
    let narrow = value & narrow_mask;
    let sign_bit = 1u64 << (narrow_bits - 1);
    Some(if narrow & sign_bit == 0 {
        narrow
    } else {
        narrow | (width_mask ^ narrow_mask)
    })
}

/// Return every deterministic raw candidate belonging to one generic scalar value class.
///
/// Values are always masked to `bits`, sorted, and deduplicated. An empty result means that the
/// class is inapplicable to that width (for example RV64 high-word noise at 32 bits). The
/// high-entropy class is represented by a placeholder here because its concrete value must be
/// drawn from the caller's seeded RNG.
pub fn scalar_integer_values_for_pattern(pattern: ScalarIntegerValuePattern, bits: u8) -> Vec<u64> {
    let mask = integer_width_mask(bits);
    let sign_bit = bits.checked_sub(1).map_or(0, |shift| 1u64 << shift);
    let mut values = match pattern {
        ScalarIntegerValuePattern::Zero => vec![0],
        ScalarIntegerValuePattern::One | ScalarIntegerValuePattern::LeastSignificantOne => vec![1],
        ScalarIntegerValuePattern::NegativeOne | ScalarIntegerValuePattern::AllOnes => vec![mask],
        ScalarIntegerValuePattern::SignedMinimum
        | ScalarIntegerValuePattern::MostSignificantOne => vec![sign_bit],
        ScalarIntegerValuePattern::SignedMaximum => vec![sign_bit.saturating_sub(1)],
        ScalarIntegerValuePattern::SignedBoundaryNeighbors => vec![
            sign_bit.saturating_sub(2),
            sign_bit.saturating_sub(1),
            sign_bit,
            sign_bit.saturating_add(1) & mask,
        ],
        ScalarIntegerValuePattern::AlternatingBitsLow => {
            vec![0x5555_5555_5555_5555 & mask]
        }
        ScalarIntegerValuePattern::AlternatingBitsHigh => {
            vec![0xaaaa_aaaa_aaaa_aaaa & mask]
        }
        ScalarIntegerValuePattern::SparseBits => vec![0x8000_0100_0010_0001 & mask],
        ScalarIntegerValuePattern::DenseBits => vec![0xfffe_ffff_feff_ff7f & mask],
        ScalarIntegerValuePattern::PowerOfTwoNeighborhood => architectural_power_boundaries(bits)
            .flat_map(|exponent| {
                let power = 1u64 << exponent;
                [power - 1, power, power.saturating_add(1) & mask]
            })
            .collect(),
        ScalarIntegerValuePattern::SmallSignedMagnitudes => vec![
            2,
            3,
            4,
            7,
            8,
            mask.wrapping_sub(1),
            mask.wrapping_sub(2),
            mask.wrapping_sub(3),
            mask.wrapping_sub(6),
            mask.wrapping_sub(7),
        ],
        ScalarIntegerValuePattern::ByteBoundaryNeighborhood => {
            vec![0x7e, 0x7f, 0x80, 0x81, 0xfe, 0xff, 0x100, 0x101]
        }
        ScalarIntegerValuePattern::HalfwordBoundaryNeighborhood => vec![
            0x7ffe, 0x7fff, 0x8000, 0x8001, 0xfffe, 0xffff, 0x1_0000, 0x1_0001,
        ],
        ScalarIntegerValuePattern::WordBoundaryNeighborhood => vec![
            0x7fff_fffe,
            0x7fff_ffff,
            0x8000_0000,
            0x8000_0001,
            0xffff_fffe,
            0xffff_ffff,
            0x1_0000_0000,
            0x1_0000_0001,
        ],
        ScalarIntegerValuePattern::SignExtendedNarrow => [
            (0x80, 8),
            (0x81, 8),
            (0xfe, 8),
            (0x8000, 16),
            (0x8001, 16),
            (0xfffe, 16),
            (0x8000_0000, 32),
            (0x8000_0001, 32),
            (0xffff_fffe, 32),
        ]
        .into_iter()
        .filter_map(|(value, narrow_bits)| sign_extend_narrow_to_width(value, narrow_bits, bits))
        .collect(),
        ScalarIntegerValuePattern::ZeroExtendedNarrow => vec![
            0x7f,
            0x80,
            0xff,
            0x7fff,
            0x8000,
            0xffff,
            0x7fff_ffff,
            0x8000_0000,
            0xffff_ffff,
        ],
        ScalarIntegerValuePattern::CarryPropagation => [8u8, 16, 24, 32, 48, 56]
            .into_iter()
            .filter(|boundary| *boundary < bits)
            .flat_map(|boundary| {
                let first_clear = 1u64 << boundary;
                let lower_ones = first_clear - 1;
                [lower_ones.saturating_sub(1), lower_ones, first_clear]
            })
            .collect(),
        ScalarIntegerValuePattern::WalkingOne => (0..bits).map(|bit| 1u64 << bit).collect(),
        ScalarIntegerValuePattern::WalkingZero => {
            (0..bits).map(|bit| mask ^ (1u64 << bit)).collect()
        }
        ScalarIntegerValuePattern::ByteLaneSentinel => vec![
            0x0001_0203_0405_0607,
            0x0706_0504_0302_0100,
            0x0123_4567_89ab_cdef,
            0xfedc_ba98_7654_3210,
        ],
        ScalarIntegerValuePattern::SeededHighEntropy => vec![0],
        ScalarIntegerValuePattern::Rv64LowWordWithHighWordNoise if bits == 64 => vec![
            0xa5a5_5a5a_0000_0000,
            0x5a5a_a5a5_7fff_ffff,
            0xa5a5_5a5a_8000_0000,
            0x5a5a_a5a5_ffff_ffff,
        ],
        ScalarIntegerValuePattern::Rv64LowWordWithHighWordNoise => Vec::new(),
    };
    values.retain(|value| *value <= mask);
    values.sort_unstable();
    values.dedup();
    values
}

/// Classify a full-width raw integer value using the exact same authoritative domains as the
/// generator. The high-entropy class is the fallback only when no deterministic class matches.
pub fn classify_scalar_integer_value(value: u64, bits: u8) -> Vec<ScalarIntegerValuePattern> {
    let raw = value & integer_width_mask(bits);
    let mut classes = ScalarIntegerValuePattern::ALL
        .into_iter()
        .filter(|pattern| {
            !matches!(
                pattern,
                ScalarIntegerValuePattern::SeededHighEntropy
                    | ScalarIntegerValuePattern::Rv64LowWordWithHighWordNoise
            ) && scalar_integer_values_for_pattern(*pattern, bits).contains(&raw)
        })
        .collect::<Vec<_>>();
    if bits == 64 {
        let high = raw >> 32;
        let low = raw & u64::from(u32::MAX);
        if high != 0
            && high != u64::from(u32::MAX)
            && matches!(low, 0 | 0x7fff_ffff | 0x8000_0000 | 0xffff_ffff)
        {
            classes.push(ScalarIntegerValuePattern::Rv64LowWordWithHighWordNoise);
        }
    }
    if classes.is_empty() {
        classes.push(ScalarIntegerValuePattern::SeededHighEntropy);
    }
    classes
}

fn signed_pattern_candidates(
    min: i64,
    max: i64,
    bits: u8,
    config: &RandomConfig,
) -> Vec<(ScalarIntegerValuePattern, Vec<i64>)> {
    config
        .scalar_integer_execution_config
        .generic_value_patterns
        .iter()
        .copied()
        .filter_map(|pattern| {
            if pattern == ScalarIntegerValuePattern::SeededHighEntropy {
                return Some((pattern, vec![min]));
            }
            let mut values = scalar_integer_values_for_pattern(pattern, bits)
                .into_iter()
                .map(|value| sign_extend(value, bits))
                .filter(|value| *value >= min && *value <= max)
                .collect::<Vec<_>>();
            if pattern == ScalarIntegerValuePattern::SignedBoundaryNeighbors {
                values.extend(
                    [min, min.saturating_add(1), max.saturating_sub(1), max]
                        .into_iter()
                        .filter(|value| *value >= min && *value <= max),
                );
            }
            values.sort_unstable();
            values.dedup();
            (!values.is_empty()).then_some((pattern, values))
        })
        .collect()
}

fn unsigned_pattern_candidates(
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> Vec<(ScalarIntegerValuePattern, Vec<u64>)> {
    config
        .scalar_integer_execution_config
        .generic_value_patterns
        .iter()
        .copied()
        .filter_map(|pattern| {
            if pattern == ScalarIntegerValuePattern::SeededHighEntropy {
                return Some((pattern, vec![min]));
            }
            let mut values = scalar_integer_values_for_pattern(pattern, bits)
                .into_iter()
                .filter(|value| *value >= min && *value <= max)
                .collect::<Vec<_>>();
            if pattern == ScalarIntegerValuePattern::SignedBoundaryNeighbors {
                values.extend(
                    [min, min.saturating_add(1), max.saturating_sub(1), max]
                        .into_iter()
                        .filter(|value| *value >= min && *value <= max),
                );
            }
            values.sort_unstable();
            values.dedup();
            (!values.is_empty()).then_some((pattern, values))
        })
        .collect()
}

pub fn sample_shamt_value<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3, 4];

    if bits > 0 && bits < 64 {
        let max_bits = (1u64 << bits) - 1;
        let half = 1u64 << (bits.saturating_sub(1));
        candidates.extend_from_slice(&[
            max_bits,
            max_bits.saturating_sub(1),
            half,
            half.saturating_sub(1),
            max_bits / 2,
        ]);
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if should_prefer_edge_case(rng, config, !candidates.is_empty()) {
        return candidates[choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "shift-amount-edge",
        )];
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_compressed_signed_immediate<R: rand::Rng>(
    rng: &mut R,
    min: i64,
    max: i64,
    bits: u8,
    config: &RandomConfig,
) -> i64 {
    let mut candidates = vec![0i64, 1, -1, 2, -2, 4, -4, 8, -8, 16, -16];

    if bits > 0 && bits <= 63 {
        let high = (1i64 << (bits - 1)) - 1;
        let low = -(1i64 << (bits - 1));
        candidates.extend_from_slice(&[low, low + 1, high - 1, high]);
    }

    for step in [2i64, 4, 8, 16] {
        for &mul in &[1i64, -1] {
            let v = step * mul;
            candidates.push(v);
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if should_prefer_edge_case(rng, config, !candidates.is_empty()) {
        return candidates[choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "compressed-signed-immediate-edge",
        )];
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_compressed_unsigned_immediate<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3, 4, 8, 16, 32, 64];

    if bits > 0 && bits < 64 {
        let max_bits = (1u64 << bits) - 1;
        candidates.extend_from_slice(&[max_bits, max_bits.saturating_sub(1)]);
    }

    for step in [2u64, 4, 8, 16] {
        candidates.push(step);
        candidates.push(step.saturating_mul(2));
    }

    candidates.retain(|v| *v >= min && *v <= max);
    candidates.sort_unstable();
    candidates.dedup();

    if should_prefer_edge_case(rng, config, !candidates.is_empty()) {
        return candidates[choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "compressed-unsigned-immediate-edge",
        )];
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub(crate) fn sign_extend(value: u64, bits: u8) -> i64 {
    if bits == 0 || bits >= 64 {
        return value as i64;
    }
    let sign_bit = 1u64 << (bits - 1);
    let mask = (1u64 << bits) - 1;
    let v = value & mask;
    if v & sign_bit != 0 {
        (v | (!mask)) as i64
    } else {
        v as i64
    }
}

pub fn sample_vector_signed_immediate<R: rand::Rng>(
    rng: &mut R,
    min: i64,
    max: i64,
    bits: u8,
    config: &RandomConfig,
) -> i64 {
    let mut candidates = vec![0i64, 1, -1, 2, -2];
    if bits > 0 && bits < 64 {
        let max_val = (1i64 << (bits - 1)) - 1;
        let min_val = -(1i64 << (bits - 1));
        for &v in &[min_val, min_val + 1, max_val - 1, max_val] {
            candidates.push(v);
        }
        let mask = (1u64 << bits) - 1;
        let patterns = [0x55u64, 0xAAu64, mask, mask.saturating_sub(1)];
        for &pat in &patterns {
            candidates.push(sign_extend(pat, bits));
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);

    if should_prefer_edge_case(rng, config, !candidates.is_empty()) {
        return candidates[choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "vector-signed-immediate-edge",
        )];
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

pub fn sample_vector_unsigned_immediate<R: rand::Rng>(
    rng: &mut R,
    min: u64,
    max: u64,
    bits: u8,
    config: &RandomConfig,
) -> u64 {
    let mut candidates = vec![0u64, 1, 2, 3];
    if bits > 0 && bits < 64 {
        let max_val = (1u64 << bits) - 1;
        candidates.push(max_val);
        candidates.push(max_val.saturating_sub(1));
        let mask = max_val;
        let patterns = [0x55u64, 0xAAu64, 0x0Fu64, 0xF0u64];
        for &pat in &patterns {
            candidates.push(pat & mask);
        }
    }

    candidates.retain(|v| *v >= min && *v <= max);

    if should_prefer_edge_case(rng, config, !candidates.is_empty()) {
        return candidates[choose_generation_candidate_index(
            rng,
            config,
            candidates.len(),
            "vector-unsigned-immediate-edge",
        )];
    }

    if min == max {
        return min;
    }
    rng.random_range(min..=max)
}

fn format_f64_nan_payload(mantissa: u64, quiet: bool, negative: bool) -> u64 {
    let mut payload = mantissa & 0x000f_ffff_ffff_ffff;
    if quiet {
        payload |= 0x0008_0000_0000_0000;
    } else {
        payload &= !0x0008_0000_0000_0000;
        payload |= 1;
    }
    let sign = u64::from(negative) << 63;
    sign | 0x7ff0_0000_0000_0000 | payload
}

pub fn sample_float_bits<R: rand::Rng>(rng: &mut R, width_bits: u8, config: &RandomConfig) -> u64 {
    if width_bits == 32 {
        let specials: [u32; 20] = [
            0x0000_0000, // +0.0
            0x8000_0000, // -0.0
            0x3f80_0000, // +1.0
            0xbf80_0000, // -1.0
            0x7f80_0000, // +Inf
            0xff80_0000, // -Inf
            0x7f7f_ffff, // largest finite
            0xff7f_ffff, // negative largest finite
            0x0080_0000, // positive smallest normal
            0x8080_0000, // negative smallest normal
            0x007f_ffff, // positive largest subnormal
            0x807f_ffff, // negative largest subnormal
            0x0000_0001, // positive smallest subnormal
            0x8000_0001, // negative smallest subnormal
            0x7fc0_0000, // canonical quiet NaN
            0xffc0_0000, // negative quiet NaN
            0x7fc0_0001, // quiet NaN with payload
            0x7f80_0001, // signaling NaN with minimum payload
            0xff80_0001, // negative signaling NaN
            0x3f7f_ffff, // immediately below +1.0
        ];

        if should_prefer_edge_case(rng, config, true) {
            return specials[choose_generation_candidate_index(
                rng,
                config,
                specials.len(),
                "float32-initialization-edge",
            )] as u64;
        }
        return rng.random::<u32>() as u64;
    }

    if width_bits == 64 {
        let specials: [u64; 20] = [
            0x0000_0000_0000_0000, // +0.0
            0x8000_0000_0000_0000, // -0.0
            0x3ff0_0000_0000_0000, // +1.0
            0xbff0_0000_0000_0000, // -1.0
            0x7ff0_0000_0000_0000, // +Inf
            0xfff0_0000_0000_0000, // -Inf
            0x7fef_ffff_ffff_ffff, // largest finite
            0xffef_ffff_ffff_ffff, // negative largest finite
            0x0010_0000_0000_0000, // positive smallest normal
            0x8010_0000_0000_0000, // negative smallest normal
            0x000f_ffff_ffff_ffff, // positive largest subnormal
            0x800f_ffff_ffff_ffff, // negative largest subnormal
            0x0000_0000_0000_0001, // positive smallest subnormal
            0x8000_0000_0000_0001, // negative smallest subnormal
            0x7ff8_0000_0000_0000, // canonical quiet NaN
            0xfff8_0000_0000_0000, // negative quiet NaN
            0x7ff8_0000_0000_0001, // quiet NaN with payload
            0x7ff0_0000_0000_0001, // signaling NaN with minimum payload
            0xfff0_0000_0000_0001, // negative signaling NaN
            0x3fef_ffff_ffff_ffff, // immediately below +1.0
        ];

        if should_prefer_edge_case(rng, config, true) {
            // Vary sign, quiet/signaling class, and payload instead of only
            // exercising one canonical NaN encoding.
            if rng.random_ratio(1, 5) {
                return format_f64_nan_payload(
                    rng.random::<u64>(),
                    rng.random::<bool>(),
                    rng.random::<bool>(),
                );
            }
            return specials[choose_generation_candidate_index(
                rng,
                config,
                specials.len(),
                "float64-initialization-edge",
            )];
        }
        return rng.random::<u64>();
    }

    rng.random::<u64>()
}

/// Sample one exact raw value for a fixed scalar floating-point format.
///
/// Unlike `sample_float_bits`, this API covers H, BF16, S, D, and Q and returns `u128` so Q values
/// are never truncated. NaN-box bits are deliberately not included here: FLH/FLW/FLD/FLQ source
/// construction applies architectural boxing when the raw value enters the register file.
pub fn sample_scalar_floating_point_bits<R: rand::Rng>(
    rng: &mut R,
    format: ScalarFloatingPointFormat,
    pattern: ScalarFloatingPointValuePattern,
) -> u128 {
    let (width, exponent_bits, fraction_bits) = match format {
        ScalarFloatingPointFormat::Binary16 => (16u32, 5u32, 10u32),
        ScalarFloatingPointFormat::BFloat16 => (16, 8, 7),
        ScalarFloatingPointFormat::Binary32 => (32, 8, 23),
        ScalarFloatingPointFormat::Binary64 => (64, 11, 52),
        ScalarFloatingPointFormat::Binary128 => (128, 15, 112),
    };
    let width_mask = if width == 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    };
    let sign = 1u128 << (width - 1);
    let exponent_ones = (1u128 << exponent_bits) - 1;
    let exponent_mask = exponent_ones << fraction_bits;
    let fraction_mask = (1u128 << fraction_bits) - 1;
    let exponent_bias = (1u128 << (exponent_bits - 1)) - 1;
    let positive_one = exponent_bias << fraction_bits;
    let positive_infinity = exponent_mask;
    let quiet_bit = 1u128 << (fraction_bits - 1);

    match pattern {
        ScalarFloatingPointValuePattern::PositiveZero => 0,
        ScalarFloatingPointValuePattern::NegativeZero => sign,
        ScalarFloatingPointValuePattern::PositiveOne => positive_one,
        ScalarFloatingPointValuePattern::NegativeOne => sign | positive_one,
        ScalarFloatingPointValuePattern::PositiveInfinity => positive_infinity,
        ScalarFloatingPointValuePattern::NegativeInfinity => sign | positive_infinity,
        ScalarFloatingPointValuePattern::MinSubnormal => 1,
        ScalarFloatingPointValuePattern::NegativeMinSubnormal => sign | 1,
        ScalarFloatingPointValuePattern::MaxSubnormal => fraction_mask,
        ScalarFloatingPointValuePattern::NegativeMaxSubnormal => sign | fraction_mask,
        ScalarFloatingPointValuePattern::MinNormal => 1u128 << fraction_bits,
        ScalarFloatingPointValuePattern::NegativeMinNormal => sign | (1u128 << fraction_bits),
        ScalarFloatingPointValuePattern::MaxFinite => {
            ((exponent_ones - 1) << fraction_bits) | fraction_mask
        }
        ScalarFloatingPointValuePattern::NegativeMaxFinite => {
            sign | ((exponent_ones - 1) << fraction_bits) | fraction_mask
        }
        ScalarFloatingPointValuePattern::PositiveHalf => (exponent_bias - 1) << fraction_bits,
        ScalarFloatingPointValuePattern::NegativeHalf => {
            sign | ((exponent_bias - 1) << fraction_bits)
        }
        ScalarFloatingPointValuePattern::PositiveTwo => (exponent_bias + 1) << fraction_bits,
        ScalarFloatingPointValuePattern::NegativeTwo => {
            sign | ((exponent_bias + 1) << fraction_bits)
        }
        ScalarFloatingPointValuePattern::PositiveOneBelow => positive_one - 1,
        ScalarFloatingPointValuePattern::PositiveOneAbove => positive_one + 1,
        ScalarFloatingPointValuePattern::NegativeOneTowardZero => sign | (positive_one - 1),
        ScalarFloatingPointValuePattern::NegativeOneAwayFromZero => sign | (positive_one + 1),
        ScalarFloatingPointValuePattern::QuietNan => exponent_mask | quiet_bit | 1,
        ScalarFloatingPointValuePattern::SignalingNan => exponent_mask | 1,
        ScalarFloatingPointValuePattern::RandomBits => rng.random::<u128>() & width_mask,
    }
}

/// Sample one raw scalar floating-point value with an explicit directed-NaN payload and sign.
///
/// For non-NaN value classes this is identical to [`sample_scalar_floating_point_bits`]. For
/// `QuietNan` and `SignalingNan`, the payload is the fraction field below the quiet/signaling
/// discriminator. `Minimum` therefore produces the architectural canonical qNaN, while an sNaN
/// uses payload bit zero so it cannot collapse into infinity.
pub fn sample_scalar_floating_point_bits_with_nan_strategy<R: rand::Rng>(
    rng: &mut R,
    format: ScalarFloatingPointFormat,
    pattern: ScalarFloatingPointValuePattern,
    payload_pattern: ScalarFloatingPointNanPayloadPattern,
    nan_sign: ScalarFloatingPointNanSign,
) -> u128 {
    if !pattern.is_nan() {
        return sample_scalar_floating_point_bits(rng, format, pattern);
    }

    let (width, exponent_bits, fraction_bits) = match format {
        ScalarFloatingPointFormat::Binary16 => (16u32, 5u32, 10u32),
        ScalarFloatingPointFormat::BFloat16 => (16, 8, 7),
        ScalarFloatingPointFormat::Binary32 => (32, 8, 23),
        ScalarFloatingPointFormat::Binary64 => (64, 11, 52),
        ScalarFloatingPointFormat::Binary128 => (128, 15, 112),
    };
    let sign_bit = 1u128 << (width - 1);
    let exponent_mask = ((1u128 << exponent_bits) - 1) << fraction_bits;
    let quiet_bit = 1u128 << (fraction_bits - 1);
    let payload_mask = quiet_bit - 1;
    let mut payload = match payload_pattern {
        ScalarFloatingPointNanPayloadPattern::Minimum => {
            if pattern == ScalarFloatingPointValuePattern::SignalingNan {
                1
            } else {
                0
            }
        }
        ScalarFloatingPointNanPayloadPattern::Maximum => payload_mask,
        ScalarFloatingPointNanPayloadPattern::Alternating => {
            0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaau128 & payload_mask
        }
        ScalarFloatingPointNanPayloadPattern::Random => rng.random::<u128>() & payload_mask,
    };
    if pattern == ScalarFloatingPointValuePattern::SignalingNan && payload == 0 {
        payload = 1;
    }

    let class_bit = if pattern == ScalarFloatingPointValuePattern::QuietNan {
        quiet_bit
    } else {
        0
    };
    let sign = if nan_sign == ScalarFloatingPointNanSign::Negative {
        sign_bit
    } else {
        0
    };
    sign | exponent_mask | class_bit | payload
}

pub fn sample_vector_pattern<R: rand::Rng>(
    rng: &mut R,
    elem_width_bits: u8,
    config: &RandomConfig,
) -> u64 {
    let mask = if elem_width_bits == 0 {
        0u64
    } else if elem_width_bits >= 64 {
        u64::MAX
    } else {
        (1u64 << elem_width_bits) - 1
    };
    if !should_prefer_edge_case(rng, config, true) {
        return rng.random::<u64>() & mask;
    }

    let high_bit = if elem_width_bits == 0 {
        0
    } else if elem_width_bits >= 64 {
        1u64 << 63
    } else {
        1u64 << (elem_width_bits - 1)
    };
    let patterns = [
        0,
        mask,
        1 & mask,
        high_bit,
        high_bit.saturating_sub(1),
        0x5555_5555_5555_5555 & mask,
        0xaaaa_aaaa_aaaa_aaaa & mask,
        0x0f0f_0f0f_0f0f_0f0f & mask,
        0xf0f0_f0f0_f0f0_f0f0 & mask,
        0x0101_0101_0101_0101 & mask,
    ];
    patterns[choose_generation_candidate_index(
        rng,
        config,
        patterns.len(),
        "vector-initialization-edge",
    )]
}

fn mutate_validated_i32<V, R>(value: &mut V, rng: &mut R, range_start: i32, range_end: i32) -> bool
where
    V: ValidatedValue<i32>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i32 = rng.random_range(-16..=16);
            current.saturating_add(delta)
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current.wrapping_neg(),
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1i32 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

fn mutate_validated_u32<V, R>(value: &mut V, rng: &mut R, range_start: u32, range_end: u32) -> bool
where
    V: ValidatedValue<u32>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i32 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u32)
            } else {
                current.saturating_sub((-delta) as u32)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1u32 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

pub(crate) fn mutate_validated_u16<V, R>(
    value: &mut V,
    rng: &mut R,
    range_start: u16,
    range_end: u16,
) -> bool
where
    V: ValidatedValue<u16>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i16 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u16)
            } else {
                current.saturating_sub((-delta) as u16)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=15u32);
            current ^ (1u16 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

pub(crate) fn mutate_validated_u8<V, R>(
    value: &mut V,
    rng: &mut R,
    range_start: u8,
    range_end: u8,
) -> bool
where
    V: ValidatedValue<u8>,
    R: rand::Rng,
{
    if range_start > range_end {
        return false;
    }

    let current = value.get();
    let strategy = rng.random_range(0u8..=4u8);
    let mut candidate = match strategy {
        0 => {
            let delta: i8 = rng.random_range(-16..=16);
            if delta >= 0 {
                current.saturating_add(delta as u8)
            } else {
                current.saturating_sub((-delta) as u8)
            }
        }
        1 => current.saturating_add(1),
        2 => current.saturating_sub(1),
        3 => current,
        _ => {
            let bit = rng.random_range(0u32..=7u32);
            current ^ (1u8 << bit)
        }
    };

    if candidate < range_start || candidate > range_end {
        candidate = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
    }

    if candidate == current {
        let random_value = if range_start == range_end {
            range_start
        } else {
            rng.random_range(range_start..=range_end)
        };
        if random_value == current {
            return false;
        }
        candidate = random_value;
    }

    if V::FORBIDDEN.contains(&candidate) {
        return false;
    }
    if V::ODD_ONLY && candidate % 2 == 0 {
        return false;
    }
    if let Some(multiple) = V::MULTIPLE_OF {
        if multiple != 0 && candidate % multiple != 0 {
            return false;
        }
    }

    value.set(candidate).is_ok()
}

pub fn mutate_validated_i32_with_config<V, R>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    is_memory_aware: bool,
) -> bool
where
    V: ValidatedValue<i32>,
    R: rand::Rng,
{
    let (mut min_val, mut max_val) = (V::MIN, V::MAX);
    if is_memory_aware {
        let (config_min, config_max) = config.memory_access_config.memory_offset_immediate_range;
        if config_min > min_val as i64 {
            min_val = config_min as i32;
        }
        if config_max < max_val as i64 {
            max_val = config_max as i32;
        }
    }

    mutate_validated_i32(value, rng, min_val, max_val)
}

pub fn mutate_validated_u32_with_config<V, R>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    is_memory_aware: bool,
) -> bool
where
    V: ValidatedValue<u32>,
    R: rand::Rng,
{
    let (mut min_val, mut max_val) = (V::MIN, V::MAX);
    if is_memory_aware {
        let (config_min, config_max) = config.memory_access_config.memory_offset_immediate_range;
        if config_min > min_val as i64 {
            min_val = config_min.max(0) as u32;
        }
        if config_max < max_val as i64 {
            if config_max < 0 {
                return false;
            }
            max_val = config_max as u32;
        }
    }

    mutate_validated_u32(value, rng, min_val, max_val)
}

fn configured_signed_random_bounds<V>(
    config: &RandomConfig,
) -> Result<(i64, i64), RandomGenerationError>
where
    V: ValidatedValueRandomRange<i32>,
{
    let (min_val, max_val) =
        <V as ValidatedValueRandomRange<i32>>::configured_random_range(config)?;
    Ok((min_val as i64, max_val as i64))
}

fn configured_unsigned_random_bounds<V>(
    config: &RandomConfig,
) -> Result<(u64, u64), RandomGenerationError>
where
    V: ValidatedValueRandomRange<u32>,
{
    let (min_val, max_val) =
        <V as ValidatedValueRandomRange<u32>>::configured_random_range(config)?;
    Ok((min_val as u64, max_val as u64))
}

fn signed_ceil_div(value: i64, divisor: i64) -> i64 {
    let quotient = value.div_euclid(divisor);
    quotient + i64::from(value.rem_euclid(divisor) != 0)
}

fn select_unexcluded_index<R: rand::Rng>(rng: &mut R, count: u64, excluded: &[u64]) -> Option<u64> {
    let allowed_count = count.checked_sub(excluded.len() as u64)?;
    if allowed_count == 0 {
        return None;
    }

    let mut index = rng.random_range(0..allowed_count);
    for &excluded_index in excluded {
        if excluded_index <= index {
            index += 1;
        } else {
            break;
        }
    }
    Some(index)
}

fn constrained_signed_value<V, R>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    min: i64,
    max: i64,
) -> Result<i32, RandomGenerationError>
where
    V: ValidatedValue<i32>,
    R: rand::Rng,
{
    let (first, last, step) = match V::MULTIPLE_OF {
        Some(multiple) => {
            let multiple = i64::from(multiple);
            if multiple <= 0 {
                return Err(RandomGenerationError::new(
                    ty_name,
                    format!("MULTIPLE_OF must be positive, got {multiple}"),
                ));
            }
            if V::ODD_ONLY && multiple % 2 == 0 {
                return Err(RandomGenerationError::new(
                    ty_name,
                    format!(
                        "range [{min}, {max}] has no odd value divisible by even multiple {multiple}"
                    ),
                ));
            }

            let mut first_factor = signed_ceil_div(min, multiple);
            let mut last_factor = max.div_euclid(multiple);
            let factor_step = if V::ODD_ONLY { 2 } else { 1 };
            if V::ODD_ONLY {
                if first_factor % 2 == 0 {
                    first_factor += 1;
                }
                if last_factor % 2 == 0 {
                    last_factor -= 1;
                }
            }
            (
                first_factor.saturating_mul(multiple),
                last_factor.saturating_mul(multiple),
                factor_step * multiple,
            )
        }
        None if V::ODD_ONLY => {
            let first = if min % 2 == 0 { min + 1 } else { min };
            let last = if max % 2 == 0 { max - 1 } else { max };
            (first, last, 2)
        }
        None => (min, max, 1),
    };

    if first > last {
        return Err(RandomGenerationError::new(
            ty_name,
            format!(
                "configured range [{min}, {max}] contains no value satisfying the declared constraints"
            ),
        ));
    }
    let count = u64::try_from((last - first) / step + 1).map_err(|_| {
        RandomGenerationError::new(ty_name, "constrained signed domain size overflowed")
    })?;
    let mut excluded = V::FORBIDDEN
        .iter()
        .copied()
        .map(i64::from)
        .filter(|value| *value >= first && *value <= last && (*value - first) % step == 0)
        .map(|value| ((value - first) / step) as u64)
        .collect::<Vec<_>>();
    excluded.sort_unstable();
    excluded.dedup();

    let value_at = |index: u64| first + i64::try_from(index).unwrap() * step;
    let mut edge_values = Vec::new();
    for index in [
        0,
        count.saturating_sub(1),
        1.min(count.saturating_sub(1)),
        count.saturating_sub(2),
        count / 2,
    ] {
        if !excluded.contains(&index) {
            edge_values.push(value_at(index));
        }
    }
    for candidate in [
        i64::from(i32::MIN),
        -0x8001,
        -0x8000,
        -0x801,
        -0x800,
        -0x81,
        -0x80,
        -2,
        -1,
        0,
        1,
        2,
        0x7f,
        0x80,
        0x7ff,
        0x800,
        0x7fff,
        0x8000,
        i64::from(i32::MAX),
    ] {
        if candidate >= first
            && candidate <= last
            && (candidate - first) % step == 0
            && !V::FORBIDDEN.contains(&(candidate as i32))
        {
            edge_values.push(candidate);
        }
    }
    edge_values.sort_unstable();
    edge_values.dedup();

    let selected = if should_prefer_edge_case(rng, config, !edge_values.is_empty()) {
        *edge_values.choose(rng).expect("nonempty edge-value set")
    } else {
        let index = select_unexcluded_index(rng, count, &excluded).ok_or_else(|| {
            RandomGenerationError::new(
                ty_name,
                format!(
                    "configured range [{min}, {max}] contains no value after forbidden values are removed"
                ),
            )
        })?;
        value_at(index)
    };
    i32::try_from(selected).map_err(|_| {
        RandomGenerationError::new(
            ty_name,
            format!("selected value {selected} does not fit the operand storage type"),
        )
    })
}

fn constrained_unsigned_value<V, R>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    min: u64,
    max: u64,
) -> Result<u32, RandomGenerationError>
where
    V: ValidatedValue<u32>,
    R: rand::Rng,
{
    let (first, last, step) = match V::MULTIPLE_OF {
        Some(multiple) => {
            let multiple = u64::from(multiple);
            if multiple == 0 {
                return Err(RandomGenerationError::new(
                    ty_name,
                    "MULTIPLE_OF must be positive, got 0",
                ));
            }
            if V::ODD_ONLY && multiple % 2 == 0 {
                return Err(RandomGenerationError::new(
                    ty_name,
                    format!(
                        "range [{min}, {max}] has no odd value divisible by even multiple {multiple}"
                    ),
                ));
            }

            let mut first_factor = min / multiple + u64::from(min % multiple != 0);
            let mut last_factor = max / multiple;
            let factor_step = if V::ODD_ONLY { 2 } else { 1 };
            if V::ODD_ONLY {
                if first_factor % 2 == 0 {
                    first_factor += 1;
                }
                if last_factor % 2 == 0 {
                    last_factor = last_factor.saturating_sub(1);
                }
            }
            (
                first_factor.saturating_mul(multiple),
                last_factor.saturating_mul(multiple),
                factor_step * multiple,
            )
        }
        None if V::ODD_ONLY => {
            let first = if min % 2 == 0 { min + 1 } else { min };
            let last = if max % 2 == 0 {
                max.saturating_sub(1)
            } else {
                max
            };
            (first, last, 2)
        }
        None => (min, max, 1),
    };

    if first > last {
        return Err(RandomGenerationError::new(
            ty_name,
            format!(
                "configured range [{min}, {max}] contains no value satisfying the declared constraints"
            ),
        ));
    }
    let count = (last - first) / step + 1;
    let mut excluded = V::FORBIDDEN
        .iter()
        .copied()
        .map(u64::from)
        .filter(|value| *value >= first && *value <= last && (*value - first) % step == 0)
        .map(|value| (value - first) / step)
        .collect::<Vec<_>>();
    excluded.sort_unstable();
    excluded.dedup();

    let value_at = |index: u64| first + index * step;
    let mut edge_values = Vec::new();
    for index in [
        0,
        count.saturating_sub(1),
        1.min(count.saturating_sub(1)),
        count.saturating_sub(2),
        count / 2,
    ] {
        if !excluded.contains(&index) {
            edge_values.push(value_at(index));
        }
    }
    for candidate in [
        0,
        1,
        2,
        3,
        0x7f,
        0x80,
        0xff,
        0x100,
        0x7ff,
        0x800,
        0xfff,
        0x1000,
        0x7fff,
        0x8000,
        0xffff,
        0x1_0000,
        0x7fff_ffff,
        0x8000_0000,
        0xffff_ffff,
    ] {
        if candidate >= first
            && candidate <= last
            && (candidate - first) % step == 0
            && !V::FORBIDDEN.contains(&(candidate as u32))
        {
            edge_values.push(candidate);
        }
    }
    edge_values.sort_unstable();
    edge_values.dedup();

    let selected = if should_prefer_edge_case(rng, config, !edge_values.is_empty()) {
        *edge_values.choose(rng).expect("nonempty edge-value set")
    } else {
        let index = select_unexcluded_index(rng, count, &excluded).ok_or_else(|| {
            RandomGenerationError::new(
                ty_name,
                format!(
                    "configured range [{min}, {max}] contains no value after forbidden values are removed"
                ),
            )
        })?;
        value_at(index)
    };
    u32::try_from(selected).map_err(|_| {
        RandomGenerationError::new(
            ty_name,
            format!("selected value {selected} does not fit the operand storage type"),
        )
    })
}

#[doc(hidden)]
pub fn random_validated_signed_with_sampler<V, R, S>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    sampler: S,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<i32> + ValidatedValueRandomRange<i32>,
    V::Error: ToString,
    R: rand::Rng,
    S: Fn(&mut R, i64, i64) -> i64,
{
    config.validate()?;
    let (min_val, max_val) = configured_signed_random_bounds::<V>(config)?;
    if min_val > max_val {
        return Err(RandomGenerationError::new(
            ty_name,
            format!("invalid combined range [{}, {}]", min_val, max_val),
        ));
    }

    let candidate = if V::MULTIPLE_OF.is_some() || V::ODD_ONLY || !V::FORBIDDEN.is_empty() {
        constrained_signed_value::<V, _>(rng, config, ty_name, min_val, max_val)?
    } else {
        sampler(rng, min_val, max_val) as i32
    };
    V::new(candidate).map_err(|error| RandomGenerationError::new(ty_name, error.to_string()))
}

pub(crate) fn mutate_validated_signed_with_sampler<V, R, S>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    sampler: S,
) -> bool
where
    V: ValidatedValue<i32> + ValidatedValueRandomRange<i32>,
    R: rand::Rng,
    S: Fn(&mut R, i64, i64) -> i64,
{
    let (min_val, max_val) = match configured_signed_random_bounds::<V>(config) {
        Ok(range) => range,
        Err(_) => return false,
    };
    if min_val > max_val {
        return false;
    }

    const MAX_ATTEMPTS: usize = 256;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_val, max_val) as i32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        if value.set(candidate).is_ok() {
            return true;
        }
    }

    false
}

#[doc(hidden)]
pub fn random_validated_unsigned_with_sampler<V, R, S>(
    rng: &mut R,
    config: &RandomConfig,
    ty_name: &'static str,
    sampler: S,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<u32> + ValidatedValueRandomRange<u32>,
    V::Error: ToString,
    R: rand::Rng,
    S: Fn(&mut R, u64, u64) -> u64,
{
    config.validate()?;
    let (min_u, max_u) = configured_unsigned_random_bounds::<V>(config)?;
    if min_u > max_u {
        return Err(RandomGenerationError::new(
            ty_name,
            format!("invalid combined range [{}, {}]", min_u, max_u),
        ));
    }

    let candidate = if V::MULTIPLE_OF.is_some() || V::ODD_ONLY || !V::FORBIDDEN.is_empty() {
        constrained_unsigned_value::<V, _>(rng, config, ty_name, min_u, max_u)?
    } else {
        sampler(rng, min_u, max_u) as u32
    };
    V::new(candidate).map_err(|error| RandomGenerationError::new(ty_name, error.to_string()))
}

pub(crate) fn mutate_validated_unsigned_with_sampler<V, R, S>(
    value: &mut V,
    rng: &mut R,
    config: &RandomConfig,
    sampler: S,
) -> bool
where
    V: ValidatedValue<u32> + ValidatedValueRandomRange<u32>,
    R: rand::Rng,
    S: Fn(&mut R, u64, u64) -> u64,
{
    let (min_u, max_u) = match configured_unsigned_random_bounds::<V>(config) {
        Ok(range) => range,
        Err(_) => return false,
    };
    if min_u > max_u {
        return false;
    }

    const MAX_ATTEMPTS: usize = 256;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = sampler(rng, min_u, max_u) as u32;
        if V::FORBIDDEN.contains(&candidate) {
            continue;
        }
        if V::ODD_ONLY && candidate % 2 == 0 {
            continue;
        }
        if let Some(multiple) = V::MULTIPLE_OF {
            if multiple != 0 && candidate % multiple != 0 {
                continue;
            }
        }
        if value.set(candidate).is_ok() {
            return true;
        }
    }

    false
}

pub(crate) fn random_validated_fixed_i32<V>(
    ty_name: &'static str,
    value: i32,
) -> Result<V, RandomGenerationError>
where
    V: ValidatedValue<i32>,
    V::Error: ToString,
{
    V::new(value).map_err(|err| RandomGenerationError::new(ty_name, err.to_string()))
}

pub(crate) fn mutate_validated_fixed_i32<V>(target: &mut V, value: i32) -> bool
where
    V: ValidatedValue<i32>,
{
    target.set(value).is_ok()
}

/// Common trait for validated value types
pub trait ValidatedValue<T: 'static> {
    const MIN: T;
    const MAX: T;
    const MULTIPLE_OF: Option<T> = None;
    const FORBIDDEN: &'static [T] = &[];
    const ODD_ONLY: bool = false;
    type Error;
    fn new(value: T) -> Result<Self, Self::Error>
    where
        Self: Sized;
    fn get(&self) -> T;
    fn set(&mut self, value: T) -> Result<(), Self::Error>;
}

/// Runtime hook describing how a validated newtype should derive its random range
/// from `RandomConfig`.
pub trait ValidatedValueRandomRange<T: 'static>: ValidatedValue<T> {
    fn configured_random_range(config: &RandomConfig) -> Result<(T, T), RandomGenerationError>;

    fn configured_random_value_allowed(_value: T, _config: &RandomConfig) -> bool {
        true
    }
}
