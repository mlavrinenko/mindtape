#![allow(clippy::unwrap_used)]

use super::{FieldValidators, Refusal, SchemaValidator, compile};
use crate::config::tasks::FieldConfig;
use crate::config::value_type::Shape;
use crate::test_support::{tempdir, write_file};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// A directory the tests never write to, for a schema with no `$ref`.
fn nowhere() -> &'static Path {
    Path::new("/nonexistent-config-dir")
}

/// `validator` accepts `ok` and refuses `bad`.
fn accepts_and_refuses(validator: &SchemaValidator, ok: &Value, bad: &Value) {
    assert!(validator.refusal(ok, |_| false).is_none(), "{ok}");
    assert!(validator.refusal(bad, |_| false).is_some(), "{bad}");
}

/// The refusal `value` earns against `schema`.
fn refusal_of(schema: &Value, value: &Value) -> Refusal {
    compile(schema, nowhere())
        .expect("the schema compiles")
        .refusal(value, |_| false)
        .expect("the value misses the keyword")
}

#[test]
fn resolves_a_reference_through_a_path_with_a_space() {
    let dir = tempdir();
    let base = dir.path().join("my schemas");
    write_file(&base, "x.json", r#"{"type": "string"}"#);
    let schema = json!({"$ref": "x.json"});
    let validator = compile(&schema, &base).expect("the reference resolves");
    accepts_and_refuses(&validator, &json!("ok"), &json!(1));
}

#[test]
fn reports_a_missing_reference_before_the_validator_reads_it() {
    let dir = tempdir();
    let schema = json!({"$ref": "gone.json"});
    let problem = compile(&schema, dir.path()).expect_err("the file is missing");
    let tail = "gone.json: no such file; write the path relative to the config file";
    assert!(problem.text.ends_with(tail), "{}", problem.text);
}

#[test]
fn asserts_format() {
    let schema = json!({"type": "string", "format": "date"});
    let validator = compile(&schema, nowhere()).expect("the schema compiles");
    assert!(validator.refusal(&json!("2026-01-31"), |_| false).is_none());
    assert!(validator.refusal(&json!("not-a-date"), |_| false).is_some());
}

#[test]
fn compiles_without_a_reference() {
    let schema = json!({
        "type": "object",
        "properties": {"a": {"type": "integer"}},
        "required": ["a"],
    });
    let validator = compile(&schema, nowhere()).expect("the schema compiles");
    assert!(validator.refusal(&json!({"a": 1}), |_| false).is_none());
    assert!(validator.refusal(&json!({"a": "1"}), |_| false).is_some());
}

#[test]
fn reports_a_schema_the_validator_refuses() {
    let schema = json!({"type": 5});
    let problem = compile(&schema, nowhere()).expect_err("`type` takes a string");
    assert!(problem.text.starts_with("#/type: "), "{}", problem.text);
}

/// One `[tasks.fields.<name>]` entry whose `type` is a reference to
/// `inner`.
fn reference(inner: Shape) -> FieldConfig {
    FieldConfig {
        ty: Shape::Ref(Box::new(inner), "x.json".to_owned()).into(),
        ..FieldConfig::default()
    }
}

/// One `[tasks.fields.<name>]` entry whose `type` is `schema`.
fn field(schema: &Value) -> FieldConfig {
    FieldConfig {
        ty: Shape::from_schema(schema)
            .expect("the schema is in the subset")
            .into(),
        ..FieldConfig::default()
    }
}

/// Every field compiles and answers by name. The whole schema compiles,
/// `enum` included: a keyword dropped before compiling would make a config
/// that looks standard behave differently.
#[test]
fn compiles_every_field_and_answers_by_name() {
    let fields = BTreeMap::from([
        (
            "x-points".to_owned(),
            field(&json!({"type": "integer", "minimum": 1})),
        ),
        (
            "x-machine".to_owned(),
            field(&json!({"type": "string", "enum": ["alpha", "beta"]})),
        ),
    ]);
    let validators =
        FieldValidators::build(&fields, |_| nowhere().to_path_buf()).expect("it compiles");
    let points = validators.get("x-points").expect("the field is declared");
    assert!(points.refusal(&json!(1), |_| false).is_none());
    assert!(points.refusal(&json!(0), |_| false).is_some());
    let machine = validators.get("x-machine").expect("the field is declared");
    assert!(machine.refusal(&json!("alpha"), |_| false).is_none());
    assert!(machine.refusal(&json!("gamma"), |_| false).is_some());
    assert!(validators.get("x-absent").is_none());
}

/// A refusal quotes the keyword, the pointer into the value and the values
/// an `enum` allows. A message can then say which entry of a list the
/// keyword refused, and offer the nearest allowed value.
#[test]
fn a_refusal_names_the_keyword_the_pointer_and_the_options() {
    let schema = json!({"type": "array", "items": {"type": "string", "enum": ["a"]}});
    let validator = compile(&schema, nowhere()).expect("the schema compiles");
    let refusal = validator
        .refusal(&json!(["a", "b"]), |_| false)
        .expect("`b` is outside the enum");
    assert_eq!(refusal.keyword, "enum");
    assert_eq!(refusal.pointer, "/1");
    assert_eq!(refusal.options, [json!("a")]);
    assert!(validator.refusal(&json!(["a"]), |_| false).is_none());
    assert!(
        validator
            .refusal(&json!(["a", "b"]), |refusal| refusal.keyword == "enum")
            .is_none()
    );
}

/// A `oneOf` or `anyOf` failure reports at the value, and the branch error
/// it carries specifies the leaf the union lost.
#[test]
fn a_union_refusal_names_the_leaf_its_branch_refused() {
    let branches = json!([
        {"const": "neutral"},
        {"type": "object", "properties": {"reason": {"type": "string", "enum": ["a", "b"]}}},
    ]);
    for keyword in ["oneOf", "anyOf"] {
        let schema = Value::Object(serde_json::Map::from_iter([(
            keyword.to_owned(),
            branches.clone(),
        )]));
        let validator = compile(&schema, nowhere()).expect("the schema compiles");
        let refusal = validator
            .refusal(&json!({"reason": "c"}), |_| false)
            .expect("`c` is outside the leaf's enum");
        assert_eq!(refusal.keyword, "enum", "{keyword}");
        assert_eq!(refusal.pointer, "/reason", "{keyword}");
        assert_eq!(refusal.options, [json!("a"), json!("b")], "{keyword}");
    }
}

/// A keyword other than `enum` carries no options, and a `const` arrives
/// as the one-element `enum` it means, since a field compiles the shape its
/// `type` read.
#[test]
fn a_refusal_carries_options_only_for_an_enum() {
    let below = json!({"type": "integer", "minimum": 1});
    let validator = compile(&below, nowhere()).expect("the schema compiles");
    let refusal = validator
        .refusal(&json!(0), |_| false)
        .expect("0 is below the minimum");
    assert_eq!(refusal.keyword, "minimum");
    assert!(refusal.options.is_empty(), "{:?}", refusal.options);
    let pinned = Shape::from_schema(&json!({"type": "string", "const": "bug"}))
        .expect("the schema is in the subset")
        .to_schema();
    let validator = compile(&pinned, nowhere()).expect("the schema compiles");
    let refusal = validator
        .refusal(&json!("feat"), |_| false)
        .expect("`feat` is not `bug`");
    assert_eq!(refusal.keyword, "enum");
    assert_eq!(refusal.options, [json!("bug")]);
}

/// A refusal carries the bound its keyword enforces, so a message can spell
/// the limit a value missed rather than quote the whole schema.
#[test]
fn a_refusal_carries_the_bound_its_keyword_enforces() {
    let cases = [
        (
            json!({"type": "integer", "maximum": 10}),
            json!(99),
            json!(10),
        ),
        (
            json!({"type": "string", "pattern": "^a"}),
            json!("b"),
            json!("^a"),
        ),
        (
            json!({"type": "object", "required": ["a"]}),
            json!({}),
            json!("a"),
        ),
    ];
    for (schema, value, want) in cases {
        let refusal = refusal_of(&schema, &value);
        assert_eq!(refusal.detail, Some(want), "{schema} {value}");
    }
    let refusal = refusal_of(&json!({"type": "integer"}), &json!("1"));
    assert_eq!(refusal.detail, None);
}

/// A reference compiles the shape its file resolved to, so a keyword the
/// load expanded reaches the validator.
#[test]
fn compiles_the_shape_a_reference_resolved_to() {
    let inner = Shape::from_schema(&json!({"type": "integer", "minimum": 1}))
        .expect("the schema is in the subset");
    let fields = BTreeMap::from([("x-points".to_owned(), reference(inner))]);
    let validators =
        FieldValidators::build(&fields, |_| nowhere().to_path_buf()).expect("it compiles");
    let refusal = validators
        .get("x-points")
        .expect("the field is declared")
        .refusal(&json!(0), |_| false)
        .expect("0 is below the minimum");
    assert_eq!(refusal.keyword, "minimum");
}

/// A reference compiles the shape its file resolved to against that file's
/// directory. A chain that crosses a subdirectory compiles.
#[test]
fn compiles_a_reference_chain_that_crosses_a_subdirectory() {
    let dir = tempdir();
    write_file(dir.path(), "schemas/a.json", r#"{"$ref": "b.json"}"#);
    write_file(
        dir.path(),
        "schemas/b.json",
        r#"{"type": "integer", "minimum": 1}"#,
    );
    let ty = Shape::from_schema_at(&json!({"$ref": "schemas/a.json"}), dir.path())
        .expect("both files read");
    let fields = BTreeMap::from([(
        "x-points".to_owned(),
        FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        },
    )]);
    let validators =
        FieldValidators::build(&fields, |_| dir.path().to_path_buf()).expect("it compiles");
    let points = validators.get("x-points").expect("the field is declared");
    accepts_and_refuses(points, &json!(2), &json!(0));
}

#[test]
fn reports_a_field_schema_the_validator_refuses() {
    let fields = BTreeMap::from([(
        "x-machine".to_owned(),
        field(&json!({"type": "string", "pattern": "("})),
    )]);
    let problem = FieldValidators::build(&fields, |_| nowhere().to_path_buf())
        .expect_err("the pattern is not a regex");
    assert_eq!(
        problem.text,
        "tasks.fields.x-machine.type: #: not a schema the validator accepts"
    );
}
