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
        depth: 0,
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

/// A prelude panic keeps the example the old walk's error carried.
#[test]
fn a_prelude_panic_maps_to_the_languages_own_refusal() {
    let cases = [
        ("starts_with() reads text", "starts_with(\"fix\", title)"),
        (
            "date() reads a date or a timestamp",
            "date(modified) == status.date",
        ),
        ("len() reads a list field", "len(derived.changes) <= 5"),
        ("old() reads the draft", "old(\"kind\") == \"feat\""),
        ("'exists' reads a commit state", "head(exists)"),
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

/// A text-field type mismatch and a real Typst diagnostic keep their own
/// shapes.
#[test]
fn a_type_mismatch_is_invalid_and_a_diagnostic_is_an_expr_error() {
    let mismatch = type_error(expr_error(
        "'x' is a number; word(), matches() and in_dict() read text fields",
    ));
    assert!(matches!(mismatch, FilterError::Invalid(_)), "{mismatch:?}");

    let diagnostic = type_error(expr_error("unknown variable: rate"));
    assert!(
        matches!(diagnostic, FilterError::Expr(ref err) if err.message == "unknown variable: rate"),
        "{diagnostic:?}"
    );
}

/// A helper word in boolean position keeps the refusal the old walk gave.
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
        "count(status == \"wip\")",
        "len(tags)",
        "count_paths(tags)",
        "old(\"title\")",
        "date(modified)",
        "word(title, 1)",
        "miss()",
        "miss(1)",
        "has_tag()",
        "has_tag(title)",
        "has_link()",
        "touches()",
        "touches(\"a\", \"b\")",
        "now()",
        "ago(\"1 day\")",
        "matches(title, priority)",
        "topo == contains(\"x\")",
        "count(1, 2) <= 1",
    ] {
        let filter = Filter::parse(expr).unwrap();
        assert!(filter.matches(&task, &config).is_err(), "{expr}");
    }
}

/// `old()` validates a name through a view and an estimate unit when a draft
/// exists. An `in_view` name walks the view's own tree.
#[test]
fn old_names_are_checked_through_a_view_and_an_estimate_unit() {
    let config = crate::parse_config(
        "[views.review]\nfilter = 'old(\"bogus\") == \"x\"'\n\n[views.empty]\nfilter = ''\n",
    )
    .unwrap();
    let task = Task::default();
    let readiness = Readiness::empty();
    assert!(
        Filter::parse("in_view(\"review\")")
            .unwrap()
            .matches_add(&task, &task, &config, &readiness)
            .is_err()
    );
    assert!(
        Filter::parse("in_view(\"empty\")")
            .unwrap()
            .matches_add(&task, &task, &config, &readiness)
            .is_ok()
    );
    assert!(
        Filter::parse("old(\"estimate.hours\") == 8")
            .unwrap()
            .matches_add(&task, &task, &config, &readiness)
            .is_ok()
    );
}

/// A match-all filter generates `true` and validates an empty tree.
#[test]
fn a_match_all_filter_generates_and_validates() {
    let filter = Filter::parse("").unwrap();
    let config = Config::default();
    assert_eq!(
        crate::filter::codegen::generate(&filter, &config)
            .unwrap()
            .source,
        "true"
    );
    crate::filter::codegen::validate_old_fields(&filter, &config).unwrap();
}

fn expr_error(message: &str) -> ExprError {
    ExprError {
        message: message.to_owned(),
        hint: None,
        line: 1,
        column: 1,
    }
}
