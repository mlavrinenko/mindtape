#![allow(clippy::unwrap_used)]

use super::validate_field_names;
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::{FieldConfig, TasksConfig};
use crate::config::value_type::{Atom, Shape, UnionKind};
use crate::test_support::{defaulted_field, exampled_field, typed_field, valued_field};

/// A `TasksConfig` holding one `[tasks.fields.<name>]` entry.
fn tasks(name: &str, field: FieldConfig) -> TasksConfig {
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(name.to_owned(), field);
    tasks
}

/// The texts of every problem, in order.
fn texts(tasks: &TasksConfig) -> Vec<String> {
    validate_field_names(tasks)
        .into_iter()
        .map(|problem| problem.text)
        .collect()
}

/// `ty` carrying `values` as its `enum`.
fn enum_type(ty: Shape, values: &[serde_json::Value]) -> crate::config::DeclaredType {
    let mut ty = ty;
    ty.constraints_mut()
        .insert("enum", serde_json::Value::Array(values.to_vec()));
    ty.into()
}

/// A list of one string, the type a list field declares.
fn strings() -> Shape {
    Shape::list(Shape::atom(Atom::String))
}

#[test]
fn a_declared_extension_field_passes() {
    assert!(texts(&tasks("x-machine", typed_field(Shape::atom(Atom::String)))).is_empty());
    assert!(texts(&tasks("x-machine", typed_field(strings()))).is_empty());
}

/// Every refusal, as `(name, field, expected problem)`.
#[test]
fn each_refused_key_names_itself() {
    let cases: [(&str, FieldConfig, &str); 8] = [
        (
            "priority",
            FieldConfig::default(),
            "tasks.fields.priority: configured in [tasks.priority], not here",
        ),
        (
            "machine",
            FieldConfig::default(),
            "tasks.fields.machine: unknown field: 'machine'; use kind or an x-<ns> name",
        ),
        (
            "x-machine",
            typed_field(Shape::atom(Atom::Path)),
            "tasks.fields.x-machine.type: `path` is not supported yet",
        ),
        (
            "x-machine",
            typed_field(Shape::list(Shape::atom(Atom::Path))),
            "tasks.fields.x-machine.type: `path` is not supported yet",
        ),
        (
            "kind",
            typed_field(Shape::atom(Atom::Number)),
            "tasks.fields.kind.type: `kind` holds one string, not \"number\"",
        ),
        (
            "x-machine",
            FieldConfig {
                multiple: Some(true),
                ..FieldConfig::default()
            },
            "tasks.fields.x-machine.multiple: `multiple` is gone",
        ),
        (
            "x-machine",
            FieldConfig {
                values: Some(vec![FieldLiteral::Str("alpha".to_owned())]),
                ..FieldConfig::default()
            },
            "tasks.fields.x-machine.values: `values` is gone",
        ),
        (
            "x-machine",
            FieldConfig {
                example: Some(toml::Value::String("alpha".to_owned())),
                ..FieldConfig::default()
            },
            "tasks.fields.x-machine.example: `example` is gone",
        ),
    ];
    for (name, field, want) in cases {
        assert_eq!(texts(&tasks(name, field)), [want], "{name}");
    }
}

#[test]
fn a_string_type_passes_on_kind() {
    assert!(texts(&tasks("kind", typed_field(Shape::atom(Atom::String)))).is_empty());
}

/// Each retired key draws a refusal whose hint carries its replacement.
#[test]
fn the_retired_keys_name_their_replacement() {
    let field = FieldConfig {
        multiple: Some(true),
        values: Some(vec![FieldLiteral::Str("alpha".to_owned())]),
        example: Some(toml::Value::String("alpha".to_owned())),
        ..FieldConfig::default()
    };
    let hints: Vec<String> = validate_field_names(&tasks("x-machine", field))
        .into_iter()
        .filter_map(|problem| problem.hint)
        .collect();
    assert_eq!(
        hints,
        [
            "write `type = { type = \"array\", items = \"string\" }` for a list",
            "write `enum` inside `type`, as in `type = { type = \"string\", enum = [\"alpha\", \"beta\"] }`",
            "write `examples`, a list of example values",
        ]
    );
}

#[test]
fn a_list_field_s_examples_pass() {
    let field = FieldConfig {
        ty: strings().into(),
        examples: vec![FieldLiteral::Str("alpha".to_owned())],
        ..FieldConfig::default()
    };
    assert!(texts(&tasks("x-machine", field)).is_empty());
}

/// A record type with one leaf.
fn record() -> Shape {
    Shape::record(std::collections::BTreeMap::from([(
        "impact".to_owned(),
        Shape::atom(Atom::Number),
    )]))
}

/// A `values`, `default` or `example` entry the field's type cannot read draws
/// a load refusal that shows the entry and the type.
#[test]
fn a_literal_the_type_cannot_read_is_refused() {
    let cases: [(&str, FieldConfig, &str); 4] = [
        (
            "x-points",
            valued_field(Shape::atom(Atom::Number), &["three"]),
            "tasks.fields.x-points.type.enum: `three` is not a number",
        ),
        (
            "x-points",
            defaulted_field(Shape::atom(Atom::Number), "three"),
            "tasks.fields.x-points.default: `three` is not a number",
        ),
        (
            "x-count",
            exampled_field(Shape::atom(Atom::Int), "three"),
            "tasks.fields.x-count.examples: `three` is not an integer",
        ),
        ("x-owners", valued_field(strings(), &["alpha", "beta"]), ""),
    ];
    for (name, field, want) in cases {
        let drawn = texts(&tasks(name, field));
        if want.is_empty() {
            assert!(drawn.is_empty(), "{name}: {drawn:?}");
        } else {
            assert_eq!(drawn, [want], "{name}");
        }
    }
}

/// A list field's `enum` sits inside `items`, and a literal the element type
/// cannot read draws a refusal that names that key.
#[test]
fn a_list_s_enum_entry_is_checked_against_the_element_type() {
    let field = valued_field(strings(), &["alpha"]);
    assert!(texts(&tasks("x-machine", field)).is_empty());
    let numbers = valued_field(Shape::list(Shape::atom(Atom::Number)), &["three"]);
    assert_eq!(
        texts(&tasks("x-scores", numbers)),
        ["tasks.fields.x-scores.type.items.enum: `three` is not a number"]
    );
}

/// A literal the type reads passes, whether the config writes the type's own
/// literal or text the type parses.
#[test]
fn a_literal_the_type_reads_passes() {
    let cases: [(&str, FieldConfig); 5] = [
        (
            "x-points",
            FieldConfig {
                ty: enum_type(Shape::atom(Atom::Number), &[1.into(), 2.5.into()]),
                ..FieldConfig::default()
            },
        ),
        (
            "x-points",
            valued_field(Shape::atom(Atom::Number), &["1", "2.5"]),
        ),
        (
            "x-due",
            valued_field(Shape::atom(Atom::Date), &["2026-1-1"]),
        ),
        (
            "x-shipped",
            FieldConfig {
                ty: enum_type(Shape::atom(Atom::Bool), &[true.into()]),
                ..FieldConfig::default()
            },
        ),
        ("x-owners", valued_field(strings(), &["alpha"])),
    ];
    for (name, field) in cases {
        assert!(texts(&tasks(name, field)).is_empty(), "{name}");
    }
}

/// A record's values belong to its leaves. The three literal keys draw their
/// refusal on a record before it reads any entry. The message points at
/// `type.properties` rather than reporting that an entry is not a record.
#[test]
fn a_literal_on_a_record_names_the_leaves() {
    let want = |key: &str| {
        format!(
            "tasks.fields.x-goals.{key}: a record's values belong to its leaves; \
             declare each leaf under `type.properties`"
        )
    };
    let cases: [(&str, FieldConfig); 3] = [
        ("enum", valued_field(record(), &["a"])),
        ("default", defaulted_field(record(), "a")),
        ("examples", exampled_field(record(), "a")),
    ];
    for (key, field) in cases {
        let drawn = validate_field_names(&tasks("x-goals", field));
        assert_eq!(drawn.len(), 1, "{key}");
        assert_eq!(drawn.first().unwrap().text, want(key), "{key}");
    }
}

/// A record with no literal key passes, so the refusal is about the keys and
/// not about the type.
#[test]
fn a_record_with_no_literal_key_passes() {
    assert!(texts(&tasks("x-goals", typed_field(record()))).is_empty());
}

/// A union with no scalar branch has no entry type, and a literal on it says
/// `mt` doesn't support it yet rather than pointing at a record's leaves.
#[test]
fn a_literal_on_a_union_with_no_scalar_branch_is_not_supported_yet() {
    let union = Shape::union(
        vec![record(), Shape::list(Shape::atom(Atom::String))],
        UnionKind::OneOf,
    );
    assert_eq!(
        texts(&tasks("x-goals", defaulted_field(union, "a"))),
        ["tasks.fields.x-goals.default: a union with no scalar branch is not supported yet"]
    );
}
