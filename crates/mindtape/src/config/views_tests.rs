#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use super::{ViewSpec, validate_views};

fn view(filter: &str) -> ViewSpec {
    ViewSpec {
        filter: filter.to_owned(),
        sort: Vec::new(),
        columns: Vec::new(),
        description: None,
    }
}

fn map(pairs: Vec<(&str, ViewSpec)>) -> BTreeMap<String, ViewSpec> {
    pairs
        .into_iter()
        .map(|(name, spec)| (name.to_owned(), spec))
        .collect()
}

#[test]
fn valid_views_pass() {
    let views = map(vec![
        ("broken", view("blocked and stale(30)")),
        (
            "summer",
            ViewSpec {
                filter: "\"summer\" in tags".to_owned(),
                sort: vec!["status:asc".to_owned(), "start:asc".to_owned()],
                columns: vec!["status".to_owned(), "title".to_owned()],
                description: Some("Summer push".to_owned()),
            },
        ),
    ]);
    assert!(validate_views(&views).is_empty());
}

#[test]
fn empty_filter_is_match_all_and_valid() {
    let views = map(vec![("all", view(""))]);
    assert!(validate_views(&views).is_empty());
}

#[test]
fn unknown_column_reported() {
    let views = map(vec![(
        "x",
        ViewSpec {
            columns: vec!["bogus".to_owned()],
            ..view("ready")
        },
    )]);
    let problems = validate_views(&views);
    assert!(
        problems.iter().any(|p| p.contains("unknown column")),
        "{problems:?}"
    );
}

#[test]
fn bad_sort_spec_reported() {
    let views = map(vec![(
        "x",
        ViewSpec {
            sort: vec!["nope:asc".to_owned()],
            ..view("ready")
        },
    )]);
    assert!(!validate_views(&views).is_empty());
}

#[test]
fn bad_filter_reported() {
    // Unbalanced parenthesis is a hard parse error.
    let views = map(vec![("x", view("(status"))]);
    let problems = validate_views(&views);
    assert!(
        problems.iter().any(|p| p.contains("x.filter")),
        "{problems:?}"
    );
}

#[test]
fn unknown_view_reference_reported() {
    let views = map(vec![("x", view("@ghost"))]);
    let problems = validate_views(&views);
    assert!(
        problems.iter().any(|p| p.contains("unknown view: 'ghost'")),
        "{problems:?}"
    );
}

#[test]
fn composition_reference_resolves() {
    let views = map(vec![("a", view("ready")), ("b", view("@a and topo > 5"))]);
    assert!(validate_views(&views).is_empty());
}

#[test]
fn self_cycle_reported() {
    let views = map(vec![("a", view("@a"))]);
    let problems = validate_views(&views);
    assert!(problems.iter().any(|p| p.contains("cycle")), "{problems:?}");
}

#[test]
fn mutual_cycle_reported() {
    let views = map(vec![("a", view("@b")), ("b", view("@a"))]);
    let problems = validate_views(&views);
    assert!(problems.iter().any(|p| p.contains("cycle")), "{problems:?}");
}

#[test]
fn cycle_exact_message_distinguishes_position_predicate() {
    // Guards against mutant: replace == with != in dfs .
    // That swap changes which slice of the DFS stack is extracted as the cycle
    // body. For a 2-node cycle a↔b the real code produces "a → b → a" while
    // the mutant produces "b → a" (first non-matching position).
    let views = map(vec![("a", view("@b")), ("b", view("@a"))]);
    let problems = validate_views(&views);
    let msg = problems.iter().find(|p| p.contains("cycle")).unwrap();
    assert_eq!(msg, "views: reference cycle: a -> b -> a");
}

#[test]
fn three_node_cycle_exact_message() {
    // Same mutant guard for longer cycles.
    let views = map(vec![
        ("a", view("@b")),
        ("b", view("@c")),
        ("c", view("@a")),
    ]);
    let problems = validate_views(&views);
    let msg = problems.iter().find(|p| p.contains("cycle")).unwrap();
    assert_eq!(msg, "views: reference cycle: a -> b -> c -> a");
}

/// A dependency's error reports once under the dependency, not again under
/// every view that references it.
#[test]
fn a_dependency_error_is_not_repeated_under_dependents() {
    let parse_failure = map(vec![("a", view("@bad")), ("bad", view("status =="))]);
    let problems = validate_views(&parse_failure);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems.first().unwrap().contains("views.bad.filter"),
        "{problems:?}"
    );

    let semantic_failure = map(vec![
        ("a", view("@bad")),
        ("bad", view("x-kind == \"bug\"")),
    ]);
    let problems = validate_views(&semantic_failure);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems.first().unwrap().contains("views.bad.filter"),
        "{problems:?}"
    );

    let cyclic = map(vec![
        ("a", view("@b")),
        ("b", view("@a")),
        ("c", view("@a")),
    ]);
    let problems = validate_views(&cyclic);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems.first().unwrap().contains("cycle"), "{problems:?}");
}

/// A view's `columns` takes the same vocabulary as `--columns`, so a named set
/// may hold a declared `x-` field
/// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`).
#[test]
fn a_view_accepts_a_declared_x_column() {
    let config = crate::parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n\
         [views.mine]\ncolumns = [\"title\", \"x-machine\"]\n",
    )
    .unwrap();
    assert!(config.validate().is_ok());
}

/// The refusal lists the field the project declared beside the built-ins.
#[test]
fn a_view_refusal_lists_the_declared_x_fields() {
    let config = crate::parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n\
         [views.mine]\ncolumns = [\"x-machin\"]\n",
    )
    .unwrap();
    let problem = config.validate().unwrap_err();
    assert!(
        problem
            .text
            .contains("views.mine.columns: unknown column: 'x-machin'"),
        "{problem}"
    );
    let unknown = problem.unknown.as_ref().unwrap();
    assert_eq!(unknown.nearest.as_deref(), Some("x-machine"));
}
