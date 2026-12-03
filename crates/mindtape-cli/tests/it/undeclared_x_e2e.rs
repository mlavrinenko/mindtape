//! A task may write an `x-` field only when `[tasks.fields]` declares it or
//! `[tasks.retired]` retires it. A task that writes an undeclared one fails the
//! load with its declaration, and every reader refuses an undeclared name.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support::{
    assert_check_fails, failed, mt, project_with_template_and_config, run_text, scaffold_project,
};
use mindtape::test_support::write_file;

const DECLARED: &str = "[tasks]\nroots = [\"tasks\"]\n[tasks.fields.x-team]\ntype = \"string\"\n";

/// A task file writing `x-team`.
fn team_task() -> String {
    "#import \"@local/mindtape:0.6.0\": *\n\n\
     #show: task.with(\n  title: \"Team\",\n  status: wip(2026, 6, 1),\n  x-team: \"alpha\",\n)\n"
        .to_owned()
}

#[test]
fn check_refuses_an_undeclared_x_field_at_its_argument() {
    let dir = scaffold_project("[tasks]\nroots = [\"tasks\"]\n");
    write_file(dir.path(), "tasks/team.typ", team_task());
    assert_check_fails(
        dir.path(),
        "tasks/team.typ:6:3: undeclared x-field: x-team; declare it in [tasks.fields.x-team]",
    );
}

/// With the field declared the task loads, and a reader naming another
/// undeclared `x-` field refuses it and names the table to add.
#[test]
fn readers_refuse_an_undeclared_x_name() {
    let dir = scaffold_project(DECLARED);
    write_file(dir.path(), "tasks/team.typ", team_task());
    let (ok, _) = run_text(dir.path(), &["ls"]);
    assert!(ok, "the declared task must load");

    for (args, label) in [
        (vec!["ls", "x-nope == \"a\""], "filter"),
        (vec!["ls", "--sort", "x-nope"], "sort"),
        (vec!["ls", "--columns", "x-nope"], "columns"),
        (vec!["set", "team", "x-nope=a"], "set"),
        (
            vec![
                "add",
                "--no-verify",
                "--set",
                "title=T",
                "--set",
                "x-nope=a",
            ],
            "add",
        ),
    ] {
        let stderr = failed(dir.path(), &args, label);
        assert!(
            stderr.contains("declared") || stderr.contains("[tasks.fields.x-nope]"),
            "{label}: {stderr}"
        );
    }
}

/// `mt check` passes a declared field. The refusal targets the missing
/// declaration, not extensions.
#[test]
fn a_declared_x_field_checks() {
    let dir = scaffold_project(DECLARED);
    write_file(dir.path(), "tasks/team.typ", team_task());
    let (ok, text) = run_text(dir.path(), &["check"]);
    assert!(ok, "{text}");
}

/// A template that is not a task call passes the field door. There is no
/// argument to refuse, and the command later reports that it does not find a
/// task call.
#[test]
fn add_describes_a_template_with_no_task_call() {
    let dir = project_with_template_and_config("[tasks]\nroots = [\"tasks\"]\n", "= Just prose\n");
    let (ok, text) = run_text(dir.path(), &["add", "--describe"]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("no task.with(…) call found in source"),
        "{text}"
    );
    assert!(!text.contains("x-field"), "{text}");
}

/// The add path refuses a template that writes an undeclared `x-` argument by
/// name before it fills, and names the table to declare.
#[test]
fn add_refuses_a_named_undeclared_x_field_in_the_template() {
    let dir = project_with_template_and_config(
        "[tasks]\nroots = [\"tasks\"]\n",
        &template("#show: task.with(\n  title: slot(\"title\"),\n  x-nope: \"a\",\n)\n"),
    );
    let stderr = failed(
        dir.path(),
        &["add", "--describe"],
        "a template writing an undeclared x-field",
    );
    assert!(
        stderr.contains("the template writes an undeclared x-field"),
        "{stderr}"
    );
    assert!(stderr.contains("[tasks.fields.x-nope]"), "{stderr}");
}

/// A task that carries the undeclared name through a spread fails `mt check`
/// with the declaration wording, not Typst's raw `unexpected argument`.
#[test]
fn check_refuses_a_spread_undeclared_x_field() {
    let dir = scaffold_project("[tasks]\nroots = [\"tasks\"]\n");
    write_file(
        dir.path(),
        "tasks/spread.typ",
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #let extra = (x-team: \"a\")\n\
         #show: task.with(\n  title: \"Spread\",\n  ..extra,\n)\n",
    );
    assert_check_fails(
        dir.path(),
        "undeclared x-field: x-team; declare it in [tasks.fields.x-team]",
    );
}

/// A template with the prelude import and `body`.
fn template(body: &str) -> String {
    format!("#import \"@local/mindtape:0.6.0\": *\n\n{body}")
}

/// A multi-line dictionary spread reaches the declaration door on the rendered
/// source, even though the template's named arguments carry no undeclared name.
#[test]
fn add_refuses_a_spread_undeclared_x_field_even_without_verification() {
    let dir = project_with_template_and_config(
        "[tasks]\nroots = [\"tasks\"]\n",
        &template(
            "#let extra = (x-team: \"a\")\n\
             #show: task.with(\n  title: slot(\"title\"),\n  ..extra,\n)\n",
        ),
    );
    let stderr = failed(
        dir.path(),
        &["add", "--no-verify", "--name", "spread", "--set", "title=T"],
        "a spread undeclared x-field",
    );
    assert!(stderr.contains("[tasks.fields.x-team]"), "{stderr}");
    assert!(!dir.path().join("tasks/spread.typ").exists(), "{stderr}");

    let stderr = failed(
        dir.path(),
        &["add", "--name", "verified", "--set", "title=T"],
        "a spread undeclared x-field, verified",
    );
    assert!(stderr.contains("undeclared x-field: x-team"), "{stderr}");
    assert!(stderr.contains("[tasks.fields.x-team]"), "{stderr}");
    assert!(!dir.path().join("tasks/verified.typ").exists(), "{stderr}");
}

/// A helper that spreads the undeclared name is the same hole as a direct
/// spread.
#[test]
fn add_refuses_a_helper_spread_undeclared_x_field_even_without_verification() {
    let dir = project_with_template_and_config(
        "[tasks]\nroots = [\"tasks\"]\n",
        &template(
            "#let base = (x-team: \"a\")\n\
             #let fill(..extra) = task.with(..base, ..extra)\n\
             #show: fill(title: slot(\"title\"))\n",
        ),
    );
    let stderr = failed(
        dir.path(),
        &["add", "--no-verify", "--name", "helper", "--set", "title=T"],
        "a helper spread undeclared x-field",
    );
    assert!(stderr.contains("[tasks.fields.x-team]"), "{stderr}");
    assert!(!dir.path().join("tasks/helper.typ").exists(), "{stderr}");
}

/// `mt eval` on a loose file under no project refuses an undeclared `x-` name
/// with the declaration wording, not Typst's raw `unexpected argument`.
#[test]
fn eval_outside_a_project_names_the_declaration() {
    let dir = mindtape::test_support::tempdir();
    crate::support::install_lib(dir.path());
    write_file(
        dir.path(),
        "loose.typ",
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #show: task.with(title: \"Loose\", x-nope: \"a\")\n",
    );
    let stderr = failed(
        dir.path(),
        &["eval", "loose.typ"],
        "a loose undeclared x-field",
    );
    assert!(stderr.contains("[tasks.fields.x-nope]"), "{stderr}");
}

/// An outside destination has no project-relative candidate path, but the
/// declaration door still runs on the rendered source. The door refuses every
/// undeclared name there, verified or not.
#[test]
fn add_refuses_a_spread_undeclared_x_field_outside_the_project() {
    let dir = project_with_template_and_config(
        "[tasks]\nroots = [\"tasks\"]\n",
        &template(
            "#let extra = (x-team: \"a\")\n\
             #show: task.with(\n  title: slot(\"title\"),\n  ..extra,\n)\n",
        ),
    );
    let outside = mindtape::test_support::tempdir();
    let outside_arg = outside.path().to_str().unwrap();

    for (name, mode) in [("spread", "--no-verify"), ("verified", "--verify")] {
        let stderr = failed(
            dir.path(),
            &[
                "add",
                mode,
                "--name",
                name,
                "--dir",
                outside_arg,
                "--set",
                "title=T",
            ],
            "an outside undeclared x-field",
        );
        assert!(stderr.contains("[tasks.fields.x-team]"), "{stderr}");
        assert!(
            !outside.path().join(format!("{name}.typ")).exists(),
            "{stderr}"
        );
    }
}

/// The same door applies to an outside import: the import skips the record,
/// nothing lands, and the report does not call the refused extra carried.
#[test]
fn import_refuses_an_undeclared_extra_outside_the_project() {
    let dir = scaffold_project("[tasks]\nroots = [\"tasks\"]\n");
    let outside = mindtape::test_support::tempdir();
    let record = r#"[{"id":"","file":"","title":"Outside import","status":{"name":"wip","date":"2026-06-01","note":null},"priority":null,"difficulty":null,"kind":null,"estimate":{},"links":[],"tags":[],"derived_tags":[],"due":null,"start":null,"reviewed":null,"body":"","extras":{"x-nope":"bad"}}]"#;

    let output = mt(dir.path())
        .args(["import", "--dir", outside.path().to_str().unwrap()])
        .write_stdin(record)
        .assert()
        .failure()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[tasks.fields.x-nope]"), "{stderr}");
    assert!(
        !stderr.contains("extras carried"),
        "a skipped record writes no extra: {stderr}"
    );
    assert!(
        !outside.path().join("outside-import.typ").exists(),
        "{stderr}"
    );
}

/// A helper's own `x-` parameter is not a task field. With `x-team` declared,
/// Typst's raw wording stands and the refusal does not tell the author to
/// declare the field again.
#[test]
fn a_helper_argument_keeps_typst_wording() {
    let dir = scaffold_project(DECLARED);
    write_file(
        dir.path(),
        "tasks/helper.typ",
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #let helper(body) = body\n\
         #show: task.with(\n  title: \"Helper\",\n  x-team: helper(none, x-team: \"a\"),\n)\n",
    );
    let (ok, text) = run_text(dir.path(), &["check"]);
    assert!(!ok, "{text}");
    assert!(text.contains("unexpected argument: x-team"), "{text}");
    assert!(!text.contains("undeclared x-field"), "{text}");
}
