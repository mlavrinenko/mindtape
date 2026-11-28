#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use super::{ValueAtom, ValueType};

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
