#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::PathBuf;

use super::validate_field_names;
use crate::config::Config;
use crate::config::field_literal::FieldLiteral;
use crate::config::schema_validator::FieldValidators;
use crate::config::tasks::{FieldConfig, TasksConfig};
use crate::config::value_type::{Atom, Shape, UnionKind};
use crate::test_support::{defaulted_field, exampled_field, typed_field, valued_field};

/// A `TasksConfig` holding one `[tasks.fields.<name>]` entry.
pub(super) fn tasks(name: &str, field: FieldConfig) -> TasksConfig {
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(name.to_owned(), field);
    tasks
}

/// A directory the tests never write to, for a schema with no `$ref`.
pub(super) fn nowhere() -> PathBuf {
    PathBuf::from("/nonexistent-config-dir")
}

/// `tasks` as a config built in memory, which carries no compiled validator.
pub(super) fn config(tasks: &TasksConfig) -> Config {
    Config {
        tasks: tasks.clone(),
        ..Config::default()
    }
}

/// `tasks` as a config loaded from disk, with every field's `type` compiled.
pub(super) fn loaded(tasks: &TasksConfig) -> Config {
    let mut config = config(tasks);
    config.field_validators = FieldValidators::build(&config.tasks.fields, |_| nowhere())
        .expect("the test's schema compiles");
    config
}

/// The texts of every problem, in order.
fn texts(tasks: &TasksConfig) -> Vec<String> {
    drawn(&config(tasks))
}

/// The texts of every problem a config loaded from disk draws, in order.
pub(super) fn loaded_texts(tasks: &TasksConfig) -> Vec<String> {
    drawn(&loaded(tasks))
}

/// The texts of every problem `config` draws, in order.
fn drawn(config: &Config) -> Vec<String> {
    validate_field_names(config)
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
    let cases: [(&str, FieldConfig, &str); 7] = [
        (
            "estimate",
            FieldConfig::default(),
            "tasks.fields.estimate: configured in [tasks.estimate], not here",
        ),
        (
            "machine",
            FieldConfig::default(),
            "tasks.fields.machine: unknown field: 'machine'; use an x-<ns> name",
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

/// `x-kind` is a configured field, so every type the subset reads passes on
/// it.
#[test]
fn any_type_passes_on_x_kind() {
    assert!(texts(&tasks("x-kind", typed_field(Shape::atom(Atom::String)))).is_empty());
    assert!(texts(&tasks("x-kind", typed_field(Shape::atom(Atom::Number)))).is_empty());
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
    let hints: Vec<String> = validate_field_names(&config(&tasks("x-machine", field)))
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
            "tasks.fields.x-count.examples[0]: `three` is not an integer",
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

/// `mt` refuses a bare `@<name>` `enum` entry with the canonical spelling as
/// the next step.
#[test]
fn a_bare_dictionary_reference_is_refused() {
    let field = valued_field(Shape::atom(Atom::String), &["@kinds"]);
    let drawn = validate_field_names(&config(&tasks("x-kind", field)));
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn[0].text,
        "tasks.fields.x-kind.type.enum: '@kinds' is not a dictionary reference"
    );
    assert_eq!(drawn[0].hint.as_deref(), Some("write `@dicts.kinds`"));
}

/// The canonical spelling is a reference, not a literal. It passes here,
/// because expansion resolves it before this check reads the list.
#[test]
fn a_canonical_dictionary_reference_is_not_read_as_a_literal() {
    let string = valued_field(Shape::atom(Atom::String), &["@dicts.kinds"]);
    assert!(texts(&tasks("x-kind", string)).is_empty());
    let number = valued_field(Shape::atom(Atom::Number), &["@dicts.scores"]);
    assert!(texts(&tasks("x-points", number)).is_empty());
}

/// An `@`-prefixed default is a literal, not a reference, and the type still
/// reads it.
#[test]
fn an_at_prefixed_default_is_still_a_literal() {
    let field = defaulted_field(Shape::atom(Atom::Number), "@foo");
    assert_eq!(
        texts(&tasks("x-points", field)),
        ["tasks.fields.x-points.default: `@foo` is not a number"]
    );
}

/// A record's allowed values are a list of records, a separate feature. Its
/// `enum` draws a refusal that says `mt` doesn't support the key yet, and
/// doesn't specify another spelling.
#[test]
fn an_enum_on_a_record_is_not_supported_yet() {
    let drawn = validate_field_names(&config(&tasks("x-goals", valued_field(record(), &["a"]))));
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn.first().unwrap().text,
        "tasks.fields.x-goals.enum: not supported yet"
    );
}

/// A record's `default` and `examples` read a record literal. Its leaves belong
/// to its `type.properties`, and the constraint check that reads them is
/// `check-a-field-example-against-its-type`'s.
#[test]
fn a_record_s_default_and_examples_pass() {
    let literal = FieldLiteral::Record(std::collections::BTreeMap::from([(
        "impact".to_owned(),
        FieldLiteral::Int(3),
    )]));
    let cases: [(&str, FieldConfig); 2] = [
        (
            "default",
            FieldConfig {
                ty: record().into(),
                default: Some(literal.clone()),
                ..FieldConfig::default()
            },
        ),
        (
            "examples",
            FieldConfig {
                ty: record().into(),
                examples: vec![literal],
                ..FieldConfig::default()
            },
        ),
    ];
    for (key, field) in cases {
        assert!(texts(&tasks("x-goals", field)).is_empty(), "{key}");
    }
}

/// A list field's `default` and `examples` read a list literal. A scalar field
/// refuses one, naming the type it is not.
#[test]
fn a_list_literal_reads_on_a_list_field_only() {
    let literal = FieldLiteral::List(vec![FieldLiteral::Str("alpha".to_owned())]);
    let field = FieldConfig {
        ty: strings().into(),
        examples: vec![literal.clone()],
        ..FieldConfig::default()
    };
    assert!(texts(&tasks("x-owners", field)).is_empty());
    let scalar = FieldConfig {
        ty: Shape::atom(Atom::String).into(),
        default: Some(literal),
        ..FieldConfig::default()
    };
    assert_eq!(
        texts(&tasks("x-owner", scalar)),
        ["tasks.fields.x-owner.default: `[alpha]` is not a string"]
    );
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
