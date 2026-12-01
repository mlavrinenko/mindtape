//! End-to-end tests for a choice slot over a non-string field. A `number`
//! field's `enum` becomes a choice whose values stay numbers, so `mt add`
//! writes `3` rather than `"3"`, and a value outside the set refuses with the
//! list instead of landing in the file.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// A `number` field whose `enum` holds numbers, required of every open task.
const POINTS_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-points]\ntype = { type = \"number\", enum = [1, 2, 3] }\n\
     required = true\nexamples = [1]\n";

/// A template that never mentions the field, so `mt add` splices its slot.
const PLAIN_TEMPLATE: &str =
    mindtape::typst_task!("(\n  title: slot(\"title\", example: \"T\"),\n)\n");

/// A template that declares its own `x-points` slot, so it inherits the
/// field's `enum` as its choices.
const OWN_POINTS_TEMPLATE: &str = mindtape::typst_task!(
    "(\n  title: slot(\"title\", example: \"T\"),\n  \
     x-points: slot(\"points\", kind: \"float\", example: 1),\n)\n"
);

/// The `--describe` row for the slot named `name`.
fn described(dir: &std::path::Path, name: &str) -> serde_json::Value {
    support::describe_slots(dir)
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == name)
        .unwrap()
        .clone()
}

/// The `(kind, choices)` a `--describe` row reports.
fn kind_and_choices(row: &serde_json::Value) -> (String, serde_json::Value) {
    let kind = row["kind"].as_str().unwrap().to_owned();
    (kind, row["choices"].clone())
}

/// A spliced slot and an inherited one both describe the field's numbers as a
/// choice.
#[test]
fn a_numeric_field_describes_a_choice_over_its_numbers() {
    for (template, slot) in [
        (PLAIN_TEMPLATE, "x-points"),
        (OWN_POINTS_TEMPLATE, "points"),
    ] {
        let dir = support::project_with_template_and_config(POINTS_CONFIG, template);
        let row = described(dir.path(), slot);
        assert_eq!(
            kind_and_choices(&row),
            ("choice".to_owned(), serde_json::json!(["1", "2", "3"])),
            "{slot}: {row}"
        );
    }
}

/// The filed task carries a number, and `mt check` accepts it.
#[test]
fn a_numeric_choice_files_a_number() {
    for (template, slot) in [
        (PLAIN_TEMPLATE, "x-points"),
        (OWN_POINTS_TEMPLATE, "points"),
    ] {
        let dir = support::project_with_template_and_config(POINTS_CONFIG, template);
        let written = support::add_and_read(
            dir.path(),
            "x",
            &["--set", "title=x", "--", &format!("{slot}=3")],
        );
        let line = written
            .lines()
            .find(|line| line.contains("x-points:"))
            .unwrap();
        assert_eq!(line.trim(), "x-points: 3,", "{slot}: {written}");
        support::check_ok(dir.path());
    }
}

/// A value outside the set refuses before the write, naming the choices.
#[test]
fn a_value_outside_the_numbers_refuses_naming_them() {
    let dir = support::project_with_template_and_config(POINTS_CONFIG, PLAIN_TEMPLATE);
    let stderr = support::failed(
        dir.path(),
        &["add", "--name", "x", "--set", "title=x", "--", "x-points=4"],
        "a number outside the field's enum",
    );
    assert_eq!(
        stderr.trim(),
        "error: not one of the slot's choices: '4' for slot 'x-points': expected one of 1, 2, 3"
    );
    assert!(
        !dir.path().join("tasks/x.typ").exists(),
        "a refused add writes nothing"
    );
}

/// A `bool` field's `enum` becomes a choice over booleans, and the filed task
/// carries `true` rather than `"true"`.
#[test]
fn a_bool_field_files_a_bool() {
    const FLAG_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.fields.x-flag]\ntype = { type = \"boolean\", enum = [true, false] }\n\
         required = true\nexamples = [true]\n";
    let dir = support::project_with_template_and_config(FLAG_CONFIG, PLAIN_TEMPLATE);
    let written =
        support::add_and_read(dir.path(), "x", &["--set", "title=x", "--", "x-flag=false"]);
    assert!(written.contains("x-flag: false,"), "{written}");
    support::check_ok(dir.path());
}
