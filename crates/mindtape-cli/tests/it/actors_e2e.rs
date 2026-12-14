//! End-to-end coverage for the `x-assignee` filter and a dictionary-backed
//! field's property, driven through the compiled `mt` binary.
//!
//! The dictionary tests cover the field that replaced the core `assignee`,
//! through TOML parsing, project loading and `mt ls`/`mt check`. The removed
//! `role` field and the removed `[[actors]]`/`[[roles]]` registry each keep a
//! refusal test here.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::write_file;
use std::path::Path;

use crate::support;

/// The `x-assignee` field every fixture declares, a plain string until a
/// scenario narrows it to an enum.
const ASSIGNEE_FIELD: &str = "[tasks.fields.x-assignee]\ntype = \"string\"\n";

/// `(stem, assignee)` for every task the plain fixture files. `eve` is never
/// one of the other names, the undeclared-assignee case.
const TASKS: &[(&str, &str)] = &[
    ("ada-one", "ada"),
    ("ada-two", "ada"),
    ("gpt-one", "gpt"),
    ("gpt-two", "gpt"),
    ("eve-mystery", "eve"),
];

fn task_typ(title: &str, assignee: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n\n#show: task.with(\n  \
         title: \"{title}\",\n  \
         status: wip(2026, 6, 1),\n  \
         x-assignee: \"{assignee}\",\n)\n"
    )
}

/// A project with a plain-string `x-assignee` plus `config_tail`, and one task
/// per [`TASKS`] entry.
fn scaffold(config_tail: &str) -> tempfile::TempDir {
    // A scenario that narrows the field writes its own declaration instead.
    let declaration = if config_tail.contains("[tasks.fields.x-assignee]") {
        ""
    } else {
        ASSIGNEE_FIELD
    };
    let config = format!("[tasks]\nroots = [\"tasks\"]\n\n{declaration}{config_tail}");
    let dir = support::scaffold_project(&config);
    for (stem, assignee) in TASKS {
        write_file(
            dir.path(),
            format!("tasks/{stem}.typ"),
            task_typ(stem, assignee),
        );
    }
    dir
}

/// `mt <args>` must fail: the stderr, for the caller to match on. `why` names
/// what the refusal proves.
fn refused(dir: &Path, args: &[&str], why: &str) -> String {
    support::failed(dir, args, why)
}

/// `mt ls FILTER` must fail: the stderr, for the caller to match on.
fn refused_filter(dir: &Path, filter: &str, why: &str) -> String {
    refused(dir, &["ls", filter], why)
}

/// The sorted task ids `mt ls FILTER --json` returns, so a set comparison
/// does not depend on listing order.
fn ids_matching(dir: &Path, filter: &str) -> Vec<String> {
    let output = support::mt(dir)
        .args(["ls", filter, "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let parsed: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let tasks = parsed
        .get("tasks")
        .and_then(serde_json::Value::as_array)
        .unwrap();
    let mut ids = Vec::new();
    for task in tasks {
        if let Some(id) = task.get("id").and_then(serde_json::Value::as_str) {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    ids
}

/// `role` left the language. A filter that names it fails with the property
/// read that replaces it, not an empty result.
#[test]
fn the_role_filter_is_gone_with_the_property_hint() {
    let dir = dictionary_scaffold();
    let stderr = refused_filter(
        dir.path(),
        r#"role == "maintainer""#,
        "the role filter must be refused",
    );
    assert!(stderr.contains("unknown field: 'role'"), "{stderr}");
    assert!(
        stderr.contains(
            r#"hint: read the property through the field: "maintainer" in x-assignee.roles"#
        ),
        "{stderr}"
    );
}

/// The records `actors.toml` holds: one human maintainer and one model with
/// no role.
const DICTIONARY: &str = "[[items]]\n\
    value = \"max\"\n\
    kind = \"human\"\n\
    roles = [\"maintainer\"]\n\
    \n\
    [[items]]\n\
    value = \"agent\"\n\
    kind = \"llm\"\n\
    roles = []\n";

/// A dictionary of actors with properties, and an `x-assignee` field whose
/// `enum` sources the dictionary.
const DICTIONARY_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [dicts.actors]\npath = \"actors.toml\"\n\n\
    [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"@dicts.actors\"] }\n";

/// A task through the real prelude, carrying `x-assignee`.
fn dictionary_task(title: &str, assignee: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n\n#show: task.with(\n  \
         title: \"{title}\",\n  \
         status: wip(2026, 6, 1),\n  \
         x-assignee: \"{assignee}\",\n)\n"
    )
}

/// [`DICTIONARY_CONFIG`] with `actors.toml` and one task per assignee.
fn dictionary_scaffold() -> tempfile::TempDir {
    let dir = support::scaffold_project(DICTIONARY_CONFIG);
    write_file(dir.path(), "actors.toml", DICTIONARY);
    for (stem, assignee) in [("max-one", "max"), ("agent-one", "agent")] {
        write_file(
            dir.path(),
            format!("tasks/{stem}.typ"),
            dictionary_task(stem, assignee),
        );
    }
    dir
}

#[test]
fn a_dictionary_property_reads_through_a_declared_field() {
    let dir = dictionary_scaffold();
    assert_eq!(
        ids_matching(dir.path(), r#"x-assignee.kind == "human""#),
        ["max-one"]
    );
    assert_eq!(
        ids_matching(dir.path(), r#""maintainer" in x-assignee.roles"#),
        ["max-one"]
    );
    assert!(ids_matching(dir.path(), r#""reviewer" in x-assignee.roles"#).is_empty());
}

#[test]
fn an_unknown_dictionary_property_lists_the_known_ones() {
    let dir = dictionary_scaffold();
    let stderr = refused_filter(
        dir.path(),
        "x-assignee.nope != none and true",
        "the unknown property must be refused",
    );
    assert!(
        stderr.contains("unknown field: 'x-assignee.nope'"),
        "{stderr}"
    );
    assert!(stderr.contains("use one of: kind, roles"), "{stderr}");
}

/// A reader's refusal of a removed `assignee` spelling, asserting the stderr
/// carries the declared replacement.
fn refused_assignee(dir: &Path, args: &[&str], why: &str) -> String {
    let stderr = support::failed(dir, args, why);
    assert!(stderr.contains("x-assignee"), "{stderr}");
    stderr
}

/// The core carries no `assignee`. Each reader that accepted it fails with the
/// declared `x-assignee` replacement: a filter, a column, a sort and a write.
#[test]
fn the_removed_assignee_spelling_points_at_x_assignee() {
    let dir = scaffold("");
    let cases: [(&[&str], &str); 5] = [
        (&["ls", r#"assignee == "ada""#], "use x-assignee instead"),
        (&["ls", "--columns", "assignee"], "did you mean x-assignee?"),
        (&["ls", "--sort", "assignee"], "use x-assignee instead"),
        (
            &["set", "ada-one", "assignee=max"],
            "did you mean x-assignee?",
        ),
        (
            &["add", "--set", "title=T", "--set", "assignee=ada"],
            "did you mean x-assignee?",
        ),
    ];
    for (args, hint) in cases {
        let stderr = refused_assignee(
            dir.path(),
            args,
            "a removed assignee spelling must be refused",
        );
        assert!(stderr.contains("'assignee'"), "{args:?}: {stderr}");
        assert!(stderr.contains(hint), "{args:?}: {stderr}");
    }
}

/// A listing carries the declared field under `extras`, and `mt import` writes
/// it back as the same `x-assignee` argument.
#[test]
fn x_assignee_round_trips_through_json_and_import() {
    let dir = scaffold("");
    let filter = r#"x-assignee == "ada""#;
    let parsed = support::json(dir.path(), &["ls", "--json", filter]);
    let tasks = parsed
        .get("tasks")
        .and_then(serde_json::Value::as_array)
        .unwrap();
    assert_eq!(tasks.len(), 2, "{parsed}");
    for task in tasks {
        assert_eq!(
            task.pointer("/extras/x-assignee")
                .and_then(serde_json::Value::as_str),
            Some("ada"),
            "{task}"
        );
    }
    let export = support::stdout(dir.path(), &["ls", "--json", filter]);
    let imported = scaffold("");
    support::ok_stdin(imported.path(), &["import"], &export);
    for stem in ["ada-one", "ada-two"] {
        let written =
            std::fs::read_to_string(imported.path().join("tasks").join(format!("{stem}.typ")))
                .unwrap();
        assert!(written.contains("x-assignee: \"ada\""), "{written}");
    }
}

/// A canonical record with a top-level `assignee` predates the move to
/// `extras`. `mt import` refuses it and points at the replacement.
#[test]
fn a_record_naming_assignee_is_refused_with_the_replacement() {
    let dir = scaffold("");
    let record = r#"[{"title":"Wire import","assignee":"agent","extras":{}}]"#;
    let stderr = support::failed_stdin(
        dir.path(),
        &["import"],
        record,
        "a record naming the removed field must be refused",
    );
    assert!(
        stderr.contains("record names a removed field: 'assignee (record #1)'")
            && stderr.contains("write it under extras.x-assignee"),
        "{stderr}"
    );
    let written = std::fs::read_dir(dir.path().join("tasks"))
        .unwrap()
        .any(|entry| entry.unwrap().path().ends_with("tasks/wire-import.typ"));
    assert!(!written, "a refused import must write nothing");
}

#[test]
fn assignee_filter_matches_by_actor_name() {
    let dir = scaffold("");
    assert_eq!(
        ids_matching(dir.path(), r#"x-assignee == "gpt""#),
        ["gpt-one", "gpt-two"]
    );
    assert_eq!(
        ids_matching(dir.path(), r#"x-assignee == "ada""#),
        ["ada-one", "ada-two"]
    );
}

#[test]
fn check_accepts_undeclared_assignee_as_free_text_when_allowed_is_unset() {
    let dir = scaffold("");
    support::check_ok(dir.path());
}

#[test]
fn check_rejects_undeclared_assignee_once_allowed_is_set() {
    let dir = scaffold(
        "[tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"ada\", \"gpt\"] }\nnoun = \"assignee\"\n",
    );
    support::mt(dir.path())
        .arg("check")
        .assert()
        .failure()
        .stderr(predicates::str::contains("not an allowed assignee"))
        .stderr(predicates::str::contains("eve-mystery"));
}

/// The registry left the core. `mt config show --resolved` refuses each array
/// with the file, the line and the unknown key, and a typed command refuses it
/// too.
#[test]
fn the_actor_registry_keys_are_refused() {
    for (table, key) in [
        ("[[actors]]\nname = \"agent\"\nkind = \"llm\"\n", "actors"),
        ("[[roles]]\nname = \"maintainer\"\n", "roles"),
    ] {
        let dir = support::scaffold_project(table);
        let resolved = refused(
            dir.path(),
            &["config", "show", "--resolved"],
            "the resolved view must refuse the removed registry",
        );
        assert_registry_refusal(&resolved, key);
        let typed = refused(
            dir.path(),
            &["ls"],
            "a typed command must refuse the removed registry",
        );
        assert!(typed.contains(key), "{typed}");
    }
}

/// The refusal of a removed registry key: its file, line, key and dictionary.
fn assert_registry_refusal(stderr: &str, key: &str) {
    assert!(stderr.contains(".mindtape/config.toml:1:"), "{stderr}");
    assert!(
        stderr.contains(&format!("unknown key: `{key}`")),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!("declare a dictionary as `[dicts.{key}]`")),
        "{stderr}"
    );
}
