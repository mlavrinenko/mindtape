//! The `in_view("name")` / `@name` predicate as it evaluates. It matches a
//! named view's filter, composes with boolean operators, and reaches another
//! view. The module also covers the `UnknownView` error, the `view_refs`
//! collector, and the cyclic-view depth guard. Split out of `tests.rs`, which
//! was near the linecop cap. The shared `sample()` and `hit_views()` fixtures
//! stay in the parent test module, and `super` reaches them.
#![allow(clippy::unwrap_used)]

use super::{hit_views, sample};
use crate::config::Config;
use crate::filter::{Filter, FilterError};
use crate::parse_config;

// `sample()` is a backend task with topo 8 (so it matches both views).
fn config_with_views() -> Config {
    parse_config(
        "[views.backend]\nfilter = '\"backend\" in tags and true'\n\
         [views.hot]\nfilter = 'topo > 5 and true'\n\
         [views.chain]\nfilter = 'in_view(\"backend\") and true'\n",
    )
    .unwrap()
}

#[test]
fn in_view_predicate_matches_named_filter() {
    let task = sample();
    let cfg = config_with_views();
    assert!(hit_views("in_view(\"backend\") and true", &task, &cfg));
    assert!(hit_views("@backend and true", &task, &cfg));
    assert!(!hit_views("not @backend", &task, &cfg));
}

#[test]
fn in_view_composes_with_boolean_operators() {
    let task = sample();
    let cfg = config_with_views();
    assert!(hit_views("@hot and @backend", &task, &cfg));
    assert!(hit_views("@hot or @backend", &task, &cfg));
    // sample is hot (topo 8), so `not @hot` is false.
    assert!(!hit_views("@backend and not @hot", &task, &cfg));
}

#[test]
fn a_view_reaches_another_view() {
    let task = sample();
    let cfg = config_with_views();
    assert!(hit_views("@chain and true", &task, &cfg));
    assert!(hit_views("@chain and @hot", &task, &cfg));
}

/// An old-language main source reaches a native view. The prelude binds the
/// compiled dictionary because a native view is in the plan, even though the
/// main source is old.
#[test]
fn an_old_source_reaches_a_native_view_with_a_dictionary() {
    let cfg = parse_config(
        "[dicts.verbs]\nvalues = [\"add\", \"wire\"]\n\
         [views.verbs]\nfilter = 'lower(title.split().first(default: \"\").trim(regex(\"[^\\\\p{L}\\\\p{N}]\"))) in verbs and true'\n",
    )
    .unwrap();
    assert!(hit_views("in_view(\"verbs\")", &sample(), &cfg));
}

#[test]
fn in_view_unknown_view_errors() {
    let task = sample();
    let cfg = config_with_views();
    let err = Filter::parse("@ghost and true")
        .unwrap()
        .matches(&task, &cfg)
        .unwrap_err();
    assert!(matches!(err, FilterError::UnknownView(_)), "{err:?}");
}

#[test]
fn view_refs_collects_referenced_names() {
    let mut refs = Filter::parse("@a and not @b or in_view(\"c\") and true")
        .unwrap()
        .view_refs();
    refs.sort();
    assert_eq!(refs, vec!["a", "b", "c"]);
}

#[test]
fn cyclic_view_hits_depth_limit() {
    // Guards against deeper() using `*` instead of `+` (depth never
    // increments, so the cycle guard never triggers).
    let cfg = parse_config("[views.cycle]\nfilter = '@cycle and true'\n").unwrap();
    let task = sample();
    let err = Filter::parse("@cycle and true")
        .unwrap()
        .matches(&task, &cfg)
        .unwrap_err();
    assert!(
        matches!(&err, FilterError::Invalid(msg) if msg.contains("nested too deep")),
        "{err:?}"
    );
}
