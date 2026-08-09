//! Batch generation from explicit extension/count plans.
//!
//! [`GenerationPlan`] separates target requests from capability-only enabled
//! extensions. This distinction matters for requirements such as `M -> Zmmul`:
//! a caller may enable `Zmmul` to satisfy a dependency without requesting a
//! second bucket of generated targets.
//!
//! Generation validates the entire extension set before sampling and retries
//! only within the requested target bucket. A failed or empty legal candidate
//! domain is returned as an error; requested counts are not silently reduced.
//!
//! # Basic use
//!
//! [`GenerationPlan::new`] accepts `(extension, count)` requests. The count is
//! exact: zero skips a bucket, while a positive count either produces that
//! many sequences or returns an error. [`GenerationPlan::uniform`] is a
//! convenience for assigning the same count to several target extensions.
//!
//! ```
//! use rand::{SeedableRng, rngs::StdRng};
//! use riscv_instruction::{
//!     GenerationOrder, GenerationPlan, RV64Extensions,
//!     generate_sequences_with_rng_filtered,
//! };
//! use riscv_instruction_types::{AsmEncode, RandomConfig};
//!
//! let plan = GenerationPlan::new([(RV64Extensions::I, 2)])
//!     .with_order(GenerationOrder::Sequential);
//! let config = RandomConfig::default();
//! let mut rng = StdRng::seed_from_u64(0x5eed);
//!
//! // Restrict this example to ADDI before sampling. Filtering never rewrites
//! // a sampled instruction and never changes the requested count.
//! let sequences = generate_sequences_with_rng_filtered(
//!     &mut rng,
//!     &plan,
//!     &config,
//!     &|mnemonic| mnemonic == "addi",
//! )?;
//!
//! assert_eq!(sequences.len(), 2);
//! assert!(sequences.iter().all(|sequence| {
//!     sequence.instruction.encode_asm().starts_with("addi ")
//! }));
//! # Ok::<(), riscv_instruction_types::RandomGenerationError>(())
//! ```
//!
//! # Random requests, exact targets, and enabled capabilities
//!
//! [`GenerationPlan::with_enabled_extensions`] adds capabilities used only for
//! validation and instruction-level dependency checks. It does not create an
//! output bucket. For example, a caller can request `M` targets and explicitly
//! enable `Zmmul` without also requesting any `Zmmul` targets. The generator
//! does not compute a transitive extension closure: every required capability
//! must be present in either the request keys or the capability-only list.
//!
//! [`GenerationPlan::with_required_instructions`] adds one exact target for
//! each `(extension, mnemonic)` entry before ordinary random-pressure buckets.
//! Exact targets are useful for deterministic catalog coverage and are not
//! counted toward a random request. They do not enable their own extension:
//! list that extension in a zero-count request or in
//! [`GenerationPlan::with_enabled_extensions`] when it is not already a
//! positive-count request key.
//!
//! # Reproducibility and retries
//!
//! The convenience [`generate_sequences`] and [`generate_instructions`]
//! functions use a fresh thread RNG. Use the `_with_rng` variants with a
//! seeded RNG when the exact run must be replayable. A legal target may still
//! fail operand or capsule construction for one draw; generation therefore
//! makes a bounded number of attempts per requested sequence. Exhausting that
//! budget returns the last structured error with request context. It never
//! lowers the requested count.
#![deny(missing_docs)]

use rand::seq::SliceRandom as _;
use riscv_instruction_types::{InstructionSequence, RandomConfig, RandomGenerationError};

const DEFAULT_MAX_ATTEMPTS_PER_SEQUENCE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Ordering applied after every requested sequence has been generated.
pub enum GenerationOrder {
    /// Preserve request order and keep each extension bucket contiguous.
    Sequential,
    /// Shuffle the completed sequences using the caller's random generator.
    RandomShuffle,
}

/// Adapter implemented by generated extension enums.
pub trait ExtensionSequenceSource: Copy + std::fmt::Debug {
    /// Generated top-level instruction type.
    type Instruction;

    /// Validate the exact extension capability set.
    fn validate_extension_set(extensions: &[Self]) -> Result<(), String>;

    /// Generate one sequence for this target extension from a filtered legal domain.
    fn random_sequence_with_rng_for_enabled_extensions<R, F>(
        self,
        rng: &mut R,
        config: &RandomConfig,
        enabled_extensions: &[Self],
        candidate_filter: &F,
    ) -> Result<InstructionSequence<Self::Instruction>, RandomGenerationError>
    where
        R: rand::Rng,
        F: Fn(&str) -> bool;
}

#[derive(Debug, Clone)]
/// Requested target counts, capability-only extensions and output ordering.
pub struct GenerationPlan<E> {
    requests: Vec<(E, usize)>,
    enabled_extensions: Vec<E>,
    required_instructions: Vec<(E, String)>,
    order: GenerationOrder,
}

impl<E> GenerationPlan<E> {
    /// Build a plan from exact `(target extension, sequence count)` requests.
    ///
    /// Request order controls bucket order in
    /// [`GenerationOrder::Sequential`] mode. Duplicate extension entries are
    /// treated as distinct buckets and are not merged. A count of zero emits
    /// no target for that entry.
    pub fn new<I>(requests: I) -> Self
    where
        I: IntoIterator<Item = (E, usize)>,
    {
        Self {
            requests: requests.into_iter().collect(),
            enabled_extensions: Vec::new(),
            required_instructions: Vec::new(),
            order: GenerationOrder::RandomShuffle,
        }
    }

    /// Build a plan that requests `count_per_extension` targets from every
    /// supplied extension.
    pub fn uniform<I>(extensions: I, count_per_extension: usize) -> Self
    where
        I: IntoIterator<Item = E>,
    {
        Self::new(
            extensions
                .into_iter()
                .map(|extension| (extension, count_per_extension)),
        )
    }

    /// Set the final output ordering policy.
    ///
    /// Shuffling happens only after every requested sequence has been
    /// generated successfully, so it cannot change per-extension counts.
    pub fn with_order(mut self, order: GenerationOrder) -> Self {
        self.order = order;
        self
    }

    /// Declare capability extensions that are enabled but should not receive
    /// an instruction-generation count. Dependencies are validated exactly as
    /// supplied; this method never inserts transitive requirements.
    pub fn with_enabled_extensions<I>(mut self, extensions: I) -> Self
    where
        I: IntoIterator<Item = E>,
    {
        self.enabled_extensions = extensions.into_iter().collect();
        self
    }

    /// Require one generated sequence for every explicitly named instruction.
    ///
    /// Each `(extension, mnemonic)` pair is sampled through the same exact
    /// enabled-extension and caller-capability filters as ordinary random
    /// generation. The generator never substitutes a different mnemonic and
    /// never inserts an extension. This makes the option suitable for stable
    /// catalog-coverage cycles while retaining `requests` for additional
    /// random pressure.
    pub fn with_required_instructions<I, S>(mut self, instructions: I) -> Self
    where
        I: IntoIterator<Item = (E, S)>,
        S: Into<String>,
    {
        self.required_instructions = instructions
            .into_iter()
            .map(|(extension, mnemonic)| (extension, mnemonic.into()))
            .collect();
        self
    }

    /// Borrow the exact ordered target/count request list.
    pub fn requests(&self) -> &[(E, usize)] {
        &self.requests
    }

    /// Return the configured final output ordering.
    pub fn order(&self) -> GenerationOrder {
        self.order
    }

    /// Borrow capability-only enabled extensions.
    pub fn enabled_extensions(&self) -> &[E] {
        &self.enabled_extensions
    }

    /// Borrow the exact `(extension, mnemonic)` targets that must each appear once.
    ///
    /// These results are additional to the counts returned by [`Self::requests`].
    pub fn required_instructions(&self) -> &[(E, String)] {
        &self.required_instructions
    }
}

/// Generate complete instruction sequences using a fresh thread RNG.
///
/// Every result preserves the main target plus any typed setup, observation,
/// cleanup, or recovery instructions required by `random_config`. Use
/// [`generate_sequences_with_rng`] for deterministic replay.
pub fn generate_sequences<E>(
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
) -> Result<Vec<InstructionSequence<E::Instruction>>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
{
    let mut rng = rand::rng();
    generate_sequences_with_rng(&mut rng, plan, random_config)
}

/// Generate complete instruction sequences using the caller-provided RNG.
///
/// This is the primary reproducible entry point when no mnemonic filter is
/// required. Extension validation and [`RandomConfig::validate`] run before
/// any target is returned.
pub fn generate_sequences_with_rng<E, R>(
    rng: &mut R,
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
) -> Result<Vec<InstructionSequence<E::Instruction>>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
    R: rand::Rng,
{
    generate_sequences_with_rng_filtered(rng, plan, random_config, &|_| true)
}

/// Generate the exact requested number of sequences after restricting each
/// extension to the instruction mnemonics accepted by `candidate_filter`.
///
/// Both Unified-DB instruction-level extension requirements and this caller
/// filter are applied before a target instruction variant is sampled. The
/// generator never compensates by adding extensions and never deletes an
/// already generated target. If an extension has no legal candidate, or if
/// operand generation cannot satisfy the request, generation returns an error.
pub fn generate_sequences_with_rng_filtered<E, R, F>(
    rng: &mut R,
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
    candidate_filter: &F,
) -> Result<Vec<InstructionSequence<E::Instruction>>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
    R: rand::Rng,
    F: Fn(&str) -> bool,
{
    random_config.validate()?;
    let mut selected_extensions = plan
        .requests()
        .iter()
        .map(|(extension, _)| *extension)
        .collect::<Vec<_>>();
    selected_extensions.extend_from_slice(plan.enabled_extensions());
    E::validate_extension_set(&selected_extensions)
        .map_err(|details| RandomGenerationError::new("GenerationPlan", details))?;

    let mut sequences = Vec::new();

    let mut required_keys = std::collections::BTreeSet::new();
    for (extension, mnemonic) in plan.required_instructions() {
        let mnemonic = mnemonic.trim();
        if mnemonic.is_empty() {
            return Err(RandomGenerationError::new(
                "GenerationPlan",
                format!("required instruction for extension {extension:?} has an empty mnemonic"),
            ));
        }
        let key = (format!("{extension:?}"), mnemonic.to_ascii_lowercase());
        if !required_keys.insert(key) {
            return Err(RandomGenerationError::new(
                "GenerationPlan",
                format!(
                    "required instruction {mnemonic} for extension {extension:?} is duplicated"
                ),
            ));
        }

        let exact_candidate = |candidate: &str| {
            candidate.eq_ignore_ascii_case(mnemonic) && candidate_filter(candidate)
        };
        let sequence = extension
            .random_sequence_with_rng_for_enabled_extensions(
                rng,
                random_config,
                &selected_extensions,
                &exact_candidate,
            )
            .map_err(|error| {
                error.with_context(format!(
                    "required exact instruction {mnemonic} for extension {extension:?}"
                ))
            })?;
        sequences.push(sequence);
    }

    for &(extension, target_count) in plan.requests() {
        if target_count == 0 {
            continue;
        }

        let mut generated = 0usize;
        let mut last_error = None;
        let attempt_budget = target_count
            .saturating_mul(DEFAULT_MAX_ATTEMPTS_PER_SEQUENCE)
            .max(target_count);

        for _ in 0..attempt_budget {
            if generated >= target_count {
                break;
            }

            match extension.random_sequence_with_rng_for_enabled_extensions(
                rng,
                random_config,
                &selected_extensions,
                candidate_filter,
            ) {
                Ok(sequence) => {
                    sequences.push(sequence);
                    generated += 1;
                }
                Err(err) => last_error = Some(err),
            }
        }

        if generated < target_count {
            let details = format!(
                "requested {target_count} sequences for extension {extension:?}, generated {generated}"
            );
            return Err(match last_error {
                Some(err) => err.with_context(details),
                None => RandomGenerationError::new("SequenceGenerator", details),
            });
        }
    }

    if plan.order() == GenerationOrder::RandomShuffle {
        sequences.shuffle(rng);
    }

    Ok(sequences)
}

/// Generate only the main target instructions using a fresh thread RNG.
///
/// Setup and cleanup instructions are generated and validated first, then
/// discarded from the returned value. Use [`generate_sequences`] when those
/// execution capsules are required to run the targets safely.
pub fn generate_instructions<E>(
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
) -> Result<Vec<E::Instruction>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
{
    let mut rng = rand::rng();
    generate_instructions_with_rng(&mut rng, plan, random_config)
}

/// Generate only main target instructions with a caller-provided RNG.
///
/// This is reproducible for a reproducible RNG and identical catalog/config
/// inputs. It still constructs complete sequences internally so target
/// feasibility is checked before capsule instructions are removed.
pub fn generate_instructions_with_rng<E, R>(
    rng: &mut R,
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
) -> Result<Vec<E::Instruction>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
    R: rand::Rng,
{
    let sequences = generate_sequences_with_rng(rng, plan, random_config)?;
    Ok(sequences
        .into_iter()
        .map(|sequence| sequence.instruction)
        .collect())
}

/// Implement [`ExtensionSequenceSource`] for the generated RV32 and RV64
/// extension enums in the invoking crate.
///
/// This workspace-internal code-generation bridge is invoked once from the
/// crate root after the instruction macros have emitted `RV32Extensions` and
/// `RV64Extensions`. Application code should call [`generate_sequences`] or
/// [`generate_instructions`] instead of invoking this macro.
#[macro_export]
macro_rules! generate_sequence_generator {
    () => {
        impl $crate::sequence_generator::ExtensionSequenceSource for RV32Extensions {
            type Instruction = RiscvInstruction;

            fn validate_extension_set(extensions: &[Self]) -> Result<(), String> {
                $crate::march_util::validate_rv32_gnu_extensions(extensions)
                    .map_err(|error| format!("invalid RV32 extension selection: {error:?}"))
            }

            fn random_sequence_with_rng_for_enabled_extensions<R, F>(
                self,
                rng: &mut R,
                config: &riscv_instruction_types::RandomConfig,
                enabled_extensions: &[Self],
                candidate_filter: &F,
            ) -> Result<
                riscv_instruction_types::InstructionSequence<Self::Instruction>,
                riscv_instruction_types::RandomGenerationError,
            >
            where
                R: rand::Rng,
                F: Fn(&str) -> bool,
            {
                RV32Extensions::random_sequence_with_rng_for_enabled_extensions(
                    &self,
                    rng,
                    config,
                    enabled_extensions,
                    candidate_filter,
                )
            }
        }

        impl $crate::sequence_generator::ExtensionSequenceSource for RV64Extensions {
            type Instruction = RiscvInstruction;

            fn validate_extension_set(extensions: &[Self]) -> Result<(), String> {
                $crate::march_util::validate_rv64_gnu_extensions(extensions)
                    .map_err(|error| format!("invalid RV64 extension selection: {error:?}"))
            }

            fn random_sequence_with_rng_for_enabled_extensions<R, F>(
                self,
                rng: &mut R,
                config: &riscv_instruction_types::RandomConfig,
                enabled_extensions: &[Self],
                candidate_filter: &F,
            ) -> Result<
                riscv_instruction_types::InstructionSequence<Self::Instruction>,
                riscv_instruction_types::RandomGenerationError,
            >
            where
                R: rand::Rng,
                F: Fn(&str) -> bool,
            {
                RV64Extensions::random_sequence_with_rng_for_enabled_extensions(
                    &self,
                    rng,
                    config,
                    enabled_extensions,
                    candidate_filter,
                )
            }
        }

        pub use $crate::sequence_generator::{
            GenerationOrder, GenerationPlan, generate_instructions, generate_instructions_with_rng,
            generate_sequences, generate_sequences_with_rng, generate_sequences_with_rng_filtered,
        };
    };
}

#[cfg(test)]
mod tests {
    use super::{
        GenerationPlan, generate_sequences, generate_sequences_with_rng,
        generate_sequences_with_rng_filtered,
    };
    use crate::{
        RV32Extensions, RV64Extensions,
        march_util::{
            InstructionBase, InstructionMetadataLookup, expand_enabled_rv64_extension_names,
        },
    };
    use rand::{SeedableRng, rngs::StdRng};
    use riscv_instruction_types::RandomConfig;

    #[test]
    fn generation_rejects_an_incomplete_extension_selection_before_sampling() {
        let plan = GenerationPlan::new([(RV64Extensions::Q, 0)]);
        let error = generate_sequences(&plan, &RandomConfig::default()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid RV64 extension selection")
        );
        assert!(error.to_string().contains("Q"));
    }

    #[test]
    fn generation_accepts_explicit_capability_only_dependencies() {
        let plan = GenerationPlan::new([(RV64Extensions::M, 0)])
            .with_enabled_extensions([RV64Extensions::Zmmul]);
        assert!(generate_sequences(&plan, &RandomConfig::default()).is_ok());
    }

    #[test]
    fn generation_does_not_invent_zbc_for_b() {
        let plan = GenerationPlan::new([(RV64Extensions::B, 0)]).with_enabled_extensions([
            RV64Extensions::Zba,
            RV64Extensions::Zbb,
            RV64Extensions::Zbs,
        ]);
        assert!(generate_sequences(&plan, &RandomConfig::default()).is_ok());
    }

    #[test]
    fn zawrs_does_not_have_a_false_zalrsc_dependency() {
        let plan = GenerationPlan::new([(RV64Extensions::Zawrs, 0)]);
        assert!(generate_sequences(&plan, &RandomConfig::default()).is_ok());
    }

    #[test]
    fn zcb_requires_an_explicit_zca_selection() {
        let incomplete = GenerationPlan::new([(RV64Extensions::Zcb, 0)]);
        assert!(generate_sequences(&incomplete, &RandomConfig::default()).is_err());

        let complete = GenerationPlan::new([(RV64Extensions::Zcb, 0)])
            .with_enabled_extensions([RV64Extensions::Zca]);
        assert!(generate_sequences(&complete, &RandomConfig::default()).is_ok());
    }

    #[test]
    fn rv32_c_f_condition_requires_explicit_zcf() {
        let incomplete = GenerationPlan::new([(RV32Extensions::C, 0)]).with_enabled_extensions([
            RV32Extensions::Zca,
            RV32Extensions::F,
            RV32Extensions::Zicsr,
        ]);
        assert!(generate_sequences(&incomplete, &RandomConfig::default()).is_err());

        let complete = GenerationPlan::new([(RV32Extensions::C, 0)]).with_enabled_extensions([
            RV32Extensions::Zca,
            RV32Extensions::F,
            RV32Extensions::Zicsr,
            RV32Extensions::Zcf,
        ]);
        assert!(generate_sequences(&complete, &RandomConfig::default()).is_ok());
    }

    #[test]
    fn instruction_requirements_restrict_candidates_without_reducing_requested_count() {
        let extensions = [RV64Extensions::Zcb, RV64Extensions::Zca];
        let plan = GenerationPlan::new([(RV64Extensions::Zcb, 64)])
            .with_enabled_extensions(extensions.iter().copied());
        let mut rng = StdRng::seed_from_u64(0x5a43_4243_414e_4449);

        let sequences = generate_sequences_with_rng(&mut rng, &plan, &RandomConfig::default())
            .expect("Zcb must retain the exact target count without inventing Zba or M");

        assert_eq!(sequences.len(), 64);
        let enabled = expand_enabled_rv64_extension_names(&extensions);
        for sequence in sequences {
            let metadata = sequence
                .instruction
                .instruction_metadata()
                .expect("generated target must have catalog metadata");
            assert_eq!(metadata.extension_name(), "Zcb");
            assert!(
                metadata.is_supported_by_extensions(&enabled, InstructionBase::RV64),
                "generator selected {} despite missing one of {:?}",
                metadata.mnemonic(),
                metadata.required_extensions_for(InstructionBase::RV64),
            );
        }
    }

    #[test]
    fn empty_caller_candidate_domain_is_an_error_instead_of_target_deletion() {
        let plan = GenerationPlan::new([(RV64Extensions::I, 3)]);
        let mut rng = StdRng::seed_from_u64(0x454d_5054_5944_4f4d);

        let error = generate_sequences_with_rng_filtered(
            &mut rng,
            &plan,
            &RandomConfig::default(),
            &|_| false,
        )
        .expect_err("an empty capability domain must reject the request");

        let rendered = error.to_string();
        assert!(rendered.contains("requested 3 sequences for extension I, generated 0"));
        assert!(rendered.contains("no instruction candidate satisfies"));
    }

    #[test]
    fn required_instruction_cycle_preserves_every_exact_mnemonic() {
        let plan = GenerationPlan::new([
            (RV64Extensions::I, 0),
            (RV64Extensions::M, 0),
            (RV64Extensions::Zmmul, 0),
        ])
        .with_enabled_extensions([RV64Extensions::I, RV64Extensions::M, RV64Extensions::Zmmul])
        .with_required_instructions([
            (RV64Extensions::I, "add"),
            (RV64Extensions::I, "sub"),
            (RV64Extensions::Zmmul, "mul"),
            (RV64Extensions::M, "div"),
        ]);
        let mut rng = StdRng::seed_from_u64(0x4655_4c4c_4f50_434f);

        let sequences = generate_sequences_with_rng_filtered(
            &mut rng,
            &plan,
            &RandomConfig::default(),
            &|_| true,
        )
        .expect("every required exact mnemonic should be generated once");
        let generated = sequences
            .iter()
            .map(|sequence| sequence.instruction.canonical_mnemonic())
            .collect::<std::collections::BTreeSet<_>>();

        assert_eq!(sequences.len(), 4);
        assert_eq!(
            generated,
            ["add", "div", "mul", "sub"]
                .into_iter()
                .map(str::to_string)
                .collect()
        );
    }

    #[test]
    fn required_instruction_is_rejected_instead_of_filtered_or_substituted() {
        let plan = GenerationPlan::new([(RV64Extensions::I, 0)])
            .with_enabled_extensions([RV64Extensions::I])
            .with_required_instructions([(RV64Extensions::I, "add")]);
        let mut rng = StdRng::seed_from_u64(0x4e4f_5355_4253_5449);

        let error = generate_sequences_with_rng_filtered(
            &mut rng,
            &plan,
            &RandomConfig::default(),
            &|mnemonic| mnemonic != "add",
        )
        .expect_err("the requested add target must not be dropped or replaced");

        let rendered = error.to_string();
        assert!(rendered.contains("required exact instruction add for extension I"));
        assert!(rendered.contains("no instruction candidate satisfies"));
    }
}
