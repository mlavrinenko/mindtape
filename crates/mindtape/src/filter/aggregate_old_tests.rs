//! The old `count(...)` word's once-per-command cache. Kept on the old path
//! until `delete-evalexpr`. The native spelling `tasks.filter(...).len()` has
//! no argument cache. Its one-build budget lives in `aggregate_tests`.

use super::{config, set};
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;

#[test]
fn count_is_computed_once_per_command() {
    let (tasks, cfg) = (set(), config());
    let readiness = Readiness::compute(&tasks, &cfg);
    let wip = Filter::parse(r#"count(status == "wip") <= 1"#).unwrap();
    let again = Filter::parse(r#"has_tag("x") || count(status == "wip") > 0"#).unwrap();
    for task in &tasks {
        wip.matches_with(task, &cfg, &readiness).unwrap();
        again.matches_with(task, &cfg, &readiness).unwrap();
    }
    // Six evaluations, one distinct argument: one pass over the set.
    assert_eq!(readiness.set().passes(), 1);
    let other = Filter::parse("count(terminal) == 1").unwrap();
    other
        .matches_with(tasks.first().unwrap(), &cfg, &readiness)
        .unwrap();
    assert_eq!(readiness.set().passes(), 2);
}

/// The old `count()` word takes exactly one predicate, and a bare number is
/// not a condition. The native set query's same refusals live in
/// `aggregate_tests`.
#[test]
fn count_takes_one_predicate_and_is_a_number() {
    let (tasks, cfg) = (set(), config());
    let readiness = Readiness::compute(&tasks, &cfg);
    for expr in [
        r#"count(status == "wip")"#,
        "count()",
        "count(terminal, ready)",
    ] {
        let err = Filter::parse(expr)
            .unwrap()
            .matches_with(tasks.first().unwrap(), &cfg, &readiness)
            .unwrap_err();
        assert!(
            matches!(err, FilterError::Invalid(_) | FilterError::Call { .. }),
            "{expr}: {err:?}"
        );
    }
}
