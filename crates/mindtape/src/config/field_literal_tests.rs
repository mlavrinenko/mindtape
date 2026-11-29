#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use typst_harvest::HVal;

use super::FieldLiteral;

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

/// Only a string entry can reference a dictionary, and only when it starts
/// with the sigil.
#[test]
fn only_a_string_entry_names_a_dict() {
    assert_eq!(
        FieldLiteral::Str("@kinds".to_owned()).dict_ref(),
        Some("kinds")
    );
    assert_eq!(FieldLiteral::Str("alpha".to_owned()).dict_ref(), None);
    assert_eq!(FieldLiteral::Int(3).dict_ref(), None);
    assert_eq!(FieldLiteral::Float(1.5).dict_ref(), None);
    assert_eq!(FieldLiteral::Bool(true).dict_ref(), None);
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
