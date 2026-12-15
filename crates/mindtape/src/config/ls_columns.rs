//! `[ls.columns.<name>]`: one `mt ls` column's display settings, and the
//! validation of the column-name vocabulary that keys them.
//!
//! Split out of [`crate::config::ls`] so that file stays under the repo's Rust
//! line cap. The `[ls]` block itself, the [`crate::config::ls::LS_COLUMNS`]
//! vocabulary and the `[[ls.rules]]` listing cascade all remain there.
//!
//! # One `when` per column
//!
//! Whether a column renders is one question, so it takes one answer: a Typst
//! boolean expression over the ambient record, evaluated against the rows it
//! would render.
//!
//! ```toml
//! [ls.columns.file]
//! when = 'column.named or (not tty and format == "table")'
//! ```
//!
//! The `column` facts make that expressible. `column.empty`,
//! `column.contested`, `column.named` and `column.blocked` describe the
//! listing, so the built-in policy each column from a Rust match is a line of
//! the embedded floor. `#` and `title` are `true`, `status` is
//! `not column.empty`, `x-assignee` is `column.contested`, `ready` is
//! `column.blocked`, and `file` is the expression above.
//!
//! A scalar replaces wholesale across config layers. A project overrides an
//! inherited `when` by writing its own on one line, and `when = 'false'` turns
//! a floored column off. There is no precedence to state, no ordering, and no
//! opt-out convention: `or` does what a rule list's first-match-wins did.
//!
//! An absent `when` renders the column never. The floor carries one per column,
//! which makes the floor the complete statement of what `mt ls` shows. A
//! column nobody described is a column nobody asked for.
//!
//! # One label per `x-` column
//!
//! An `x-` column's header is the shortest suffix of its key that no other
//! column in the table shares. A project that reads its own word there sets
//! `label`:
//!
//! ```toml
//! [ls.columns."x-goals.product.readable-tasks.effect"]
//! label = "GOAL"
//! ```
//!
//! A label never changes, and the suffix rule cannot lengthen it out of a
//! collision. [`validate_ls_columns`] refuses a label that reads the same as
//! another column's header, ignoring case, and names both columns. Two columns
//! that print one header leave the reader guessing which cell is which. A
//! built-in column keeps its header, and config load refuses a label there as
//! well.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::config::ls::{LS_COLUMNS, LsConfig};
use crate::config::tasks::TasksConfig;
use crate::config::value_type::Shape;
use crate::filter::condition::Condition;
use crate::model::fields;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// Whether `name` names an `mt ls` column: a built-in [`LS_COLUMNS`] entry, a
/// bare declared field, a dotted path into a declared record, or a
/// `derived.<name>` collector.
///
/// A column needs a declaration, always. The vocabulary refuses a bare field
/// the config does not declare. It refuses a dotted path whose root it does not
/// declare, and one whose leaf the declared type does not carry. It refuses a
/// declared record root too, and a list of records, because `--columns x-goals`
/// would print an empty column. A derived field takes the same rule: its
/// collector's `returns` decides, so a record or a list of records is no
/// column. [`unknown_column`] supplies the words for every refusal.
///
/// A core field is no column either. `[tasks.fields.title]` would narrow a
/// field the task model owns, and the cell renderer reads `task.extras`, which
/// never holds a core field: `--columns title` would print a blank column under
/// a header. Only a declared field reaches the renderer, so only one is a
/// column.
#[must_use]
pub fn is_column(name: &str, tasks: &TasksConfig) -> bool {
    LS_COLUMNS.contains(&name) || declared_column(name, tasks)
}

/// Whether `name` is a declared field's column: an `x-<ns>` field or a
/// `derived.<name>` collector, whose type renders a cell.
fn declared_column(name: &str, tasks: &TasksConfig) -> bool {
    (fields::is_extra(name) || fields::is_derived(name))
        && column_type(name, tasks).is_some_and(|ty| entry_record(ty).is_none())
}

/// The type `name` resolves to: the `returns` of the collector a
/// `derived.<name>` path names, or the type `[tasks.fields]` declares for an
/// `x-<ns>` root. `None` when the config doesn't declare that root or the path
/// misses.
fn column_type<'a>(name: &str, tasks: &'a TasksConfig) -> Option<&'a Shape> {
    if fields::is_derived(name) {
        return fields::derived_type_in(&tasks.collectors, name);
    }
    let field = tasks.fields.get(fields::root_of(name))?;
    fields::path_type(field.ty.ty(), name)
}

/// Display settings for one column.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct ColumnConfig {
    /// Header this column reads, in place of the shortest suffix of its key.
    /// Absent keeps the suffix rule. Config load refuses a label that reads
    /// the same as another column's header, ignoring case.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Condition under which this column renders. It is a Typst expression
    /// over the ambient record (`branch`, `tty`, `stdin-tty`, `today`,
    /// `format`, `env`, `column` and `on_branch()`) whose `column` dictionary
    /// carries `empty`, `contested`, `named` and `blocked`. Absent means the
    /// column never renders.
    // The embedded floor sets `when` on every column, so an absent `when` is a
    // column a config layer deleted.
    #[schemars(extend("x-expression" = "condition"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// Validate `[ls.columns]` keys, their `when` expressions, their `label`s, and
/// `[ls]` `columns-order` against [`is_column`]. The check reports unknown
/// column names, duplicates within `columns-order`, unparseable `when`
/// expressions, and a label that collides with another column's header.
///
/// The check compiles a `when` here so a Typst error fails at config load and
/// references the column. That covers a typo, a wrong type, or a task field
/// name carried over from filter syntax. Otherwise it would silently never
/// match at render time, where a column that does not appear looks exactly
/// like a column that was not meant to.
#[must_use]
pub fn validate_ls_columns(ls: &LsConfig, tasks: &TasksConfig) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (name, column) in &ls.columns {
        if is_column(name, tasks) {
            validate_column_when(name, column, &mut problems);
        } else {
            problems.push(unknown_column(name, tasks).under(&format!("ls.columns.{name}")));
        }
    }
    validate_labels(ls, tasks, &mut problems);
    let mut seen = BTreeSet::new();
    for name in &ls.columns_order {
        if !is_column(name, tasks) {
            problems.push(unknown_column(name, tasks).under("ls.columns-order"));
        } else if !seen.insert(name.as_str()) {
            problems.push(Problem::new(format!(
                "ls.columns-order: duplicate column: {}",
                crate::config::quote(name)
            )));
        }
    }
    problems
}

/// Refuse a label on a built-in column, and a label that reads the same as
/// another column's header, naming both columns.
///
/// A built-in header never changes. A label there would do nothing, and the
/// check refuses it rather than leave a config line that looks like it works.
///
/// A label never changes either, and the suffix rule cannot lengthen it out of
/// a collision the way it lengthens an unlabelled `x-` column. The check
/// compares against every built-in header and every other label, ignoring
/// case. The table prints one header per column, and a reader cannot tell two
/// columns apart by case alone. A column the vocabulary refuses draws its own
/// problem and takes no part here.
fn validate_labels(ls: &LsConfig, tasks: &TasksConfig, problems: &mut Vec<Problem>) {
    let mut labelled: Vec<(&str, &str)> = Vec::new();
    for (name, column) in &ls.columns {
        let Some(label) = column.label.as_deref() else {
            continue;
        };
        if !is_column(name, tasks) {
            continue;
        }
        if LS_COLUMNS.contains(&name.as_str()) {
            problems.push(
                Problem::new(format!(
                    "ls.columns.{name}.label: a built-in column keeps its header"
                ))
                .hint("drop the label"),
            );
            continue;
        }
        labelled.push((name.as_str(), label));
    }
    for (index, (name, label)) in labelled.iter().enumerate() {
        if let Some(builtin) = builtin_with_header(label) {
            problems.push(label_collision(
                name,
                label,
                &format!("the header of {}", crate::config::quote(builtin)),
            ));
        }
        for (other, other_label) in labelled.iter().skip(index + 1) {
            if other_label.eq_ignore_ascii_case(label) {
                problems.push(label_collision(
                    name,
                    label,
                    &format!("the label of {}", crate::config::quote(other)),
                ));
            }
        }
    }
}

/// The `when` expression the embedded floor gives each built-in column, in
/// [`LS_COLUMNS`] order. `mt _cli --json` carries it, so `/columns/` renders
/// the expressions the floor applies rather than a copy of them. A floor that
/// failed to parse would leave every expression empty, which the docs gate
/// reports by name. `the_floor_parses` covers the parse itself.
#[must_use]
pub fn builtin_whens() -> Vec<(&'static str, String)> {
    let floor = crate::config::parse_config("").unwrap_or_default();
    LS_COLUMNS
        .iter()
        .copied()
        .map(|name| {
            let when = floor
                .ls
                .columns
                .get(name)
                .and_then(|column| column.when.clone())
                .unwrap_or_default();
            (name, when)
        })
        .collect()
}

/// The built-in column whose header reads `label`, ignoring case. A built-in
/// header is its key in upper case, so the key is what the comparison reads.
fn builtin_with_header(label: &str) -> Option<&'static str> {
    LS_COLUMNS
        .iter()
        .copied()
        .find(|name| name.eq_ignore_ascii_case(label))
}

/// The refusal for `name`'s label, which reads the same as `against`. The
/// message carries the column that owns the label and the one it collides
/// with.
fn label_collision(name: &str, label: &str, against: &str) -> Problem {
    let quoted = crate::config::quote(label);
    Problem::new(format!(
        "ls.columns.{name}.label: {quoted} collides with {against}"
    ))
    .hint("pick another word")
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
        problems.push(crate::filter::condition::problem(
            &format!("ls.columns.{name}.when"),
            &err,
        ));
    }
}

/// Every legal column name, each once: the built-in [`LS_COLUMNS`] entries,
/// then the `x-<ns>` fields `[tasks.fields]` declares and the
/// `derived.<name>` fields `[[tasks.collectors]]` declares, in name order.
/// What [`unknown_column`] offers a caller to pick from.
///
/// The filter is [`is_column`]'s own. The enumeration never offers a name the
/// validator refuses, and a declared record root or a list of records stays
/// out of it. A name the built-ins already carry appears once: `x-assignee` is
/// both a built-in column and a declared field, and the hint lists it once.
#[must_use]
pub fn column_names(tasks: &TasksConfig) -> Vec<String> {
    let mut names: Vec<String> = LS_COLUMNS.iter().map(|name| (*name).to_owned()).collect();
    names.extend(
        tasks
            .fields
            .keys()
            .filter(|name| fields::is_extra(name) && !LS_COLUMNS.contains(&name.as_str()))
            .filter(|name| is_column(name, tasks))
            .cloned(),
    );
    names.extend(
        tasks
            .collectors
            .iter()
            .map(|spec| format!("derived.{}", spec.name))
            .filter(|name| is_column(name, tasks)),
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
pub(crate) fn entry_record(ty: &Shape) -> Option<&BTreeMap<String, Shape>> {
    match ty.resolved() {
        Shape::Record(record, _) => Some(record.properties()),
        Shape::List(inner, _) => entry_record(inner),
        _ => None,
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
/// carry names the type. A core field is no column either. Its name gets the
/// enumeration like any other name the vocabulary lacks. So does a dotted path
/// on any other root. `[tasks.fields]` takes `kind` and `x-<ns>` names alone,
/// so naming a table for one would be a fix that fails. Shared by every `[ls]`
/// column-name validation site
/// (`[[ls.rules]]` entries, `[ls.columns]`, `[ls] columns-order`, `[views]
/// columns`) and by `mt ls --columns`, so the wording and the suggestion
/// wiring live once
/// (`truth/tasks/2026-09/adopt-nearest-match-suggestions-at-the-remaining-unknown-name-errors.typ`).
///
/// [`LS_COLUMNS`]: crate::config::ls::LS_COLUMNS
#[must_use]
pub fn unknown_column(name: &str, tasks: &TasksConfig) -> Problem {
    let problem = Problem::new(format!("unknown column: {}", crate::config::quote(name)));
    if let Some(replacement) = removed_column(name, tasks) {
        return problem.hint(format!("use {replacement} instead"));
    }
    if let Some(ty) = fields::derived_type_in(&tasks.collectors, name) {
        return problem.hint(declared_hint(name, name, ty, tasks));
    }
    let root = fields::root_of(name);
    if fields::is_extra(root)
        && let Some(field) = tasks.fields.get(root)
    {
        return problem.hint(declared_hint(name, root, field.ty.ty(), tasks));
    }
    if fields::is_extra(root) {
        let unknown = Unknown::among(name, column_names(tasks).iter().map(String::as_str));
        if unknown.nearest.is_some() {
            return problem.with(unknown);
        }
        return problem.hint(format!("declare [tasks.fields.{root}] first"));
    }
    problem.with(Unknown::among(
        name,
        column_names(tasks).iter().map(String::as_str),
    ))
}

/// The column that replaces a removed core column, when the project declares
/// it. `priority` left the core for the `derived.priority` collector, so
/// `--columns priority` points at the score instead of the core-column list.
/// `due` left for the declared `x-due` field.
fn removed_column(name: &str, tasks: &TasksConfig) -> Option<&'static str> {
    match name {
        "priority" => tasks
            .collectors
            .iter()
            .any(|spec| spec.name == "priority")
            .then_some("derived.priority"),
        "due" => tasks.declares("x-due").then_some("x-due"),
        _ => None,
    }
}

/// The next step for a name whose root `[tasks.fields]` declares as an `x-`
/// field. A bare record root names a leaf that is a column. A list of records
/// has no column spelling at all, so it says so. Any other miss gets the type
/// the root holds.
fn declared_hint(name: &str, root: &str, ty: &Shape, tasks: &TasksConfig) -> String {
    if name == root
        && let Some(leaf) = leaf_path(root, ty, &|path| is_column(path, tasks))
    {
        return leaf_hint(&leaf);
    }
    if name == root && matches!(ty.resolved(), Shape::Record(record, _) if record.is_empty()) {
        return format!("`{root}` is a record with no leaves");
    }
    if is_list_of_records(ty) {
        return "a list of records has no column; read a leaf in a filter or a sort".to_owned();
    }
    format!("`{root}` is declared `type = {}`", ty.describe())
}

/// The first leaf of `ty` that `accepts` takes, as a path from `root`, or
/// `None` when no leaf of the type does.
///
/// A record's leaf counts only when the path resolves to a type `accepts`
/// takes. The search descends into a leaf that is itself a record, so a nested
/// record still yields a leaf of its own. A leaf the caller would refuse earns a
/// second refusal, which is what this hint exists to avoid.
///
/// [`is_column`] and [`crate::sort::is_sort_field_with`] share it: a column and
/// a sort both refuse a record root, and both offer a leaf instead.
pub(crate) fn leaf_path(root: &str, ty: &Shape, accepts: &dyn Fn(&str) -> bool) -> Option<String> {
    let Shape::Record(record, _) = ty.resolved() else {
        return None;
    };
    record.properties().keys().find_map(|leaf| {
        let path = format!("{root}.{leaf}");
        if accepts(&path) {
            Some(path)
        } else {
            leaf_path(&path, record.properties().get(leaf)?, accepts)
        }
    })
}

/// The hint that offers a leaf of a record root: `name a leaf, such as
/// x-goals.product`. The `--columns` and `--sort` refusals share it, since both
/// refuse a record root for the same reason: it has no single value to show or
/// order by.
pub(crate) fn leaf_hint(leaf: &str) -> String {
    format!("name a leaf, such as {leaf}")
}

/// Whether `ty` is a list whose entry is a record. [`Shape::field`] does
/// not descend into a list, so such a type has no column spelling at all:
/// neither the list nor a leaf of it.
fn is_list_of_records(ty: &Shape) -> bool {
    matches!(ty.resolved(), Shape::List(inner, _) if entry_record(inner).is_some())
}

#[cfg(test)]
#[path = "ls_columns_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "ls_columns_tests_derived.rs"]
mod tests_derived;
