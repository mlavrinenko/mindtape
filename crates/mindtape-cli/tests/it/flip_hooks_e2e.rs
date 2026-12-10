//! End-to-end tests for `[[on.flip]]` hooks, driven through the `mt` binary.
//!
//! The central test is [`read_commands_run_no_flip_action`]. `mt flip` is the
//! only command that runs an action, and a read that ran one would be a
//! surprise in every editor and commit hook `mt check` runs inside. A read may
//! run a `[[tasks.waits]]` checker, which `waits_e2e` covers.
//! Every other test here pins a gate's effect on the write, and the last
//! battery what a `run` does before `mt allow` records the config's commands.
//! Its stub commands run the same under `sh -c` and `cmd /C`.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::write_file;
use std::path::Path;

use crate::support;

const TASK: &str = mindtape::typst_task!(
    "(\n  title: \"Alpha\",\n  status: wip(2026, 6, 1),\n)\n\n\
     == Summary\n\nBody.\n"
);

const LEGEND: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [[tasks.status]]\nvalue = \"wip\"\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\n";

/// A project holding one `wip` task and `hooks` appended to its config, with
/// the config's commands allowed.
fn project(hooks: &str) -> tempfile::TempDir {
    let dir = unallowed(hooks);
    support::allow(dir.path());
    dir
}

/// [`project`] before anyone ran `mt allow`.
fn unallowed(hooks: &str) -> tempfile::TempDir {
    let dir = support::scaffold_project(&format!("{LEGEND}{hooks}"));
    write_file(dir.path(), "tasks/alpha.typ", TASK);
    dir
}

fn cmd(dir: &Path, args: &[&str]) -> assert_cmd::Command {
    let mut command = support::mt(dir);
    command.args(args);
    command
}

/// `mt <args>` in `dir`, asserting success, and its stdout.
fn stdout_of(dir: &Path, args: &[&str]) -> String {
    let assertion = cmd(dir, args).assert().success();
    String::from_utf8_lossy(&assertion.get_output().stdout).into_owned()
}

/// The text of `name` under `dir`.
fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn task_source(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("tasks/alpha.typ")).unwrap()
}

/// A hook that leaves `fired` behind when its command runs.
const SENTINEL_HOOK: &str = "[[on.flip]]\nwhen = ''\n\
                             before = [{ run = \"touch fired\", gate = true }]\n";

/// The safety property of the whole feature: only `mt flip` runs actions.
///
/// The hook fires on every transition, so a single read command reaching the
/// runner would leave the sentinel behind. The trailing `mt flip` proves the
/// sentinel mechanism works at all. Without it this test would pass on a
/// hook that never ran for anyone.
#[test]
fn read_commands_run_no_flip_action() {
    let dir = project(SENTINEL_HOOK);
    let sentinel = dir.path().join("fired");
    for args in [
        &["check"][..],
        &["ls"],
        &["ls", "--json"],
        &["ls", "--format", "csv"],
        &["templates"],
        &["graph"],
        &["config", "show"],
        &["eval", "tasks/alpha.typ"],
    ] {
        cmd(dir.path(), args).assert().success();
        assert!(
            !sentinel.exists(),
            "`mt {}` executed a configured command",
            args.join(" ")
        );
    }

    cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .success();
    assert!(sentinel.exists(), "flip must run the action");
}

#[test]
fn a_passing_gate_allows_the_flip() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ run = \"true\", gate = true }]\n",
    );
    cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .success();
    assert!(task_source(dir.path()).contains("done("));
}

#[test]
fn a_failing_gate_refuses_the_flip_and_writes_nothing() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\n\
         before = [{ run = 'echo needs-review >&2 && exit 2', gate = true, \
         message = \"a human has to look first\" }]\n",
    );
    let before = task_source(dir.path());
    let assertion = cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .failure();
    let output = assertion.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        stdout.contains("needs-review"),
        "output must surface: {stdout}"
    );
    assert_eq!(
        stderr,
        "error: gate failed: 'echo needs-review >&2 && exit 2': exit 2\n\
         hint: a human has to look first\n\
         hint: or pass --force to skip the gate; the status note records it\n",
        "one error, the config's message, the way past"
    );
    assert_eq!(before, task_source(dir.path()), "nothing may be written");
}

/// `--force` waives the gate, and the waiver lands in the status note so it is
/// still visible afterwards.
#[test]
fn force_waives_the_gate_and_records_it_in_the_note() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ run = \"false\", gate = true }]\n",
    );
    cmd(dir.path(), &["flip", "done", "alpha", "--force"])
        .assert()
        .success();
    let source = task_source(dir.path());
    assert!(source.contains("forced past failing gate"), "{source}");
    assert!(
        source.contains("false"),
        "the waived command is named: {source}"
    );

    // The note is real content, not just text in the file: it reads back.
    let note = support::status_note(dir.path());
    assert!(note.contains("forced past failing gate"), "{note}");
}

/// A `-m` note keeps its text, and the waiver appends to it.
#[test]
fn a_waiver_is_appended_to_an_authored_note() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ run = \"false\", gate = true }]\n",
    );
    cmd(
        dir.path(),
        &["flip", "done", "alpha", "--force", "-m", "shipped by hand"],
    )
    .assert()
    .success();
    let note = support::status_note(dir.path());
    assert!(note.starts_with("shipped by hand"), "{note}");
    assert!(note.contains("forced past failing gate"), "{note}");
}

/// `into(...)` scopes a hook to one target status.
#[test]
fn into_scopes_the_hook_to_its_target_status() {
    let dir = project(
        "[[tasks.status]]\nvalue = \"blocked\"\n\
         [[on.flip]]\nwhen = 'into(\"done\")'\n\
         before = [{ run = \"touch fired\", gate = true }]\n",
    );
    cmd(dir.path(), &["flip", "blocked", "alpha"])
        .assert()
        .success();
    assert!(!dir.path().join("fired").exists(), "wrong target fired");

    cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .success();
    support::assert_exists(dir.path(), "fired");
}

/// Actions run in declaration order, and a failed gate skips the rest.
#[test]
fn actions_run_in_order_and_stop_at_a_failed_gate() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [\
         { run = \"touch first\" }, \
         { run = \"false\", gate = true }, \
         { run = \"touch third\" }]\n",
    );
    cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .failure();
    assert!(
        dir.path().join("first").exists(),
        "the first action must run"
    );
    assert!(
        !dir.path().join("third").exists(),
        "a failed gate must skip what follows it"
    );
}

/// Piped stdout suppresses `show` and `list`, but the gate still runs. That is
/// the whole point of separating presentation from enforcement.
#[test]
fn show_and_list_are_silent_when_piped_but_gates_still_run() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [\
         { show = \"SENTINEL-TEXT\" }, \
         { list = '', title = \"SENTINEL-TITLE\" }, \
         { run = \"touch fired\", gate = true }]\n",
    );
    let stdout = stdout_of(dir.path(), &["flip", "done", "alpha"]);
    assert!(!stdout.contains("SENTINEL-TEXT"), "{stdout}");
    assert!(!stdout.contains("SENTINEL-TITLE"), "{stdout}");
    support::assert_exists_because(dir.path(), "fired", "the gate must still run");
}

/// A malformed hook is a config error at load, so it fails every command
/// equally rather than surprising the first flip that reaches it.
#[test]
fn a_malformed_hook_fails_at_load() {
    let dir = unallowed("[[on.flip]]\nwhen = 'into(\"shipped\")'\nbefore = [{ show = \"x\" }]\n");
    cmd(dir.path(), &["check"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("unknown status: 'shipped'"));
}

/// A command that leaves a mark, the same under `sh -c` and `cmd /C`.
const MARK: &str = "echo run>> runs.txt";

fn ran(dir: &Path) -> bool {
    dir.join("runs.txt").exists()
}

fn gate_hook(gate: bool) -> String {
    format!(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{{ run = {MARK:?}, gate = {gate} }}]\n"
    )
}

#[test]
fn an_unallowed_gate_refuses_the_flip_without_running_it() {
    let dir = unallowed(&gate_hook(true));
    let before = task_source(dir.path());

    let stderr = support::refusal(dir.path(), &["flip", "done", "alpha"]);
    assert!(!ran(dir.path()), "an unallowed gate must not run");
    assert!(
        stderr.contains(&format!("error: gate not allowed: '{MARK}'")),
        "{stderr}"
    );
    assert!(stderr.contains("then run mt allow"), "{stderr}");
    assert!(stderr.contains("or pass --force"), "{stderr}");
    assert_eq!(stderr.matches("warning:").count(), 1, "{stderr}");
    assert_eq!(before, task_source(dir.path()), "nothing may be written");
}

#[test]
fn force_waives_an_unallowed_gate_without_running_it() {
    let dir = unallowed(&gate_hook(true));

    support::run_ok(dir.path(), &["flip", "done", "alpha", "--force"]);

    assert!(!ran(dir.path()), "--force must not run an unallowed gate");
    let note = support::status_note(dir.path());
    assert!(note.contains("forced past failing gate"), "{note}");
    assert!(note.contains(MARK), "{note}");
}

#[test]
fn an_unallowed_run_without_gate_is_skipped_and_says_so() {
    let dir = unallowed(&gate_hook(false));

    let assertion = cmd(dir.path(), &["flip", "done", "alpha"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assertion.get_output().stdout).into_owned();

    assert!(!ran(dir.path()), "an unallowed run must not run");
    assert!(
        stdout.contains(&format!("skipped: {MARK} (not allowed)")),
        "{stdout}"
    );
    assert!(task_source(dir.path()).contains("done("));
}

#[test]
fn mt_allow_lists_a_flip_command_and_it_runs_after() {
    let dir = unallowed(&gate_hook(true));

    let allowed = support::stdout(dir.path(), &["allow"]);
    let (code, stderr) = support::run_stderr(dir.path(), &["flip", "done", "alpha"]);

    assert!(allowed.contains(MARK), "{allowed}");
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("warning:"), "{stderr}");
    assert!(ran(dir.path()), "an allowed gate runs");
}

// after the write

/// [`cmd_with_mt_on_path`], asserting success.
fn run_with_mt_on_path(dir: &Path, args: &[&str]) {
    support::mt_on_path(dir, args).assert().success();
}

/// An after-the-write command runs once the writes have landed: it reads the
/// status the flip stamped, and it runs once per landed task.
#[test]
fn an_after_command_runs_once_per_landed_task() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"x\" }]\n\
         after = [{ run = \"mt eval $MINDTAPE_TASK_FILE --json > after-$MINDTAPE_TASK_STEM.json && echo ran>> after.txt\" }]\n",
    );
    write_file(dir.path(), "tasks/beta.typ", TASK.replace("Alpha", "Beta"));

    run_with_mt_on_path(dir.path(), &["done", "alpha", "beta"]);

    for stem in ["alpha", "beta"] {
        let after = read(dir.path(), &format!("after-{stem}.json"));
        assert!(
            after.contains("\"done\""),
            "the write must land before the command reads it: {after}"
        );
    }
    assert_eq!(
        read(dir.path(), "after.txt").trim(),
        "ran\nran",
        "once per landed task"
    );
}

/// A failing after command warns and the flip still succeeds: the write already
/// landed, so nothing can refuse it.
#[test]
fn a_failing_after_command_warns_and_the_flip_succeeds() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"x\" }]\n\
         after = [{ run = \"exit 3\", message = \"refresh the task arms\" }]\n",
    );

    let stdout = stdout_of(dir.path(), &["flip", "done", "alpha"]);

    assert!(
        stdout.contains("warning: exit 3 (exit 3) — refresh the task arms"),
        "{stdout}"
    );
    assert!(task_source(dir.path()).contains("done("));
}

/// An after command waits for `mt allow` like every other `run`, and the flip
/// still lands.
#[test]
fn an_unallowed_after_command_is_skipped_and_the_flip_lands() {
    let dir = unallowed(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"x\" }]\n\
         after = [{ run = \"echo after>> after.txt\" }]\n",
    );

    let (code, stderr) = support::run_stderr(dir.path(), &["flip", "done", "alpha"]);

    assert_eq!(code, Some(0), "{stderr}");
    assert!(!dir.path().join("after.txt").exists(), "{stderr}");
    assert!(
        stderr.contains("echo after>> after.txt"),
        "the warning must name the held-back command: {stderr}"
    );
    assert!(task_source(dir.path()).contains("done("));
}

/// A `gate` in an after action is a config error: the write it would refuse has
/// already landed.
#[test]
fn a_gate_in_an_after_action_fails_at_load() {
    let dir = unallowed(
        "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\n\
         after = [{ run = \"true\", gate = true }]\n",
    );
    cmd(dir.path(), &["check"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("on.flip[0].after[0].gate"));
}

/// The batch revalidates after `after`, so a command that leaves the file
/// broken fails the flip. The check sees the file where `after` left it.
#[test]
fn the_revalidation_runs_after_the_after_actions() {
    let dir = project(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"x\" }]\n\
         after = [{ run = \"echo '#panic(\\\"broken\\\")' >> tasks/alpha.typ\" }]\n",
    );

    let (code, stderr) = support::run_stderr(dir.path(), &["flip", "done", "alpha"]);

    assert_ne!(code, Some(0), "{stderr}");
    assert!(stderr.contains("no longer loads"), "{stderr}");
}
