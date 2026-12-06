//! Tests for `@dicts.<name>` in a field's `enum` and in `[tasks.tags] allowed`.
//! The expansion keeps a field's written list on its shape, so the resolved
//! view can print the reference beside the values.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use serde_json::Value;

use super::{expand_dict_refs, literal_value};
use crate::config::TagsConfig;
use crate::config::dicts::{DictSpec, Dicts, compile_dicts_rootless};
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::{FieldConfig, TasksConfig};
use crate::config::value_type::{Atom, Shape, UnionKind};
use crate::suggest::Unknown;

/// Compile a `Dicts` from `(name, values)` pairs, inline `values` only.
fn dicts(spec: &[(&str, &[&str])]) -> Dicts {
    let map: BTreeMap<String, DictSpec> = spec
        .iter()
        .map(|(name, values)| {
            let spec = DictSpec {
                values: values.iter().map(|value| (*value).to_owned()).collect(),
                ..DictSpec::default()
            };
            ((*name).to_owned(), spec)
        })
        .collect();
    compile_dicts_rootless(&map).expect("inline-only dicts always compile")
}

/// A `TasksConfig` whose only setting is one field of `ty`.
fn one_field(name: &str, ty: Shape, values: &[&str]) -> TasksConfig {
    let entries: Vec<Value> = values
        .iter()
        .map(|value| Value::String((*value).to_owned()))
        .collect();
    let mut ty = ty;
    ty.entry_constraints_mut()
        .insert("enum", Value::Array(entries));
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(
        name.to_owned(),
        FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        },
    );
    tasks
}

/// The `enum` a field's `type` carries, as the literals it spells, wherever
/// the shape holds it.
fn enum_of(tasks: &TasksConfig, name: &str) -> Vec<FieldLiteral> {
    tasks.fields[name]
        .ty
        .ty()
        .enum_holder()
        .constraints()
        .enum_literals()
}

/// A canonical reference expands to each item's value, on a scalar and inside a
/// list, and the shape references the dictionary it came from.
#[test]
fn a_canonical_ref_expands_and_keeps_its_dictionary() {
    let cases: [(&str, Shape, &str, &str, &[&str]); 2] = [
        (
            "x-kind",
            Shape::atom(Atom::String),
            "@dicts.kinds",
            "kinds",
            &["bug", "chore"],
        ),
        (
            "x-machines",
            Shape::list(Shape::atom(Atom::String)),
            "@dicts.machines",
            "machines",
            &["db-1", "web-1"],
        ),
    ];
    for (name, ty, entry, dict_name, values) in cases {
        let mut tasks = one_field(name, ty, &[entry]);
        expand_dict_refs(&mut tasks, &dicts(&[(dict_name, values)])).unwrap();
        let expected: Vec<FieldLiteral> = values
            .iter()
            .map(|value| FieldLiteral::Str((*value).into()))
            .collect();
        assert_eq!(enum_of(&tasks, name), expected, "{name}");
        assert_eq!(tasks.fields[name].ty.ty().dicts(), [dict_name], "{name}");
    }
}

/// A literal beside a reference keeps its place, and the reference contributes
/// its values where it sits.
#[test]
fn a_literal_beside_a_ref_keeps_the_written_order() {
    let mut tasks = one_field(
        "x-kind",
        Shape::atom(Atom::String),
        &["zeta", "@dicts.kinds", "alpha"],
    );
    expand_dict_refs(&mut tasks, &dicts(&[("kinds", &["bug", "chore"])])).unwrap();
    assert_eq!(
        enum_of(&tasks, "x-kind"),
        [
            FieldLiteral::Str("zeta".into()),
            FieldLiteral::Str("bug".into()),
            FieldLiteral::Str("chore".into()),
            FieldLiteral::Str("alpha".into())
        ]
    );
}

/// Two references union their values in order, and a value the first one
/// contributes is not repeated.
#[test]
fn two_refs_union_their_values_and_drop_repeats() {
    let mut tasks = one_field(
        "x-kind",
        Shape::atom(Atom::String),
        &["@dicts.one", "@dicts.two"],
    );
    expand_dict_refs(
        &mut tasks,
        &dicts(&[("one", &["b", "a"]), ("two", &["a", "c"])]),
    )
    .unwrap();
    assert_eq!(
        enum_of(&tasks, "x-kind"),
        [
            FieldLiteral::Str("a".into()),
            FieldLiteral::Str("b".into()),
            FieldLiteral::Str("c".into())
        ]
    );
    assert_eq!(tasks.fields["x-kind"].ty.ty().dicts(), ["one", "two"]);
}

/// `[tasks.tags] allowed` takes the canonical spelling too.
#[test]
fn tags_allowed_accepts_a_canonical_ref() {
    let mut tasks = TasksConfig {
        tags: TagsConfig {
            allowed: vec!["@dicts.areas".to_owned(), "swept".to_owned()],
            ..TagsConfig::default()
        },
        ..TasksConfig::default()
    };
    expand_dict_refs(&mut tasks, &dicts(&[("areas", &["frontend", "backend"])])).unwrap();
    assert_eq!(tasks.tags.allowed, ["backend", "frontend", "swept"]);
}

/// The old `@<name>` spelling fails with the canonical spelling as the next
/// step, in a field and in the tag list alike.
#[test]
fn a_bare_ref_is_refused_with_the_canonical_spelling() {
    let mut tasks = one_field("x-kind", Shape::atom(Atom::String), &["@kinds"]);
    tasks.tags = TagsConfig {
        allowed: vec!["@areas".to_owned()],
        ..TagsConfig::default()
    };
    let err = expand_dict_refs(&mut tasks, &dicts(&[("kinds", &["bug"])])).unwrap_err();
    assert!(err.text.contains("tasks.tags.allowed: '@areas'"), "{err}");
    assert!(
        err.text.contains("tasks.fields.x-kind.type.enum: '@kinds'"),
        "{err}"
    );
    assert_eq!(
        err.parts[0].hint.as_deref(),
        Some("write `@dicts.areas`"),
        "{err:?}"
    );
    assert_eq!(
        err.parts[1].hint.as_deref(),
        Some("write `@dicts.kinds`"),
        "{err:?}"
    );
}

/// An unknown canonical reference lists the known dictionaries and names the
/// nearest one.
#[test]
fn an_unknown_canonical_ref_suggests_the_nearest_dictionary() {
    let mut tasks = one_field("x-kind", Shape::atom(Atom::String), &["@dicts.kind"]);
    let err = expand_dict_refs(&mut tasks, &dicts(&[("kinds", &["bug"])])).unwrap_err();
    assert!(
        err.text
            .contains("tasks.fields.x-kind.type.enum: unknown dict: 'kind'"),
        "{err}"
    );
    assert_eq!(
        err.unknown,
        Some(Unknown::among(
            "kind",
            ["kinds", "mindtape-dev-verbs", "mindtape-verbs"]
        )),
        "the known dictionaries must be listed, nearest first"
    );
}

/// A union's own `enum`, which constrains the whole value, expands like the
/// enum of a scalar. The union keeps the reference.
#[test]
fn a_union_own_enum_ref_expands() {
    let mut ty = Shape::union(
        vec![Shape::atom(Atom::String), Shape::record(BTreeMap::new())],
        UnionKind::OneOf,
    );
    ty.constraints_mut()
        .insert("enum", serde_json::json!(["@dicts.kinds"]));
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(
        "x-kind".to_owned(),
        FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        },
    );
    expand_dict_refs(&mut tasks, &dicts(&[("kinds", &["bug", "chore"])])).unwrap();
    let ty = tasks.fields["x-kind"].ty.ty();
    assert_eq!(
        ty.constraints().enum_literals(),
        [
            FieldLiteral::Str("bug".into()),
            FieldLiteral::Str("chore".into())
        ]
    );
    assert_eq!(ty.dicts(), ["kinds"]);
}

/// A dictionary's items expand to their `value`, never to a property.
#[test]
fn an_item_expands_to_its_value() {
    let dir = crate::test_support::tempdir_with_files(&[(
        "kinds.toml",
        "[[items]]\nvalue = \"bug\"\nlabel = \"Bug\"\n\n\
         [[items]]\nvalue = \"chore\"\nlabel = \"Chore\"\n",
    )]);
    let mut specs = BTreeMap::new();
    specs.insert(
        "kinds".to_owned(),
        DictSpec {
            path: Some("kinds.toml".to_owned()),
            ..DictSpec::default()
        },
    );
    let dicts = crate::config::compile_dicts(&specs, dir.path()).unwrap();
    let mut tasks = one_field("x-kind", Shape::atom(Atom::String), &["@dicts.kinds"]);
    expand_dict_refs(&mut tasks, &dicts).unwrap();
    assert_eq!(
        enum_of(&tasks, "x-kind"),
        [
            FieldLiteral::Str("bug".into()),
            FieldLiteral::Str("chore".into())
        ]
    );
}

/// `literal_value` turns each literal into the JSON entry a shape writes, and a
/// list and a record recurse.
#[test]
fn a_literal_writes_as_the_json_it_spells() {
    assert_eq!(
        literal_value(&FieldLiteral::Str("ad".into())),
        Value::String("ad".into())
    );
    assert_eq!(literal_value(&FieldLiteral::Int(3)), Value::from(3));
    assert_eq!(literal_value(&FieldLiteral::Float(1.5)), Value::from(1.5));
    assert_eq!(literal_value(&FieldLiteral::Bool(true)), Value::Bool(true));
    assert_eq!(
        literal_value(&FieldLiteral::List(vec![
            FieldLiteral::Int(1),
            FieldLiteral::Str("two".into())
        ])),
        serde_json::json!([1, "two"])
    );
    assert_eq!(
        literal_value(&FieldLiteral::Record(BTreeMap::from([(
            "impact".to_owned(),
            FieldLiteral::Int(3)
        )]))),
        serde_json::json!({ "impact": 3 })
    );
}
