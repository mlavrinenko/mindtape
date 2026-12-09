//! `modified`, the task file's mtime as a filter field.
#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::{hit, sample};
use crate::config::Config;

/// `modified` is a local timestamp, so a date boundary is a prefix compare:
/// `>= now()` is today, and `>= ago("1 day") && < now()` is yesterday.
#[test]
fn modified_compares_against_now_and_ago() {
    let today = crate::date::today_iso();
    let yesterday = crate::date::days_ago_iso(1);

    let mut today_task = sample();
    today_task.modified = Some(format!("{today}T09:30:00"));
    assert!(hit("modified >= now()", &today_task));
    assert!(!hit("modified < now()", &today_task));

    let mut yesterday_task = sample();
    yesterday_task.modified = Some(format!("{yesterday}T23:59:59"));
    assert!(!hit("modified >= now()", &yesterday_task));
    assert!(hit("modified < now()", &yesterday_task));
    assert!(hit(
        "modified >= ago(\"1 day\") && modified < now()",
        &yesterday_task
    ));

    let mut old_task = sample();
    old_task.modified = Some(format!("{}T00:00:00", crate::date::days_ago_iso(2)));
    assert!(!hit("modified >= ago(\"1 day\")", &old_task));

    let mut no_file = sample();
    no_file.modified = None;
    assert!(hit("miss(modified)", &no_file));
    assert!(!hit("modified >= now()", &no_file));
}

/// A clock-unit `ago()` names an instant, so a `date` field does not truncate
/// it: `modified >= ago("3 hours")` is the last three hours, not today.
#[test]
fn a_clock_span_ago_keeps_its_time_of_day() {
    let mut recent = sample();
    recent.modified = Some(crate::date::ago_iso("1 hour").unwrap());
    assert!(hit("modified >= ago(\"3 hours\")", &recent));

    let mut older = sample();
    older.modified = Some(crate::date::ago_iso("5 hours").unwrap());
    assert!(!hit("modified >= ago(\"3 hours\")", &older));
}

/// `ago()` without a duration reports the shape it wants.
#[test]
fn ago_without_a_duration_is_refused() {
    let filter = Filter::parse("modified >= ago()").unwrap();
    let err = filter.matches(&sample(), &Config::default()).unwrap_err();
    assert!(
        err.to_string().contains("ago() takes one duration"),
        "{err}"
    );
}
