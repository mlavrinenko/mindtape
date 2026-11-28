#![allow(clippy::unwrap_used)]

use super::validate_field_names;
use crate::config::tasks::{FieldConfig, FieldExample, TasksConfig};
use crate::config::value_type::{ValueAtom, ValueType};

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

/// A field whose only setting is its type.
fn typed(ty: ValueType) -> FieldConfig {
    FieldConfig {
        ty: ty.into(),
        ..FieldConfig::default()
    }
}

/// A field whose only setting is its example.
fn shown(example: FieldExample) -> FieldConfig {
    FieldConfig {
        example: Some(example),
        ..FieldConfig::default()
    }
}

/// A list of one string, the type a list field declares.
fn strings() -> ValueType {
    ValueType::List(Box::new(ValueType::Atom(ValueAtom::String)))
}

#[test]
fn a_declared_extension_field_passes() {
    assert!(
        texts(&tasks(
            "x-machine",
            typed(ValueType::Atom(ValueAtom::String))
        ))
        .is_empty()
    );
    assert!(texts(&tasks("x-machine", typed(strings()))).is_empty());
}

/// Every refusal, as `(name, field, expected problem)`.
#[test]
fn each_refused_key_names_itself_and_the_fix() {
    let cases: [(&str, FieldConfig, &str); 6] = [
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
            typed(ValueType::Atom(ValueAtom::Path)),
            "tasks.fields.x-machine.type: a field has no path reader; use `string`",
        ),
        (
            "kind",
            typed(ValueType::Atom(ValueAtom::Number)),
            "tasks.fields.kind.type: `kind` holds one string, not number",
        ),
        (
            "x-machine",
            FieldConfig {
                multiple: Some(true),
                ..FieldConfig::default()
            },
            "tasks.fields.x-machine.multiple: `multiple` is gone; write `type = [\"string\"]` \
             for a list",
        ),
        (
            "x-machine",
            shown(FieldExample::Many(vec!["alpha".to_owned()])),
            "tasks.fields.x-machine.example: must be one value",
        ),
    ];
    for (name, field, want) in cases {
        assert_eq!(texts(&tasks(name, field)), [want], "{name}");
    }
}

#[test]
fn a_string_type_passes_on_kind() {
    assert!(texts(&tasks("kind", typed(ValueType::Atom(ValueAtom::String)))).is_empty());
}

#[test]
fn a_scalar_example_on_a_list_field_is_refused() {
    let field = FieldConfig {
        ty: strings().into(),
        example: Some(FieldExample::One("alpha".to_owned())),
        ..FieldConfig::default()
    };
    assert_eq!(
        texts(&tasks("x-machine", field)),
        ["tasks.fields.x-machine.example: must be a list"]
    );
}

#[test]
fn a_list_example_on_a_list_field_passes() {
    let field = FieldConfig {
        ty: strings().into(),
        example: Some(FieldExample::Many(vec!["alpha".to_owned()])),
        ..FieldConfig::default()
    };
    assert!(texts(&tasks("x-machine", field)).is_empty());
}
