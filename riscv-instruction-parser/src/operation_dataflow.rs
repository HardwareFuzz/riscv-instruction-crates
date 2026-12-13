//! Conservative, non-evaluating dataflow extraction for Unified DB operations.
//!
//! This module never computes an instruction's numeric result. It accepts a
//! deliberately bounded Sail-like subset, follows temporary assignments and
//! complete `if`/`else` result paths, and returns the exact assembly operands
//! and architectural state classes that can influence a register output.
//! Unsupported syntax, helpers, incomplete paths, and unknown names fail
//! closed by returning `None`.

use riscv_instruction_schema::{ISABase, InstructionResultDependency as Dependency, Operand};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct OperationResultFlow {
    /// Explicit encoded operands used by the result, excluding an implicit
    /// read of the destination, which is represented by `reads_destination`.
    pub source_operands: BTreeSet<String>,
    /// Bit widths requested by memory reads that feed the result. The typed
    /// memory pass cross-checks these against the encoded access footprint.
    pub memory_read_widths_bits: BTreeSet<u16>,
    /// Number of syntactic memory reads in the operation body. Kept separate
    /// from the width set because two same-width reads would otherwise
    /// collapse into a single set element.
    pub memory_read_count: u16,
    /// Encoded operands used to calculate the address of each contributing
    /// memory read.
    pub memory_read_address_operands: BTreeSet<String>,
    pub dependencies: BTreeSet<Dependency>,
    pub reads_destination: bool,
    /// Extension/misa preconditions used only by guards that raise
    /// IllegalInstruction before the result is computed.
    pub legality_extensions: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Flow {
    operands: BTreeSet<String>,
    memory_read_widths_bits: BTreeSet<u16>,
    memory_read_address_operands: BTreeSet<String>,
    dependencies: BTreeSet<Dependency>,
    reads_destination: bool,
}

impl Flow {
    fn merge(&mut self, other: &Self) {
        self.operands.extend(other.operands.iter().cloned());
        self.memory_read_widths_bits
            .extend(other.memory_read_widths_bits.iter().copied());
        self.memory_read_address_operands
            .extend(other.memory_read_address_operands.iter().cloned());
        self.dependencies.extend(other.dependencies.iter().copied());
        self.reads_destination |= other.reads_destination;
    }
}

#[derive(Debug, Clone)]
enum Statement {
    Simple(String),
    SimpleBlock(Vec<Statement>),
    If {
        condition: String,
        then_body: Vec<Statement>,
        else_body: Option<Vec<Statement>>,
    },
}

#[derive(Debug, Clone, Default)]
struct PathState {
    locals: BTreeMap<String, Flow>,
    output: Option<Flow>,
    control: Flow,
    possible_xlens: BTreeSet<u8>,
}

/// Extract a complete result dependency contract for `destination` from a
/// Unified DB `operation()` body. `None` means the operation was not fully
/// understood and must not be treated as a portable scalar result.
pub(crate) fn analyze_operation(
    operation: Option<&str>,
    operands: &[Operand],
    destination: &str,
) -> Option<OperationResultFlow> {
    analyze_operation_for_bases(
        operation,
        operands,
        destination,
        &[ISABase::RV32, ISABase::RV64],
    )
}

pub(crate) fn analyze_operation_for_bases(
    operation: Option<&str>,
    operands: &[Operand],
    destination: &str,
    isa_bases: &[ISABase],
) -> Option<OperationResultFlow> {
    let operation = operation?;
    if operation.trim().is_empty() {
        return None;
    }
    let known_operands = operands
        .iter()
        .map(|operand| operand.name.as_str())
        .collect::<BTreeSet<_>>();
    if !known_operands.contains(destination) {
        return None;
    }

    let source = strip_comments(operation);
    let memory_read_count = count_memory_read_calls(&source)?;
    let mut parser = StatementParser::new(&source);
    let statements = parser.parse_program()?;
    let (statements, legality_extensions) = remove_legal_extension_guards(statements)?;

    let possible_xlens = isa_bases
        .iter()
        .map(|base| match base {
            ISABase::RV32 => 32,
            ISABase::RV64 => 64,
        })
        .collect::<BTreeSet<_>>();
    if possible_xlens.is_empty() {
        return None;
    }
    let mut paths = vec![PathState {
        possible_xlens,
        ..PathState::default()
    }];
    paths = execute_statements(&statements, paths, destination, &known_operands)?;
    if paths.is_empty() || paths.iter().any(|path| path.output.is_none()) {
        return None;
    }

    let mut result = Flow::default();
    for path in paths {
        result.merge(path.output.as_ref()?);
        result.merge(&path.control);
    }

    let reads_destination = result.reads_destination || result.operands.remove(destination);
    if !result
        .operands
        .iter()
        .all(|name| known_operands.contains(name.as_str()))
    {
        return None;
    }
    if !result.operands.is_empty() {
        result.dependencies.insert(Dependency::ExplicitOperands);
    }
    Some(OperationResultFlow {
        source_operands: result.operands,
        memory_read_widths_bits: result.memory_read_widths_bits,
        memory_read_count,
        memory_read_address_operands: result.memory_read_address_operands,
        dependencies: result.dependencies,
        reads_destination,
        legality_extensions,
    })
}

/// Screen whether an output is produced by the bounded, parser-supported
/// subset of the Unified DB operation language. This does not trace where
/// values come from, evaluate the operation, or prove normative result
/// uniqueness. Its result may be useful for catalog review, but consumers must
/// require a separately sourced ISA contract before admitting a comparison
/// oracle.
pub(crate) fn operation_has_deterministic_result(
    operation: Option<&str>,
    operands: &[Operand],
    destination: &str,
    isa_bases: &[ISABase],
) -> bool {
    let Some(operation) = operation.filter(|operation| !operation.trim().is_empty()) else {
        return false;
    };
    let known_operands = operands
        .iter()
        .map(|operand| operand.name.as_str())
        .collect::<BTreeSet<_>>();
    if !known_operands.contains(destination) {
        return false;
    }
    let source = strip_comments(operation);
    let Some(statements) = StatementParser::new(&source).parse_program() else {
        return false;
    };
    let Some((statements, _)) = remove_legal_extension_guards(statements) else {
        return false;
    };
    let possible_xlens = isa_bases
        .iter()
        .map(|base| match base {
            ISABase::RV32 => 32,
            ISABase::RV64 => 64,
        })
        .collect::<BTreeSet<_>>();
    if possible_xlens.is_empty() {
        return false;
    }
    let paths = vec![DefinednessPath {
        possible_xlens,
        ..DefinednessPath::default()
    }];
    validate_definedness_statements(&statements, paths, destination, &known_operands)
        .is_some_and(|paths| paths.iter().all(|path| path.destination_written))
}

#[derive(Debug, Clone, Default)]
struct DefinednessPath {
    locals: BTreeSet<String>,
    destination_written: bool,
    possible_xlens: BTreeSet<u8>,
}

fn validate_definedness_statements(
    statements: &[Statement],
    mut paths: Vec<DefinednessPath>,
    destination: &str,
    known_operands: &BTreeSet<&str>,
) -> Option<Vec<DefinednessPath>> {
    for statement in statements {
        match statement {
            Statement::SimpleBlock(nested) => {
                paths =
                    validate_definedness_statements(nested, paths, destination, known_operands)?;
            }
            Statement::Simple(statement) => {
                for path in &mut paths {
                    validate_definedness_simple(statement, path, destination, known_operands)?;
                }
            }
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                let mut split = Vec::new();
                for path in paths {
                    if !deterministic_expression(condition, &path.locals, known_operands) {
                        return None;
                    }
                    let xlen_test = xlen_equality_condition(condition);
                    let mut then_path = path.clone();
                    if let Some(expected_xlen) = xlen_test {
                        then_path
                            .possible_xlens
                            .retain(|actual_xlen| *actual_xlen == expected_xlen);
                    }
                    if !then_path.possible_xlens.is_empty() {
                        split.extend(validate_definedness_statements(
                            then_body,
                            vec![then_path],
                            destination,
                            known_operands,
                        )?);
                    }

                    let mut else_path = path;
                    if let Some(expected_xlen) = xlen_test {
                        else_path
                            .possible_xlens
                            .retain(|actual_xlen| *actual_xlen != expected_xlen);
                    }
                    if !else_path.possible_xlens.is_empty() {
                        let else_paths = if let Some(else_body) = else_body {
                            validate_definedness_statements(
                                else_body,
                                vec![else_path],
                                destination,
                                known_operands,
                            )?
                        } else {
                            vec![else_path]
                        };
                        split.extend(else_paths);
                    }
                    if split.len() > 64 {
                        return None;
                    }
                }
                paths = split;
            }
        }
    }
    Some(paths)
}

fn validate_definedness_simple(
    statement: &str,
    path: &mut DefinednessPath,
    destination: &str,
    known_operands: &BTreeSet<&str>,
) -> Option<()> {
    let statement = statement.trim();
    if statement.is_empty()
        || statement.starts_with("for ")
        || statement.starts_with("for(")
        || statement.starts_with("while ")
        || statement.starts_with("while(")
        || statement.starts_with("raise")
        || statement.starts_with("return")
        || contains_nondeterministic_operation_primitive(statement)
    {
        return None;
    }
    let (lhs, rhs) = split_assignment(statement)?;
    if !deterministic_expression(rhs, &path.locals, known_operands) {
        return None;
    }
    if let Some(register_destination) = register_assignment_destination(lhs)? {
        if register_destination != destination {
            // This proof is for one result. Hidden architectural side effects
            // need their own result contracts and are rejected here.
            return None;
        }
        path.destination_written = true;
        return Some(());
    }
    path.locals.insert(local_assignment_name(lhs)?);
    Some(())
}

/// Accept only constants, named state inputs, bit-vector operators, and the
/// small set of total architectural helpers modeled explicitly above. Unknown
/// helper functions fail closed because their definedness is not established
/// by operand-dependency analysis.
fn deterministic_expression(
    expression: &str,
    locals: &BTreeSet<String>,
    known_operands: &BTreeSet<&str>,
) -> bool {
    let bytes = expression.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte.is_ascii_digit() || byte == b'\'' {
            let Some(after) = scan_numeric_literal(bytes, index) else {
                return false;
            };
            index = after;
            continue;
        }
        if is_ident_start(byte) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_ident_continue(bytes[index]) {
                index += 1;
            }
            let identifier = &expression[start..index];
            match identifier {
                "X" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((register, after)) =
                        parse_simple_bracket_identifier(expression, index)
                    else {
                        return false;
                    };
                    if !known_operands.contains(register) && register != "x0" && register != "0" {
                        return false;
                    }
                    index = after;
                }
                "CSR" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((selector, after)) = parse_bracket_text(expression, index) else {
                        return false;
                    };
                    if selector.trim().is_empty() {
                        return false;
                    }
                    index = after;
                }
                "M" | "Mem" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((address, after)) = parse_bracket_text(expression, index) else {
                        return false;
                    };
                    if !deterministic_expression(address, locals, known_operands) {
                        return false;
                    }
                    index = after;
                }
                "read_memory" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((arguments, after)) = parse_call_arguments(expression, index) else {
                        return false;
                    };
                    if arguments.len() != 3
                        || parse_memory_width_bits(arguments[0]).is_none()
                        || !deterministic_expression(arguments[1], locals, known_operands)
                        || compact(arguments[2]) != "$encoding"
                    {
                        return false;
                    }
                    index = after;
                }
                "$signed" | "$unsigned" | "sext" | "zext" | "highest_set_bit"
                | "lowest_set_bit" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((arguments, after)) = parse_call_arguments(expression, index) else {
                        return false;
                    };
                    if arguments.is_empty()
                        || !arguments.iter().all(|argument| {
                            deterministic_expression(argument, locals, known_operands)
                        })
                    {
                        return false;
                    }
                    index = after;
                }
                "xlen" => {
                    index = skip_ascii_whitespace(bytes, index);
                    let Some((arguments, after)) = parse_call_arguments(expression, index) else {
                        return false;
                    };
                    if !arguments.is_empty() {
                        return false;
                    }
                    index = after;
                }
                "MXLEN" | "XLEN" | "PC" | "pc" | "mhartid" | "hartid" | "HartId" => {}
                _ if known_operands.contains(identifier) || locals.contains(identifier) => {}
                _ => return false,
            }
            continue;
        }
        if byte.is_ascii_punctuation()
            && matches!(
                byte,
                b'(' | b')'
                    | b'['
                    | b']'
                    | b'{'
                    | b'}'
                    | b','
                    | b':'
                    | b'+'
                    | b'-'
                    | b'*'
                    | b'&'
                    | b'|'
                    | b'^'
                    | b'~'
                    | b'!'
                    | b'<'
                    | b'>'
                    | b'='
                    | b'.'
            )
        {
            index += 1;
            continue;
        }
        return false;
    }
    true
}

fn contains_nondeterministic_operation_primitive(text: &str) -> bool {
    let normalized = text.to_ascii_lowercase();
    [
        "unpredictable",
        "unspecified",
        "undefined",
        "nondeterministic",
        "non_deterministic",
        "random",
    ]
    .iter()
    .any(|marker| normalized.contains(marker))
}

fn count_memory_read_calls(source: &str) -> Option<u16> {
    let bytes = source.as_bytes();
    let name = b"read_memory";
    let mut count = 0_u16;
    let mut index = 0;
    while index + name.len() <= bytes.len() {
        if &bytes[index..index + name.len()] == name {
            let before_is_identifier = index > 0 && is_ident_continue(bytes[index - 1]);
            let mut after = index + name.len();
            let after_is_identifier = bytes
                .get(after)
                .is_some_and(|byte| is_ident_continue(*byte));
            if !before_is_identifier && !after_is_identifier {
                after = skip_ascii_whitespace(bytes, after);
                if bytes.get(after) == Some(&b'(') {
                    count = count.checked_add(1)?;
                }
            }
            index += name.len();
        } else {
            index += 1;
        }
    }
    Some(count)
}

fn strip_comments(operation: &str) -> String {
    operation
        .lines()
        .map(|line| line.split_once('#').map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_legal_extension_guards(
    statements: Vec<Statement>,
) -> Option<(Vec<Statement>, BTreeSet<String>)> {
    let mut output = Vec::with_capacity(statements.len());
    let mut legality_extensions = BTreeSet::new();
    for statement in statements {
        match statement {
            Statement::SimpleBlock(nested) => {
                let (nested, nested_extensions) = remove_legal_extension_guards(nested)?;
                output.extend(nested);
                legality_extensions.extend(nested_extensions);
            }
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                if else_body.is_none() {
                    if let Some(extension) = legal_extension_guard(&condition, &then_body) {
                        legality_extensions.insert(extension);
                        continue;
                    }
                }
                let (then_body, then_extensions) = remove_legal_extension_guards(then_body)?;
                legality_extensions.extend(then_extensions);
                let else_body = if let Some(else_body) = else_body {
                    let (else_body, else_extensions) = remove_legal_extension_guards(else_body)?;
                    legality_extensions.extend(else_extensions);
                    Some(else_body)
                } else {
                    None
                };
                output.push(Statement::If {
                    condition,
                    then_body,
                    else_body,
                });
            }
            Statement::Simple(simple) => output.push(Statement::Simple(simple)),
        }
    }
    Some((output, legality_extensions))
}

/// Unified DB commonly repeats an extension implementation check before the
/// actual result. The guard can only raise IllegalInstruction and names both
/// the extension and `misa`; its successful path is guaranteed by selecting
/// an ISA profile that contains the instruction extension. No other condition
/// or exception body is ignored.
fn legal_extension_guard(condition: &str, body: &[Statement]) -> Option<String> {
    if body.len() != 1 {
        return None;
    }
    let extension = exact_extension_misa_guard(condition)?;
    match &body[0] {
        Statement::Simple(statement) => {
            let statement = compact(statement);
            (statement.starts_with("raise(")
                && statement.contains("ExceptionCode::IllegalInstruction")
                && !statement.contains(';'))
            .then_some(extension)
        }
        Statement::SimpleBlock(_) | Statement::If { .. } => None,
    }
}

fn exact_extension_misa_guard(condition: &str) -> Option<String> {
    let mut normalized = compact(condition);
    while normalized.starts_with('(') && normalized.ends_with(')') {
        let inner = &normalized[1..normalized.len() - 1];
        if matching_outer_parentheses(inner) {
            normalized = inner.to_string();
        } else {
            break;
        }
    }
    let prefix = "implemented?(ExtensionName::";
    let suffix = normalized.strip_prefix(prefix)?;
    let close = suffix.find(')')?;
    let extension = &suffix[..close];
    if !is_identifier(extension) {
        return None;
    }
    let remainder = &suffix[close + 1..];
    let expected = format!("&&(CSR[misa].{extension}==1'b0)");
    let expected_zero = format!("&&(CSR[misa].{extension}==0)");
    if remainder == expected || remainder == expected_zero {
        Some(extension.to_string())
    } else {
        None
    }
}

fn matching_outer_parentheses(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut depth = 0_i32;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 && index + 1 != bytes.len() {
                    return false;
                }
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Restrict control-flow paths for a direct XLEN equality. Generated
/// instruction rows carry the set of supported ISA bases, so an absent branch
/// is acceptable only when its XLEN cannot occur in that row.
fn xlen_equality_condition(condition: &str) -> Option<u8> {
    let mut normalized = compact(condition);
    while normalized.starts_with('(') && normalized.ends_with(')') {
        let inner = &normalized[1..normalized.len() - 1];
        if matching_outer_parentheses(inner) {
            normalized = inner.to_string();
        } else {
            break;
        }
    }
    let (left, right) = normalized.split_once("==")?;
    let value = if left == "xlen()" {
        right
    } else if right == "xlen()" {
        left
    } else {
        return None;
    };
    match value {
        "32" => Some(32),
        "64" => Some(64),
        _ => None,
    }
}

fn execute_statements(
    statements: &[Statement],
    mut paths: Vec<PathState>,
    destination: &str,
    known_operands: &BTreeSet<&str>,
) -> Option<Vec<PathState>> {
    for statement in statements {
        match statement {
            Statement::SimpleBlock(nested) => {
                paths = execute_statements(nested, paths, destination, known_operands)?;
            }
            Statement::Simple(statement) => {
                for path in &mut paths {
                    execute_simple(statement, path, destination, known_operands)?;
                }
            }
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                let mut split = Vec::new();
                for path in paths {
                    let condition_flow =
                        analyze_expression(condition, &path.locals, known_operands)?;
                    let xlen_test = xlen_equality_condition(condition);
                    let mut then_path = path.clone();
                    if let Some(expected_xlen) = xlen_test {
                        then_path
                            .possible_xlens
                            .retain(|actual_xlen| *actual_xlen == expected_xlen);
                    }
                    if !then_path.possible_xlens.is_empty() {
                        then_path.control.merge(&condition_flow);
                        let then_paths = execute_statements(
                            then_body,
                            vec![then_path],
                            destination,
                            known_operands,
                        )?;
                        split.extend(then_paths);
                    }

                    let mut else_path = path;
                    if let Some(expected_xlen) = xlen_test {
                        else_path
                            .possible_xlens
                            .retain(|actual_xlen| *actual_xlen != expected_xlen);
                    }
                    if !else_path.possible_xlens.is_empty() {
                        else_path.control.merge(&condition_flow);
                        let else_paths = if let Some(else_body) = else_body {
                            execute_statements(
                                else_body,
                                vec![else_path],
                                destination,
                                known_operands,
                            )?
                        } else {
                            vec![else_path]
                        };
                        split.extend(else_paths);
                    }
                    if split.len() > 64 {
                        return None;
                    }
                }
                paths = split;
            }
        }
    }
    Some(paths)
}

fn execute_simple(
    statement: &str,
    path: &mut PathState,
    destination: &str,
    known_operands: &BTreeSet<&str>,
) -> Option<()> {
    let statement = statement.trim();
    if statement.is_empty() {
        return Some(());
    }
    if statement.starts_with("for ")
        || statement.starts_with("for(")
        || statement.starts_with("while ")
        || statement.starts_with("while(")
        || statement.starts_with("raise")
        || statement.starts_with("return")
    {
        return None;
    }
    let (lhs, rhs) = split_assignment(statement)?;
    let flow = analyze_expression(rhs, &path.locals, known_operands)?;
    if let Some(register_destination) = register_assignment_destination(lhs)? {
        if register_destination != destination {
            // Another architectural register write makes this result contract
            // incomplete: tracking only one output would hide side effects.
            return None;
        }
        path.output = Some(flow);
        return Some(());
    }
    let local = local_assignment_name(lhs)?;
    path.locals.insert(local, flow);
    Some(())
}

fn split_assignment(statement: &str) -> Option<(&str, &str)> {
    let bytes = statement.as_bytes();
    let (mut parens, mut brackets, mut braces) = (0_i32, 0_i32, 0_i32);
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => parens += 1,
            b')' => parens -= 1,
            b'[' => brackets += 1,
            b']' => brackets -= 1,
            b'{' => braces += 1,
            b'}' => braces -= 1,
            b'=' if parens == 0
                && brackets == 0
                && braces == 0
                && bytes.get(index.wrapping_sub(1)) != Some(&b'=')
                && bytes.get(index + 1) != Some(&b'=')
                && bytes.get(index.wrapping_sub(1)) != Some(&b'!')
                && bytes.get(index.wrapping_sub(1)) != Some(&b'<')
                && bytes.get(index.wrapping_sub(1)) != Some(&b'>') =>
            {
                return Some((&statement[..index], &statement[index + 1..]));
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn register_assignment_destination(lhs: &str) -> Option<Option<String>> {
    let lhs = lhs.trim();
    if !lhs.starts_with("X[") {
        return Some(None);
    }
    let rest = &lhs[2..];
    let end = rest.find(']')?;
    let register = rest[..end].trim();
    if register.is_empty() || rest[end + 1..].trim() != "" {
        return None;
    }
    if !is_identifier(register) {
        return None;
    }
    Some(Some(register.to_string()))
}

fn local_assignment_name(lhs: &str) -> Option<String> {
    let lhs = lhs.trim();
    if lhs.contains('[') || lhs.contains(']') {
        return None;
    }
    let local = lhs.split_whitespace().last()?;
    is_identifier(local).then(|| local.to_string())
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
}

fn analyze_expression(
    expression: &str,
    locals: &BTreeMap<String, Flow>,
    known_operands: &BTreeSet<&str>,
) -> Option<Flow> {
    let mut flow = Flow::default();
    let bytes = expression.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte.is_ascii_digit() || byte == b'\'' {
            index = scan_numeric_literal(bytes, index)?;
            continue;
        }
        if is_ident_start(byte) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_ident_continue(bytes[index]) {
                index += 1;
            }
            let identifier = &expression[start..index];
            match identifier {
                "X" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'[') {
                        return None;
                    }
                    let (register, after) = parse_simple_bracket_identifier(expression, index)?;
                    index = after;
                    if !known_operands.contains(register) {
                        return None;
                    }
                    add_operand_flow(&mut flow, register, locals, known_operands)?;
                }
                "CSR" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'[') {
                        return None;
                    }
                    let (_, after) = parse_bracket_text(expression, index)?;
                    index = after;
                    flow.dependencies.insert(Dependency::ArchitecturalState);
                }
                "M" | "Mem" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'[') {
                        return None;
                    }
                    let (address, after) = parse_bracket_text(expression, index)?;
                    index = after;
                    flow.merge(&analyze_expression(address, locals, known_operands)?);
                    flow.dependencies.insert(Dependency::MemoryContents);
                }
                "read_memory" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'(') {
                        return None;
                    }
                    let (arguments, after) = parse_call_arguments(expression, index)?;
                    if arguments.len() != 3 {
                        return None;
                    }
                    // A load's declared byte footprint must be explicit and
                    // numeric. Accepting an identifier here without tracing
                    // its definition would hide a possible address-width or
                    // configuration dependency from the strict classifier.
                    let width_bits = parse_memory_width_bits(arguments[0])?;
                    flow.memory_read_widths_bits.insert(width_bits);
                    let address_flow = analyze_expression(arguments[1], locals, known_operands)?;
                    flow.memory_read_address_operands
                        .extend(address_flow.operands.iter().cloned());
                    flow.merge(&address_flow);
                    if compact(arguments[2]) != "$encoding" {
                        return None;
                    }
                    flow.dependencies.insert(Dependency::MemoryContents);
                    index = after;
                }
                "$signed" | "$unsigned" | "sext" | "zext" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'(') {
                        return None;
                    }
                    let (arguments, after) = parse_call_arguments(expression, index)?;
                    if arguments.is_empty() {
                        return None;
                    }
                    // The sign/zero extension helpers are pure transforms.
                    // Each argument still contributes its named dataflow.
                    for argument in arguments {
                        flow.merge(&analyze_expression(argument, locals, known_operands)?);
                    }
                    index = after;
                }
                "highest_set_bit" | "lowest_set_bit" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'(') {
                        return None;
                    }
                    let (arguments, after) = parse_call_arguments(expression, index)?;
                    if arguments.len() != 1 {
                        return None;
                    }
                    // These Unified DB bit-vector helpers are pure functions
                    // of their one bit-vector argument; their numeric result
                    // is never evaluated here.
                    flow.merge(&analyze_expression(arguments[0], locals, known_operands)?);
                    index = after;
                }
                "xlen" => {
                    index = skip_ascii_whitespace(bytes, index);
                    if bytes.get(index) != Some(&b'(') {
                        return None;
                    }
                    let (arguments, after) = parse_call_arguments(expression, index)?;
                    if !arguments.is_empty() {
                        return None;
                    }
                    flow.dependencies.insert(Dependency::ExecutionConfiguration);
                    index = after;
                }
                "MXLEN" | "XLEN" => {
                    flow.dependencies.insert(Dependency::ExecutionConfiguration);
                }
                "PC" | "pc" => {
                    flow.dependencies.insert(Dependency::ProgramCounter);
                }
                "mhartid" | "hartid" | "HartId" => {
                    flow.dependencies.insert(Dependency::HartOrPlatformState);
                }
                _ if known_operands.contains(identifier) => {
                    add_operand_flow(&mut flow, identifier, locals, known_operands)?;
                }
                _ if locals.contains_key(identifier) => {
                    flow.merge(locals.get(identifier)?);
                }
                _ => return None,
            }
            continue;
        }
        if byte.is_ascii_punctuation()
            && matches!(
                byte,
                b'(' | b')'
                    | b'['
                    | b']'
                    | b'{'
                    | b'}'
                    | b','
                    | b':'
                    | b'?'
                    | b'+'
                    | b'-'
                    | b'*'
                    | b'/'
                    | b'%'
                    | b'&'
                    | b'|'
                    | b'^'
                    | b'~'
                    | b'!'
                    | b'<'
                    | b'>'
                    | b'='
                    | b'.'
            )
        {
            index += 1;
            continue;
        }
        return None;
    }
    Some(flow)
}

fn add_operand_flow(
    flow: &mut Flow,
    name: &str,
    locals: &BTreeMap<String, Flow>,
    known_operands: &BTreeSet<&str>,
) -> Option<()> {
    if known_operands.contains(name) {
        flow.operands.insert(name.to_string());
        return Some(());
    }
    flow.merge(locals.get(name)?);
    Some(())
}

fn parse_simple_bracket_identifier<'a>(text: &'a str, open: usize) -> Option<(&'a str, usize)> {
    let (inside, after) = parse_bracket_text(text, open)?;
    let name = inside.trim();
    is_identifier(name).then_some((name, after))
}

fn parse_bracket_text<'a>(text: &'a str, open: usize) -> Option<(&'a str, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'[') {
        return None;
    }
    let mut depth = 1_i32;
    let mut index = open + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[open + 1..index], index + 1));
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn parse_call_arguments<'a>(text: &'a str, open: usize) -> Option<(Vec<&'a str>, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let mut parens = 1_i32;
    let mut brackets = 0_i32;
    let mut braces = 0_i32;
    let mut argument_start = open + 1;
    let mut arguments = Vec::new();
    let mut index = open + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => parens += 1,
            b')' => {
                parens -= 1;
                if parens == 0 {
                    let last = text[argument_start..index].trim();
                    if !last.is_empty() {
                        arguments.push(last);
                    }
                    return Some((arguments, index + 1));
                }
            }
            b'[' => brackets += 1,
            b']' => brackets -= 1,
            b'{' => braces += 1,
            b'}' => braces -= 1,
            b',' if parens == 1 && brackets == 0 && braces == 0 => {
                arguments.push(text[argument_start..index].trim());
                argument_start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn parse_memory_width_bits(argument: &str) -> Option<u16> {
    let value = compact(argument).parse::<u16>().ok()?;
    matches!(value, 8 | 16 | 32 | 64 | 128).then_some(value)
}

fn scan_numeric_literal(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'\'' | b'.') {
            index += 1;
        } else {
            break;
        }
    }
    (index > start).then_some(index)
}

fn skip_ascii_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

struct StatementParser<'a> {
    source: &'a str,
    position: usize,
}

impl<'a> StatementParser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            position: 0,
        }
    }

    fn parse_program(&mut self) -> Option<Vec<Statement>> {
        let statements = self.parse_sequence(false)?;
        self.skip_whitespace();
        (self.position == self.source.len()).then_some(statements)
    }

    fn parse_sequence(&mut self, in_block: bool) -> Option<Vec<Statement>> {
        let mut statements = Vec::new();
        loop {
            self.skip_whitespace();
            if self.position >= self.source.len() {
                return (!in_block).then_some(statements);
            }
            if self.peek() == Some('}') {
                if !in_block {
                    return None;
                }
                self.position += 1;
                return Some(statements);
            }
            statements.push(self.parse_statement()?);
        }
    }

    fn parse_statement(&mut self) -> Option<Statement> {
        self.skip_whitespace();
        if self.peek() == Some('{') {
            self.position += 1;
            return self
                .parse_sequence(true)
                .map(|statements| Statement::SimpleBlock(statements));
        }
        if self.consume_keyword("if") {
            self.skip_whitespace();
            let condition = self.read_parenthesized()?;
            let then_body = vec![self.parse_statement()?];
            self.skip_whitespace();
            let else_body = if self.consume_keyword("else") {
                Some(vec![self.parse_statement()?])
            } else {
                None
            };
            return Some(Statement::If {
                condition,
                then_body: flatten_blocks(then_body),
                else_body: else_body.map(flatten_blocks),
            });
        }
        self.read_simple().map(Statement::Simple)
    }

    fn read_simple(&mut self) -> Option<String> {
        let start = self.position;
        let bytes = self.source.as_bytes();
        let (mut parens, mut brackets, mut braces) = (0_i32, 0_i32, 0_i32);
        while self.position < bytes.len() {
            match bytes[self.position] {
                b'(' => parens += 1,
                b')' => {
                    parens -= 1;
                    if parens < 0 {
                        return None;
                    }
                }
                b'[' => brackets += 1,
                b']' => {
                    brackets -= 1;
                    if brackets < 0 {
                        return None;
                    }
                }
                b'{' => braces += 1,
                b'}' if braces > 0 => braces -= 1,
                b'}' if parens == 0 && brackets == 0 => break,
                b';' if parens == 0 && brackets == 0 && braces == 0 => {
                    let statement = self.source[start..self.position].trim().to_string();
                    self.position += 1;
                    return Some(statement);
                }
                _ => {}
            }
            self.position += 1;
        }
        None
    }

    fn read_parenthesized(&mut self) -> Option<String> {
        if self.peek() != Some('(') {
            return None;
        }
        let open = self.position;
        let bytes = self.source.as_bytes();
        let mut depth = 0_i32;
        while self.position < bytes.len() {
            match bytes[self.position] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        let content = self.source[open + 1..self.position].to_string();
                        self.position += 1;
                        return Some(content);
                    }
                }
                _ => {}
            }
            self.position += 1;
        }
        None
    }

    fn consume_keyword(&mut self, keyword: &str) -> bool {
        self.skip_whitespace();
        let rest = &self.source[self.position..];
        if !rest.starts_with(keyword) {
            return false;
        }
        let after = rest.as_bytes().get(keyword.len()).copied();
        if after.is_some_and(|byte| is_ident_continue(byte)) {
            return false;
        }
        self.position += keyword.len();
        true
    }

    fn skip_whitespace(&mut self) {
        while self
            .source
            .as_bytes()
            .get(self.position)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.position += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.source[self.position..].chars().next()
    }
}

fn flatten_blocks(statements: Vec<Statement>) -> Vec<Statement> {
    let mut flattened = Vec::new();
    for statement in statements {
        match statement {
            Statement::SimpleBlock(nested) => flattened.extend(flatten_blocks(nested)),
            other => flattened.push(other),
        }
    }
    flattened
}

