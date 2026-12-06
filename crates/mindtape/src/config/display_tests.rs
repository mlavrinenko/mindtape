#![allow(clippy::unwrap_used)]

use super::DisplayRule;
use crate::config::parse_config;
use crate::model::fields::FieldValue;

/// A config declaring `x-difficulty` with `display` rules.
fn config(display: &str) -> crate::config::Config {
    parse_config(&format!(
        r#"
[tasks.fields.x-difficulty]
type = {{ type = "integer", minimum = 0, maximum = 9 }}
display = {display}
"#
    ))
    .unwrap()
}

fn rule<'a>(config: &'a crate::config::Config, value: &FieldValue) -> Option<&'a DisplayRule> {
    config
        .tasks
        .fields
        .get("x-difficulty")
        .unwrap()
        .display_for(value)
}

#[test]
fn a_rule_without_when_matches_every_value() {
    let config = config(r#"[{ value = "any" }]"#);
    assert_eq!(rule(&config, &FieldValue::Num(2.0)).unwrap().value, "any");
    assert_eq!(
        rule(&config, &FieldValue::Str("text".to_owned()))
            .unwrap()
            .value,
        "any"
    );
}

#[test]
fn a_numeric_when_selects_its_band() {
    let config = config(
        r#"[
  { when = "value < 3", value = "junior", color = "green" },
  { when = "value < 6", value = "mid" },
  { value = "senior" },
]"#,
    );
    assert_eq!(
        rule(&config, &FieldValue::Num(2.0)).unwrap().value,
        "junior"
    );
    assert_eq!(rule(&config, &FieldValue::Num(4.0)).unwrap().value, "mid");
    assert_eq!(
        rule(&config, &FieldValue::Num(9.0)).unwrap().value,
        "senior"
    );
}

#[test]
fn a_string_when_compares_lexicographically() {
    let config = config(
        r#"[
  { when = "value < \"m\"", value = "first half" },
  { value = "second half" },
]"#,
    );
    assert_eq!(
        rule(&config, &FieldValue::Str("alpha".to_owned()))
            .unwrap()
            .value,
        "first half"
    );
    assert_eq!(
        rule(&config, &FieldValue::Str("zulu".to_owned()))
            .unwrap()
            .value,
        "second half"
    );
}

#[test]
fn the_first_matching_rule_wins() {
    let config = config(
        r#"[
  { when = "value >= 0", value = "first" },
  { value = "second" },
]"#,
    );
    assert_eq!(rule(&config, &FieldValue::Num(1.0)).unwrap().value, "first");
}

#[test]
fn a_missing_value_matches_no_rule() {
    let config = config(r#"[{ value = "any" }]"#);
    assert!(rule(&config, &FieldValue::Missing).is_none());
}

#[test]
fn a_negative_literal_compares() {
    let config = config(
        r#"[
  { when = "value < -1", value = "below" },
  { value = "above" },
]"#,
    );
    assert_eq!(
        rule(&config, &FieldValue::Num(-2.0)).unwrap().value,
        "below"
    );
    assert_eq!(rule(&config, &FieldValue::Num(0.0)).unwrap().value, "above");
}

/// The config error `when` raises, as text.
fn config_error(when: &str) -> String {
    let config = config(&format!(r#"[{{ when = "{when}", value = "x" }}]"#));
    config.validate().unwrap_err().to_string()
}

#[test]
fn a_name_other_than_value_is_a_config_error() {
    let error = config_error("difficulty < 3");
    assert!(
        error.contains("a display rule reads `value`, not `difficulty`"),
        "{error}"
    );
}

#[test]
fn a_when_outside_the_language_is_a_config_error() {
    for (when, expected) in [
        ("len(value) < 3", "a display rule has no functions"),
        ("value + 1 > 2", "isn't an operator a display rule has"),
    ] {
        let error = config_error(when);
        assert!(error.contains(expected), "{when}: {error}");
    }
}

#[test]
fn a_malformed_when_is_a_config_error() {
    let error = config_error("value <");
    assert!(error.contains("display[0].when"), "{error}");
}

#[test]
fn validate_display_names_the_rule() {
    let config = config(
        r#"[
  { when = "value < 3", value = "junior" },
  { when = "other < 3", value = "broken" },
]"#,
    );
    let error = config.validate().unwrap_err().to_string();
    assert!(
        error.contains("tasks.fields.x-difficulty.display[1].when"),
        "{error}"
    );
}

#[test]
fn a_boolean_literal_selects_every_value_or_none() {
    let any = config(r#"[{ when = "true", value = "any" }]"#);
    assert_eq!(rule(&any, &FieldValue::Num(2.0)).unwrap().value, "any");
    let none = config(r#"[{ when = "false", value = "none" }]"#);
    assert!(rule(&none, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn a_bare_value_matches_nothing() {
    let config = config(r#"[{ when = "value", value = "bare" }]"#);
    assert!(rule(&config, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn a_boolean_literal_compares_as_text() {
    let config = config(r#"[{ when = "value == true", value = "yes" }]"#);
    assert_eq!(
        rule(&config, &FieldValue::Str("true".to_owned()))
            .unwrap()
            .value,
        "yes"
    );
    assert!(rule(&config, &FieldValue::Str("false".to_owned())).is_none());
}

#[test]
fn a_float_literal_compares() {
    let config = config(r#"[{ when = "value == 1.5", value = "half" }]"#);
    assert_eq!(rule(&config, &FieldValue::Num(1.5)).unwrap().value, "half");
    assert!(rule(&config, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn a_negated_string_matches_nothing() {
    let config = config(r#"[{ when = "-value < 0", value = "negative" }]"#);
    assert!(rule(&config, &FieldValue::Str("text".to_owned())).is_none());
}

#[test]
fn a_comparison_as_an_operand_matches_nothing() {
    let config = config(r#"[{ when = "(value < 3) == true", value = "nested" }]"#);
    assert!(rule(&config, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn a_bare_number_matches_nothing() {
    let config = config(r#"[{ when = "3", value = "bare" }]"#);
    assert!(rule(&config, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn an_empty_tuple_literal_is_a_config_error() {
    let error = config_error("value == ()");
    assert!(error.contains("display[0].when"), "{error}");
}

#[test]
fn a_tuple_literal_matches_nothing() {
    let config = config(r#"[{ when = "value == (1, 2)", value = "tuple" }]"#);
    assert!(rule(&config, &FieldValue::Num(2.0)).is_none());
}

#[test]
fn a_tuple_literal_is_not_a_comparable_literal() {
    let tuple = evalexpr::Value::Tuple(vec![evalexpr::Value::Int(1)]);
    assert!(super::literal(&tuple).is_err());
}
