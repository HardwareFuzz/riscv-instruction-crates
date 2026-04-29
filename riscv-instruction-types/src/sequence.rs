use serde::{Deserialize, Serialize};

use crate::{
    AsmDecode, AsmDecodeWithContext, AsmEncode, AsmParseError, IsaDecodeContext,
    InstructionSequenceItem,
};

/// Instruction sequence containing zero or more pre instructions followed by a single actual instruction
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
    pub fn new(instruction: T) -> Self {
        Self {
            pre_instructions: Vec::new(),
            instruction,
            post_instructions: Vec::new(),
        }
    }
}

impl<T: AsmEncode> AsmEncode for InstructionSequence<T> {
    fn encode_asm(&self) -> String {
        let mut out = String::new();
        for instruction in &self.pre_instructions {
            out.push_str(&instruction.encode_asm());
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

impl<T: AsmEncode> std::fmt::Display for InstructionSequence<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode_asm())
    }
}

impl<T> AsmDecode for InstructionSequence<T>
where
    T: AsmDecode + InstructionSequenceItem,
{
    fn decode_asm(input: &str) -> Result<Self, AsmParseError> {
        decode_sequence(input, |line| T::decode_asm(line))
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
    T: AsmDecodeWithContext + AsmDecode + InstructionSequenceItem,
{
    fn decode_asm_with_context(input: &str, ctx: IsaDecodeContext) -> Result<Self, AsmParseError> {
        decode_sequence(input, |line| T::decode_asm_with_context(line, ctx))
    }
}

fn decode_sequence<T, F>(input: &str, mut decode: F) -> Result<InstructionSequence<T>, AsmParseError>
where
    T: AsmDecode + InstructionSequenceItem,
    F: FnMut(&str) -> Result<T, AsmParseError>,
{
    let lines: Vec<_> = input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    if lines.is_empty() {
        return Err(AsmParseError::empty_input("InstructionSequence"));
    }

    if lines.len() == 1 {
        return Ok(InstructionSequence {
            pre_instructions: Vec::new(),
            instruction: decode(lines[0])?,
            post_instructions: Vec::new(),
        });
    }

    let mut matches = Vec::new();

    for main_idx in 0..lines.len() {
        let instruction = match decode(lines[main_idx]) {
            Ok(instruction) if !instruction.is_pseudo_instruction() => instruction,
            Err(_) => continue,
            _ => continue,
        };

        let pre_instructions: Result<Vec<_>, _> = lines[..main_idx]
            .iter()
            .map(|line| T::decode_asm(line))
            .collect();
        let pre_instructions = match pre_instructions {
            Ok(pre_instructions)
                if pre_instructions
                    .iter()
                    .all(InstructionSequenceItem::is_pseudo_instruction) =>
            {
                pre_instructions
            }
            Err(_) => continue,
            _ => continue,
        };

        let post_instructions: Result<Vec<_>, _> = lines[main_idx + 1..]
            .iter()
            .map(|line| T::decode_asm(line))
            .collect();
        let post_instructions = match post_instructions {
            Ok(post_instructions)
                if post_instructions
                    .iter()
                    .all(InstructionSequenceItem::is_pseudo_instruction) =>
            {
                post_instructions
            }
            Err(_) => continue,
            _ => continue,
        };

        matches.push(InstructionSequence {
            pre_instructions,
            instruction,
            post_instructions,
        });
    }

    match matches.len() {
        1 => Ok(matches.pop().expect("single match exists")),
        0 => Err(AsmParseError::invalid_instruction(
            "InstructionSequence",
            "could not identify a unique main instruction line in the provided multi-line asm",
        )),
        count => Err(AsmParseError::invalid_instruction(
            "InstructionSequence",
            format!(
                "found {count} possible main instruction lines; multi-line asm is ambiguous"
            ),
        )),
    }
}
