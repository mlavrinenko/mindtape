//! End-to-end battery for `mt set`, which writes one core field of an existing
//! task from the CLI.
//!
//! The battery lives here, not in an inline `#[path]` unit test. Every arm then
//! goes through the real prelude, a real project on disk and the compiled
//! binary. A field write is for the file it leaves behind. The two properties
//! worth pinning are that the written literal re-evaluates and that a refused
//! write leaves the file byte-identical. Only an end-to-end run observes either
//! one.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use crate::support;

/// A bounded `x-weight`, which makes the project refuse an out-of-range value
/// rather than `set` itself, an allow-list of tags, and a declared `x-kind`.
/// The hazardous-value arm writes that field, and the `on(...)` arm `x-due`.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
[tasks.fields.x-weight]\ntype = { type = \"integer\", minimum = 0, maximum = 9 }\n\n\
[tasks.fields.x-kind]\ntype = \"string\"\n\n\
[tasks.fields.x-assignee]\ntype = \"string\"\n\n\
[tasks.fields.x-due]\ntype = \"date\"\n\n\
[[tasks.status]]\nvalue = \"wip\"\n\n\
[[tasks.status]]\nvalue = \"done\"\nterminal = true\n\n\
[[tasks.waits]]\nname = \"ci\"\nrun = [\"true\"]\n";

/// The subject every arm writes to: a title, a status, and one tag already in
/// place, so both the insert and the replace path have something to act on.
const SUBJECT: &str = mindtape::typst_task!(
    "(\n  \
title: \"Wire OAuth\",\n  \
status: wip(2026, 6, 1),\n  \
tags: (\"backend\",),\n\
)\n\n== Summary\n\nBody.\n"
);

fn scaffold() -> tempfile::TempDir {
    support::scaffold_config(CONFIG, &[("wire-oauth.typ", SUBJECT)])
}

fn read(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("tasks/wire-oauth.typ")).unwrap()
}

/// `mt set <task> <token>`, asserting success and returning the file after it.
fn set_ok(dir: &Path, token: &str) -> String {
    support::run_ok(dir, &["set", "wire-oauth", token]);
    read(dir)
}

/// `mt set <task> <token>`, asserting refusal and returning stderr.
fn set_err(dir: &Path, token: &str) -> String {
    support::stderr_of(&support::assert_fails(dir, &["set", "wire-oauth", token]))
}

/// Assert `token` earns a refusal carrying every `needle`, and the file stays
/// byte-identical: what the whole `pre_write` detour buys.
fn assert_refused(dir: &Path, token: &str, needles: &[&str]) {
    let before = read(dir);
    let stderr = set_err(dir, token);
    for needle in needles {
        assert!(stderr.contains(needle), "{token}: {stderr}");
    }
    assert_eq!(read(dir), before, "{token}: a refused write must not land");
}

/// One arm per literal shape `set` renders: a quoted string, a bare number, an
/// `on(...)` date. All three land in the same file. The run then also proves
/// that repeated writes compose rather than clobbering each other.
#[test]
fn writes_a_scalar_field_of_each_shape() {
    let dir = scaffold();

    let written = set_ok(dir.path(), "x-weight=8");
    assert!(written.contains("x-weight: 8"), "{written}");

    let written = set_ok(dir.path(), "x-due=2026-07-01");
    assert!(written.contains("x-due: on(2026, 7, 1)"), "{written}");

    let written = set_ok(dir.path(), "x-assignee=ada");
    assert!(written.contains("x-assignee: \"ada\""), "{written}");

    // The whole point of writing through `mt`: what lands still validates.
    support::check_ok(dir.path());
}

/// A written field ends on the command that reads the task back.
#[test]
fn a_set_write_ends_on_the_command_that_reads_the_task() {
    let dir = scaffold();
    let stdout = support::stdout(dir.path(), &["set", "wire-oauth", "x-weight=8"]);
    assert_eq!(
        stdout.lines().last(),
        Some("next: mt eval wire-oauth"),
        "{stdout}"
    );
    let evaluated = support::stdout(dir.path(), &["eval", "wire-oauth"]);
    assert!(evaluated.contains("Wire OAuth"), "{evaluated}");
}

/// A write to a field already present replaces it rather than doubling it.
#[test]
fn replaces_an_existing_value() {
    let dir = scaffold();

    let written = set_ok(dir.path(), "title=Wire OAuth properly");
    assert!(
        written.contains("title: \"Wire OAuth properly\""),
        "{written}"
    );
    assert!(!written.contains("\"Wire OAuth\","), "{written}");
}

/// `+=` appends to a list field and keeps what is already there. A second run
/// of the same append leaves the file unchanged.
#[test]
fn appends_to_a_list_field_and_is_idempotent() {
    let dir = scaffold();

    let written = set_ok(dir.path(), "tags+=auth");
    assert!(
        written.contains("tags: (\"backend\", \"auth\")"),
        "{written}"
    );

    let again = set_ok(dir.path(), "tags+=auth");
    assert_eq!(written, again, "a re-run must write nothing");
}

/// `=` on a list field replaces the whole list rather than appending to it.
#[test]
fn plain_assignment_replaces_a_list_field() {
    let dir = scaffold();

    let written = set_ok(dir.path(), "tags=frontend");
    assert!(written.contains("tags: (\"frontend\",)"), "{written}");
    assert!(!written.contains("backend"), "{written}");
}

/// A value the project refuses leaves the file exactly as it was, which is what
/// the whole `pre_write` detour buys. The file doesn't need repair.
#[test]
fn a_refused_value_leaves_the_file_byte_identical() {
    let dir = scaffold();

    assert_refused(dir.path(), "x-weight=99", &["x-weight"]);
}

/// `mt set` refuses an unknown field by name, with a suggestion and the
/// writable fields listed, the way it already refuses an unknown `--set` key.
#[test]
fn an_unknown_field_is_refused_by_name() {
    let dir = scaffold();
    let before = read(dir.path());

    let stderr = set_err(dir.path(), "titel=nope");
    assert!(
        stderr.starts_with("error: unknown field: 'titel'\n"),
        "{stderr}"
    );
    assert!(stderr.contains("hint: did you mean title?\n"), "{stderr}");
    assert!(stderr.contains("hint: run mt set --help"), "{stderr}");
    assert_eq!(read(dir.path()), before);
}

/// A core field `set` deliberately does not write names the command that does,
/// rather than reporting it as a typo.
#[test]
fn a_field_with_its_own_command_names_that_command() {
    let dir = scaffold();

    let stderr = set_err(dir.path(), "status=done");
    assert!(stderr.contains("mt flip"), "{stderr}");

    let stderr = set_err(dir.path(), "links=other.typ");
    assert!(stderr.contains("mt link"), "{stderr}");
}

/// `mt set` refuses a value of the wrong shape for the field before it
/// evaluates anything, naming the field and what it takes.
#[test]
fn a_wrong_shaped_value_is_refused_naming_the_field() {
    let dir = scaffold();

    let stderr = set_err(dir.path(), "x-weight=high");
    assert!(stderr.contains("x-weight"), "{stderr}");

    let stderr = set_err(dir.path(), "x-due=next tuesday");
    assert!(stderr.contains("YYYY-MM-DD"), "{stderr}");

    // `+=` is a list operator; a scalar field says so instead of appending.
    let stderr = set_err(dir.path(), "x-weight+=8");
    assert!(stderr.contains("list"), "{stderr}");
}

/// Markup-hazardous text survives the round trip: the value is a Typst string
/// literal, and Typst evaluates nothing in it on the way back in.
#[test]
fn a_hazardous_string_value_survives_the_round_trip() {
    let dir = scaffold();

    support::run_ok(
        dir.path(),
        &[
            "set",
            "wire-oauth",
            &format!("x-kind={}", support::MARKUP_HAZARDS),
        ],
    );

    let listed = support::ok(dir.path(), &["ls", "", "--json"]);
    let stdout = String::from_utf8_lossy(&listed.get_output().stdout).into_owned();
    assert!(stdout.contains(support::MARKUP_HAZARDS), "{stdout}");
}

/// A refused write opens at the offending field's line, like `mt check`.
#[test]
fn a_refused_set_reports_the_file_and_line_of_the_breach() {
    let dir = scaffold();
    let stderr = set_err(dir.path(), "x-weight=99");
    assert!(
        stderr.contains(&support::shown(
            "error: tasks/wire-oauth.typ:",
            &["tasks/wire-oauth.typ"]
        )),
        "{stderr}"
    );
}

/// A refused write that inserts a field has no line of its own on disk. The
/// breach then opens at the `task.with(…)` call that is there, not at a line
/// of the unwritten candidate.
#[test]
fn a_refused_insert_points_at_the_call_on_disk() {
    let dir = scaffold();
    let stderr = set_err(dir.path(), "x-weight=99");
    assert!(
        stderr.contains(&support::shown(
            "error: tasks/wire-oauth.typ:3: x-weight:",
            &["tasks/wire-oauth.typ"]
        )),
        "{stderr}"
    );
}

/// A refused write that replaces a field opens at that field's line on disk.
#[test]
fn a_refused_replace_points_at_the_field_on_disk() {
    let dir = scaffold();
    let written = set_ok(dir.path(), "x-weight=5");
    let line = written
        .lines()
        .position(|text| text.trim_start().starts_with("x-weight:"))
        .unwrap()
        + 1;
    // Put a long note ahead of it so the candidate's own line would differ.
    let padded = written.replacen("title:", "// a\n  // b\n  title:", 1);
    mindtape::write_atomic(&dir.path().join("tasks/wire-oauth.typ"), padded.as_bytes()).unwrap();
    let stderr = set_err(dir.path(), "x-weight=99");
    let expected = support::shown(
        &format!("error: tasks/wire-oauth.typ:{}: x-weight:", line + 2),
        &["tasks/wire-oauth.typ"],
    );
    assert!(stderr.contains(&expected), "{stderr}\n{padded}");
}

/// A task whose show rule calls an alias of `task` has no literal
/// `task.with(...)` call for the field write to land in. `mt set` refuses it by
/// name, the file's own path in the message, and leaves the task
/// byte-identical.
#[test]
fn a_task_with_an_aliased_call_is_refused_and_left_untouched() {
    let dir = scaffold();
    let body = support::write_aliased_task(dir.path(), "wire-oauth");

    let stderr = set_err(dir.path(), "title=Renamed");
    assert!(
        stderr.contains("can't find the task.with") && stderr.contains("wire-oauth.typ"),
        "{stderr}"
    );
    assert_eq!(read(dir.path()), body, "a refused write must not land");
}

/// Every field in the shared writable table accepts its own literal shape
/// through the one `mt set` path.
#[test]
fn every_writable_field_can_be_set() {
    let dir = scaffold();
    for (token, expected) in [
        ("title=Renamed", "title: \"Renamed\""),
        ("x-weight=7", "x-weight: 7"),
        ("x-kind=feat", "x-kind: \"feat\""),
        ("x-assignee=ada", "x-assignee: \"ada\""),
        ("waits-on=ci:abc", "waits-on: (\"ci:abc\",)"),
        ("tags+=auth", "tags: (\"backend\", \"auth\")"),
        ("x-due=2026-07-01", "x-due: on(2026, 7, 1)"),
        ("start=2026-07-02", "start: on(2026, 7, 2)"),
    ] {
        let written = set_ok(dir.path(), token);
        assert!(written.contains(expected), "{token}: {written}");
    }
}

/// A directory is not a field: `mt mv` only renames a filed task, and only
/// `--dir` chooses a folder when adding, so `mt set` says so rather than
/// treating `dir` as a typo.
#[test]
fn dir_is_refused_with_the_add_or_rename_hint() {
    let dir = scaffold();

    assert_refused(
        dir.path(),
        "dir=elsewhere",
        &["--dir", "mt mv only renames"],
    );
}

/// A project that declares its own fields: a bounded string, a list, a bool, a
/// number, a date, and a record that stays a hand edit.
const X_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
[[tasks.status]]\nvalue = \"wip\"\n\n\
[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\", \"beta\"] }\n\n\
[tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n\n\
[tasks.fields.x-shipped]\ntype = \"boolean\"\n\n\
[tasks.fields.x-points]\ntype = \"number\"\n\n\
[tasks.fields.x-due]\ntype = \"date\"\n\n\
[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" } }\n";

fn x_scaffold() -> tempfile::TempDir {
    support::scaffold_config(X_CONFIG, &[("wire-oauth.typ", SUBJECT)])
}

/// A declared `x-` field is writable, with the literal its type spells, and
/// the file it lands in still validates.
#[test]
fn a_declared_field_takes_the_literal_its_type_spells() {
    let dir = x_scaffold();

    for (token, expected) in [
        ("x-machine=alpha", "x-machine: \"alpha\""),
        ("x-shipped=true", "x-shipped: true"),
        ("x-points=3", "x-points: 3"),
        ("x-due=2026-07-01", "x-due: on(2026, 7, 1)"),
        ("x-owners+=max", "x-owners: (\"max\",)"),
    ] {
        let written = set_ok(dir.path(), token);
        assert!(written.contains(expected), "{token}: {written}");
    }
    support::check_ok(dir.path());
}

/// `+=` appends to a declared list field and is idempotent, the same as
/// `tags`.
#[test]
fn a_declared_list_appends_and_is_idempotent() {
    let dir = x_scaffold();

    let written = set_ok(dir.path(), "x-owners+=ada");
    assert!(written.contains("x-owners: (\"ada\",)"), "{written}");
    let written = set_ok(dir.path(), "x-owners+=max");
    assert!(
        written.contains("x-owners: (\"ada\", \"max\")"),
        "{written}"
    );
    let again = set_ok(dir.path(), "x-owners+=max");
    assert_eq!(written, again, "a re-run must write nothing");
}

/// A value the project's own `values` list refuses never reaches the file.
#[test]
fn a_declared_field_refuses_a_value_the_project_rejects() {
    let dir = x_scaffold();

    assert_refused(dir.path(), "x-machine=gamma", &["x-machine"]);
}

/// A record field earns the hand-edit refusal, and a dotted path writes the one
/// leaf it points at.
#[test]
fn a_record_field_names_the_hand_edit_and_a_dotted_path_writes() {
    let dir = x_scaffold();

    assert_refused(dir.path(), "x-goals=3", &["hand edit"]);

    let written = set_ok(dir.path(), "x-goals.impact=3");
    assert!(written.contains("x-goals: (impact: 3)"), "{written}");
    support::check_ok(dir.path());
}

/// A project whose `x-goals` is a record of records of records, and a task that
/// already carries one, laid out the way an author writes it.
const NESTED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
[[tasks.status]]\nvalue = \"wip\"\n\n\
[tasks.fields.x-goals]\n\
type = { type = \"object\", properties = { product = { type = \"object\", properties = { readable-tasks = { type = \"object\", properties = { effect = { type = \"string\", enum = [\"helps\", \"neutral\"] }, reason = \"string\", confidence = \"string\" } } } } } }\n";

const NESTED_SUBJECT: &str = mindtape::typst_task!(
    r#"(
  title: "Ship the readable task list",
  status: wip(2026, 6, 1),
  x-goals: (
    product: (
      readable-tasks: (
        effect: "helps",
        reason: "a reader names the open work in one line",
      ),
    ),
  ),
)
"#
);

fn nested_scaffold() -> tempfile::TempDir {
    support::scaffold_config(NESTED_CONFIG, &[("wire-oauth.typ", NESTED_SUBJECT)])
}

/// A leaf rewrite replaces that one value span. Every other leaf, the author's
/// order, the line breaks and the prose stay as written, and the file still
/// validates.
#[test]
fn a_dotted_path_rewrites_one_leaf_and_keeps_the_layout() {
    let dir = nested_scaffold();
    let before = read(dir.path());

    let written = set_ok(dir.path(), "x-goals.product.readable-tasks.effect=neutral");
    assert_eq!(written, before.replace("\"helps\"", "\"neutral\""));
    support::check_ok(dir.path());
}

/// A leaf the dict lacks appends at the end of the literal, so a required
/// record field stops being a dead end.
#[test]
fn a_dotted_path_appends_a_key_the_dict_lacks() {
    let dir = nested_scaffold();

    let written = set_ok(dir.path(), "x-goals.product.readable-tasks.confidence=high");
    assert!(
        written.contains("        confidence: \"high\",\n      ),"),
        "{written}"
    );
    support::check_ok(dir.path());
}

/// A record the task lacks becomes a new `task.with(…)` argument, spelled from
/// the path and the value.
#[test]
fn a_dotted_path_writes_a_record_the_task_lacks() {
    let dir = x_scaffold();

    let written = set_ok(dir.path(), "x-goals.impact=3");
    assert!(written.contains("x-goals: (impact: 3)"), "{written}");
    support::check_ok(dir.path());
}

/// A key the declared type does not carry reads as an unknown field, and a
/// record leaf earns the hand-edit refusal. The file stays as it was.
#[test]
fn a_dotted_path_refuses_a_key_the_type_lacks() {
    let dir = nested_scaffold();

    assert_refused(
        dir.path(),
        "x-goals.product.readable-tasks.nope=1",
        &["unknown field"],
    );
    assert_refused(dir.path(), "x-goals.product=1", &["hand edit"]);
}

/// A leaf value the project's own type refuses never reaches the file, the same
/// as a scalar field's.
#[test]
fn a_refused_leaf_value_leaves_the_file_byte_identical() {
    let dir = nested_scaffold();

    assert_refused(
        dir.path(),
        "x-goals.product.readable-tasks.effect=hurts",
        &["x-goals"],
    );
}

/// The refusal for an unknown name lists the project's declared `x-` fields
/// beside the core ones, so a near-miss of one earns a suggestion.
#[test]
fn the_refusal_knows_the_declared_fields() {
    let dir = x_scaffold();

    let stderr = set_err(dir.path(), "x-machin=alpha");
    assert!(stderr.contains("did you mean x-machine?"), "{stderr}");
}

/// `mt set --help` lists the fields the project declares, so the help cannot
/// drift from what the command writes.
#[test]
fn the_help_lists_the_declared_fields() {
    let dir = x_scaffold();
    let help = support::stdout(dir.path(), &["set", "--help"]);
    assert!(help.contains("`x-machine`"), "{help}");
    assert!(help.contains("`x-owners`"), "{help}");
    assert!(!help.contains("`x-goals`"), "{help}");
}
