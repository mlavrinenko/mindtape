//! The `$ref` a schema writes: the file it reads, and every refusal the walk
//! draws for it. A reference resolves against the directory of the file that
//! wrote it, and a chain that reaches itself fails the load.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use serde_json::json;

use super::{Atom, Shape};
use crate::test_support::{nested_reference_dir, tempdir, tempdir_with_files};

/// `schema` read as a shape, with `dir` the directory a `$ref` resolves
/// against.
fn read_at(schema: &serde_json::Value, dir: &Path) -> Shape {
    Shape::from_schema_at(schema, dir).unwrap()
}

/// The refusal `schema` earns, with `dir` the directory a `$ref` resolves
/// against.
fn refused_at(schema: &serde_json::Value, dir: &Path) -> String {
    Shape::from_schema_at(schema, dir).unwrap_err().text
}

/// A `$ref` reads the file it names, and the file's schema sets the shape and
/// the constraints. `describe` and `to_schema` keep the `$ref` the config wrote.
#[test]
fn a_reference_reads_the_file_it_names() {
    let dir = tempdir_with_files(&[(
        "schemas/x-points.json",
        r#"{"type": "integer", "minimum": 1}"#,
    )]);
    let shape = read_at(&json!({"$ref": "schemas/x-points.json"}), dir.path());
    assert!(shape.is_atom(Atom::Int));
    assert_eq!(shape.constraints().iter().count(), 1);
    assert_eq!(shape.describe(), "{ \"$ref\" = \"schemas/x-points.json\" }");
    assert_eq!(shape.to_schema(), json!({"$ref": "schemas/x-points.json"}));
}

/// A reference resolves transitively: `schemas/a.json` names `b.json`, and the
/// walk reads both.
#[test]
fn a_reference_resolves_transitively() {
    let dir = nested_reference_dir(r#"{"type": "string"}"#);
    let shape = read_at(&json!({"$ref": "schemas/a.json"}), dir.path());
    assert!(shape.is_atom(Atom::String));
    assert_eq!(shape.describe(), "{ \"$ref\" = \"schemas/a.json\" }");
}

/// A file that reaches itself fails the load, naming the file.
#[test]
fn a_reference_cycle_is_refused() {
    let dir = tempdir_with_files(&[("self.json", r#"{"$ref": "self.json"}"#)]);
    let path = dir.path().join("self.json");
    assert_eq!(
        refused_at(&json!({"$ref": "self.json"}), dir.path()),
        format!(
            "{}: a `$ref` cycle is not supported yet",
            crate::display_path(&path)
        )
    );
}

/// The walk refuses a keyword beside `$ref`, and the refusal stops there.
#[test]
fn a_keyword_beside_a_reference_is_refused() {
    let dir = tempdir_with_files(&[("x.json", r#"{"type": "string"}"#)]);
    let problem =
        Shape::from_schema_at(&json!({"$ref": "x.json", "minimum": 1}), dir.path()).unwrap_err();
    assert_eq!(
        problem.text,
        "#: `$ref` beside `minimum` is not supported yet"
    );
    assert_eq!(problem.hint, None);
}

/// A `$ref` to a missing file fails, naming the path it resolved to.
#[test]
fn a_reference_to_a_missing_file_is_refused() {
    let dir = tempdir();
    let path = dir.path().join("schemas").join("gone.json");
    assert_eq!(
        refused_at(&json!({"$ref": "schemas/gone.json"}), dir.path()),
        format!(
            "{}: no such file; write the path relative to the config file",
            crate::display_path(&path)
        )
    );
}

/// A `$ref` to a file that isn't JSON fails, naming the path.
#[test]
fn a_reference_to_a_file_that_is_not_json_is_refused() {
    let dir = tempdir_with_files(&[("x.json", "not json")]);
    let text = refused_at(&json!({"$ref": "x.json"}), dir.path());
    assert!(text.contains("not JSON"), "{text}");
    assert!(text.contains("write a JSON Schema document"), "{text}");
}

/// A pointer into the same schema is a reference the subset cannot resolve.
#[test]
fn a_pointer_reference_is_refused() {
    let dir = tempdir();
    assert_eq!(
        refused_at(&json!({"$ref": "#/$defs/x"}), dir.path()),
        "#/$ref: a pointer into the same schema is not supported yet"
    );
}

/// The walk refuses a `$ref` that is not a path.
#[test]
fn a_reference_that_is_no_path_is_refused() {
    let dir = tempdir();
    assert_eq!(
        refused_at(&json!({"$ref": 1}), dir.path()),
        "#/$ref: `$ref` is a path"
    );
}
