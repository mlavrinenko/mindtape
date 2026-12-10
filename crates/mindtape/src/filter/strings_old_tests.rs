//! `old("field")`, the pre-hook draft an `[[on.add]]` `when` reads.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::filter::Filter;
use crate::model::Task;
use crate::parse_config;
use crate::test_support::set_kind;

fn titled(title: &str) -> Task {
    Task {
        id: "add-auth".to_owned(),
        title: title.to_owned(),
        ..Task::default()
    }
}

#[test]
fn old_reads_the_draft_before_the_hooks() {
    let config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    let mut current = titled("Fix the login");
    set_kind(&mut current, Some("bug"));
    let mut before = current.clone();
    set_kind(&mut before, Some("feat"));
    let filter = Filter::parse(r#"old("x-kind") == "feat""#).unwrap();
    assert!(
        filter
            .matches_add(&current, &before, &config, &crate::Readiness::empty())
            .unwrap()
    );
    assert!(
        !filter
            .matches_add(&current, &current, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

#[test]
fn old_is_refused_outside_an_add_when() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let err = Filter::parse(r#"old("x-kind") == "feat""#)
        .unwrap()
        .matches(&task, &config)
        .unwrap_err();
    assert!(err.to_string().contains("on.add"), "{err}");
}

#[test]
fn old_reads_text_in_a_string_position() {
    let config = parse_config("").unwrap();
    let current = titled("Fix the login");
    let before = titled("Add the login");
    let filter = Filter::parse(r#"matches(old("title"), "^Add")"#).unwrap();
    assert!(
        filter
            .matches_add(&current, &before, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

#[test]
fn old_numeric_fields_compare_as_numbers() {
    let config = parse_config("[tasks.fields.x-weight]\ntype = \"integer\"\n").unwrap();
    let mut current = titled("Fix the login");
    current
        .extras
        .insert("x-weight".to_owned(), typst_harvest::HVal::Int(10));
    let before = current.clone();
    let filter = Filter::parse(r#"old("x-weight") < 9"#).unwrap();
    assert!(
        !filter
            .matches_add(&current, &before, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

#[test]
fn old_refuses_a_derived_field() {
    let config = parse_config(
        "[[tasks.collectors]]\nname = \"changes\"\n\
         query = { section = \"Changes\", pattern = \"x\" }\nreturns = { type = \"array\", items = \"path\" }\n",
    )
    .unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("derived.changes") != "x""#).unwrap();
    let err = filter
        .matches_add(&task, &task, &config, &crate::Readiness::empty())
        .unwrap_err();
    assert!(err.to_string().contains("derived.changes"), "{err}");
    assert!(err.to_string().contains("cannot know"), "{err}");
}

#[test]
fn old_refuses_the_drafts_identity_and_place() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    for field in [
        "id",
        "path",
        "dir",
        "file",
        "depth",
        "topo",
        "blocks",
        "children",
        "progress",
        "derived_tags",
        "derived",
    ] {
        let filter = Filter::parse(&format!(r#"old("{field}") != "x""#)).unwrap();
        let err = filter
            .matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap_err();
        assert!(err.to_string().contains(field), "{field}: {err}");
    }
}

#[test]
fn old_status_is_checked_against_the_legend() {
    let legend =
        parse_config("[[tasks.status]]\nvalue = \"wip\"\n[[tasks.status]]\nvalue = \"done\"\n")
            .unwrap()
            .tasks
            .status;

    for expr in [r#"status == "ghost""#, r#"old("status") == "ghost""#] {
        let err = Filter::parse(expr)
            .unwrap()
            .check_statuses(&legend)
            .unwrap_err();
        assert!(
            matches!(err, crate::filter::FilterError::UnknownStatus { .. }),
            "{expr}: {err:?}"
        );
    }
    assert!(
        Filter::parse(r#"old("status") == "wip""#)
            .unwrap()
            .check_statuses(&legend)
            .is_ok()
    );
}

#[test]
fn old_on_an_unset_field_is_missing() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("start") != "ada""#).unwrap();
    assert!(
        filter
            .matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

#[test]
fn old_refuses_the_wrong_argument_shape() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    for expr in [r#"old() == "x""#, r#"old(kind) == "feat""#] {
        let filter = Filter::parse(expr).unwrap();
        let err = filter
            .matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap_err();
        assert!(err.to_string().contains("old() takes"), "{expr}: {err}");
    }
}

#[test]
fn old_refuses_a_number_in_a_text_position() {
    let config = parse_config("[tasks.fields.x-weight]\ntype = \"integer\"\n").unwrap();
    let mut task = titled("Fix the login");
    task.extras
        .insert("x-weight".to_owned(), typst_harvest::HVal::Int(3));
    let filter = Filter::parse(r#"matches(old("x-weight"), "^3")"#).unwrap();
    let err = filter
        .matches_add(&task, &task, &config, &crate::Readiness::empty())
        .unwrap_err();
    assert!(err.to_string().contains("reads a number"), "{err}");
}

#[test]
fn old_reads_a_text_field_as_a_comparable_value() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("title") == "Fix the login""#).unwrap();
    assert!(
        filter
            .matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

#[test]
fn old_reads_a_text_only_field_and_a_missing_field_in_string_position() {
    let config = parse_config("").unwrap();
    let mut task = titled("Fix the login");
    task.tags = vec!["backend".to_owned()];

    let tags = Filter::parse(r#"matches(old("tags"), "^backend$")"#).unwrap();
    assert!(
        tags.matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap()
    );

    let missing = Filter::parse(r#"matches(old("reviewed"), "^ada$")"#).unwrap();
    assert!(
        !missing
            .matches_add(&task, &task, &config, &crate::Readiness::empty())
            .unwrap()
    );
}

/// A boolean field of the draft reads as a boolean in a comparison, and a
/// text-only call refuses it by name.
#[test]
fn old_reads_a_boolean_where_a_boolean_belongs() {
    let config = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    let current = titled("Fix the login");
    let mut before = current.clone();
    before
        .extras
        .insert("x-approved".to_owned(), HVal::Bool(true));

    let filter = Filter::parse(r#"old("x-approved") == true"#).unwrap();
    assert!(
        filter
            .matches_add(&current, &before, &config, &crate::Readiness::empty())
            .unwrap()
    );

    let err = Filter::parse(r#"matches(old("x-approved"), "true")"#)
        .unwrap()
        .matches_add(&current, &before, &config, &crate::Readiness::empty())
        .unwrap_err();
    assert!(err.to_string().contains("reads a boolean"), "{err}");
}
