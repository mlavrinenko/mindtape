//! A config change must rebuild the compiled query per filter. A view's
//! filter and a field's declared type both reach the record. The `contains`
//! default haystack reaches the compiled query too.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::Filter;
use super::tests::sample;
use crate::config::{Config, ViewSpec};
use crate::model::Task;
use crate::parse_config;

/// A derived record reads as a Typst dictionary: its own length and key
/// membership work.
#[test]
fn a_derived_record_reads_as_a_dictionary() {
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
    assert!(
        filter_matches("derived.goal.len() > 0 and true", &task, &config),
        "a derived record reads its own dictionary"
    );
    assert!(
        filter_matches("\"effect\" in derived.goal and true", &task, &config),
        "membership reads a derived record key"
    );
}

fn filter_matches(expr: &str, task: &Task, config: &Config) -> bool {
    Filter::parse(expr).unwrap().matches(task, config).unwrap()
}

/// A different config rebuilds the compiled query. A view's filter and a
/// field's declared type both reach the record.
#[test]
fn a_config_change_rebuilds_the_query() {
    let wip = sample();
    let mut done = sample();
    done.status.as_mut().unwrap().name = "done".to_owned();

    let mut first = Config::default();
    first.views.insert(
        "v".to_owned(),
        ViewSpec {
            filter: "status != none and status.name == \"wip\"".to_owned(),
            ..ViewSpec::default()
        },
    );
    let mut second = Config::default();
    second.views.insert(
        "v".to_owned(),
        ViewSpec {
            filter: "status != none and status.name == \"done\"".to_owned(),
            ..ViewSpec::default()
        },
    );
    let filter = Filter::parse("@v").unwrap();
    assert!(filter.matches(&wip, &first).unwrap());
    assert!(
        filter.matches(&done, &second).unwrap(),
        "the second config's view must be compiled"
    );
}

/// A declared `date` slot reads as a `datetime`. A `string` slot keeps its
/// text.
#[test]
fn a_date_slot_reads_as_a_datetime_and_a_string_slot_as_text() {
    let mut due = sample();
    due.extras
        .insert("x-due".to_owned(), HVal::Str("2026-06-14".to_owned()));
    let date = parse_config("[tasks.fields.x-due]\ntype = \"date\"\n").unwrap();
    let text = parse_config("[tasks.fields.x-due]\ntype = \"string\"\n").unwrap();
    assert!(
        Filter::parse("x-due == datetime(year: 2026, month: 6, day: 14)")
            .unwrap()
            .matches(&due, &date)
            .unwrap(),
        "a date slot reads a datetime"
    );
    assert!(
        Filter::parse("x-due == \"2026-06-14\"")
            .unwrap()
            .matches(&due, &text)
            .unwrap(),
        "a string slot keeps its text"
    );
}
