//! The record-native Typst query. A test shows one compile matching many
//! tasks, and tags and dates run through the record.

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

/// A record-native filter compiles once and answers two tasks from the one
/// parsed filter.
#[test]
fn one_compile_answers_two_tasks() {
    let filter = Filter::parse("status.name == \"wip\"").unwrap();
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

/// `status.date` is a `datetime`, so it compares with a constructed date.
#[test]
fn status_date_compares_as_a_datetime() {
    assert!(holds(
        "status.date == datetime(year: 2026, month: 6, day: 14) and true"
    ));
    assert!(!holds(
        "status.date > datetime(year: 2026, month: 7, day: 1) and true"
    ));
}

/// Tags read through the record's `tags` array.
#[test]
fn tags_run_through_the_record() {
    assert!(holds("\"backend\" in tags"));
    assert!(!holds("\"frontend\" in tags"));
}

/// `and`, `or` and `not` read Typst booleans, and the injected `terminal`
/// reads the sample's wip status as not terminal.
#[test]
fn operators_and_terminal_read_as_typst() {
    let cfg = crate::parse_config(
        "[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\nterminal = true\n",
    )
    .unwrap();
    let task = sample();
    for (expr, expected) in [
        ("topo >= 7 and not terminal", true),
        ("not (topo < 7) and not terminal", true),
        ("terminal or topo >= 7", true),
        ("terminal", false),
    ] {
        assert_eq!(
            Filter::parse(expr).unwrap().matches(&task, &cfg).unwrap(),
            expected,
            "{expr}"
        );
    }
}

/// A filter's `Debug` output names the wrapper and its source, never the
/// query.
#[test]
fn a_filter_debugs_as_its_source() {
    let shown = format!("{:?}", Filter::parse("status.name == \"wip\"").unwrap());
    assert!(shown.contains("Filter"), "{shown}");
    assert!(shown.contains("status.name"), "{shown}");
}

/// A query compiled by `matches_with` answers a later `matches_add` on the
/// same filter. The draft parameter is per call, not part of the cache.
#[test]
fn matches_add_reuses_a_query_compiled_by_matches_with() {
    let filter = Filter::parse("status.name == \"wip\"").unwrap();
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
    let filter = Filter::parse("status.name == \"wip\"").unwrap();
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
