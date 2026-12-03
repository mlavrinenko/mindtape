//! `[tasks.retired]` over the real preludes. The prelude accepts a retired
//! name, and the loader drops it on a terminal task and refuses it on an open
//! one. A 0.6.0 marker carries a retired non-`x-` name in `extras`. A 0.5.0
//! marker carries `kind` in `fields`. Both reach the same rule, and a cache hit
//! applies it again.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::tests::{lib_config, setup, write_pkg};
use super::{LoadOutcome, PRELUDE_VERSION, load_project, prelude_snapshot};
use crate::config::Config;
use crate::test_support::{PRELUDE, task_kind, write_file};

/// `lib_config` with `fields` retired.
fn retired_config(fields: &[&str]) -> Config {
    let mut config = lib_config();
    config.tasks.retired.fields = fields.iter().map(|field| (*field).to_owned()).collect();
    config
}

/// Load one file authored against the current prelude, pinned from `lib/`.
fn load(source: &str, config: &Config) -> (tempfile::TempDir, LoadOutcome) {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", PRELUDE_VERSION, PRELUDE);
    write_file(dir.path(), "tasks/t.typ", source);
    let outcome = load_project(dir.path(), config);
    (dir, outcome)
}

/// Load one file authored against archived `version`, pinned from `lib/`.
fn load_at(version: &str, source: &str, config: &Config) -> (tempfile::TempDir, LoadOutcome) {
    let dir = setup();
    let snapshot = prelude_snapshot(version).unwrap();
    write_pkg(dir.path(), "lib", "mindtape", version, snapshot.source);
    write_file(dir.path(), "tasks/t.typ", source);
    let outcome = load_project(dir.path(), config);
    (dir, outcome)
}

/// A terminal task keeps the old spelling in its file, and the value never
/// reaches `Task.extras`, so no listing, emit or rule sees it. The prelude
/// accepts the non-core name from the `mindtape-retired` input.
#[test]
fn a_terminal_task_drops_a_retired_extra() {
    let source = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), old: \"v\")\n");
    let (_dir, outcome) = load(source, &retired_config(&["old"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(!task.extras.contains_key("old"), "{:?}", task.extras);
}

/// An open task that writes the retired name fails, and the hint gives the
/// `x-` spelling that replaces it.
#[test]
fn an_open_task_refuses_a_retired_extra() {
    let source = crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), old: \"v\")\n");
    let (_dir, outcome) = load(source, &retired_config(&["old"]));
    let error = outcome.errors.first().unwrap();
    assert_eq!(
        error.message,
        "retired field `old` may only appear on a terminal task"
    );
    assert_eq!(error.hints, ["write `x-old` instead, or close the task"]);
}

/// A retired extra written as `none` still names the field. The open task
/// fails, and the terminal task loses the key from `extras`.
#[test]
fn a_null_retired_extra_counts_as_written() {
    let terminal = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), old: none)\n");
    let (_dir, outcome) = load(terminal, &retired_config(&["old"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(!task.extras.contains_key("old"), "{:?}", task.extras);

    let open = crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), old: none)\n");
    let (_dir, outcome) = load(open, &retired_config(&["old"]));
    assert_eq!(
        outcome.errors.first().unwrap().message,
        "retired field `old` may only appear on a terminal task"
    );
}

/// The 0.6.0 prelude does not treat `kind` as a core parameter. A task that
/// still writes the old name sends it to `extras`. A terminal task loads and
/// loses it there. An open task fails with the `x-kind` hint.
#[test]
fn a_retired_kind_lands_in_extras_on_the_0_6_0_prelude() {
    let terminal = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), kind: \"fix\")\n");
    let (_dir, outcome) = load(terminal, &retired_config(&["kind"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(!task.extras.contains_key("kind"), "{:?}", task.extras);

    let open = crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), kind: \"fix\")\n");
    let (_dir, outcome) = load(open, &retired_config(&["kind"]));
    let error = outcome.errors.first().unwrap();
    assert_eq!(
        error.message,
        "retired field `kind` may only appear on a terminal task"
    );
    assert_eq!(error.hints, ["write `x-kind` instead, or close the task"]);
}

/// The 0.5.0 snapshot still declares `kind`. Its marker carries the name in
/// `fields`. The loader reads that set too: the terminal task loads, and the
/// open one takes the same retirement refusal rather than an unknown slot.
#[test]
fn a_retired_kind_reaches_the_loader_from_the_0_5_0_fields() {
    let terminal = "#import \"@local/mindtape:0.5.0\": *\n\
                    #show: task.with(title: \"T\", status: done(2026, 6, 1), kind: \"fix\")\n";
    let (_dir, outcome) = load_at("0.5.0", terminal, &retired_config(&["kind"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert_eq!(task_kind(task), None);
    assert!(!task.extras.contains_key("kind"), "{:?}", task.extras);

    let open = "#import \"@local/mindtape:0.5.0\": *\n\
                #show: task.with(title: \"T\", status: wip(2026, 6, 1), kind: \"fix\")\n";
    let (_dir, outcome) = load_at("0.5.0", open, &retired_config(&["kind"]));
    let error = outcome.errors.first().unwrap();
    assert_eq!(
        error.message,
        "retired field `kind` may only appear on a terminal task"
    );
    assert_eq!(error.hints, ["write `x-kind` instead, or close the task"]);
}

/// A 0.4.0 task file carries `kind` as a core parameter already. The loader
/// applies the retirement list to that marker too.
#[test]
fn an_old_prelude_marker_follows_the_same_rule() {
    let source = "#import \"@local/mindtape:0.4.0\": *\n\
                  #show: task.with(title: \"T\", status: done(2026, 6, 1), kind: \"fix\")\n";
    let (_dir, outcome) = load_at("0.4.0", source, &retired_config(&["kind"]));
    assert_eq!(outcome.errors, Vec::new());
    assert_eq!(outcome.tasks.len(), 1);
}

/// A warm load replays the raw marker the cold harvest cached, and applies the
/// same retirement: a terminal task loses the value again, and an open task is
/// still refused.
#[test]
fn a_cache_hit_applies_the_retirement_rule() {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", PRELUDE_VERSION, PRELUDE);
    write_file(
        dir.path(),
        "tasks/terminal.typ",
        crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), old: \"v\")\n"),
    );
    write_file(
        dir.path(),
        "tasks/open.typ",
        crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), old: \"v\")\n"),
    );
    let config = retired_config(&["old"]);

    for _ in 0..2 {
        let outcome = load_project(dir.path(), &config);
        let terminal = outcome
            .tasks
            .iter()
            .find(|task| task.id == "terminal")
            .unwrap();
        assert!(
            !terminal.extras.contains_key("old"),
            "{:?}",
            terminal.extras
        );
        assert_eq!(outcome.errors.len(), 1, "{:?}", outcome.errors);
        assert_eq!(
            outcome.errors[0].message,
            "retired field `old` may only appear on a terminal task"
        );
    }
}
