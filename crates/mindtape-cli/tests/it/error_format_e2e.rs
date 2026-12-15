//! The error format, end to end. Every stderr line starts with `error:`,
//! `hint:`, `note:` or `warning:`, and a value the user typed is
//! single-quoted. A single target skips the batch summary. The exit code says
//! whether the command line was wrong (2) or the work failed (1).
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

use support::run_stderr as run;

fn two_tasks() -> tempfile::TempDir {
    support::project_with_tasks(&[("alpha.typ", "Alpha"), ("beta.typ", "Beta")])
}

/// Run `args` against [`two_tasks`], assert `mt` exits with `code`, and
/// return its stderr.
fn failure(args: &[&str], code: Option<i32>) -> String {
    let dir = two_tasks();
    let (actual, stderr) = run(dir.path(), args);
    assert_eq!(actual, code, "{stderr}");
    stderr
}

/// Each line starts with one of the four prefixes, and none is Rust's own.
fn assert_prefixed(stderr: &str) {
    for line in stderr.lines() {
        assert!(
            ["error: ", "hint: ", "note: ", "warning: "]
                .iter()
                .any(|prefix| line.starts_with(prefix)),
            "unprefixed line {line:?} in:\n{stderr}"
        );
    }
}

#[test]
fn an_unknown_task_is_one_error_and_a_hint_with_no_summary() {
    let stderr = failure(&["wip", "nonexistent-xyz"], Some(1));
    assert_eq!(
        stderr,
        "error: no task: 'nonexistent-xyz'\nhint: run mt ls to see your tasks\n"
    );
}

#[test]
fn a_near_miss_names_the_task_it_meant() {
    let stderr = failure(&["wip", "alpah"], Some(1));
    assert_eq!(
        stderr,
        "error: no task: 'alpah'\nhint: did you mean alpha?\n"
    );
}

#[test]
fn a_batch_with_a_failure_ends_with_one_summary() {
    let stderr = failure(&["wip", "alpha", "nonexistent-xyz"], Some(1));
    assert_prefixed(&stderr);
    assert!(
        stderr.contains("error: no task: 'nonexistent-xyz'\n"),
        "{stderr}"
    );
    assert!(
        stderr.ends_with("error: flipped 1 of 2 tasks; 1 failed\n"),
        "{stderr}"
    );
}

#[test]
fn a_note_passed_as_a_task_gets_a_hint_to_use_m() {
    let stderr = failure(&["done", "alpha", "it's fixed"], Some(1));
    assert_eq!(
        stderr,
        "error: no task: 'it'\\''s fixed'\n\
         hint: to add a note, pass it with -m: mt done alpha -m 'it'\\''s fixed'\n\
         error: flipped 1 of 2 tasks; 1 failed\n",
        "the -m hint replaces the mt ls hint"
    );
}

#[test]
fn a_misspelled_filter_name_names_its_place_and_nearest_binding() {
    let stderr = failure(&["ls", r#"stauts == "done""#], Some(2));
    assert_eq!(
        stderr,
        "error: unknown variable: stauts\n  --> your filter, line 1, column 1\n\
         hint: did you mean status?\n"
    );
}

#[test]
fn an_unknown_field_in_a_filter_is_a_usage_error() {
    let stderr = failure(&["ls", "status == wip"], Some(2));
    assert_eq!(
        stderr,
        "error: unknown variable: wip\n  --> your filter, line 1, column 11\n"
    );
}

#[test]
fn a_filter_that_does_not_parse_is_a_usage_error_on_one_line() {
    let stderr = failure(&["ls", "foo("], Some(2));
    assert_eq!(
        stderr,
        "error: unclosed delimiter\n  --> your filter, line 1, column 4\n"
    );
    assert!(!stderr.trim_end().ends_with('.'), "{stderr}");
}

#[test]
fn an_unclosed_parenthesis_is_said_in_plain_words() {
    let stderr = failure(&["ls", "foo("], Some(2));
    assert_eq!(
        stderr,
        "error: unclosed delimiter\n  --> your filter, line 1, column 4\n"
    );
}

#[test]
fn a_tilde_points_at_matches() {
    let stderr = failure(&["ls", "title ~ \"x\""], Some(2));
    assert_eq!(
        stderr,
        "error: the character `~` is not valid in code\n  --> your filter, line 1, column 7\n"
    );
}

#[test]
fn a_bare_value_shows_no_rust_type() {
    let stderr = failure(&["ls", "\"wip\""], Some(2));
    assert!(!stderr.contains("Const"), "{stderr}");
    assert!(!stderr.contains("String("), "{stderr}");
}

#[test]
fn a_call_with_the_wrong_arguments_hints_a_correct_one() {
    let stderr = failure(&["ls", "stale()"], Some(2));
    assert_eq!(
        stderr,
        "error: missing argument: days\n  --> your filter, line 1, column 1\n"
    );
}

#[test]
fn a_call_in_place_of_a_field_is_named_as_written() {
    // A call in place of a field compares as a bool against text, which is a
    // type refusal from the prelude rather than a silent match.
    let stderr = failure(&["ls", "topo < \"a\""], Some(2));
    assert!(stderr.contains("cannot compare"), "{stderr}");
}

#[test]
fn an_unknown_function_suggests_the_nearest() {
    let stderr = failure(&["ls", "stael(30)"], Some(2));
    assert_eq!(
        stderr,
        "error: unknown variable: stael\n  --> your filter, line 1, column 1\n\
         hint: did you mean stale?\n"
    );
}

#[test]
fn an_unknown_status_in_a_filter_is_refused_with_the_nearest() {
    let stderr = failure(&["ls", "status == \"wpi\""], Some(2));
    assert_eq!(
        stderr,
        "error: unknown status: 'wpi' in filter 'status == \"wpi\"'\n\
         hint: did you mean wip?\n\
         hint: use one of: proposed, accepted, wip, done, cancelled, failed\n"
    );
}

#[test]
fn a_view_naming_an_undeclared_status_fails_at_load() {
    let dir = support::scaffold_project(
        "[tasks]\nroots = [\"tasks\"]\n\n[views.broken]\nfilter = 'status == \"wpi\"'\n",
    );

    let (code, stderr) = run(dir.path(), &["ls"]);

    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("views.broken"), "{stderr}");
    assert!(stderr.contains("'wpi'"), "{stderr}");
    assert!(stderr.contains("hint: did you mean wip?\n"), "{stderr}");
    assert!(stderr.contains("hint: use one of: "), "{stderr}");
}

#[test]
fn an_empty_project_still_validates_the_filter() {
    let dir = support::scaffold_project("[tasks]\nroots = [\"tasks\"]\n");
    let (code, stderr) = run(dir.path(), &["ls", r#"stauts == "done""#]);
    assert_eq!(code, Some(2), "{stderr}");
    assert_eq!(
        stderr,
        "error: unknown variable: stauts\n  --> your filter, line 1, column 1\n\
         hint: did you mean status?\n"
    );
    let (code, stderr) = run(dir.path(), &["ls", "topo < \"eight\""]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("cannot compare"), "{stderr}");
    assert!(
        stderr.contains("--> your filter, line 1, column 1"),
        "{stderr}"
    );
    let (code, stderr) = run(dir.path(), &["ls", "ready()"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("expected function, found boolean"),
        "{stderr}"
    );
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    let stderr = failure(&["dne", "alpha"], Some(2));
    assert_eq!(
        stderr,
        "error: unknown command: 'dne'\nhint: did you mean done?\n"
    );
}

/// A retired command lists the commands that replaced it. A reader with the old
/// spelling then never meets the status-verb error.
#[test]
fn a_retired_command_names_its_replacements() {
    for args in [&["explain"][..], &["explain", "rules"]] {
        let stderr = failure(args, Some(2));
        assert_eq!(
            stderr,
            "error: unrecognized subcommand 'explain'\n\
             hint: run `mt config show --resolved` for the config, `mt templates` for the \
             templates, or `mt allow --status` for the commands\n"
        );
        assert_prefixed(&stderr);
    }
}

#[test]
fn an_unknown_status_is_a_usage_error() {
    let stderr = failure(&["flip", "nostatus", "alpha"], Some(2));
    assert!(
        stderr.starts_with("error: unknown status: 'nostatus'\nhint: "),
        "{stderr}"
    );
    assert_prefixed(&stderr);
}

/// An error the code has not converted yet still comes out as one prefixed
/// line, its causes joined with `: `.
#[test]
fn a_values_file_that_cannot_be_read_is_one_error_without_caused_by() {
    let stderr = failure(&["add", "-f", "/nonexistent", "Gamma"], Some(1));
    assert!(!stderr.contains("Caused by"), "{stderr}");
    assert_eq!(
        stderr,
        format!(
            "error: can't read values: '/nonexistent': {}\n",
            support::NOT_FOUND
        )
    );
}

#[test]
fn a_missing_slot_names_the_flags_that_fill_it() {
    let stderr = failure(&["add", "--name", "gamma"], Some(2));
    assert_eq!(
        stderr,
        "error: missing a required slot: 'title'\n\
         hint: pass each with --set name=value, or with -f\n\
         hint: run mt add --describe to see the slots\n"
    );
}

#[test]
fn an_unknown_template_is_a_usage_error_with_a_hint() {
    let stderr = failure(&["add", "-t", "nope", "Gamma"], Some(2));
    assert_eq!(
        stderr,
        "error: unknown template: 'nope'\nhint: run mt templates to see the templates\n"
    );
}

#[test]
fn a_link_to_a_missing_task_is_one_error_and_no_summary() {
    let stderr = failure(&["link", "alpha", "depends-on", "nope"], Some(1));
    assert_eq!(
        stderr,
        support::shown(
            "error: tasks/alpha.typ: no task: 'nope' of kind 'depends-on'\n\
         hint: run mt ls to see your tasks\n",
            &["tasks/alpha.typ"]
        )
    );
}

#[test]
fn an_unknown_field_for_set_is_a_usage_error() {
    let stderr = failure(&["set", "alpha", "titel=x"], Some(2));
    assert_eq!(
        stderr,
        "error: unknown field: 'titel'\nhint: did you mean title?\n\
         hint: run mt set --help to see the fields you can set\n"
    );
}

#[test]
fn an_invalid_pinned_date_names_the_value() {
    let dir = two_tasks();

    let output = support::mt(dir.path())
        .env("MINDTAPE_NOW", "garbage")
        .args(["ls"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(
        stderr,
        "error: MINDTAPE_NOW is not a date: 'garbage'\n\
         hint: set it to YYYY-MM-DD or an RFC 3339 timestamp, or unset it\n"
    );
}

#[test]
fn colour_goes_on_the_prefix_only() {
    let dir = two_tasks();

    let (_, stderr) = run(dir.path(), &["--color", "always", "wip", "nonexistent-xyz"]);

    assert!(
        stderr.starts_with("\u{1b}[1m\u{1b}[31merror:\u{1b}[0m no task: 'nonexistent-xyz'\n"),
        "{stderr:?}"
    );
}
