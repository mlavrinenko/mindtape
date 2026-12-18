//! The task values that are a list rather than a scalar, split out of
//! `fields.rs` (file-size gate).
//!
//! `tags` and `links` are the two. Neither is a
//! [`crate::model::fields::FieldDef`], because a comparison reads a scalar. A
//! filter reaches them by name, `len()` counts the entries, `in` tests
//! membership, and a division of `--sort` joins text entries. Each entry says
//! which of those applies. The table holds one entry per collection, so a
//! caller that resolves `links` and a sorter that refuses it read the same
//! entry.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::config::Config;
use crate::link::Link;
use crate::model::Task;
use crate::model::fields::FieldValue;

/// A collection getter that also receives the config and loaded-set index.
type SetGetter = fn(&Task, &Config, Option<&LinkResolver>) -> FieldValue;

/// A task's value that is a list rather than a scalar. A filter reads it by
/// name, `len()` counts its entries, `in` tests membership, and `--sort`
/// orders it by its joined text when its entries are text.
pub struct Collection {
    /// The field's name, as a filter writes it.
    pub name: &'static str,
    /// The value on a task.
    pub get: fn(&Task) -> FieldValue,
    /// The value when a config and loaded set are in scope, for a collection
    /// whose entries derive a field from the loaded set (`links[].path`).
    pub(crate) get_in_set: Option<SetGetter>,
    /// What the list holds, which decides what `--sort` makes of it.
    pub entries: Entries,
}

impl Collection {
    /// The field's value on `task`, with `links` resolved against `links` when
    /// the caller has a loaded-set index and config. A collection without a
    /// set-derived field ignores both.
    pub(crate) fn value(
        &self,
        task: &Task,
        config: &Config,
        resolver: Option<&LinkResolver>,
    ) -> FieldValue {
        match self.get_in_set {
            Some(get) => get(task, config, resolver),
            None => (self.get)(task),
        }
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
    /// Text: `--sort` joins the entries with a space, and membership tests
    /// read the entries.
    Text,
    /// Records, named as a message calls the value. A record list has no order
    /// `--sort` could take.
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
        get_in_set: None,
        entries: Entries::Text,
    },
    Collection {
        name: "links",
        get: |task| {
            FieldValue::List(
                task.links
                    .iter()
                    .map(|link| edge_record(link, None))
                    .collect(),
            )
        },
        get_in_set: Some(links_value),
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

/// The loaded task files of one snapshot. For a local-task kind, an edge
/// resolves the way `graph::DepIndex` resolves it: `resolve_link_path` turns
/// the raw target into a root-relative path, and the loaded-set lookup finds
/// the task there. A target that is missing or escapes the root, and any edge
/// whose kind targets something outside the backlog, doesn't yield a path.
/// Built once per snapshot so no edge record scans the task list.
#[derive(Debug)]
pub(crate) struct LinkResolver {
    files: HashSet<PathBuf>,
}

impl LinkResolver {
    /// Index `tasks` by their file paths for local link resolution.
    pub(crate) fn new(tasks: &[Task]) -> Self {
        Self {
            files: tasks.iter().map(|task| task.file.clone()).collect(),
        }
    }

    /// The resolved local target of `link` on `task`, as a portable
    /// project-root-relative path, or `None` when missing or external.
    pub(crate) fn path(&self, task: &Task, link: &Link, config: &Config) -> Option<String> {
        if !crate::link::kind_targets_tasks(&link.kind, &config.tasks.links) {
            return None;
        }
        let resolved = crate::model::resolve_link_path(&task.file, &link.task)?;
        self.files
            .contains(&resolved)
            .then(|| crate::slash_path(&resolved))
    }
}

/// A `links` list with each edge resolved against `resolver`, when a loaded
/// set is in scope.
fn links_value(task: &Task, config: &Config, resolver: Option<&LinkResolver>) -> FieldValue {
    FieldValue::List(
        task.links
            .iter()
            .map(|link| {
                let path = resolver.and_then(|resolver| resolver.path(task, link, config));
                edge_record(link, path)
            })
            .collect(),
    )
}

/// One `links:` edge as a record: the target as the author wrote it, its kind,
/// the note (`Missing` when the kind takes none), and the derived local target
/// `path` (`Missing` when unresolved or external).
fn edge_record(link: &Link, path: Option<String>) -> FieldValue {
    FieldValue::Record(vec![
        ("task".to_owned(), FieldValue::Str(link.task.clone())),
        ("kind".to_owned(), FieldValue::Str(link.kind.clone())),
        (
            "note".to_owned(),
            link.note
                .clone()
                .map_or(FieldValue::Missing, FieldValue::Str),
        ),
        (
            "path".to_owned(),
            path.map_or(FieldValue::Missing, FieldValue::Str),
        ),
    ])
}

#[cfg(test)]
#[path = "collection_tests.rs"]
mod tests;
