//! The record-native Typst query. A test shows one compile matching many
//! tasks. Another keeps the bare `status` comparison. A date field stays on
//! the walk's text comparison, and `has_tag` runs through the record.

#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::sample;
use crate::config::Config;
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
    let filter = Filter::parse("status == \"wip\"").unwrap();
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
    assert!(holds("status == \"wip\""));
    let mut missing = sample();
    missing.status = None;
    assert!(
        !Filter::parse("status == \"wip\"")
            .unwrap()
            .matches(&missing, &Config::default())
            .unwrap()
    );
    assert!(
        Filter::parse("status != \"wip\"")
            .unwrap()
            .matches(&missing, &Config::default())
            .unwrap()
    );
}

/// `status.date` is a `date` field, so this wave keeps the `evalexpr` walk and
/// its text comparison, which the existing view filters rely on.
#[test]
fn status_date_keeps_the_text_comparison() {
    assert!(holds("status.date == \"2026-06-14\""));
    assert!(!holds("status.date > \"2026-07-01\""));
}

/// `has_tag` is a word the prelude defines, so it runs through the record: the
/// same `tags` array a `has_tag()` has always read.
#[test]
fn a_helper_word_runs_through_the_record() {
    assert!(holds("has_tag(\"backend\")"));
    assert!(!holds("has_tag(\"frontend\")"));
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
        ("has_tag(\"backend\") && !terminal", true),
        ("!has_tag(\"frontend\") && !terminal", true),
        ("terminal || has_tag(\"backend\")", true),
        ("terminal", false),
    ] {
        assert_eq!(
            Filter::parse(expr).unwrap().matches(&task, &cfg).unwrap(),
            expected,
            "{expr}"
        );
    }
}

/// A filter's `Debug` output names the wrapper and never the query.
#[test]
fn a_filter_debugs_as_its_tree() {
    let shown = format!("{:?}", Filter::parse("status == \"wip\"").unwrap());
    assert!(shown.contains("Filter"), "{shown}");
}
