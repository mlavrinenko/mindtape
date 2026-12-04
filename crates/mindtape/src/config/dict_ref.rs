//! The `@dicts.<name>` reference an `enum` or an allowed list writes.
//!
//! A list entry that starts with `@` references a dictionary. The canonical
//! spelling is `@dicts.<name>`, which says the reference points at a dictionary
//! rather than a view. The old `@<name>` spelling collides with a view's
//! `@name` in a filter, and `mt` refuses it with the canonical spelling as the
//! next step.

use crate::problem::Problem;

/// The prefix every dictionary reference starts with.
pub(crate) const PREFIX: &str = "@dicts.";

/// One string read as a dictionary reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DictRef<'a> {
    /// A plain value, not a reference.
    Value,
    /// `@dicts.<name>`, with the dictionary name.
    Dict(&'a str),
    /// `@<name>`, the old spelling, with the name it wrote.
    Bare(&'a str),
}

/// Read `text` as a dictionary reference.
pub(crate) fn read(text: &str) -> DictRef<'_> {
    if let Some(name) = text.strip_prefix(PREFIX) {
        DictRef::Dict(name)
    } else if let Some(name) = text.strip_prefix('@') {
        DictRef::Bare(name)
    } else {
        DictRef::Value
    }
}

/// The refusal of an `@<name>` entry, led by `label` (the list it sits in),
/// with the canonical spelling as the next step.
pub(crate) fn bare_problem(label: &str, name: &str) -> Problem {
    Problem::new(format!(
        "{label}: {} is not a dictionary reference",
        crate::config::quote(&format!("@{name}"))
    ))
    .hint(format!("write `{PREFIX}{name}`"))
}

#[cfg(test)]
#[path = "dict_ref_tests.rs"]
mod tests;
