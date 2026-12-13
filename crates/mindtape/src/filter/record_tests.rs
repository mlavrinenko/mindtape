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
        ("terminal() && ready()", "terminal  and  ready"),
        ("priority > -1", "priority > -1"),
        ("priority > 1e-5", "priority > 1e-5"),
        ("x-goals.product == x", "x-goals.product == x"),
    ] {
        assert_eq!(super::record::translate(source), expected, "{source}");
    }
    // jscpd:ignore-end
}

/// Assert `expr` keeps the walk instead of answering through the record.
fn stays_on_walk(expr: &str) {
    let filter = Filter::parse(expr).unwrap();
    assert!(
        super::record::typst_answer(
            &filter,
            &sample(),
            &Config::default(),
            &crate::graph::ready::Readiness::empty()
        )
        .unwrap()
        .is_none(),
        "{expr}"
    );
}

/// A comparison whose left side is a call or a literal is not the subset the
/// Typst query answers, so it keeps the walk.
#[test]
fn a_non_field_comparison_stays_on_the_walk() {
    for expr in ["has_tag(\"backend\") == true", "true == false"] {
        stays_on_walk(expr);
    }
}

/// A comparison of a bare predicate is a Typst value but a walk refusal, so it
/// keeps the walk.
#[test]
fn predicate_comparisons_stay_on_the_walk() {
    for expr in ["terminal == false", "terminal != true", "ready == true"] {
        stays_on_walk(expr);
    }
}

/// A clone shares the one compiled query, and a config with a different
/// prelude rebuilds it. Both answer the same task the same way.
#[test]
fn a_clone_shares_the_query_and_a_new_config_rebuilds() {
    let filter = Filter::parse("status == \"wip\"").unwrap();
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
