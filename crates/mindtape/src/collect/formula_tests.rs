//! The `formula` collector: a Typst expression over one record field's
//! leaves, the problems it reports, and the pack that carries it.
//!
//! `truth/tasks/2026-12/let-a-collector-score-a-record.typ`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use crate::config::Config;
use crate::model::Task;
use crate::test_support::{FORMULA_PACK, pack_config};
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
fn query_problem(query: &str) -> Result<String, String> {
    let text = format!(
        "[tasks.fields.x-priority]\ntype = {{ type = \"object\", properties = {{ impact = \"integer\" }} }}\n\n\
         [[tasks.collectors]]\nname = \"priority\"\nquery = {query}\nreturns = \"integer\"\n"
    );
    match crate::config::parse_config(&text).unwrap().validate() {
        Ok(()) => Err(format!("the query accepted: {query}")),
        Err(err) => Ok(err.text),
    }
}

fn query_refusal(query: &str) -> String {
    query_problem(query).unwrap()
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

/// A boolean leaf and a text leaf bind as bare names, and a text result
/// publishes as text.
#[test]
fn a_boolean_and_a_text_leaf_bind_as_variables() {
    let config = with_query(
        config(),
        "if flag { label } else { \"none\" }",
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

/// An array result is a problem: a collector publishes one value.
#[test]
fn a_tuple_result_is_a_collector_problem() {
    let problem = problem_of("(impact, ease)", 10, 0.9, 8);
    assert!(problem.contains("returned (10, 8)"), "{problem}");
    assert!(problem.contains("publishes one value"), "{problem}");
}

/// A runtime error reaches the collector problem with Typst's message and
/// hint, and an error without a hint still reports its message.
#[test]
fn a_runtime_error_carries_its_message_and_hint() {
    let hinted = annotated_raw(
        &with_formula(config(), "eval(\"#let\")"),
        scored(10, 0.9, 8),
    );
    let problem = &hinted.collector_problems[0];
    assert!(
        problem.text.contains("formula `eval(\"#let\")` failed: "),
        "{}",
        problem.text
    );
    assert_eq!(
        problem.hint.as_deref(),
        Some("you are already in code mode")
    );
    let plain = annotated_raw(&with_formula(config(), "1 / 0"), scored(10, 0.9, 8));
    assert_eq!(plain.collector_problems[0].hint, None);
    assert!(
        plain.collector_problems[0]
            .text
            .contains("cannot divide by zero")
    );
}

/// A misspelled leaf points at the nearest key the record carries.
#[test]
fn a_missing_leaf_suggests_the_nearest_key() {
    let config = with_formula(config(), "impact + eas");
    let task = annotated_raw(&config, scored(10, 0.9, 8));
    let problem = &task.collector_problems[0];
    assert!(
        problem.text.contains("`x-priority` has no `eas` key"),
        "{}",
        problem.text
    );
    assert_eq!(problem.hint.as_deref(), Some("did you mean `ease`?"));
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

/// A leaf the record does not carry is a problem that states the key.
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

/// A formula that does not compile is one config error about the collector,
/// not one problem per task.
#[test]
fn a_formula_that_does_not_compile_is_a_config_error() {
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

/// Old evalexpr syntax is not Typst, so config load refuses it rather than
/// failing on every task.
#[test]
fn old_formula_syntaxes_are_config_errors() {
    for formula in [
        "if(urgent && important, 9, 0)",
        "urgent && important",
        "!urgent || important",
        "score = impact * confidence; score",
    ] {
        let query = format!(r#"{{ formula = "{formula}", field = "x-priority" }}"#);
        let problem = query_problem(&query).expect("the query should fail to load");
        assert!(
            problem.starts_with("tasks.collectors[0].query.formula: "),
            "{formula}: {problem}"
        );
        assert!(problem.contains("line 1, column"), "{formula}: {problem}");
    }
}

/// An assignment reports its target and says a formula is no statement.
#[test]
fn an_assignment_is_a_config_error() {
    let problem = query_refusal(
        r#"{ formula = "score = impact * confidence; score", field = "x-priority" }"#,
    );
    assert!(problem.contains("assigns `score`"), "{problem}");
    assert!(problem.contains("not a statement"), "{problem}");
    let Err(err) = super::compile_formula("(a, b) = (impact, confidence)") else {
        panic!("a destructuring assignment compiled");
    };
    assert!(err.message.contains("assigns `a`"), "{}", err.message);
}

/// A record leaf named `round` cannot shadow the prelude alias.
#[test]
fn a_leaf_named_round_is_reserved_with_a_hint() {
    let problem = query_refusal(r#"{ formula = "round * 2", field = "x-priority" }"#);
    assert!(problem.contains("formula prelude's function"), "{problem}");
    let Err(err) = super::compile_formula("round * 2") else {
        panic!("round as a leaf compiled");
    };
    assert_eq!((err.line, err.column), (1, 1));
    assert_eq!(
        err.hint.as_deref(),
        Some("rename the leaf in the record and the formula")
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

/// A formula that does not compile publishes nothing when the config never
/// went through the load check, as a config built in code does not.
#[test]
fn an_uncompiled_formula_publishes_nothing() {
    let config = with_formula(config(), "round(impact *");
    let task = annotated_raw(&config, scored(10, 0.9, 8));
    assert!(!task.derived.contains_key("priority"));
    assert!(task.collector_problems.is_empty());
}

/// A pack carries the formula, so `extends` stays one line. The pack is a real
/// file the layered loader resolves, not a config built in code.
#[test]
fn a_pack_carries_the_formula() {
    let config = pack_config("team/pack.toml", FORMULA_PACK);
    assert!(config.validate().is_ok(), "{:?}", config.validate());
    let task = annotated(&config, scored(10, 0.9, 8));
    assert_eq!(task.derived["priority"], HVal::Int(6));
}
