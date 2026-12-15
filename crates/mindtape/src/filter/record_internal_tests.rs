//! The record engine's defensive answers and its conversion of a Typst
//! failure into the language's own error.

#![allow(clippy::unwrap_used)]

use typst::foundations::Value;

use super::{Filter, Query, bool_answer, type_error};
use crate::config::Config;
use crate::expr::ExprError;
use crate::filter::{Ctx, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;

/// A Typst query that does not answer a condition reports the type it gave.
#[test]
fn a_non_boolean_answer_is_a_generation_defect() {
    let err = bool_answer(Value::Int(1)).unwrap_err();
    assert!(
        matches!(err, FilterError::Invalid(ref message) if message.contains("answered int")),
        "{err:?}"
    );
}

/// A computed value with no slot behind it reports the lost state rather than
/// panicking the caller.
#[test]
fn a_lost_computed_value_is_an_invalid_filter() {
    let task = Task::default();
    let config = Config::default();
    let readiness = Readiness::empty();
    let ctx = Ctx {
        task: &task,
        config: &config,
        readiness: &readiness,
        dry: false,
        exists: None,
        old: None,
    };
    let mut query = Query::default();
    let err = query.dynamic(0, &ctx).unwrap_err();
    assert!(
        matches!(err, FilterError::Invalid(ref message) if message.contains("lost its precomputed")),
        "{err:?}"
    );
}

/// A prelude panic keeps the example the language's error carries.
#[test]
fn a_prelude_panic_maps_to_the_languages_own_refusal() {
    let cases = [
        (
            "date() reads a date or a timestamp",
            "date(modified) == status.date",
        ),
        ("old() reads the draft", "old(\"kind\") == \"feat\""),
        ("stale() takes a whole number", "stale(30)"),
        ("'x' holds a dict", ""),
    ];
    for (reason, example) in cases {
        let err = type_error(expr_error(&format!("panicked with: {reason}")));
        match err {
            FilterError::Call {
                problem,
                example: got,
            } => {
                assert_eq!(problem, reason);
                assert_eq!(got, example);
            }
            FilterError::Invalid(message) => assert_eq!(message, reason),
            other => panic!("{reason}: {other:?}"),
        }
    }
}

/// A real Typst diagnostic keeps its own shape.
#[test]
fn a_diagnostic_is_an_expr_error() {
    let diagnostic = type_error(expr_error("unknown variable: rate"));
    assert!(
        matches!(diagnostic, FilterError::Expr(ref err) if err.message == "unknown variable: rate"),
        "{diagnostic:?}"
    );
}

/// The language refuses a helper word in boolean position.
#[test]
fn helper_calls_in_boolean_position_keep_their_refusals() {
    let config = Config::default();
    let task = Task::default();
    for expr in [
        "terminal(1)",
        "ready(1)",
        "blocked(1)",
        "exists()",
        "changed(\"worktree\")",
        "count_paths(tags)",
        "old(\"title\")",
        "date(modified)",
        "touches()",
        "touches(\"a\", \"b\")",
        "now()",
        "ago(\"1 day\")",
    ] {
        let filter = Filter::parse(expr).unwrap();
        assert!(filter.matches(&task, &config).is_err(), "{expr}");
    }
}

fn expr_error(message: &str) -> ExprError {
    ExprError {
        message: message.to_owned(),
        hint: None,
        line: 1,
        column: 1,
    }
}
