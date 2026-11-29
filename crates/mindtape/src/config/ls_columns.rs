//! `[ls.columns.<name>]`: one `mt ls` column's display settings, and the
//! validation of the column-name vocabulary that keys them.
//!
//! Split out of [`crate::config::ls`] so that file stays under the repo's Rust
//! line cap. The `[ls]` block itself, the [`crate::config::ls::LS_COLUMNS`]
//! vocabulary and the `[[ls.rules]]` listing cascade all remain there.
//!
//! # One `when` per column
//!
//! Whether a column renders is one question, so it takes one answer: a boolean
//! expression in the condition language, evaluated against the rows it would
//! render.
//!
//! ```toml
//! [ls.columns.file]
//! when = 'named() || (!tty() && format() == "table")'
//! ```
//!
//! The predicates are what make that expressible. `nonempty()`, `contested()`,
//! `named()` and `blocked()` describe the listing, so the built-in policy each
//! column from a Rust match is a line of the embedded floor. `#` and `title`
//! are `true`, `status` / `priority` / `due` are `nonempty()`, `assignee` is
//! `contested()`, `ready` is `blocked()`, and `file` is the expression above.
//!
//! A scalar replaces wholesale across config layers. A project overrides an
//! inherited `when` by writing its own on one line, and `when = 'false'` turns
//! a floored column off. There is no precedence to state, no ordering, and no
//! opt-out convention: `||` does what a rule list's first-match-wins did.
//!
//! An absent `when` renders the column never. The floor carries one per column,
//! which makes the floor the complete statement of what `mt ls` shows. A
//! column nobody described is a column nobody asked for.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::config::ls::{LS_COLUMNS, LsConfig, is_column};
use crate::config::tasks::FieldConfig;
use crate::config::value_type::ValueType;
use crate::filter::condition::Condition;
use crate::model::fields;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// Display settings for one column.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct ColumnConfig {
    /// Condition under which this column renders. It takes the `[[ls.rules]]`
    /// condition grammar (`tty()`, `format()`, `env()`, `on_branch()`,
    /// `now()`, `weekday()`, `true`, `false`) plus four listing predicates:
    /// `nonempty()`, `contested()`, `named()` and `blocked()`. Absent means
    /// the column never renders.
    // The embedded floor sets `when` on every column, so an absent `when` is a
    // column a config layer deleted.
    #[schemars(extend("x-expression" = "condition"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// Validate `[ls.columns]` keys, their `when` expressions, and `[ls]`
/// `columns-order` against [`is_column`]. The check reports unknown column
/// names, duplicates within `columns-order`, and unparseable `when`
/// expressions.
///
/// The check parses a `when` here so a typo (`ttty()`, a task field name
/// carried over from filter syntax) fails at config load and references the
/// column. Otherwise it would silently never match at render time, where a
/// column that does not appear looks exactly like a column that was not meant
/// to.
#[must_use]
pub fn validate_ls_columns(ls: &LsConfig, fields: &BTreeMap<String, FieldConfig>) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (name, column) in &ls.columns {
        if is_column(name, fields) {
            validate_column_when(name, column, &mut problems);
        } else {
            problems.push(unknown_column(name, fields).under(&format!("ls.columns.{name}")));
        }
    }
    let mut seen = BTreeSet::new();
    for name in &ls.columns_order {
        if !is_column(name, fields) {
            problems.push(unknown_column(name, fields).under("ls.columns-order"));
        } else if !seen.insert(name.as_str()) {
            problems.push(Problem::new(format!(
                "ls.columns-order: duplicate column: {}",
                crate::config::quote(name)
            )));
        }
    }
    problems
}

/// Parse one column's `when`, reporting a failure under the column that owns
/// it.
///
/// The check rejects a blank expression rather than parsing it. [`Condition`]
/// reads an empty expression as the always-matching one, so `when = ''` would
/// render the column always while an absent `when` renders it never. Those are
/// two spellings of "nothing written here" with opposite answers. Writing the
/// answer out (`true` / `false`) is what the key is for.
fn validate_column_when(name: &str, column: &ColumnConfig, problems: &mut Vec<Problem>) {
    let Some(expr) = &column.when else {
        return;
    };
    if expr.trim().is_empty() {
        problems.push(Problem::new(format!(
            "ls.columns.{name}.when: empty expression: use true or false"
        )));
    } else if let Err(err) = Condition::parse(expr) {
        problems.push(Problem::new(format!("ls.columns.{name}.when: {err}")));
    }
}

/// Every legal column name: the built-in [`LS_COLUMNS`] entries, then the
/// `x-<ns>` fields `[tasks.fields]` declares that [`is_column`] accepts, in
/// name order. What [`unknown_column`] offers a caller to pick from.
///
/// The filter is [`is_column`]'s own. The enumeration never offers a name the
/// validator refuses, and a declared record root or a list of records stays
/// out of it.
#[must_use]
pub fn column_names(fields: &BTreeMap<String, FieldConfig>) -> Vec<&str> {
    let mut names: Vec<&str> = LS_COLUMNS.to_vec();
    names.extend(
        fields
            .keys()
            .filter(|name| fields::is_extra(name) && is_column(name, fields))
            .map(String::as_str),
    );
    names
}

/// The record `ty` holds at its entry: `ty` itself for a record root, the
/// entry type for a list of records. `None` when `ty` renders a cell.
///
/// [`is_column`] refuses a type this answers `Some` for, and [`declared_hint`]
/// names one of its leaves. A record has no cell to show: the `x-` column
/// renderer maps one to blank, so `--columns x-goals` would print an empty
/// column, and a list of records the same.
pub(crate) fn entry_record(ty: &ValueType) -> Option<&BTreeMap<String, ValueType>> {
    match ty {
        ValueType::Record(leaves) => Some(leaves),
        ValueType::List(inner) => entry_record(inner),
        ValueType::Atom(_) => None,
    }
}

/// The `unknown column` refusal for `name`: the built-in [`LS_COLUMNS`]
/// enumeration plus the `x-<ns>` fields `[tasks.fields]` declares and
/// [`is_column`] accepts, and the next step the name's shape calls for.
///
/// A bare name gets a nearest-match suggestion when one clears the similarity
/// floor. A dotted path whose root is an `x-` field the config does not declare
/// names the table to declare. A declared record root names a leaf that is a
/// column, because `--columns x-goals` would print an empty column, and a list
/// of records says it has no column at all. A path the declared type does not
/// carry names the type. A declared core field is no column either. Its name
/// gets the enumeration like any other name the vocabulary lacks. So does a
/// dotted path on any other root. `[tasks.fields]` takes `kind` and `x-<ns>`
/// names alone, so naming a table for one would be a fix that fails. Shared by
/// every `[ls]` column-name validation site
/// (`[[ls.rules]]` entries, `[ls.columns]`, `[ls] columns-order`, `[views]
/// columns`) and by `mt ls --columns`, so the wording and the suggestion
/// wiring live once
/// (`truth/tasks/2026-09/adopt-nearest-match-suggestions-at-the-remaining-unknown-name-errors.typ`).
///
/// [`LS_COLUMNS`]: crate::config::ls::LS_COLUMNS
#[must_use]
pub fn unknown_column(name: &str, fields: &BTreeMap<String, FieldConfig>) -> Problem {
    let problem = Problem::new(format!("unknown column: {}", crate::config::quote(name)));
    let root = fields::root_of(name);
    if fields::is_extra(root)
        && let Some(field) = fields.get(root)
    {
        return problem.hint(declared_hint(name, root, field.ty.ty(), fields));
    }
    if root != name && fields::is_extra(root) {
        return problem.hint(format!("declare [tasks.fields.{root}] first"));
    }
    problem.with(Unknown::among(name, column_names(fields)))
}

/// The next step for a name whose root `[tasks.fields]` declares as an `x-`
/// field. A bare record root names a leaf that is a column. A list of records
/// has no column spelling at all, so it says so. Any other miss gets the type
/// the root holds.
fn declared_hint(
    name: &str,
    root: &str,
    ty: &ValueType,
    fields: &BTreeMap<String, FieldConfig>,
) -> String {
    if name == root
        && let Some(leaf) = column_leaf(root, ty, fields)
    {
        return format!("name a leaf, such as {leaf}");
    }
    if name == root && matches!(ty, ValueType::Record(leaves) if leaves.is_empty()) {
        return format!("`{root}` is a record with no leaves");
    }
    if is_list_of_records(ty) {
        return "a list of records has no column; read a leaf in a filter or a sort".to_owned();
    }
    format!("`{root}` is declared `type = {}`", ty.describe())
}

/// The first leaf of `ty` that [`is_column`] accepts, as a path from `root`, or
/// `None` when no leaf of the type is a column.
///
/// A record's leaf is a column only when the path resolves to a scalar. A leaf
/// that is itself a record, or a list of records, has no cell. Naming it would
/// earn a second refusal, which is what this hint exists to avoid.
fn column_leaf(
    root: &str,
    ty: &ValueType,
    fields: &BTreeMap<String, FieldConfig>,
) -> Option<String> {
    let ValueType::Record(leaves) = ty else {
        return None;
    };
    leaves.keys().find_map(|leaf| {
        let path = format!("{root}.{leaf}");
        if is_column(&path, fields) {
            Some(path)
        } else {
            column_leaf(&path, leaves.get(leaf)?, fields)
        }
    })
}

/// Whether `ty` is a list whose entry is a record. [`ValueType::field`] does
/// not descend into a list, so such a type has no column spelling at all:
/// neither the list nor a leaf of it.
fn is_list_of_records(ty: &ValueType) -> bool {
    matches!(ty, ValueType::List(inner) if entry_record(inner).is_some())
}

#[cfg(test)]
#[path = "ls_columns_tests.rs"]
mod tests;
