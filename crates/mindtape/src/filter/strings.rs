//! `old("field")` in the old-language walk, plus the dictionary-miss report a
//! rule refusal carries.

use evalexpr::{DefaultNumericTypes, Node};

use crate::config::Config;
use crate::filter::expr::{call_args, extract_literal};
use crate::filter::predicates::text_only_value;
use crate::filter::{FilterError, field_value};
use crate::model::Task;
use crate::model::fields::FieldValue;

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

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "strings_old_tests.rs"]
mod old_tests;
