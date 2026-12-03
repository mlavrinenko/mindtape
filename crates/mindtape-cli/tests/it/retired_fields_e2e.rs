//! `[tasks.retired]` end to end: a terminal task loads with the old spelling,
//! an open task fails, the readers refuse the name, and `mt add` never writes
//! one even when it skips verification.
#![allow(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::indexing_slicing
)]

use crate::support::{
    check_ok, describe_slot_names, failed, json, mt, project_with_template_and_config, run_ok,
    run_text, scaffold_project, stdout,
};
use mindtape::test_support::write_file;

/// A minimal project that retires `kind`.
const RETIRED: &str = "[tasks]\nroots = [\"tasks\"]\n\n[tasks.retired]\nfields = [\"kind\"]\n";

/// A project that retires `kind` and declares `x-kind`. The declared field
/// keeps its ordinary path.
const RETIRED_WITH_X_KIND: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [tasks.fields.x-kind]\ntype = \"string\"\n\n\
    [tasks.retired]\nfields = [\"kind\"]\n";

/// A task source at `status` that writes `kind` against the current prelude.
fn kind_task(title: &str, status: &str) -> String {
    format!(
        "#import \"@local/mindtape:{}\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: {status},\n  kind: \"fix\",\n)\n",
        mindtape::PRELUDE_VERSION
    )
}

/// A task source at `status` that writes `kind` against the archived 0.5.0
/// prelude, where `kind` is still a core parameter.
fn old_kind_task(title: &str, status: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.5.0\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: {status},\n  kind: \"fix\",\n)\n"
    )
}

/// A task source that writes `x-kind`, the field that replaced the retired
/// name.
fn x_kind_task(title: &str) -> String {
    format!(
        "#import \"@local/mindtape:{}\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: proposed(2026, 6, 1),\n  \
         x-kind: \"fix\",\n)\n",
        mindtape::PRELUDE_VERSION
    )
}

/// A template with the current prelude import and one retired name.
fn template(body: &str) -> String {
    format!(
        "#import \"@local/mindtape:{}\": *\n\n{body}",
        mindtape::PRELUDE_VERSION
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

/// An open task that writes the retired name fails, and the hint gives the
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

/// A 0.5.0 task keeps `kind` as a core parameter. A project that retires the
/// name applies the same rule: the terminal file loads, and the loader drops
/// the value before any reader sees it.
#[test]
fn a_0_5_0_terminal_task_that_writes_kind_still_loads() {
    let dir = scaffold_project(RETIRED);
    write_file(
        dir.path(),
        "tasks/closed.typ",
        old_kind_task("Closed", "done(2026, 6, 1)"),
    );
    check_ok(dir.path());
    let row = json(dir.path(), &["eval", "closed", "--json"]);
    assert!(row.pointer("/extras/kind").is_none(), "{row}");
}

/// The 0.5.0 route reaches the retirement door too: an open task fails with
/// the `x-kind` hint rather than an unknown-slot refusal.
#[test]
fn a_0_5_0_open_task_that_writes_kind_is_refused() {
    let dir = scaffold_project(RETIRED);
    write_file(
        dir.path(),
        "tasks/open.typ",
        old_kind_task("Open", "wip(2026, 6, 1)"),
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
    let dir = scaffold_project(RETIRED_WITH_X_KIND);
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

/// The named guard refuses a retired template field at a terminal status.
#[test]
fn add_refuses_a_named_retired_field_at_a_terminal_status() {
    let dir = project_with_template_and_config(
        RETIRED,
        &template("#show: task.with(\n  title: slot(\"title\"),\n  kind: \"fix\",\n)\n"),
    );
    let stderr = failed(
        dir.path(),
        &[
            "add",
            "--status",
            "done",
            "--no-verify",
            "--name",
            "named",
            "--set",
            "title=T",
        ],
        "a named retired field at a terminal status",
    );
    assert!(
        stderr.contains("the template writes a retired field"),
        "{stderr}"
    );
    assert!(!dir.path().join("tasks/named.typ").exists());
}

/// The rendered door refuses a spread retired field at a terminal status, with
/// and without verification.
#[test]
fn add_refuses_a_spread_retired_field_at_a_terminal_status() {
    let dir = project_with_template_and_config(
        RETIRED,
        &template(
            "#let defaults = (kind: \"fix\")\n\
             #show: task.with(..defaults, title: slot(\"title\"))\n",
        ),
    );
    for (name, extra) in [("spread", Some("--no-verify")), ("verified", None)] {
        let mut args = vec!["add", "--status", "done", "--name", name];
        args.extend(extra);
        args.extend(["--set", "title=T"]);
        let stderr = failed(dir.path(), &args, "a terminal spread");
        assert!(stderr.contains("retired field `kind`"), "{stderr}");
        assert!(!dir.path().join(format!("tasks/{name}.typ")).exists());
    }
}

/// `--set` refuses a retired name at a terminal status before verification.
#[test]
fn add_refuses_a_retired_set_at_a_terminal_status() {
    let dir = scaffold_project(RETIRED);
    let stderr = failed(
        dir.path(),
        &[
            "add",
            "--status",
            "done",
            "--no-verify",
            "--name",
            "set",
            "--set",
            "title=T",
            "--set",
            "kind=fix",
        ],
        "a retired --set at a terminal status",
    );
    assert!(stderr.contains("field is retired"), "{stderr}");
    assert!(!dir.path().join("tasks/set.typ").exists());
}

/// A template that writes a retired name fails even under `--no-verify`.
#[test]
fn add_refuses_a_template_that_writes_a_retired_field() {
    let dir = project_with_template_and_config(
        RETIRED,
        &template("#show: task.with(\n  title: slot(\"title\"),\n  kind: \"fix\",\n)\n"),
    );
    let described = failed(
        dir.path(),
        &["add", "--describe"],
        "a retired template field described",
    );
    assert!(
        described.contains("the template writes a retired field"),
        "{described}"
    );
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

/// A dictionary spread reaches the retirement door on the rendered source,
/// even though the template's named arguments carry no retired name.
#[test]
fn add_refuses_a_spread_retired_field_even_without_verification() {
    let dir = project_with_template_and_config(
        RETIRED,
        &template(
            "#let defaults = (kind: \"fix\")\n\
             #show: task.with(..defaults, title: slot(\"title\"))\n",
        ),
    );
    let stderr = failed(
        dir.path(),
        &["add", "--no-verify", "--name", "spread", "--set", "title=T"],
        "a spread retired field",
    );
    assert!(stderr.contains("retired field `kind`"), "{stderr}");
    assert!(!dir.path().join("tasks/spread.typ").exists(), "{stderr}");
}

/// A helper that spreads the retired name is the same hole as a direct spread.
#[test]
fn add_refuses_a_helper_spread_retired_field_even_without_verification() {
    let dir = project_with_template_and_config(
        RETIRED,
        &template(
            "#let base = (kind: \"fix\")\n\
             #let fill(..extra) = task.with(..base, ..extra)\n\
             #show: fill(title: slot(\"title\"))\n",
        ),
    );
    let stderr = failed(
        dir.path(),
        &["add", "--no-verify", "--name", "helper", "--set", "title=T"],
        "a helper spread retired field",
    );
    assert!(stderr.contains("retired field `kind`"), "{stderr}");
    assert!(!dir.path().join("tasks/helper.typ").exists(), "{stderr}");
}

/// `x-kind` stays an ordinary declared field: the template writes one, `mt add`
/// asks for no retired name, and the value lands in `extras`.
#[test]
fn a_declared_x_kind_is_unaffected() {
    let dir = project_with_template_and_config(
        RETIRED_WITH_X_KIND,
        &template("#show: task.with(\n  title: slot(\"title\"),\n  x-kind: \"fix\",\n)\n"),
    );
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

/// A project cannot retire a core field or a field `[tasks.fields]` declares.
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

/// A canonical record whose one task writes the retired name as an extra. The
/// import candidate applies the retirement rule. An open record fails, and a
/// terminal record files the task with the value dropped from the loaded task.
fn import_record(status: &str, title: &str) -> String {
    format!(
        "[{{\"id\":\"\",\"file\":\"\",\"title\":\"{title}\",\
         \"status\":{{\"name\":\"{status}\",\"date\":\"2026-06-01\",\"note\":null}},\
         \"priority\":null,\"difficulty\":null,\"kind\":null,\"estimate\":{{}},\
         \"links\":[],\"tags\":[],\"derived_tags\":[],\"due\":null,\"start\":null,\
         \"reviewed\":null,\"body\":\"\",\"extras\":{{\"x-kind\":\"fix\"}}}}]"
    )
}

/// `mt import` refuses an open retired extra and files a terminal one. The
/// terminal file keeps its spelling, and the loaded task drops the name.
#[test]
fn import_applies_the_retirement_rule() {
    let retired_x = "[tasks]\nroots = [\"tasks\"]\n\n[tasks.retired]\nfields = [\"x-kind\"]\n";
    let dir = scaffold_project(retired_x);

    let open = import_record("wip", "Open import");
    let output = mt(dir.path())
        .arg("import")
        .write_stdin(open)
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("retired field `x-kind`"), "{stderr}");
    assert!(!dir.path().join("tasks/open-import.typ").exists());

    let terminal = import_record("done", "Done import");
    mt(dir.path())
        .arg("import")
        .write_stdin(terminal)
        .assert()
        .success();
    let written = std::fs::read_to_string(dir.path().join("tasks/done-import.typ")).unwrap();
    assert!(written.contains("x-kind: \"fix\""), "{written}");
    let row = json(dir.path(), &["eval", "done-import", "--json"]);
    assert!(row.pointer("/extras/x-kind").is_none(), "{row}");
}
