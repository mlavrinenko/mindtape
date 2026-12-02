//! End-to-end tests for a template's own slot that is the whole value of a
//! `task.with` field with config `values`. The slot is a choice over those
//! values, in `mt add`, `--describe` and `mt check`'s template pass alike.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// `x-kind` lists its values in an order whose first value is not the
/// template's example.
const KIND_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\", \"test\", \"chore\"] }\nrequired = true\n";

/// A config whose `x-kind` refuses `chore`, so a fill of it has a list to fail.
const NO_CHORE_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\", \"test\"] }\nrequired = true\n";

/// A template that declares its own `kind` slot with an example and no
/// `choices`, as the value of the `x-kind` field.
const OWN_KIND_TEMPLATE: &str = mindtape::typst_task!(
    "(\n  title: slot(\"title\", example: \"T\"),\n  \
     x-kind: slot(\"kind\", example: \"test\"),\n)\n"
);

#[test]
fn a_templates_own_slot_refuses_a_value_outside_config_naming_the_choices() {
    let dir = support::project_with_template_and_config(NO_CHORE_CONFIG, OWN_KIND_TEMPLATE);
    let output = support::mt(dir.path())
        .args(["add", "--name", "x", "--set", "title=x", "--", "kind=chore"])
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error: not one of the slot's choices: 'chore' for slot 'kind': expected one of feat, test"),
        "{stderr}"
    );
    assert!(!dir.path().join("tasks/x.typ").exists());
}

/// The `--describe` row for the slot named `name`, with its kind and choices
/// asserted.
fn described_as(
    dir: &std::path::Path,
    name: &str,
    kind: &str,
    choices: &[&str],
) -> serde_json::Value {
    let slots = support::describe_slots(dir);
    let row = slots
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == name)
        .unwrap()
        .clone();
    assert_eq!(row.get("kind"), Some(&serde_json::json!(kind)), "{row}");
    assert_eq!(
        row.get("choices"),
        Some(&serde_json::json!(choices)),
        "{row}"
    );
    row
}

#[test]
fn describe_lists_the_inherited_choices() {
    let dir = support::project_with_template_and_config(KIND_CONFIG, OWN_KIND_TEMPLATE);
    let kind = described_as(dir.path(), "kind", "choice", &["feat", "test", "chore"]);
    assert_eq!(
        kind.get("example"),
        Some(&serde_json::json!("test")),
        "{kind}"
    );
}

#[test]
fn an_inherited_choice_files_a_listed_value() {
    let dir = support::project_with_template_and_config(KIND_CONFIG, OWN_KIND_TEMPLATE);
    let written = support::add_and_read(dir.path(), "x", &["--set", "title=x", "--", "kind=chore"]);
    assert!(written.contains("x-kind: \"chore\""), "{written}");
    assert!(!written.contains("choices"), "{written}");
    support::check_ok(dir.path());
}

/// The template check fills the template's own example, not the config's
/// first value.
#[test]
fn the_template_check_files_the_slots_own_example() {
    const DOCS_ONLY_TEST: &str = "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\", \"test\"] }\nrequired = true\n\
         [[tasks.rules]]\nname = \"no-feat\"\nassert = \"x-kind != \\\"feat\\\"\"\n\
         severity = \"error\"\n";
    let dir = support::project_with_template_and_config(DOCS_ONLY_TEST, OWN_KIND_TEMPLATE);
    support::check_ok(dir.path());
}

/// A list-valued field: `x-machine` takes any of the listed machines.
const MACHINE_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-machine]\ntype = { type = \"array\", items = { type = \"string\", enum = [\"alpha\", \"beta\"] } }\n\
     required = true\nexamples = [\"alpha\"]\n";

/// A template that declares its own `x-machine` slot, with no `choices`.
const OWN_MACHINE_TEMPLATE: &str = mindtape::typst_task!(
    "(\n  title: slot(\"title\", example: \"T\"),\n  \
     x-machine: slot(\"machine\", example: (\"alpha\",)),\n)\n"
);

/// A template that never mentions the field, so `mt add` splices its slot.
const PLAIN_TEMPLATE: &str =
    mindtape::typst_task!("(\n  title: slot(\"title\", example: \"T\"),\n)\n");

fn file_machines(template: &str, slot: &str) -> String {
    let dir = support::project_with_template_and_config(MACHINE_CONFIG, template);
    support::run_ok(
        dir.path(),
        &[
            "add",
            "--name",
            "x",
            "--set",
            "title=x",
            "--",
            &format!("{slot}+=alpha"),
            &format!("{slot}+=beta"),
        ],
    );
    support::check_ok(dir.path());
    std::fs::read_to_string(dir.path().join("tasks/x.typ")).unwrap()
}

/// A spliced slot and an inherited one both file the list the caller passed.
#[test]
fn a_list_field_files_a_list_either_way() {
    for (template, slot) in [
        (PLAIN_TEMPLATE, "x-machine"),
        (OWN_MACHINE_TEMPLATE, "machine"),
    ] {
        let written = file_machines(template, slot);
        assert!(
            written.contains(r#"x-machine: ("alpha", "beta")"#),
            "{slot}: {written}"
        );
    }
}

#[test]
fn a_list_field_is_described_as_a_multi_choice() {
    let dir = support::project_with_template_and_config(MACHINE_CONFIG, PLAIN_TEMPLATE);
    described_as(dir.path(), "x-machine", "multichoice", &["alpha", "beta"]);
}
