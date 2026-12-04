//! Tests for the choices a template's own slot inherits from config.
#![allow(clippy::unwrap_used)]

use crate::config::{FieldLiteral, parse_config};
use crate::template::{SlotKind, discover_slots};

use super::inherit_field_choices;

const X_KIND: &str =
    "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\", \"test\"] }\n";

/// The `(kind, choices)` of the slot named `name` once `template` inherits
/// from `toml`.
fn inherited(toml: &str, template: &str, name: &str) -> (SlotKind, Option<Vec<FieldLiteral>>) {
    let config = parse_config(toml).unwrap();
    let source = inherit_field_choices(template, &config).unwrap();
    let spec = discover_slots(&source)
        .into_iter()
        .find(|spec| spec.name == name)
        .unwrap();
    (spec.kind, spec.choices)
}

/// One row of a table-driven test: the config, the template, the slot's name,
/// and the `(kind, choices)` the slot inherits.
type InheritedCase = (
    &'static str,
    &'static str,
    &'static str,
    SlotKind,
    Option<Vec<FieldLiteral>>,
);

fn feat_test() -> Vec<FieldLiteral> {
    vec![
        FieldLiteral::Str("feat".to_owned()),
        FieldLiteral::Str("test".to_owned()),
    ]
}

#[test]
fn a_field_s_own_slot_becomes_a_choice_over_its_values() {
    let template = r#"#show: task.with(x-kind: slot("x-kind", example: "test"))"#;
    assert_eq!(
        inherited(X_KIND, template, "x-kind"),
        (SlotKind::Choice, Some(feat_test()))
    );
}

#[test]
fn the_field_is_the_argument_the_slot_sits_in_not_the_slot_s_name() {
    let template = r#"#show: task.with(x-kind: slot("type"), title: slot("x-kind"))"#;
    assert_eq!(
        inherited(X_KIND, template, "type"),
        (SlotKind::Choice, Some(feat_test()))
    );
    assert_eq!(
        inherited(X_KIND, template, "x-kind"),
        (SlotKind::String, None)
    );
}

#[test]
fn a_declared_string_or_choice_kind_inherits_too() {
    for kind in ["string", "choice"] {
        let template = format!(r#"#show: task.with(x-kind: slot("x-kind", kind: "{kind}"))"#);
        assert_eq!(
            inherited(X_KIND, &template, "x-kind"),
            (SlotKind::Choice, Some(feat_test()))
        );
    }
}

#[test]
fn a_slot_s_own_choices_win() {
    let template =
        r#"#show: task.with(x-kind: slot("x-kind", kind: "choice", choices: ("feat",)))"#;
    assert_eq!(
        inherited(X_KIND, template, "x-kind"),
        (
            SlotKind::Choice,
            Some(vec![FieldLiteral::Str("feat".to_owned())])
        )
    );
}

#[test]
fn another_kind_or_a_nested_slot_is_left_alone() {
    let toml = "[tasks.fields.x-ns]\ntype = { type = \"string\", enum = [\"a\", \"b\"] }\n";
    let template = r#"#show: task.with(x-ns: slot("x-ns", kind: "raw"))"#;
    assert_eq!(inherited(toml, template, "x-ns"), (SlotKind::Raw, None));
    let template = r#"#show: task.with(x-ns: (inner: slot("inner")))"#;
    assert_eq!(inherited(toml, template, "inner"), (SlotKind::String, None));
}

#[test]
fn an_extension_field_inherits_its_values() {
    let toml =
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\", \"desk\"] }\n";
    let template = r#"#show: task.with(x-machine: slot("machine"))"#;
    assert_eq!(
        inherited(toml, template, "machine"),
        (
            SlotKind::Choice,
            Some(vec![
                FieldLiteral::Str("alpha".to_owned()),
                FieldLiteral::Str("desk".to_owned())
            ])
        )
    );
}

/// A `number`, `bool` or `date` field's slot inherits its values as the literals
/// the config wrote. The fill then writes `1` rather than `"1"`.
#[test]
fn a_typed_field_inherits_its_values_as_literals() {
    let cases: [(&str, &str, &str, Vec<FieldLiteral>); 4] = [
        (
            "[tasks.fields.x-points]\ntype = { type = \"number\", enum = [1, 2, 3] }\n",
            r#"#show: task.with(x-points: slot("points", kind: "float"))"#,
            "points",
            vec![
                FieldLiteral::Int(1),
                FieldLiteral::Int(2),
                FieldLiteral::Int(3),
            ],
        ),
        (
            "[tasks.fields.x-flag]\ntype = { type = \"boolean\", enum = [true, false] }\n",
            r#"#show: task.with(x-flag: slot("flag", kind: "bool"))"#,
            "flag",
            vec![FieldLiteral::Bool(true), FieldLiteral::Bool(false)],
        ),
        (
            "[tasks.fields.x-day]\ntype = { type = \"string\", format = \"date\", \
             enum = [\"2026-01-01\", \"2026-02-01\"] }\n",
            r#"#show: task.with(x-day: slot("day", kind: "date"))"#,
            "day",
            vec![
                FieldLiteral::Str("2026-01-01".to_owned()),
                FieldLiteral::Str("2026-02-01".to_owned()),
            ],
        ),
        (
            "[tasks.fields.x-flag]\ntype = { type = \"boolean\", enum = [\"true\", \"false\"] }\n",
            r#"#show: task.with(x-flag: slot("flag", kind: "bool"))"#,
            "flag",
            vec![FieldLiteral::Bool(true), FieldLiteral::Bool(false)],
        ),
    ];
    for (toml, template, name, expected) in cases {
        assert_eq!(
            inherited(toml, template, name),
            (SlotKind::Choice, Some(expected)),
            "{name}"
        );
    }
}

/// A list of numbers stays on its own kind until `multichoice` carries
/// literals too.
#[test]
fn a_list_of_numbers_keeps_its_own_kind() {
    let toml = "[tasks.fields.x-scores]\ntype = { type = \"array\", items = \"integer\", \
                enum = [1, 2] }\n";
    let template = r#"#show: task.with(x-scores: slot("scores", kind: "list"))"#;
    assert_eq!(inherited(toml, template, "scores"), (SlotKind::List, None));
}

#[test]
fn a_field_without_values_or_a_source_without_task_with_is_unchanged() {
    let config = parse_config(X_KIND).unwrap();
    for source in [
        r#"#show: task.with(title: slot("title"))"#,
        r#"#let x = slot("x-kind")"#,
    ] {
        assert_eq!(inherit_field_choices(source, &config).unwrap(), source);
    }
}

/// `[tasks.fields.x-assignee]` and `[tasks.tags]` write plain strings. Their
/// allowed values reach a choice as string literals. A list field makes it a
/// multi-choice, and a slot of another kind keeps its own spec.
#[test]
fn an_x_assignee_or_tags_slot_offers_its_allowed_values() {
    let cases: [InheritedCase; 3] = [
        (
            "[tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"ada\", \"lin\"] }\n",
            r#"#show: task.with(x-assignee: slot("x-assignee"))"#,
            "x-assignee",
            SlotKind::Choice,
            Some(vec![
                FieldLiteral::Str("ada".to_owned()),
                FieldLiteral::Str("lin".to_owned()),
            ]),
        ),
        (
            "[tasks.tags]\nallowed = [\"web\"]\n",
            r#"#show: task.with(tags: slot("tags"))"#,
            "tags",
            SlotKind::MultiChoice,
            Some(vec![FieldLiteral::Str("web".to_owned())]),
        ),
        (
            "[tasks.tags]\nallowed = [\"web\"]\n",
            r#"#show: task.with(tags: slot("tags", kind: "string"))"#,
            "tags",
            SlotKind::String,
            None,
        ),
    ];
    for (toml, template, name, kind, choices) in cases {
        assert_eq!(inherited(toml, template, name), (kind, choices), "{name}");
    }
}
