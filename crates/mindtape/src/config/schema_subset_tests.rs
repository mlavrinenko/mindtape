#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{ALLOWED, REFUSED, load_refs};
use crate::config::value_type::Shape;
use crate::test_support::{tempdir, tempdir_with_files};
use serde_json::json;

/// The refusal `schema` earns as a field's `type`.
fn refused(schema: &serde_json::Value) -> crate::problem::Problem {
    Shape::from_schema(schema).expect_err("the schema is outside the subset")
}

/// `allOf` draws one sentence: `mt` doesn't support it yet.
#[test]
fn refuses_all_of_as_unsupported() {
    let problem = refused(&json!({
        "type": "string",
        "allOf": [{"type": "string"}],
    }));
    assert_eq!(problem.text, "#/allOf: `allOf` is not supported yet");
    assert_eq!(problem.hint, None);
}

/// A misspelling draws the nearest allowed name, over the one allowlist. The
/// enumeration is the next step. A one-line message can put the nearest name in
/// its place.
#[test]
fn suggests_a_near_miss_keyword() {
    let problem = refused(&json!({"propertes": {"a": {"type": "string"}}}));
    assert_eq!(problem.text, "#/propertes: unknown keyword: `propertes`");
    assert_eq!(
        problem.hint.as_deref(),
        Some("use one of the subset's keywords")
    );
    let unknown = problem.unknown.as_ref().expect("a suggestion");
    assert_eq!(unknown.nearest.as_deref(), Some("properties"));
    assert_eq!(unknown.names.len(), ALLOWED.len());
}

/// One allowlist covers every keyword a `type` may spell: no keyword sits in
/// both tables, and every refused keyword draws the one sentence.
#[test]
fn every_refused_keyword_draws_one_sentence() {
    for keyword in REFUSED {
        assert!(!ALLOWED.contains(&keyword), "`{keyword}` is allowed too");
        let problem = super::refusal(keyword, "#/type");
        assert_eq!(
            problem.text,
            format!("#/type: `{keyword}` is not supported yet")
        );
        assert_eq!(problem.hint, None, "`{keyword}` carries a hint");
    }
}

/// Every file a `$ref` reaches, read once, and every nested schema walked. A
/// pointer into the schema itself doesn't read a file.
#[test]
fn reads_every_file_a_reference_reaches() {
    let dir = tempdir_with_files(&[("schemas/x.json", r#"{"type": "string"}"#)]);
    let schema = json!({
        "type": "object",
        "properties": {
            "a": {"$ref": "schemas/x.json"},
            "b": {"$ref": "#/properties/a"},
        },
        "additionalProperties": {"$ref": "schemas/x.json"},
        "items": {"$ref": "schemas/x.json"},
        "propertyNames": {"$ref": "schemas/x.json"},
    });
    let files = load_refs(&schema, dir.path()).expect("the file reads");
    assert_eq!(files.len(), 1);
}

/// A `$ref` inside a referenced file resolves against that file's directory. A
/// chain that crosses a subdirectory reads every file it names.
#[test]
fn a_reference_inside_a_file_resolves_against_that_file() {
    let dir = tempdir_with_files(&[
        ("schemas/a.json", r#"{"$ref": "b.json"}"#),
        ("schemas/b.json", r#"{"type": "string"}"#),
    ]);
    let files = load_refs(&json!({"$ref": "schemas/a.json"}), dir.path()).expect("both read");
    assert_eq!(files.len(), 2);
    assert!(files.contains_key(&dir.path().join("schemas").join("b.json")));
}

/// A missing `$ref` file draws a refusal with the path it resolved to.
#[test]
fn reports_a_missing_file() {
    let dir = tempdir();
    let missing = dir.path().join("schemas").join("gone.json");
    let problem = load_refs(&json!({"$ref": "schemas/gone.json"}), dir.path())
        .expect_err("the file is missing");
    let expected = format!(
        "{}: no such file; write the path relative to the config file",
        crate::display_path(&missing)
    );
    assert_eq!(problem, crate::problem::Problem::new(expected));
}

/// Two files that reference each other end, and both land in the map.
#[test]
fn a_reference_cycle_ends() {
    let dir = tempdir_with_files(&[
        ("a.json", r#"{"$ref": "b.json"}"#),
        ("b.json", r#"{"$ref": "a.json"}"#),
    ]);
    let schema = json!({"$ref": "a.json"});
    assert_eq!(load_refs(&schema, dir.path()).expect("both read").len(), 2);
}

/// A `..` step resolves against the directory the config file sits in.
#[test]
fn a_parent_step_resolves_against_the_config_directory() {
    let dir = tempdir_with_files(&[("shared/x.json", r#"{"type": "string"}"#)]);
    let schema = json!({"$ref": "../shared/x.json"});
    let files = load_refs(&schema, &dir.path().join("schemas")).expect("the file reads");
    let path = dir.path().join("shared").join("x.json");
    assert!(files.contains_key(&path), "{files:?}");
}
