use rand::seq::SliceRandom as _;
use riscv_instruction_types::{InstructionSequence, RandomConfig, RandomGenerationError};
use std::fmt::Display;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationOrder {
    Sequential,
    RandomShuffle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtensionInstScaling {
    pub multiplier: f64,
    pub min_insts: usize,
    pub max_insts: usize,
}

impl ExtensionInstScaling {
    pub fn new(multiplier: f64, min_insts: usize, max_insts: usize) -> Self {
        Self {
            multiplier,
            min_insts,
            max_insts,
        }
    }

    fn apply(self, base: usize) -> usize {
        if self.min_insts > self.max_insts {
            return base;
        }

        let scaled = (base as f64 * self.multiplier).round();
        let scaled = scaled.clamp(0.0, usize::MAX as f64) as usize;
        scaled.clamp(self.min_insts, self.max_insts)
    }
}

fn flatten_assembly_lines_generic<I: Display>(sequences: &[InstructionSequence<I>]) -> Vec<String> {
    let mut lines = Vec::new();

    for seq in sequences {
        lines.extend(seq.pre_instructions.iter().map(ToString::to_string));
        lines.push(seq.instruction.to_string());
        lines.extend(seq.post_instructions.iter().map(ToString::to_string));
    }

    lines
}

fn generate_sequences_for_extensions<E, I, R, F>(
    counts: &[(E, usize)],
    rng: &mut R,
    random_config: &RandomConfig,
    order: GenerationOrder,
    meaningful_only: bool,
    strict_extension_quota: bool,
    max_attempts_per_instruction: usize,
    mut gen_fn: F,
) -> Result<Vec<InstructionSequence<I>>, RandomGenerationError>
where
    E: Copy + Eq + std::fmt::Debug,
    I: Display,
    R: rand::Rng,
    F: FnMut(E, &mut R, &RandomConfig) -> Result<InstructionSequence<I>, RandomGenerationError>,
{
    let mut sequences = Vec::new();

    for &(ext, target_count) in counts {
        if target_count == 0 {
            continue;
        }

        let mut generated = 0usize;
        let mut last_error = None;
        let attempt_budget = target_count
            .saturating_mul(max_attempts_per_instruction.max(1))
            .max(target_count);

        for _ in 0..attempt_budget {
            if generated >= target_count {
                break;
            }

            let seq = match gen_fn(ext, rng, random_config) {
                Ok(seq) => seq,
                Err(err) => {
                    last_error = Some(err);
                    continue;
                }
            };

            if meaningful_only && !sequence_is_meaningful(&seq) {
                continue;
            }

            sequences.push(seq);
            generated += 1;
        }

        if generated == 0 {
            if let Some(err) = last_error {
                return Err(err.with_context(format!(
                    "failed to generate any sequence for extension {:?}",
                    ext
                )));
            }
        }

        if strict_extension_quota && generated < target_count {
            let details = format!(
                "requested {} sequences for extension {:?}, generated {}",
                target_count, ext, generated
            );
            if let Some(err) = last_error {
                return Err(err.with_context(details));
            }
            return Err(RandomGenerationError::new(
                "MeaningfulSequenceGenerator",
                details,
            ));
        }
    }

    if order == GenerationOrder::RandomShuffle {
        sequences.shuffle(rng);
    }

    Ok(sequences)
}

fn sequence_is_meaningful<I: Display>(sequence: &InstructionSequence<I>) -> bool {
    mnemonic_is_meaningful(
        sequence
            .instruction
            .to_string()
            .split_whitespace()
            .next()
            .unwrap_or_default(),
    )
}

fn mnemonic_is_meaningful(mnemonic: &str) -> bool {
    let mnemonic = mnemonic.to_ascii_lowercase();
    !is_forbidden_mnemonic(&mnemonic)
}

fn is_forbidden_mnemonic(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "ecall"
            | "ebreak"
            | "mret"
            | "sret"
            | "dret"
            | "mnret"
            | "wfi"
            | "jal"
            | "jalr"
            | "beq"
            | "bne"
            | "blt"
            | "bge"
            | "bltu"
            | "bgeu"
            | "c.j"
            | "c.jal"
            | "c.jr"
            | "c.jalr"
            | "c.beqz"
            | "c.bnez"
            | "c.ebreak"
            | "vsetvli"
            | "vsetvl"
            | "vsetivli"
            | "wrs.sto"
            | "wrs.nto"
    ) || mnemonic.starts_with("hfence.")
        || mnemonic.starts_with("hinval.")
        || mnemonic.starts_with("sinval.")
        || mnemonic.starts_with("sfence.")
}

pub mod separated {
    use std::collections::HashMap;

    use enum_iterator::all;
    use riscv_instruction_types::{InstructionSequence, RandomConfig, RandomGenerationError};

    use crate::separated_instructions::{RV32Extensions, RV64Extensions, RiscvInstruction};

    use super::{ExtensionInstScaling, GenerationOrder};

    #[derive(Debug, Clone)]
    pub enum ExtensionSelection {
        Rv32(Vec<(RV32Extensions, usize)>),
        Rv64(Vec<(RV64Extensions, usize)>),
    }

    impl ExtensionSelection {
        pub fn rv32_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self::Rv32(
                extensions
                    .into_iter()
                    .map(|ext| (ext, count_per_extension))
                    .collect(),
            )
        }

        pub fn rv64_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self::Rv64(
                extensions
                    .into_iter()
                    .map(|ext| (ext, count_per_extension))
                    .collect(),
            )
        }

        pub fn rv32_scaled<I>(extensions: I, scaling: ExtensionInstScaling) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self::Rv32(
                extensions
                    .into_iter()
                    .map(|ext| (ext, scaling.apply(ext.instruction_count())))
                    .collect(),
            )
        }

        pub fn rv64_scaled<I>(extensions: I, scaling: ExtensionInstScaling) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self::Rv64(
                extensions
                    .into_iter()
                    .map(|ext| (ext, scaling.apply(ext.instruction_count())))
                    .collect(),
            )
        }

        pub fn rv32_all(count_per_extension: usize) -> Self {
            Self::rv32_uniform(all::<RV32Extensions>(), count_per_extension)
        }

        pub fn rv64_all(count_per_extension: usize) -> Self {
            Self::rv64_uniform(all::<RV64Extensions>(), count_per_extension)
        }

        pub fn from_rv32_counts(counts: HashMap<RV32Extensions, usize>) -> Self {
            Self::Rv32(counts.into_iter().collect())
        }

        pub fn from_rv64_counts(counts: HashMap<RV64Extensions, usize>) -> Self {
            Self::Rv64(counts.into_iter().collect())
        }
    }

    #[derive(Debug, Clone)]
    pub struct SequenceGeneratorConfig {
        pub extension_selection: ExtensionSelection,
        pub random_config: RandomConfig,
        pub order: GenerationOrder,
        pub meaningful_only: bool,
        pub strict_extension_quota: bool,
        pub max_attempts_per_instruction: usize,
    }

    impl SequenceGeneratorConfig {
        pub fn rv32_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self {
                extension_selection: ExtensionSelection::rv32_uniform(
                    extensions,
                    count_per_extension,
                ),
                random_config: RandomConfig::default(),
                order: GenerationOrder::RandomShuffle,
                meaningful_only: true,
                strict_extension_quota: false,
                max_attempts_per_instruction: 8,
            }
        }

        pub fn rv64_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self {
                extension_selection: ExtensionSelection::rv64_uniform(
                    extensions,
                    count_per_extension,
                ),
                random_config: RandomConfig::default(),
                order: GenerationOrder::RandomShuffle,
                meaningful_only: true,
                strict_extension_quota: false,
                max_attempts_per_instruction: 8,
            }
        }

        pub fn with_random_config(mut self, random_config: RandomConfig) -> Self {
            self.random_config = random_config;
            self
        }

        pub fn with_order(mut self, order: GenerationOrder) -> Self {
            self.order = order;
            self
        }

        pub fn with_meaningful_only(mut self, meaningful_only: bool) -> Self {
            self.meaningful_only = meaningful_only;
            self
        }

        pub fn with_strict_extension_quota(mut self, strict_extension_quota: bool) -> Self {
            self.strict_extension_quota = strict_extension_quota;
            self
        }

        pub fn with_max_attempts_per_instruction(
            mut self,
            max_attempts_per_instruction: usize,
        ) -> Self {
            self.max_attempts_per_instruction = max_attempts_per_instruction.max(1);
            self
        }
    }

    pub fn generate_instruction_sequences(
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<InstructionSequence<RiscvInstruction>>, RandomGenerationError> {
        let mut rng = rand::rng();
        generate_instruction_sequences_with_rng(&mut rng, config)
    }

    pub fn generate_instruction_sequences_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<InstructionSequence<RiscvInstruction>>, RandomGenerationError> {
        match &config.extension_selection {
            ExtensionSelection::Rv32(counts) => super::generate_sequences_for_extensions(
                counts,
                rng,
                &config.random_config,
                config.order,
                config.meaningful_only,
                config.strict_extension_quota,
                config.max_attempts_per_instruction,
                |ext, rng, random_config| ext.random_sequence_with_rng(rng, random_config),
            ),
            ExtensionSelection::Rv64(counts) => super::generate_sequences_for_extensions(
                counts,
                rng,
                &config.random_config,
                config.order,
                config.meaningful_only,
                config.strict_extension_quota,
                config.max_attempts_per_instruction,
                |ext, rng, random_config| ext.random_sequence_with_rng(rng, random_config),
            ),
        }
    }

    pub fn generate_instructions(
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<RiscvInstruction>, RandomGenerationError> {
        let mut rng = rand::rng();
        generate_instructions_with_rng(&mut rng, config)
    }

    pub fn generate_instructions_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<RiscvInstruction>, RandomGenerationError> {
        let sequences = generate_instruction_sequences_with_rng(rng, config)?;
        Ok(sequences.into_iter().map(|seq| seq.instruction).collect())
    }

    pub fn flatten_assembly_lines(
        sequences: &[InstructionSequence<RiscvInstruction>],
    ) -> Vec<String> {
        super::flatten_assembly_lines_generic(sequences)
    }
}

pub mod merged {
    use std::collections::HashMap;

    use enum_iterator::all;
    use riscv_instruction_types::{InstructionSequence, RandomConfig, RandomGenerationError};

    use crate::merged_instructions::{RV32Extensions, RV64Extensions, RiscvInstruction};

    use super::{ExtensionInstScaling, GenerationOrder};

    #[derive(Debug, Clone)]
    pub enum ExtensionSelection {
        Rv32(Vec<(RV32Extensions, usize)>),
        Rv64(Vec<(RV64Extensions, usize)>),
    }

    impl ExtensionSelection {
        pub fn rv32_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self::Rv32(
                extensions
                    .into_iter()
                    .map(|ext| (ext, count_per_extension))
                    .collect(),
            )
        }

        pub fn rv64_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self::Rv64(
                extensions
                    .into_iter()
                    .map(|ext| (ext, count_per_extension))
                    .collect(),
            )
        }

        pub fn rv32_scaled<I>(extensions: I, scaling: ExtensionInstScaling) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self::Rv32(
                extensions
                    .into_iter()
                    .map(|ext| (ext, scaling.apply(ext.instruction_count())))
                    .collect(),
            )
        }

        pub fn rv64_scaled<I>(extensions: I, scaling: ExtensionInstScaling) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self::Rv64(
                extensions
                    .into_iter()
                    .map(|ext| (ext, scaling.apply(ext.instruction_count())))
                    .collect(),
            )
        }

        pub fn rv32_all(count_per_extension: usize) -> Self {
            Self::rv32_uniform(all::<RV32Extensions>(), count_per_extension)
        }

        pub fn rv64_all(count_per_extension: usize) -> Self {
            Self::rv64_uniform(all::<RV64Extensions>(), count_per_extension)
        }

        pub fn from_rv32_counts(counts: HashMap<RV32Extensions, usize>) -> Self {
            Self::Rv32(counts.into_iter().collect())
        }

        pub fn from_rv64_counts(counts: HashMap<RV64Extensions, usize>) -> Self {
            Self::Rv64(counts.into_iter().collect())
        }
    }

    #[derive(Debug, Clone)]
    pub struct SequenceGeneratorConfig {
        pub extension_selection: ExtensionSelection,
        pub random_config: RandomConfig,
        pub order: GenerationOrder,
        pub meaningful_only: bool,
        pub strict_extension_quota: bool,
        pub max_attempts_per_instruction: usize,
    }

    impl SequenceGeneratorConfig {
        pub fn rv32_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV32Extensions>,
        {
            Self {
                extension_selection: ExtensionSelection::rv32_uniform(
                    extensions,
                    count_per_extension,
                ),
                random_config: RandomConfig::default(),
                order: GenerationOrder::RandomShuffle,
                meaningful_only: true,
                strict_extension_quota: false,
                max_attempts_per_instruction: 8,
            }
        }

        pub fn rv64_uniform<I>(extensions: I, count_per_extension: usize) -> Self
        where
            I: IntoIterator<Item = RV64Extensions>,
        {
            Self {
                extension_selection: ExtensionSelection::rv64_uniform(
                    extensions,
                    count_per_extension,
                ),
                random_config: RandomConfig::default(),
                order: GenerationOrder::RandomShuffle,
                meaningful_only: true,
                strict_extension_quota: false,
                max_attempts_per_instruction: 8,
            }
        }

        pub fn with_random_config(mut self, random_config: RandomConfig) -> Self {
            self.random_config = random_config;
            self
        }

        pub fn with_order(mut self, order: GenerationOrder) -> Self {
            self.order = order;
            self
        }

        pub fn with_meaningful_only(mut self, meaningful_only: bool) -> Self {
            self.meaningful_only = meaningful_only;
            self
        }

        pub fn with_strict_extension_quota(mut self, strict_extension_quota: bool) -> Self {
            self.strict_extension_quota = strict_extension_quota;
            self
        }

        pub fn with_max_attempts_per_instruction(
            mut self,
            max_attempts_per_instruction: usize,
        ) -> Self {
            self.max_attempts_per_instruction = max_attempts_per_instruction.max(1);
            self
        }
    }

    pub fn generate_instruction_sequences(
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<InstructionSequence<RiscvInstruction>>, RandomGenerationError> {
        let mut rng = rand::rng();
        generate_instruction_sequences_with_rng(&mut rng, config)
    }

    pub fn generate_instruction_sequences_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<InstructionSequence<RiscvInstruction>>, RandomGenerationError> {
        match &config.extension_selection {
            ExtensionSelection::Rv32(counts) => super::generate_sequences_for_extensions(
                counts,
                rng,
                &config.random_config,
                config.order,
                config.meaningful_only,
                config.strict_extension_quota,
                config.max_attempts_per_instruction,
                |ext, rng, random_config| ext.random_sequence_with_rng(rng, random_config),
            ),
            ExtensionSelection::Rv64(counts) => super::generate_sequences_for_extensions(
                counts,
                rng,
                &config.random_config,
                config.order,
                config.meaningful_only,
                config.strict_extension_quota,
                config.max_attempts_per_instruction,
                |ext, rng, random_config| ext.random_sequence_with_rng(rng, random_config),
            ),
        }
    }

    pub fn generate_instructions(
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<RiscvInstruction>, RandomGenerationError> {
        let mut rng = rand::rng();
        generate_instructions_with_rng(&mut rng, config)
    }

    pub fn generate_instructions_with_rng<R: rand::Rng>(
        rng: &mut R,
        config: &SequenceGeneratorConfig,
    ) -> Result<Vec<RiscvInstruction>, RandomGenerationError> {
        let sequences = generate_instruction_sequences_with_rng(rng, config)?;
        Ok(sequences.into_iter().map(|seq| seq.instruction).collect())
    }

    pub fn flatten_assembly_lines(
        sequences: &[InstructionSequence<RiscvInstruction>],
    ) -> Vec<String> {
        super::flatten_assembly_lines_generic(sequences)
    }
}

pub use separated::{
    ExtensionSelection, SequenceGeneratorConfig, flatten_assembly_lines,
    generate_instruction_sequences, generate_instruction_sequences_with_rng, generate_instructions,
    generate_instructions_with_rng,
};

#[cfg(test)]
mod tests {
    use rand::{SeedableRng as _, rngs::StdRng};

    use crate::merged_instructions::RV64Extensions as MergedRV64Extensions;
    use crate::separated_instructions::{
        RV32Extensions as SeparatedRV32Extensions, RV64Extensions as SeparatedRV64Extensions,
    };

    use super::*;

    #[test]
    fn meaningful_mnemonic_filter_covers_control_flow_and_traps() {
        assert!(!mnemonic_is_meaningful("jal"));
        assert!(!mnemonic_is_meaningful("ecall"));
        assert!(!mnemonic_is_meaningful("c.j"));
        assert!(!mnemonic_is_meaningful("hfence.gvma"));
        assert!(!mnemonic_is_meaningful("vsetvli"));
        assert!(mnemonic_is_meaningful("add"));
        assert!(mnemonic_is_meaningful("mul"));
    }

    #[test]
    fn separated_generator_produces_meaningful_sequences() {
        let mut rng = StdRng::seed_from_u64(42);
        let config = separated::SequenceGeneratorConfig::rv32_uniform(
            [SeparatedRV32Extensions::I, SeparatedRV32Extensions::M],
            8,
        )
        .with_meaningful_only(true)
        .with_strict_extension_quota(true)
        .with_max_attempts_per_instruction(128)
        .with_order(GenerationOrder::RandomShuffle);

        let sequences = separated::generate_instruction_sequences_with_rng(&mut rng, &config)
            .expect("failed to generate meaningful RV32 separated sequence vector");

        assert_eq!(sequences.len(), 16);
        assert!(sequences.iter().all(sequence_is_meaningful));
    }

    #[test]
    fn merged_generator_produces_meaningful_sequences() {
        let mut rng = StdRng::seed_from_u64(1234);
        let config = merged::SequenceGeneratorConfig::rv64_uniform(
            [MergedRV64Extensions::I, MergedRV64Extensions::M],
            8,
        )
        .with_meaningful_only(true)
        .with_strict_extension_quota(true)
        .with_max_attempts_per_instruction(128)
        .with_order(GenerationOrder::RandomShuffle);

        let sequences = merged::generate_instruction_sequences_with_rng(&mut rng, &config)
            .expect("failed to generate meaningful RV64 merged sequence vector");

        assert_eq!(sequences.len(), 16);
        assert!(sequences.iter().all(sequence_is_meaningful));
    }

    #[test]
    fn merged_and_separated_instruction_vec_apis_return_requested_count() {
        let mut rng_sep = StdRng::seed_from_u64(7);
        let sep_config =
            separated::SequenceGeneratorConfig::rv64_uniform([SeparatedRV64Extensions::I], 5)
                .with_meaningful_only(false)
                .with_strict_extension_quota(true)
                .with_max_attempts_per_instruction(16)
                .with_order(GenerationOrder::Sequential);

        let separated_instructions =
            separated::generate_instructions_with_rng(&mut rng_sep, &sep_config)
                .expect("failed to generate separated instruction vector");
        assert_eq!(separated_instructions.len(), 5);

        let mut rng_merged = StdRng::seed_from_u64(9);
        let merged_config =
            merged::SequenceGeneratorConfig::rv64_uniform([MergedRV64Extensions::I], 6)
                .with_meaningful_only(false)
                .with_strict_extension_quota(true)
                .with_max_attempts_per_instruction(16)
                .with_order(GenerationOrder::Sequential);

        let merged_instructions =
            merged::generate_instructions_with_rng(&mut rng_merged, &merged_config)
                .expect("failed to generate merged instruction vector");
        assert_eq!(merged_instructions.len(), 6);
    }
}
