#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use serde_json::json;
use typst_harvest::HVal;

use super::{canonical_text, descriptors, literal_of};
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::{Atom, Shape};
use crate::config::{Config, parse_config};
use crate::model::Task;
use crate::test_support::{defaulted_field, typed_field, union_of, valued_field};

/// `ty` with an `enum` of `values`, on the shape that holds one entry.
fn enum_type(mut ty: Shape, values: &[FieldLiteral]) -> crate::config::DeclaredType {
    let entries = serde_json::to_value(values).unwrap();
    ty.entry_constraints_mut().insert("enum", entries);
    ty.into()
}

fn atom(atom: Atom) -> Shape {
    Shape::atom(atom)
}

fn list(atom: Atom) -> Shape {
    Shape::list(Shape::atom(atom))
}

/// A config whose only setting is one `[tasks.fields.x-machine]` entry.
pub(super) fn config(field: FieldConfig) -> Config {
    let mut config = Config::default();
    config.tasks.fields.insert("x-machine".to_owned(), field);
    config
}

/// The `x-machine` descriptor of `config`.
pub(super) fn machine(config: &Config) -> super::Descriptor<'_> {
    descriptors(config)
        .into_iter()
        .find(|field| field.name == "x-machine")
        .unwrap()
}

/// The breaches `value` draws at `x-machine` on a task holding it.
pub(super) fn breaches(field: &super::Descriptor<'_>, value: &HVal) -> Vec<super::Breach> {
    let mut task = Task::default();
    task.extras.insert("x-machine".to_owned(), value.clone());
    field.breaches(&task, value)
}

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

/// Every wrong-typed atom, as `(type, value, message, hint)`.
#[test]
fn a_wrong_typed_atom_names_the_type_and_its_source() {
    let cases: [(Shape, HVal, &str, &str); 2] = [
        (
            atom(Atom::Number),
            HVal::Str("three".into()),
            "takes a number, got \"three\"",
            "[tasks.fields.x-machine] declares `type = \"number\"`",
        ),
        (
            atom(Atom::Int),
            HVal::Str("x".into()),
            "takes an integer, got \"x\"",
            "[tasks.fields.x-machine] declares `type = \"integer\"`",
        ),
    ];
    for (ty, value, message, hint) in cases {
        let field = FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        };
        let drawn = breaches(&machine(&config(field)), &value);
        assert_eq!(drawn.len(), 1, "{value:?}");
        assert_eq!(drawn.first().unwrap().problem.text, message, "{value:?}");
        assert_eq!(
            drawn.first().unwrap().problem.hint.as_deref(),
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
    let problem = &drawn.first().unwrap().problem;
    assert_eq!(problem.text, "takes a string, got 3");
    assert_eq!(
        problem.hint.as_deref(),
        Some("[tasks.fields.x-machine] declares no `type`, so it defaults to \"string\"")
    );
}

#[test]
fn a_list_field_names_a_list_of_its_element() {
    let field = typed_field(list(Atom::Number));
    let drawn = breaches(&machine(&config(field)), &HVal::Str("3".into()));
    assert_eq!(
        drawn.first().unwrap().problem.text,
        "takes a list of numbers, got \"3\""
    );
    assert_eq!(
        drawn.first().unwrap().problem.hint.as_deref(),
        Some("[tasks.fields.x-machine] declares `type = { type = \"array\", items = \"number\" }`")
    );
}

/// A record describes its fields. An empty one leaves the braces bare.
#[test]
fn a_record_field_names_a_record() {
    for (fields, spelled) in [
        (BTreeMap::new(), "{ type = \"object\" }"),
        (
            BTreeMap::from([("impact".to_owned(), Shape::atom(Atom::Number))]),
            "{ type = \"object\", properties = { impact = \"number\" } }",
        ),
    ] {
        let field = typed_field(Shape::record(fields));
        let want = crate::problem::Problem::new("takes a record, got \"x\"").hint(format!(
            "[tasks.fields.x-machine] declares `type = {spelled}`"
        ));
        assert_eq!(
            breaches(&machine(&config(field)), &HVal::Str("x".into())),
            [super::Breach::new(want)]
        );
    }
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
    assert_eq!(drawn.first().unwrap().problem.text, "takes a string, got 3");
    assert_eq!(drawn.first().unwrap().problem.hint, None);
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
        parse_config("[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\nnoun = \"machine\"\n")
            .unwrap();
    let drawn = breaches(&machine(&config), &HVal::Str("beta".into()));
    assert_eq!(
        drawn.first().unwrap().problem.text,
        "`beta` is not an allowed machine"
    );
}

/// A refusal points at the nearest allowed value, the way a bad tag's does.
#[test]
fn a_refusal_points_at_the_nearest() {
    let field = valued_field(atom(Atom::String), &["alpha", "beta"]);
    let drawn = breaches(&machine(&config(field)), &HVal::Str("alpa".into()));
    assert_eq!(drawn.len(), 1);
    let unknown = drawn.first().unwrap().problem.unknown.clone().unwrap();
    assert_eq!(unknown.nearest.as_deref(), Some("alpha"));
    assert_eq!(unknown.names, ["alpha", "beta"]);
}

/// A far miss still lists the values, with no nearest one.
#[test]
fn a_far_miss_lists_the_values_without_a_nearest() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\", \"beta\"] }\n",
    )
    .unwrap();
    let drawn = breaches(&machine(&config), &HVal::Str("zzz".into()));
    let unknown = drawn.first().unwrap().problem.unknown.clone().unwrap();
    assert_eq!(unknown.nearest, None);
    assert_eq!(unknown.names, ["alpha", "beta"]);
}

#[test]
fn a_field_without_values_carries_no_hint() {
    assert!(!machine(&config(FieldConfig::default())).hint);
}

/// A parsed entry and a built one read the same noun, so a fixture that skips
/// the key says what a config file says.
#[test]
fn a_parsed_entry_and_a_built_one_read_the_same_noun() {
    let parsed = parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n",
    )
    .unwrap();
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
        ty: atom(Atom::Number).into(),
        ..FieldConfig::default()
    };
    assert!(breaches(&machine(&config(field)), &HVal::Null).is_empty());
}

/// A string entry reads as the field's type, the one normalization, so a
/// `number` field's `"3.0"` and a `date` field's `"2026-1-1"` meet the values a
/// task holds. A list descends to its element type.
#[test]
fn canonical_text_reads_an_entry_as_the_field_s_type() {
    let cases: [(Shape, FieldLiteral, Option<&str>); 10] = [
        (
            atom(Atom::Number),
            FieldLiteral::Str("3.0".into()),
            Some("3"),
        ),
        (atom(Atom::Number), FieldLiteral::Int(3), Some("3")),
        (atom(Atom::Number), FieldLiteral::Float(3.0), Some("3")),
        (
            atom(Atom::Date),
            FieldLiteral::Str("2026-1-1".into()),
            Some("2026-01-01"),
        ),
        (atom(Atom::Bool), FieldLiteral::Bool(true), Some("true")),
        (
            atom(Atom::String),
            FieldLiteral::Str("alpha".into()),
            Some("alpha"),
        ),
        (list(Atom::Number), FieldLiteral::Str("3".into()), Some("3")),
        (atom(Atom::Number), FieldLiteral::Str("three".into()), None),
        (
            Shape::record(BTreeMap::new()),
            FieldLiteral::Str("a".into()),
            None,
        ),
        (atom(Atom::String), FieldLiteral::Int(3), None),
    ];
    for (ty, literal, want) in cases {
        assert_eq!(
            canonical_text(&ty, &literal).as_deref(),
            want,
            "{ty:?} {literal:?}"
        );
    }
}

/// `values` holds on every scalar, not only on a string. A `number`, an `int`,
/// a `bool` and a `date` each compare their own literal.
#[test]
fn values_are_enforced_on_every_scalar_type() {
    let cases: [(Shape, FieldLiteral, HVal, HVal, &str); 4] = [
        (
            atom(Atom::Number),
            FieldLiteral::Int(3),
            HVal::Int(3),
            HVal::Int(9),
            "`9` is not an allowed value",
        ),
        (
            atom(Atom::Int),
            FieldLiteral::Str("3".into()),
            HVal::Int(3),
            HVal::Int(9),
            "`9` is not an allowed value",
        ),
        (
            atom(Atom::Bool),
            FieldLiteral::Bool(true),
            HVal::Bool(true),
            HVal::Bool(false),
            "`false` is not an allowed value",
        ),
        (
            atom(Atom::Date),
            FieldLiteral::Str("2026-1-1".into()),
            HVal::Date("2026-01-01".into()),
            HVal::Date("2026-02-02".into()),
            "`2026-02-02` is not an allowed value",
        ),
    ];
    for (ty, literal, allowed, refused, want) in cases {
        let field = FieldConfig {
            ty: enum_type(ty.clone(), std::slice::from_ref(&literal)),
            ..FieldConfig::default()
        };
        let built = config(field);
        let described = machine(&built);
        assert!(
            breaches(&described, &allowed).is_empty(),
            "{ty:?} must accept {allowed:?}"
        );
        let drawn = breaches(&described, &refused);
        assert_eq!(drawn.len(), 1, "{ty:?} must refuse {refused:?}");
        assert_eq!(drawn.first().unwrap().problem.text, want, "{ty:?}");
    }
}

/// A `date` field reads a `datetime` and the `YYYY-MM-DD` text the cache writes
/// it back as the same value, so a cold load and a warm one agree.
#[test]
fn a_date_field_reads_a_datetime_and_its_cached_text_alike() {
    let field = FieldConfig {
        ty: enum_type(atom(Atom::Date), &[FieldLiteral::Str("2026-1-1".into())]),
        ..FieldConfig::default()
    };
    let built = config(field);
    let described = machine(&built);
    for value in [
        HVal::Date("2026-01-01".into()),
        HVal::Str("2026-01-01".into()),
    ] {
        assert!(breaches(&described, &value).is_empty(), "{value:?}");
    }
    for value in [
        HVal::Date("2026-02-02".into()),
        HVal::Str("2026-02-02".into()),
    ] {
        assert_eq!(breaches(&described, &value).len(), 1, "{value:?}");
    }
}

/// A `["number"]` list reports its own type, and its distinct check compares
/// canonical text, so `(3, 3.0)` is one entry twice.
#[test]
fn a_number_list_compares_canonically() {
    let field = FieldConfig {
        ty: enum_type(
            list(Atom::Number),
            &[FieldLiteral::Int(3), FieldLiteral::Int(4)],
        ),
        ..FieldConfig::default()
    };
    let built = config(field);
    let described = machine(&built);
    assert!(breaches(&described, &HVal::Array(vec![HVal::Int(3), HVal::Int(4)])).is_empty());
    let twice = breaches(
        &described,
        &HVal::Array(vec![HVal::Int(3), HVal::Float(3.0)]),
    );
    assert_eq!(twice.len(), 1);
    assert_eq!(twice.first().unwrap().problem.text, "`3` is listed twice");
    let outside = breaches(&described, &HVal::Array(vec![HVal::Int(3), HVal::Int(5)]));
    assert_eq!(outside.len(), 1);
    assert_eq!(
        outside.first().unwrap().problem.text,
        "`5` is not an allowed value"
    );
}

/// A `["number"]` list holding text draws the type refusal, which states the
/// list rather than a list of strings.
#[test]
fn a_number_list_refuses_text_by_its_own_type() {
    let field = FieldConfig {
        ty: enum_type(list(Atom::Number), &[FieldLiteral::Int(3)]),
        ..FieldConfig::default()
    };
    let drawn = breaches(
        &machine(&config(field)),
        &HVal::Array(vec![HVal::Str("3".into())]),
    );
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn.first().unwrap().problem.text,
        "takes a list of numbers, got (\"3\",)"
    );
}

/// An empty record describes as `{ type = "object" }`, not `{  }`.
#[test]
fn an_empty_record_describes_without_a_double_space() {
    assert_eq!(
        Shape::record(BTreeMap::new()).describe(),
        "{ type = \"object\" }"
    );
    assert_eq!(
        Shape::record(BTreeMap::from([("x".to_owned(), atom(Atom::Number))])).describe(),
        "{ type = \"object\", properties = { x = \"number\" } }"
    );
}

/// A list of a union or of a record spells itself, not an atom it has none
/// of.
#[test]
fn a_list_of_a_union_or_a_record_is_named_by_its_spelling() {
    assert_eq!(
        Shape::list(union_of(Atom::String, Atom::Int)).named(),
        "a list of { type = [\"string\", \"integer\"] }"
    );
    assert_eq!(
        Shape::list(Shape::record(BTreeMap::new())).named(),
        "a list of { type = \"object\" }"
    );
}

/// A nullable union spells the `null` it also takes.
#[test]
fn a_nullable_union_is_named_with_its_null() {
    let nullable = Shape::from_schema(&json!({"type": ["string", "null"]})).unwrap();
    assert_eq!(nullable.named(), "a string or null");
}
