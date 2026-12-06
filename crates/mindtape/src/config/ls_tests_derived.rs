#![allow(clippy::unwrap_used)]

//! The derived-column half of [`super::tests`], split out so each file stays
//! under the repo's line cap.

use std::collections::BTreeMap;

use super::tests::tasks;
use super::{LsRule, is_column};
use crate::config::tasks::TasksConfig;
use crate::parse_config;

// --- a derived field is a column
// (`truth/tasks/2026-12/let-a-derived-field-be-a-column.typ`) --

/// A `[[tasks.collectors]]` entry named `name` whose `returns` is `returns`.
fn collector(name: &str, returns: &str) -> String {
    format!(
        "[[tasks.collectors]]\nname = \"{name}\"\nquery = {{ section = \"Changes\", pattern = \"x\" }}\nreturns = {returns}\n"
    )
}

#[test]
fn a_scalar_derived_field_is_a_column() {
    let tasks = tasks(&collector("score", "\"number\""));
    assert!(is_column("derived.score", &tasks));
}

/// A derived list is a column: its cell is the joined text, as a declared
/// list's is.
#[test]
fn a_derived_list_is_a_column() {
    let tasks = tasks(&collector(
        "changes",
        "{ type = \"array\", items = \"path\" }",
    ));
    assert!(is_column("derived.changes", &tasks));
}

/// The collector's `returns` decides, exactly as a declared field's type does:
/// a record root has no cell, and its leaf does.
#[test]
fn a_derived_record_root_is_not_a_column_but_its_leaf_is() {
    let tasks = tasks(&collector(
        "goals",
        "{ type = \"object\", properties = { effect = \"string\" } }",
    ));
    assert!(!is_column("derived.goals", &tasks));
    assert!(is_column("derived.goals.effect", &tasks));
}

#[test]
fn a_derived_list_of_records_is_not_a_column() {
    let tasks = tasks(&collector(
        "goals",
        "{ type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }",
    ));
    assert!(!is_column("derived.goals", &tasks));
}

#[test]
fn an_undeclared_collector_is_not_a_column() {
    assert!(!is_column("derived.score", &TasksConfig::default()));
}

#[test]
fn a_path_a_collector_does_not_carry_is_not_a_column() {
    let tasks = tasks(&collector("score", "\"number\""));
    assert!(!is_column("derived.score.foo", &tasks));
}

/// A `[[ls.rules]]` `columns` entry takes the same vocabulary as `--columns`,
/// which includes a derived column.
#[test]
fn a_rule_accepts_a_derived_column() {
    let rule = LsRule {
        columns: vec!["derived.score".to_owned()],
        ..LsRule::default()
    };
    let config = parse_config(&collector("score", "\"number\"")).unwrap();
    let problems =
        super::validate_ls_rules_with(std::slice::from_ref(&rule), &config, &BTreeMap::new());
    assert!(problems.is_empty(), "{problems:?}");
}
