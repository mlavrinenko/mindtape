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
    assert!(hit("x-reviewed.at > \"2026-12-09\"", &task));
    assert!(hit("x-reviewed.at < \"2026-12-09T09:00:00\"", &task));
    assert!(hit("x-reviewed.at == \"2026-12-09T08:00:00\"", &task));
    // A bare date reads as its start of day, so the same day is not before it.
    assert!(!hit("x-reviewed.at < \"2026-12-09\"", &task));
    assert!(!hit("x-reviewed.at <= \"2026-12-09\"", &task));
}

/// `now()` is an instant too, so a timestamp long past is before it. The case
/// this task exists for: a review at 08:00 on the day `now()` reads is before
/// `now()`. A text compare against a bare date reads it as after.
#[test]
fn now_reads_as_an_instant_against_a_date_time_field() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(hit("x-reviewed.at < now()", &task));
    assert!(!hit("x-reviewed.at > now()", &task));
}

/// A `date` field truncates a `date-time` literal to its date, so `x-due ==
/// now()` holds on the due day and `x-due < now()` still means overdue.
#[test]
fn a_date_field_truncates_a_date_time_literal() {
    let today = crate::date::today_iso();
    let due_today = task(&today, "2000-01-01T08:00:00");
    assert!(hit("x-due == now()", &due_today));
    assert!(hit("x-due <= now()", &due_today));
    assert!(!hit("x-due < now()", &due_today));

    let overdue = task("2000-01-01", "2000-01-01T08:00:00");
    assert!(hit("x-due < now()", &overdue));
    assert!(!hit("x-due == now()", &overdue));
}

/// The truncation reads any `date-time` literal, not just `now()`.
#[test]
fn a_date_field_truncates_an_explicit_timestamp() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(hit("x-due == \"2026-12-09T08:00:00\"", &task));
    assert!(hit("x-due <= \"2026-12-09T08:00:00\"", &task));
    assert!(!hit("x-due < \"2026-12-09T08:00:00\"", &task));
}

/// A number on the right side is text, and the field's atom still applies. A
/// `date-time` field orders against a count as its own text.
#[test]
fn a_date_time_field_orders_against_a_number_as_text() {
    let task = task("2026-12-09", "2026-12-09T08:00:00");
    assert!(hit("x-reviewed.at < topo", &task));
}

/// A field with no date format keeps comparing as text, so a timestamp literal
/// is not truncated for it.
#[test]
fn a_plain_string_field_keeps_comparing_as_text() {
    let task = task("2026-12-09", "2000-01-01T08:00:00");
    assert!(!hit("title == \"Add AuthT00:00:00\"", &task));
    assert!(hit("title < \"Add AuthT00:00:00\"", &task));
}
