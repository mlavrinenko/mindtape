//! Which inputs a query keeps and which config changes invalidate it.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::tests::sample;
use super::{Filter, FilterError, prelude};
use crate::config::{Atom, Config, Shape};
use crate::model::Task;
use crate::parse_config;

/// A derived record reads as a Typst dictionary: its own length and key
/// membership work.
#[test]
fn a_derived_record_reads_as_a_dictionary() {
    let mut config = parse_config(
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
    assert!(filter_matches("goal.effect == \"helps\"", &task, &config));
    let filter = Filter::parse("derived.goal.effect == \"helps\"").unwrap();
    assert!(filter.matches(&task, &config).unwrap());
    config.tasks.collectors.first_mut().unwrap().returns = Shape::atom(Atom::String);
    assert!(matches!(
        filter.matches(&task, &config),
        Err(FilterError::UnknownField(_))
    ));
}

fn filter_matches(expr: &str, task: &Task, config: &Config) -> bool {
    Filter::parse(expr).unwrap().matches(task, config).unwrap()
}

#[test]
fn a_collector_guard_needs_only_one_field_and_no_helpers() {
    let config = parse_config("[dicts.verbs]\nvalues = ['add']\n").unwrap();
    let guard = prelude::select(&config, "not terminal", "", "");
    assert!(guard.module.is_empty());
    assert_eq!(guard.call.lines().count(), 1);
    assert!(guard.inputs.field("terminal"));
    assert!(guard.inputs.reads("task"));
    assert!(!guard.inputs.field("body"));
    for name in [
        "verbs",
        "__mt_old",
        "__mt_tasks",
        "__mt_today",
        "__mt_now_stamp",
    ] {
        assert!(!guard.inputs.reads(name), "{name}");
    }
}

#[test]
fn a_dictionary_key_named_tasks_does_not_require_a_loaded_set() {
    let filter = Filter::parse("(tasks: 1).tasks == 1").unwrap();
    assert!(filter.matches(&sample(), &Config::default()).unwrap());
    assert_eq!(filter.query_builds(), (0, 1));
}

#[test]
fn sparse_arguments_keep_the_clock_and_status_in_their_slots() {
    let filter = Filter::parse(
        "type(__mt_now) == str and __mt_terminal == terminal and type(now()) == datetime",
    )
    .unwrap();
    let mut task = sample();
    let config = Config::default();
    assert!(filter.matches(&task, &config).unwrap());
    task.status.as_mut().unwrap().name = "done".to_owned();
    assert!(filter.matches(&task, &config).unwrap());
    assert_eq!(filter.query_builds(), (0, 1));
}

#[test]
fn clones_reuse_the_query_until_a_nested_view_changes() {
    let mut config = parse_config(
        "[views.outer]\nfilter = '@inner and not terminal'\n\
         [views.inner]\nfilter = 'status_date != none and date(now()) != none'\n",
    )
    .unwrap();
    let filter = Filter::parse("@outer").unwrap();
    let cloned = filter.clone();
    let mut task = sample();
    assert!(filter.matches(&task, &config).unwrap());
    task.status.as_mut().unwrap().date = None;
    assert!(!cloned.matches(&task, &config).unwrap());
    assert_eq!(filter.query_builds(), (0, 1));

    config.views.get_mut("inner").unwrap().filter =
        "{\nlet row = task\nrow.at(\"tit\" + \"le\") == \"Add Auth\"\n}".to_owned();
    assert!(cloned.matches(&task, &config).unwrap());
    assert_eq!(filter.query_builds(), (0, 2));
}

#[test]
fn changing_the_allowed_units_rechecks_a_cached_filter() {
    let mut config = Config::default();
    let filter = Filter::parse("estimate.hours > 0").unwrap();
    assert!(filter.matches(&sample(), &config).unwrap());
    config.tasks.estimate.units = vec!["days".to_owned()];
    assert!(matches!(
        filter.matches(&sample(), &config),
        Err(FilterError::UnknownField(_))
    ));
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
