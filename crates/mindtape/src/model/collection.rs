//! The task values that are a list rather than a scalar, split out of
//! `fields.rs` (file-size gate).
//!
//! `tags` and `links` are the two. Neither is a
//! [`crate::model::fields::FieldDef`], because a comparison reads a scalar. A
//! filter reaches them through `len()`, `has()` and a division of `--sort`, and
//! each entry says which of those applies. The table holds one entry per
//! collection, so a caller that resolves `links` and a sorter that refuses it
//! read the same entry.

use crate::model::Task;
use crate::model::fields::FieldValue;

/// A task's value that is a list rather than a scalar. A filter reads it by
/// name, `len()` counts its entries, `has(field)` tests that it holds any, and
/// `--sort` orders it by its joined text when its entries are text.
pub struct Collection {
    /// The field's name, as a filter writes it.
    pub name: &'static str,
    /// The value on a task.
    pub get: fn(&Task) -> FieldValue,
    /// What the list holds, which decides what `--sort` and `has()` make of
    /// it.
    pub entries: Entries,
}

impl Collection {
    /// The refusal a reader of text earns on this field, or `None` when the
    /// field holds text. A record list answers no text call.
    #[must_use]
    pub fn text_refusal(&self) -> Option<String> {
        (!self.entries.is_text())
            .then(|| format!("'{}' is {}, not text", self.name, self.entries.words()))
    }

    /// The refusal a sort on this field earns, or `None` when it has an order
    /// to take.
    #[must_use]
    pub fn no_order(&self) -> Option<String> {
        (!self.entries.is_text()).then(|| {
            format!(
                "sort field {} is {}; it has no order",
                crate::config::quote(self.name),
                self.entries.words()
            )
        })
    }
}

/// What a collection field's list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entries {
    /// Text: `--sort` joins the entries with a space, and `has()` tests
    /// membership.
    Text,
    /// Records, named as a message calls the value. `has()` refuses one, and a
    /// record list has no order `--sort` could take.
    Records(&'static str),
}

impl Entries {
    /// The value as a message names it: `a list of text`, or the words a
    /// records entry carries, such as `a list of edge records`.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Text => "a list of text",
            Self::Records(words) => words,
        }
    }

    /// Whether the entries are text, the one shape `--sort` joins.
    #[must_use]
    pub const fn is_text(self) -> bool {
        matches!(self, Self::Text)
    }
}

// jscpd:ignore-start
// A table of `(name, getter, entries)` entries: any two such tables share a
// shape and nothing else, so there is no logic to extract.
/// Every collection field. The order doesn't matter.
pub const COLLECTIONS: &[Collection] = &[
    Collection {
        name: "tags",
        get: |task| FieldValue::List(task.all_tags().into_iter().map(FieldValue::Str).collect()),
        entries: Entries::Text,
    },
    Collection {
        name: "links",
        get: |task| FieldValue::List(task.links.iter().map(edge_record).collect()),
        entries: Entries::Records("a list of edge records"),
    },
];
// jscpd:ignore-end

/// Look up a collection field by its filter/`--sort` name.
#[must_use]
pub fn collection(name: &str) -> Option<&'static Collection> {
    COLLECTIONS.iter().find(|field| field.name == name)
}

/// Every [`COLLECTIONS`] name, in table order: the list-valued fields, which
/// `mt _cli --json` hands the docs beside the scalar ones.
pub fn collection_names() -> impl Iterator<Item = &'static str> {
    COLLECTIONS.iter().map(|field| field.name)
}

/// One `links:` edge as a record: the target as the author wrote it, its kind,
/// and the note, which is `Missing` when the kind takes none. No expression
/// addresses one field of an edge yet.
fn edge_record(link: &crate::link::Link) -> FieldValue {
    FieldValue::Record(vec![
        ("task".to_owned(), FieldValue::Str(link.task.clone())),
        ("kind".to_owned(), FieldValue::Str(link.kind.clone())),
        (
            "note".to_owned(),
            link.note
                .clone()
                .map_or(FieldValue::Missing, FieldValue::Str),
        ),
    ])
}

#[cfg(test)]
#[path = "collection_tests.rs"]
mod tests;
