//! `mt templates`'s text rendering and JSON row.
#![allow(clippy::unwrap_used)]

use mindtape::test_support::{tempdir, write_file};

use super::{Template, collect, render, template_json};

fn template(name: &str, slots: usize, default: bool) -> Template {
    Template {
        name: name.to_owned(),
        slots,
        default,
    }
}

/// A row gives the template and its slot count, and one slot reads singular.
#[test]
fn a_row_names_the_template_and_its_slots() {
    for (row, want) in [
        (template("dev", 12, false), "dev  12 slots\n"),
        (template("task", 1, false), "task  1 slot\n"),
    ] {
        assert_eq!(render(&[row]), want);
    }
}

#[test]
fn the_default_template_carries_the_marker_after_the_widest_row() {
    let text = render(&[template("decision", 8, false), template("task", 12, true)]);
    assert_eq!(text, "decision  8 slots\ntask      12 slots   default\n");
}

#[test]
fn no_templates_says_so() {
    assert_eq!(render(&[]), "no templates\n");
}

#[test]
fn json_carries_the_same_row() {
    let value = serde_json::to_value(template_json(&template("task", 12, true))).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"name": "task", "slots": 12, "default": true})
    );
}

#[test]
fn collect_reads_the_builtin_template_and_the_configured_directory() {
    let dir = tempdir();
    write_file(
        dir.path(),
        ".mindtape/templates/dev.typ",
        "#show: task.with(title: slot(\"title\"), kind: \"dev\")\n",
    );
    let config = mindtape::config::parse_config("[templates]\ndefault = \"dev\"\n").unwrap();

    let listed = collect(&config, dir.path()).unwrap();
    assert_eq!(
        listed,
        [template("dev", 1, true), template("task", 1, false)]
    );
}
