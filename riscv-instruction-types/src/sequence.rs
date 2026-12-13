//! Typed instruction sequences and their canonical multi-line assembly form.

use serde::{Deserialize, Serialize};

use crate::{
    AsmDecode, AsmDecodeWithContext, AsmEncode, AsmParseError, InstructionSequenceItem,
    IsaDecodeContext, IsaProfile, PseudoInstruction, RandomGenerationError,
};

const MAIN_INSTRUCTION_MARKER: &str = "# riscv-instruction-sequence: main";

/// One target instruction plus ordered setup and observation instructions.
///
/// `pre_instructions` establish the target's execution contract;
/// `post_instructions` capture effects or restore state. They are part of the
/// semantic unit and survive Serde and assembly round trips.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionSequence<T> {
    /// Vector of pre instructions executed before the main instruction (can be empty)
    pub pre_instructions: Vec<T>,
    /// The final actual instruction
    pub instruction: T,
    /// Vector of post instructions executed after the main instruction
    pub post_instructions: Vec<T>,
}

impl<T> InstructionSequence<T> {
    /// Construct a sequence containing only `instruction`.
    pub fn new(instruction: T) -> Self {
        Self {
            pre_instructions: Vec::new(),
            instruction,
            post_instructions: Vec::new(),
        }
    }

    /// Visit every pseudo-instruction in execution order.
    pub fn try_for_each_pseudo_instruction<E, F>(&self, mut f: F) -> Result<(), E>
    where
        T: InstructionSequenceItem,
        F: FnMut(&PseudoInstruction) -> Result<(), E>,
    {
        for instruction in &self.pre_instructions {
            if let Some(pseudo) = instruction.as_pseudo_instruction() {
                f(pseudo)?;
            }
        }
        if let Some(pseudo) = self.instruction.as_pseudo_instruction() {
            f(pseudo)?;
        }
        for instruction in &self.post_instructions {
            if let Some(pseudo) = instruction.as_pseudo_instruction() {
                f(pseudo)?;
            }
        }
        Ok(())
    }

    /// Validate every helper against an exact ISA profile.
    pub fn validate_for_profile(&self, profile: IsaProfile) -> Result<(), RandomGenerationError>
    where
        T: InstructionSequenceItem,
    {
        self.try_for_each_pseudo_instruction(|pseudo| pseudo.validate_for_profile(profile))
    }

    /// Validate that helper widths agree with an assembly decode context.
    pub fn validate_asm_decode_context(
        &self,
        ctx: IsaDecodeContext,
    ) -> Result<(), RandomGenerationError>
    where
        T: InstructionSequenceItem,
    {
        self.try_for_each_pseudo_instruction(|pseudo| pseudo.validate_asm_decode_context(ctx))
    }
}

impl<T: AsmEncode + InstructionSequenceItem> AsmEncode for InstructionSequence<T> {
    fn encode_asm(&self) -> String {
        let mut out = String::new();
        for instruction in &self.pre_instructions {
            out.push_str(&instruction.encode_asm());
            out.push('\n');
        }
        if self
            .pre_instructions
            .iter()
            .any(|instruction| !instruction.is_pseudo_instruction())
            || self
                .post_instructions
                .iter()
                .any(|instruction| !instruction.is_pseudo_instruction())
        {
            out.push_str(MAIN_INSTRUCTION_MARKER);
            out.push('\n');
        }
        out.push_str(&self.instruction.encode_asm());
        if !self.post_instructions.is_empty() {
            for instruction in &self.post_instructions {
                out.push('\n');
                out.push_str(&instruction.encode_asm());
            }
        }
        out
    }
}

impl<T: AsmEncode + InstructionSequenceItem> std::fmt::Display for InstructionSequence<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl<T> AsmDecode for InstructionSequence<T>
where
    T: AsmDecode + InstructionSequenceItem,
{
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        decode_sequence_with(input, |line| T::decode_asm(line))
    }
}

impl<T> std::str::FromStr for InstructionSequence<T>
where
    T: AsmDecode + InstructionSequenceItem,
{
    type Err = AsmParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        <Self as AsmDecode>::decode_asm(s)
    }
}

impl<T> AsmDecodeWithContext for InstructionSequence<T>
where
    T: AsmDecodeWithContext + InstructionSequenceItem,
{
    fn decode_asm_with_context(input: &str, ctx: IsaDecodeContext) -> Result<Self, AsmParseError> {
        let sequence = decode_sequence_with(input, |line| T::decode_asm_with_context(line, ctx))?;
        sequence.validate_asm_decode_context(ctx).map_err(|err| {
            AsmParseError::invalid_instruction("InstructionSequence", err.to_string())
        })?;
        Ok(sequence)
    }
}

fn decode_sequence_with<T, F>(
    input: &str,
    mut decode: F,
) -> Result<InstructionSequence<T>, AsmParseError>
where
    T: InstructionSequenceItem,
    F: FnMut(&str) -> Result<T, AsmParseError>,
{
    let raw_lines: Vec<_> = input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    if raw_lines.is_empty() {
        return Err(AsmParseError::empty_input("InstructionSequence"));
    }

    let marker_positions = raw_lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == MAIN_INSTRUCTION_MARKER).then_some(index))
        .collect::<Vec<_>>();
    if marker_positions.len() > 1 {
        return Err(AsmParseError::invalid_instruction(
            "InstructionSequence",
            "multiple main-instruction markers were provided",
        ));
    }
    let marked_main_idx = marker_positions.first().copied();
    let lines = raw_lines
        .iter()
        .copied()
        .filter(|line| *line != MAIN_INSTRUCTION_MARKER)
        .collect::<Vec<_>>();

    if lines.len() == 1 {
        return Ok(InstructionSequence {
            pre_instructions: Vec::new(),
            instruction: decode(lines[0])?,
            post_instructions: Vec::new(),
        });
    }

    // Decode all lines upfront using the same decode function
    let decoded: Vec<T> = lines
        .iter()
        .map(|line| decode(line))
        .collect::<Result<Vec<_>, _>>()?;

    let main_idx = if let Some(main_idx) = marked_main_idx {
        if main_idx >= decoded.len() {
            return Err(AsmParseError::invalid_instruction(
                "InstructionSequence",
                "main-instruction marker must be followed by an instruction",
            ));
        }
        if decoded[main_idx].is_pseudo_instruction() {
            return Err(AsmParseError::invalid_instruction(
                "InstructionSequence",
                "main-instruction marker points to a pseudo instruction",
            ));
        }
        Some(main_idx)
    } else {
        let mut matches = Vec::new();
        for candidate in 0..decoded.len() {
            if decoded[candidate].is_pseudo_instruction() {
                continue;
            }
            if decoded[..candidate]
                .iter()
                .all(InstructionSequenceItem::is_pseudo_instruction)
                && decoded[candidate + 1..]
                    .iter()
                    .all(InstructionSequenceItem::is_pseudo_instruction)
            {
                matches.push(candidate);
            }
        }
        if matches.len() == 1 {
            Some(matches[0])
        } else {
            None
        }
    };

    match main_idx {
        Some(main_idx) => {
            // We need to consume decoded — rebuild by splitting
            let mut decoded = decoded;
            let post_instructions: Vec<T> = decoded.drain(main_idx + 1..).collect();
            let instruction = decoded.remove(main_idx);
            let pre_instructions = decoded;
            Ok(InstructionSequence {
                pre_instructions,
                instruction,
                post_instructions,
            })
        }
        None => Err(AsmParseError::invalid_instruction(
            "InstructionSequence",
            "could not identify a unique main instruction line in the provided multi-line asm",
        )),
    }
}
