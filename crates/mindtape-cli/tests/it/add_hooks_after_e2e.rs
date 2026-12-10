//! End-to-end tests for `[[on.add]]`'s `after` list: it runs once the file
//! lands, once per hook whose `when` matched, and a failure only warns.
#![allow(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::indexing_slicing
)]

use super::add_hooks_support::{add, describe_json, project, read};
use crate::support;

/// One `[[on.add]]` hook whose `before` sets `x-kind` and whose `after` list is
/// `after`. Each test then states only the part it is about.
fn hook(name: &str, when: &str, after: &str) -> String {
    format!(
        "[[on.add]]\nname = \"{name}\"\nwhen = '{when}'\n\
         before = [{{ set = {{ x-kind = \"bug\" }} }}]\n\
         after = [{after}]\n"
    )
}

/// An `after` command runs once the file lands. The task it reads is the one
/// `mt add` just filed.
#[test]
fn an_after_command_runs_once_the_file_is_written() {
    let dir = project(&hook(
        "read-back",
        "",
        "{ run = \"mt eval tasks/lesson.typ --json > after.json\" }",
    ));
    support::allow(dir.path());

    support::mt_on_path(dir.path(), &["add", "--name", "lesson", "Fix the login"])
        .assert()
        .success();

    let after = read(dir.path(), "after.json");
    assert!(
        after.contains("\"lesson\""),
        "the file must be written before the command reads it: {after}"
    );
}

/// A failing `after` command warns and the add still succeeds: the file is
/// already there, so nothing can refuse it.
#[test]
fn a_failing_after_command_warns_and_the_add_succeeds() {
    let dir = project(&hook(
        "refresh",
        "",
        "{ run = \"exit 3\", message = \"refresh the arms\" }",
    ));
    support::allow(dir.path());

    let (stdout, stderr, ok) = add(dir.path(), &["add", "--name", "lesson", "Fix the login"]);

    assert!(ok, "{stderr}");
    assert!(
        stdout.contains("warning: exit 3 (exit 3) — refresh the arms"),
        "{stdout}"
    );
    assert!(dir.path().join("tasks/lesson.typ").exists());
}

/// A hook whose `when` misses the new task doesn't run its `after` action.
#[test]
fn an_after_action_skips_a_hook_whose_when_missed() {
    let dir = project(&hook(
        "never",
        "x-kind == \"feat\"",
        "{ run = \"echo ran>> after.txt\" }",
    ));
    support::allow(dir.path());

    let (_, stderr, ok) = add(dir.path(), &["add", "--name", "lesson", "Fix the login"]);

    assert!(ok, "{stderr}");
    assert!(!dir.path().join("after.txt").exists(), "{stderr}");
}

/// A `gate` in an add hook's `after` is a config error: the file it would
/// refuse is already written.
#[test]
fn a_gate_in_an_add_after_action_fails_at_load() {
    let dir = project(&hook("bad", "", "{ run = \"true\", gate = true }"));

    support::mt(dir.path())
        .args(["check"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("on.add[0].after[0].gate"));
}

/// A `show` in an `after` list presents nothing to a pipe, and the add still
/// succeeds. It is presentation, on the same terms as a `before` one.
#[test]
fn a_show_in_an_after_list_presents_nothing_to_a_pipe() {
    let dir = project(&hook("note", "", "{ show = \"filed it\" }"));
    support::allow(dir.path());

    let (stdout, _, ok) = add(dir.path(), &["add", "--name", "lesson", "Fix the login"]);

    assert!(ok, "the add must succeed");
    assert!(!stdout.contains("filed it"), "{stdout}");
}

/// An `after` command waits for `mt allow` like every other `run`. Without it
/// the add prints the skip note, doesn't leave a mark, and still files the
/// task.
#[test]
fn an_unallowed_after_command_is_skipped_and_the_add_lands() {
    let dir = project(&hook("refresh", "", "{ run = \"echo ran>> after.txt\" }"));

    let (stdout, _, ok) = add(dir.path(), &["add", "--name", "lesson", "Fix the login"]);

    assert!(ok, "the add must succeed");
    assert!(
        stdout.contains("skipped: echo ran>> after.txt (not allowed)"),
        "{stdout}"
    );
    assert!(!dir.path().join("after.txt").exists());
}

/// `--describe=json` names both lists. A reader then sees the commands an add
/// hook runs after the write.
#[test]
fn describe_names_the_before_and_after_lists() {
    let dir = project(&hook(
        "refresh",
        "",
        "{ show = \"filed\" }, { list = \"ready\" }, { run = \"just fmt\" }",
    ));

    let json = describe_json(dir.path());
    assert_eq!(json["hooks"][0]["before"][0], "set { x-kind = \"bug\" }");
    assert_eq!(json["hooks"][0]["after"][0], "show \"filed\"");
    assert_eq!(json["hooks"][0]["after"][1], "list \"ready\"");
    assert_eq!(json["hooks"][0]["after"][2], "run just fmt");
}

/// The text `--describe` appends the `after` commands to the hook's line.
#[test]
fn describe_appends_the_after_commands_to_the_hook_line() {
    let dir = project(&hook("refresh", "", "{ run = \"just fmt\" }"));

    let (stdout, stderr, ok) = add(dir.path(), &["add", "--describe"]);

    assert!(ok, "{stderr}");
    assert!(
        stdout.contains("refresh  -  set { x-kind = \"bug\" }  after: run just fmt"),
        "{stdout}"
    );
}
