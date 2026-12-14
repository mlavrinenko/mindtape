//! `modified`, the task file's mtime as a filter field. A timestamp compares
//! with an instant. A bare date compares with a day. Each side keeps its own
//! `datetime` shape.
#![allow(clippy::unwrap_used)]

use super::tests::{hit, sample};

/// `modified` is a local timestamp. `date(modified)` names its day, so `>=
/// datetime.today()` is today, and `>= ago("1 day")` with `< now()` is
/// yesterday.
#[test]
fn modified_compares_against_today_and_ago() {
    let today = crate::date::today_iso();
    let yesterday = crate::date::days_ago_iso(1);

    let mut today_task = sample();
    today_task.modified = Some(format!("{today}T09:30:00"));
    assert!(hit(
        "date(modified) >= datetime.today() and true",
        &today_task
    ));
    assert!(!hit(
        "date(modified) < datetime.today() and true",
        &today_task
    ));

    let mut yesterday_task = sample();
    yesterday_task.modified = Some(format!("{yesterday}T23:59:59"));
    assert!(!hit(
        "date(modified) >= datetime.today() and true",
        &yesterday_task
    ));
    assert!(hit(
        "date(modified) < datetime.today() and true",
        &yesterday_task
    ));
    assert!(hit(
        "modified >= ago(\"1 day\") and modified < now() and true",
        &yesterday_task
    ));

    let mut old_task = sample();
    old_task.modified = Some(format!("{}T00:00:00", crate::date::days_ago_iso(2)));
    assert!(!hit("modified >= ago(\"1 day\") and true", &old_task));

    let mut no_file = sample();
    no_file.modified = None;
    assert!(hit("modified == none and true", &no_file));
    assert!(!hit(
        "date(modified) != none and date(modified) >= datetime.today() and true",
        &no_file
    ));
}

/// A date-only `modified` compares as a day, the spelling that replaces the
/// old `ago("1 day")` boundary.
#[test]
fn a_date_threshold_reads_as_a_datetime() {
    let mut recent = sample();
    recent.modified = Some(crate::date::days_ago_iso(2));
    assert!(hit(
        "modified > datetime.today() - duration(days: 30) and true",
        &recent
    ));

    let mut old = sample();
    old.modified = Some(crate::date::days_ago_iso(40));
    assert!(!hit(
        "modified > datetime.today() - duration(days: 30) and true",
        &old
    ));
}

/// A clock-unit `ago()` names an instant, and a timestamp keeps its time of
/// day. `modified >= ago("3 hours")` is the last three hours, not today.
#[test]
fn a_clock_span_ago_keeps_its_time_of_day() {
    let mut recent = sample();
    recent.modified = Some(crate::date::ago_iso("1 hour").unwrap());
    assert!(hit("modified >= ago(\"3 hours\") and true", &recent));

    let mut older = sample();
    older.modified = Some(crate::date::ago_iso("5 hours").unwrap());
    assert!(!hit("modified >= ago(\"3 hours\") and true", &older));
}
