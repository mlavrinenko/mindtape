//! The old walk's "a value is not a condition" refusal for a bare `date()`
//! call, kept until `delete-evalexpr`. The native date tests in `date_tests.rs`
//! compare values through `==`, `<` and a presence guard.

use super::Filter;
use super::tests::sample;
use crate::config::Config;

#[test]
fn a_date_value_alone_is_not_a_condition() {
    let err = Filter::parse("date(modified)")
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err();
    assert!(err.to_string().contains("not a condition"), "{err}");
}
