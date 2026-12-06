#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::FieldLiteral;
use crate::config::dict_ref::DictRef;

/// A list of `1` and `two`, the shape a list field's example holds.
fn list() -> FieldLiteral {
    FieldLiteral::List(vec![
        FieldLiteral::Int(1),
        FieldLiteral::Str("two".to_owned()),
    ])
}

/// A record of `impact = 3` and `confidence = 0.9`, the shape a record field's
/// example holds.
fn record() -> FieldLiteral {
    FieldLiteral::Record(BTreeMap::from([
        ("impact".to_owned(), FieldLiteral::Int(3)),
        ("confidence".to_owned(), FieldLiteral::Float(0.9)),
    ]))
}

/// Every variant reads back as the value it denotes, so a `values` entry and a
/// task field meet as one `HVal`. A list and a record recurse.
#[test]
fn a_literal_reads_as_the_value_it_denotes() {
    let cases: [(FieldLiteral, HVal); 6] = [
        (
            FieldLiteral::Str("alpha".to_owned()),
            HVal::Str("alpha".into()),
        ),
        (FieldLiteral::Int(3), HVal::Int(3)),
        (FieldLiteral::Float(1.5), HVal::Float(1.5)),
        (FieldLiteral::Bool(true), HVal::Bool(true)),
        (
            list(),
            HVal::Array(vec![HVal::Int(1), HVal::Str("two".into())]),
        ),
        (
            record(),
            HVal::Dict(BTreeMap::from([
                ("impact".to_owned(), HVal::Int(3)),
                ("confidence".to_owned(), HVal::Float(0.9)),
            ])),
        ),
    ];
    for (literal, want) in cases {
        assert_eq!(literal.to_hval(), want, "{literal:?}");
    }
}

/// A message shows an entry the way the config wrote it: text bare, a number
/// canonically, a bool as `true` or `false`, a list in brackets and a record in
/// braces.
#[test]
fn a_literal_displays_as_the_config_wrote_it() {
    let cases: [(FieldLiteral, &str); 7] = [
        (FieldLiteral::Str("three".to_owned()), "three"),
        (FieldLiteral::Int(3), "3"),
        (FieldLiteral::Float(3.0), "3"),
        (FieldLiteral::Float(1.5), "1.5"),
        (FieldLiteral::Bool(false), "false"),
        (list(), "[1, two]"),
        (record(), "{confidence = 0.9, impact = 3}"),
    ];
    for (literal, want) in cases {
        assert_eq!(literal.to_string(), want, "{literal:?}");
    }
}

/// Only a string entry can reference a dictionary, and it reads the namespaced
/// spelling or the old bare one.
#[test]
fn only_a_string_entry_names_a_dict() {
    assert_eq!(
        FieldLiteral::Str("@dicts.kinds".to_owned()).dict_ref(),
        DictRef::Dict("kinds")
    );
    assert_eq!(
        FieldLiteral::Str("@kinds".to_owned()).dict_ref(),
        DictRef::Bare("kinds")
    );
    assert_eq!(
        FieldLiteral::Str("alpha".to_owned()).dict_ref(),
        DictRef::Value
    );
    assert_eq!(FieldLiteral::Int(3).dict_ref(), DictRef::Value);
    assert_eq!(FieldLiteral::Float(1.5).dict_ref(), DictRef::Value);
    assert_eq!(FieldLiteral::Bool(true).dict_ref(), DictRef::Value);
    assert_eq!(
        FieldLiteral::List(vec![FieldLiteral::Str("@dicts.kinds".to_owned())]).dict_ref(),
        DictRef::Value
    );
    assert_eq!(record().dict_ref(), DictRef::Value);
}

/// The schema offers the three scalars a config can write, and the two
/// containers, each of which holds another literal.
#[test]
fn the_schema_offers_a_scalar_a_list_and_a_record() {
    let schema = serde_json::to_value(schemars::schema_for!(FieldLiteral)).unwrap();
    assert_eq!(
        schema["oneOf"],
        serde_json::json!([
            { "type": "string" },
            { "type": "number" },
            { "type": "boolean" },
            {
                "type": "array",
                "items": { "$ref": "#/$defs/FieldLiteral" }
            },
            {
                "type": "object",
                "additionalProperties": { "$ref": "#/$defs/FieldLiteral" }
            }
        ])
    );
}

/// The literal `document`'s `x` holds, read as a config reads it.
fn read(document: &str) -> Result<FieldLiteral, String> {
    let value: toml::Value = toml::from_str(document).unwrap();
    value
        .get("x")
        .unwrap()
        .clone()
        .try_into::<FieldLiteral>()
        .map_err(|error: toml::de::Error| error.to_string())
}

/// Every literal a config writes reads back as its variant, a list and a record
/// included.
#[test]
fn a_literal_reads_from_the_config() {
    let cases = [
        ("x = \"alpha\"", FieldLiteral::Str("alpha".to_owned())),
        ("x = 3", FieldLiteral::Int(3)),
        ("x = 1.5", FieldLiteral::Float(1.5)),
        ("x = true", FieldLiteral::Bool(true)),
        ("x = [1, \"two\"]", list()),
        ("x = { impact = 3, confidence = 0.9 }", record()),
    ];
    for (document, want) in cases {
        assert_eq!(read(document), Ok(want), "{document}");
    }
}

/// A list and a record read their entries the same way, so a nested record and
/// a date inside a list reach the value a task field holds.
#[test]
fn a_nested_literal_reads_recursively() {
    assert_eq!(
        read("x = [{ impact = 3 }, { impact = 6 }]"),
        Ok(FieldLiteral::List(vec![
            FieldLiteral::Record(BTreeMap::from([(
                "impact".to_owned(),
                FieldLiteral::Int(3)
            )])),
            FieldLiteral::Record(BTreeMap::from([(
                "impact".to_owned(),
                FieldLiteral::Int(6)
            )])),
        ]))
    );
    assert_eq!(
        read("x = [2026-12-01]"),
        Ok(FieldLiteral::List(vec![FieldLiteral::Str(
            "2026-12-01".to_owned()
        )]))
    );
}

/// A TOML date reads as the text it spells, which a `date` field parses.
#[test]
fn a_datetime_reads_as_its_text() {
    let value = toml::Value::Datetime("2026-12-01".parse().unwrap());
    assert_eq!(
        FieldLiteral::try_from(value),
        Ok(FieldLiteral::Str("2026-12-01".to_owned()))
    );
}
