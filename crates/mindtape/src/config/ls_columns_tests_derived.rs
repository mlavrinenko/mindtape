#![allow(clippy::unwrap_used)]

//! The derived-column half of [`super::tests`], split out so each file stays
//! under the repo's line cap.

use super::tests::{column_refusal, ls_with_label, ls_with_when, tasks};
use super::{column_names, validate_ls_columns};

// --- a derived field is a column
// (`truth/tasks/2026-12/let-a-derived-field-be-a-column.typ`) --

/// A `[[tasks.collectors]]` entry named `name` whose `returns` is `returns`.
fn collector(name: &str, returns: &str) -> String {
    format!(
        "[[tasks.collectors]]\nname = \"{name}\"\nquery = {{ section = \"Changes\", pattern = \"x\" }}\nreturns = {returns}\n"
    )
}

#[test]
fn a_derived_column_passes() {
    let ls = ls_with_when("derived.score", "not column.empty");
    assert!(validate_ls_columns(&ls, &tasks(&collector("score", "\"number\""))).is_empty());
}

/// The collector's `returns` decides, as a declared field's type does. A
/// record root has no cell, and the refusal points at a leaf that has one. A
/// list of records has no column spelling at all.
#[test]
fn a_derived_record_root_names_a_leaf_and_a_list_of_records_has_none() {
    let record = collector(
        "goals",
        "{ type = \"object\", properties = { effect = \"string\" } }",
    );
    assert_eq!(
        column_refusal("derived.goals", &record).hint.as_deref(),
        Some("name a leaf, such as derived.goals.effect")
    );
    let list = collector(
        "goals",
        "{ type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }",
    );
    assert_eq!(
        column_refusal("derived.goals", &list).hint.as_deref(),
        Some("a list of records has no column; read a leaf in a filter or a sort")
    );
}

#[test]
fn an_undeclared_collector_gets_the_vocabulary() {
    let problem = column_refusal("derived.score", "");
    assert!(problem.text.contains("unknown column"), "{problem:?}");
}

/// The enumeration offers a derived column beside the declared `x-` fields.
/// A label on one passes, because it is not a built-in header.
#[test]
fn column_names_lists_a_derived_field_once() {
    let tasks = tasks(&collector("score", "\"number\""));
    let names = column_names(&tasks);
    assert_eq!(
        names.iter().filter(|name| *name == "derived.score").count(),
        1
    );
    assert_eq!(names.last().map(String::as_str), Some("derived.score"));
    assert!(validate_ls_columns(&ls_with_label("derived.score", "POINTS"), &tasks).is_empty());
}

/// A name the built-ins already carry appears once: `x-assignee` is both a
/// built-in column and a declared field, and the hint lists it once.
#[test]
fn column_names_lists_a_builtin_declared_field_once() {
    let tasks = tasks("[tasks.fields.x-assignee]\ntype = \"string\"\n");
    let names = column_names(&tasks);
    assert_eq!(names.iter().filter(|name| *name == "x-assignee").count(), 1);
}

/// A core column the cut removed points at the collector that replaces it, when
/// the project declares one.
#[test]
fn a_removed_core_column_points_at_its_collector() {
    let declared = tasks(&collector("priority", "\"number\""));
    assert_eq!(
        column_refusal("priority", &collector("priority", "\"number\""))
            .hint
            .as_deref(),
        Some("use derived.priority instead")
    );
    // Without the collector there is nothing to point at, so the name falls
    // through to the nearest-match suggestion.
    let undeclared = column_refusal("priority", "");
    assert!(undeclared.hint.is_none(), "{undeclared:?}");
    assert!(
        validate_ls_columns(
            &ls_with_when("derived.priority", "not column.empty"),
            &declared
        )
        .is_empty()
    );
}
