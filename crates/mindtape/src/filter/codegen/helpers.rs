//! The small pure helpers the filter code generator shares: syntax-tree
//! access, arity and operator tables, the function registry's arity, and Typst
//! string quoting.

use evalexpr::{DefaultNumericTypes, Node, Operator};

use crate::config::{Atom, Config};
use crate::filter::FilterError;
use crate::filter::expr::{call_args, extract_identifier, extract_literal, identifier_of};

/// The children of a binary node, or the language's incomplete refusal.
pub(super) fn children(
    node: &Node<DefaultNumericTypes>,
) -> Result<[&Node<DefaultNumericTypes>; 2], FilterError> {
    match node.children() {
        [left, right] => Ok([left, right]),
        _ => Err(incomplete()),
    }
}

pub(super) fn incomplete() -> FilterError {
    FilterError::Invalid("the filter is incomplete".to_owned())
}

pub(super) fn is_predicate(name: &str) -> bool {
    matches!(name, "terminal" | "ready" | "blocked")
}

pub(super) fn predicate_param(name: &str) -> &'static str {
    match name {
        "terminal" => "__mt_terminal",
        "ready" => "__mt_ready",
        _ => "__mt_blocked",
    }
}

pub(super) fn exists_error() -> FilterError {
    FilterError::call(
        "'exists' reads a commit state, and only a task-scope commit rule has one",
        "head(exists)",
    )
}

pub(super) fn non_boolean_error(name: &str) -> FilterError {
    match name {
        "changed" => FilterError::call(
            "changed() is a count, not a condition",
            "changed(\"worktree\") <= estimate.files",
        ),
        "count" => FilterError::call(
            "count() is a number, not a condition",
            "count(status == \"wip\") <= 1",
        ),
        "len" => FilterError::call(
            "len() is a number, not a condition",
            "len(derived.changes) <= 5",
        ),
        "count_paths" => FilterError::call(
            "count_paths() is a number, not a condition",
            "count_paths(derived.changes, \"@source\") <= 5",
        ),
        "old" => FilterError::call(
            "old() gives a value, not a condition",
            "old(\"kind\") == \"feat\"",
        ),
        "date" => FilterError::call(
            "date() gives a value, not a condition",
            "date(modified) == status.date",
        ),
        _ => FilterError::call(
            "word() gives text, not a condition",
            "in_dict(\"verbs\", word(title, 1))",
        ),
    }
}

fn registry(name: &str) -> Option<&'static crate::filter::FilterFunction> {
    crate::filter::functions()
        .iter()
        .find(|entry| entry.name == name)
}

pub(super) fn check_arity(name: &str, count: usize) -> Result<(), FilterError> {
    let Some(entry) = registry(name) else {
        return Ok(());
    };
    let min = usize::from(entry.arity.min);
    let max = entry.arity.max.map(usize::from);
    if count < min || max.is_some_and(|max| count > max) {
        return Err(arity_error(name));
    }
    Ok(())
}

pub(super) fn arity_error(name: &str) -> FilterError {
    FilterError::call(
        format!("{name}() takes the wrong number of arguments"),
        "status == \"wip\"",
    )
}

pub(super) fn single_literal(
    args: &[&Node<DefaultNumericTypes>],
    name: &str,
) -> Result<String, FilterError> {
    match args {
        [arg] => extract_literal(arg).map_err(FilterError::Invalid),
        _ => Err(arity_error(name)),
    }
}

pub(super) fn single_identifier(
    args: &[&Node<DefaultNumericTypes>],
    name: &str,
) -> Result<String, FilterError> {
    match args {
        [arg] => extract_identifier(arg).map_err(FilterError::Invalid),
        _ => Err(arity_error(name)),
    }
}

pub(super) fn ago_spec(children: &[Node<DefaultNumericTypes>]) -> Result<String, FilterError> {
    let args = call_args(children);
    let [arg] = args.as_slice() else {
        return Err(FilterError::Invalid(
            "ago() takes one duration, like \"1 day\" or \"3 hours\"".to_owned(),
        ));
    };
    extract_literal(arg).map_err(FilterError::Invalid)
}

pub(super) fn comparison_symbol(op: &Operator<DefaultNumericTypes>) -> Option<&'static str> {
    match op {
        Operator::Eq => Some("=="),
        Operator::Neq => Some("!="),
        Operator::Lt => Some("<"),
        Operator::Gt => Some(">"),
        Operator::Leq => Some("<="),
        Operator::Geq => Some(">="),
        _ => None,
    }
}

pub(super) fn is_operand(node: &Node<DefaultNumericTypes>) -> bool {
    match crate::filter::expr::unwrap_root(node).operator() {
        Operator::VariableIdentifierRead { .. } => true,
        Operator::FunctionIdentifier { identifier } => matches!(
            identifier.as_str(),
            "old" | "date" | "changed" | "count" | "len" | "count_paths"
        ),
        _ => false,
    }
}

pub(super) fn comparison_field(node: &Node<DefaultNumericTypes>) -> Option<String> {
    let node = crate::filter::expr::unwrap_root(node);
    if let Operator::FunctionIdentifier { identifier } = node.operator()
        && identifier == "old"
        && let [arg] = call_args(node.children())[..]
        && let Ok(field) = extract_literal(arg)
    {
        return Some(field);
    }
    identifier_of(node).map(std::borrow::Cow::into_owned)
}

pub(super) fn side_name(node: &Node<DefaultNumericTypes>) -> String {
    comparison_field(node).unwrap_or_else(|| "value".to_owned())
}

pub(super) fn atom_literal(atom: Option<Atom>) -> &'static str {
    match atom {
        Some(Atom::Date) => "\"date\"",
        Some(Atom::DateTime) => "\"datetime\"",
        _ => "none",
    }
}

pub(super) fn is_derived_bare(config: &Config, name: &str) -> bool {
    config.tasks.collectors.iter().any(|spec| spec.name == name)
}

pub(super) fn check_unit(name: &str, unit: &str, config: &Config) -> Result<(), FilterError> {
    let declared = &config.tasks.estimate.units;
    if !declared.is_empty() && !declared.iter().any(|known| known == unit) {
        return Err(FilterError::UnknownField(name.to_owned()));
    }
    Ok(())
}

pub(super) fn key_list(rest: &str) -> String {
    let mut keys: Vec<String> = rest.split('.').map(quoted).collect();
    // Typst reads `(a)` as a parenthesised value, not a one-item array.
    keys.push(String::new());
    keys.join(", ")
}

/// `text` as a Typst string literal.
pub(super) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
