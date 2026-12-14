#![allow(clippy::unwrap_used)]

use typst::foundations::Value;

use super::DisplayRule;
use crate::config::{Config, parse_config};
use crate::expr::Compiled;
use crate::model::fields::FieldValue;

/// A config declaring `x-difficulty` with `display` rules.
fn config(display: &str) -> Config {
    parse_config(&format!(
        r#"
[tasks.fields.x-difficulty]
type = {{ type = "integer", minimum = 0, maximum = 9 }}
display = {display}
"#
    ))
    .unwrap()
}

/// A config declaring `x-due` as a date with `display` rules.
fn dated_config(display: &str) -> Config {
    parse_config(&format!(
        r#"
[tasks.fields.x-due]
type = "date"
display = {display}
"#
    ))
    .unwrap()
}

/// A config declaring `x-reviewed` as a date-time with `display` rules.
fn timestamped_config(display: &str) -> Config {
    parse_config(&format!(
        r#"
[tasks.fields.x-reviewed]
type = {{ type = "string", format = "date-time" }}
display = {display}
"#
    ))
    .unwrap()
}

/// The rule `field` selects for `value` on a task whose terminal state is
/// `terminal`.
fn rule_on<'a>(
    config: &'a Config,
    field: &str,
    value: &FieldValue,
    terminal: bool,
) -> Option<&'a DisplayRule> {
    config
        .tasks
        .fields
        .get(field)
        .unwrap()
        .display_for(value, terminal)
}

/// The text `x-difficulty`'s first matching rule shows for `value`, or `None`
/// when no rule matches or the rule keeps the raw cell text.
fn shown<'a>(config: &'a Config, value: &FieldValue) -> Option<&'a str> {
    rule_on(config, "x-difficulty", value, false).and_then(|rule| rule.value.as_deref())
}

/// The text `x-due`'s first matching rule shows for `value`.
fn due_shown<'a>(config: &'a Config, value: &FieldValue) -> Option<&'a str> {
    rule_on(config, "x-due", value, false).and_then(|rule| rule.value.as_deref())
}

/// The color `x-due`'s first matching rule takes for `value` on a task whose
/// terminal state is `terminal`.
fn due_color<'a>(config: &'a Config, value: &FieldValue, terminal: bool) -> Option<&'a str> {
    rule_on(config, "x-due", value, terminal).and_then(|rule| rule.color.as_deref())
}

/// The text `x-difficulty`'s first matching rule shows for `value`, on a config
/// declaring `display`.
fn shown_with(display: &str, value: &FieldValue) -> Option<String> {
    shown(&config(display), value).map(str::to_owned)
}

/// Assert that `display` leaves `value` unmatched.
fn shows_nothing(display: &str, value: &FieldValue) {
    assert!(shown(&config(display), value).is_none(), "{value:?}");
}

/// Assert that `display` shows `expected` for every `(value, expected)` pair.
fn assert_bands(display: &str, cases: &[(FieldValue, &str)]) {
    for (value, expected) in cases {
        assert_eq!(
            shown_with(display, value).as_deref(),
            Some(*expected),
            "{value:?}"
        );
    }
}

#[test]
fn a_rule_without_when_matches_every_value() {
    assert_bands(
        r#"[{ value = "any" }]"#,
        &[
            (FieldValue::Num(2.0), "any"),
            (FieldValue::Str("text".to_owned()), "any"),
        ],
    );
}

#[test]
fn a_numeric_when_selects_its_band() {
    assert_bands(
        r#"[
  { when = "value < 3", value = "junior", color = "green" },
  { when = "value < 6", value = "mid" },
  { value = "senior" },
]"#,
        &[
            (FieldValue::Num(2.0), "junior"),
            (FieldValue::Num(4.0), "mid"),
            (FieldValue::Num(9.0), "senior"),
        ],
    );
}

#[test]
fn a_string_when_compares_lexicographically() {
    assert_bands(
        r#"[
  { when = "value < \"m\"", value = "first half" },
  { value = "second half" },
]"#,
        &[
            (FieldValue::Str("alpha".to_owned()), "first half"),
            (FieldValue::Str("zulu".to_owned()), "second half"),
        ],
    );
}

#[test]
fn the_first_matching_rule_wins() {
    let display = r#"[
  { when = "value >= 0", value = "first" },
  { value = "second" },
]"#;
    assert_eq!(
        shown_with(display, &FieldValue::Num(1.0)).as_deref(),
        Some("first")
    );
}

#[test]
fn a_missing_value_matches_no_rule() {
    let config = config(r#"[{ when = "value == none", value = "any" }]"#);
    config.validate().unwrap();
    assert!(rule_on(&config, "x-difficulty", &FieldValue::Missing, false).is_none());
}

#[test]
fn a_negative_literal_compares() {
    assert_bands(
        r#"[
  { when = "value < -1", value = "below" },
  { value = "above" },
]"#,
        &[
            (FieldValue::Num(-2.0), "below"),
            (FieldValue::Num(0.0), "above"),
        ],
    );
}

/// The config error `when` raises, as text.
fn config_error(when: &str) -> String {
    let quoted = when.replace('"', "\\\"");
    let config = config(&format!(r#"[{{ when = "{quoted}", value = "x" }}]"#));
    config.validate().unwrap_err().to_string()
}

#[test]
fn a_name_other_than_value_or_terminal_is_a_config_error() {
    let error = config_error("difficulty < 3");
    assert!(
        error.contains("tasks.fields.x-difficulty.display[0].when"),
        "{error}"
    );
    assert!(error.contains("unknown variable: difficulty"), "{error}");
}
#[test]
fn a_when_outside_the_language_is_a_config_error() {
    for (when, expected) in [
        ("len(value) < 3", "unknown variable: len"),
        ("value < 3 && true", "&"),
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
    let field = config(
        r#"[{ when = "value < 3", value = "junior" }, { when = "other < 3", value = "broken" }]"#,
    );
    let error = field.validate().unwrap_err().to_string();
    assert!(
        error.contains("tasks.fields.x-difficulty.display[1].when"),
        "{error}"
    );
    let collector = collector_config(
        r#"[{ when = "value <= 2", value = "low" }, { when = "other <= 2", value = "broken" }]"#,
    );
    let error = collector.validate().unwrap_err().to_string();
    assert!(
        error.contains("tasks.collectors.priority.display[1].when"),
        "{error}"
    );
}
#[test]
fn a_boolean_literal_selects_every_value_or_none() {
    let any = config(r#"[{ when = "true", value = "any" }]"#);
    assert_eq!(shown(&any, &FieldValue::Num(2.0)), Some("any"));
    let none = config(r#"[{ when = "false", value = "none" }]"#);
    assert!(shown(&none, &FieldValue::Num(2.0)).is_none());
}
#[test]
fn a_bare_value_matches_nothing() {
    shows_nothing(
        r#"[{ when = "value", value = "bare" }]"#,
        &FieldValue::Num(2.0),
    );
}
#[test]
fn a_boolean_literal_compares_only_with_a_boolean() {
    let config = config(r#"[{ when = "value == true", value = "yes" }]"#);
    assert!(shown(&config, &FieldValue::Str("true".to_owned())).is_none());
    assert!(shown(&config, &FieldValue::Str("false".to_owned())).is_none());
    let boolean = boolean_config(r#"[{ when = "value == true", value = "yes" }]"#);
    assert_eq!(
        approved_shown(&boolean, &FieldValue::Bool(true)),
        Some("yes")
    );
}
#[test]
fn a_float_literal_compares() {
    let display = r#"[{ when = "value == 1.5", value = "half" }]"#;
    assert_eq!(
        shown_with(display, &FieldValue::Num(1.5)).as_deref(),
        Some("half")
    );
    assert!(shown_with(display, &FieldValue::Num(2.0)).is_none());
}
#[test]
fn a_negated_string_matches_nothing() {
    shows_nothing(
        r#"[{ when = "-value < 0", value = "negative" }]"#,
        &FieldValue::Str("text".to_owned()),
    );
}
#[test]
fn a_comparison_as_an_operand_compares() {
    let config = config(r#"[{ when = "(value < 3) == true", value = "nested" }]"#);
    config.validate().unwrap();
    assert_eq!(shown(&config, &FieldValue::Num(2.0)), Some("nested"));
    assert!(shown(&config, &FieldValue::Num(5.0)).is_none());
}
#[test]
fn a_bare_number_matches_nothing() {
    shows_nothing(r#"[{ when = "3", value = "bare" }]"#, &FieldValue::Num(2.0));
}
#[test]
fn an_empty_tuple_literal_matches_nothing() {
    let config = config(r#"[{ when = "value == ()", value = "empty" }]"#);
    config.validate().unwrap();
    assert!(shown(&config, &FieldValue::Num(2.0)).is_none());
}
#[test]
fn a_tuple_literal_matches_nothing() {
    shows_nothing(
        r#"[{ when = "value == (1, 2)", value = "tuple" }]"#,
        &FieldValue::Num(2.0),
    );
}
#[test]
fn a_tuple_literal_is_not_a_comparable_literal() {
    shows_nothing(
        r#"[{ when = "value == (1,)", value = "tuple" }]"#,
        &FieldValue::Num(1.0),
    );
}
// --- the clock and the terminal flag
// (`truth/tasks/2026-12/let-a-display-rule-read-the-clock.typ`) --

/// The Typst value `source` evaluates to.
fn evaluated(source: &str) -> Value {
    let mut query = Compiled::new(source, &[]).unwrap();
    query.call(&[]).unwrap()
}

#[test]
fn a_calendar_span_resolves_to_a_date_and_a_clock_span_to_a_timestamp() {
    let Value::Datetime(days) = evaluated("datetime.today() - duration(days: 7)") else {
        panic!("a calendar span is a datetime")
    };
    assert_eq!(days.hour(), None, "expected a date, got {days:?}");
    let Value::Datetime(hours) = evaluated("datetime.today() - duration(hours: 3)") else {
        panic!("a clock span is a datetime")
    };
    assert!(
        hours.hour().is_some(),
        "expected a timestamp, got {hours:?}"
    );
}
#[test]
fn a_clock_call_selects_by_the_date_it_resolves_to() {
    let config = dated_config(
        r#"[
  { when = "value < datetime.today() - duration(days: 7)", color = "red" },
  { when = "value < datetime.today()", color = "yellow" },
]"#,
    );
    let cases = [
        (crate::date::days_ago_iso(8), Some("red")),
        (crate::date::days_ago_iso(6), Some("yellow")),
        (crate::date::today_iso(), None),
    ];
    for (date, expected) in cases {
        let value = FieldValue::Str(date.clone());
        assert_eq!(due_color(&config, &value, false), expected, "{date}");
    }
}
#[test]
fn a_rule_without_value_keeps_the_cell_text() {
    let config = dated_config(r#"[{ when = "value < datetime.today()", color = "red" }]"#);
    let value = FieldValue::Str(crate::date::days_ago_iso(1));
    assert_eq!(due_shown(&config, &value), None);
    assert_eq!(due_color(&config, &value, false), Some("red"));
}
#[test]
fn a_terminal_task_skips_a_rule_that_reads_terminal() {
    let config = dated_config(
        r#"[
  { when = "value < datetime.today() - duration(days: 7) and not terminal", color = "red" },
  { when = "value < datetime.today() and not terminal", color = "yellow" },
]"#,
    );
    let value = FieldValue::Str(crate::date::days_ago_iso(8));
    assert_eq!(due_color(&config, &value, true), None);
    assert_eq!(due_color(&config, &value, false), Some("red"));
}
#[test]
fn a_terminal_rule_needs_no_date() {
    let config = config(r#"[{ when = "not terminal", color = "red" }]"#);
    let value = FieldValue::Num(2.0);
    assert!(rule_on(&config, "x-difficulty", &value, false).is_some());
    assert!(rule_on(&config, "x-difficulty", &value, true).is_none());
}
/// A `date-time` field is a date format too, so a clock expression on it is not
/// a config error. It compares as an instant, so a review in 2000 is before the
/// threshold and one in 2999 is not. Both sides spell a date that never moves,
/// so the assertion does not depend on the hour the suite runs at.
#[test]
fn a_clock_call_on_a_date_time_field_compares_as_an_instant() {
    let config = timestamped_config(
        r#"[{ when = "value < datetime.today() - duration(hours: 1)", color = "red" }]"#,
    );
    config.validate().unwrap();
    let rule = |value: &str| {
        config
            .tasks
            .fields
            .get("x-reviewed")
            .unwrap()
            .display_for(&FieldValue::Str(value.to_owned()), false)
            .and_then(|rule| rule.color.as_deref())
    };
    assert_eq!(rule("2000-01-01T08:00:00"), Some("red"));
    assert_eq!(rule("2999-01-01T00:00:00"), None);
}
#[test]
fn a_clock_call_on_a_non_date_field_is_a_config_error() {
    for when in [
        "value < datetime.today()",
        "value < datetime.today() - duration(days: 1)",
    ] {
        let error = config_error(when);
        assert!(
            error.contains("tasks.fields.x-difficulty.display[0].when"),
            "{when}: {error}"
        );
        assert!(
            error.contains("`datetime` compares a date"),
            "{when}: {error}"
        );
    }
}
#[test]
fn a_clock_call_on_a_non_date_collector_is_a_config_error() {
    let config = collector_config(r#"[{ when = "value < datetime.today()", color = "red" }]"#);
    let error = config.validate().unwrap_err().to_string();
    assert!(
        error.contains("tasks.collectors.priority.display[0].when"),
        "{error}"
    );
}
/// A config declaring the `priority` collector with `display` rules.
fn collector_config(display: &str) -> Config {
    parse_config(&format!(
        r#"
[[tasks.collectors]]
name = "priority"
when = "false"
query = {{ section = "Changes", pattern = "x" }}
returns = {{ type = "integer", minimum = 0, maximum = 9 }}
display = {display}
"#
    ))
    .unwrap()
}
/// The rule the `priority` collector selects for `value`.
fn collector_rule<'a>(config: &'a Config, value: &FieldValue) -> Option<&'a DisplayRule> {
    config
        .tasks
        .collectors
        .first()
        .unwrap()
        .display_for(value, false)
}
#[test]
fn a_collector_rule_labels_its_band() {
    let config = collector_config(
        r#"[
  { when = "value <= 2", value = "low", color = "green" },
  { when = "value <= 6", value = "normal", color = "yellow" },
  { when = "value <= 9", value = "high", color = "red" },
]"#,
    );
    for (value, expected) in [(1.0, "low"), (6.0, "normal"), (9.0, "high")] {
        let rule = collector_rule(&config, &FieldValue::Num(value)).unwrap();
        assert_eq!(rule.value.as_deref(), Some(expected), "{value}");
    }
    assert!(collector_rule(&config, &FieldValue::Num(10.0)).is_none());
}
#[test]
fn a_missing_value_matches_no_collector_rule() {
    let config = collector_config(r#"[{ value = "any" }]"#);
    assert!(collector_rule(&config, &FieldValue::Missing).is_none());
}
/// A config declaring `x-approved` as a boolean with `display` rules.
fn boolean_config(display: &str) -> Config {
    parse_config(&format!(
        r#"
[tasks.fields.x-approved]
type = "boolean"
display = {display}
"#
    ))
    .unwrap()
}
/// The text `x-approved`'s first matching rule shows for `value`.
fn approved_shown<'a>(config: &'a Config, value: &FieldValue) -> Option<&'a str> {
    rule_on(config, "x-approved", value, false).and_then(|rule| rule.value.as_deref())
}
/// A boolean rule reads `value` as a boolean, so one rule pair tells a ready
/// task from a blocked one without a label.
#[test]
fn a_boolean_value_selects_a_rule_on_true_and_false() {
    let config = boolean_config(
        r#"[
            { when = "value == true", value = "ready", color = "green" },
            { when = "value == false", value = "blocked", color = "red" },
        ]"#,
    );
    assert_eq!(
        approved_shown(&config, &FieldValue::Bool(true)),
        Some("ready")
    );
    assert_eq!(
        approved_shown(&config, &FieldValue::Bool(false)),
        Some("blocked")
    );
}
/// A boolean value is a `bool`, so a quoted word is text, not the value.
#[test]
fn a_boolean_rule_does_not_read_a_quoted_boolean() {
    let config = boolean_config(r#"[{ when = "value == \"true\"", value = "ready" }]"#);
    assert_eq!(approved_shown(&config, &FieldValue::Bool(true)), None);
    assert_eq!(
        approved_shown(&config, &FieldValue::Str("true".to_owned())),
        Some("ready")
    );
}
