//! The old walk's refusals for a removed core field, kept until
//! `delete-evalexpr`. The native dictionary-property tests in
//! `dict_field_tests.rs` read `x-assignee.kind` and `x-assignee.roles`.

use super::tests::sample;
use super::{Filter, expr_problem};
use crate::config::Config;

#[test]
fn the_role_field_is_gone_with_its_replacement_hint() {
    let expr = "role == \"maintainer\"";
    let err = Filter::parse_old(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err();
    assert_eq!(err.to_string(), "unknown field in filter: role");
    let problem = expr_problem(expr, &sample(), &Config::default()).unwrap();
    assert_eq!(problem.hint.as_deref(), Some(crate::filter::ROLE_HINT));
}

/// A core field the cut removed earns the hint pointing at its replacement. A
/// name that never was core earns none.
#[test]
fn a_removed_core_field_earns_its_replacement_hint() {
    for (field, needle) in [
        ("assignee", "use x-assignee instead"),
        ("difficulty", "use x-difficulty instead"),
        ("priority", "use derived.priority instead"),
    ] {
        let expr = format!("{field} >= 1");
        let problem = expr_problem(&expr, &sample(), &Config::default()).unwrap();
        let hint = problem.hint.as_deref().unwrap_or_default();
        assert!(hint.contains(needle), "{field}: {hint}");
    }
    assert_eq!(crate::filter::removed_field_hint("title"), None);
}
