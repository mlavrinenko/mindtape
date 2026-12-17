//! End-to-end tests for `mt recur` that shell out to the `mt` binary.
//!
//! Lives here (not an inline `#[path]` unit test) so the fixtures exercise the
//! real prelude (`every()`, `recurred-from`) and the compiled `mt` binary
//! end-to-end, mirroring `add_e2e.rs`/`read_no_write_e2e.rs`. The anchor-field
//! half lives in `recur_anchor_e2e.rs`.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;
use std::path::Path;

use crate::support;

/// The floor every fixture here shares. `mt recur` reads and writes the date
/// field `[tasks.recur] due-field` names, so [`scaffold`] declares it.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n";

/// A weekly, spawn-materialized recurring task (`materialize` defaults to
/// `spawn`), due today plus a week from whenever the fixture lands. Callers
/// overwrite `x-due:`/`recur:` inline when a test needs a specific
/// stop-condition shape.
pub(crate) const WEEKLY_SPAWN: &str = mindtape::typst_task!(
    "(\n  \
title: \"Water plants\",\n  \
status: wip(2026, 6, 1),\n  \
recur: every(weeks: 1),\n\
)\n\n== Body\n"
);

const WEEKLY_MUTATE: &str = mindtape::typst_task!(
    "(\n  \
title: \"Standup\",\n  \
status: wip(2026, 6, 1),\n  \
recur: every(weeks: 1, materialize: \"mutate\"),\n\
)\n\n== Body\n"
);

pub(crate) fn scaffold(files: &[(&str, &str)]) -> tempfile::TempDir {
    support::scaffold_config(&support::with_due_field(CONFIG), files)
}

pub(crate) fn mt(dir: &Path) -> assert_cmd::Command {
    // These recurrence-math tests assume the real wall clock, which is what
    // `support::mt` hands them: it clears any ambient `$MINDTAPE_NOW` pin, so a
    // caller that exports one cannot leak into "today" here — see
    // `date_pin_e2e.rs` for the pin's own tests.
    support::mt(dir)
}

pub(crate) fn tasks_dir_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join("tasks"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The `(stem, source)` of the task whose `recurred-from` edge names `stem`,
/// one hop forward along a spawn chain.
fn successor_of(dir: &Path, stem: &str) -> Option<(String, String)> {
    let edge = format!(r#"edge("recurred-from", "{stem}.typ")"#);
    tasks_dir_entries(dir).into_iter().find_map(|name| {
        let source = std::fs::read_to_string(dir.join("tasks").join(&name)).ok()?;
        source
            .contains(&edge)
            .then(|| (name.trim_end_matches(".typ").to_owned(), source))
    })
}

/// The argument text of a task source's `x-due: on(…)`, the field
/// `[tasks.recur] due-field` names.
fn due_of(source: &str) -> String {
    let rest = source.split_once("x-due: on(").unwrap().1;
    rest.split_once(')').unwrap().0.to_owned()
}

/// A project whose Git work tree ignores `tasks/hidden/`, with `stem`'s task
/// source at `tasks/hidden/<stem>.typ` force-tracked. The loader then sees it,
/// while a new sibling there would be invisible.
fn tracked_ignored(stem: &str, source: &str) -> tempfile::TempDir {
    let dir = scaffold(&[]);
    write_file(dir.path(), ".gitignore", "tasks/hidden/\n");
    let file = format!("tasks/hidden/{stem}.typ");
    write_file(dir.path(), &file, source);
    mindtape::test_support::git_init(dir.path());
    support::git(dir.path(), &["config", "user.email", "t@example.com"]);
    support::git(dir.path(), &["config", "user.name", "t"]);
    support::git(dir.path(), &["add", "-A"]);
    support::git(dir.path(), &["add", "-f", &file]);
    support::commit(dir.path(), "seed");
    dir
}

/// The filenames in `tasks/hidden`, sorted.
fn hidden_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join("tasks/hidden"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Mutating an existing tracked file under an ignore rule changes it in place.
/// The task stays visible because the loader lists tracked files whichever way
/// the ignore rules read.
#[test]
fn mutate_allows_a_tracked_ignored_task() {
    let dir = tracked_ignored("standup", WEEKLY_MUTATE);

    support::run_ok(dir.path(), &["recur", "standup"]);

    let refreshed = std::fs::read_to_string(dir.path().join("tasks/hidden/standup.typ")).unwrap();
    assert!(refreshed.contains("status: proposed("), "{refreshed}");
    assert_eq!(hidden_entries(dir.path()), vec!["standup.typ".to_owned()]);
}

/// Skipping rewrites the tracked-ignored task's own file, which is visible.
#[test]
fn skip_allows_a_tracked_ignored_task() {
    let dir = tracked_ignored("water-plants", WEEKLY_SPAWN);

    support::run_ok(dir.path(), &["recur", "water-plants", "--skip"]);

    let skipped =
        std::fs::read_to_string(dir.path().join("tasks/hidden/water-plants.typ")).unwrap();
    assert!(skipped.contains("x-due: on("), "{skipped}");
    assert_eq!(
        hidden_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

/// The predecessor may be visible as a tracked file, but the sibling a spawn
/// would create is new and ignored. The guard then refuses before writing.
#[test]
fn spawn_refuses_a_new_sibling_in_an_ignored_directory() {
    let dir = tracked_ignored("water-plants", WEEKLY_SPAWN);

    let stderr = support::failed(dir.path(), &["recur", "water-plants"], "the run must fail");
    assert!(stderr.contains("would be invisible"), "{stderr}");
    assert!(
        stderr.contains(&mindtape::display_path(dir.path().join("tasks/hidden"))),
        "the refusal must name the occurrence's path: {stderr}"
    );
    assert_eq!(
        hidden_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

/// `--advance` plans a whole chain in memory. The guard checks every member
/// before the batch writes any of them.
#[test]
fn advance_refuses_a_chain_in_an_ignored_directory() {
    let dir = tracked_ignored("water-plants", WEEKLY_SPAWN);

    mt(dir.path())
        .args(["recur", "water-plants", "--advance", "2"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("would be invisible"));

    assert_eq!(
        hidden_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

/// A dry run previews what a real run would write. It asks the same guard, and
/// the tree stays untouched.
#[test]
fn a_dry_run_still_guards_an_ignored_occurrence() {
    let dir = tracked_ignored("water-plants", WEEKLY_SPAWN);

    mt(dir.path())
        .args(["recur", "water-plants", "--dry-run"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("would be invisible"));

    assert_eq!(
        hidden_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

#[test]
fn spawn_writes_a_new_file_linked_back_to_the_predecessor() {
    let dir = scaffold(&[("water-plants.typ", WEEKLY_SPAWN)]);

    support::run_ok(dir.path(), &["recur", "water-plants"]);

    let entries = tasks_dir_entries(dir.path());
    assert_eq!(entries.len(), 2, "{entries:?}");
    let spawned_name = entries
        .iter()
        .find(|n| n.as_str() != "water-plants.typ")
        .unwrap();
    let spawned = std::fs::read_to_string(dir.path().join("tasks").join(spawned_name)).unwrap();
    assert!(
        spawned.contains(r#"edge("recurred-from", "water-plants.typ")"#),
        "{spawned}"
    );
    assert!(spawned.contains("status: proposed("), "{spawned}");
    assert!(spawned.contains("recur: every(weeks: 1)"), "{spawned}");

    // The predecessor's own status is untouched by a spawn.
    let original = std::fs::read_to_string(dir.path().join("tasks/water-plants.typ")).unwrap();
    assert!(original.contains("status: wip("), "{original}");

    support::check_ok(dir.path());
}

#[test]
fn dry_run_writes_nothing() {
    let dir = scaffold(&[("water-plants.typ", WEEKLY_SPAWN)]);

    support::run_ok(dir.path(), &["recur", "water-plants", "--dry-run"]);

    assert_eq!(
        tasks_dir_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

#[test]
fn double_spawn_guard_refuses_a_second_spawn_without_force() {
    let dir = scaffold(&[("water-plants.typ", WEEKLY_SPAWN)]);

    support::run_ok(dir.path(), &["recur", "water-plants"]);
    support::assert_fails(dir.path(), &["recur", "water-plants"]);
    assert_eq!(tasks_dir_entries(dir.path()).len(), 2);

    // --force bypasses the guard and spawns a third file.
    support::run_ok(dir.path(), &["recur", "water-plants", "--force"]);
    assert_eq!(tasks_dir_entries(dir.path()).len(), 3);
}

#[test]
fn mutate_refreshes_the_same_file_in_place() {
    let dir = scaffold(&[("standup.typ", WEEKLY_MUTATE)]);

    support::run_ok(dir.path(), &["recur", "standup"]);

    assert_eq!(
        tasks_dir_entries(dir.path()),
        vec!["standup.typ".to_owned()]
    );
    let refreshed = std::fs::read_to_string(dir.path().join("tasks/standup.typ")).unwrap();
    assert!(refreshed.contains("status: proposed("), "{refreshed}");
    assert!(!refreshed.contains("recurred-from"), "{refreshed}");

    support::check_ok(dir.path());
}

/// Scaffold a weekly-spawn task with its `recur:` replaced by
/// `recur_override`, run `mt recur`, and assert it refuses with a stderr
/// message containing `expect`. The tree stays untouched.
fn assert_recur_refused(recur_override: &str, expect: &str) {
    let body = WEEKLY_SPAWN.replace("recur: every(weeks: 1),", recur_override);
    let dir = scaffold(&[("water-plants.typ", &body)]);

    let stderr = support::failed(dir.path(), &["recur", "water-plants"], "the run must fail");
    assert!(stderr.contains(expect), "{stderr}");
    assert_eq!(
        tasks_dir_entries(dir.path()),
        vec!["water-plants.typ".to_owned()]
    );
}

#[test]
fn count_zero_refuses_to_advance() {
    assert_recur_refused("recur: every(weeks: 1, count: 0),", "exhausted");
}

#[test]
fn until_in_the_past_ends_the_series() {
    // 2020-01-01 is behind any date this test could plausibly run on.
    assert_recur_refused(
        "recur: every(weeks: 1, until: on(2020, 1, 1)),",
        "series ended",
    );
}

#[test]
fn done_notice_points_at_mt_recur_for_a_spawn_series() {
    let dir = scaffold(&[("water-plants.typ", WEEKLY_SPAWN)]);

    let output = support::ok(dir.path(), &["done", "water-plants"]);
    let stdout = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
    assert!(stdout.contains("mt recur"), "{stdout}");

    let after = std::fs::read_to_string(dir.path().join("tasks/water-plants.typ")).unwrap();
    assert!(
        after.contains("recur: every(weeks: 1)"),
        "recur must survive a pure close: {after}"
    );
}

#[test]
fn done_notice_says_mutate_series_ends() {
    let dir = scaffold(&[("standup.typ", WEEKLY_MUTATE)]);

    let output = support::ok(dir.path(), &["done", "standup"]);
    let stdout = String::from_utf8_lossy(&output.get_output().stdout).into_owned();
    assert!(stdout.contains("ends the series"), "{stdout}");
}

/// Spawning from an occurrence that is itself a spawn, every hop of the
/// ordinary loop after the first. The new occurrence's `recurred-from` names
/// its immediate predecessor and nothing else: that kind allows one edge, so
/// carrying the older hop forward as well wrote a file `mt check` refuses.
#[test]
fn a_second_hop_names_only_its_immediate_predecessor() {
    let dir = scaffold(&[("water-plants.typ", WEEKLY_SPAWN)]);

    support::run_ok(dir.path(), &["recur", "water-plants"]);
    let first = tasks_dir_entries(dir.path())
        .into_iter()
        .find(|n| n != "water-plants.typ")
        .unwrap();
    let first_stem = first.trim_end_matches(".typ").to_owned();

    support::run_ok(dir.path(), &["recur", &first_stem]);

    let second = tasks_dir_entries(dir.path())
        .into_iter()
        .find(|n| *n != first && n != "water-plants.typ")
        .unwrap();
    let source = std::fs::read_to_string(dir.path().join("tasks").join(&second)).unwrap();
    assert!(
        source.contains(&format!(r#"edge("recurred-from", "{first_stem}.typ")"#)),
        "{source}"
    );
    assert!(
        !source.contains(r#"edge("recurred-from", "water-plants.typ")"#),
        "the older hop must not be carried forward: {source}"
    );

    support::check_ok(dir.path());
}

/// The defect this seam closes for `recur`. A spawn whose occurrence would not
/// validate never reaches the write. The tasks directory then stays exactly as
/// it was. The fixture's `estimate` unit is outside the configured allow-list,
/// which the predecessor is exempt from (terminal) and the fresh occurrence is
/// not.
#[test]
fn a_rejected_spawn_creates_no_file() {
    let dir = tempdir();
    let config = support::with_due_field(
        "[tasks]\nroots = [\"tasks\"]\n\n[tasks.tags]\nallowed = [\"ok\"]\n",
    );
    let body = mindtape::typst_task!(
        "(\n  \
title: \"Water plants\",\n  \
status: wip(2026, 6, 1),\n  \
tags: (\"nope\",),\n  \
recur: every(weeks: 1),\n\
)\n\n== Body\n"
    );
    std::fs::create_dir_all(dir.path().join(".mindtape")).unwrap();
    write_file(dir.path(), ".mindtape/config.toml", &config);
    support::install_lib(dir.path());
    write_file(dir.path(), "tasks/water-plants.typ", body);

    let stderr = support::failed(dir.path(), &["recur", "water-plants"], "the run must fail");
    assert!(
        stderr.contains("error: <new task>:"),
        "a blocking pre-write problem reports as an error: {stderr}"
    );
    assert_eq!(
        tasks_dir_entries(dir.path()),
        vec!["water-plants.typ".to_owned()],
        "a rejected occurrence must never reach the disk"
    );
}

/// `--advance N` for `N > 1` over a rule anchored on completion, the default
/// anchor and the one every hop but the first has to stop honouring. Both halves
/// of the chain must stay distinct. The anchor re-resolves from today each hop,
/// which makes the N dates differ. The stem minter sees the earlier planned
/// files, which makes the N filenames differ.
#[test]
fn advance_lays_out_a_chain_of_distinct_occurrences() {
    let body = WEEKLY_SPAWN.replace("recur: every(weeks: 1),", "recur: every(days: 1),");
    let dir = scaffold(&[("water-plants.typ", &body)]);

    support::run_ok(dir.path(), &["recur", "water-plants", "--advance", "3"]);

    let entries = tasks_dir_entries(dir.path());
    assert_eq!(entries.len(), 4, "{entries:?}");

    // Walk the chain from the original: each hop must exist and be dated a day
    // past the one before it.
    let mut stem = "water-plants".to_owned();
    let mut dues = Vec::new();
    for hop in 1..=3 {
        let (next_stem, source) = successor_of(dir.path(), &stem)
            .unwrap_or_else(|| panic!("hop {hop}: nothing recurred-from {stem}: {entries:?}"));
        dues.push(due_of(&source));
        stem = next_stem;
    }
    let mut distinct = dues.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), 3, "occurrence dates must differ: {dues:?}");

    support::check_ok(dir.path());
}

#[test]
fn no_recur_field_is_a_hard_error() {
    let plain = mindtape::typst_task!("(\n  title: \"Plain\",\n  status: wip(2026, 6, 1),\n)\n");
    let dir = scaffold(&[("plain.typ", plain)]);

    support::assert_fails(dir.path(), &["recur", "plain"]);
}

#[test]
fn a_task_without_recur_says_so_and_what_to_do() {
    let body = WEEKLY_SPAWN.replace("  recur: every(weeks: 1),\n", "");
    let dir = scaffold(&[("water-plants.typ", &body)]);

    mt(dir.path())
        .args(["recur", "water-plants"])
        .assert()
        .failure()
        .stderr(predicates::str::diff(
            "error: task has no recur field: 'water-plants'\n\
                 hint: add a recur: field to the task, or pick one that has it\n",
        ));
}

#[test]
fn advance_that_runs_out_of_series_warns_and_keeps_the_spawns_it_planned() {
    let body = WEEKLY_SPAWN.replace(
        "recur: every(weeks: 1),",
        "recur: every(weeks: 1, until: on(2026, 6, 30)),",
    );
    let dir = scaffold(&[("water-plants.typ", &body)]);

    mt(dir.path())
        .env("MINDTAPE_NOW", "2026-06-18")
        .args(["recur", "water-plants", "--advance", "3"])
        .assert()
        .success()
        .stderr(predicates::str::diff(
            "warning: stopping early: series ended: the next occurrence is past until: '2026-07-02'\n",
        ));
    assert_eq!(tasks_dir_entries(dir.path()).len(), 2);
}
