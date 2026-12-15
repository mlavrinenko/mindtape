//! The record-native Typst query. A test shows one compile matching many
//! tasks. Another keeps the bare `status` comparison. A date field keeps the
//! walk's text alignment, and tags run through the record.

#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::sample;
use crate::config::Config;
use crate::graph::ready::Readiness;
use crate::model::Status;

/// Whether `expr` matches the sample task under the default config.
fn holds(expr: &str) -> bool {
    Filter::parse(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap()
}

/// Whether an old-language expression matches the sample task.
fn holds_old(expr: &str) -> bool {
    Filter::parse_old(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap()
}

/// A record-native filter compiles once and answers two tasks from the one
/// parsed filter.
#[test]
fn one_compile_answers_two_tasks() {
    let filter = Filter::parse_old("status == \"wip\"").unwrap();
    let mut done = sample();
    done.status = Some(Status {
        name: "done".to_owned(),
        date: None,
        note: None,
    });
    assert!(filter.matches(&sample(), &Config::default()).unwrap());
    assert!(!filter.matches(&done, &Config::default()).unwrap());
    assert!(filter.matches(&sample(), &Config::default()).unwrap());
}

/// A bare `status` compares the lifecycle name, so `status == "wip"` holds for
/// a wip task and fails for one with no status at all.
#[test]
fn bare_status_compares_the_lifecycle_name() {
    assert!(holds_old("status == \"wip\""));
    let mut missing = sample();
    missing.status = None;
    assert!(
        !Filter::parse_old("status == \"wip\"")
            .unwrap()
            .matches(&missing, &Config::default())
            .unwrap()
    );
    assert!(
        Filter::parse_old("status != \"wip\"")
            .unwrap()
            .matches(&missing, &Config::default())
            .unwrap()
    );
}

/// `status.date` keeps the walk's text comparison. A date literal compares to
/// the day the status records.
#[test]
fn status_date_keeps_the_text_comparison() {
    assert!(holds_old("status.date == \"2026-06-14\""));
    assert!(!holds_old("status.date > \"2026-07-01\""));
}

/// Tags read through the record's `tags` array.
#[test]
fn tags_run_through_the_record() {
    assert!(holds("\"backend\" in tags"));
    assert!(!holds("\"frontend\" in tags"));
}

/// `&&`, `||` and `!` translate to `and`, `or` and `not`, and the injected
/// `terminal` reads the sample's wip status as not terminal.
#[test]
fn operators_and_terminal_translate() {
    let cfg = crate::parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();
    let task = sample();
    for (expr, expected) in [
        ("topo >= 7 && !terminal", true),
        ("!(topo < 7) && !terminal", true),
        ("terminal || topo >= 7", true),
        ("terminal", false),
    ] {
        assert_eq!(
            Filter::parse_old(expr)
                .unwrap()
                .matches(&task, &cfg)
                .unwrap(),
            expected,
            "{expr}"
        );
    }
}

/// A filter's `Debug` output names the wrapper and never the query.
#[test]
fn a_filter_debugs_as_its_tree() {
    let shown = format!("{:?}", Filter::parse_old("status == \"wip\"").unwrap());
    assert!(shown.contains("Filter"), "{shown}");
}

/// The translator rewrites operators outside strings, maps the dotted status
/// parts, and leaves names, numbers and string escapes alone.
#[test]
fn translate_rewrites_words_but_not_strings() {
    // jscpd:ignore-start
    for (source, expected) in [
        ("a&&b", "a and b"),
        ("a || b", "a  or  b"),
        ("!a", "not a"),
        ("a != b", "a != b"),
        ("!a != b", "not a != b"),
        ("\"a && !b\"", "\"a && !b\""),
        ("\"a \\\" && b\"", "\"a \\\" && b\""),
        ("status.name == x", "status == x"),
        ("status.date == x", "status_date == x"),
        ("status.note == x", "status_note == x"),
        ("status.index == x", "status_index == x"),
        ("status.datex == x", "status.datex == x"),
        ("terminal && ready", "terminal  and  ready"),
        ("priority > -1", "priority > -1"),
        ("priority > 1e-5", "priority > 1e-5"),
        ("x-goals.product == x", "x-goals.product == x"),
    ] {
        assert_eq!(super::record::translate(source), expected, "{source}");
    }
    // jscpd:ignore-end
}

/// A comparison whose left side is a call or a predicate is not a field the
/// language compares, so it keeps the walk's refusal.
#[test]
fn a_non_field_comparison_is_refused() {
    for expr in [
        "true == false",
        "terminal == false",
        "terminal != true",
        "ready == true",
    ] {
        assert!(
            Filter::parse_old(expr)
                .unwrap()
                .matches(&sample(), &Config::default())
                .is_err(),
            "{expr}"
        );
    }
}

/// A query compiled by `matches_with` answers a later `matches_add` on the
/// same filter. The draft parameter is per call, not part of the cache.
#[test]
fn matches_add_reuses_a_query_compiled_by_matches_with() {
    let filter = Filter::parse_old("status == \"wip\"").unwrap();
    let task = sample();
    assert!(filter.matches(&task, &Config::default()).unwrap());
    assert!(
        filter
            .matches_add(&task, &task, &Config::default(), &Readiness::empty())
            .unwrap()
    );
}

/// A clone shares the one compiled query, and a config with a different
/// prelude rebuilds it. Both answer the same task the same way.
#[test]
fn a_clone_shares_the_query_and_a_new_config_rebuilds() {
    let filter = Filter::parse_old("status == \"wip\"").unwrap();
    let clone = filter.clone();
    let config = Config::default();
    assert!(filter.matches(&sample(), &config).unwrap());
    assert!(clone.matches(&sample(), &config).unwrap());
    let legend = crate::parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();
    assert!(filter.matches(&sample(), &legend).unwrap());
    assert!(clone.matches(&sample(), &legend).unwrap());
}
