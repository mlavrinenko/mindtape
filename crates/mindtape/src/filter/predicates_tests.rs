//! Presence, staleness and the default-haystack fold in their Typst spelling:
//! `!= none` / `== none`, `.len()`, `stale(N)`, and an `or` over the fields
//! `[ls] contains-fields` names. Lives in a child module so it shares
//! `sample()` / `hit()` with the parent without duplicating them.
#![allow(clippy::unwrap_used)]

use super::contains::default_contains;
use super::{hit, hit_with, sample};
use crate::config::Config;
use crate::filter::{Filter, FilterError};
use crate::parse_config;

fn err(expr: &str, task: &crate::model::Task, config: &Config) -> FilterError {
    Filter::parse(expr)
        .unwrap()
        .matches(task, config)
        .unwrap_err()
}

#[test]
fn estimate_is_presence_only() {
    let task = sample();
    assert!(hit("estimate != none and true", &task));
    assert!(!hit("estimate == none and true", &task));
    // The opaque estimate dict has no scalar; comparison is rejected.
    assert!(
        Filter::parse("estimate > 4 and true")
            .unwrap()
            .matches(&task, &Config::default())
            .is_err()
    );
}

#[test]
fn presence_functions() {
    let task = sample();
    assert!(hit("title != none and true", &task));
    assert!(hit("start == none and true", &task));
    assert!(!hit("start != none and true", &task));
    assert!(hit("tags.len() > 0 and true", &task));
}

#[test]
fn stale_without_reviewed_uses_status_date() {
    let mut task = sample();
    // Use a clearly old status date so the test is not time-sensitive.
    if let Some(ref mut s) = task.status {
        s.date = Some("2020-01-01".to_owned());
    }
    assert!(hit("stale(1) and true", &task));
}

#[test]
fn stale_with_recent_reviewed_is_not_stale() {
    let mut task = sample();
    task.reviewed = Some(crate::date::today_iso());
    assert!(!hit("stale(1) and true", &task));
}

#[test]
fn stale_with_old_reviewed_is_stale() {
    let mut task = sample();
    task.reviewed = Some("2020-01-01".to_owned());
    assert!(hit("stale(1) and true", &task));
}

#[test]
fn stale_bad_arg_errors() {
    let task = sample();
    assert!(
        Filter::parse("stale(not_a_number) and true")
            .unwrap()
            .matches(&task, &Config::default())
            .is_err()
    );
}

#[test]
fn default_haystack_matches_title_or_id() {
    // Guards against `||` → `&&` in the configured default haystack fold.
    let mut task = sample();
    task.id = "mod-001".to_owned();
    task.title = "Auth Module".to_owned();
    // "auth" in title, not in id — `or` gives true, `and` gives false.
    assert!(hit(&default_contains("auth", &Config::default()), &task));
}

#[test]
fn has_tags_distinguishes_each_negation() {
    // Guards against deletion of a `!` in the old presence fold.
    // The expression is `tags.len() > 0`, where `tags` is authored plus
    // derived tags.
    let mut task = sample();
    // Non-empty tags, empty derived → true (catches the first branch lost)
    task.tags = vec!["backend".to_owned()];
    task.derived_tags = Vec::new();
    assert!(hit("tags.len() > 0 and true", &task));
    // Empty tags, non-empty derived → true (catches the second branch lost)
    task.tags = Vec::new();
    task.derived_tags = vec!["frontend".to_owned()];
    assert!(hit("tags.len() > 0 and true", &task));
    // Both empty → false
    task.tags = Vec::new();
    task.derived_tags = Vec::new();
    assert!(!hit("tags.len() > 0 and true", &task));
}

#[test]
fn stale_with_reviewed_at_exact_threshold_is_not_stale() {
    // Guards against `<` → `<=` in the reviewed branch of `is_stale`.
    // When reviewed equals days_ago_iso(days), real `<` returns false but
    // mutant `<=` returns true.
    let mut task = sample();
    task.reviewed = Some(crate::date::days_ago_iso(1));
    assert!(!hit("stale(1) and true", &task));
}

#[test]
fn stale_with_status_at_exact_threshold_is_not_stale() {
    // Guards against `<` → `<=` in the status-date branch of `is_stale`.
    let mut task = sample();
    task.reviewed = None;
    if let Some(ref mut s) = task.status {
        s.date = Some(crate::date::days_ago_iso(1));
    }
    assert!(!hit("stale(1) and true", &task));
}

/// A name follows Typst's identifier rule: a `-` between name characters is
/// part of it, so an `x-<ns>` slot is nameable as a presence test.
#[test]
fn a_kebab_case_extension_slot_is_one_name() {
    let cfg = parse_config("[tasks.fields.x-goals]\ntype = \"number\"\n").unwrap();
    let mut task = sample();
    assert!(!hit_with("x-goals != none and true", &task, &cfg));
    assert!(hit_with("x-goals == none and true", &task, &cfg));
    task.extras
        .insert("x-goals".to_owned(), typst_harvest::HVal::Int(1));
    assert!(hit_with("x-goals != none and true", &task, &cfg));
}

fn with_unit(unit: &str, value: f64) -> crate::model::Task {
    let mut task = sample();
    task.estimate.insert(unit.to_owned(), value);
    task
}

#[test]
fn an_estimate_unit_compares_as_a_number() {
    let task = with_unit("src-files", 5.0);
    assert!(hit("estimate.src-files > 3 and true", &task));
    assert!(!hit("estimate.src-files > 5 and true", &task));
    assert!(hit("estimate.hours == 8 and true", &task));
}

/// An absent unit is an absent value: unequal to every literal, ordered
/// against none only after a `!= none` guard. A unit reads through `.at`, so
/// an absent key is `none` rather than a dictionary lookup error.
#[test]
fn an_absent_estimate_unit_is_missing() {
    let task = sample();
    let unit = r#"estimate.at("src-files", default: none)"#;
    assert!(!hit(&format!("{unit} != none and {unit} > 0"), &task));
    assert!(!hit(&format!("{unit} != none and {unit} <= 0"), &task));
    assert!(hit(&format!("{unit} != 0 and true"), &task));
    assert!(!hit(&format!("{unit} != none and true"), &task));
    assert!(hit(
        &format!("{unit} != none and true"),
        &with_unit("src-files", 1.0)
    ));
    assert!(hit(&format!("{unit} == none and true"), &task));
}

/// A unit outside a declared `[tasks.estimate] units` is an unknown field. With
/// no allow-list, any unit name reads.
#[test]
fn an_undeclared_estimate_unit_is_an_unknown_field() {
    let config = parse_config("[tasks.estimate]\nunits = [\"hours\"]\n").unwrap();
    let task = sample();
    let err = err("estimate.days > 1 and true", &task, &config);
    assert!(err.to_string().contains("estimate.days"), "{err}");
    assert!(
        Filter::parse("estimate.hours > 1 and true")
            .unwrap()
            .matches(&task, &config)
            .unwrap()
    );
}

/// A leading `-` is still a negative number, a `-` inside a string literal
/// is still text, and a `-` after a number is not a name.
#[test]
fn a_hyphen_outside_a_name_is_untouched() {
    let mut task = sample();
    assert!(hit("topo > -1 and true", &task));
    assert!(hit("topo>-1 and true", &task));
    task.title = "a-b - c".to_owned();
    assert!(hit("title == \"a-b - c\" and true", &task));
    assert!(hit(&default_contains("b - c", &Config::default()), &task));
}

/// The message reports an unknown kebab-case name as written.
#[test]
fn an_unknown_kebab_name_is_reported_as_written() {
    let err = Filter::parse("no-such-field == 1 and true")
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err();
    assert!(
        matches!(&err, FilterError::Expr(err) if err.message.contains("no-such-field")),
        "{err:?}"
    );
}

/// A parsed filter reports which tags it reads: `in tags` and `.contains`
/// count, and a string or an `in` on another field does not.
#[test]
fn tag_reads_finds_both_spellings_and_not_other_in_tests() {
    let reads = |expr: &str| Filter::parse(expr).unwrap().tag_reads();
    let names = |expr: &str| reads(expr).into_iter().collect::<Vec<_>>();

    assert_eq!(
        names(r#"("bug" in tags or "api" in tags or "ui" in tags) and true"#),
        ["api", "bug", "ui"]
    );
    assert!(reads(r#"("api" in x-machine and "bug" in kind) and true"#).is_empty());
    assert!(reads(r#"title.contains("has_tag(\"bug\")")"#).is_empty());
    assert_eq!(
        names(r#"tags.contains("found") and true"#),
        ["found".to_owned()]
    );
}
