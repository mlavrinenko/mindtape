//! `old("field")` in a native Typst source: the pre-hook draft an
//! `[[on.add]]` `when` reads. The native prelude refuses the identity,
//! destination and derived roots the old walk refused.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::filter::{Filter, FilterError};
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

/// A draft carrying the declared `x-weight` integer.
fn weighted(weight: i64) -> Task {
    let mut task = titled("Fix the login");
    task.extras
        .insert("x-weight".to_owned(), typst_harvest::HVal::Int(weight));
    task
}

/// `filter` on the draft `before`, with the empty readiness every add test
/// reads.
fn add_result(
    filter: &Filter,
    current: &Task,
    before: &Task,
    config: &Config,
) -> Result<bool, FilterError> {
    filter.matches_add(current, before, config, &crate::Readiness::empty())
}

/// [`add_result`] when the expression must answer.
fn add_answer(filter: &Filter, current: &Task, before: &Task, config: &Config) -> bool {
    add_result(filter, current, before, config).unwrap()
}

/// `err` is a Typst diagnostic naming `fragment`.
fn assert_expr_error(err: &FilterError, fragment: &str) {
    assert!(
        matches!(err, FilterError::Expr(err) if err.message.contains(fragment)),
        "{fragment}: {err:?}"
    );
}

#[test]
fn old_reads_the_draft_before_the_hooks() {
    let config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    let mut current = titled("Fix the login");
    set_kind(&mut current, Some("bug"));
    let mut before = current.clone();
    set_kind(&mut before, Some("feat"));
    let filter = Filter::parse(r#"old("x-kind") == "feat" and true"#).unwrap();
    assert!(add_answer(&filter, &current, &before, &config));
    assert!(!add_answer(&filter, &current, &current, &config));
}

#[test]
fn old_is_refused_outside_an_add_when() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let err = Filter::parse(r#"old("x-kind") == "feat" and true"#)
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
    let filter = Filter::parse(r#"old("title").contains(regex("^Add"))"#).unwrap();
    assert!(add_answer(&filter, &current, &before, &config));
}

#[test]
fn old_numeric_fields_compare_as_numbers() {
    let config = parse_config("[tasks.fields.x-weight]\ntype = \"integer\"\n").unwrap();
    let current = weighted(10);
    let before = current.clone();
    let filter = Filter::parse(r#"old("x-weight") < 9 and true"#).unwrap();
    assert!(!add_answer(&filter, &current, &before, &config));
}

#[test]
fn old_refuses_a_derived_field() {
    let config = parse_config(
        "[[tasks.collectors]]\nname = \"changes\"\n\
         query = { section = \"Changes\", pattern = \"x\" }\nreturns = { type = \"array\", items = \"path\" }\n",
    )
    .unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("derived.changes") != "x" and true"#).unwrap();
    let err = add_result(&filter, &task, &task, &config).unwrap_err();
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
        let filter = Filter::parse(&format!(r#"old("{field}") != "x" and true"#)).unwrap();
        let err = add_result(&filter, &task, &task, &config).unwrap_err();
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

    for expr in [
        r#"status == "ghost" and true"#,
        r#"old("status") == "ghost" and true"#,
    ] {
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
        Filter::parse(r#"old("status") == "wip" and true"#)
            .unwrap()
            .check_statuses(&legend)
            .is_ok()
    );
}

#[test]
fn old_on_an_unset_field_is_missing() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("start") != "ada" and true"#).unwrap();
    assert!(add_answer(&filter, &task, &task, &config));
}

/// `old()` still takes one field name. An expression can compute that name.
/// A literal check would read the author's source, and Typst's value pipeline
/// does not.
#[test]
fn old_refuses_a_missing_argument_and_reads_a_computed_name() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let err = add_result(
        &Filter::parse(r#"old() == "x" and true"#).unwrap(),
        &task,
        &task,
        &config,
    )
    .unwrap_err();
    assert_expr_error(&err, "missing argument: field");

    let computed = Filter::parse(r#"old(title) == "feat" and true"#).unwrap();
    assert!(
        !add_answer(&computed, &task, &task, &config),
        "old(title) reads the draft value named by the title"
    );
}

#[test]
fn old_refuses_a_number_in_a_text_position() {
    let config = parse_config("[tasks.fields.x-weight]\ntype = \"integer\"\n").unwrap();
    let task = weighted(3);
    let filter = Filter::parse(r#"old("x-weight").contains(regex("^3"))"#).unwrap();
    let err = add_result(&filter, &task, &task, &config).unwrap_err();
    assert_expr_error(&err, "integer");
}

#[test]
fn old_reads_a_text_field_as_a_comparable_value() {
    let config = parse_config("").unwrap();
    let task = titled("Fix the login");
    let filter = Filter::parse(r#"old("title") == "Fix the login" and true"#).unwrap();
    assert!(add_answer(&filter, &task, &task, &config));
}

#[test]
fn old_reads_a_text_only_field_and_a_missing_field_in_string_position() {
    let config = parse_config("").unwrap();
    let mut task = titled("Fix the login");
    task.tags = vec!["backend".to_owned()];

    let tags = Filter::parse(r#"old("tags").contains(regex("^backend$"))"#).unwrap();
    assert!(add_answer(&tags, &task, &task, &config));

    let missing =
        Filter::parse(r#"old("reviewed") != none and old("reviewed").contains(regex("^ada$"))"#)
            .unwrap();
    assert!(!add_answer(&missing, &task, &task, &config));
}

/// A boolean field of the draft reads as a boolean in a comparison, and a
/// text method refuses it by type.
#[test]
fn old_reads_a_boolean_where_a_boolean_belongs() {
    let config = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    let current = titled("Fix the login");
    let mut before = current.clone();
    before
        .extras
        .insert("x-approved".to_owned(), HVal::Bool(true));

    let filter = Filter::parse(r#"old("x-approved") == true and true"#).unwrap();
    assert!(add_answer(&filter, &current, &before, &config));

    let err = add_result(
        &Filter::parse(r#"old("x-approved").contains(regex("true"))"#).unwrap(),
        &current,
        &before,
        &config,
    )
    .unwrap_err();
    assert_expr_error(&err, "boolean");
}
