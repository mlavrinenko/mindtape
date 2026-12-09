#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use serde_json::json;
use typst_harvest::HVal;

use super::{Atom, Atoms, DeclaredType, Shape};
use crate::config::field_literal::FieldLiteral;

/// The scalar shape of one atom.
fn scalar(atom: Atom) -> Shape {
    Shape::atom(atom)
}

/// The list shape of one atom.
fn of(atom: Atom) -> Shape {
    Shape::list(Shape::atom(atom))
}

/// `schema` read as a shape.
pub(super) fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// Whether `ty` accepts `text` as a string value.
fn accepts_text(ty: &Shape, text: &str) -> bool {
    ty.accepts(&HVal::Str(text.to_owned()))
}

#[test]
fn an_atom_is_its_own_entry_type() {
    let ty = scalar(Atom::Number);
    assert_eq!(ty.entry_type(), Some(&ty));
}

#[test]
fn a_list_s_entry_type_is_its_element() {
    let ty = of(Atom::String);
    assert_eq!(ty.entry_type(), Some(&scalar(Atom::String)));
}

#[test]
fn a_record_has_no_entry_type() {
    let ty = Shape::record(BTreeMap::from([("x".to_owned(), scalar(Atom::Number))]));
    assert_eq!(ty.entry_type(), None);
}

#[test]
fn text_reads_as_each_atom() {
    let cases: [(Atom, &str, Option<HVal>); 8] = [
        (Atom::String, "alpha", Some(HVal::Str("alpha".to_owned()))),
        (
            Atom::Path,
            "src/a.rs",
            Some(HVal::Str("src/a.rs".to_owned())),
        ),
        (Atom::Int, "3", Some(HVal::Int(3))),
        (Atom::Int, "3.5", None),
        (Atom::Number, "3.5", Some(HVal::Float(3.5))),
        (Atom::Bool, "true", Some(HVal::Bool(true))),
        (Atom::Bool, "yes", None),
        (
            Atom::Date,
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
    assert_eq!(scalar(Atom::Date).parse_text("soon"), None);
}

/// A `date-time` atom reads the one spelling a timestamp has,
/// `YYYY-MM-DDTHH:MM:SS`, and refuses a bare date. The two formats stay
/// distinct, so a date field never silently takes a timestamp and a date-time
/// field never takes a date.
#[test]
fn a_date_time_atom_reads_a_timestamp_and_refuses_a_date() {
    let ty = scalar(Atom::DateTime);
    assert!(accepts_text(&ty, "2026-12-09T08:00:00"));
    assert!(!accepts_text(&ty, "2026-12-09"));
    assert!(!accepts_text(&ty, "2026-12-09T08:00"));
    assert!(!accepts_text(&ty, "2026-12-09 08:00:00"));
    assert!(!accepts_text(&ty, "2026-12-09T08:00:00.5"));
    assert_eq!(
        ty.parse_text("2026-12-09T08:00:00"),
        Some(HVal::Str("2026-12-09T08:00:00".to_owned()))
    );
    assert_eq!(ty.parse_text("2026-12-09"), None);
    assert_eq!(Atom::DateTime.as_str(), "date-time");
    assert_eq!(ty.named(), "a date-time");
}

/// JSON Schema `integer` matches any number with a zero fractional part, and
/// `3.0` is one. A fractional float, a `nan` and an infinity are not, and
/// `number` keeps taking every float.
#[test]
fn an_integer_atom_accepts_a_whole_float() {
    let ty = scalar(Atom::Int);
    assert!(ty.accepts(&HVal::Int(3)));
    assert!(ty.accepts(&HVal::Float(3.0)));
    assert!(ty.accepts(&HVal::Float(-2.0)));
    assert!(!ty.accepts(&HVal::Float(3.5)));
    assert!(!ty.accepts(&HVal::Float(f64::NAN)));
    assert!(!ty.accepts(&HVal::Float(f64::INFINITY)));
    assert!(!ty.accepts(&HVal::Str("3".to_owned())));
    assert!(scalar(Atom::Number).accepts(&HVal::Float(3.5)));
}

#[test]
fn a_list_and_a_record_take_no_text_entry() {
    assert_eq!(of(Atom::String).parse_text("alpha"), None);
    assert_eq!(Shape::record(BTreeMap::new()).parse_text("alpha"), None);
}

/// A field with no `type` key reads `string`, and says it declared nothing.
#[test]
fn a_default_declared_type_is_an_undeclared_string() {
    let ty = DeclaredType::default();
    assert_eq!(ty.ty(), &scalar(Atom::String));
    assert!(!ty.is_declared());
}

/// A shape a caller names is a declared one.
#[test]
fn a_named_type_is_declared() {
    let ty = DeclaredType::from(scalar(Atom::Number));
    assert_eq!(ty.ty(), &scalar(Atom::Number));
    assert!(ty.is_declared());
}

/// A parsed `type` key is a declared one, and a bare atom serializes back as
/// the shorthand, so `mt config show --resolved` prints what the project wrote.
#[test]
fn a_parsed_type_is_declared_and_serializes_as_the_type() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Holder {
        #[serde(rename = "type")]
        ty: DeclaredType,
    }
    let holder: Holder = toml::from_str("type = \"number\"").unwrap();
    assert_eq!(holder.ty.ty(), &scalar(Atom::Number));
    assert!(holder.ty.is_declared());
    let back = toml::to_string(&holder).unwrap();
    assert_eq!(back.trim(), "type = \"number\"");
}

/// The atom shorthand expands to the schema it stands for, so one path runs
/// after normalization.
#[test]
fn the_atom_shorthand_expands_to_a_type() {
    assert_eq!(read(&json!("number")), scalar(Atom::Number));
    assert_eq!(read(&json!("boolean")), scalar(Atom::Bool));
    assert_eq!(read(&json!({"type": "integer"})), scalar(Atom::Int));
}

/// `path` and `date` are the two string formats `Mindtape` reads.
#[test]
fn path_and_date_are_string_formats() {
    assert_eq!(read(&json!("path")), scalar(Atom::Path));
    assert_eq!(read(&json!("date")), scalar(Atom::Date));
    assert_eq!(
        read(&json!({"type": "string", "format": "path"})),
        scalar(Atom::Path)
    );
    assert_eq!(
        read(&json!({"type": "string", "format": "date"})),
        scalar(Atom::Date)
    );
}

/// A list reads its `items`, and the shorthand nests.
#[test]
fn a_list_reads_its_items() {
    assert_eq!(
        read(&json!({"type": "array", "items": "path"})),
        of(Atom::Path)
    );
    assert_eq!(
        read(&json!({"type": "array", "items": {"type": "integer"}})),
        of(Atom::Int)
    );
}

/// A record reads its `properties` and the names it requires.
#[test]
fn a_record_reads_its_properties_and_required_names() {
    let ty = read(&json!({
        "type": "object",
        "properties": {"effect": "string", "reason": "string"},
        "required": ["effect"]
    }));
    assert_eq!(ty.field("effect"), Some(&scalar(Atom::String)));
    assert_eq!(ty.field("reason"), Some(&scalar(Atom::String)));
    assert_eq!(ty.field("other"), None);
    assert!(ty.accepts(&HVal::Dict(BTreeMap::from([(
        "effect".to_owned(),
        HVal::Str("helps".to_owned())
    )]))));
    assert!(!ty.accepts(&HVal::Dict(BTreeMap::new())));
}

/// `additionalProperties` defaults to `false`. `field` answers `None` for an
/// undeclared name.
#[test]
fn additional_properties_defaults_to_closed() {
    let ty = read(&json!({"type": "object", "properties": {"x": "number"}}));
    assert_eq!(ty.field("y"), None);
    assert!(!ty.accepts(&HVal::Dict(BTreeMap::from([
        ("x".to_owned(), HVal::Int(1)),
        ("y".to_owned(), HVal::Int(2)),
    ]))));
}

/// An open record gives every name the shape it declares. A map type needs
/// exactly that.
#[test]
fn an_open_record_answers_every_name() {
    let ty = read(&json!({
        "type": "object",
        "additionalProperties": {"type": "object", "additionalProperties": "number"}
    }));
    assert_eq!(
        ty.field("anything"),
        Some(&read(&json!({
            "type": "object",
            "additionalProperties": "number"
        })))
    );
    let leaf = HVal::Dict(BTreeMap::from([("b".to_owned(), HVal::Float(1.5))]));
    assert!(ty.accepts(&HVal::Dict(BTreeMap::from([("a".to_owned(), leaf)]))));
}

/// `enum` and `const` ride along as a constraint on the shape they sit on, and
/// `const` is the one-element `enum` it means.
#[test]
fn enum_and_const_ride_along_as_a_constraint() {
    let listed = read(&json!({"type": "string", "enum": ["bug", "feature"]}));
    assert_eq!(listed.constraints().iter().count(), 1);
    assert_eq!(
        listed.describe(),
        "{ type = \"string\", enum = [\"bug\", \"feature\"] }"
    );
    let pinned = read(&json!({"type": "string", "const": "bug"}));
    assert_eq!(pinned.describe(), "{ type = \"string\", enum = [\"bug\"] }");
    let mut mixed = Shape::atom(Atom::String);
    mixed
        .constraints_mut()
        .insert("enum", json!(["bug", null, ["a"]]));
    assert_eq!(
        mixed.constraints().enum_literals(),
        [FieldLiteral::Str("bug".to_owned())]
    );
}

/// A constraint keyword survives into `describe`, which the eight reads ignore.
#[test]
fn a_constraint_survives_into_describe() {
    let ty = read(&json!({"type": "integer", "minimum": 1, "maximum": 5}));
    assert!(ty.is_atom(Atom::Int));
    assert_eq!(
        ty.describe(),
        "{ type = \"integer\", maximum = 5, minimum = 1 }"
    );
    assert!(ty.accepts(&HVal::Int(9)));
}

/// `describe` prints the writable form, and every spelling it prints reads
/// back.
#[test]
fn describe_prints_the_writable_form() {
    let cases = [
        (scalar(Atom::Number), "\"number\""),
        (scalar(Atom::Bool), "\"boolean\""),
        (scalar(Atom::Path), "\"path\""),
        (
            scalar(Atom::DateTime),
            "{ type = \"string\", format = \"date-time\" }",
        ),
        (of(Atom::Path), "{ type = \"array\", items = \"path\" }"),
        (
            Shape::record(BTreeMap::from([("x".to_owned(), scalar(Atom::Number))])),
            "{ type = \"object\", properties = { x = \"number\" } }",
        ),
        (Shape::record(BTreeMap::new()), "{ type = \"object\" }"),
    ];
    for (ty, want) in cases {
        assert_eq!(ty.describe(), want);
    }
}

/// A `type` array is a union of atoms, and a union of one is that atom.
#[test]
fn a_type_array_is_a_union_of_atoms() {
    assert_eq!(read(&json!(["string"])), scalar(Atom::String));
    assert_eq!(
        read(&json!({"type": ["string", "integer"]})),
        Shape::Atom(
            Atoms::new(vec![Atom::String, Atom::Int], false),
            Default::default()
        )
    );
    assert!(read(&json!(["string"])).is_scalar());
}

/// `["string", "null"]` is the nullable spelling, and `accepts` takes `null`
/// only when the union allows it.
#[test]
fn a_nullable_atom_accepts_null() {
    let ty = read(&json!({"type": ["string", "null"]}));
    assert_eq!(
        ty,
        Shape::Atom(Atoms::new(vec![Atom::String], true), Default::default())
    );
    assert!(ty.accepts(&HVal::Null));
    assert!(ty.accepts(&HVal::Str("x".to_owned())));
    assert!(!ty.accepts(&HVal::Int(1)));
    assert!(!scalar(Atom::String).accepts(&HVal::Null));
    assert_eq!(ty.describe(), "{ type = [\"string\", \"null\"] }");
}

/// `parse_text` takes the first of string, date, integer, number and boolean
/// the union allows.
#[test]
fn parse_text_picks_the_first_atom_the_union_allows() {
    let text = Shape::Atom(
        Atoms::new(vec![Atom::Int, Atom::String], false),
        Default::default(),
    );
    assert_eq!(text.parse_text("3"), Some(HVal::Str("3".to_owned())));
    let numbers = Shape::Atom(
        Atoms::new(vec![Atom::Number, Atom::Int], false),
        Default::default(),
    );
    assert_eq!(numbers.parse_text("3"), Some(HVal::Int(3)));
    assert_eq!(numbers.parse_text("3.5"), Some(HVal::Float(3.5)));
}

/// `additionalProperties` default makes it.
#[test]
fn an_object_without_properties_is_an_empty_closed_record() {
    let ty = read(&json!({"type": "object"}));
    assert_eq!(ty, Shape::record(BTreeMap::new()));
    assert_eq!(ty.field("x"), None);
    assert!(ty.accepts(&HVal::Dict(BTreeMap::new())));
    assert!(!ty.accepts(&HVal::Dict(BTreeMap::from([(
        "x".to_owned(),
        HVal::Int(1)
    )]))));
}

/// paths.
#[test]
fn is_path_list_and_is_regex_output() {
    assert!(of(Atom::Path).is_path_list());
    assert!(!of(Atom::String).is_path_list());
    assert!(of(Atom::String).is_regex_output());
    assert!(of(Atom::Path).is_regex_output());
    assert!(!of(Atom::Int).is_regex_output());
    assert!(!scalar(Atom::Path).is_regex_output());
}

/// A shape written back as a schema reads as the same shape.
#[test]
fn a_schema_round_trips_through_to_schema() {
    let cases = [
        json!({"type": "number"}),
        json!({"type": "string", "format": "path"}),
        json!({"type": "string", "format": "date-time"}),
        json!({"type": ["string", "null"]}),
        json!({"type": "array", "items": {"type": "string", "format": "path"}}),
        json!({
            "type": "object",
            "properties": {"effect": {"type": "string"}},
            "required": ["effect"],
            "additionalProperties": {"type": "number"}
        }),
        json!({"type": "integer", "minimum": 1, "enum": [1, 2]}),
    ];
    for schema in cases {
        let ty = read(&schema);
        assert_eq!(ty.to_schema(), schema, "{schema}");
    }
}

/// A constraint on a `path` or `date` atom prints the JSON Schema `type` and
/// `format`, never the shorthand, which is a bare string only.
#[test]
fn a_constrained_path_atom_prints_the_schema_it_reads() {
    let cases = [
        (
            json!({"type": "string", "format": "path", "description": "where"}),
            "{ type = \"string\", format = \"path\", description = \"where\" }",
        ),
        (
            json!({"type": "string", "format": "date", "description": "when"}),
            "{ type = \"string\", format = \"date\", description = \"when\" }",
        ),
        (
            json!({"type": "string", "format": "date-time"}),
            "{ type = \"string\", format = \"date-time\" }",
        ),
    ];
    for (schema, spelled) in cases {
        let ty = read(&schema);
        assert_eq!(ty.describe(), spelled);
        assert_eq!(ty.to_schema(), schema);
        let document: toml::Value = toml::from_str(&format!("x = {spelled}")).unwrap();
        let back: Shape = document.get("x").unwrap().clone().try_into().unwrap();
        assert_eq!(back, ty, "{spelled}");
    }
}

/// A nullable entry is neither a path list nor a regex output: `count_paths()`
/// would count the `null`s.
#[test]
fn a_nullable_entry_is_neither_a_path_list_nor_a_regex_output() {
    let strings = read(&json!({"type": "array", "items": {"type": ["string", "null"]}}));
    assert!(!strings.is_regex_output());
    let paths = read(&json!({
        "type": "array",
        "items": {"type": ["string", "null"], "format": "path"}
    }));
    assert!(!paths.is_path_list());
    assert!(!paths.is_regex_output());
}

/// A record built in code requires what the same TOML requires: nothing.
#[test]
fn a_built_record_requires_what_the_parsed_one_does() {
    let properties = BTreeMap::from([("x".to_owned(), scalar(Atom::Number))]);
    let built = Shape::record(properties);
    let parsed = read(&json!({"type": "object", "properties": {"x": "number"}}));
    assert_eq!(built, parsed);
    assert_eq!(built.describe(), parsed.describe());
}

/// single atom and no format.
#[test]
fn a_union_lists_each_atom_once() {
    let union = Atoms::new(vec![Atom::String, Atom::Bool, Atom::String], false);
    assert_eq!(union.type_schema(), json!(["string", "boolean"]));
    assert_eq!(union.single(), None);
    assert_eq!(union.format(), None);
    assert_eq!(union.bare(), None);
    assert_eq!(Atoms::one(Atom::Path).bare(), Some(Atom::Path));
    assert_eq!(
        Atoms::new(vec![Atom::String, Atom::Bool], true).type_schema(),
        json!(["string", "boolean", "null"])
    );
}

/// `false` reads as the boolean it spells.
#[test]
fn text_reads_as_false() {
    assert_eq!(
        scalar(Atom::Bool).parse_text("false"),
        Some(HVal::Bool(false))
    );
}

/// A name a config cannot write bare comes back quoted, escapes and all.
#[test]
fn a_quoted_name_escapes() {
    let name = "a\"b\\c\nd\re\tf\u{1}";
    let ty = read(&json!({
        "type": "object",
        "properties": {name: "string"},
        "required": [name]
    }));
    assert_eq!(
        ty.describe(),
        "{ type = \"object\", properties = { \"a\\\"b\\\\c\\nd\\re\\tf\\u0001\" = \"string\" }, \
         required = [\"a\\\"b\\\\c\\nd\\re\\tf\\u0001\"] }"
    );
}
