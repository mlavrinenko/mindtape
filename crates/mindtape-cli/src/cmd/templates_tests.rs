//! `mt templates`'s text rendering and JSON row.
#![allow(clippy::unwrap_used)]

use mindtape::test_support::{tempdir, tempdir_with_files};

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
fn collect_marks_the_builtin_as_default_when_there_are_no_custom_templates() {
    let dir = tempdir();
    let config = mindtape::parse_config("").unwrap();
    assert!(config.templates.default.is_empty());
    assert_eq!(
        collect(&config, dir.path()).unwrap(),
        [template("built-in", 1, true)]
    );
}

#[test]
fn collect_marks_only_the_configured_template_as_default() {
    let dir = tempdir_with_files(&[
        ("forms/dev.typ", "#slot(\"title\")\n"),
        ("forms/task.typ", "#slot(\"title\")\n"),
    ]);
    let config =
        mindtape::parse_config("[templates]\ndirs = [\"forms\"]\ndefault = \"dev\"\n").unwrap();
    assert_eq!(
        collect(&config, dir.path()).unwrap(),
        [template("dev", 1, true), template("task", 1, false)]
    );
}

#[test]
fn a_local_built_in_template_shadows_the_starter_but_is_not_implicitly_default() {
    let dir = tempdir_with_files(&[(
        ".mindtape/templates/built-in.typ",
        "#slot(\"title\")\n#slot(\"summary\")\n",
    )]);
    for (text, default) in [("", false), ("[templates]\ndefault = \"built-in\"\n", true)] {
        let config = mindtape::parse_config(text).unwrap();
        assert_eq!(
            collect(&config, dir.path()).unwrap(),
            [template("built-in", 2, default)]
        );
    }
}

#[test]
fn a_pack_template_displaces_the_starter() {
    let dir = tempdir_with_files(&[
        (".mindtape/config.toml", "extends = [\"./team\"]\n"),
        ("team/pack.toml", ""),
        ("team/templates/incident.typ", "#slot(\"title\")\n"),
    ]);
    let (config, _, _) = mindtape::load_config_layered_from(dir.path(), None, None).unwrap();
    assert_eq!(
        collect(&config, dir.path()).unwrap(),
        [template("incident", 1, false)]
    );
}
