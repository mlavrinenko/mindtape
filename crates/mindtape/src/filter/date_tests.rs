//! `date()`, the date part of a date or timestamp field or literal.
#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::{hit, sample};
use crate::config::Config;
use crate::model::Status;

/// A timestamp and a date never compare equal, and `date()` closes the gap.
#[test]
fn date_reads_the_date_part_of_a_timestamp() {
    let mut task = sample();
    task.status = Some(Status {
        name: "done".to_owned(),
        date: Some("2026-06-14".to_owned()),
        note: None,
    });
    task.modified = Some("2026-06-14T09:30:00".to_owned());

    assert!(!hit("modified == status.date", &task));
    assert!(hit("date(modified) == status.date", &task));
    assert!(hit("date(modified) >= \"2026-06-14\"", &task));
    assert!(!hit("date(modified) > \"2026-06-14\"", &task));

    task.modified = Some("2026-06-15T00:00:00".to_owned());
    assert!(!hit("date(modified) == status.date", &task));
    assert!(hit("date(modified) != status.date", &task));
}

/// A literal works too, and both sides may be a `date()` call.
#[test]
fn date_reads_a_literal_and_both_sides() {
    let mut task = sample();
    task.modified = Some("2026-06-14T23:59:59".to_owned());
    for expr in [
        "date(\"2026-12-03T14:32:07\") == \"2026-12-03\"",
        "date(\"2026-12-03\") == \"2026-12-03\"",
        "date(\"2026-12-03\") < \"2026-12-04\"",
        "date(modified) == date(status.date)",
    ] {
        assert!(hit(expr, &task), "{expr}");
    }
}

/// A task with no mtime has no date part. The missing-field rule then applies
/// as it does to `modified` itself.
#[test]
fn date_of_a_missing_field_is_missing() {
    let task = sample();
    assert!(hit("date(modified) != \"2026-06-14\"", &task));
    assert!(!hit("date(modified) == \"2026-06-14\"", &task));
    assert!(!hit("date(modified) < \"2026-06-14\"", &task));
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
        "date(title) == \"2026-06-14\"",
        "date(\"wip\") == \"2026-06-14\"",
        "date(priority) == \"2026-06-14\"",
        "date() == \"2026-06-14\"",
        "date(now()) == \"2026-06-14\"",
    ] {
        assert!(refused(expr).contains("date()"), "{expr}");
    }
    assert!(refused("date(modified)").contains("not a condition"));
}
