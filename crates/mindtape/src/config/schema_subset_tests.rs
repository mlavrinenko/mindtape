#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{ALLOWED, REFUSED, load_refs};
use crate::config::value_type::Shape;
use crate::test_support::{tempdir, tempdir_with_files};
use serde_json::json;

/// The refusal `schema` earns as a field's `type`.
fn refused(schema: &serde_json::Value) -> crate::problem::Problem {
    Shape::from_schema(schema).expect_err("the schema is outside the subset")
}

/// `oneOf` draws the workaround that works, not a hint that cannot express a
/// union.
#[test]
fn refuses_one_of_with_the_workaround() {
    let problem = refused(&json!({
        "type": "string",
        "oneOf": [{"type": "string"}],
    }));
    assert!(
        problem.text.starts_with(
            "#/oneOf: `oneOf` is not in the subset; write `type = [\"string\",\"object\"]`"
        ),
        "{}",
        problem.text
    );
    assert!(problem.text.contains("[[tasks.rules]]"), "{}", problem.text);
}

/// `$ref` and `$defs` leave the subset until the task that carries them lands,
/// and the refusal names that task.
#[test]
fn refuses_a_reference_with_the_task_that_lands_it() {
    for schema in [
        json!({"$ref": "schemas/x-points.json"}),
        json!({"type": "object", "$defs": {"x": {"type": "string"}}}),
    ] {
        let problem = refused(&schema);
        assert!(
            problem.text.contains("`carry-a-ref-in-a-field-type`"),
            "{}",
            problem.text
        );
    }
}

/// Every keyword a workaround points at sits in [`ALLOWED`]. A hint that leads
/// to a refused keyword draws a second refusal.
#[test]
fn every_workaround_names_a_keyword_the_subset_takes() {
    for (keyword, instead) in REFUSED {
        for named in backticked(instead) {
            if !keyword_name(named) {
                continue;
            }
            assert!(
                ALLOWED.contains(&named),
                "`{keyword}` points at `{named}`, which the subset refuses: {instead}"
            );
        }
    }
}

/// `$id`, `$anchor` and `$dynamicRef` each name a reference the subset refuses.
/// Their workarounds point at the task that lands `$ref`.
#[test]
fn a_reference_keyword_points_at_the_task_that_lands_it() {
    for keyword in ["$id", "$anchor", "$dynamicRef"] {
        let problem = refused(&json!({ keyword: "x", "type": "string" }));
        let expected = format!(
            "#/{keyword}: `{keyword}` is not in the subset; \
             write the shape inline until `carry-a-ref-in-a-field-type` lands"
        );
        assert_eq!(problem.text, expected);
    }
}

/// Every span `text` wraps in backticks.
fn backticked(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

/// Whether `token` reads as a keyword name: a bare identifier, with a leading
/// `$` for the core vocabulary. A config expression and a task stem are neither.
fn keyword_name(token: &str) -> bool {
    let mut chars = token.chars();
    let head = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '$');
    head && chars.all(|c| c.is_ascii_alphanumeric() || c == '$')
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
/// both tables, and every refused keyword carries a workaround.
#[test]
fn every_refused_keyword_carries_a_workaround() {
    for (keyword, instead) in REFUSED {
        assert!(!ALLOWED.contains(&keyword), "`{keyword}` is allowed too");
        assert!(!instead.is_empty(), "`{keyword}` has no workaround");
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
            "b": {"$ref": "#/$defs/x"},
        },
        "$defs": {"b": {"$ref": "schemas/x.json"}},
        "additionalProperties": {"$ref": "schemas/x.json"},
        "items": {"$ref": "schemas/x.json"},
        "propertyNames": {"$ref": "schemas/x.json"},
    });
    let files = load_refs(&schema, dir.path()).expect("the file reads");
    assert_eq!(files.len(), 1);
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
