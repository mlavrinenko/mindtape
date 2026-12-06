//! The `formula` collector: an evalexpr expression over one record field's
//! leaves, the problems it reports, and the pack that carries it.
//!
//! `truth/tasks/2026-12/let-a-collector-score-a-record.typ`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::layers::load_config_layered_from;
use crate::model::Task;
use crate::test_support::{FORMULA_PACK, home_and_project, write_file};
use crate::validate::{ViolationKind, validate};

/// A task carrying `x-priority` with `impact`, `confidence` and `ease`.
fn scored(impact: i64, confidence: f64, ease: i64) -> Task {
    let mut task = Task {
        id: "t".to_owned(),
        ..Task::default()
    };
    task.extras.insert(
        "x-priority".to_owned(),
        HVal::Dict(BTreeMap::from([
            ("impact".to_owned(), HVal::Int(impact)),
            ("confidence".to_owned(), HVal::Float(confidence)),
            ("ease".to_owned(), HVal::Int(ease)),
        ])),
    );
    task
}

/// `task` with `name` added to its `x-priority` record.
fn with_leaf(mut task: Task, name: &str, value: HVal) -> Task {
    let Some(HVal::Dict(leaves)) = task.extras.get_mut("x-priority") else {
        panic!("the task carries no x-priority record");
    };
    leaves.insert(name.to_owned(), value);
    task
}

/// `task` with `name` removed from its `x-priority` record.
fn without_leaf(mut task: Task, name: &str) -> Task {
    let Some(HVal::Dict(leaves)) = task.extras.get_mut("x-priority") else {
        panic!("the task carries no x-priority record");
    };
    leaves.remove(name);
    task
}

/// `config` with its collector's `returns` replaced by `atom`.
fn with_returns(mut config: Config, atom: crate::config::Atom) -> Config {
    config.tasks.collectors[0].returns = crate::config::Shape::atom(atom);
    config
}

/// `config` with its collector's expression and `returns` both replaced.
fn with_query(config: Config, formula: &str, atom: crate::config::Atom) -> Config {
    with_returns(with_formula(config, formula), atom)
}

/// The one problem a config declaring `query` reports at load. The config
/// declares the record `x-priority`, so only the query's own problem shows.
fn query_refusal(query: &str) -> String {
    let text = format!(
        "[tasks.fields.x-priority]\ntype = {{ type = \"object\", properties = {{ impact = \"integer\" }} }}\n\n\
         [[tasks.collectors]]\nname = \"priority\"\nquery = {query}\nreturns = \"integer\"\n"
    );
    crate::config::parse_config(&text)
        .unwrap()
        .validate()
        .unwrap_err()
        .text
}

/// The one `Collector` violation `config` reports for `task`.
fn collector_violation(config: &Config, task: Task) -> crate::validate::Violation {
    let mut tasks = vec![task];
    crate::collect::annotate(&mut tasks, config);
    validate(&tasks, config)
        .into_iter()
        .find(|violation| violation.kind == ViolationKind::Collector)
        .unwrap()
}

/// `config` with its collector's expression replaced by `formula`.
fn with_formula(mut config: Config, formula: &str) -> Config {
    config.tasks.collectors[0].query =
        crate::config::CollectorQuery::Formula(crate::config::FormulaQuery {
            formula: formula.to_owned(),
            field: "x-priority".to_owned(),
        });
    config
}

/// `task` annotated against `config`, with no assertion on the result.
fn annotated_raw(config: &Config, task: Task) -> Task {
    let mut tasks = vec![task];
    crate::collect::annotate(&mut tasks, config);
    tasks.pop().unwrap()
}

/// The one task `config` annotates, asserting no collector reported a problem.
fn annotated(config: &Config, task: Task) -> Task {
    let task = annotated_raw(config, task);
    assert!(
        task.collector_problems.is_empty(),
        "{:?}",
        task.collector_problems
    );
    task
}

/// The one problem `formula` gives for a task scoring `impact`, `confidence`
/// and `ease`.
fn problem_of(formula: &str, impact: i64, confidence: f64, ease: i64) -> String {
    problem(
        &with_formula(config(), formula),
        scored(impact, confidence, ease),
    )
}

/// The one problem `config` reports for `task`, at `derived.<name>`.
fn problem(config: &Config, task: Task) -> String {
    let task = annotated_raw(config, task);
    assert!(!task.derived.contains_key("priority"), "{:?}", task.derived);
    let problem = task.collector_problems[0].text.clone();
    assert!(problem.starts_with("derived.priority: "), "{problem}");
    problem
}

/// The config `FORMULA_PACK` parses to, with no project around it.
fn config() -> Config {
    crate::config::parse_config(FORMULA_PACK).unwrap()
}

#[test]
fn a_formula_scores_a_record_from_its_leaves() {
    let task = annotated(&config(), scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"], HVal::Int(6));
}

/// An integral result of an integer `returns` is an `HVal::Int`, so `--json`
/// and CSV read `6` rather than `6.0`.
#[test]
fn an_integral_result_of_an_integer_returns_is_an_int() {
    let task = annotated(&config(), scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"].as_i64(), Some(6));
}

/// A `number` `returns` keeps the fraction, and a whole one stays a float.
#[test]
fn a_number_returns_keeps_the_fraction() {
    let config = with_query(
        config(),
        "impact * confidence * ease * 0.09",
        crate::config::Atom::Number,
    );
    let fractional = annotated(&config, scored(1, 0.5, 1));
    assert_eq!(fractional.derived["priority"], HVal::Float(0.045));
    let whole = annotated(&config, scored(10, 1.0, 10));
    assert_eq!(whole.derived["priority"], HVal::Float(9.0));
}

/// A boolean leaf and a text leaf bind as variables, and a text result
/// publishes as text.
#[test]
fn a_boolean_and_a_text_leaf_bind_as_variables() {
    let config = with_query(
        config(),
        "if(flag, label, \"none\")",
        crate::config::Atom::String,
    );
    let task = with_leaf(
        with_leaf(scored(10, 0.9, 8), "flag", HVal::Bool(true)),
        "label",
        HVal::Str("yes".to_owned()),
    );
    assert_eq!(
        annotated(&config, task).derived["priority"],
        HVal::Str("yes".to_owned())
    );
}

/// A boolean result publishes as a boolean.
#[test]
fn a_boolean_result_publishes_as_a_boolean() {
    let config = with_query(config(), "impact > ease", crate::config::Atom::Bool);
    let task = annotated(&config, scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"], HVal::Bool(true));
}

/// An integer result publishes as an integer.
#[test]
fn an_integer_result_publishes_as_an_integer() {
    let config = with_formula(config(), "impact * ease");
    let task = annotated(&config, scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"], HVal::Int(80));
}

/// A fractional result of an integer `returns` is a problem, not a truncation.
#[test]
fn a_fractional_result_of_an_integer_returns_is_a_collector_problem() {
    let problem = problem_of("impact * confidence", 3, 0.5, 8);
    assert!(
        problem.contains("returned 1.5; expected { type = \"integer\""),
        "{problem}"
    );
}

/// A tuple result is a problem: a collector publishes one value.
#[test]
fn a_tuple_result_is_a_collector_problem() {
    let problem = problem_of("(impact, ease)", 10, 0.9, 8);
    assert!(problem.contains("publishes one value"), "{problem}");
}

/// A leaf the formula never reads is not a variable, so a record may carry a
/// sub-record or a list beside the numbers a formula scores.
#[test]
fn a_leaf_the_formula_never_reads_does_not_fail_the_collector() {
    let task = with_leaf(
        scored(10, 0.9, 8),
        "meta",
        HVal::Dict(BTreeMap::from([("a".to_owned(), HVal::Int(1))])),
    );
    let task = with_leaf(task, "tags", HVal::Array(vec![HVal::Str("x".to_owned())]));
    assert_eq!(annotated(&config(), task).derived["priority"], HVal::Int(6));
}

/// A task the `when` excludes carries no field, and no problem either.
#[test]
fn a_gated_task_carries_no_field() {
    let mut config = config();
    config.tasks.collectors[0].when = Some("false".to_owned());
    let task = annotated_raw(&config, scored(10, 0.9, 8));
    assert!(!task.derived.contains_key("priority"));
    assert!(task.collector_problems.is_empty());
}

#[test]
fn a_missing_record_is_a_collector_problem() {
    let problem = problem(&config(), Task::default());
    assert!(problem.contains("no `x-priority` record"), "{problem}");
}

#[test]
fn a_field_that_is_not_a_record_is_a_collector_problem() {
    let mut task = Task::default();
    task.extras.insert("x-priority".to_owned(), HVal::Int(3));
    let problem = problem(&config(), task);
    assert!(
        problem.contains("and a formula reads a record"),
        "{problem}"
    );
}

#[test]
fn a_nested_leaf_the_formula_reads_is_a_collector_problem_naming_the_key() {
    let config = with_formula(config(), "impact + notes");
    let task = with_leaf(
        scored(10, 0.9, 8),
        "notes",
        HVal::Array(vec![HVal::Str("x".to_owned())]),
    );
    let problem = problem(&config, task);
    assert!(problem.contains("`notes` is"), "{problem}");
    assert!(problem.contains("a number, a boolean or text"), "{problem}");
}

/// A variable the record does not carry is a problem that states the key, not
/// the "not bound to anything by context" text evalexpr writes.
#[test]
fn a_missing_leaf_is_a_collector_problem_naming_the_key() {
    let problem = problem(&config(), without_leaf(scored(10, 0.9, 8), "ease"));
    assert!(
        problem.contains("`x-priority` has no `ease` key"),
        "{problem}"
    );
}

#[test]
fn a_result_the_returns_type_refuses_is_a_collector_problem() {
    let config = with_returns(config(), crate::config::Atom::Bool);
    let problem = problem(&config, scored(10, 0.9, 8));
    assert!(
        problem.contains("returned 6.0; expected \"boolean\""),
        "{problem}"
    );
}

/// The problem reaches `mt check` as a fatal `Collector` violation at
/// `derived.priority`.
#[test]
fn a_formula_problem_is_a_collector_violation() {
    let violation = collector_violation(&config(), Task::default());
    assert_eq!(violation.field, "derived.priority");
    assert!(violation.is_fatal());
}

/// A formula that does not parse is one config error about the collector, not
/// one problem per task.
#[test]
fn a_formula_that_does_not_parse_is_a_config_error() {
    let problem = query_refusal(r#"{ formula = "round(impact *", field = "x-priority" }"#);
    assert!(
        problem.starts_with("tasks.collectors[0].query.formula: "),
        "{problem}"
    );
}

/// A `field` with no name is a config error about the collector.
#[test]
fn an_empty_field_is_a_config_error() {
    assert_eq!(
        query_refusal(r#"{ formula = "impact", field = " " }"#),
        "tasks.collectors[0].query.field: must name a record field"
    );
}

/// A `field` naming a record leaf reads the same dotted name a filter, a sort
/// and a column carry, so its root must appear in `[tasks.fields]`.
#[test]
fn a_formula_field_under_an_undeclared_root_is_refused() {
    assert_eq!(
        query_refusal(r#"{ formula = "impact", field = "x-undeclared" }"#),
        "tasks.collectors[0].query.field: undeclared x-field: x-undeclared; \
         declare it in [tasks.fields.x-undeclared]"
    );
}

/// A formula reads a record, so config load refuses a canonical field rather
/// than failing on every task.
#[test]
fn a_canonical_field_is_refused() {
    assert_eq!(
        query_refusal(r#"{ formula = "title", field = "body" }"#),
        "tasks.collectors[0].query.field: body is not an x-field; a formula reads a record, so \
         name one declared in [tasks.fields]"
    );
}

/// A formula is an expression, so an assignment is a config error rather than
/// a per-task one.
#[test]
fn an_assignment_is_a_config_error() {
    assert_eq!(
        query_refusal(
            r#"{ formula = "score = impact * confidence; score", field = "x-priority" }"#
        ),
        "tasks.collectors[0].query.formula: assigns `score`; a formula is an expression, not a \
         statement"
    );
}

/// The resolved view carries the kind, the expression and the record it reads.
#[test]
fn the_resolved_view_names_the_formula_and_its_record() {
    let derived = crate::active_derived(&config());
    assert_eq!(derived[0].kind, "formula");
    assert_eq!(
        derived[0].detail.as_deref(),
        Some("`round(impact * confidence * ease * 0.09)` over `x-priority`")
    );
}

/// The query writes back as the table it read. The resolved view keeps it.
#[test]
fn a_formula_query_writes_back_as_its_table() {
    let text = toml::to_string(&config().tasks.collectors[0].query).unwrap();
    assert!(text.contains("formula = "), "{text}");
    assert!(text.contains("field = \"x-priority\""), "{text}");
}

/// A formula that does not parse publishes nothing when the config never went
/// through the load check, as a config built in code does not.
#[test]
fn an_unparsed_formula_publishes_nothing() {
    let config = with_formula(config(), "round(impact *");
    let task = annotated_raw(&config, scored(10, 0.9, 8));
    assert!(!task.derived.contains_key("priority"));
    assert!(task.collector_problems.is_empty());
}

/// A pack carries the formula, so `extends` stays one line. The pack is a real
/// file the layered loader resolves, not a config built in code.
#[test]
fn a_pack_carries_the_formula() {
    let (_tmp, home, project) = home_and_project();
    write_file(&project, "team/pack.toml", FORMULA_PACK);
    write_file(
        &project,
        ".mindtape/config.toml",
        "extends = [\"./team/pack.toml\"]\n",
    );
    let config = load_config_layered_from(&project, Some(&home), None)
        .unwrap()
        .0;
    assert!(config.validate().is_ok(), "{:?}", config.validate());
    let task = annotated(&config, scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"], HVal::Int(6));
}
