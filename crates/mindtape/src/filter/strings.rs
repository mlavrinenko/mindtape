//! String-valued arguments in the filter language: `word()`, `matches()`,
//! `in_dict()` and `old("field")` in string position.
//!
//! Every other function in [`crate::filter`] takes a bare identifier or a
//! literal and returns a boolean, so the walk needed one return type. These
//! functions are the seam where an argument may itself be a computed string:
//! `in_dict("verbs", word(title, 1))`. That is what [`string_value`] adds, a
//! second resolution over the same [`Node`]s that yields text instead of a
//! verdict.
//!
//! A missing value never passes silently. A value that is simply not there
//! resolves to `None`, and every caller reads that as a non-match, as it does
//! under `==`, so `!matches(...)` holds. That covers a field the task does not
//! carry and a word past the end of the title. Everything else is a named
//! [`FilterError`]: an unknown dictionary, an invalid regex, a numeric field
//! where the language needs a string, a wrong argument count. They surface
//! where the expression runs, exactly as an unknown field name does. Config
//! load dry-runs every saved expression against a probe task. A view, a limit
//! or a `required` rule then reports its own bad filter by name at load
//! instead of quietly never firing.
//!
//! When a rule's `assert` reads false, [`dict_miss`] walks the expression again
//! for the `in_dict()` call that missed, so the refusal can report the
//! dictionary, the word and the entries nearest it ([`DictMiss`]).

use evalexpr::{DefaultNumericTypes, Node, Operator};
use regex::Regex;

use crate::config::{Config, Dict};
use crate::filter::expr::{
    call_args, describe, extract_literal, restore_name, two_args, unwrap_root,
};
use crate::filter::predicates::text_only_value;
use crate::filter::{FilterError, field_value};
use crate::model::Task;
use crate::model::fields::FieldValue;

/// Resolve a node standing where the language expects a string: a literal, a
/// field identifier, or a call that gives text (`word(...)`, `old("field")`).
///
/// `Ok(None)` is "there is no such value": a field the task does not carry, a
/// word index past the end. Every caller reads it as a non-match.
///
/// # Errors
/// [`FilterError::UnknownField`] for a name the registry does not know, and
/// [`FilterError::Invalid`] for a numeric field, a boolean-valued call, or an
/// operator that doesn't produce a string at all.
pub(crate) fn string_value(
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

/// Refuse a collection of records where a call reads text. Every text call
/// answers no value for a list, which suits an `x-<ns>` slot that may carry one
/// entry type on one task and another on the next. A record list doesn't carry
/// text, so going quiet would answer a question nobody asked.
fn refuses_records(name: &str) -> Result<(), FilterError> {
    match crate::model::collection::collection(name)
        .and_then(crate::model::collection::Collection::text_refusal)
    {
        Some(refusal) => Err(FilterError::Invalid(refusal)),
        None => Ok(()),
    }
}

/// A field read in string position. A numeric field is an error rather than a
/// formatted number: `word(priority, 1)` cannot mean anything, and reading it
/// as `"8"` would make it silently almost-work. An `x-<ns>` list reads as a
/// missing value, because one slot may hold a string on one task and a list on
/// the next. A list never equals a string under `==`. The text-only fields
/// `body`, `note` and `tags` read as `contains()` reads them
/// ([`text_only_value`]).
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

/// The calls that yield a string: `word()`, and `old()` in string position.
/// Every other function in the language returns a boolean, so naming one here
/// is a type error rather than an unknown name.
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

/// `old("field")` where the language expects a string: the pre-hook value when
/// it holds text. A number fails, as it does for a field read in string
/// position.
fn old_string(
    children: &[Node<DefaultNumericTypes>],
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    match old_value(children, old, config)? {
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

/// `old("field")`: the field's value on the draft from before any `[[on.add]]`
/// action ran, as a comparable string.
///
/// # Errors
/// A wrong argument count, a non-literal field name, or an unknown field. A
/// field the draft cannot answer (`id`, `path`, a `derived.<name>` record)
/// fails too, as does a missing pre-hook draft (an `old()` outside an add
/// hook's `when`).
pub(crate) fn old_value(
    children: &[Node<DefaultNumericTypes>],
    old: Option<&Task>,
    config: &Config,
) -> Result<FieldValue, FilterError> {
    const EXAMPLE: &str = "old(\"kind\") == \"feat\"";
    let args = call_args(children);
    let [arg] = args.as_slice() else {
        return Err(FilterError::call("old() takes one field name", EXAMPLE));
    };
    let name = extract_literal(arg)
        .map_err(|_| FilterError::call("old() takes its field name in double quotes", EXAMPLE))?;
    // A record field (`derived.changes`) is only answerable through its root's
    // capability, the same way an add `when` checks a read.
    let root = name.split(['.', '[']).next().unwrap_or(&name);
    if crate::rules::typst::add_unsafe(root) {
        return Err(FilterError::call(
            format!("old(\"{name}\") reads a value the add cannot know until the task is filed"),
            EXAMPLE,
        ));
    }
    let Some(task) = old else {
        return Err(FilterError::call(
            "old() reads the draft before the add hooks, and only an [[on.add]] when has one",
            EXAMPLE,
        ));
    };
    if let Some(text) = text_only_value(task, &name) {
        return Ok(FieldValue::Str(text));
    }
    refuses_records(&name)?;
    match field_value(task, &name, config)? {
        FieldValue::Str(text) => Ok(FieldValue::Str(text)),
        FieldValue::Num(number) => Ok(FieldValue::Num(number)),
        FieldValue::Bool(flag) => Ok(FieldValue::Bool(flag)),
        FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_) => {
            Ok(FieldValue::Missing)
        }
    }
}

/// `word(field, n)`: the n-th whitespace-separated token of a string value,
/// counting from 1, trimmed of every non-alphanumeric character at either end
/// (`"Fix:"` is the word `Fix`).
///
/// It takes no position on Typst markup: a title opening with a code span
/// yields the token inside the ticks, because the token is all a whitespace
/// split can see. Exempting such a title is the rule author's business, which
/// is what [`matches_call`] is for.
fn word_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<Option<String>, FilterError> {
    let [value, index] = call_pair(children, "word", "word(title, 1)")?;
    let position = word_index(index)?;
    let Some(text) = string_value(value, task, old, config)? else {
        return Ok(None);
    };
    Ok(nth_word(&text, position))
}

/// The n-th word of `text`, or `None` past the end. A token with no
/// alphanumeric character trims to an empty string and reads the same as a
/// missing word.
fn nth_word(text: &str, position: usize) -> Option<String> {
    let word = text
        .split_whitespace()
        .nth(position - 1)?
        .trim_matches(|c: char| !c.is_alphanumeric());
    (!word.is_empty()).then(|| word.to_owned())
}

/// The 1-based position argument. Zero and a negative both fail with the same
/// message, because both are the same misreading of where counting starts.
fn word_index(node: &Node<DefaultNumericTypes>) -> Result<usize, FilterError> {
    let literal = extract_literal(node).map_err(FilterError::Invalid)?;
    match literal.parse::<usize>() {
        Ok(position) if position >= 1 => Ok(position),
        _ => Err(FilterError::call(
            format!("word() counts from 1, not '{literal}'"),
            "word(title, 1)",
        )),
    }
}

/// `matches(field, "regex")`: the escape hatch a closed vocabulary needs. The
/// pattern is a Rust `regex`, unanchored, and must be a literal: it is part of
/// the rule, not part of the data.
///
/// # Errors
/// [`FilterError::Invalid`] on a wrong argument count, a non-literal pattern,
/// or a pattern `regex` refuses, and whatever [`string_value`] raises for the
/// first argument.
pub(crate) fn matches_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<bool, FilterError> {
    let [value, pattern] = call_pair(children, "matches", "matches(title, \"^Add \")")?;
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
    Ok(string_value(value, task, old, config)?.is_some_and(|text| regex.is_match(&text)))
}

/// The two arguments of `in_dict("name", <string expr>)`: the dictionary's
/// name, the compiled dictionary, and the word, `None` when there is none.
///
/// The check runs where the rule writes the name, not at lookup.
/// [`crate::config::Dicts::contains`] reads an unknown name as a miss, which
/// would turn a typo into a rule that silently never fires.
///
/// # Errors
/// [`FilterError::UnknownDict`] for a name the compiled dictionaries don't
/// carry, and [`FilterError::Invalid`] on a wrong argument count or a
/// non-literal name. [`string_value`] raises its own error for the second
/// argument.
fn in_dict_lookup<'c>(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &'c Config,
) -> Result<(String, &'c Dict, Option<String>), FilterError> {
    let [name, value] = call_pair(children, "in_dict", "in_dict(\"verbs\", word(title, 1))")?;
    let name = extract_literal(name).map_err(|_| {
        FilterError::call(
            "in_dict() takes the dictionary name first, as a quoted string",
            "in_dict(\"verbs\", word(title, 1))",
        )
    })?;
    let dicts = config.compiled_dicts();
    let dict = dicts.get(&name).ok_or_else(|| FilterError::UnknownDict {
        unknown: crate::suggest::Unknown::among(&name, dicts.names()),
        name: name.clone(),
    })?;
    Ok((name, dict, string_value(value, task, old, config)?))
}

/// `in_dict("name", <string expr>)`: membership in a configured or built-in
/// dictionary, under that dictionary's own `case`.
///
/// # Errors
/// As [`in_dict_lookup`].
pub(crate) fn in_dict_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    old: Option<&Task>,
    config: &Config,
) -> Result<bool, FilterError> {
    let (_, dict, word) = in_dict_lookup(children, task, old, config)?;
    Ok(word.is_some_and(|text| dict.contains(&text)))
}

/// How many of a dictionary's entries a [`DictMiss`] names.
const NEAREST_ENTRIES: usize = 3;

/// An `in_dict()` call that answered no: the dictionary, the word it lacks,
/// and up to three of its entries nearest that word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictMiss {
    /// The dictionary the call names.
    pub dict: String,
    /// The word the dictionary lacks, as the task spells it.
    pub word: String,
    /// The entries nearest `word` by edit distance, nearest first, as the
    /// dictionary stores them. Empty when none is close.
    pub nearest: Vec<String>,
}

/// Why `node` read false for `task`: the first `in_dict()` call, reached
/// through `&&`, `||` and parentheses alone, whose dictionary lacks its word.
///
/// A call under `!` doesn't explain the miss, because its own miss made the
/// expression truer. Neither does one inside `@view` or `count(...)`. A call
/// that fails to evaluate, or that reads a missing word, is no miss either.
pub(crate) fn dict_miss(
    node: &Node<DefaultNumericTypes>,
    task: &Task,
    config: &Config,
) -> Option<DictMiss> {
    match node.operator() {
        Operator::RootNode | Operator::And | Operator::Or => node
            .children()
            .iter()
            .find_map(|child| dict_miss(child, task, config)),
        Operator::FunctionIdentifier { identifier } if identifier == "in_dict" => {
            let (dict, entries, word) = in_dict_lookup(node.children(), task, None, config).ok()?;
            let word = word.filter(|word| !entries.contains(word))?;
            Some(DictMiss {
                nearest: entries.nearest(&word, NEAREST_ENTRIES),
                dict,
                word,
            })
        }
        _ => None,
    }
}

/// `word(...)` reached boolean position. Named rather than left to the unknown
/// function arm, because the registry knows the name: it is in the wrong place.
pub(crate) fn word_is_not_boolean() -> FilterError {
    FilterError::call(
        "word() gives text, not a condition",
        "in_dict(\"verbs\", word(title, 1))",
    )
}

fn arity(name: &str, example: &'static str) -> FilterError {
    FilterError::call(format!("{name}() takes two arguments"), example)
}

/// The two arguments of a two-argument call, or the call's arity error. Every
/// two-argument predicate reads its arguments through here. This function
/// states the count and the error once.
pub(crate) fn call_pair<'n>(
    children: &'n [Node<DefaultNumericTypes>],
    name: &str,
    example: &'static str,
) -> Result<[&'n Node<DefaultNumericTypes>; 2], FilterError> {
    two_args(children).ok_or_else(|| arity(name, example))
}

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "strings_old_tests.rs"]
mod old_tests;

#[cfg(test)]
#[path = "strings_miss_tests.rs"]
mod miss_tests;
