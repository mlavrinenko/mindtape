//! Field-scoped validation: a single field's required/scale/enum/format
//! constraints, in isolation from the cross-task concerns (status
//! reachability, link resolution, id uniqueness) covered in
//! `validate/tests.rs`. Shares that file's `config()`/`task()` fixtures.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use super::tests::{config, flags, on_field, task};
use super::{Violation, validate};
use crate::config::value_type::{Atom, Shape};
use crate::config::{Config, FieldConfig, Requirement};
use crate::model::Task;
use crate::model::marker::ShapeError;
use crate::test_support::{set_kind, valued_field};
use typst_harvest::HVal;

/// Validates one task of `status`, built by `task()` then edited by `edit`,
/// against `config()`.
fn violations_after(status: &str, edit: impl FnOnce(&mut Task)) -> Vec<Violation> {
    let mut item = task("a", status);
    edit(&mut item);
    validate(&[item], &config())
}

#[test]
fn terminal_task_skips_required() {
    let mut item = task("a", "done");
    item.estimate = BTreeMap::new();
    assert!(validate(&[item], &config()).is_empty());
}

#[test]
fn flags_unknown_estimate_unit() {
    let violations = violations_after("wip", |item| {
        item.estimate = BTreeMap::from([("fortnights".to_owned(), 2.0)]);
    });
    assert!(flags(&violations, "estimate", "fortnights"));
}

#[test]
fn terminal_task_keeps_a_retired_estimate_unit() {
    let violations = violations_after("done", |item| {
        item.estimate = BTreeMap::from([("fortnights".to_owned(), 2.0)]);
    });
    assert!(
        !on_field(&violations, "estimate"),
        "a terminal task should keep whatever unit it was estimated in, got: {violations:?}"
    );
}

#[test]
fn flags_marker_shape_error_regardless_of_config() {
    let mut item = task("a", "wip");
    item.shape_errors = vec![ShapeError {
        field: "tags".to_owned(),
        message: "expected an array, found a string".to_owned(),
    }];
    let violations = validate(&[item], &Config::default());
    assert!(flags(&violations, "tags", "expected an array"));
}

#[test]
fn flags_disallowed_tag() {
    let violations = violations_after("wip", |item| item.tags = vec!["frontend".to_owned()]);
    assert!(on_field(&violations, "tags"));
}

/// What the one violation on `tags` says an unknown tag could have been, for a
/// task holding `tags` against `config()`'s `["backend"]`.
fn unknown_tag(tags: &[&str]) -> crate::Unknown {
    let violations = violations_after("wip", |item| {
        item.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
    });
    let hit = violations
        .iter()
        .find(|v| v.field == "tags")
        .expect("disallowed tag must be flagged");
    hit.unknown
        .clone()
        .expect("the violation carries the choices")
}

#[test]
fn disallowed_tag_near_miss_offers_a_suggestion() {
    let unknown = unknown_tag(&["backendd"]);
    assert_eq!(unknown.nearest.as_deref(), Some("backend"));
    assert_eq!(unknown.names, ["backend"]);
}

#[test]
fn disallowed_tag_far_miss_omits_the_suggestion() {
    let unknown = unknown_tag(&["frontend"]);
    assert_eq!(unknown.nearest, None);
    assert_eq!(unknown.names, ["backend"]);
}

#[test]
fn flags_disallowed_derived_tag() {
    let violations = violations_after("wip", |item| {
        item.derived_tags = vec!["marketing".to_owned()];
    });
    let hit = violations
        .iter()
        .find(|v| v.field == "tags")
        .expect("derived tag outside the allow-list must be flagged");
    assert!(hit.message.contains("derived from folder"));
    assert_eq!(hit.unknown.as_ref().unwrap().names, ["backend"]);
}

#[test]
fn disallowed_derived_tag_near_miss_suggests_the_allowed_tag() {
    let violations = violations_after("wip", |item| item.derived_tags = vec!["backedn".to_owned()]);
    let hit = violations
        .iter()
        .find(|v| v.field == "tags")
        .expect("derived tag outside the allow-list must be flagged");
    let unknown = hit.unknown.as_ref().unwrap();
    assert_eq!(unknown.nearest.as_deref(), Some("backend"));
}

#[test]
fn terminal_task_keeps_a_dropped_tag() {
    let violations = violations_after("done", |item| item.tags = vec!["frontend".to_owned()]);
    assert!(
        !on_field(&violations, "tags"),
        "a terminal task should keep whatever tag it was filed with, got: {violations:?}"
    );
}

#[test]
fn terminal_task_keeps_a_dropped_derived_tag() {
    let violations = violations_after("done", |item| {
        item.derived_tags = vec!["marketing".to_owned()];
    });
    assert!(
        !on_field(&violations, "tags"),
        "a terminal task should keep whatever tag its folder derived, got: {violations:?}"
    );
}

fn kind_config() -> Config {
    let mut cfg = config();
    cfg.tasks.fields.insert(
        "x-kind".into(),
        FieldConfig {
            required: Requirement::Expr("not terminal".to_owned()),
            ..valued_field(Shape::atom(Atom::String), &["bug", "feature"])
        },
    );
    cfg
}

#[test]
fn kind_missing_required_flags_on_non_terminal() {
    let mut t = task("a", "wip");
    set_kind(&mut t, None);
    assert!(on_field(&validate(&[t], &kind_config()), "x-kind"));
}

#[test]
fn kind_missing_required_skips_on_terminal() {
    let mut t = task("a", "done");
    set_kind(&mut t, None);
    assert!(!on_field(&validate(&[t], &kind_config()), "x-kind"));
}

#[test]
fn kind_allowed_value_passes() {
    let mut t = task("a", "wip");
    set_kind(&mut t, Some("feature"));
    assert!(!on_field(&validate(&[t], &kind_config()), "x-kind"));
}

#[test]
fn kind_disallowed_value_flags() {
    let mut t = task("a", "wip");
    set_kind(&mut t, Some("chore"));
    assert!(on_field(&validate(&[t], &kind_config()), "x-kind"));
}

fn assignee_config() -> Config {
    let mut cfg = config();
    let mut field = valued_field(Shape::atom(Atom::String), &["ada", "lin"]);
    field.required = Requirement::Expr("not terminal".to_owned());
    cfg.tasks.fields.insert("x-assignee".into(), field);
    cfg
}

#[test]
fn assignee_missing_required_flags_on_non_terminal() {
    let mut t = task("a", "wip");
    t.extras.remove("x-assignee");
    let violations = validate(&[t], &assignee_config());
    assert!(
        flags(&violations, "x-assignee", "missing"),
        "{violations:?}"
    );
}

#[test]
fn assignee_missing_required_skips_on_terminal() {
    let mut t = task("a", "done");
    t.extras.remove("x-assignee");
    assert!(!on_field(&validate(&[t], &assignee_config()), "x-assignee"));
}

#[test]
fn assignee_allowed_value_passes() {
    let mut t = task("a", "wip");
    t.extras
        .insert("x-assignee".into(), HVal::Str("ada".into()));
    assert!(!on_field(&validate(&[t], &assignee_config()), "x-assignee"));
}

#[test]
fn assignee_disallowed_value_flags() {
    let mut t = task("a", "wip");
    t.extras
        .insert("x-assignee".into(), HVal::Str("eve".into()));
    let violations = validate(&[t], &assignee_config());
    assert!(flags(&violations, "x-assignee", "eve"), "{violations:?}");
}
