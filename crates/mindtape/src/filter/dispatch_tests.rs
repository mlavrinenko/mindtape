//! Coverage for the edge cases of the Typst filter surface: diagnostics,
//! field fallbacks and unusual shapes a happy-path filter never walks.

#![allow(clippy::unwrap_used)]

use super::{err, hit, sample};
use crate::config::Config;
use crate::filter::{Filter, FilterError};
use crate::model::Task;
use crate::parse_config;

#[test]
fn unknown_name_inside_a_condition_keeps_its_place() {
    let got = err("not (bogus == none)", &sample());
    assert!(
        matches!(&got, FilterError::Expr(diag) if diag.message == "unknown variable: bogus" && diag.line == 1 && diag.column == 6),
        "{got:?}"
    );
}

#[test]
fn default_haystack_matches_the_id_when_the_title_does_not() {
    // Complements `default_haystack_matches_title_or_id` in the parent module
    // (which hits via `title`): the fold must also reach `id`, not stop after
    // the first field misses.
    let mut task = sample();
    task.id = "mod-001".to_owned();
    task.title = "Nothing To See".to_owned();
    let expr = |needle: &str| {
        format!(
            "lower(title).contains(\"{needle}\") or lower(id).contains(\"{needle}\") or lower(body).contains(\"{needle}\")"
        )
    };
    assert!(hit(&expr("mod-0"), &task));
    assert!(!hit(&expr("absent"), &task));
}

#[test]
fn stale_with_a_non_integer_literal_errors() {
    // A quoted non-number reaches the prelude's type check.
    let got = err("stale(\"soon\") and true", &sample());
    assert!(
        matches!(&got, FilterError::Call { problem, .. } if problem.contains("whole number")),
        "{got:?}"
    );
}

#[test]
fn unknown_function_errors() {
    let got = err("bogus() and true", &sample());
    assert!(
        matches!(&got, FilterError::Expr(diag) if diag.message == "unknown variable: bogus" && (diag.line, diag.column) == (1, 1)),
        "{got:?}"
    );
}

#[test]
fn numeric_field_falls_back_to_string_compare() {
    // A non-numeric literal cannot be parsed as a number, so the numeric field
    // is formatted and compared as text ("8" sorts before "eight").
    let task = sample(); // topo 8
    assert!(!hit("topo == \"eight\" and true", &task));
    assert!(hit("topo != \"eight\" and true", &task));
    // A numeric field the literal cannot parse orders as its text, which is
    // what `str()` spells natively.
    assert!(hit("str(topo) < \"eight\"", &task));
}

#[test]
fn in_view_with_an_empty_filter_matches_everything() {
    let cfg = parse_config("[views.all]\nfilter = ''\n").unwrap();
    let task = sample();
    assert!(
        Filter::parse("@all and true")
            .unwrap()
            .matches(&task, &cfg)
            .unwrap()
    );
}

#[test]
fn task_without_reviewed_or_status_date_is_stale() {
    // No date to measure against at all — treated as stale.
    let mut task = sample();
    task.reviewed = None;
    task.status = None;
    assert!(hit("stale(30) and true", &task));
}

#[test]
fn contains_reads_numeric_fields_and_rejects_missing_ones() {
    let task = sample(); // topo 8, start None
    assert!(hit("str(topo).contains(\"8\") and true", &task));
    assert!(!hit("str(topo).contains(\"9\") and true", &task));
    assert!(!hit(
        "start != none and str(start).contains(\"2026\")",
        &task
    ));
}

#[test]
fn path_field_contains_matches_nested_dir_not_flat_sibling() {
    // `sample()` is flat (tasks/add-auth.typ) — no "sub/" segment, so a
    // subdirectory task must match `path.contains("sub/")` and its flat
    // sibling must not.
    let mut nested = sample();
    nested.file = "tasks/sub/add-auth.typ".into();
    assert!(hit("path.contains(\"sub/\")", &nested));

    let flat = sample();
    assert!(!hit("path.contains(\"sub/\")", &flat));
}

#[test]
fn path_field_equality_matches_the_full_root_relative_path() {
    let task = sample(); // file: tasks/add-auth.typ
    assert!(hit("path == \"tasks/add-auth.typ\" and true", &task));
    assert!(!hit("path == \"tasks/other.typ\" and true", &task));
    assert!(hit("path != \"tasks/other.typ\" and true", &task));
}

/// `file` must fail loudly rather than silently. A reader who copies a path
/// out of the `file` column and writes `file` into a filter gets an empty
/// listing. A correct filter over an empty result set looks the same. The task
/// artifact spells that out
/// (`truth/tasks/2026-09/the-file-filter-field-and-the-file-column-name-different-paths.typ`).
/// It is simply not a filter field (`path` is), so it fails as any other
/// unknown field would, with no pointer back to the replacement.
#[test]
fn the_file_field_is_an_unknown_field() {
    let got = err("file == \"tasks/add-auth.typ\" and true", &sample());
    assert!(
        matches!(&got, FilterError::Expr(diag) if diag.message == "unknown variable: file" && (diag.line, diag.column) == (1, 1)),
        "{got:?}"
    );
}

#[test]
fn the_file_field_is_an_unknown_field_inside_contains() {
    let got = err("path.contains(file) and true", &sample());
    assert!(
        matches!(&got, FilterError::Expr(diag) if diag.message == "unknown variable: file" && diag.line == 1),
        "{got:?}"
    );
}

#[test]
fn depth_field_dispatches_as_a_number() {
    // depth is always numeric (a root task is 0), so it compares numerically and
    // its value walks the same dispatch as priority.
    let mut task = sample(); // depth 0
    assert!(hit("depth == 0", &task));
    assert!(hit("depth < 1", &task));
    assert!(!hit("depth >= 1", &task));
    task.depth = 3;
    assert!(hit("depth > 2", &task));
    assert!(hit("depth != 0", &task));
}

#[test]
fn names_term_covers_language_words_fields_and_config_names() {
    let config =
        parse_config("[views.triage]\nfilter = \"ready\"\n\n[dicts.verbs]\nvalues = [\"fix\"]\n")
            .unwrap();
    for word in ["ready", "stale", "start", "triage", "verbs", "done"] {
        assert!(Filter::names_term(word, &config), "{word}");
    }
    for word in ["k3x", "alpha", "@triage"] {
        assert!(!Filter::names_term(word, &config), "{word}");
    }
}

#[test]
fn an_unparsable_add_when_becomes_a_problem() {
    assert!(crate::filter::expr_problem_add(")", &Task::default(), &Config::default()).is_some());
}
