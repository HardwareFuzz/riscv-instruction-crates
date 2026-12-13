//! Deterministic, release-stable pseudo-random source.
//!
//! SplitMix64 is used instead of the `rand` crate so a persisted seed always
//! rebuilds the identical program, independent of the `rand` version in use.

#[derive(Clone)]
pub struct SplitMix64 {
    state: u64,
}

/// Stable, domain-separated derivation for a generation substream.
///
/// Keep this independent of Rust's `Hash` implementations so a persisted
/// tuple reproduces the same stream across processes, platforms and compiler
/// versions. `root_seed` is the program request seed; callers should pass
/// stable logical fragment and slot IDs, never instruction positions.
pub fn derive_subseed(
    root_seed: u64,
    fragment_id: u64,
    hart: u32,
    slot_id: u64,
    attempt: u32,
) -> u64 {
    fn avalanche(mut value: u64) -> u64 {
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    // Each field is mixed separately with a fixed domain tag. This avoids
    // ambiguous concatenations (for example (1, 23) versus (12, 3)).
    let mut state = avalanche(root_seed ^ 0x4D48_5F52_4E47_5F31);
    for (tag, value) in [
        (0x4652_4147_4D45_4E54, fragment_id),
        (0x4841_5254_0000_0000, u64::from(hart)),
        (0x534C_4F54_0000_0000, slot_id),
        (0x4154_5445_4D50_5400, u64::from(attempt)),
    ] {
        state = avalanche(state ^ avalanche(value ^ tag));
    }
    state
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Start a deterministic isolated stream for one fragment/hart/slot
    /// attempt. The SplitMix64 stream algorithm itself is unchanged.
    pub fn isolated(
        root_seed: u64,
        fragment_id: u64,
        hart: u32,
        slot_id: u64,
        attempt: u32,
    ) -> Self {
        Self::new(derive_subseed(
            root_seed,
            fragment_id,
            hart,
            slot_id,
            attempt,
        ))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform value in `[0, bound)`. `bound` must be nonzero.
    pub fn below(&mut self, bound: u64) -> u64 {
        assert!(bound > 0, "bound must be nonzero");
        self.next_u64() % bound
    }

    pub fn index(&mut self, len: usize) -> usize {
        (self.below(len as u64)) as usize
    }

    pub fn pick<'a, T>(&mut self, values: &'a [T]) -> &'a T {
        &values[self.index(values.len())]
    }

    /// Inclusive range sample.
    pub fn range(&mut self, min: u64, max: u64) -> u64 {
        if max <= min {
            return min;
        }
        min + self.below(max - min + 1)
    }

    /// A mixed value used as an input constant, never as a predicted result.
    pub fn constant(&mut self) -> u64 {
        self.next_u64()
    }
}
