//! The Typst-native engine, exercised through the public `Filter` API: bare
//! fields, `and`/`or`/`not`, `none`, real booleans, the record and the set,
//! views, `old`, and the diagnostics with the author's own line and column.
//!
//! Every source parses as Typst. A test writes `and true` where the rest of
//! the expression has none. The marker is a real part of the expression, not
//! a toggle.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::sample;
use crate::config::Config;
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::{Status, Task};
use crate::parse_config;

/// `expr` parsed, or the panic the parser raises on a syntax error.
pub(super) fn parsed(expr: &str) -> Filter {
    Filter::parse(expr).unwrap()
}

/// Whether `expr` matches the sample under the default config.
fn holds(expr: &str) -> bool {
    parsed(expr).matches(&sample(), &Config::default()).unwrap()
}

/// Whether `expr` matches `task` under `config`.
fn matched(expr: &str, task: &Task, config: &Config) -> bool {
    parsed(expr).matches(task, config).unwrap()
}

/// The error `expr` raises against the sample under the default config.
pub(super) fn failed(expr: &str) -> FilterError {
    parsed(expr)
        .matches(&sample(), &Config::default())
        .unwrap_err()
}

/// The error `expr` raises against `task` under `config`.
pub(super) fn failed_with(expr: &str, task: &Task, config: &Config) -> FilterError {
    parsed(expr).matches(task, config).unwrap_err()
}

/// The message and place of an expression diagnostic. Any other error panics
/// and names itself.
pub(super) fn expr_error(err: FilterError) -> (String, (usize, usize)) {
    match err {
        FilterError::Expr(err) => (err.message, (err.line, err.column)),
        other => panic!("expected a Typst diagnostic, got {other:?}"),
    }
}

/// `err` is the language's own refusal naming `fragment`.
pub(super) fn assert_call(err: &FilterError, fragment: &str) {
    assert!(
        matches!(err, FilterError::Call { problem, .. } if problem.contains(fragment)),
        "{err:?}"
    );
}

/// The filter reads `name`.
pub(super) fn assert_name(filter: &Filter, name: &str) {
    assert!(
        filter.names().contains(name),
        "{name}: {:?}",
        filter.names()
    );
}

/// The filter calls `name`.
pub(super) fn assert_call_name(filter: &Filter, name: &str) {
    assert!(
        filter.calls().contains(name),
        "{name}: {:?}",
        filter.calls()
    );
}

/// The error `filter.check_statuses` raises under `legend`.
pub(super) fn status_error(filter: &Filter, legend: &crate::config::Legend) -> FilterError {
    filter.check_statuses(legend).unwrap_err()
}

/// The error `filter.check_declared` raises under `config`.
pub(super) fn declared_error(filter: &Filter, config: &Config) -> FilterError {
    filter.check_declared(config).unwrap_err()
}

/// Whether `expr` matches the first task, with `tasks` answering the set
/// predicates.
fn holds_in(expr: &str, tasks: &[Task], config: &Config) -> bool {
    let Some(first) = tasks.first() else {
        panic!("expected at least one task");
    };
    let readiness = Readiness::compute(tasks, config);
    parsed(expr)
        .matches_with(first, config, &readiness)
        .unwrap()
}

/// A config whose view `name` answers `filter`.
pub(super) fn view_config(name: &str, filter: &str) -> Config {
    parse_config(&format!("[views.{name}]\nfilter = '{filter}'\n")).unwrap()
}

/// Whether `expr` matches the sample under a config written as `views`.
pub(super) fn view_match(views: &str, expr: &str) -> bool {
    matched(expr, &sample(), &parse_config(views).unwrap())
}

fn done() -> Task {
    let mut task = sample();
    task.id = "done-task".to_owned();
    task.file = "tasks/done-task.typ".into();
    task.status = Some(Status {
        name: "done".to_owned(),
        date: None,
        note: None,
    });
    task
}

#[test]
fn a_bare_field_reads_the_record() {
    assert!(holds("topo >= 7 and topo < 10"));
    assert!(!holds("topo > 8 or topo == 7"));
    assert!(holds("topo == 8 and title == \"Add Auth\""));
}

#[test]
fn and_or_not_follow_typst_precedence() {
    assert!(holds("false and true or true"), "and binds first");
    assert!(holds("true or false and false"), "and binds first");
    assert!(!holds("not true and true"), "not binds first");
    assert!(holds("not (true and false)"));
    assert!(holds("not false"));
}

#[test]
fn a_missing_field_compares_with_none() {
    assert!(holds("start == none"));
    assert!(!holds("start != none"));
    assert!(!holds("status == none"));
    let mut missing = sample();
    missing.status = None;
    assert!(matched("status == none", &missing, &Config::default()));
    assert!(!matched("status != none", &missing, &Config::default()));
}

#[test]
fn a_boolean_field_reads_a_real_boolean() {
    let config = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    let mut task = sample();
    task.extras
        .insert("x-approved".to_owned(), HVal::Bool(true));
    assert!(matched(
        "x-approved == true and not (x-approved == false)",
        &task,
        &config
    ));
    assert!(!matched(
        "x-approved == false or x-approved == true and false",
        &task,
        &config
    ));
}

#[test]
fn task_and_tasks_read_the_record_and_the_set() {
    let config = Config::default();
    let tasks = [sample(), done()];
    for expr in [
        "task.status.name == \"wip\"",
        "task.topo == 8 and tasks.len() == 2",
        "tasks.filter(t => t.status != none and t.status.name == \"wip\").len() == 1",
        "tasks.any(t => t.status != none and t.status.name == \"done\")",
    ] {
        assert!(holds_in(expr, &tasks, &config), "{expr}");
    }
}

#[test]
fn views_resolve_through_the_config() {
    let config = view_config("v", "status.name == \"wip\" and not terminal");
    for expr in [
        "in_view(\"v\") and not terminal",
        "@v and not terminal",
        "@v",
        "in_view(\"v\") and true",
    ] {
        assert!(matched(expr, &sample(), &config), "{expr}");
    }
}

#[test]
fn an_empty_view_matches_a_native_source_too() {
    assert!(view_match("[views.all]\nfilter = ''\n", "@all and true"));
}

#[test]
fn a_native_view_reaches_an_old_view() {
    assert!(view_match(
        "[views.a]\nfilter = 'in_view(\"b\") and not terminal'\n[views.b]\nfilter = 'status.name == \"wip\"'\n",
        "@a and true"
    ));
}

#[test]
fn native_dynamic_calls_precompute_their_literals() {
    let task = sample();
    let config = Config::default();
    assert!(
        crate::filter::expr_problem("changed(\"worktree\") >= 0 and true", &task, &config)
            .is_none()
    );
    assert!(
        crate::filter::expr_problem("touches(\"src/lib.rs\") == false and true", &task, &config)
            .is_none()
    );
    let err = failed_with("changed(states) >= 0 and true", &task, &config);
    assert!(err.to_string().contains("quoted strings"), "{err}");
}

#[test]
fn native_count_paths_reads_a_derived_path_list() {
    let config = parse_config(
        "[[tasks.collectors]]\nname = \"changes\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = { type = \"array\", items = \"path\" }\n[dicts.source]\ncase = \"exact\"\nvalues = [\"src/**\"]\n",
    )
    .unwrap();
    let mut task = sample();
    task.derived.insert(
        "changes".to_owned(),
        HVal::Array(vec![
            HVal::Str("src/a.rs".to_owned()),
            HVal::Str("docs/b.md".to_owned()),
            HVal::Str("src/../src/c.rs".to_owned()),
        ]),
    );
    assert!(matched(
        "count_paths(derived.changes, \"@source\") == 2 and true",
        &task,
        &config
    ));
    let mut scalar = sample();
    scalar
        .derived
        .insert("changes".to_owned(), HVal::Str("src/a.rs".to_owned()));
    assert!(matched(
        "count_paths(derived.changes, \"@source\") == 0 and true",
        &scalar,
        &config
    ));
}

#[test]
fn a_view_cycle_is_refused_before_a_task_runs() {
    let config =
        crate::parse_config("[views.a]\nfilter = '@b'\n[views.b]\nfilter = '@a'\n").unwrap();
    let err = failed_with("in_view(\"a\") and true", &sample(), &config);
    assert!(err.to_string().contains("cycle"), "{err}");
}

/// The declared `x-goals` record and a task carrying `product.effect =\n/// "helps"`, shared by the leaf-read and diagnostic tests.
fn goals() -> (Config, Task) {
    let config = parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n",
    )
    .unwrap();
    let mut task = sample();
    task.extras.insert(
        "x-goals".to_owned(),
        HVal::Dict(BTreeMap::from([(
            "product".to_owned(),
            HVal::Dict(BTreeMap::from([(
                "effect".to_owned(),
                HVal::Str("helps".to_owned()),
            )])),
        )])),
    );
    (config, task)
}

#[test]
fn a_misspelled_native_name_carries_its_line_and_column() {
    let (message, place) = expr_error(failed("(status.name == \"wip\"\nand stauts == none)"));
    assert_eq!(message, "unknown variable: stauts");
    assert_eq!(place, (2, 5));
}

/// An `x-<ns>` path becomes a call before the query compiles. The diagnostic
/// still reports the author's own line and column, past the longer spelling.
#[test]
fn an_extra_path_rewrite_keeps_the_authors_line_and_column() {
    let (config, task) = goals();
    let filter =
        Filter::parse("(x-goals.product.effect == \"helps\"\nand stauts == none)").unwrap();
    let err = filter.matches(&task, &config).unwrap_err();
    let (message, place) = expr_error(err);
    assert_eq!(message, "unknown variable: stauts");
    assert_eq!(place, (2, 5));
}

#[test]
fn an_undeclared_x_field_is_refused_in_native_source() {
    let err = failed("x-machine == none and true");
    assert!(
        matches!(
            &err,
            FilterError::UndeclaredXField { name, root }
                if name == "x-machine" && root == "x-machine"
        ),
        "{err:?}"
    );
}

#[test]
fn a_declared_kebab_extra_reads_its_value() {
    let config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    assert!(matched(
        "x-kind != none and x-kind == \"feature\"",
        &sample(),
        &config
    ));
}

#[test]
fn a_dotted_record_path_reads_a_leaf() {
    let (config, task) = goals();
    assert!(matched(
        "x-goals.product.effect == \"helps\" and true",
        &task,
        &config
    ));
    assert!(matched("x-goals.product != none and true", &task, &config));
    assert!(!matched(
        "x-goals.product != none and true",
        &sample(),
        &config
    ));
    assert!(matched(
        "x-goals.at(\"product\", default: (:)).at(\"effect\", default: none) == \"helps\"",
        &task,
        &config
    ));
    assert!(matched(
        "x-goals.at(\"process\", default: none) == none",
        &task,
        &config
    ));
}

#[test]
fn tags_read_through_the_record_tags() {
    assert!(holds("\"backend\" in tags and not (\"frontend\" in tags)"));
    assert!(holds("\"backend\" in tags and true"));
    assert!(holds("tags.contains(\"backend\") and true"));
}

#[test]
fn set_queries_range_over_the_loaded_set() {
    let config = Config::default();
    let tasks = [sample(), done()];
    for expr in [
        "tasks.filter(t => t.status != none and t.status.name == \"wip\").len() == 1 and true",
        "tasks.filter(t => t.tags.contains(\"backend\")).len() == 2 and true",
    ] {
        assert!(holds_in(expr, &tasks, &config), "{expr}");
    }
}

#[test]
fn old_reads_the_draft_on_a_native_source() {
    let task = sample();
    let filter = parsed("old(\"title\") != none and old(\"title\") == \"Add Auth\"");
    assert!(
        filter
            .matches_add(&task, &task, &Config::default(), &Readiness::empty())
            .unwrap()
    );
    let err = filter.matches(&task, &Config::default()).unwrap_err();
    assert!(err.to_string().contains("old() reads the draft"), "{err}");
}

#[test]
fn a_native_syntax_error_carries_its_line_and_column() {
    let Err(FilterError::Expr(err)) = Filter::parse("(status == none") else {
        panic!("a syntax error parsed");
    };
    assert_eq!((err.line, err.column), (1, 1));
}

#[test]
fn a_native_type_mismatch_carries_its_line_and_column() {
    let (message, place) = expr_error(failed("topo < \"eight\" and true"));
    assert!(message.contains("cannot compare"), "{message}");
    assert_eq!(place, (1, 1));
}

#[test]
fn the_native_words_compile_and_answer() {
    for expr in [
        "lower(title).contains(\"auth\") and true",
        "lower(title).contains(\"auth\") or lower(id).contains(\"auth\") or lower(body).contains(\"auth\")",
        "title.contains(regex(\"^Add\")) and true",
        "title.split().first(default: \"\").trim(regex(\"[^\\\\p{L}\\\\p{N}]\")) == \"Add\" and true",
        "links.len() == 1 and true",
        "links.any(l => l.kind == \"related\") and true",
        "\"backend\" in tags and true",
        "tags.join(\" \").contains(regex(\"^backend$\")) and true",
        "tags.join(\" \").split().first(default: \"\") == \"backend\" and true",
        "links.len() > 0 and start == none",
        "stale(30) and true",
        "now() != none and true",
        "ago(\"1 day\") != none and true",
        "date(now()) != none and true",
    ] {
        assert!(holds(expr), "{expr}");
    }
}

#[test]
fn a_native_view_reaches_a_native_view() {
    assert!(view_match(
        "[views.a]\nfilter = 'in_view(\"b\") and not terminal'\n[views.b]\nfilter = 'status.name == \"wip\" and true'\n",
        "@a and true"
    ));
}

#[test]
fn status_is_the_record_and_status_name_is_the_lifecycle_name() {
    assert!(holds("status.name == \"wip\" and true"));
    assert!(
        !holds("status == \"wip\" and true"),
        "the record is not its name"
    );
    assert!(holds("status != none and status.name != none"));
}

#[test]
fn a_missing_status_refuses_a_dotted_read_rather_than_answering_false() {
    let mut missing = sample();
    missing.status = None;
    let err = failed_with(
        "status.name == \"wip\" and true",
        &missing,
        &Config::default(),
    );
    assert!(matches!(err, FilterError::Expr(_)), "{err:?}");
}

#[test]
fn native_in_regex_len_and_datetime_read_as_typst() {
    for expr in [
        "topo in (7, 8) and true",
        "title.match(regex(\"^Add\")) != none and true",
        "tags.len() == 1 and true",
        "status.date == datetime(year: 2026, month: 6, day: 14) and true",
        "status.date < datetime(year: 2027, month: 1, day: 1) and true",
        "date(status.date) == status.date and true",
    ] {
        assert!(holds(expr), "{expr}");
    }
}

#[test]
fn native_terminal_reads_the_configured_status() {
    let legend = parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();
    assert!(matched("not terminal and true", &sample(), &legend));
    assert!(matched("terminal and true", &done(), &legend));
}

#[test]
fn a_native_status_typo_still_fails_the_legend() {
    let legend = parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();
    let err = failed_with("status.name == \"typo\" and true", &sample(), &legend);
    assert!(
        matches!(&err, FilterError::UnknownStatus { value, .. } if value == "typo"),
        "{err:?}"
    );
}
