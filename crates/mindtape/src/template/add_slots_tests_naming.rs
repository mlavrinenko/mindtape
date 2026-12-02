//! Tests for the field values a stem template resolves: which the config
//! declares, and what `mt add` collected for each. Split out of
//! `add_slots_tests.rs` to keep that file under its line budget.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use crate::config::parse_config;
use crate::template::RawValue;

use super::template_fields;

/// A config declaring `x-kind` as a string and `x-tags` as a list of strings.
fn config() -> crate::config::Config {
    parse_config(
        "[tasks.fields.x-kind]\ntype = \"string\"\n\n\
         [tasks.fields.x-tags]\ntype = { type = \"array\", items = \"string\" }\n",
    )
    .unwrap()
}

/// A declared field resolves from the value `mt add` collected for it.
#[test]
fn a_collected_field_reaches_the_template() {
    let values = BTreeMap::from([("x-kind".to_owned(), RawValue::Str("fix".to_owned()))]);
    let fields = template_fields(&config(), &values);
    assert_eq!(fields.values.get("x-kind").map(String::as_str), Some("fix"));
}

/// A number and a bool reach the template as the text they spell.
#[test]
fn a_number_and_a_bool_reach_the_template_as_text() {
    let config = parse_config(
        "[tasks.fields.x-points]\ntype = \"integer\"\n\n\
         [tasks.fields.x-flag]\ntype = \"boolean\"\n",
    )
    .unwrap();
    let values = BTreeMap::from([
        ("x-points".to_owned(), RawValue::Int(3)),
        ("x-flag".to_owned(), RawValue::Bool(true)),
    ]);
    let fields = template_fields(&config, &values);
    assert_eq!(fields.values.get("x-points").map(String::as_str), Some("3"));
    assert_eq!(
        fields.values.get("x-flag").map(String::as_str),
        Some("true")
    );
}

/// A list field takes no single text value, so it stays out of the names a
/// template may use, and out of the values.
#[test]
fn a_list_field_is_no_template_name() {
    let values = BTreeMap::from([("x-tags".to_owned(), RawValue::List(vec!["a".to_owned()]))]);
    let fields = template_fields(&config(), &values);
    assert!(!fields.declared.contains("x-tags"));
    assert!(!fields.values.contains_key("x-tags"));
}

/// A declared field the caller didn't collect stays a name a template may use,
/// and its value is absent.
#[test]
fn an_uncollected_field_keeps_its_name() {
    let fields = template_fields(&config(), &BTreeMap::new());
    assert!(fields.declared.contains("x-kind"));
    assert!(fields.values.is_empty());
}

/// A value for a name the config doesn't declare never reaches the template.
#[test]
fn an_undeclared_value_stays_out() {
    let values = BTreeMap::from([("title".to_owned(), RawValue::Str("Fix it".to_owned()))]);
    let fields = template_fields(&config(), &values);
    assert!(!fields.values.contains_key("title"));
}
