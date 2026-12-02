//! `[tasks.retired]` end to end: a terminal task loads with the old spelling,
//! an open task is refused, the readers refuse the name, and `mt add` never
//! writes one even when it skips verification.
#![allow(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::indexing_slicing
)]

use crate::support::{
    check_ok, describe_slot_names, failed, json, project_with_template_and_config, run_ok,
    run_text, scaffold_project, stdout,
};
use mindtape::test_support::write_file;

/// A minimal project that retires `kind`.
const RETIRED: &str = "[tasks]\nroots = [\"tasks\"]\n\n[tasks.retired]\nfields = [\"kind\"]\n";

/// A task source at `status` that writes `kind`.
fn kind_task(title: &str, status: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.5.0\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: {status},\n  kind: \"fix\",\n)\n"
    )
}

/// A task source that writes `x-kind`, the field that replaced the retired
/// name.
fn x_kind_task(title: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.5.0\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: proposed(2026, 6, 1),\n  x-kind: \"fix\",\n)\n"
    )
}

/// `mt config show --resolved` prints the retirement table the project wrote.
#[test]
fn config_show_resolved_prints_the_retired_fields() {
    let dir = scaffold_project(RETIRED);
    let text = stdout(dir.path(), &["config", "show", "--resolved"]);
    assert!(text.contains("[tasks.retired]"), "{text}");
    assert!(text.contains("fields = [\"kind\"]"), "{text}");
}

/// A terminal task keeps the old spelling and `mt check` ignores the value. It
/// never reaches the canonical record.
#[test]
fn a_terminal_task_that_writes_a_retired_field_loads_and_checks() {
    let dir = scaffold_project(RETIRED);
    write_file(
        dir.path(),
        "tasks/closed.typ",
        kind_task("Closed", "done(2026, 6, 1)"),
    );
    check_ok(dir.path());
    let row = json(dir.path(), &["eval", "closed", "--json"]);
    assert!(row.pointer("/extras/kind").is_none(), "{row}");
}

/// An open task that writes the retired name fails, and the hint names the
/// `x-` spelling that replaces it.
#[test]
fn an_open_task_that_writes_a_retired_field_is_refused() {
    let dir = scaffold_project(RETIRED);
    write_file(
        dir.path(),
        "tasks/open.typ",
        kind_task("Open", "wip(2026, 6, 1)"),
    );
    let (ok, text) = run_text(dir.path(), &["check"]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("retired field `kind` may only appear on a terminal task"),
        "{text}"
    );
    assert!(
        text.contains("write `x-kind` instead, or close the task"),
        "{text}"
    );
}

/// The readers refuse the retired name: no column, no filter field, no write.
#[test]
fn the_readers_refuse_a_retired_name() {
    let dir = scaffold_project(RETIRED);
    write_file(dir.path(), "tasks/open.typ", x_kind_task("Open"));
    let columns = failed(dir.path(), &["ls", "--columns", "kind"], "columns");
    assert!(columns.contains("kind"), "{columns}");
    let filter = failed(dir.path(), &["ls", "kind == \"fix\""], "filter");
    assert!(filter.contains("kind"), "{filter}");
    let set = failed(dir.path(), &["set", "open", "kind=fix"], "set");
    assert!(set.contains("kind"), "{set}");
}

/// `mt add --set` refuses a retired name before any verification runs.
#[test]
fn add_refuses_a_retired_set_even_without_verification() {
    let dir = scaffold_project(RETIRED);
    let stderr = failed(
        dir.path(),
        &[
            "add",
            "--no-verify",
            "--set",
            "title=T",
            "--set",
            "kind=fix",
        ],
        "a retired --set",
    );
    assert!(stderr.contains("field is retired"), "{stderr}");
    assert!(stderr.contains("x- spelling"), "{stderr}");
}

/// A template that writes a retired name is refused even under `--no-verify`.
#[test]
fn add_refuses_a_template_that_writes_a_retired_field() {
    let template = "#import \"@local/mindtape:0.5.0\": *\n\n#show: task.with(\n  title: slot(\"title\"),\n  kind: \"fix\",\n)\n";
    let dir = project_with_template_and_config(RETIRED, template);
    let stderr = failed(
        dir.path(),
        &["add", "--no-verify", "--set", "title=T"],
        "a retired template field",
    );
    assert!(
        stderr.contains("the template writes a retired field"),
        "{stderr}"
    );
    assert!(stderr.contains("kind"), "{stderr}");
}

/// `x-kind` stays an ordinary field: the template writes one, `mt add` asks
/// for no retired name, and the value lands in `extras`.
#[test]
fn a_declared_x_kind_is_unaffected() {
    let template = "#import \"@local/mindtape:0.5.0\": *\n\n#show: task.with(\n  title: slot(\"title\"),\n  x-kind: \"fix\",\n)\n";
    let dir = project_with_template_and_config(RETIRED, template);
    assert!(!describe_slot_names(dir.path()).contains(&"kind".to_owned()));
    run_ok(dir.path(), &["add", "--name", "fixed", "--set", "title=T"]);
    let row = json(dir.path(), &["eval", "fixed", "--json"]);
    assert_eq!(
        row.pointer("/extras/x-kind")
            .and_then(|value| value.as_str()),
        Some("fix"),
        "{row}"
    );
}

/// A core field, or a field `[tasks.fields]` declares, cannot be retired.
#[test]
fn config_refuses_a_core_or_declared_retirement() {
    let core =
        scaffold_project("[tasks]\nroots = [\"tasks\"]\n\n[tasks.retired]\nfields = [\"title\"]\n");
    let stderr = failed(core.path(), &["ls"], "a core retirement");
    assert!(stderr.contains("tasks.retired.fields[0]"), "{stderr}");
    assert!(stderr.contains("is a core field"), "{stderr}");

    let declared = scaffold_project(
        "[tasks]\nroots = [\"tasks\"]\n\n[tasks.fields.x-kind]\ntype = \"string\"\n\n\
         [tasks.retired]\nfields = [\"x-kind\"]\n",
    );
    let stderr = failed(declared.path(), &["ls"], "a declared retirement");
    assert!(stderr.contains("is declared in [tasks.fields]"), "{stderr}");
}
