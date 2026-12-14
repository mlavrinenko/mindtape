//! The retired helper words, kept only for a task-scope commit rule's state
//! wrapper (`head(...)`, `staged(...)`, `worktree(...)`) until that surface
//! moves to Typst.
//!
//! Ordinary filters reject every word here. Their sources generate or scan as
//! Typst, and the old-language registry in [`super::eval`] carries only the
//! surviving words. A commit rule's inner expression still walks the old tree
//! directly through [`crate::filter::eval_bool`], and
//! [`crate::filter::Ctx::in_state`] sets `legacy` only for that path. When the
//! commit record migration lands this module goes with it.

// The retired helper words keep their old implementation verbatim until the
// commit-record migration deletes this module, so clones against the old path
// are intentional.
// jscpd:ignore-start
use evalexpr::{DefaultNumericTypes, Node, Operator};
use regex::Regex;

use crate::config::Config;
use crate::filter::expr::{call_args, describe, extract_literal, restore_name, unwrap_root};
use crate::filter::predicates::text_only_value;
use crate::filter::{Ctx, FilterError, field_value};
use crate::model::Task;
use crate::model::fields::{self, FieldValue};
use crate::num_text::format_num;

/// One retired word in boolean position. `None` when `name` is not a retired
/// helper. The caller then reports an unknown function.
pub(crate) fn word(
    name: &str,
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Option<Result<bool, FilterError>> {
    let result = match name {
        "has" => crate::filter::predicates::has_call(children, ctx.task, ctx.config),
        "miss" => single_identifier(children, "miss").and_then(|field| {
            Ok(!crate::filter::predicates::present(
                ctx.task, &field, ctx.config,
            )?)
        }),
        "has_tag" => single_literal(children, "has_tag").map(|tag| {
            ctx.task
                .tags
                .iter()
                .chain(&ctx.task.derived_tags)
                .any(|owned| owned == &tag)
        }),
        "has_link" => single_literal(children, "has_link")
            .map(|kind| ctx.task.link_targets(&kind).next().is_some()),
        "contains" => contains_call(children, ctx.task, ctx.config),
        "starts_with" => starts_with_call(children, ctx),
        "matches" => string_pair(children, "matches", "matches(title, \"^Add \")")
            .and_then(|(value, pattern)| matches_call(value, pattern, ctx)),
        "in_dict" => in_dict_call(children, ctx),
        "word" => Err(word_is_not_boolean()),
        "len" => Err(non_boolean(
            "len() is a number, not a condition",
            "len(derived.changes) <= 5",
        )),
        "count" => Err(non_boolean(
            "count() is a number, not a condition",
            "count(status == \"wip\") <= 1",
        )),
        _ => return None,
    };
    Some(result)
}

/// `len(field)` as a comparison side for a legacy task-scope expression.
pub(crate) fn len_value(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<f64, FilterError> {
    let args = call_args(children);
    let [field] = args.as_slice() else {
        return Err(FilterError::Invalid("len() needs one field".to_owned()));
    };
    let name = crate::filter::expr::extract_identifier(field).map_err(FilterError::Invalid)?;
    match field_value(ctx.task, &name, ctx.config)? {
        FieldValue::List(items) => Ok(items.len() as f64),
        FieldValue::Missing => Ok(0.0),
        _ => Err(FilterError::call(
            "len() reads a list field",
            "len(derived.changes) <= 5",
        )),
    }
}

/// `contains(needle)` / `contains(needle, field, ...)`, needle first.
fn contains_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    config: &Config,
) -> Result<bool, FilterError> {
    let args = call_args(children);
    let Some((needle_node, field_nodes)) = args.split_first() else {
        return Err(FilterError::call(
            "contains() needs the text to look for",
            "contains(\"login\", title)",
        ));
    };
    let needle = extract_literal(needle_node).map_err(FilterError::Invalid)?;
    let names: Vec<String> = if field_nodes.is_empty() {
        crate::filter::default_contains_fields(config)
    } else {
        field_nodes
            .iter()
            .map(|node| crate::filter::expr::extract_identifier(node).map_err(FilterError::Invalid))
            .collect::<Result<Vec<_>, _>>()?
    };
    let values = names
        .iter()
        .map(|name| contains_value(task, name, config))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(values.iter().any(|value| contains_ci(value, &needle)))
}

/// Resolve a `contains()` haystack for `name`: the text-only tier first, then
/// a comparable field. Names outside the contains vocabulary are unknown.
fn contains_value(task: &Task, name: &str, config: &Config) -> Result<FieldValue, FilterError> {
    if !fields::is_contains_field(name) {
        return Err(FilterError::UnknownField(name.to_owned()));
    }
    match text_only_value(task, name) {
        Some(text) => Ok(FieldValue::Str(text)),
        None => field_value(task, name, config),
    }
}

fn contains_ci(value: &FieldValue, needle: &str) -> bool {
    let haystack = match value {
        FieldValue::Str(text) => text.clone(),
        FieldValue::Num(num) => format_num(*num),
        _ => return false,
    };
    fold_case(&haystack).contains(&fold_case(needle))
}

fn fold_case(text: &str) -> String {
    text.to_lowercase()
}

/// `starts_with("text", field)`: the named text field opens with the text,
/// ignoring case.
fn starts_with_call(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<bool, FilterError> {
    const EXAMPLE: &str = "starts_with(\"fix\", title)";
    let [needle, field] = call_pair(children, "starts_with", EXAMPLE)?;
    let needle = extract_literal(needle).map_err(|err| {
        FilterError::call(
            format!("starts_with() takes the text first: {err}"),
            EXAMPLE,
        )
    })?;
    let name = crate::filter::expr::extract_identifier(field).map_err(|err| {
        FilterError::call(
            format!("starts_with() takes one field second: {err}"),
            EXAMPLE,
        )
    })?;
    if !fields::is_contains_field(&name) {
        return Err(FilterError::call(
            format!("starts_with() reads a field contains() searches, not '{name}'"),
            EXAMPLE,
        ));
    }
    match contains_value(ctx.task, &name, ctx.config)? {
        FieldValue::Str(text) => Ok(fold_case(&text).starts_with(&fold_case(&needle))),
        FieldValue::Missing => Ok(false),
        FieldValue::Num(_) | FieldValue::Bool(_) | FieldValue::List(_) | FieldValue::Record(_) => {
            Err(FilterError::call(
                format!("starts_with() reads text, and '{name}' is not text"),
                EXAMPLE,
            ))
        }
    }
}

/// `matches(value, "regex")`: the value's text matches an unanchored regex.
fn string_pair<'n>(
    children: &'n [Node<DefaultNumericTypes>],
    name: &str,
    example: &'static str,
) -> Result<(&'n Node<DefaultNumericTypes>, &'n Node<DefaultNumericTypes>), FilterError> {
    let [first, second] = call_pair(children, name, example)?;
    Ok((first, second))
}

fn matches_call(
    value: &Node<DefaultNumericTypes>,
    pattern: &Node<DefaultNumericTypes>,
    ctx: &Ctx,
) -> Result<bool, FilterError> {
    let pattern = extract_literal(pattern).map_err(|_| {
        FilterError::call(
            "matches() takes its pattern second, as a quoted string",
            "matches(title, \"^Add \")",
        )
    })?;
    let regex = Regex::new(&pattern).map_err(|err| {
        FilterError::Invalid(format!(
            "matches() was given a bad regex '{pattern}': {err}"
        ))
    })?;
    Ok(string_value(value, ctx.task, ctx.old, ctx.config)?
        .is_some_and(|text| regex.is_match(&text)))
}

/// `in_dict("name", <string expr>)`: membership under the dictionary's case.
fn in_dict_call(children: &[Node<DefaultNumericTypes>], ctx: &Ctx) -> Result<bool, FilterError> {
    let (name_node, value) =
        string_pair(children, "in_dict", "in_dict(\"verbs\", word(title, 1))")?;
    let name = extract_literal(name_node).map_err(|_| {
        FilterError::call(
            "in_dict() takes the dictionary name first, as a quoted string",
            "in_dict(\"verbs\", word(title, 1))",
        )
    })?;
    let dicts = ctx.config.compiled_dicts();
    let dict = dicts.get(&name).ok_or_else(|| FilterError::UnknownDict {
        unknown: crate::suggest::Unknown::among(&name, dicts.names()),
        name: name.clone(),
    })?;
    Ok(
        string_value(value, ctx.task, ctx.old, ctx.config)?
            .is_some_and(|text| dict.contains(&text)),
    )
}

/// Resolve a node where the old language expects a string: a literal, a field,
/// `word(...)` or `old(...)`.
fn string_value(
    node: &Node<DefaultNumericTypes>,
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::Const { .. } | Operator::Neg => extract_literal(node)
            .map(Some)
            .map_err(FilterError::Invalid),
        Operator::VariableIdentifierRead { identifier } => {
            string_field(task, &restore_name(identifier), config)
        }
        Operator::FunctionIdentifier { identifier } => string_call(
            &restore_name(identifier),
            node.children(),
            task,
            old,
            config,
        ),
        _ => Err(FilterError::Invalid(format!(
            "expected a string, a field, word(...) or old(...), got {}",
            describe(node)
        ))),
    }
}

fn string_field(task: &Task, name: &str, config: &Config) -> Result<Option<String>, FilterError> {
    if let Some(text) = text_only_value(task, name) {
        return Ok(Some(text));
    }
    refuses_records(name)?;
    match field_value(task, name, config)? {
        FieldValue::Str(text) => Ok(Some(text)),
        FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_) => Ok(None),
        FieldValue::Num(_) => Err(FilterError::Invalid(format!(
            "'{name}' is a number; word(), matches() and in_dict() read text fields"
        ))),
        FieldValue::Bool(_) => Err(FilterError::Invalid(format!(
            "'{name}' is a boolean; word(), matches() and in_dict() read text fields"
        ))),
    }
}

fn string_call(
    name: &str,
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    match name {
        "word" => word_call(children, task, old, config),
        "old" => old_string(children, old, config),
        other => Err(FilterError::call(
            format!(
                "'{other}(...)' is a condition, not text; only word(...) and old(...) give text"
            ),
            "in_dict(\"verbs\", word(title, 1))",
        )),
    }
}

fn old_string(
    children: &[Node<DefaultNumericTypes>],
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    match crate::filter::strings::old_value(children, old, config)? {
        FieldValue::Str(text) => Ok(Some(text)),
        FieldValue::Num(_) => Err(FilterError::Invalid(
            "old() reads a number here; word(), matches() and in_dict() read text fields"
                .to_owned(),
        )),
        FieldValue::Bool(_) => Err(FilterError::Invalid(
            "old() reads a boolean here; word(), matches() and in_dict() read text fields"
                .to_owned(),
        )),
        FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_) => Ok(None),
    }
}

fn refuses_records(name: &str) -> Result<(), FilterError> {
    match crate::model::collection::collection(name)
        .and_then(crate::model::collection::Collection::text_refusal)
    {
        Some(refusal) => Err(FilterError::Invalid(refusal)),
        None => Ok(()),
    }
}

fn word_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    let (value, index) = string_pair(children, "word", "word(title, 1)")?;
    let literal = extract_literal(index).map_err(FilterError::Invalid)?;
    let position = match literal.parse::<usize>() {
        Ok(position) if position >= 1 => position,
        _ => {
            return Err(FilterError::call(
                format!("word() counts from 1, not '{literal}'"),
                "word(title, 1)",
            ));
        }
    };
    let Some(text) = string_value(value, task, old, config)? else {
        return Ok(None);
    };
    Ok(nth_word(&text, position))
}

fn nth_word(text: &str, position: usize) -> Option<String> {
    let word = text
        .split_whitespace()
        .nth(position - 1)?
        .trim_matches(|c: char| !c.is_alphanumeric());
    (!word.is_empty()).then(|| word.to_owned())
}

fn call_pair<'n>(
    children: &'n [Node<DefaultNumericTypes>],
    name: &str,
    example: &'static str,
) -> Result<[&'n Node<DefaultNumericTypes>; 2], FilterError> {
    let args = call_args(children);
    let [first, second] = args.as_slice() else {
        return Err(FilterError::call(
            format!("{name}() takes two arguments"),
            example,
        ));
    };
    Ok([*first, *second])
}

fn word_is_not_boolean() -> FilterError {
    FilterError::call(
        "word() gives text, not a condition",
        "in_dict(\"verbs\", word(title, 1))",
    )
}

fn non_boolean(message: &str, example: &'static str) -> FilterError {
    FilterError::call(message, example)
}

fn single_literal(
    children: &[Node<DefaultNumericTypes>],
    name: &str,
) -> Result<String, FilterError> {
    match children {
        [arg] => extract_literal(arg).map_err(FilterError::Invalid),
        _ => Err(FilterError::Invalid(format!("{name}() needs one argument"))),
    }
}

fn single_identifier(
    children: &[Node<DefaultNumericTypes>],
    name: &str,
) -> Result<String, FilterError> {
    match children {
        [arg] => crate::filter::expr::extract_identifier(arg).map_err(FilterError::Invalid),
        _ => Err(FilterError::Invalid(format!("{name}() needs one argument"))),
    }
}
// jscpd:ignore-end

#[cfg(test)]
#[path = "legacy_tests.rs"]
mod tests;
