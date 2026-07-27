use rand::seq::SliceRandom as _;
use riscv_instruction_types::{InstructionSequence, RandomConfig, RandomGenerationError};

const DEFAULT_MAX_ATTEMPTS_PER_SEQUENCE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationOrder {
    Sequential,
    RandomShuffle,
}

pub trait ExtensionSequenceSource: Copy + std::fmt::Debug {
    type Instruction;

    fn validate_extension_set(extensions: &[Self]) -> Result<(), String>;

    fn random_sequence_with_rng<R: rand::Rng>(
        self,
        rng: &mut R,
        config: &RandomConfig,
    ) -> Result<InstructionSequence<Self::Instruction>, RandomGenerationError>;
}

#[derive(Debug, Clone)]
pub struct GenerationPlan<E> {
    requests: Vec<(E, usize)>,
    enabled_extensions: Vec<E>,
    order: GenerationOrder,
}

impl<E> GenerationPlan<E> {
    pub fn new<I>(requests: I) -> Self
    where
        I: IntoIterator<Item = (E, usize)>,
    {
        Self {
            requests: requests.into_iter().collect(),
            enabled_extensions: Vec::new(),
            order: GenerationOrder::RandomShuffle,
        }
    }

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

    pub fn requests(&self) -> &[(E, usize)] {
        &self.requests
    }

    pub fn order(&self) -> GenerationOrder {
        self.order
    }

    pub fn enabled_extensions(&self) -> &[E] {
        &self.enabled_extensions
    }
}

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

pub fn generate_sequences_with_rng<E, R>(
    rng: &mut R,
    plan: &GenerationPlan<E>,
    random_config: &RandomConfig,
) -> Result<Vec<InstructionSequence<E::Instruction>>, RandomGenerationError>
where
    E: ExtensionSequenceSource,
    R: rand::Rng,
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

            match extension.random_sequence_with_rng(rng, random_config) {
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

#[macro_export]
macro_rules! generate_sequence_generator {
    () => {
        impl $crate::sequence_generator::ExtensionSequenceSource for RV32Extensions {
            type Instruction = RiscvInstruction;

            fn validate_extension_set(extensions: &[Self]) -> Result<(), String> {
                $crate::march_util::validate_rv32_gnu_extensions(extensions)
                    .map_err(|error| format!("invalid RV32 extension selection: {error:?}"))
            }

            fn random_sequence_with_rng<R: rand::Rng>(
                self,
                rng: &mut R,
                config: &riscv_instruction_types::RandomConfig,
            ) -> Result<
                riscv_instruction_types::InstructionSequence<Self::Instruction>,
                riscv_instruction_types::RandomGenerationError,
            > {
                RV32Extensions::random_sequence_with_rng(&self, rng, config)
            }
        }

        impl $crate::sequence_generator::ExtensionSequenceSource for RV64Extensions {
            type Instruction = RiscvInstruction;

            fn validate_extension_set(extensions: &[Self]) -> Result<(), String> {
                $crate::march_util::validate_rv64_gnu_extensions(extensions)
                    .map_err(|error| format!("invalid RV64 extension selection: {error:?}"))
            }

            fn random_sequence_with_rng<R: rand::Rng>(
                self,
                rng: &mut R,
                config: &riscv_instruction_types::RandomConfig,
            ) -> Result<
                riscv_instruction_types::InstructionSequence<Self::Instruction>,
                riscv_instruction_types::RandomGenerationError,
            > {
                RV64Extensions::random_sequence_with_rng(&self, rng, config)
            }
        }

        pub use $crate::sequence_generator::{
            GenerationOrder, GenerationPlan, generate_instructions, generate_instructions_with_rng,
            generate_sequences, generate_sequences_with_rng,
        };
    };
}

#[cfg(test)]
mod tests {
    use super::{GenerationPlan, generate_sequences};
    use crate::{RV32Extensions, RV64Extensions};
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
}
