//! The `"due"` anchor names a field: `[tasks.recur] due-field` picks the
//! declared date `mt recur` reads and writes, and `mt check` holds a project
//! to declaring it.
//!
//! Split from `recur_e2e.rs` to stay under the file-size gate. The fixtures and
//! helpers are that module's.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::recur_e2e::{WEEKLY_SPAWN, mt, scaffold, tasks_dir_entries};
use crate::support;

/// A weekly-spawn task that writes both the core `due` and the configured
/// `x-due`, a day apart. The two anchors then plan different dates.
fn two_date_fixture() -> tempfile::TempDir {
    let body = WEEKLY_SPAWN.replace(
        "recur: every(weeks: 1),",
        "due: on(2026, 6, 16),\n  x-due: on(2026, 6, 15),\n  \
         recur: every(weeks: 1, anchor: \"due\"),",
    );
    scaffold(&[("water-plants.typ", &body)])
}

/// A project whose config leaves `x-due` undeclared, holding `body` as its
/// one task.
fn undeclared_field_fixture(body: &str) -> tempfile::TempDir {
    support::scaffold_config(
        "[tasks]\nroots = [\"tasks\"]\n",
        &[("water-plants.typ", body)],
    )
}

/// [`WEEKLY_SPAWN`] anchored on `"due"`, the anchor that reads the configured
/// field.
fn due_anchored_body() -> String {
    WEEKLY_SPAWN.replace(
        "recur: every(weeks: 1),",
        "recur: every(weeks: 1, anchor: \"due\"),",
    )
}

/// The configured field moved a week past 2026-06-15, and the core `due` did
/// not move at all.
fn assert_anchor_moved(source: &str) {
    assert!(
        source.contains("x-due: on(2026, 6, 22)"),
        "the next occurrence counts from x-due, a week past 2026-06-15: {source}"
    );
    assert!(
        source.contains("due: on(2026, 6, 16)"),
        "the core due is not the anchor and must not move: {source}"
    );
}

/// `mt <args>` in `dir` must fail, and its stderr must carry `needle`.
fn assert_refused(dir: &tempfile::TempDir, args: &[&str], needle: &str) {
    let stderr = support::failed(dir.path(), args, "the run must fail");
    assert!(stderr.contains(needle), "{stderr}");
}

/// The `"due"` anchor reads the field `[tasks.recur] due-field` names, not the
/// core `due`. The fixture writes both, a day apart. The two anchors then plan
/// different dates, and the configured field wins.
#[test]
fn the_due_anchor_reads_and_writes_the_configured_field() {
    let dir = two_date_fixture();

    mt(dir.path())
        .env("MINDTAPE_NOW", "2026-06-18")
        .args(["recur", "water-plants"])
        .assert()
        .success();

    let spawned_name = tasks_dir_entries(dir.path())
        .into_iter()
        .find(|name| name != "water-plants.typ")
        .unwrap();
    let spawned = std::fs::read_to_string(dir.path().join("tasks").join(&spawned_name)).unwrap();
    assert_anchor_moved(&spawned);

    support::check_ok(dir.path());
}

/// `mt recur --skip` moves the same configured field in place.
#[test]
fn skip_shifts_the_configured_field() {
    let dir = two_date_fixture();

    mt(dir.path())
        .env("MINDTAPE_NOW", "2026-06-18")
        .args(["recur", "water-plants", "--skip"])
        .assert()
        .success();

    let skipped = std::fs::read_to_string(dir.path().join("tasks/water-plants.typ")).unwrap();
    assert_anchor_moved(&skipped);
}

/// `mt recur` reads the configured field, so it refuses a project that never
/// declares it before planning any date, and names the key that fixes it.
#[test]
fn recur_refuses_an_undeclared_anchor_field() {
    let dir = undeclared_field_fixture(WEEKLY_SPAWN);

    assert_refused(&dir, &["recur", "water-plants"], "[tasks.fields.x-due]");
    assert_eq!(
        tasks_dir_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

/// A project that never declares the field the `"due"` anchor reads fails
/// `mt check`, and the message points at the key that fixes it.
#[test]
fn a_due_anchor_without_the_declared_field_fails_check() {
    let dir = undeclared_field_fixture(&due_anchored_body());

    assert_refused(&dir, &["check"], "tasks.recur.due-field");
}
