//! `[tasks.retired]` over the real prelude. The prelude accepts a retired name.
//! The loader drops it on a terminal task and refuses it on an open one. A
//! cache hit applies the same rule as a cold harvest.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::tests::{lib_config, setup, write_pkg};
use super::{LoadOutcome, load_project, prelude_snapshot};
use crate::config::Config;
use crate::test_support::{PRELUDE, write_file};

/// `lib_config` with `fields` retired.
fn retired_config(fields: &[&str]) -> Config {
    let mut config = lib_config();
    config.tasks.retired.fields = fields.iter().map(|field| (*field).to_owned()).collect();
    config
}

/// Load one file authored against the real 0.5.0 prelude, pinned from `lib/`.
fn load(source: &str, config: &Config) -> (tempfile::TempDir, LoadOutcome) {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", "0.5.0", PRELUDE);
    write_file(dir.path(), "tasks/t.typ", source);
    let outcome = load_project(dir.path(), config);
    (dir, outcome)
}

/// A terminal task keeps the old spelling in its file, and the value never
/// reaches `Task.extras`, so no listing, emit or rule sees it. The prelude
/// accepts the non-core name from the `mindtape-retired` input.
#[test]
fn a_terminal_task_drops_a_retired_field() {
    let source = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), old: \"v\")\n");
    let (_dir, outcome) = load(source, &retired_config(&["old"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(!task.extras.contains_key("old"), "{:?}", task.extras);
}

/// An open task that writes the retired name fails, and the hint gives the
/// `x-` spelling that replaces it.
#[test]
fn an_open_task_refuses_a_retired_field() {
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

/// `kind` is the name the owner's example retires. It is still a prelude
/// parameter today. The loader reads it from `fields`, not `extras`, and the
/// rule is the same.
#[test]
fn a_retired_kind_follows_the_same_rule() {
    let terminal = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), kind: \"fix\")\n");
    let (_dir, outcome) = load(terminal, &retired_config(&["kind"]));
    assert_eq!(outcome.errors, Vec::new());

    let open = crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), kind: \"fix\")\n");
    let (_dir, outcome) = load(open, &retired_config(&["kind"]));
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
    let dir = setup();
    let old = prelude_snapshot("0.4.0").unwrap();
    write_pkg(dir.path(), "lib", "mindtape", "0.4.0", old.source);
    write_file(
        dir.path(),
        "tasks/t.typ",
        "#import \"@local/mindtape:0.4.0\": *\n\
         #show: task.with(title: \"T\", status: done(2026, 6, 1), kind: \"fix\")\n",
    );
    let config = retired_config(&["kind"]);
    let outcome = load_project(dir.path(), &config);
    assert_eq!(outcome.errors, Vec::new());
    assert_eq!(outcome.tasks.len(), 1);
}

/// A warm load replays the raw marker the cold harvest cached, and applies the
/// same retirement: a terminal task loses the value again, and an open task is
/// still refused.
#[test]
fn a_cache_hit_applies_the_retirement_rule() {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", "0.5.0", PRELUDE);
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
