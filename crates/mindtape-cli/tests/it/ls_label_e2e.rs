//! End-to-end tests for `[ls.columns.<key>] label`: the word a project puts
//! over its own `x-` column.
//!
//! The battery covers the header a label sets, the suffix rule a column with no
//! label keeps, and the CSV key a label leaves alone. It covers the two
//! collisions config load refuses too. Every arm goes through a real project on
//! disk and the compiled binary, because the header is what a reader sees.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use crate::support;

/// The dotted key the fixture's `x-goals` record carries.
const KEY: &str = "x-goals.product.readable-tasks.effect";

/// The second leaf of the same record, for the label-against-label collision.
const OTHER: &str = "x-goals.process.readable-tasks.effect";

/// A project declaring `x-goals` as a record with two leaves, and `columns`
/// appended to its config.
fn project(columns: &str) -> tempfile::TempDir {
    let config = format!(
        "[tasks]\nroots = [\"tasks\"]\n\n\
         [tasks.fields.x-goals]\n\
         type = {{ type = \"object\", properties = {{ \
         product = {{ type = \"object\", properties = {{ readable-tasks = {{ type = \"object\", properties = {{ effect = \"string\" }} }} }} }}, \
         process = {{ type = \"object\", properties = {{ readable-tasks = {{ type = \"object\", properties = {{ effect = \"string\" }} }} }} }} \
         }} }}\n\n\
         {columns}"
    );
    let dir = support::scaffold_project(&config);
    mindtape::test_support::write_file(
        dir.path(),
        "tasks/build-the-merge-driver.typ",
        "#import \"@local/mindtape:0.5.0\": *\n\n\
         #show: task.with(\n  title: \"Build the merge-driver\",\n  status: wip(2026, 6, 1),\n  \
         x-goals: (product: (readable-tasks: (effect: \"helps\")), process: (readable-tasks: (effect: \"slows\"))),\n)\n",
    );
    dir
}

/// The header row of `mt ls --columns <columns>` in `dir`.
fn header_row(dir: &Path, columns: &str) -> String {
    let text = support::stdout(dir, &["ls", "--columns", columns]);
    text.lines().next().unwrap_or_default().to_owned()
}

#[test]
fn a_label_sets_the_header_of_its_own_column() {
    let dir = project(&format!("[ls.columns.\"{KEY}\"]\nlabel = \"GOAL\"\n"));
    let header = header_row(dir.path(), &format!("slug#,title,{KEY}"));
    assert!(header.contains("GOAL"), "{header}");
    assert!(!header.contains("EFFECT"), "{header}");
}

/// A column with no label keeps the shortest unambiguous suffix of its key.
#[test]
fn a_column_with_no_label_keeps_the_suffix_rule() {
    let dir = project("");
    let header = header_row(dir.path(), &format!("slug#,title,{KEY}"));
    assert!(header.contains("EFFECT"), "{header}");
}

/// A spreadsheet reads a stable name, so CSV keeps the key and ignores the
/// label.
#[test]
fn csv_keeps_the_key_rather_than_the_label() {
    let dir = project(&format!("[ls.columns.\"{KEY}\"]\nlabel = \"GOAL\"\n"));
    let text = support::stdout(
        dir.path(),
        &[
            "ls",
            "--columns",
            &format!("slug#,title,{KEY}"),
            "--format",
            "csv",
        ],
    );
    let header = text.lines().next().unwrap_or_default();
    assert!(header.contains(KEY), "{header}");
    assert!(!header.contains("GOAL"), "{header}");
}

/// The stderr of `mt ls` in a project whose config carries `columns`, which
/// config load must refuse.
fn refusal(columns: &str) -> String {
    let dir = project(columns);
    let out = support::run(dir.path(), &["ls"]);
    assert!(!out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A label that reads the same as a built-in header prints one header twice,
/// so config load refuses it and names both columns.
#[test]
fn a_label_that_matches_a_built_in_header_is_refused() {
    let stderr = refusal(&format!("[ls.columns.\"{KEY}\"]\nlabel = \"STATUS\"\n"));
    assert!(
        stderr.contains("collides with the header of 'status'"),
        "{stderr}"
    );
    assert!(stderr.contains("pick another word"), "{stderr}");
}

/// Two labels that read the same word print one header twice, so config load
/// refuses them and names both columns.
#[test]
fn a_label_that_matches_another_label_is_refused() {
    let stderr = refusal(&format!(
        "[ls.columns.\"{KEY}\"]\nlabel = \"GOAL\"\n\n\
         [ls.columns.\"{OTHER}\"]\nlabel = \"goal\"\n"
    ));
    assert!(stderr.contains("collides with the label of"), "{stderr}");
    assert!(stderr.contains(OTHER), "{stderr}");
}
