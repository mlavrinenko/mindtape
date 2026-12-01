//! A `$ref` a field's `type` writes: the shape it resolves to, the reads over
//! it, and the key a load reports a miss under.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Atom, Shape, resolve_field_types};
use crate::config::tasks::FieldConfig;
use crate::test_support::{dict, list, tempdir_with_files, text};

/// `schema` read as a shape.
fn read(schema: &serde_json::Value) -> Shape {
    Shape::from_schema(schema).unwrap()
}

/// A `$ref` a load cannot resolve reports under the field's key. The config
/// states the table to fix.
#[test]
fn a_reference_that_does_not_resolve_names_the_field() {
    let field = toml::from_str::<FieldConfig>("type = { \"$ref\" = \"gone.json\" }").unwrap();
    let mut fields = BTreeMap::from([("x-points".to_owned(), field)]);
    let problem = resolve_field_types(&mut fields, |_| PathBuf::from("nowhere"))
        .expect_err("the file is missing");
    let path = Path::new("nowhere").join("gone.json");
    assert_eq!(
        problem.text,
        format!(
            "tasks.fields.x-points.type: {}: no such file; write the path relative to the config \
             file",
            crate::display_path(&path)
        )
    );
}

/// A `$ref` a load resolves sets the field's shape, and the `$ref` text stays
/// for `describe`.
#[test]
fn a_resolved_reference_sets_the_field_shape() {
    let dir = tempdir_with_files(&[(
        "schemas/x-points.json",
        r#"{"type": "integer", "minimum": 1}"#,
    )]);
    let field =
        toml::from_str::<FieldConfig>("type = { \"$ref\" = \"schemas/x-points.json\" }").unwrap();
    let mut fields = BTreeMap::from([("x-points".to_owned(), field)]);
    resolve_field_types(&mut fields, |_| dir.path().to_path_buf()).expect("the file reads");
    let field = fields.get("x-points").expect("the field is declared");
    assert!(field.ty.ty().is_atom(Atom::Int));
    assert_eq!(
        field.ty.ty().describe(),
        "{ \"$ref\" = \"schemas/x-points.json\" }"
    );
}

/// A `$ref` inside a referenced file resolves against that file's directory.
/// `schemas/a.json` names `b.json`, which sits beside it rather than beside the
/// config.
#[test]
fn a_reference_inside_a_file_resolves_against_that_file() {
    let dir = tempdir_with_files(&[
        ("schemas/a.json", r#"{"$ref": "b.json"}"#),
        ("schemas/b.json", r#"{"type": "integer", "minimum": 1}"#),
    ]);
    let shape = Shape::from_schema_at(&json!({"$ref": "schemas/a.json"}), dir.path())
        .expect("both files read");
    assert!(shape.is_atom(Atom::Int));
    assert_eq!(shape.describe(), "{ \"$ref\" = \"schemas/a.json\" }");
}

/// A chain that reaches a file it already read fails the load, and the refusal
/// says the shape is outside the subset.
#[test]
fn a_reference_cycle_is_not_supported_yet() {
    let dir = tempdir_with_files(&[
        ("a.json", r#"{"$ref": "b.json"}"#),
        ("b.json", r#"{"$ref": "a.json"}"#),
    ]);
    let problem = Shape::from_schema_at(&json!({"$ref": "a.json"}), dir.path())
        .expect_err("the chain reaches itself");
    assert_eq!(
        problem.text,
        format!(
            "{}: a `$ref` cycle is not supported yet",
            crate::display_path(dir.path().join("a.json"))
        )
    );
}

/// A reference returns what its file resolved to, on every read, and
/// `describe` prints the `$ref` form.
#[test]
fn a_reference_returns_what_its_file_resolved_to() {
    let record = Shape::Ref(
        Box::new(read(&json!({
            "type": "object",
            "properties": {"a": {"type": "array", "items": "path"}},
            "required": ["a"],
        }))),
        "x.json".to_owned(),
    );
    assert_eq!(record.describe(), "{ \"$ref\" = \"x.json\" }");
    assert_eq!(record.to_schema(), json!({"$ref": "x.json"}));
    assert!(!record.is_scalar());
    assert!(!record.is_list());
    assert_eq!(record.entry_type(), None);
    assert!(record.field("a").is_some());
    assert!(record.accepts(&dict(&[("a", list(&[text("x")]))])));
    let paths = Shape::Ref(
        Box::new(read(&json!({"type": "array", "items": "path"}))),
        "paths.json".to_owned(),
    );
    assert!(paths.is_path_list());
    assert!(paths.is_regex_output());
    assert_eq!(paths.parse_text("x"), None);
    let mut mutable = record;
    mutable.constraints_mut().insert("title", json!("t"));
    mutable
        .entry_constraints_mut()
        .insert("description", json!("d"));
    assert_eq!(mutable.constraints().iter().count(), 2);
}
