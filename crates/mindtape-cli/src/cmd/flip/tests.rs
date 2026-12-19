//! Tests for the `flip` command: status rewriting, shortcut parsing, batch.
//! The post-flip revalidation cluster lives in the `cmd/flip/tests_revalidate.rs`
//! sibling. `cmd/flip/tests_output.rs` reads this module's fixtures for its
//! child-process tests.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use clap::Parser;
use mindtape::parse_config;

use super::{FlipArgs, Shortcut, check_transition, hooks_enabled, run_with, status_edit};
use crate::diag::plain;
use crate::util::Project;

use mindtape::test_support::PRELUDE;

pub(super) const ALPHA: &str = mindtape::typst_task!(
    "(\n  title: \"Alpha\",\n  status: wip(2026, 6, 1),\n)\n\n== Summary\n\nBody.\n"
);

pub(super) const BETA: &str = mindtape::typst_task!(
    "(\n  title: \"Beta\",\n  status: blocked(2026, 6, 1),\n)\n\n== Summary\n\nBody.\n"
);

pub(super) const GAMMA: &str = mindtape::typst_task!(
    "(\n  title: \"Water plants\",\n  status: wip(2026, 6, 1),\n  recur: every(weeks: 1),\n)\n\n== Summary\n\nBody.\n"
);

pub(super) const STATELESS: &str =
    mindtape::typst_task!("(\n  title: \"Stateless\",\n)\n\n== Summary\n\nBody.\n");

/// A legend declaring `blocked`, which the embedded floor's status legend
/// leaves out. The fixture must write it to disk, not just hold it in memory:
/// `run_with` revalidates by reloading config from `.mindtape/config.toml`
/// after a flip.
pub(super) const LEGEND_CONFIG: &str = "[[tasks.status]]\nvalue = \"wip\"\n\
     [[tasks.status]]\nvalue = \"blocked\"\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\n";

/// A legend where `wip` and `done` are `unblocked`, and `done` is terminal.
pub(super) const UNBLOCKED_CONFIG: &str = "[[tasks.status]]\nvalue = \"proposed\"\n\
     [[tasks.status]]\nvalue = \"wip\"\nunblocked = true\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\nunblocked = true\n\
     [[tasks.status]]\nvalue = \"cancelled\"\nterminal = true\n";

/// A legend with a transition graph that declares `blocked` but leaves it
/// unreachable from the initial state (`wip` → `done` only). Flipping a task to
/// it must trip `run_with`'s post-flip revalidation.
pub(super) const REACHABLE_CONFIG: &str = "\
[[tasks.status]]\nvalue = \"wip\"\nto = [\"done\"]\n\
[[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
[[tasks.status]]\nvalue = \"blocked\"\n";

/// A legend whose `broken"done` value carries a double quote. Flipping to it
/// renders the generic `status("broken"done", …)`, a Typst syntax error. The
/// rewrite then lands on disk as a file that fails to reload, and the post-flip
/// `revalidate` must report that load error against the touched file.
pub(super) const BROKEN_RELOAD_CONFIG: &str = "\
[[tasks.status]]\nvalue = \"wip\"\n\
[[tasks.status]]\nvalue = \"broken\\\"done\"\n\
[[tasks.status]]\nvalue = \"done\"\nterminal = true\n";

/// Project rooted at `dir` with an in-tree `lib/` mindtape package override, so
/// `@local/mindtape` resolves without a global install. It also holds a real
/// `.mindtape/config.toml` with `config_text`, and `files` under `tasks/`. The
/// fixture writes the config to disk rather than only parsing it in memory,
/// because `run_with`'s post-flip revalidation reloads it from
/// `.mindtape/config.toml`. Without a matching file, that reload would see the
/// embedded floor's legend instead of `config_text`'s.
pub(super) fn setup(files: &[(&str, &str)], config_text: &str) -> (tempfile::TempDir, Project) {
    crate::test_util::make_project_with_lib(PRELUDE, files, config_text)
}

pub(super) fn flip_args(status: &str, tasks: &[&str]) -> FlipArgs {
    FlipArgs {
        status: Some(status.to_owned()),
        tasks: tasks.iter().map(|s| (*s).to_owned()).collect(),
        note: None,
        list: false,
        force: false,
        quiet: false,
        hyperlinks: Default::default(),
    }
}

/// A legend with a transition graph: wip → {blocked, done}, blocked → wip, and
/// terminal done reopening to wip. `initial` is wip, and every value is reachable.
const TRANSITION_CONFIG: &str = "[[tasks.status]]\nvalue = \"wip\"\nto = [\"blocked\", \"done\"]\n\
     [[tasks.status]]\nvalue = \"blocked\"\nto = [\"wip\"]\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\nto = [\"wip\"]\n";

pub(super) fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join("tasks").join(name)).unwrap()
}

/// A project holding `files` under `config_text`, asserting every file loaded.
pub(super) fn loaded(files: &[(&str, &str)], config_text: &str) -> (tempfile::TempDir, Project) {
    let (dir, project) = setup(files, config_text);
    assert_eq!(
        project.outcome.tasks.len(),
        files.len(),
        "fixture must load"
    );
    (dir, project)
}

/// Flip `name` to `status` in a fresh project holding `files` under
/// `config_text`, returning the tempdir and the rewritten body.
pub(super) fn flipped(
    files: &[(&str, &str)],
    config_text: &str,
    status: &str,
    name: &str,
) -> (tempfile::TempDir, String) {
    let (dir, project) = setup(files, config_text);
    run_with(&project, &flip_args(status, &[name])).unwrap();
    let body = read(dir.path(), &format!("{name}.typ"));
    (dir, body)
}

/// Flip `name` to `status` in a fresh project holding `files` under
/// `config_text`, asserting the file carries that status.
pub(super) fn assert_flipped(files: &[(&str, &str)], config_text: &str, status: &str, name: &str) {
    let (_dir, body) = flipped(files, config_text, status, name);
    assert!(body.contains(&format!("status: {status}(")), "{body}");
}

/// [`assert_flipped`] with `--force` on.
pub(super) fn assert_forced(files: &[(&str, &str)], config_text: &str, status: &str, name: &str) {
    let (dir, project) = setup(files, config_text);
    let mut args = flip_args(status, &[name]);
    args.force = true;
    run_with(&project, &args).unwrap();
    let body = read(dir.path(), &format!("{name}.typ"));
    assert!(body.contains(&format!("status: {status}(")), "{body}");
}

/// Flip `tasks` in one batch in a fresh project holding `files` under
/// `config_text`, returning the tempdir and `name`'s rewritten body.
pub(super) fn batch_flipped(
    files: &[(&str, &str)],
    config_text: &str,
    status: &str,
    tasks: &[&str],
    name: &str,
) -> (tempfile::TempDir, String) {
    let (dir, project) = setup(files, config_text);
    run_with(&project, &flip_args(status, tasks)).unwrap();
    let body = read(dir.path(), &format!("{name}.typ"));
    (dir, body)
}

/// [`batch_flipped`], asserting `name`'s file carries `status`.
pub(super) fn assert_batch_flipped(
    files: &[(&str, &str)],
    config_text: &str,
    status: &str,
    tasks: &[&str],
    name: &str,
) {
    let (_dir, body) = batch_flipped(files, config_text, status, tasks, name);
    assert!(body.contains(&format!("status: {status}(")), "{body}");
}

/// Assert that `body` carries `status`, then `needle`, naming `why` for the
/// second.
pub(super) fn assert_flipped_body(body: &str, status: &str, needle: &str, why: &str) {
    assert!(
        body.contains(&format!("status: {status}(")),
        "status not flipped: {body:?}"
    );
    assert!(body.contains(needle), "{why}: {body:?}");
}

/// Flip `name` to `status` in a fresh project holding `files` under
/// `config_text`, discarding the rewritten body.
pub(super) fn flip(files: &[(&str, &str)], config_text: &str, status: &str, name: &str) {
    let (_dir, _body) = flipped(files, config_text, status, name);
}

/// The refusal `mt flip` gives for `status` over `tasks`, with the tempdir the
/// refused project sits in.
pub(super) fn refused(
    files: &[(&str, &str)],
    config_text: &str,
    status: &str,
    tasks: &[&str],
) -> (tempfile::TempDir, String) {
    let (dir, project) = setup(files, config_text);
    let err = run_with(&project, &flip_args(status, tasks)).unwrap_err();
    (dir, plain(&err))
}

/// Assert that `mt flip` refuses `status` over `name` and leaves the file as
/// authored.
pub(super) fn assert_refused(files: &[(&str, &str)], config_text: &str, status: &str, name: &str) {
    let file = format!("{name}.typ");
    let authored = files.iter().find(|(path, _)| *path == file).unwrap().1;
    let (dir, project) = setup(files, config_text);
    assert_eq!(
        project.outcome.tasks.len(),
        files.len(),
        "fixture must load"
    );
    assert!(run_with(&project, &flip_args(status, &[name])).is_err());
    assert_eq!(read(dir.path(), &file), authored);
}

#[test]
fn flips_status_by_slug() {
    assert_flipped(&[("alpha.typ", ALPHA)], LEGEND_CONFIG, "done", "alpha");
}

#[test]
fn a_flip_refuses_an_ambiguous_header_or_a_helper_that_ignores_the_edit() {
    for binding in [
        "#let unused = task.with(title: \"Unused\")",
        "#let done(..args) = wip(2026, 6, 1)",
        "#let done(..args) = status(\"done\", 1990, 1, 1)",
        "#let done(y, m, d) = status(\"done\", y, m, d, note: [Unexpected])",
    ] {
        let source = ALPHA.replace("#show:", &format!("{binding}\n#show:"));
        assert_refused(&[("alpha.typ", &source)], LEGEND_CONFIG, "done", "alpha");
    }
}

/// A task whose body carries `indent` before `drift line`, the deep leading
/// indentation `mt add` and a surgical edit can leave behind.
fn drift_task(indent: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n#show: task.with(\n  \
         title: \"Drifty\",\n  status: wip(2026, 6, 1),\n)\n\n== Summary\n\n{indent}drift line\n"
    )
}

/// A flip canonicalizes a task body carrying deep leading indentation (the
/// `mt add`/surgical-edit drift) when `[format]` is on (the default).
#[test]
fn flip_formats_body_drift_by_default() {
    let drift = drift_task(&" ".repeat(40));
    let (_dir, body) = flipped(&[("drifty.typ", &drift)], LEGEND_CONFIG, "done", "drifty");
    assert_flipped_body(
        &body,
        "done",
        "\ndrift line\n",
        "body indentation not canonicalized",
    );
}

/// With `[format] enabled = false` the flip is a raw byte splice: the status
/// changes but the body's drift stays exactly as authored.
#[test]
fn flip_preserves_drift_when_format_disabled() {
    let indent = " ".repeat(40);
    let drift = drift_task(&indent);
    let config = format!("{LEGEND_CONFIG}[format]\nenabled = false\n");
    let (_dir, body) = flipped(&[("drifty.typ", &drift)], &config, "done", "drifty");
    assert_flipped_body(
        &body,
        "done",
        &format!("{indent}drift line"),
        "drift should survive with formatting off",
    );
}

#[test]
fn unknown_status_errors() {
    assert_refused(&[("alpha.typ", ALPHA)], LEGEND_CONFIG, "nope", "alpha");
}

#[test]
fn batch_applies_valid_and_reports_unresolved() {
    let (dir, project) = setup(&[("alpha.typ", ALPHA), ("beta.typ", BETA)], LEGEND_CONFIG);
    // One good slug, one nonexistent: the good one still flips, overall Err.
    let result = run_with(&project, &flip_args("done", &["alpha", "ghost"]));
    assert!(result.is_err(), "missing target must surface");
    assert!(read(dir.path(), "alpha.typ").contains("status: done("));
}

#[test]
fn restamp_keeps_same_status() {
    assert_flipped(&[("alpha.typ", ALPHA)], LEGEND_CONFIG, "wip", "alpha");
}

#[test]
fn list_verbs_succeeds() {
    let (_dir, project) = setup(&[], LEGEND_CONFIG);
    let mut args = flip_args("done", &[]);
    args.status = None;
    args.list = true;
    assert!(run_with(&project, &args).is_ok());
}

#[test]
fn note_flag_writes_content_block() {
    let (dir, project) = setup(&[("alpha.typ", ALPHA)], LEGEND_CONFIG);
    let mut args = flip_args("blocked", &["alpha"]);
    args.note = Some("waiting on review".to_owned());
    run_with(&project, &args).unwrap();
    assert!(
        read(dir.path(), "alpha.typ").contains("status: blocked(2026, 6, 1)[waiting on review]")
            || read(dir.path(), "alpha.typ").contains("[waiting on review]")
    );
}

#[test]
fn status_edit_shortcut_form() {
    let out = status_edit(ALPHA, "done", (2026, 6, 28), None).unwrap();
    assert!(out.contains("status: done(2026, 6, 28)"), "{out}");
}

#[test]
fn status_edit_verbose_form_for_custom() {
    let out = status_edit(ALPHA, "icebox", (2026, 6, 28), None).unwrap();
    assert!(
        out.contains("status: status(\"icebox\", 2026, 6, 28)"),
        "{out}"
    );
}

#[test]
fn status_edit_errors_without_task_call() {
    assert!(status_edit("not a task file", "done", (2026, 6, 28), None).is_err());
}

#[test]
fn shortcut_parses_status_and_tasks() {
    let parsed = Shortcut::try_parse_from(["done", "1b", "2c"]).unwrap();
    assert_eq!(parsed.args.status.as_deref(), Some("done"));
    assert_eq!(parsed.args.tasks, vec!["1b", "2c"]);
}

#[test]
fn shortcut_parses_note_flag() {
    let parsed = Shortcut::try_parse_from(["wip", "-m", "on it", "1b"]).unwrap();
    assert_eq!(parsed.args.status.as_deref(), Some("wip"));
    assert_eq!(parsed.args.note.as_deref(), Some("on it"));
    assert_eq!(parsed.args.tasks, vec!["1b"]);
}

// transition graph

fn status(name: &str) -> mindtape::Status {
    mindtape::Status {
        name: name.to_owned(),
        date: None,
        note: None,
    }
}

#[test]
fn transition_unconstrained_allows_any_move() {
    // LEGEND_CONFIG declares no `to`, so the graph is inactive: any edge passes.
    let legend = parse_config(LEGEND_CONFIG).unwrap().tasks.status;
    assert!(check_transition(&legend, Some(&status("wip")), "done").is_ok());
}

#[test]
fn transition_legal_edge_ok() {
    let legend = parse_config(TRANSITION_CONFIG).unwrap().tasks.status;
    assert!(check_transition(&legend, Some(&status("wip")), "done").is_ok());
    assert!(check_transition(&legend, Some(&status("done")), "wip").is_ok()); // reopen
}

#[test]
fn transition_illegal_edge_err() {
    let legend = parse_config(TRANSITION_CONFIG).unwrap().tasks.status;
    // blocked → done is not an edge (blocked only reopens to wip).
    let err = check_transition(&legend, Some(&status("blocked")), "done").unwrap_err();
    assert_eq!(
        plain(&err),
        "error: illegal transition: 'blocked → done'\n\
         hint: flip to an allowed status first, or pass --force to skip this check\n\
         note: allowed next: blocked → wip\n"
    );
}

#[test]
fn transition_self_restamp_always_allowed() {
    let legend = parse_config(TRANSITION_CONFIG).unwrap().tasks.status;
    // wip → wip, even though wip is not in its own `to` list.
    assert!(check_transition(&legend, Some(&status("wip")), "wip").is_ok());
}

#[test]
fn transition_unset_status_is_exempt() {
    let legend = parse_config(TRANSITION_CONFIG).unwrap().tasks.status;
    assert!(check_transition(&legend, None, "done").is_ok());
}

#[test]
fn transition_sink_message_names_terminal() {
    // A legend where done is a strict sink (no `to`), so leaving it is illegal.
    let cfg = "[[tasks.status]]\nvalue = \"wip\"\nto = [\"done\"]\n\
        [[tasks.status]]\nvalue = \"done\"\nterminal = true\n";
    let legend = parse_config(cfg).unwrap().tasks.status;
    let err = check_transition(&legend, Some(&status("done")), "wip").unwrap_err();
    assert_eq!(
        plain(&err),
        "error: illegal transition: 'done → wip'\n\
         hint: pass --force to skip this check\n\
         note: no transitions are declared from: 'done'\n"
    );
}

#[test]
fn flip_rejects_illegal_transition_and_keeps_file() {
    // BETA is `blocked`; blocked → done is not a declared edge.
    assert_refused(&[("beta.typ", BETA)], TRANSITION_CONFIG, "done", "beta");
}

#[test]
fn flip_allows_legal_transition() {
    // BETA is `blocked`; blocked → wip is a declared reopen edge.
    assert_flipped(&[("beta.typ", BETA)], TRANSITION_CONFIG, "wip", "beta");
}

#[test]
fn flip_to_terminal_preserves_recur_field() {
    // `mt done` on a recurring task stays a pure close: it never strips
    // `recur`, so `mt recur` stays callable on the now-done task.
    let (_dir, out) = flipped(&[("gamma.typ", GAMMA)], LEGEND_CONFIG, "done", "gamma");
    assert!(out.contains("status: done("));
    assert!(out.contains("recur: every(weeks: 1)"));
}

#[test]
fn flip_force_bypasses_the_graph() {
    assert_forced(&[("beta.typ", BETA)], TRANSITION_CONFIG, "done", "beta");
}

#[test]
fn hooks_need_a_terminal_and_a_non_quiet_run() {
    assert!(hooks_enabled(false, true), "quiet off, tty on: hooks run");
    assert!(!hooks_enabled(true, true), "quiet suppresses hooks");
    assert!(!hooks_enabled(false, false), "a pipe suppresses hooks");
}
