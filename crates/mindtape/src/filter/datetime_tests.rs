//! A declared `date-time` field, and the `date` field beside it: the two rules
//! that make a timestamp compare as an instant rather than as text.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::Filter;
use super::tests::sample;
use crate::config::{Config, parse_config};
use crate::model::Task;

/// A `date` field and a `date-time` leaf inside a record, the two formats a
/// comparison reads.
const CONFIG: &str = "[tasks.fields.x-due]\n\
    type = { type = \"string\", format = \"date\" }\n\n\
    [tasks.fields.x-reviewed]\n\
    type = { type = \"object\", properties = { at = { type = \"string\", format = \"date-time\" } } }\n";

fn config() -> Config {
    parse_config(CONFIG).unwrap()
}

/// [`sample`] carrying `x-due` and `x-reviewed.at`.
fn task(due: &str, reviewed: &str) -> Task {
    let mut task = sample();
    task.extras.extend([
        ("x-due".to_owned(), HVal::Str(due.to_owned())),
        (
            "x-reviewed".to_owned(),
            HVal::Dict(BTreeMap::from([(
                "at".to_owned(),
                HVal::Str(reviewed.to_owned()),
            )])),
        ),
    ]);
    task
}

fn hit(expr: &str, task: &Task) -> bool {
    Filter::parse(expr)
        .unwrap()
        .matches(task, &config())
        .unwrap()
}

/// A `date-time` field is an instant, not text: a review at 08:00 is after the
/// start of its day and before 09:00 that day.
#[test]
fn a_date_time_field_orders_as_an_instant() {
    let task = task("2026-12-09", "2026-12-09T08:00:00");
    assert!(hit(
        "x-reviewed.at > datetime(year: 2026, month: 12, day: 9, hour: 0, minute: 0, second: 0)",
        &task
    ));
    assert!(hit(
        "x-reviewed.at < datetime(year: 2026, month: 12, day: 9, hour: 9, minute: 0, second: 0)",
        &task
    ));
    assert!(hit(
        "x-reviewed.at == datetime(year: 2026, month: 12, day: 9, hour: 8, minute: 0, second: 0)",
        &task
    ));
    // A literal at midnight reads as the start of the day, so the same day
    // is not before it.
    assert!(hit(
        "x-reviewed.at >= datetime(year: 2026, month: 12, day: 9, hour: 0, minute: 0, second: 0)",
        &task
    ));
    assert!(!hit(
        "x-reviewed.at < datetime(year: 2026, month: 12, day: 9, hour: 0, minute: 0, second: 0)",
        &task
    ));
}

/// An instant and a bare date are different `datetime` kinds, so Typst refuses
/// to order them rather than reading the date as midnight.
#[test]
fn a_bare_date_does_not_order_against_an_instant() {
    let task = task("2026-12-09", "2026-12-09T08:00:00");
    let err = Filter::parse("x-reviewed.at < datetime(year: 2026, month: 12, day: 9)")
        .unwrap()
        .matches(&task, &config())
        .unwrap_err();
    assert!(err.to_string().contains("cannot compare"), "{err}");
}

/// `now()` is an instant too, so a timestamp long past is before it. The case
/// this task exists for: a review at 08:00 on the day `now()` reads is before
/// `now()`. A text compare against a bare date reads it as after.
#[test]
fn now_reads_as_an_instant_against_a_date_time_field() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(hit("x-reviewed.at < now() and true", &task));
    assert!(!hit("x-reviewed.at > now() and true", &task));
}

/// A `date` field compares the day both sides name, so `x-due ==
/// datetime.today()` holds on the due day and `x-due < datetime.today()`
/// still means overdue.
#[test]
fn a_date_field_compares_the_day() {
    let today = crate::date::today_iso();
    let due_today = task(&today, "2000-01-01T08:00:00");
    assert!(hit("x-due == datetime.today()", &due_today));
    assert!(hit("x-due <= datetime.today()", &due_today));
    assert!(!hit("x-due < datetime.today()", &due_today));

    let overdue = task("2000-01-01", "2000-01-01T08:00:00");
    assert!(hit("x-due < datetime.today()", &overdue));
    assert!(!hit("x-due == datetime.today()", &overdue));
}

/// A `date` field compares any day literal, not just today.
#[test]
fn a_date_field_compares_a_day_literal() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(hit(
        "x-due == datetime(year: 2026, month: 12, day: 9)",
        &task
    ));
    assert!(hit(
        "x-due <= datetime(year: 2026, month: 12, day: 9)",
        &task
    ));
    assert!(!hit(
        "x-due < datetime(year: 2026, month: 12, day: 9)",
        &task
    ));
}

/// A `date-time` field orders against a number as its own text, which is the
/// one place the old and new spellings still agree on a coercion.
#[test]
fn a_date_time_field_orders_against_a_number_as_text() {
    let task = task("2026-12-09", "2026-12-09T08:00:00");
    assert!(hit("x-reviewed.at.display() < str(topo)", &task));
}

/// A field with no date format keeps comparing as text, so a timestamp literal
/// is not truncated for it.
#[test]
fn a_plain_string_field_keeps_comparing_as_text() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(!hit("title == \"Add AuthT00:00:00\" and true", &task));
    assert!(hit("title < \"Add AuthT00:00:00\" and true", &task));
}
