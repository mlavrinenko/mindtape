//! The old walk's exact refusal for `ago()` without a duration, kept until
//! `delete-evalexpr`. The native call is a Typst arity error, and the day and
//! clock forms live in `modified_tests.rs`.

use super::Filter;
use super::tests::sample;
use crate::config::Config;

#[test]
fn ago_without_a_duration_is_refused() {
    let filter = Filter::parse_old("modified >= ago()").unwrap();
    let err = filter.matches(&sample(), &Config::default()).unwrap_err();
    assert!(
        err.to_string().contains("ago() takes one duration"),
        "{err}"
    );
}
