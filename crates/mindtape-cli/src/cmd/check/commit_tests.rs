//! Tests for `mt check --commit-msg`: the failure count that sums trailer
//! problems with rule breaches, the quiet flag that suppresses the success
//! line, and `warn_state_errors` printing each state that failed to evaluate.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use super::{run, warn_state_errors};
use crate::test_util::{make_project_with_lib, with_child_stderr, with_child_stdout};

use mindtape::test_support::PRELUDE;

const TASK: &str =
    mindtape::typst_task!("(\n  title: \"Write the parser\",\n  status: wip(2026, 6, 1),\n)\n");

/// A trailer that references no task is a ref problem, and an error-severity
/// rule the message breaks is a breach. This config makes one of each fire.
const RULE_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
     [commits]\ntrailer = \"Refs\"\n\n\
     [[commits.rules]]\n\
     name = \"subject-prefix\"\n\
     scope = \"commit\"\n\
     when = 'not tasks-only'\n\
     assert = 'subject.contains(regex(\"^docs\"))'\n\
     message = \"docs changes need a docs subject\"\n\
     severity = \"error\"\n";

/// A config with no commit rules. A well-formed message passes under it.
const PASS_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n[commits]\ntrailer = \"Refs\"\n";

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

/// The committed-clean repository `--commit-msg` needs: `staged_files` reads
/// the index, so `run` only works inside a git repo. `--no-gpg-sign` keeps a
/// developer's signing setup out of the seed commit.
fn commit_all(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@example.com"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--no-gpg-sign", "-q", "-m", "seed"]);
}

/// A committed project holding `parser.typ` under `config`.
fn committed(config: &str) -> (tempfile::TempDir, crate::util::Project) {
    let (dir, project) = make_project_with_lib(PRELUDE, &[("parser.typ", TASK)], config);
    commit_all(dir.path());
    (dir, project)
}

/// Write `message` to a `COMMIT_MSG` file under `dir`, returning its path.
fn message_file(dir: &Path, message: &str) -> std::path::PathBuf {
    let path = dir.join("COMMIT_MSG");
    std::fs::write(&path, message).unwrap();
    path
}

/// Stage a new non-task file, so `not tasks-only` holds.
fn stage(dir: &Path, rel: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"work\n").unwrap();
    git(dir, &["add", rel]);
}

/// The failure count is the sum of unresolved-trailer problems and breached
/// rules, so a message with one of each fails with a count of two. Replacing
/// `+` with `-` would cancel them to zero and report success.
#[test]
fn the_failure_count_sums_trailer_problems_and_rule_breaches() {
    let (dir, project) = committed(RULE_CONFIG);
    stage(dir.path(), "src/lib.rs");
    let message = message_file(dir.path(), "feat: x\n\nRefs: parsr\n");

    let result = run(&project, &message, true, false);
    assert!(
        result.is_err(),
        "one bad trailer plus one breached rule must fail: {result:?}"
    );
}

const QUIET_CHILD: &str = "_MT_CHECK_COMMIT_QUIET_CHILD";

/// `quiet` suppresses the success line: a valid message checked quietly stays
/// silent. Dropping the `!` would print it exactly when the caller asks for
/// quiet.
#[test]
fn quiet_suppresses_the_ok_line() {
    with_child_stdout(
        QUIET_CHILD,
        || {
            let (dir, project) = committed(PASS_CONFIG);
            let message = message_file(dir.path(), "feat: x\n\nRefs: parser\n");
            run(&project, &message, true, false).unwrap();
        },
        |stdout| {
            assert!(
                !stdout.contains("ok: commit message valid"),
                "quiet must print no success line: {stdout}"
            );
        },
    );
}

const WARN_CHILD: &str = "_MT_CHECK_COMMIT_WARN_CHILD";

/// `warn_state_errors` reports every state that holds a task file it cannot
/// evaluate, as a warning on stderr. Replacing the body with `()` would stay
/// silent.
#[test]
fn warn_state_errors_reports_each_state() {
    with_child_stderr(
        WARN_CHILD,
        || {
            let mut states = mindtape::CommitStates::default();
            states.head.errors.push(mindtape::LoadError {
                file: "tasks/head.typ".into(),
                message: "boom".to_owned(),
                ..mindtape::LoadError::default()
            });
            states.staged.errors.push(mindtape::LoadError {
                file: "tasks/staged.typ".into(),
                message: "broken".to_owned(),
                ..mindtape::LoadError::default()
            });
            warn_state_errors(&states, super::StateLabels::default(), None);
        },
        |stderr| {
            assert!(
                stderr.contains(&format!(
                    "warning: {} as HEAD: boom",
                    mindtape::display_path("tasks/head.typ")
                )),
                "the HEAD state's error must be reported: {stderr}"
            );
            assert!(
                stderr.contains(&format!(
                    "warning: {} as staged: broken",
                    mindtape::display_path("tasks/staged.typ")
                )),
                "the staged state's error must be reported: {stderr}"
            );
        },
    );
}
