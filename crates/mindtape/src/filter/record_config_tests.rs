//! A config change must rebuild the one compiled query per filter. A view's
//! filter and a field's declared date atom both reach the generated source.
//! The `contains()` default haystack reaches it too.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::tests::sample;
use super::{Filter, FilterError};
use crate::config::{Config, ViewSpec};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::parse_config;

/// The walk and the record engine answer `expr` the same, both successfully.
fn agree(expr: &str, task: &Task, config: &Config) {
    let filter = Filter::parse(expr).unwrap();
    let walk = filter
        .eval(task, config, &Readiness::empty(), false)
        .unwrap();
    let typst = filter
        .matches_with(task, config, &Readiness::empty())
        .unwrap();
    assert_eq!(walk, typst, "{expr}");
}

/// A `date-time` field reads a bare date literal as that day's start, so a
/// timestamp at midnight equals its date and the whole day is not before it.
#[test]
fn a_date_time_field_aligns_a_bare_date_literal() {
    let config =
        parse_config("[tasks.fields.x-at]\ntype = { type = \"string\", format = \"date-time\" }\n")
            .unwrap();
    let mut task = sample();
    task.extras.insert(
        "x-at".to_owned(),
        HVal::Str("2026-12-09T00:00:00".to_owned()),
    );
    for expr in [
        "x-at == \"2026-12-09\"",
        "x-at <= \"2026-12-09\"",
        "x-at < \"2026-12-09\"",
        "x-at > \"2026-12-09\"",
        "x-at == \"2026-02-31\"",
    ] {
        agree(expr, &task, &config);
    }
    let filter = Filter::parse("x-at == \"2026-12-09\"").unwrap();
    assert!(
        filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap()
    );
}

/// A derived record in a text call draws a refusal for a dict. The walk read it
/// as no value. The record keeps one shape for a dict, so it reports the same
/// refusal a dict-valued `x-<ns>` slot earns.
#[test]
fn a_derived_record_in_text_position_is_refused() {
    let config = parse_config(
        "[[tasks.collectors]]\nname = \"goal\"\n\
         query = { section = \"Facts\", pattern = \"x\" }\n\
         returns = { type = \"object\", properties = { effect = \"string\" } }\n",
    )
    .unwrap();
    let mut task = sample();
    task.derived.insert(
        "goal".to_owned(),
        HVal::Dict(BTreeMap::from([(
            "effect".to_owned(),
            HVal::Str("helps".to_owned()),
        )])),
    );
    let filter = Filter::parse("matches(derived.goal, \"x\")").unwrap();
    assert!(
        !filter
            .eval(&task, &config, &Readiness::empty(), false)
            .unwrap(),
        "the walk read a derived record as no value"
    );
    let err = filter
        .matches_with(&task, &config, &Readiness::empty())
        .unwrap_err();
    assert!(
        matches!(&err, FilterError::Invalid(message) if message.contains("holds a dict")),
        "{err:?}"
    );
}

/// The clock words stay out of the generated source. `now()` reads the
/// caller's `__mt_now`. The caller computes `ago()` and `stale()` parameters,
/// so a listing crossing a second or a midnight does not recompile.
#[test]
fn the_clock_words_do_not_reach_the_generated_source() {
    let config = Config::default();
    let source = |expr: &str| {
        super::codegen::generate(&Filter::parse(expr).unwrap(), &config)
            .unwrap()
            .source
    };
    let now = source("modified >= now()");
    assert!(now.contains("__mt_now"), "{now}");
    assert!(!now.contains(&crate::date::now_iso()), "{now}");

    let ago = source("modified >= ago(\"3 hours\")");
    assert!(ago.contains("__mt_dyn_"), "{ago}");
    assert!(!ago.contains(&crate::date::now_iso()), "{ago}");

    let stale = source("stale(30)");
    assert!(stale.contains("__mt_dyn_"), "{stale}");
    assert!(!stale.contains(&crate::date::days_ago_iso(30)), "{stale}");
}

/// A different config rebuilds the one compiled query: a view's filter, the
/// `contains()` default haystack, and a field's declared date atom all reach
/// the generated source.
#[test]
fn a_config_change_rebuilds_the_query() {
    let wip = sample();
    let mut done = sample();
    done.status.as_mut().unwrap().name = "done".to_owned();

    let mut first = Config::default();
    first.views.insert(
        "v".to_owned(),
        ViewSpec {
            filter: "status == \"wip\"".to_owned(),
            ..ViewSpec::default()
        },
    );
    let mut second = Config::default();
    second.views.insert(
        "v".to_owned(),
        ViewSpec {
            filter: "status == \"done\"".to_owned(),
            ..ViewSpec::default()
        },
    );
    let filter = Filter::parse("@v").unwrap();
    assert!(filter.matches(&wip, &first).unwrap());
    assert!(
        filter.matches(&done, &second).unwrap(),
        "the second config's view must be compiled"
    );

    let mut body = sample();
    body.body = "needle".to_owned();
    body.title = "Other".to_owned();
    let default = Config::default();
    let narrowed = parse_config("[ls]\ncontains-fields = [\"title\"]\n").unwrap();
    let filter = Filter::parse("contains(\"needle\")").unwrap();
    assert!(filter.matches(&body, &default).unwrap());
    assert!(
        !filter.matches(&body, &narrowed).unwrap(),
        "the narrowed contains() haystack must be compiled"
    );

    let mut due = sample();
    due.extras
        .insert("x-due".to_owned(), HVal::Str("2026-06-14".to_owned()));
    let date = parse_config("[tasks.fields.x-due]\ntype = \"date\"\n").unwrap();
    let text = parse_config("[tasks.fields.x-due]\ntype = \"string\"\n").unwrap();
    let filter = Filter::parse("x-due == \"2026-06-14T09:00:00\"").unwrap();
    assert!(
        filter.matches(&due, &date).unwrap(),
        "a date field truncates the literal"
    );
    assert!(
        !filter.matches(&due, &text).unwrap(),
        "a string field keeps the whole literal"
    );
}
