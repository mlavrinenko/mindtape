//! The declared-`x-` rule over the real preludes. A task file may write an
//! `x-` name only when `[tasks.fields]` declares it or `[tasks.retired]` lists
//! it. A cold harvest and a cache replay apply the same rule. A 0.2.0–0.4.0
//! marker carries the name to the loader even though those snapshots cannot
//! read the declared list.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::tests::{lib_config, setup, write_pkg};
use super::{LoadOutcome, load_project, prelude_snapshot};
use crate::config::Config;
use crate::test_support::{PRELUDE, task_kind, write_file};

/// `lib_config` with each name declared as a string field.
fn declared_config(names: &[&str]) -> Config {
    let mut config = lib_config();
    for name in names {
        config
            .tasks
            .fields
            .insert((*name).to_owned(), crate::config::FieldConfig::default());
    }
    config
}

/// Load one file authored against the real 0.6.0 prelude, pinned from `lib/`.
fn load(source: &str, config: &Config) -> (tempfile::TempDir, LoadOutcome) {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", "0.6.0", PRELUDE);
    write_file(dir.path(), "tasks/t.typ", source);
    let outcome = load_project(dir.path(), config);
    (dir, outcome)
}

#[test]
fn a_declared_extra_loads() {
    let source = crate::typst_task!("(title: \"T\", x-team: \"a\")\n");
    let (_dir, outcome) = load(source, &declared_config(&["x-team"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(task.extras.contains_key("x-team"), "{:?}", task.extras);
}

/// `x-kind` is the field that replaced the prelude's old core `kind`. On the
/// 0.6.0 prelude it takes the ordinary declared path and reaches `extras`.
#[test]
fn a_declared_x_kind_loads() {
    let source = crate::typst_task!("(title: \"T\", x-kind: \"fix\")\n");
    let (_dir, outcome) = load(source, &declared_config(&["x-kind"]));
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert_eq!(task_kind(task), Some("fix"));
}

/// The refusal names `[tasks.fields]` and the spelling to add, at the
/// argument the task wrote.
#[test]
fn an_undeclared_extra_names_its_declaration_at_the_argument() {
    let source = crate::typst_task!("(\n  title: \"T\",\n  x-team: \"a\",\n)\n");
    let (_dir, outcome) = load(source, &lib_config());
    let error = outcome.errors.first().unwrap();
    assert_eq!(
        error.message,
        "undeclared x-field: x-team; declare it in [tasks.fields.x-team]"
    );
    assert_eq!((error.line, error.column), (Some(5), Some(3)));
}

/// A terminal task may keep a retired `x-` name, and the loader drops it from
/// the task it builds. An open task that writes one still fails.
#[test]
fn a_retired_extra_follows_the_open_terminal_rule() {
    let mut config = lib_config();
    config.tasks.retired.fields = vec!["x-old".to_owned()];
    let terminal = crate::typst_task!("(title: \"T\", status: done(2026, 6, 1), x-old: \"v\")\n");
    let (_dir, outcome) = load(terminal, &config);
    assert_eq!(outcome.errors, Vec::new());
    let task = outcome.tasks.first().unwrap();
    assert!(!task.extras.contains_key("x-old"), "{:?}", task.extras);

    let open = crate::typst_task!("(title: \"T\", status: wip(2026, 6, 1), x-old: \"v\")\n");
    let (_dir, outcome) = load(open, &config);
    assert_eq!(
        outcome.errors.first().unwrap().message,
        "retired field `x-old` may only appear on a terminal task"
    );
}

/// Load one task authored against `version`'s archived prelude, which accepts
/// any `x-` name and carries it to the marker.
fn load_old_prelude(version: &str) -> LoadOutcome {
    let dir = setup();
    let old = prelude_snapshot(version).unwrap();
    write_pkg(dir.path(), "lib", "mindtape", version, old.source);
    write_file(
        dir.path(),
        "tasks/t.typ",
        format!(
            "#import \"@local/mindtape:{version}\": *\n\
             #show: task.with(title: \"T\", x-team: \"a\")\n"
        ),
    );
    load_project(dir.path(), &lib_config())
}

/// Every archived prelude accepts any `x-` name. The loader refuses the
/// undeclared one, so 0.2.0–0.4.0 cannot bypass the rule.
#[test]
fn an_old_prelude_marker_with_an_undeclared_extra_is_refused() {
    for version in ["0.2.0", "0.3.0", "0.4.0"] {
        let outcome = load_old_prelude(version);
        let error = outcome
            .errors
            .first()
            .unwrap_or_else(|| panic!("{version} loaded an undeclared extra: {:?}", outcome.tasks));
        assert_eq!(
            error.message, "undeclared x-field: x-team; declare it in [tasks.fields.x-team]",
            "{version}"
        );
        assert_eq!(error.line, Some(2), "{version}");
    }
}

/// The content-hash cache replays a marker under the current config. Removing
/// the declaration between two loads refuses the second one without a fresh
/// eval.
#[test]
fn a_cache_replay_applies_the_declared_rule() {
    let dir = setup();
    write_pkg(dir.path(), "lib", "mindtape", "0.6.0", PRELUDE);
    write_file(
        dir.path(),
        "tasks/t.typ",
        crate::typst_task!("(title: \"T\", x-team: \"a\")\n"),
    );

    let outcome = load_project(dir.path(), &declared_config(&["x-team"]));
    assert_eq!(outcome.errors, Vec::new());
    assert!(outcome.tasks.first().unwrap().extras.contains_key("x-team"));

    let outcome = load_project(dir.path(), &lib_config());
    assert!(outcome.tasks.is_empty());
    assert_eq!(
        outcome.errors.first().unwrap().message,
        "undeclared x-field: x-team; declare it in [tasks.fields.x-team]"
    );
}

/// The loader caches an archived prelude's marker before it refuses the record.
/// The second load then takes the replay path and refuses the same way.
#[test]
fn an_old_prelude_marker_cached_before_the_refusal_replays_it() {
    for version in ["0.2.0", "0.3.0", "0.4.0"] {
        let dir = setup();
        let old = prelude_snapshot(version).unwrap();
        write_pkg(dir.path(), "lib", "mindtape", version, old.source);
        write_file(
            dir.path(),
            "tasks/t.typ",
            format!(
                "#import \"@local/mindtape:{version}\": *\n\
                 #show: task.with(title: \"T\", x-team: \"a\")\n"
            ),
        );
        for _ in 0..2 {
            let outcome = load_project(dir.path(), &lib_config());
            assert!(outcome.tasks.is_empty(), "{version}");
            assert_eq!(
                outcome.errors.first().unwrap().message,
                "undeclared x-field: x-team; declare it in [tasks.fields.x-team]",
                "{version}"
            );
        }
    }
}
