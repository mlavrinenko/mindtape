#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::check_all;
use crate::config::Config;
use crate::recur::{PeriodUnit, Recur, RecurConfig, Rule};
use crate::test_support::bare_task;
use crate::validate::Violation;

fn weekly_recur() -> Recur {
    Recur {
        rule: Rule::Period {
            unit: PeriodUnit::Weeks,
            value: 1,
            weekdays: vec![],
            start: None,
        },
        anchor: None,
        until: None,
        count: None,
        materialize: None,
    }
}

/// A config that declares `x-due` as `ty`, the field `[tasks.recur] due-field`
/// names by default.
fn config_with_due_field(ty: &str) -> Config {
    crate::config::parse_config(&format!("[tasks.fields.x-due]\ntype = \"{ty}\"\n")).unwrap()
}

/// A weekly recurrence anchored on `"due"`, the anchor that reads the
/// configured field.
fn due_anchored() -> Recur {
    Recur {
        anchor: Some("due".to_owned()),
        ..weekly_recur()
    }
}

/// The violations `recur` draws in `config`.
fn violations(recur: Recur, config: &Config) -> Vec<Violation> {
    let mut task = bare_task("t");
    task.recur = Some(recur);
    let mut out: Vec<Violation> = Vec::new();
    check_all(&task, config, &mut out);
    out
}

#[test]
fn task_without_recur_is_untouched() {
    let task = bare_task("t");
    let config = Config::default();
    let mut out: Vec<Violation> = Vec::new();
    check_all(&task, &config, &mut out);
    assert!(out.is_empty());
}

#[test]
fn task_with_valid_recur_is_clean() {
    assert!(violations(weekly_recur(), &Config::default()).is_empty());
}

#[test]
fn task_with_recur_disabled_by_config_is_flagged() {
    let mut config = Config::default();
    config.tasks.recur = RecurConfig {
        enabled: false,
        ..RecurConfig::default()
    };
    let out = violations(weekly_recur(), &config);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].field, "recur");
    assert!(out[0].message.contains("disabled"));
}

/// The `"due"` anchor reads the field `[tasks.recur] due-field` names, so a
/// project that never declares it fails `mt check` with a message that points
/// at the key fixing it.
#[test]
fn a_due_anchor_without_the_declared_field_is_flagged() {
    let out = violations(due_anchored(), &Config::default());
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].field, "recur");
    assert!(
        out[0].message.contains("tasks.recur.due-field"),
        "the message must name the key that fixes it: {}",
        out[0].message
    );
}

#[test]
fn a_due_anchor_with_the_declared_date_field_is_clean() {
    let config = config_with_due_field("date");
    assert!(violations(due_anchored(), &config).is_empty());
}

/// A field declared as something other than a date is not an anchor: the
/// `"due"` anchor needs a date to count from.
#[test]
fn a_due_anchor_on_a_non_date_field_is_flagged() {
    let config = config_with_due_field("string");
    let out = violations(due_anchored(), &config);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].message.contains("tasks.recur.due-field"));
}

/// `effective_anchor` resolves every `rrule(...)` to `"due"`. An rrule task
/// meets the same declared-field rule even when it writes no `anchor`.
#[test]
fn an_rrule_anchor_is_held_to_the_declared_field() {
    let recur = Recur {
        rule: Rule::Rrule {
            raw: "FREQ=MONTHLY;BYDAY=1MO".to_owned(),
        },
        ..weekly_recur()
    };
    let mut config = Config::default();
    config.tasks.recur.rrule = true;
    let out = violations(recur, &config);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].message.contains("tasks.recur.due-field"));
}

/// A completion-anchored task doesn't read a date field, so it stays clean in
/// a project that declares none.
#[test]
fn a_completion_anchor_needs_no_declared_field() {
    assert!(violations(weekly_recur(), &Config::default()).is_empty());
}
