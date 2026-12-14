//! `.starts-with(...)` in a native Typst source: the prefix check, the case
//! fold an author writes as `lower(...)`, the text-only fields, and the
//! diagnostics a wrong receiver or an arity misuse raises. Lives in the filter
//! test family so it shares `sample()` and `hit()`, and out of `tests.rs` for
//! the line cap.

#![allow(clippy::unwrap_used)]

use super::{hit, sample};
use crate::config::Config;
use crate::filter::{Filter, FilterError};

/// Parse `expr` and evaluate it on `sample()`, returning the error it must
/// raise.
fn failure(expr: &str) -> FilterError {
    Filter::parse(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err()
}

/// Every `starts-with` misuse is a Typst diagnostic placed in the author's
/// text, not a silent false.
fn assert_expr_error(expr: &str) -> FilterError {
    let got = failure(expr);
    assert!(matches!(&got, FilterError::Expr(_)), "{expr}: {got:?}");
    got
}

#[test]
fn starts_with_matches_a_prefix_and_not_a_substring() {
    let task = sample(); // title "Add Auth"
    assert!(hit("lower(title).starts-with(\"add\")", &task));
    assert!(!hit("lower(title).starts-with(\"auth\")", &task));
}

/// The fold is the author's `lower(...)`: the receiver folds the capitalised
/// title, and a needle that arrives in another case folds the same way.
#[test]
fn starts_with_folds_case_like_contains() {
    let task = sample(); // title "Add Auth"
    assert!(hit("lower(title).starts-with(\"add\")", &task));
    assert!(hit("lower(title).starts-with(lower(\"aDd\"))", &task));
}

#[test]
fn starts_with_reads_text_only_fields_as_contains_does() {
    let mut task = sample();
    task.body = "Run the migration first".to_owned();
    task.tags = vec!["backend".to_owned()];
    assert!(hit("lower(body).starts-with(\"run\")", &task));
    assert!(hit("lower(tags.join(\" \")).starts-with(\"back\")", &task));
    assert!(hit("lower(note).starts-with(\"cont\")", &task)); // sample's link note
}

#[test]
fn starts_with_reads_a_missing_value_as_no_match() {
    let task = sample(); // reviewed is None
    assert!(!hit(
        "reviewed != none and lower(reviewed).starts-with(\"ada\")",
        &task
    ));
}

#[test]
fn starts_with_refuses_a_field_outside_the_contains_vocabulary() {
    let got = assert_expr_error("bogus != none and lower(bogus).starts-with(\"fix\")");
    assert!(got.to_string().contains("bogus"), "{got}");
}

#[test]
fn starts_with_refuses_a_numeric_field() {
    // `depth` is numeric and always present, so `.lower()` reaches the type
    // check rather than a missing value.
    let got = assert_expr_error("lower(depth).starts-with(\"8\")");
    assert!(got.to_string().contains("float"), "{got}");
}

#[test]
fn starts_with_refuses_a_wrong_argument_count() {
    for (expr, needle) in [
        ("title.starts-with()", "missing argument: pattern"),
        (
            "title.starts-with(\"fix\", \"title\")",
            "unexpected argument",
        ),
    ] {
        let got = assert_expr_error(expr);
        assert!(got.to_string().contains(needle), "{expr}: {got}");
    }
}

/// The pattern is Typst's, so an expression can compute it. The old
/// `starts_with()` word required a literal. The method does not.
#[test]
fn a_computed_pattern_is_accepted() {
    assert!(hit(
        "title.starts-with(title.split().first(default: \"\"))",
        &sample()
    ));
}
