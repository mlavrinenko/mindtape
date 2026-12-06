//! A config literal as the Typst source a slot shows: a `default` and an
//! `example`, rendered by the field's declared `type`.
//!
//! The fixtures are `field_descriptor_tests`'s. A case here reads the same
//! `x-machine` descriptor a case there does.

use std::collections::BTreeMap;

use super::literal_of;
use super::tests::{atom, config, list, machine};
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::{Atom, Shape};
use crate::test_support::defaulted_field;

/// A `default` renders as the Typst source its type spells, and text the type
/// cannot read stays quoted so a message still shows what the project wrote.
#[test]
fn a_default_renders_by_the_declared_type() {
    let cases: [(Shape, &str, &str); 7] = [
        (atom(Atom::String), "alpha", "\"alpha\""),
        (atom(Atom::Number), "3", "3"),
        (atom(Atom::Bool), "true", "true"),
        (atom(Atom::Date), "2026-1-1", "on(2026, 1, 1)"),
        (list(Atom::String), "alpha", "\"alpha\""),
        (atom(Atom::Number), "three", "\"three\""),
        (Shape::record(BTreeMap::new()), "x", "\"x\""),
    ];
    for (ty, text, want) in cases {
        let field = defaulted_field(ty.clone(), text);
        let shown = machine(&config(field))
            .default
            .map(|value| literal_of(&ty, &value));
        assert_eq!(shown.as_deref(), Some(want), "{text}");
    }
}

/// A literal the config writes as a number or a bool is already the value it
/// denotes, so it renders as its own source.
#[test]
fn a_typed_default_renders_as_its_own_source() {
    let cases: [(Shape, FieldLiteral, &str); 3] = [
        (atom(Atom::Number), FieldLiteral::Int(3), "3"),
        (atom(Atom::Number), FieldLiteral::Float(1.5), "1.5"),
        (atom(Atom::Bool), FieldLiteral::Bool(true), "true"),
    ];
    for (ty, literal, want) in cases {
        let field = FieldConfig {
            ty: ty.clone().into(),
            default: Some(literal.clone()),
            ..FieldConfig::default()
        };
        let shown = machine(&config(field))
            .default
            .map(|value| literal_of(&ty, &value));
        assert_eq!(shown.as_deref(), Some(want), "{literal:?}");
    }
}

#[test]
fn an_example_renders_by_the_declared_type() {
    let one = FieldConfig {
        ty: atom(Atom::Number).into(),
        examples: vec![FieldLiteral::Str("3".to_owned())],
        ..FieldConfig::default()
    };
    assert_eq!(machine(&config(one)).example.as_deref(), Some("3"));
    let many = FieldConfig {
        ty: list(Atom::Number).into(),
        examples: vec![
            FieldLiteral::Str("1".to_owned()),
            FieldLiteral::Str("2".to_owned()),
        ],
        ..FieldConfig::default()
    };
    assert_eq!(machine(&config(many)).example.as_deref(), Some("(1,)"));
}

/// A record example renders as the Typst source a task file writes: a dict with
/// quoted keys, each leaf as its own literal.
#[test]
fn a_record_example_renders_as_typst_source() {
    let record = Shape::record(BTreeMap::from([
        ("impact".to_owned(), atom(Atom::Int)),
        ("confidence".to_owned(), atom(Atom::Number)),
    ]));
    let field = FieldConfig {
        ty: record.clone().into(),
        examples: vec![FieldLiteral::Record(BTreeMap::from([
            ("impact".to_owned(), FieldLiteral::Int(3)),
            ("confidence".to_owned(), FieldLiteral::Float(0.9)),
        ]))],
        ..FieldConfig::default()
    };
    assert_eq!(
        machine(&config(field)).example.as_deref(),
        Some(r#"("confidence": 0.9, "impact": 3)"#)
    );
    let default = FieldConfig {
        ty: record.clone().into(),
        default: Some(FieldLiteral::Record(BTreeMap::from([(
            "impact".to_owned(),
            FieldLiteral::Int(3),
        )]))),
        ..FieldConfig::default()
    };
    assert_eq!(
        machine(&config(default))
            .default
            .map(|value| literal_of(&record, &value))
            .as_deref(),
        Some(r#"("impact": 3)"#)
    );
}

/// A list example that is already a list is the value itself, not a list of one
/// list. A scalar example on a list field is the one-element list
/// [`an_example_renders_by_the_declared_type`] holds.
#[test]
fn a_list_example_renders_as_one_array() {
    let field = FieldConfig {
        ty: list(Atom::Number).into(),
        examples: vec![FieldLiteral::List(vec![
            FieldLiteral::Int(1),
            FieldLiteral::Int(2),
        ])],
        ..FieldConfig::default()
    };
    assert_eq!(machine(&config(field)).example.as_deref(), Some("(1, 2)"));
}

/// A date the type cannot read never reaches [`super::date_literal`] through
/// [`super::literal`]. This test holds its fallback.
#[test]
fn a_date_that_names_no_day_stays_quoted() {
    assert_eq!(super::date_literal("soon"), "\"soon\"");
}
