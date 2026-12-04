#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use typst_harvest::HVal;

use super::FieldLiteral;
use crate::config::dict_ref::DictRef;

/// Every variant reads back as the value it denotes, so a `values` entry and a
/// task field meet as one `HVal`.
#[test]
fn a_literal_reads_as_the_value_it_denotes() {
    let cases: [(FieldLiteral, HVal); 4] = [
        (
            FieldLiteral::Str("alpha".to_owned()),
            HVal::Str("alpha".into()),
        ),
        (FieldLiteral::Int(3), HVal::Int(3)),
        (FieldLiteral::Float(1.5), HVal::Float(1.5)),
        (FieldLiteral::Bool(true), HVal::Bool(true)),
    ];
    for (literal, want) in cases {
        assert_eq!(literal.to_hval(), want, "{literal:?}");
    }
}

/// A message shows an entry the way the config wrote it: text bare, a number
/// canonically, a bool as `true` or `false`.
#[test]
fn a_literal_displays_as_the_config_wrote_it() {
    let cases: [(FieldLiteral, &str); 5] = [
        (FieldLiteral::Str("three".to_owned()), "three"),
        (FieldLiteral::Int(3), "3"),
        (FieldLiteral::Float(3.0), "3"),
        (FieldLiteral::Float(1.5), "1.5"),
        (FieldLiteral::Bool(false), "false"),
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
}

/// The schema offers the three literals a config can write, and no fourth.
#[test]
fn the_schema_offers_a_string_a_number_and_a_boolean() {
    let schema = serde_json::to_value(schemars::schema_for!(FieldLiteral)).unwrap();
    assert_eq!(
        schema["oneOf"],
        serde_json::json!([
            { "type": "string" },
            { "type": "number" },
            { "type": "boolean" }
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

/// Every literal a config writes reads back as its variant.
#[test]
fn a_literal_reads_from_the_config() {
    let cases = [
        ("x = \"alpha\"", FieldLiteral::Str("alpha".to_owned())),
        ("x = 3", FieldLiteral::Int(3)),
        ("x = 1.5", FieldLiteral::Float(1.5)),
        ("x = true", FieldLiteral::Bool(true)),
    ];
    for (document, want) in cases {
        assert_eq!(read(document), Ok(want), "{document}");
    }
}

/// A value that is no literal is a user mistake, and the refusal is a sentence
/// rather than a serde variant name.
#[test]
fn a_value_that_is_no_literal_draws_a_sentence() {
    let cases = [
        ("x = { effect = \"helps\" }", "a record is not a literal"),
        ("x = [\"alpha\"]", "a list is not a literal"),
    ];
    for (document, want) in cases {
        let error = read(document).unwrap_err();
        assert!(error.contains(want), "{document}: {error}");
        assert!(!error.contains("untagged enum"), "{document}: {error}");
    }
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
