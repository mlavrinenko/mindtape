//! End-to-end tests for `mt templates`: the listing, its JSON shape, and the
//! two spellings it replaced.

use crate::support;
use support::{assert_absent, json, run_text, scaffold_project, stdout, write_template};

const TITLE_TEMPLATE: &str = mindtape::typst_task!("(title: slot(\"title\"))\n\n== Custom body\n");

#[test]
fn a_project_without_templates_lists_only_the_built_in_default() {
    let dir = support::scaffold();
    assert_eq!(
        stdout(dir.path(), &["templates"]),
        "built-in  1 slot   default\n"
    );
}

#[test]
fn a_custom_task_template_requires_an_available_default() {
    for (config, error) in [
        ("", "no default template configured"),
        (
            "[templates]\ndefault = \"absent\"\n",
            "default template not found: 'absent'",
        ),
    ] {
        let project = scaffold_project(&format!("[tasks]\nroots = [\"tasks\"]\n{config}"));
        let root = project.path();
        write_template(root, "task", TITLE_TEMPLATE);
        assert_eq!(stdout(root, &["templates"]), "task  1 slot\n");
        support::assert_stderr(
            root,
            &["add", "Document the choices"],
            2,
            &format!(
                "error: {error}\n\
                 hint: run mt templates, then pass --template or set [templates] default\n"
            ),
        );
        assert_absent(root, "tasks/document-the-choices.typ");

        let written = support::add_and_read(root, "explicit", &["-t", "task", "Explicit"]);
        assert!(written.contains("== Custom body"), "{written}");
        support::assert_stderr(
            root,
            &["add", "-t", "built-in", "Not filed"],
            2,
            "error: unknown template: 'built-in'\nhint: run mt templates to see the templates\n",
        );
        assert_absent(root, "tasks/not-filed.typ");
    }
}

/// The JSON wraps the same rows in `templates` under `$schema`.
#[test]
fn json_wraps_the_rows_in_templates() {
    let dir = scaffold_project("[tasks]\nroots = [\"tasks\"]\n[templates]\ndefault = \"slots\"\n");
    write_template(
        dir.path(),
        "slots",
        "#show: task.with(title: slot(\"title\"), kind: slot(\"kind\"))\n",
    );
    let value = json(dir.path(), &["templates", "--json"]);
    support::assert_schema_at(&value, "templates", 2);
    assert_eq!(
        value.get("templates"),
        Some(&serde_json::json!([{"name": "slots", "slots": 2, "default": true}]))
    );
}

/// The listing has one spelling. Neither the retired `mt add --list` flag nor
/// the retired `mt explain` command parses.
#[test]
fn the_retired_spellings_are_gone() {
    let dir = scaffold_project("[tasks]\nroots = [\"tasks\"]\n");
    for args in [&["add", "--list"][..], &["explain", "templates"]] {
        let (ok, text) = run_text(dir.path(), args);
        assert!(!ok, "`mt {args:?}` must not parse: {text}");
    }
}
