#![allow(clippy::unwrap_used)]

use crate::test_support::tempdir;
use std::collections::BTreeMap;

use super::{Filter, FilterError};
use crate::config::Config;
use crate::model::{Status, Task};
use crate::parse_config;
use crate::test_support::{noted_edge, set_kind};

pub(super) fn sample() -> Task {
    Task {
        id: "add-auth".to_owned(),
        file: "tasks/add-auth.typ".into(),
        title: "Add Auth".to_owned(),
        status: Some(Status {
            name: "wip".to_owned(),
            date: Some("2026-06-14".to_owned()),
            note: None,
        }),
        estimate: BTreeMap::from([("hours".to_owned(), 8.0)]),
        estimate_counts: BTreeMap::new(),
        links: vec![noted_edge("other.typ", "related", "context")],
        waits_on: vec![],
        answers: std::collections::BTreeMap::new(),
        tags: vec!["backend".to_owned()],
        derived_tags: Vec::new(),
        depth: 0,
        topo: 8,
        blocks: 0,
        children: 0,
        children_done: 0,
        start: None,
        reviewed: None,
        modified: None,
        recur: None,
        extras: BTreeMap::from([(
            "x-kind".to_owned(),
            typst_harvest::HVal::Str("feature".to_owned()),
        )]),
        derived: BTreeMap::new(),
        collector_problems: Vec::new(),
        shape_errors: Vec::new(),
        body: String::new(),
        markers: Vec::new(),
        spans: crate::model::task_spans::TaskCallSpans::default(),
    }
}

/// `sample` with no `links:` edges: a task nothing points from.
pub(super) fn edgeless() -> Task {
    let mut task = sample();
    task.links.clear();
    task
}

pub(super) fn hit(expr: &str, task: &Task) -> bool {
    let filter = Filter::parse(expr).unwrap();
    filter.matches(task, &Config::default()).unwrap()
}

#[test]
fn boolean_literals_are_conditions() {
    let task = sample();
    for (expr, expected) in [
        ("true", true),
        ("false", false),
        ("not false", true),
        ("false or not terminal", true),
    ] {
        assert_eq!(hit(expr, &task), expected, "{expr}");
    }
}

#[test]
fn equality_and_inequality() {
    let task = sample();
    assert!(hit("status.name == \"wip\"", &task));
    assert!(!hit("status.name == \"done\"", &task));
    assert!(hit("status.name != \"done\"", &task));
    assert!(hit("topo == 8", &task));
}

/// A legend with `wip` at position 1, so `status.index` has a position to
/// resolve (the sample task's `wip`).
fn legend() -> Config {
    parse_config(
        "[[tasks.status]]\nvalue = \"proposed\"\n[[tasks.status]]\nvalue = \"wip\"\n\
         [[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap()
}

fn hit_with(expr: &str, task: &Task, cfg: &Config) -> bool {
    Filter::parse(expr).unwrap().matches(task, cfg).unwrap()
}

/// [`Filter::parse`] then [`Filter::matches`] under `config`, the helper the
/// view tests and `contains_tests` share.
fn hit_views(expr: &str, task: &Task, config: &Config) -> bool {
    Filter::parse(expr).unwrap().matches(task, config).unwrap()
}

/// The error `expr` raises on `task` under the default config.
fn err(expr: &str, task: &Task) -> FilterError {
    Filter::parse(expr)
        .unwrap()
        .matches(task, &Config::default())
        .unwrap_err()
}

#[test]
fn status_properties_are_filterable() {
    let cfg = legend();
    let task = sample(); // wip, stamped 2026-06-14, no note
    assert!(hit_with("status.name == \"wip\"", &task, &cfg));
    assert!(!hit_with("status.name == \"done\"", &task, &cfg));
    assert!(hit_with(
        "status.date == datetime(year: 2026, month: 6, day: 14)",
        &task,
        &cfg
    ));
    assert!(hit_with(
        "status.date < datetime(year: 2026, month: 7, day: 1)",
        &task,
        &cfg
    ));
    assert!(!hit_with(
        "status.date > datetime(year: 2026, month: 7, day: 1)",
        &task,
        &cfg
    ));
    assert!(hit_with("status.index == 1", &task, &cfg));
    assert!(hit_with("status.index >= 1", &task, &cfg));
    assert!(!hit_with("status.index < 1", &task, &cfg));
    // Bare `status` keeps comparing the lifecycle name.
    assert!(hit_with("status.name == \"wip\"", &task, &cfg));
    // A part with no authored value follows the missing-field rule.
    assert!(hit_with("status.note != \"x\"", &task, &cfg));
    assert!(!hit_with("status.note == \"x\"", &task, &cfg));
}

#[test]
fn status_property_paths_reach_the_filter_helpers() {
    let cfg = legend();
    let mut task = sample();
    task.status.as_mut().unwrap().note = Some("waiting on review".to_owned());
    assert!(hit_with("has(status.note)", &task, &cfg));
    assert!(hit_with("contains(\"review\", status.note)", &task, &cfg));
    assert!(hit_with("matches(status.note, \"^wait\")", &task, &cfg));
    task.status.as_mut().unwrap().note = None;
    assert!(hit_with("miss(status.note)", &task, &cfg));
    assert!(!hit_with("has(status.note)", &task, &cfg));
}

#[test]
fn numeric_fields_compare_as_numbers() {
    let task = sample();
    assert!(hit("topo > 5", &task));
    assert!(!hit("topo < 8", &task));
    assert!(hit("topo >= 8", &task));
}

#[test]
fn date_string_comparison() {
    let mut task = sample();
    task.start = Some("2026-07-01".to_owned());
    assert!(hit("start < datetime(year: 2026, month: 8, day: 1)", &task));
    assert!(!hit(
        "start > datetime(year: 2026, month: 8, day: 1)",
        &task
    ));
}

/// A task's edges read two ways: one kind at a time, through `has_link`, and
/// as the whole list, through `len` and presence.
#[test]
fn the_edge_list_reads_by_kind_and_by_count() {
    let task = sample();
    for (expr, expected) in [
        ("has_link(\"related\")", true),
        ("has_link(\"depends-on\")", false),
        ("len(links) == 1", true),
        ("has(links)", true),
        ("miss(links)", false),
    ] {
        assert_eq!(hit(expr, &task), expected, "{expr}");
    }
    let bare = edgeless();
    for (expr, expected) in [
        ("len(links) == 0", true),
        ("has(links)", false),
        ("miss(links)", true),
    ] {
        assert_eq!(hit(expr, &bare), expected, "{expr}");
    }
}

#[test]
fn the_retired_underscore_link_names_are_unknown_fields() {
    // `has(depends_on)` etc. used to be sugar for `has_link("depends-on")`; a
    // caller now reaches for `has_link("kind")` instead, and the underscore
    // spelling fails as any other unknown field would.
    let mut task = sample();
    task.links = vec![crate::test_support::dep_edge("dep.typ")];
    let err = Filter::parse("has(depends_on)")
        .unwrap()
        .matches(&task, &Config::default())
        .unwrap_err();
    assert!(
        matches!(&err, super::FilterError::UnknownField(name) if name == "depends_on"),
        "{err:?}"
    );
}

#[test]
fn tag_and_text_functions() {
    let task = sample();
    assert!(hit("has_tag(\"backend\")", &task));
    assert!(!hit("has_tag(\"frontend\")", &task));
    assert!(hit("contains(\"auth\", title)", &task)); // case-insensitive
    assert!(hit("contains(\"AUTH\")", &task)); // default haystack
}

#[test]
fn boolean_combinators() {
    let task = sample();
    assert!(hit("topo >= 7 and status.name != \"done\"", &task));
    assert!(hit(
        "status.name == \"done\" or has_tag(\"backend\")",
        &task
    ));
    assert!(hit("not has(start)", &task));
}

#[test]
fn missing_field_inequality_is_true() {
    let mut task = sample();
    task.status = None;
    assert!(hit("status != \"done\"", &task));
    assert!(!hit("status == \"done\"", &task));
}

#[test]
fn unknown_field_errors() {
    let task = sample();
    let result = Filter::parse("bogus == \"x\"")
        .unwrap()
        .matches(&task, &Config::default());
    assert!(result.is_err());
}

#[test]
fn parse_error_surfaces_with_the_authors_line() {
    // A native syntax error is Typst's, reported when the source compiles, so
    // it carries the line the author wrote it on.
    let filter = Filter::parse("(status == none").unwrap();
    let err = filter.matches(&sample(), &Config::default()).unwrap_err();
    assert!(
        matches!(&err, FilterError::Expr(diag) if (diag.line, diag.column) == (1, 1)),
        "{err:?}"
    );
}

#[test]
fn empty_filter_matches_all() {
    let task = sample();
    assert!(hit("", &task));
    assert!(hit("   ", &task));
}

#[test]
fn reviewed_field_comparable() {
    let mut task = sample();
    task.reviewed = Some("2026-01-01".to_owned());
    assert!(hit(
        "reviewed < datetime(year: 2026, month: 6, day: 1)",
        &task
    ));
    assert!(!hit(
        "reviewed > datetime(year: 2026, month: 6, day: 1)",
        &task
    ));
    assert!(hit("has(reviewed)", &task));
    assert!(!hit("miss(reviewed)", &task));
}

#[test]
fn ready_and_blocked_predicates() {
    use crate::graph::ready::Readiness;

    let cfg = parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();

    let mut dep = sample();
    dep.id = "dep".to_owned();
    dep.file = "tasks/dep.typ".into();
    dep.status = Some(Status {
        name: "done".to_owned(),
        date: None,
        note: None,
    });

    let mut ready = sample();
    ready.id = "r".to_owned();
    ready.file = "tasks/r.typ".into();
    ready.links = vec![crate::test_support::dep_edge("dep.typ")]; // terminal dep -> ready

    let mut blocked = sample();
    blocked.id = "b".to_owned();
    blocked.file = "tasks/b.typ".into();
    blocked.links = vec![crate::test_support::dep_edge("missing.typ")]; // dangling -> blocked

    let tasks = vec![dep.clone(), ready.clone(), blocked.clone()];
    let readiness = Readiness::compute(&tasks, &cfg);
    let hit = |expr: &str, task: &Task| {
        Filter::parse(expr)
            .unwrap()
            .matches_with(task, &cfg, &readiness)
            .unwrap()
    };

    // The bare predicate is the native spelling; the old call form stays
    // covered by the differential and dispatcher tests.
    assert!(hit("ready", &ready));
    assert!(!hit("ready", &blocked));
    assert!(hit("blocked", &blocked));
    assert!(!hit("blocked", &ready));
    // Terminal task is neither.
    assert!(!hit("ready", &dep));
    assert!(!hit("blocked", &dep));
    // Composes with other predicates (sample topo is 8).
    assert!(hit("ready and topo >= 7", &ready));
    assert!(hit("not ready", &blocked));
}

#[test]
fn terminal_predicate() {
    let cfg = parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();

    let mut done = sample();
    done.status = Some(Status {
        name: "done".to_owned(),
        date: None,
        note: None,
    });
    let wip = sample(); // status "wip" — not terminal

    let hit = |expr: &str, task: &Task| Filter::parse(expr).unwrap().matches(task, &cfg).unwrap();

    // The bare predicate is the native spelling; the old call form stays
    // covered by the differential and dispatcher tests.
    assert!(hit("terminal", &done));
    assert!(!hit("terminal", &wip));
    assert!(hit("not terminal", &wip));
    // Composes with comparisons.
    assert!(hit("terminal and topo >= 7", &done));
}

#[test]
fn now_in_comparison() {
    // Use fixed dates far in the past / future so the test never flips.
    let mut past = sample();
    past.start = Some("2020-01-01".to_owned());

    let mut future = sample();
    future.start = Some("2099-12-31".to_owned());

    // A date field compares with `date(now())`; `now()` itself is an instant.
    assert!(hit("start <= date(now()) and true", &past));
    assert!(!hit("start <= date(now()) and true", &future));

    // now() also works with other comparison operators.
    assert!(hit("start < date(now()) and true", &past));
    assert!(hit("start != now()", &future));

    // Intended default-filter shape: no-start tasks are always shown.
    assert!(hit("miss(start) or start <= date(now())", &past));
    assert!(!hit("miss(start) or start <= date(now())", &future));
    assert!(hit("miss(start) or start <= date(now())", &sample())); // start is None
}

// --- Boundary regression tests ---

/// `compare` implements the missing-field comparison rule, and
/// `[[tasks.limits]]` rests on it: an absent field is unequal to every literal
/// and orders against none. `x-kind != "umbrella"` must count a task carrying
/// no `x-kind`, so an `x-kind == "x"` / `x-kind != "x"` limit pair covers the
/// whole set.
#[test]
fn missing_field_is_unequal_to_every_literal() {
    let mut task = sample();
    set_kind(&mut task, None);
    let kind = crate::parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    assert!(hit_with("x-kind != \"umbrella\"", &task, &kind));
    assert!(!hit_with("x-kind == \"umbrella\"", &task, &kind));
    for op in ["<", ">", "<=", ">="] {
        let expr = format!("x-kind != none and x-kind {op} \"umbrella\"");
        assert!(!hit_with(&expr, &task, &kind), "{expr}");
    }
    // Field-agnostic: the same holds for every optional field, string or
    // numeric (a missing `progress` is `Missing`, not zero).
    task.start = None;
    task.status = None;
    task.children = 0;
    assert!(hit("start != \"2026-01-01\"", &task));
    assert!(hit("status != \"wip\"", &task));
    assert!(hit("progress != 1", &task));
    assert!(!hit("progress != none and progress >= 0", &task));
}

// The rare arms of the `function` dispatcher live in a child module so they
// share `sample()` / `hit()` without duplicating them (and keep this file
// under the linecop limit).
#[path = "dispatch_tests.rs"]
mod dispatch;

// `contains()`'s unified needle-first grammar (default haystack, explicit
// fields, the retired `search()` / field-first orders) likewise.
#[path = "contains_tests.rs"]
mod contains;

// Presence (`has`/`miss`), staleness (`stale`), and the `contains()`
// default-haystack fold — the tests for what moved into `filter::predicates`
// (file-size gate) — likewise.
#[path = "predicates_tests.rs"]
mod predicates;

// `starts_with()`'s required needle-then-field grammar and its shared field
// reader likewise.
#[path = "prefix_tests.rs"]
mod prefix;

// Reading `path`/`dir` and the shared `path_dependent_fields` list likewise.
#[path = "paths_tests.rs"]
mod paths;

// `in_view()`/`@name` predicate evaluation, the `view_refs` collector, and
// the cyclic view guard likewise.
#[path = "in_view_tests.rs"]
mod in_view;

// Reading an `x-<ns>` extension slot's value likewise.
#[path = "extras_tests.rs"]
mod extras;

// A declared scalar slot's order, split out for the line cap.
#[path = "extras_sort_tests.rs"]
mod extras_sort;

// The Typst-native dialect: the record, the set, views and its diagnostics.
#[path = "native_filter_tests.rs"]
mod native_filter;

// Its introspection, `exists`, span placement and computed-call refusals.
#[path = "native_filter_intro_tests.rs"]
mod native_filter_intro;

#[test]
fn a_rule_reading_changed_loads_outside_a_repository() {
    let dir = tempdir();
    let mut config = parse_config(
        "[tasks.estimate]\nunits = [\"files\"]\n\n\
         [[tasks.rules]]\nname = \"budget\"\nassert = 'changed(\"worktree\") <= estimate.files'\n",
    )
    .unwrap();
    config.git.set_root(dir.path());
    config.validate().unwrap();
}

#[test]
fn reads_set_for_a_count_call_or_a_set_field_only() {
    let reads = |expr: &str| Filter::parse(expr).unwrap().reads_set();
    assert!(reads("count(t => t.status != none) <= 4"));
    assert!(reads("title == \"x\" and topo > 1"));
    for field in ["ready", "blocked", "blocks", "children", "progress"] {
        assert!(reads(&format!("{field} == 1")), "{field}");
    }
    assert!(reads("ready()"), "the call form of a set predicate");
    assert!(reads("!blocked()"), "the negated call form");
    assert!(!reads("x-kind != \"fix\" and title == \"x\""));
    assert!(!reads(""));
}

#[test]
fn reads_set_in_survives_a_view_cycle() {
    let config =
        crate::parse_config("[views.a]\nfilter = '@b'\n[views.b]\nfilter = '@a'\n").unwrap();
    assert!(!Filter::parse("@a").unwrap().reads_set_in(&config));
}
