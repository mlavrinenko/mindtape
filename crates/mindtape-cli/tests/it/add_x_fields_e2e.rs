//! End-to-end tests for a declared `x-` field reached from `mt add`.
//!
//! The battery covers the `--set` and after-`--` tokens, and the template slot
//! that still wins. It covers the `[[on.add]]` action that fills the field, the
//! `dir` macro that expands it, and the `task.with(…)` argument that aliases a
//! slot.
//!
//! It lives here, not in an inline `#[path]` unit test, because a field write is
//! for the file it leaves behind. Every arm goes through the real prelude, a
//! real project on disk and the compiled binary, so the literal has to
//! re-evaluate and the filed task has to pass `mt check`.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::support;

/// A project that declares its own fields: a bounded string, a list, a number,
/// and a record that stays a hand edit.
const X_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
[[tasks.status]]\nvalue = \"proposed\"\n\n\
[[tasks.status]]\nvalue = \"wip\"\n\n\
[[tasks.status]]\nvalue = \"done\"\nterminal = true\n\n\
[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\", \"beta\"] }\n\n\
[tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n\n\
[tasks.fields.x-points]\ntype = \"number\"\n\n\
[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" } }\n";

/// The default template, one `title` slot and nothing else, so every field a
/// test names is a non-slot write.
const TEMPLATE: &str = mindtape::typst_task!(r#"(title: slot("title", example: "Filed"))"#);

/// A project with [`X_CONFIG`] and `template` as its default.
fn project(template: &str) -> tempfile::TempDir {
    support::project_with_template_and_config(X_CONFIG, template)
}

/// [`project`] with [`TEMPLATE`] as its default.
fn plain() -> tempfile::TempDir {
    project(TEMPLATE)
}

/// The task `name` filed under `dir`, as written.
fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join("tasks").join(format!("{name}.typ"))).unwrap()
}

/// A config that requires `x-machine` and reads its value from the
/// `MINDTAPE_PRINCIPAL` environment.
const MACHINE_ENV_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-machine]\ntype = \"string\"\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\n";

/// A required declared field takes its value from the environment variable its
/// config names, and the fill note references the field, the config table and
/// the environment.
#[test]
fn a_required_declared_field_fills_from_its_env_and_notes_the_origin() {
    let dir = support::project_with_template_and_config(MACHINE_ENV_CONFIG, TEMPLATE);
    let stderr = support::add_stderr(dir.path(), "machine", &[("MINDTAPE_PRINCIPAL", "agent")]);
    assert!(
        stderr.contains(
            "note: filled in from config: x-machine = agent \
             ([tasks.fields.x-machine] env MINDTAPE_PRINCIPAL)"
        ),
        "the env origin must be named: {stderr}"
    );
    let written = read(dir.path(), "machine");
    assert!(written.contains("x-machine: \"agent\""), "{written}");
}

/// An optional declared field has no `mt add` slot, so its `env` fills nothing
/// and no fill note references it.
#[test]
fn an_optional_declared_field_env_fills_nothing() {
    const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.fields.x-machine]\ntype = \"string\"\nenv = \"MINDTAPE_PRINCIPAL\"\n";
    let dir = support::project_with_template_and_config(CONFIG, TEMPLATE);
    let stderr = support::add_stderr(dir.path(), "optional", &[("MINDTAPE_PRINCIPAL", "agent")]);
    let written = read(dir.path(), "optional");
    assert!(!written.contains("x-machine"), "{written}");
    assert!(!stderr.contains("x-machine"), "{stderr}");
}

/// A token after `--` writes a declared field, and the filed task still
/// validates.
#[test]
fn a_token_after_the_double_dash_writes_a_declared_field() {
    let dir = plain();

    support::ok(dir.path(), &["add", "Fix login", "--", "x-machine=alpha"]);

    let written = read(dir.path(), "fix-login");
    assert!(written.contains("x-machine: \"alpha\""), "{written}");
    support::check_ok(dir.path());
}

/// `--set` reaches a declared field with the literal its declared type spells:
/// a string quoted, a number bare, a list as an array. The array's own line
/// breaks are the formatter's. The list arm reads its items, not its layout.
#[test]
fn a_set_token_renders_the_literal_the_declared_type_spells() {
    for (name, token, expected) in [
        ("machine", "x-machine=alpha", &["x-machine: \"alpha\""][..]),
        ("points", "x-points=3", &["x-points: 3"][..]),
        ("owners", "x-owners+=max", &["x-owners:", "\"max\""][..]),
    ] {
        let dir = plain();
        support::ok(
            dir.path(),
            &[
                "add",
                "--name",
                name,
                "--set",
                "title=Filed",
                "--set",
                token,
            ],
        );
        let written = read(dir.path(), name);
        for needle in expected {
            assert!(written.contains(needle), "{token}: {written}");
        }
        support::check_ok(dir.path());
    }
}

/// A template that declares the field as a slot keeps working. The slot fills,
/// so its `default` is the base a `+=` appends to rather than an empty list the
/// field writer would replace it with.
#[test]
fn a_template_slot_wins_over_the_field() {
    let dir = project(mindtape::typst_task!(
        r#"(
  title: slot("title", example: "Owned"),
  x-owners: slot("x-owners", kind: "list", default: ("base",)),
)"#
    ));

    support::ok(
        dir.path(),
        &[
            "add",
            "--name",
            "owned",
            "--set",
            "title=Owned",
            "--set",
            "x-owners+=max",
        ],
    );

    let written = read(dir.path(), "owned");
    assert!(
        written.contains("x-owners: (\"base\", \"max\")"),
        "{written}"
    );
    assert!(!written.contains("slot("), "{written}");
    support::check_ok(dir.path());
}

/// A `task.with(…)` argument named `x-machine` is a slot-alias source. The
/// field name and the slot name are one field, so either spelling fills the
/// slot.
#[test]
fn a_declared_field_argument_aliases_its_slot() {
    let dir = project(mindtape::typst_task!(
        r#"(title: slot("title", example: "Aliased"), x-machine: slot("machine", example: "alpha"))"#
    ));

    for (name, token) in [
        ("by-slot", "machine=alpha"),
        ("by-field", "x-machine=alpha"),
    ] {
        support::ok(
            dir.path(),
            &[
                "add",
                "--name",
                name,
                "--set",
                "title=Aliased",
                "--set",
                token,
            ],
        );
        let written = read(dir.path(), name);
        assert!(
            written.contains("x-machine: \"alpha\""),
            "{token}: {written}"
        );
        assert!(!written.contains("slot("), "{token}: {written}");
    }
    support::check_ok(dir.path());
}

/// An `[[on.add]]` action fills a declared field, and a `dir` template expands
/// it, so a hook can file the task under the machine it chose.
#[test]
fn a_hook_fills_a_declared_field_and_the_dir_expands_it() {
    let config = format!(
        "{X_CONFIG}\n[[on.add]]\nname = \"machine\"\nwhen = ''\n\
         actions = [{{ set = {{ x-machine = \"alpha\" }}, dir = \"tasks/{{x-machine}}\" }}]\n"
    );
    let dir = support::project_with_template_and_config(&config, TEMPLATE);

    let stderr = support::stderr_of(&support::ok(
        dir.path(),
        &["add", "--name", "fix-login", "Fix login"],
    ));

    for line in [
        "on.add machine: set x-machine",
        "on.add machine: dir = tasks/alpha",
    ] {
        assert!(stderr.contains(line), "{stderr}");
    }
    let written = read(dir.path(), "alpha/fix-login");
    assert!(written.contains("x-machine: \"alpha\""), "{written}");
    support::check_ok(dir.path());
}

/// A record field earns the hand-edit refusal rather than the unknown-key one,
/// and nothing lands. A dotted path into it is a field of its own.
#[test]
fn a_record_field_names_the_hand_edit_and_a_dotted_path_writes() {
    let dir = plain();

    let stderr = support::stderr_of(&support::assert_fails(
        dir.path(),
        &["add", "--name", "hidden", "--set", "x-goals=3"],
    ));
    assert!(stderr.contains("hand edit"), "{stderr}");
    assert!(stderr.contains("mt set <task> <path>=<value>"), "{stderr}");
    assert!(
        !dir.path().join("tasks/hidden.typ").exists(),
        "a refused write must not land"
    );

    support::run_ok(
        dir.path(),
        &[
            "add",
            "--name",
            "rated",
            "--set",
            "title=Rated",
            "--set",
            "x-goals.impact=3",
        ],
    );
    let written = read(dir.path(), "rated");
    assert!(written.contains("impact: 3"), "{written}");
    support::check_ok(dir.path());
}

/// A record field's `default` reaches the file as the Typst source a task
/// writes, not as a quoted string, and the task it files passes `mt check`.
#[test]
fn a_record_default_lands_as_typst_source() {
    const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.fields.x-priority]\n\
         type = { type = \"object\", properties = { impact = \"integer\", ease = \"integer\" } }\n\
         required = true\n\
         default = { impact = 3, ease = 6 }\n";
    let dir = support::project_with_template_and_config(CONFIG, TEMPLATE);
    support::run_ok(
        dir.path(),
        &["add", "--name", "rated", "--set", "title=Rated"],
    );
    let written = read(dir.path(), "rated");
    support::check_ok(dir.path());
    let want = "x-priority: (\"ease\": 6, \"impact\": 3)";
    assert!(written.contains(want), "{written}");
}

/// The refusal for an unknown key lists the project's declared `x-` fields
/// beside the core ones. A near miss of one earns a suggestion.
#[test]
fn the_refusal_knows_the_declared_fields() {
    let dir = plain();

    let stderr = support::stderr_of(&support::assert_fails(
        dir.path(),
        &["add", "--name", "hidden", "--set", "x-machin=alpha"],
    ));

    assert!(stderr.contains("did you mean x-machine?"), "{stderr}");
}
