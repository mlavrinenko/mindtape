//! The compiled validator behind a field's `type`: the constraints `mt check`
//! enforces, and the shape check that still runs first.
//!
//! The fixtures are `field_descriptor_tests`'s. A case here reads the same
//! `x-machine` descriptor a case there does.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use serde_json::json;
use typst_harvest::HVal;

use super::tests::{breaches, config, machine};
use crate::config::Config;
use crate::config::schema_validator::FieldValidators;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::Shape;

/// The `x-machine` field whose `type` is `schema`, as a config reads it.
fn typed(schema: &serde_json::Value) -> FieldConfig {
    FieldConfig {
        ty: Shape::from_schema(schema)
            .expect("the schema is in the subset")
            .into(),
        ..FieldConfig::default()
    }
}

/// A directory the tests never write to, for a schema with no `$ref`.
fn nowhere() -> std::path::PathBuf {
    std::path::PathBuf::from("/nonexistent-config-dir")
}

/// `config` with the compiled validator behind each field's `type`, as a config
/// load builds it.
fn checked(mut config: Config) -> Config {
    config.field_validators = FieldValidators::build(&config.tasks.fields, |_| nowhere())
        .expect("the test's schema compiles");
    config
}

/// A `minimum` the value falls below refuses it, and the refusal quotes the
/// schema and the key declaring it.
#[test]
fn a_value_below_the_minimum_is_refused() {
    let field = typed(&json!({"type": "integer", "minimum": 1}));
    let drawn = breaches(&machine(&checked(config(field))), &HVal::Int(0));
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn.first().unwrap().text,
        "0 is outside `type = { type = \"integer\", minimum = 1 }`"
    );
    assert_eq!(
        drawn.first().unwrap().hint.as_deref(),
        Some("[tasks.fields.x-machine] declares it")
    );
}

/// A value the constraints accept draws nothing, so the check is not a blanket
/// refusal.
#[test]
fn a_value_inside_the_constraints_passes() {
    let field = typed(&json!({"type": "integer", "minimum": 1}));
    assert!(breaches(&machine(&checked(config(field))), &HVal::Int(1)).is_empty());
}

/// An `enum` refuses a value outside it. The allowed set answers rather than
/// the compiled validator, and its message lists the nearest entry.
#[test]
fn a_value_outside_the_enum_is_refused() {
    let field = typed(&json!({"type": "string", "enum": ["a", "b"]}));
    let drawn = breaches(&machine(&checked(config(field))), &HVal::Str("c".into()));
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn.first().unwrap().text, "`c` is not an allowed value");
}

/// A record's `required` name refuses a dict that omits it, and the shape check
/// reports it before the validator runs.
#[test]
fn a_record_missing_a_required_name_is_refused() {
    let field = typed(&json!({
        "type": "object",
        "properties": {"effect": "string"},
        "required": ["effect"],
    }));
    let drawn = breaches(
        &machine(&checked(config(field))),
        &HVal::Dict(BTreeMap::from([("impact".to_owned(), HVal::Int(3))])),
    );
    assert_eq!(drawn.len(), 1);
    assert_eq!(
        drawn.first().unwrap().text,
        "takes a record, got (\"impact\": 3)"
    );
}

/// A config built in memory carries no compiled validator, and the shape check
/// then runs alone rather than refusing every value.
#[test]
fn a_config_without_a_compiled_validator_checks_the_shape_alone() {
    let field = typed(&json!({"type": "integer", "minimum": 1}));
    assert!(breaches(&machine(&config(field)), &HVal::Int(0)).is_empty());
}
