//! Tests for a `choice` and `multichoice` slot: the value each one accepts, and
//! the literal it renders. Split out of `template/tests_fill.rs` to keep that
//! file under its line budget.
#![allow(clippy::unwrap_used)]

use super::tests_fill::{assert_fills, fill_wrapped};
use super::{FillError, RawValue};

#[test]
fn choice_outside_set_errors() {
    let err = fill_wrapped(
        r#"k: slot("k", kind: "choice", choices: ("bug", "feat"))"#,
        &[("k", RawValue::Str("spike".to_owned()))],
    )
    .unwrap_err();
    assert!(matches!(err, FillError::BadChoice { .. }));
}

/// A choice over numbers, booleans or floats writes the matched literal, not
/// the caller's text.
#[test]
fn a_typed_choice_renders_the_matched_literal() {
    let cases: [(&str, RawValue, &str); 4] = [
        (
            r#"k: slot("k", kind: "choice", choices: (1, 2, 3))"#,
            RawValue::Str("2".to_owned()),
            "k: 2",
        ),
        (
            r#"k: slot("k", kind: "choice", choices: (1, 2, 3))"#,
            RawValue::Int(3),
            "k: 3",
        ),
        (
            r#"k: slot("k", kind: "choice", choices: (true, false))"#,
            RawValue::Str("false".to_owned()),
            "k: false",
        ),
        (
            r#"k: slot("k", kind: "choice", choices: (1.5, 2.5))"#,
            RawValue::Str("2.5".to_owned()),
            "k: 2.5",
        ),
    ];
    for (inner, value, expected) in cases {
        assert_fills(inner, &[("k", value)], expected);
    }
}

/// A number outside a numeric choice lists the choices as written.
#[test]
fn a_number_outside_a_numeric_choice_errors() {
    let err = fill_wrapped(
        r#"k: slot("k", kind: "choice", choices: (1, 2, 3))"#,
        &[("k", RawValue::Str("4".to_owned()))],
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "slot \"k\" value \"4\" is not one of: 1, 2, 3"
    );
}

/// A multi-choice over strings still writes each matched string quoted.
#[test]
fn a_multi_choice_renders_each_matched_literal() {
    assert_fills(
        r#"k: slot("k", kind: "multichoice", choices: ("a", "b"))"#,
        &[("k", RawValue::List(vec!["a".to_owned(), "b".to_owned()]))],
        r#"k: ("a", "b",)"#,
    );
}

/// A `choice` slot with no `choices` accepts any value and quotes it.
#[test]
fn a_choice_without_choices_quotes_its_value() {
    assert_fills(
        r#"k: slot("k", kind: "choice")"#,
        &[("k", RawValue::Str("anything".to_owned()))],
        r#"k: "anything""#,
    );
}

/// A `multichoice` slot with no `choices` quotes each value.
#[test]
fn a_multi_choice_without_choices_quotes_each_value() {
    assert_fills(
        r#"k: slot("k", kind: "multichoice")"#,
        &[("k", RawValue::List(vec!["a".to_owned(), "b".to_owned()]))],
        r#"k: ("a", "b",)"#,
    );
}
