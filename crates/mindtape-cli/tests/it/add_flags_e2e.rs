//! The scalar `mt add` flags, each of which is one `--set field=value` write.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// One flag, its value, the literal the filed task must carry, a stem, and the
/// config a project needs before the flag reaches a field.
const CASES: &[(&str, &str, &str, &str, &str)] = &[(
    "--start",
    "2026-11-01",
    "start: on(2026, 11, 1)",
    "started",
    "",
)];

#[test]
fn every_scalar_flag_writes_its_field() {
    for (flag, value, expected, name, declared) in CASES {
        let dir =
            support::scaffold_config(&format!("[tasks]\nroots = [\"tasks\"]\n\n{declared}"), &[]);
        support::add(dir.path(), &["--name", name, flag, value, "Flagged"]);
        let written =
            std::fs::read_to_string(dir.path().join("tasks").join(format!("{name}.typ"))).unwrap();
        assert!(written.contains(expected), "{flag}: {written}");
    }
}

/// Assert that `mt add` refuses the removed `flag` by name, with the
/// declared-field spelling that replaces it rather than clap's generic unknown
/// argument.
fn assert_removed_flag(flag: &str, value: &str, replacement: &str) {
    let dir = support::scaffold();
    let stderr = support::failed(
        dir.path(),
        &["add", flag, value, "Flagged"],
        &format!("{flag} must be refused"),
    );
    assert!(stderr.contains(flag), "{stderr}");
    assert!(stderr.contains(replacement), "{stderr}");
}

#[test]
fn the_removed_assignee_flag_points_at_x_assignee() {
    assert_removed_flag("--assignee", "ada", "--set x-assignee=<name>");
}

#[test]
fn the_removed_difficulty_flag_points_at_x_difficulty() {
    assert_removed_flag("--difficulty", "3", "--set x-difficulty=<value>");
}

#[test]
fn the_removed_priority_flag_points_at_x_priority() {
    assert_removed_flag("--priority", "6", "--set x-priority.impact=<n>");
}

#[test]
fn the_removed_due_flag_points_at_x_due() {
    assert_removed_flag("--due", "2026-12-01", "--set x-due=<YYYY-MM-DD>");
}

/// `status` has its own add flag, so the generic writer's `mt flip` hint would
/// point at a task that does not exist yet.
#[test]
fn a_status_token_hints_the_add_flag_not_the_flip_command() {
    let dir = support::scaffold();

    let (ok, text) = support::run_text(dir.path(), &["add", "--set", "status=wip", "T"]);
    assert!(!ok, "{text}");
    assert!(text.contains("--status"), "{text}");
    assert!(!text.contains("mt flip"), "{text}");
}

#[test]
fn a_flag_and_set_naming_one_field_is_refused() {
    for (flag, value, _, name, declared) in CASES {
        let dir =
            support::scaffold_config(&format!("[tasks]\nroots = [\"tasks\"]\n\n{declared}"), &[]);
        let field = flag.trim_start_matches("--");
        let stderr = support::failed(
            dir.path(),
            &[
                "add",
                "--name",
                name,
                flag,
                value,
                "--set",
                &format!("{field}={value}"),
                "Twice",
            ],
            &format!("{flag} should conflict"),
        );
        assert!(stderr.contains("set twice"), "{flag}: {stderr}");
        assert!(stderr.contains(field), "{flag}: {stderr}");
    }
}
