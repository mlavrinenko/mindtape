//! The built-in `mindtape:tasks` pack declares the `kind` field and the
//! comment policy its own rules read, so a project that extends it alone
//! needs no `[tasks.fields.x-kind]` or `[tasks.comments]` of its own.
#![allow(clippy::unwrap_used)]

use mindtape::test_support::write_file;

use crate::support;

/// `mt check` over one open task whose front matter carries `extra` and whose
/// source ends with `tail`, under the pack alone.
fn check(extra: &str, tail: &str) -> (bool, String) {
    let dir =
        support::scaffold_project("extends = [\"mindtape:tasks\"]\n[tasks]\nroots = [\"tasks\"]\n");
    write_file(
        dir.path(),
        "tasks/board.typ",
        format!(
            "#import \"@local/mindtape:0.6.0\": *\n\n\
             #show: task.with(\n  title: \"Cover the board\",\n  status: wip(2026, 6, 1),\n  \
             {extra}\n)\n\n\
             == AS-IS\n\nThe board lists nothing.\n\n+ Run `mt board`.\n+ 🔴 It lists nothing.\n\n\
             == TO-BE\n\n- 🟢 It lists the tasks.\n\n\
             == Changes\n\n- `src/board.rs`: list the tasks.\n\n\
             == Out of scope\n\n- The other views.\n{tail}"
        ),
    );
    support::run_text(dir.path(), &["check"])
}

/// `mt check` must refuse the task and print `needle`.
fn refused(extra: &str, tail: &str, needle: &str) {
    let (ok, text) = check(extra, tail);
    assert!(!ok && text.contains(needle), "{text}");
}

#[test]
fn a_kind_the_pack_lists_passes() {
    let (ok, text) = check("x-kind: \"refactor\",", "");
    assert!(ok, "{text}");
}

#[test]
fn a_kind_the_pack_does_not_list_is_refused() {
    refused("x-kind: \"chore\",", "", "`chore` is not an allowed value");
}

#[test]
fn an_open_task_without_a_kind_is_refused() {
    refused("", "", "x-kind");
}

#[test]
fn a_comment_in_a_task_is_refused() {
    refused("x-kind: \"refactor\",", "\n// a note to self\n", "comment");
}

/// The pack's comment policy scans the backlog, not the templates: a template
/// keeps the comment that documents it, and `mt check` passes.
#[test]
fn a_comment_in_a_template_is_not_refused() {
    let dir =
        support::scaffold_project("extends = [\"mindtape:tasks\"]\n[tasks]\nroots = [\"tasks\"]\n");
    write_file(
        dir.path(),
        ".mindtape/templates/task.typ",
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #show: task.with(\n  // the kind this template files\n  \
         /* and the title it asks for */\n  title: slot(\"title\", example: \"Cover the board\"),\n  \
         x-kind: \"refactor\",\n)\n\n\
         == AS-IS\n\nThe board lists nothing.\n\n+ Run `mt board`.\n+ 🔴 It lists nothing.\n\n\
         == TO-BE\n\n- 🟢 It lists the tasks.\n\n\
         == Changes\n\n- `src/board.rs`: list the tasks.\n\n\
         == Out of scope\n\n- The other views.\n",
    );
    let (ok, text) = support::run_text(dir.path(), &["check"]);
    assert!(ok, "{text}");
}
