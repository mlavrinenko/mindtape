#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::descriptors;
use crate::config::tasks::{FieldConfig, FieldExample};
use crate::config::value_type::{ValueAtom, ValueType};
use crate::config::{Config, parse_config};
use crate::model::Task;

fn atom(atom: ValueAtom) -> ValueType {
    ValueType::Atom(atom)
}

fn list(atom: ValueAtom) -> ValueType {
    ValueType::List(Box::new(ValueType::Atom(atom)))
}

/// A config whose only setting is one `[tasks.fields.x-machine]` entry.
fn config(field: FieldConfig) -> Config {
    let mut config = Config::default();
    config.tasks.fields.insert("x-machine".to_owned(), field);
    config
}

/// The `x-machine` descriptor of `config`.
fn machine(config: &Config) -> super::Descriptor<'_> {
    descriptors(config)
        .into_iter()
        .find(|field| field.name == "x-machine")
        .unwrap()
}

/// A field whose only setting is its type.
fn typed(ty: ValueType) -> FieldConfig {
    FieldConfig {
        ty: ty.into(),
        ..FieldConfig::default()
    }
}

/// A field whose only setting is a `default` of `text`, read as `ty`.
fn with_default(ty: ValueType, text: &str) -> FieldConfig {
    FieldConfig {
        ty: ty.into(),
        default: Some(text.to_owned()),
        ..FieldConfig::default()
    }
}

/// The breaches `value` draws at `x-machine` on a task holding it.
fn breaches(field: &super::Descriptor<'_>, value: &HVal) -> Vec<crate::problem::Problem> {
    let mut task = Task::default();
    task.extras.insert("x-machine".to_owned(), value.clone());
    field.breaches(&task, value)
}

#[test]
fn a_default_renders_by_the_declared_type() {
    let cases: [(ValueType, &str, &str); 5] = [
        (atom(ValueAtom::String), "alpha", "\"alpha\""),
        (atom(ValueAtom::Number), "3", "3"),
        (atom(ValueAtom::Bool), "true", "true"),
        (atom(ValueAtom::Date), "2026-1-1", "on(2026, 1, 1)"),
        (list(ValueAtom::String), "alpha", "\"alpha\""),
    ];
    for (ty, text, want) in cases {
        let field = with_default(ty, text);
        assert_eq!(machine(&config(field)).default.as_deref(), Some(want));
    }
}

#[test]
fn an_example_renders_by_the_declared_type() {
    let one = FieldConfig {
        ty: atom(ValueAtom::Number).into(),
        example: Some(FieldExample::One("3".to_owned())),
        ..FieldConfig::default()
    };
    assert_eq!(machine(&config(one)).example.as_deref(), Some("3"));
    let many = FieldConfig {
        ty: list(ValueAtom::Number).into(),
        example: Some(FieldExample::Many(vec!["1".to_owned(), "2".to_owned()])),
        ..FieldConfig::default()
    };
    assert_eq!(machine(&config(many)).example.as_deref(), Some("(1, 2, )"));
}

#[test]
fn text_the_type_cannot_read_stays_quoted() {
    let cases: [(ValueType, &str, &str); 2] = [
        (atom(ValueAtom::Number), "three", "\"three\""),
        (ValueType::Record(BTreeMap::new()), "x", "\"x\""),
    ];
    for (ty, text, want) in cases {
        let shown = machine(&config(with_default(ty, text))).default.clone();
        assert_eq!(shown.as_deref(), Some(want), "{text}");
    }
}

/// Every wrong-typed atom, as `(type, value, message, hint)`.
#[test]
fn a_wrong_typed_atom_names_the_type_and_its_source() {
    let cases: [(ValueType, HVal, &str, &str); 2] = [
        (
            atom(ValueAtom::Number),
            HVal::Str("three".into()),
            "takes a number, got \"three\"",
            "[tasks.fields.x-machine] declares `type = \"number\"`",
        ),
        (
            atom(ValueAtom::Int),
            HVal::Str("x".into()),
            "takes an int, got \"x\"",
            "[tasks.fields.x-machine] declares `type = \"int\"`",
        ),
    ];
    for (ty, value, message, hint) in cases {
        let field = FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        };
        let drawn = breaches(&machine(&config(field)), &value);
        assert_eq!(drawn.len(), 1, "{value:?}");
        assert_eq!(drawn.first().unwrap().text, message, "{value:?}");
        assert_eq!(
            drawn.first().unwrap().hint.as_deref(),
            Some(hint),
            "{value:?}"
        );
    }
}

/// A field with no `type` key says so, so a project that wrote a number learns
/// why the field takes a string.
#[test]
fn a_field_with_no_type_key_says_the_default_applies() {
    let drawn = breaches(&machine(&config(FieldConfig::default())), &HVal::Int(3));
    assert_eq!(drawn.len(), 1);
    let problem = drawn.first().unwrap();
    assert_eq!(problem.text, "takes a string, got 3");
    assert_eq!(
        problem.hint.as_deref(),
        Some("[tasks.fields.x-machine] declares no `type`, so it defaults to \"string\"")
    );
}

#[test]
fn a_list_field_names_a_list_of_its_element() {
    let field = typed(list(ValueAtom::Number));
    let drawn = breaches(&machine(&config(field)), &HVal::Str("3".into()));
    assert_eq!(
        drawn.first().unwrap().text,
        "takes a list of numbers, got \"3\""
    );
    assert_eq!(
        drawn.first().unwrap().hint.as_deref(),
        Some("[tasks.fields.x-machine] declares `type = [\"number\"]`")
    );
}

#[test]
fn a_record_field_names_a_record() {
    let field = typed(ValueType::Record(BTreeMap::new()));
    let want = crate::problem::Problem::new("takes a record, got \"x\"")
        .hint("[tasks.fields.x-machine] declares `type = {  }`");
    assert_eq!(
        breaches(&machine(&config(field)), &HVal::Str("x".into())),
        [want]
    );
}

/// `assignee` and `tags` have no `type` key. Their refusal specifies the type
/// alone.
#[test]
fn a_core_field_refusal_carries_no_type_hint() {
    let config = parse_config("[tasks.assignee]\nallowed = [\"ada\"]\n").unwrap();
    let assignee = descriptors(&config)
        .into_iter()
        .find(|field| field.name == "assignee")
        .unwrap();
    let task = Task {
        assignee: Some("grace".to_owned()),
        ..Task::default()
    };
    let drawn = assignee.breaches(&task, &HVal::Int(3));
    assert_eq!(drawn.first().unwrap().text, "takes a string, got 3");
    assert_eq!(drawn.first().unwrap().hint, None);
}

/// A date the type cannot read never reaches [`super::date_literal`] through
/// [`super::literal`]. This test holds its fallback.
#[test]
fn a_date_that_names_no_day_stays_quoted() {
    assert_eq!(super::date_literal("soon"), "\"soon\"");
}

/// A refusal uses the noun the field declares, so `x-machine` and `kind`
/// give different sentences.
#[test]
fn a_refusal_uses_the_noun_the_field_declares() {
    let config =
        parse_config("[tasks.fields.x-machine]\nvalues = [\"alpha\"]\nnoun = \"machine\"\n")
            .unwrap();
    let drawn = breaches(&machine(&config), &HVal::Str("beta".into()));
    assert_eq!(
        drawn.first().unwrap().text,
        "`beta` is not an allowed machine"
    );
}

/// A refusal points at the nearest allowed value, the way a bad tag's does.
#[test]
fn a_refusal_points_at_the_nearest() {
    let field = FieldConfig {
        values: vec!["alpha".to_owned(), "beta".to_owned()],
        ..FieldConfig::default()
    };
    let drawn = breaches(&machine(&config(field)), &HVal::Str("alpa".into()));
    assert_eq!(drawn.len(), 1);
    let unknown = drawn.first().unwrap().unknown.clone().unwrap();
    assert_eq!(unknown.nearest.as_deref(), Some("alpha"));
    assert_eq!(unknown.names, ["alpha", "beta"]);
}

/// A far miss still lists the values, with no nearest one.
#[test]
fn a_far_miss_lists_the_values_without_a_nearest() {
    let config =
        parse_config("[tasks.fields.x-machine]\nvalues = [\"alpha\", \"beta\"]\n").unwrap();
    let drawn = breaches(&machine(&config), &HVal::Str("zzz".into()));
    let unknown = drawn.first().unwrap().unknown.clone().unwrap();
    assert_eq!(unknown.nearest, None);
    assert_eq!(unknown.names, ["alpha", "beta"]);
}

/// A field with no allowed values has nothing to be near.
#[test]
fn a_field_without_values_carries_no_hint() {
    assert!(!machine(&config(FieldConfig::default())).hint);
}

/// A parsed entry and a built one read the same noun, so a fixture that skips
/// the key says what a config file says.
#[test]
fn a_parsed_entry_and_a_built_one_read_the_same_noun() {
    let parsed = parse_config("[tasks.fields.x-machine]\nvalues = [\"alpha\"]\n").unwrap();
    assert_eq!(machine(&parsed).noun, "value");
    assert_eq!(FieldConfig::default().noun, "value");
}

/// `assignee` and `tags` keep their own nouns and their own hint, whatever
/// `[tasks.fields]` does.
#[test]
fn a_core_field_keeps_its_own_noun_and_hint() {
    let config =
        parse_config("[tasks.assignee]\nallowed = [\"ada\"]\n\n[tasks.tags]\nallowed = [\"mt\"]\n")
            .unwrap();
    let drawn = descriptors(&config);
    let assignee = drawn.iter().find(|field| field.name == "assignee").unwrap();
    let tags = drawn.iter().find(|field| field.name == "tags").unwrap();
    assert_eq!((assignee.noun, assignee.hint), ("assignee", false));
    assert_eq!((tags.noun, tags.hint), ("tag", true));
}

#[test]
fn a_null_value_draws_no_breach() {
    let field = FieldConfig {
        ty: atom(ValueAtom::Number).into(),
        ..FieldConfig::default()
    };
    assert!(breaches(&machine(&config(field)), &HVal::Null).is_empty());
}
