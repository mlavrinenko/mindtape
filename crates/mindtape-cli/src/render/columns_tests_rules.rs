#![allow(clippy::unwrap_used)]

//! `resolve_order`: which columns render, and why. The built-in floor's `when`
//! for `file`, what an absent `when` means, and the four listing predicates a
//! `when` can read.
//!
//! Sibling of `columns_tests.rs`, which covers the cell builders and each
//! column's own floored `when` in isolation. The split keeps both under the
//! size gate. These tests answer a different question: not what the floor says
//! about this column, but what the resolver decides once the config and the
//! expressions have had their say.

use mindtape::test_support::{bare_task, declared_fields_config, dep_edge, floor_config};
use mindtape::{ColumnConfig, Config, Readiness, Task, parse_config};
use typst_harvest::HVal;

use super::super::TestCtx;
use super::{ColumnId, resolve_order};

/// `(hash, task)` rows in listing order.
fn rows(tasks: &[Task]) -> Vec<(String, &Task)> {
    tasks
        .iter()
        .enumerate()
        .map(|(i, task)| (format!("{}a", i + 1), task))
        .collect()
}

/// The columns `config` resolves for `tasks`, under an environment carrying
/// `tty` and `format`, the two ambient facts the built-in floor's `file`
/// expression reads.
fn order(config: Config, tasks: &[Task], tty: bool, format: &str) -> Vec<ColumnId> {
    let mut fixture = TestCtx {
        readiness: Readiness::compute(tasks, &config),
        config,
        ..TestCtx::default()
    };
    fixture.env.tty = tty;
    fixture.env.format = format.to_owned();
    resolve_order(&rows(tasks), fixture.ctx()).unwrap()
}

/// One column's presence in the resolved set for a captured (`!tty`) table.
fn captured(config: Config, tasks: &[Task], column: &ColumnId) -> bool {
    order(config, tasks, false, "table").contains(column)
}

/// The floor with `x-due` declared, so a test can drive a declared date column
/// through the listing predicates.
fn dated_config() -> Config {
    parse_config("[tasks.fields.x-due]\ntype = \"date\"\n").unwrap()
}

/// [`dated_config`] with `x-due`'s `when` replaced.
fn dated_when(expr: &str) -> Config {
    let mut config = dated_config();
    config.ls.columns.insert(
        "x-due".to_owned(),
        ColumnConfig {
            when: Some(expr.to_owned()),
            ..ColumnConfig::default()
        },
    );
    config
}

/// The floor with one column's `when` replaced. A scalar replaces wholesale
/// across config layers, so this is exactly the one line a project writes.
fn when(column: &str, expr: &str) -> Config {
    let mut config = floor_config();
    config.ls.columns.insert(
        column.to_owned(),
        ColumnConfig {
            when: Some(expr.to_owned()),
            ..ColumnConfig::default()
        },
    );
    config
}

/// A task with a title and no due date or assignee.
fn titled(id: &str, title: &str) -> Task {
    let mut task = bare_task(id);
    task.title = title.to_owned();
    task
}

// the shipped floor
//
// These read the real embedded floor rather than a fixture: the shipped
// expression is the thing under test, and a fixture restating it would pass
// while the floor said anything.

#[test]
fn the_floor_shows_file_in_a_captured_table() {
    let tasks = [titled("t", "T")];
    assert!(captured(parse_config("").unwrap(), &tasks, &ColumnId::File));
}

#[test]
fn the_floor_leaves_file_opt_in_on_a_terminal() {
    let tasks = [titled("t", "T")];
    let order = order(parse_config("").unwrap(), &tasks, true, "table");
    assert!(!order.contains(&ColumnId::File));
}

/// CSV resolves the same column set as the table, so the floor's expression has
/// to exclude it by name or a script parsing `mt ls --format csv` silently
/// gains a column.
#[test]
fn the_floor_leaves_csv_alone_even_when_captured() {
    let tasks = [titled("t", "T")];
    let order = order(parse_config("").unwrap(), &tasks, false, "csv");
    assert!(!order.contains(&ColumnId::File));
}

/// The `column.named` half of the same expression: on a terminal, where the other
/// half is false, asking for the column is what turns it on.
#[test]
fn the_floor_shows_file_on_a_terminal_once_it_is_named() {
    let mut config = parse_config("").unwrap();
    config.ls.columns_order = vec!["title".to_owned(), "file".to_owned()];
    let order = order(config, &[titled("t", "T")], true, "table");
    assert!(order.contains(&ColumnId::File));
}

/// The opt-out, and the whole reason one expression replaced a `visibility`
/// key plus a rules list. A scalar replaces wholesale across config layers, so
/// turning the floored column off is one line with no precedence to know.
#[test]
fn a_project_when_replaces_the_floor_s() {
    let config = parse_config("[ls.columns.file]\nwhen = 'false'\n").unwrap();
    assert!(!captured(config, &[titled("t", "T")], &ColumnId::File));
}

// what an absent `when` means

/// A column the config does not describe never renders. The resolver reads
/// every policy from the config, so a config that never merged the floor
/// resolves to no columns at all rather than to a hidden second opinion.
#[test]
fn a_column_the_config_does_not_describe_never_renders() {
    let resolved = order(Config::default(), &[titled("t", "T")], false, "table");
    assert!(resolved.is_empty(), "{resolved:?}");
}

/// An entry with no `when` gives the same answer as no entry. A project drops
/// a floored column by writing over it, and an empty table is what it gets.
#[test]
fn an_entry_carrying_no_when_never_renders() {
    let mut config = floor_config();
    config
        .ls
        .columns
        .insert("title".to_owned(), ColumnConfig::default());
    assert!(!captured(config, &[titled("t", "T")], &ColumnId::Title));
}

/// Config load validates every `when`, so reaching this needs a config built
/// in memory. It must still report rather than silently not match.
#[test]
fn an_unevaluable_when_names_the_column() {
    let config = when("title", "ttty()");
    let fixture = TestCtx::with_config(config);
    let err = resolve_order(&rows(&[titled("t", "T")]), fixture.ctx()).unwrap_err();
    assert!(
        format!("{err:#}").contains("ls.columns.title.when"),
        "{err:#}"
    );
}

// the listing predicates, against real rows

/// `column.empty` reads this column's own cells.
#[test]
fn nonempty_reads_this_column_s_cells() {
    let config = || dated_when("column.empty");
    let column = ColumnId::Extra("x-due".to_owned());
    assert!(captured(config(), &[titled("a", "A")], &column));
    let mut dated = titled("b", "B");
    dated
        .extras
        .insert("x-due".to_owned(), HVal::Date("2026-07-01".to_owned()));
    assert!(!captured(config(), &[dated], &column));
}

/// `column.contested` reads whether the rows disagree.
#[test]
fn contested_reads_whether_the_rows_disagree() {
    let config = || when("title", "not column.contested");
    let mixed = [titled("a", "A"), titled("b", "B")];
    assert!(!captured(config(), &mixed, &ColumnId::Title));
    let agreed = [titled("a", "Same"), titled("b", "Same")];
    assert!(captured(config(), &agreed, &ColumnId::Title));
}

/// `column.named` reads the request (whether the caller asked for this column),
/// never the outcome. Same expression, same rows, two different column
/// requests.
#[test]
fn named_reads_the_requested_order() {
    let tasks = [titled("t", "T")];
    let config = || when("status", "not column.named");
    let mut asked = config();
    asked.ls.columns_order = vec!["status".to_owned(), "title".to_owned()];
    assert!(!captured(asked, &tasks, &ColumnId::Status));
    // Unasked: the built-in order, so `column.named` is false and the column shows.
    assert!(captured(config(), &tasks, &ColumnId::Status));
}

/// `column.blocked` reads the listing, so a column with nothing in it can still
/// render when the rows say so.
#[test]
fn blocked_reads_the_listing_not_the_column() {
    let config = || dated_when("column.blocked");
    let column = ColumnId::Extra("x-due".to_owned());
    let clear = [titled("a", "A")];
    assert!(!captured(config(), &clear, &column));

    let mut waiting = titled("b", "B");
    waiting.links = vec![dep_edge("a.typ")];
    let stuck = [titled("a", "A"), waiting];
    assert!(captured(config(), &stuck, &column));
}

/// Each column resolves against its own facts: one run, one expression text,
/// two different answers, because `not column.empty` means this column's cells.
#[test]
fn facts_do_not_leak_between_columns() {
    let mut config = dated_config();
    for column in ["x-due", "title"] {
        config.ls.columns.insert(
            column.to_owned(),
            ColumnConfig {
                when: Some("not column.empty".to_owned()),
                ..ColumnConfig::default()
            },
        );
    }
    // `title` carries text and `x-due` does not, so the same expression must
    // hold for one and not the other.
    let order = order(config, &[titled("a", "A")], false, "table");
    assert!(order.contains(&ColumnId::Title));
    assert!(!order.contains(&ColumnId::Extra("x-due".to_owned())));
}

// declared `x-` columns
//
// A declared field joins the default order, and its `when` decides whether it
// shows. With no `[ls.columns]` entry it defaults to `column.named`, so a bare
// `mt ls` keeps its built-in look.

/// The keys of `order`, in order.
fn keys(order: &[ColumnId]) -> Vec<&str> {
    order.iter().map(ColumnId::key).collect()
}

#[test]
fn the_default_order_puts_declared_fields_before_file() {
    // `x-goals` is a declared record, and a column needs a leaf, so it is the
    // one declared name the tail leaves out.
    assert_eq!(
        keys(&super::order(&declared_fields_config())),
        [
            "slug#",
            "status",
            "ready",
            "title",
            "why",
            "children",
            "progress",
            "x-count",
            "x-due",
            "x-machine",
            "x-owners",
            "x-points",
            "x-scores",
            "x-shipped",
            "file",
        ]
    );
}

/// A declared column, `x-` or derived, stays hidden until the caller names it.
#[test]
fn a_declared_column_stays_hidden_until_named() {
    for (config, column) in [
        (
            declared_fields_config(),
            ColumnId::Extra("x-machine".to_owned()),
        ),
        (
            crate::test_util::derived_config(),
            ColumnId::Derived("derived.score".to_owned()),
        ),
    ] {
        let tasks = [titled("t", "T")];
        assert!(!captured(config.clone(), &tasks, &column), "{column:?}");
        let mut named = config;
        named.ls.columns_order = vec!["slug#".to_owned(), column.key().to_owned()];
        assert!(captured(named, &tasks, &column), "{column:?}");
    }
}

/// A declared column shows on a bare listing once `[ls.columns]` gives it a
/// `when` that holds.
#[test]
fn a_declared_column_shows_on_a_bare_listing_when_its_when_holds() {
    let mut machine = titled("t", "T");
    machine
        .extras
        .insert("x-machine".to_owned(), HVal::Str("alpha".to_owned()));
    let mut scored = titled("t", "T");
    scored.derived.insert("score".to_owned(), HVal::Int(6));
    for (mut config, column, task) in [
        (
            declared_fields_config(),
            ColumnId::Extra("x-machine".to_owned()),
            machine,
        ),
        (
            crate::test_util::derived_config(),
            ColumnId::Derived("derived.score".to_owned()),
            scored,
        ),
    ] {
        config.ls.columns.insert(
            column.key().to_owned(),
            ColumnConfig {
                when: Some("not column.empty".to_owned()),
                ..ColumnConfig::default()
            },
        );
        assert!(captured(config, &[task], &column), "{column:?}");
    }
}

#[test]
fn from_key_mints_an_extra_for_a_declared_name() {
    let config = declared_fields_config();
    assert_eq!(
        ColumnId::from_key("x-machine", &config),
        Some(ColumnId::Extra("x-machine".to_owned()))
    );
    assert_eq!(
        ColumnId::from_key("x-goals.impact", &config),
        Some(ColumnId::Extra("x-goals.impact".to_owned()))
    );
}

// --- a derived field is a column
// (`truth/tasks/2026-12/let-a-derived-field-be-a-column.typ`) --

#[test]
fn from_key_mints_a_derived_for_a_collector() {
    let config = crate::test_util::derived_config();
    assert_eq!(
        ColumnId::from_key("derived.score", &config),
        Some(ColumnId::Derived("derived.score".to_owned()))
    );
    assert_eq!(ColumnId::from_key("derived.nope", &config), None);
}

#[test]
fn from_key_keeps_a_built_in_and_refuses_an_undeclared_name() {
    let config = declared_fields_config();
    assert_eq!(ColumnId::from_key("title", &config), Some(ColumnId::Title));
    assert_eq!(ColumnId::from_key("x-nope", &config), None);
}
