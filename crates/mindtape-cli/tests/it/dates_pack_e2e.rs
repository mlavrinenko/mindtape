//! End-to-end tests for the `mindtape:dates` pack. One `extends` line in a
//! bare project gives a task a due date, the column that shows it, and the
//! `display` rule that colors an overdue one. `mt add` files the date,
//! `mt check` accepts the task, and `mt ls` shows the column only when a row
//! carries the field.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::support;

/// A bare project under the pack's one `extends` line.
fn project() -> tempfile::TempDir {
    support::scaffold_project("extends = [\"mindtape:dates\"]\n[tasks]\nroots = [\"tasks\"]\n")
}

/// `mt add --name <name> --set title=T --set x-due=<date>` in `dir`, returning
/// the file it wrote.
fn add(dir: &Path, name: &str, due: &str) -> String {
    support::add_and_read(
        dir,
        name,
        &[
            "--set",
            "title=Ship the login redirect",
            "--set",
            &format!("x-due={due}"),
        ],
    )
}

#[test]
fn the_pack_files_a_task_with_a_due_date() {
    let dir = project();
    let written = add(dir.path(), "dated", "2026-12-31");
    assert!(written.contains("x-due: on(2026, 12, 31)"), "{written}");
    support::check_ok(dir.path());
    let shown = support::stdout(dir.path(), &["ls", "--columns", "title,x-due"]);
    assert!(
        shown.contains("DUE") && shown.contains("2026-12-31"),
        "{shown}"
    );
}

/// The pack's `[ls.columns.x-due]` is `not column.empty`. The default listing
/// carries the column once a row has a date, and drops it when none does.
#[test]
fn the_default_listing_shows_the_column_only_when_a_row_carries_it() {
    let dir = project();
    support::add_and_read(dir.path(), "plain", &["--set", "title=Plain task"]);
    let without = support::stdout(dir.path(), &["ls"]);
    assert!(!without.contains("DUE"), "{without}");
    add(dir.path(), "dated", "2026-12-31");
    let with = support::stdout(dir.path(), &["ls"]);
    assert!(with.contains("DUE"), "{with}");
}

/// The pack's `display` rule colors an overdue date red and keeps the raw
/// date. The cell reads as a date, and the color carries the state.
#[test]
fn the_pack_colors_an_overdue_date() {
    let dir = project();
    add(dir.path(), "dated", "2020-01-01");
    let shown = support::stdout(
        dir.path(),
        &["ls", "--color", "always", "--columns", "title,x-due"],
    );
    assert!(shown.contains("\u{1b}[31m2020-01-01\u{1b}[0m"), "{shown}");
}
