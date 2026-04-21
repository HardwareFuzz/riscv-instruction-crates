use crate::AsmParseError;
use crate::validated::sign_extend;

pub trait AsmScalar: Sized {
    fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError>;
}

/// Trait for parsing a single assembly operand back into its typed model.
pub trait ParseAsmOperand: Sized {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError>;
}

fn parse_prefixed_u64(input: &str) -> Result<(bool, u64), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("literal is empty".to_string());
    }

    let (negative, rest) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    if rest.is_empty() {
        return Err("literal is missing digits".to_string());
    }

    let (radix, digits) =
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, hex)
        } else if let Some(bin) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            (2, bin)
        } else if let Some(oct) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
            (8, oct)
        } else {
            (10, rest)
        };

    if digits.is_empty() {
        return Err("literal is missing digits after radix prefix".to_string());
    }

    let value = u64::from_str_radix(digits, radix)
        .map_err(|err| format!("invalid numeric literal `{trimmed}`: {err}"))?;
    Ok((negative, value))
}

fn parse_signed_i64_literal(input: &str) -> Result<i64, String> {
    let trimmed = input.trim();
    let (negative, magnitude) = parse_prefixed_u64(trimmed)?;
    if negative {
        let signed = i64::try_from(magnitude)
            .map_err(|_| format!("signed literal `{trimmed}` is out of range for i64"))?;
        Ok(-signed)
    } else {
        i64::try_from(magnitude)
            .map_err(|_| format!("signed literal `{trimmed}` is out of range for i64"))
    }
}

fn parse_unsigned_u64_literal(input: &str) -> Result<u64, String> {
    let trimmed = input.trim();
    let (negative, magnitude) = parse_prefixed_u64(trimmed)?;
    if negative {
        return Err(format!("unsigned literal `{trimmed}` must not be negative"));
    }
    Ok(magnitude)
}

pub fn parse_asm_i64_literal(input: &str) -> Result<i64, AsmParseError> {
    parse_signed_i64_literal(input).map_err(|err| AsmParseError::invalid_operand("i64", err))
}

pub fn parse_asm_u64_literal(input: &str) -> Result<u64, AsmParseError> {
    parse_unsigned_u64_literal(input).map_err(|err| AsmParseError::invalid_operand("u64", err))
}

pub fn parse_asm_sign_extended_literal(
    input: &str,
    rendered_bits: u8,
) -> Result<i64, AsmParseError> {
    let raw = parse_asm_u64_literal(input)?;
    Ok(sign_extend(raw, rendered_bits))
}

pub fn asm_first_token(input: &str) -> Option<&str> {
    input.split_ascii_whitespace().next()
}

pub fn parse_asm_pattern(
    ty: &'static str,
    pattern: &str,
    input: &str,
) -> Result<std::collections::BTreeMap<String, String>, AsmParseError> {
    let pattern = pattern.trim();
    let input = input.trim();

    if pattern.is_empty() {
        if input.is_empty() {
            return Ok(std::collections::BTreeMap::new());
        }
        return Err(AsmParseError::syntax_mismatch(
            ty,
            format!("expected empty assembly, got `{input}`"),
        ));
    }

    if input.is_empty() {
        return Err(AsmParseError::empty_input(ty));
    }

    let mut captures = std::collections::BTreeMap::new();
    let mut pattern_pos = 0usize;
    let mut input_pos = 0usize;

    while let Some(open_offset) = pattern[pattern_pos..].find('{') {
        let open = pattern_pos + open_offset;
        let close = pattern[open..].find('}').ok_or_else(|| {
            AsmParseError::syntax_mismatch(ty, format!("malformed asm pattern `{pattern}`"))
        })? + open;

        let literal = &pattern[pattern_pos..open];
        if !input[input_pos..].starts_with(literal) {
            return Err(AsmParseError::syntax_mismatch(
                ty,
                format!("expected literal segment `{literal}` while matching `{input}`"),
            ));
        }
        input_pos += literal.len();

        let placeholder = &pattern[open + 1..close];
        pattern_pos = close + 1;

        let next_open = pattern[pattern_pos..]
            .find('{')
            .map(|offset| pattern_pos + offset)
            .unwrap_or(pattern.len());
        let next_literal = &pattern[pattern_pos..next_open];

        let capture_end = if next_literal.is_empty() {
            input.len()
        } else {
            input[input_pos..]
                .find(next_literal)
                .map(|offset| input_pos + offset)
                .ok_or_else(|| {
                    AsmParseError::syntax_mismatch(
                        ty,
                        format!(
                            "expected trailing literal `{next_literal}` while matching `{input}`"
                        ),
                    )
                })?
        };

        let captured = input[input_pos..capture_end].trim();
        if captured.is_empty() {
            return Err(AsmParseError::syntax_mismatch(
                ty,
                format!("missing value for operand `{placeholder}` in `{input}`"),
            ));
        }

        captures.insert(placeholder.to_string(), captured.to_string());
        input_pos = capture_end;
    }

    let trailing = &pattern[pattern_pos..];
    if !input[input_pos..].starts_with(trailing) {
        return Err(AsmParseError::syntax_mismatch(
            ty,
            format!("expected trailing literal `{trailing}` while matching `{input}`"),
        ));
    }
    input_pos += trailing.len();

    if input[input_pos..].trim().is_empty() {
        Ok(captures)
    } else {
        Err(AsmParseError::syntax_mismatch(
            ty,
            format!("unexpected trailing text `{}`", input[input_pos..].trim()),
        ))
    }
}

macro_rules! impl_signed_asm_scalar {
    ($($ty:ty),* $(,)?) => {
        $(
            impl AsmScalar for $ty {
                fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError> {
                    let value = parse_signed_i64_literal(input)
                        .map_err(|err| AsmParseError::invalid_operand(stringify!($ty), err))?;
                    <$ty>::try_from(value).map_err(|_| {
                        AsmParseError::invalid_operand(
                            stringify!($ty),
                            format!("literal `{}` is out of range for {}", input.trim(), stringify!($ty)),
                        )
                    })
                }
            }
        )*
    };
}

macro_rules! impl_unsigned_asm_scalar {
    ($($ty:ty),* $(,)?) => {
        $(
            impl AsmScalar for $ty {
                fn parse_asm_scalar(input: &str) -> Result<Self, AsmParseError> {
                    let value = parse_unsigned_u64_literal(input)
                        .map_err(|err| AsmParseError::invalid_operand(stringify!($ty), err))?;
                    <$ty>::try_from(value).map_err(|_| {
                        AsmParseError::invalid_operand(
                            stringify!($ty),
                            format!("literal `{}` is out of range for {}", input.trim(), stringify!($ty)),
                        )
                    })
                }
            }
        )*
    };
}

impl_signed_asm_scalar!(i8, i16, i32, i64);
impl_unsigned_asm_scalar!(u8, u16, u32, u64);

impl ParseAsmOperand for bool {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        match input.trim() {
            "0" | "false" => Ok(false),
            "1" | "true" => Ok(true),
            other => Err(AsmParseError::invalid_operand(
                "bool",
                format!("expected one of `0`, `1`, `false`, `true`, got `{other}`"),
            )),
        }
    }
}

impl ParseAsmOperand for String {
    fn parse_asm_operand(input: &str) -> Result<Self, AsmParseError> {
        Ok(input.trim().to_string())
    }
}
