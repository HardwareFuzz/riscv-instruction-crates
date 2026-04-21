use std::{
    fmt::{self, Display},
    str::FromStr,
};

use serde::{Deserialize, Serialize};

use crate::{AsmParseError, InstructionSequenceItem};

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

impl<T: Display> Display for InstructionSequence<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for instruction in &self.pre_instructions {
            writeln!(f, "{}", instruction)?;
        }
        write!(f, "{}", self.instruction)?;

        if self.post_instructions.is_empty() {
            return Ok(());
        }

        writeln!(f)?;
        for (idx, instruction) in self.post_instructions.iter().enumerate() {
            if idx + 1 == self.post_instructions.len() {
                write!(f, "{}", instruction)?;
            } else {
                writeln!(f, "{}", instruction)?;
            }
        }
        Ok(())
    }
}

impl<T> FromStr for InstructionSequence<T>
where
    T: FromStr<Err = AsmParseError> + InstructionSequenceItem,
{
    type Err = AsmParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let lines: Vec<_> = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();

        if lines.is_empty() {
            return Err(AsmParseError::empty_input("InstructionSequence"));
        }

        if lines.len() == 1 {
            return Ok(Self {
                pre_instructions: Vec::new(),
                instruction: lines[0].parse::<T>()?,
                post_instructions: Vec::new(),
            });
        }

        let mut matches = Vec::new();

        for main_idx in 0..lines.len() {
            let instruction = match lines[main_idx].parse::<T>() {
                Ok(instruction) if !instruction.is_pseudo_instruction() => instruction,
                Err(_) => continue,
                _ => continue,
            };

            let pre_instructions: Result<Vec<_>, _> = lines[..main_idx]
                .iter()
                .map(|line| line.parse::<T>())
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
                .map(|line| line.parse::<T>())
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

            matches.push(Self {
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
}
