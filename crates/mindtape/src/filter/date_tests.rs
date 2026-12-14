//! A date field reads as a Typst `datetime`, and `date()` gives the day part
//! as one. A timestamp and a bare date are different `datetime` values.
//! Equality between them is false. Ordering reads the day both name.
#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::{hit, sample};
use crate::config::Config;
use crate::model::Status;

/// A timestamp and a date never compare equal. A date-only value does.
#[test]
fn a_timestamp_and_a_date_are_not_equal() {
    let mut task = sample();
    task.status = Some(Status {
        name: "done".to_owned(),
        date: Some("2026-06-14".to_owned()),
        note: None,
    });
    task.modified = Some("2026-06-14T09:30:00".to_owned());

    assert!(!hit("modified == status.date and true", &task));
    assert!(hit("modified != status.date and true", &task));

    task.modified = Some("2026-06-14".to_owned());
    assert!(hit("modified == status.date and true", &task));
    assert!(hit(
        "modified >= datetime(year: 2026, month: 6, day: 14) and true",
        &task
    ));
    assert!(!hit(
        "modified > datetime(year: 2026, month: 6, day: 14) and true",
        &task
    ));

    task.modified = Some("2026-06-15T00:00:00".to_owned());
    assert!(!hit("modified == status.date and true", &task));
    assert!(hit("modified != status.date and true", &task));
}

/// `date()` reads the day part of a timestamp as a `datetime`, so it compares
/// with a day literal.
#[test]
fn date_reads_the_date_part_of_a_timestamp() {
    let mut task = sample();
    task.status = Some(Status {
        name: "done".to_owned(),
        date: Some("2026-06-14".to_owned()),
        note: None,
    });
    task.modified = Some("2026-06-14T09:30:00".to_owned());

    assert!(hit(
        "date(modified) == datetime(year: 2026, month: 6, day: 14) and true",
        &task
    ));
    assert!(hit(
        "date(modified) >= datetime(year: 2026, month: 6, day: 14) and true",
        &task
    ));
    assert!(!hit(
        "date(modified) > datetime(year: 2026, month: 6, day: 14) and true",
        &task
    ));
    assert!(hit(
        "date(modified) != datetime(year: 2026, month: 6, day: 15) and true",
        &task
    ));
}

/// A literal works too, and both sides may be a `date()` call.
#[test]
fn date_reads_a_literal_and_both_sides() {
    let mut task = sample();
    task.modified = Some("2026-06-14T23:59:59".to_owned());
    for expr in [
        "date(\"2026-12-03T14:32:07\") == \"2026-12-03\" and true",
        "date(\"2026-12-03\") == \"2026-12-03\" and true",
        "date(\"2026-12-03\") < \"2026-12-04\" and true",
        "date(modified) == date(status.date) and true",
    ] {
        assert!(hit(expr, &task), "{expr}");
    }
}

/// A task with no mtime has no date part. The missing-field rule then applies
/// as it does to `modified` itself: unequal to a literal, and ordering only
/// behind a presence guard.
#[test]
fn date_of_a_missing_field_is_missing() {
    let task = sample();
    assert!(hit("date(modified) != \"2026-06-14\" and true", &task));
    assert!(!hit("date(modified) == \"2026-06-14\" and true", &task));
    assert!(!hit(
        "date(modified) != none and date(modified) < \"2026-06-14\" and true",
        &task
    ));
}

/// `date()` refuses a value that is neither a date nor a timestamp, and the
/// error says so. A call or a missing argument fails the same way. In boolean
/// position the error reports the type and points at the comparison that
/// reads it.
#[test]
fn date_refuses_what_it_cannot_read() {
    let refused = |expr: &str| {
        Filter::parse(expr)
            .unwrap()
            .matches(&sample(), &Config::default())
            .unwrap_err()
            .to_string()
    };
    for expr in [
        "date(title) == \"2026-06-14\" and true",
        "date(\"wip\") == \"2026-06-14\" and true",
        "date(topo) == \"2026-06-14\" and true",
    ] {
        assert!(refused(expr).contains("date"), "{expr}");
    }
    assert!(!refused("date() == \"2026-06-14\" and true").is_empty());
}

/// Typst reads an instant, so `date(now())` is today's date rather than the
/// old walk's refusal.
#[test]
fn date_of_now_is_today() {
    assert!(hit("date(now()) == datetime.today() and true", &sample()));
}
