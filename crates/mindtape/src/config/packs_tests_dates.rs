//! The `mindtape:dates` pack, loaded through the real registry. The pack is
//! the due-date practice in one line: the `x-due` date field with its overdue
//! `display` rule, the `x-due` column, and the `[tasks.recur] due-field` the
//! `"due"` anchor reads. The tests read each of the three, and the project's
//! own keys that merge over them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;

use super::tests_budget::load;
use crate::config::Config;

/// The config `extends = ["mindtape:dates"]` resolves.
fn dates() -> Config {
    load("extends = [\"mindtape:dates\"]\n")
}

#[test]
fn the_pack_declares_the_date_field_with_its_overdue_rule() {
    let config = dates();
    let field = &config.tasks.fields["x-due"];
    assert_eq!(
        field.ty.ty().to_schema(),
        json!({ "type": "string", "format": "date" })
    );
    assert_eq!(field.noun, "due date");
    assert_eq!(field.examples.len(), 1);
    assert_eq!(
        crate::test_support::display_bands(&field.display),
        vec![("value < datetime.today() and not terminal", "", Some("red"))]
    );
}

#[test]
fn the_pack_declares_the_column_and_the_recur_anchor() {
    let config = dates();
    assert_eq!(
        config.ls.columns["x-due"].when.as_deref(),
        Some("not column.empty")
    );
    assert_eq!(config.tasks.recur.due_field, "x-due");
}

/// The pack leaves the sort to the project, and a project's own `display` rule
/// replaces the pack's while the rest of the field stays.
#[test]
fn a_project_overrides_the_color_and_the_sort() {
    let config = load(
        "extends = [\"mindtape:dates\"]\n\n\
         [tasks.fields.x-due]\n\
         display = [{ when = \"value < datetime.today() and not terminal\", color = \"yellow\" }]\n\n\
         [ls]\n\
         default-sort = [\"x-due:asc\"]\n",
    );
    assert_eq!(
        crate::test_support::display_bands(&config.tasks.fields["x-due"].display),
        vec![(
            "value < datetime.today() and not terminal",
            "",
            Some("yellow")
        )]
    );
    assert_eq!(config.ls.default_sort, vec!["x-due:asc".to_owned()]);
    assert_eq!(config.tasks.fields["x-due"].noun, "due date");
}

#[test]
fn the_pack_loads_beside_the_tasks_pack() {
    let config = load("extends = [\"mindtape:tasks\", \"mindtape:dates\"]\n");
    assert!(config.tasks.fields.contains_key("x-kind"));
    assert!(config.tasks.fields.contains_key("x-due"));
}
