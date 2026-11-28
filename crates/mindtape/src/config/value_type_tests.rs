#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use super::{DeclaredType, ValueAtom, ValueType};

/// The atom type `atom` spells.
fn scalar(atom: ValueAtom) -> ValueType {
    ValueType::Atom(atom)
}

/// The one-element list type `[atom]`.
fn of(atom: ValueAtom) -> ValueType {
    ValueType::List(Box::new(ValueType::Atom(atom)))
}

#[test]
fn an_atom_is_its_own_entry_type() {
    let ty = scalar(ValueAtom::Number);
    assert_eq!(ty.entry_type(), Some(&ty));
}

#[test]
fn a_list_s_entry_type_is_its_element() {
    let ty = of(ValueAtom::String);
    assert_eq!(ty.entry_type(), Some(&scalar(ValueAtom::String)));
}

#[test]
fn a_record_has_no_entry_type() {
    let ty = ValueType::Record(std::collections::BTreeMap::from([(
        "x".to_owned(),
        scalar(ValueAtom::Number),
    )]));
    assert_eq!(ty.entry_type(), None);
}

#[test]
fn text_reads_as_each_atom() {
    let cases: [(ValueAtom, &str, Option<HVal>); 8] = [
        (
            ValueAtom::String,
            "alpha",
            Some(HVal::Str("alpha".to_owned())),
        ),
        (
            ValueAtom::Path,
            "src/a.rs",
            Some(HVal::Str("src/a.rs".to_owned())),
        ),
        (ValueAtom::Int, "3", Some(HVal::Int(3))),
        (ValueAtom::Int, "3.5", None),
        (ValueAtom::Number, "3.5", Some(HVal::Float(3.5))),
        (ValueAtom::Bool, "true", Some(HVal::Bool(true))),
        (ValueAtom::Bool, "yes", None),
        (
            ValueAtom::Date,
            "2026-1-1",
            Some(HVal::Date("2026-01-01".to_owned())),
        ),
    ];
    for (atom, text, want) in cases {
        assert_eq!(scalar(atom).parse_text(text), want, "{atom:?} {text}");
    }
}

#[test]
fn a_date_that_names_no_day_does_not_parse() {
    assert_eq!(scalar(ValueAtom::Date).parse_text("soon"), None);
}

#[test]
fn a_list_and_a_record_take_no_text_entry() {
    assert_eq!(of(ValueAtom::String).parse_text("alpha"), None);
    let record = ValueType::Record(std::collections::BTreeMap::new());
    assert_eq!(record.parse_text("alpha"), None);
}

/// A field with no `type` key reads `string`, and says it declared nothing.
#[test]
fn a_default_declared_type_is_an_undeclared_string() {
    let ty = DeclaredType::default();
    assert_eq!(ty.ty(), &scalar(ValueAtom::String));
    assert!(!ty.is_declared());
}

/// A type a caller names is a declared one.
#[test]
fn a_named_type_is_declared() {
    let ty = DeclaredType::from(scalar(ValueAtom::Number));
    assert_eq!(ty.ty(), &scalar(ValueAtom::Number));
    assert!(ty.is_declared());
}

/// A parsed `type` key is a declared one, and it serializes back as the type
/// alone, so `mt config show --resolved` prints what the project wrote.
#[test]
fn a_parsed_type_is_declared_and_serializes_as_the_type() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Holder {
        #[serde(rename = "type")]
        ty: DeclaredType,
    }
    let holder: Holder = toml::from_str("type = [\"number\"]").unwrap();
    assert_eq!(holder.ty.ty(), &of(ValueAtom::Number));
    assert!(holder.ty.is_declared());
    let back = toml::to_string(&holder).unwrap();
    assert_eq!(back.trim(), "type = [\"number\"]");
}
