//! `mt ls` problems in the error format: the value single-quoted, the next
//! step on a `hint:` line, and exit 2 for a wrong command line.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

fn project() -> tempfile::TempDir {
    support::project_with_tasks(&[("alpha.typ", "Alpha")])
}

/// `project` with a declared `x-reviewed` record: the root a sort refuses,
/// and whose `at` leaf sorts.
fn project_with_reviewed() -> tempfile::TempDir {
    let dir = project();
    let config = dir.path().join(".mindtape/config.toml");
    let base = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        format!(
            "{base}\n[tasks.fields.x-reviewed]\n\
             type = {{ type = \"object\", properties = {{ at = \"date\", note = \"string\" }} }}\n"
        ),
    )
    .unwrap();
    dir
}

#[test]
fn an_unknown_sort_field_names_the_nearest_field() {
    support::assert_stderr(
        project().path(),
        &["ls", "--sort", "titel"],
        2,
        "error: unknown sort field: 'titel'\nhint: did you mean title?\n",
    );
}

#[test]
fn an_unknown_sort_direction_says_the_two_choices() {
    support::assert_stderr(
        project().path(),
        &["ls", "--sort", "title:up"],
        2,
        "error: unknown sort direction: 'up'\nhint: use asc or desc\n",
    );
}

/// A record root has no order, so a sort on it would sort nothing and the
/// listing would look sorted. The refusal offers a leaf that sorts, in the words
/// `--columns` uses for the same root.
#[test]
fn a_sort_on_a_record_root_names_a_leaf() {
    support::assert_stderr(
        project_with_reviewed().path(),
        &["ls", "--sort", "x-reviewed"],
        2,
        "error: unknown sort field: 'x-reviewed'\nhint: name a leaf, such as x-reviewed.at\n",
    );
}

/// A task's edges are records, so a sort on `links` has no text to join. The
/// refusal states what the field holds, rather than reading the name as a
/// misspelling of a scalar one.
#[test]
fn a_sort_on_a_record_list_names_what_it_holds() {
    support::assert_stderr(
        project().path(),
        &["ls", "--sort", "links"],
        2,
        "error: sort field 'links' is a list of edge records; it has no order\n",
    );
}

/// Tags are text. The same rule joins them, and the listing sorts.
#[test]
fn a_sort_on_a_text_list_lists() {
    let output = support::run(project().path(), &["ls", "--sort", "tags"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// The leaf the refusal offers is a sort the listing accepts.
#[test]
fn a_sort_on_a_record_leaf_still_lists() {
    let output = support::run(
        project_with_reviewed().path(),
        &["ls", "--sort", "x-reviewed.at"],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// The hint a refusal on a path under `x-reviewed` prints: the type the root
/// declares.
const REVIEWED_TYPE_HINT: &str = "hint: `x-reviewed` is declared `type = { type = \"object\", properties = { at = \"date\", note = \"string\" } }`\n";

/// The stderr a filter on `path` prints: the message a stored filter prints,
/// without the config location, and the type `x-reviewed` declares.
fn refused_path(path: &str) -> String {
    format!("error: `{path}` is not a field of `x-reviewed`\n{REVIEWED_TYPE_HINT}")
}

/// A dotted path the declared type does not carry is a usage error, so a typo
/// can't pass for a filter that worked.
#[test]
fn a_filter_on_a_missing_record_leaf_names_the_declared_type() {
    support::assert_stderr(
        project_with_reviewed().path(),
        &["ls", "x-reviewed.when < now()"],
        2,
        &refused_path("x-reviewed.when"),
    );
}

/// A path under a scalar leaf gets the same refusal, naming the type the root
/// declares.
#[test]
fn a_filter_under_a_scalar_leaf_names_the_declared_type() {
    support::assert_stderr(
        project_with_reviewed().path(),
        &["ls", "x-reviewed.at.when < now()"],
        2,
        &refused_path("x-reviewed.at.when"),
    );
}

/// A sort on a path the declared type does not carry names the declared type,
/// not a core field the typo resembles.
#[test]
fn a_sort_on_a_missing_record_leaf_names_the_declared_type() {
    support::assert_stderr(
        project_with_reviewed().path(),
        &["ls", "--sort", "x-reviewed.when"],
        2,
        &format!("error: unknown sort field: 'x-reviewed.when'\n{REVIEWED_TYPE_HINT}"),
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
