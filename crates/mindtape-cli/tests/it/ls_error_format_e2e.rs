//! `mt ls` problems in the error format: the value single-quoted, the next
//! step on a `hint:` line, and exit 2 for a wrong command line.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

fn project() -> tempfile::TempDir {
    support::project_with_tasks(&[("alpha.typ", "Alpha")])
}

#[test]
fn an_unknown_sort_field_names_the_nearest_field() {
    support::assert_stderr(
        project().path(),
        &["ls", "--sort", "priorty"],
        2,
        "error: unknown sort field: 'priorty'\nhint: did you mean priority?\n",
    );
}

#[test]
fn an_unknown_sort_direction_says_the_two_choices() {
    support::assert_stderr(
        project().path(),
        &["ls", "--sort", "priority:up"],
        2,
        "error: unknown sort direction: 'up'\nhint: use asc or desc\n",
    );
}

#[test]
fn interactive_on_a_pipe_is_a_usage_error_with_a_hint() {
    support::assert_stderr(
        project().path(),
        &["ls", "-i"],
        2,
        "error: --interactive needs a terminal on stdin and stdout\nhint: drop --interactive when piping\n",
    );
}

#[test]
fn interactive_with_json_is_a_usage_error_with_a_hint() {
    support::assert_stderr(
        project().path(),
        &["ls", "-i", "--format", "json"],
        2,
        "error: --interactive works only with the table format\nhint: drop --format, or drop --interactive\n",
    );
}

#[test]
fn an_unknown_column_names_the_nearest_column() {
    support::assert_stderr(
        project().path(),
        &["ls", "--columns", "titel"],
        2,
        "error: unknown column: 'titel'\nhint: did you mean title?\n",
    );
}

/// A declared `x-` field is a legal `--columns` name. The renderer drops it
/// until `show-an-x-field-as-an-ls-column` gives it a cell, and the listing
/// still succeeds
/// (`truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`).
#[test]
fn a_declared_x_field_is_a_legal_column_name() {
    let dir = support::scaffold_project(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    );
    let output = support::run(dir.path(), &["ls", "--columns", "slug#,x-machine"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// A near miss on a declared field points at it, not at the built-ins.
#[test]
fn an_unknown_column_suggests_a_declared_x_field() {
    let dir = support::scaffold_project(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    );
    support::assert_stderr(
        dir.path(),
        &["ls", "--columns", "x-machin"],
        2,
        "error: unknown column: 'x-machin'\nhint: did you mean x-machine?\n",
    );
}

/// A dotted path whose root the config does not declare names the table to
/// declare.
#[test]
fn an_unknown_column_names_the_table_to_declare() {
    support::assert_stderr(
        project().path(),
        &["ls", "--columns", "x-goals.product.effect"],
        2,
        "error: unknown column: 'x-goals.product.effect'\n\
         hint: declare [tasks.fields.x-goals] first\n",
    );
}

/// A list of records is no more a column than a record root: its cell would be
/// blank. `Shape::field` does not descend into a list, so a leaf of it is
/// no column either, and the refusal says so instead of naming one.
#[test]
fn a_list_of_records_is_refused_as_a_column() {
    let dir = support::scaffold_project(
        "[tasks.fields.x-records]\ntype = { type = \"array\", items = { type = \"object\", properties = { a = \"string\" } } }\n",
    );
    for name in ["x-records", "x-records.a"] {
        support::assert_stderr(
            dir.path(),
            &["ls", "--columns", name],
            2,
            &format!(
                "error: unknown column: '{name}'\n\
                 hint: a list of records has no column; read a leaf in a filter or a sort\n"
            ),
        );
    }
}

/// `[tasks.fields.kind]` narrows a core field, and the `x-` cell renderer reads
/// `task.extras`, which never holds one. The name is no column. The refusal
/// offers the column vocabulary instead of printing a blank column.
#[test]
fn a_declared_core_field_is_refused_as_a_column() {
    let dir = support::scaffold_project(
        "[tasks.fields.kind]\ntype = { type = \"string\", enum = [\"feat\", \"fix\"] }\n",
    );
    support::assert_stderr(
        dir.path(),
        &["ls", "--columns", "slug#,kind"],
        2,
        "error: unknown column: 'kind'\n\
         hint: columns are slug#, status, ready, priority, due, assignee, title, why, \
         children, progress, file\n",
    );
}
