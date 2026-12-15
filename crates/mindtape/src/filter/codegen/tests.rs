//! These tests exercise a malformed tree, an unknown name, a non-comparison
//! operator, the string escaping every literal shares, and the old-language
//! string call arms. The differential oracle keeps those arms until
//! `evalexpr` goes.

#![allow(clippy::unwrap_used)]

use evalexpr::{DefaultNumericTypes, Operator, build_operator_tree};

use super::helpers::{comparison_symbol, non_boolean_error, quoted};
use super::{Emitter, generate};
use crate::config::Config;
use crate::filter::Filter;

#[test]
fn an_unknown_non_boolean_call_is_refused() {
    let err = non_boolean_error("bogus");
    assert!(err.to_string().contains("not a condition"), "{err}");
}

fn tree(source: &str) -> evalexpr::Node<DefaultNumericTypes> {
    build_operator_tree(source).unwrap()
}

fn emitter(config: &Config) -> Emitter<'_> {
    Emitter {
        config,
        dyns: Vec::new(),
        depth: 0,
    }
}

#[test]
fn a_root_without_one_child_is_incomplete() {
    let config = Config::default();
    let mut node = tree("true");
    node.children_mut().clear();
    assert!(emitter(&config).bool(&node, "task").is_err());
}

#[test]
fn a_not_without_one_child_is_incomplete() {
    let config = Config::default();
    let mut node = tree("true");
    node.children_mut().clear();
    *node.operator_mut() = Operator::Not;
    assert!(emitter(&config).bool(&node, "task").is_err());
}

#[test]
fn an_operator_with_no_symbol_names_that_absence() {
    let config = Config::default();
    let mut node = tree("true");
    *node.operator_mut() = Operator::VariableIdentifierWrite {
        identifier: "rate".to_owned(),
    };
    let err = emitter(&config).bool(&node, "task").unwrap_err();
    assert!(err.to_string().contains("doesn't have"), "{err}");
}

#[test]
fn a_bare_field_in_boolean_position_is_refused() {
    let err = Emitter::bare_bool("title").unwrap_err();
    assert!(err.to_string().contains("not a condition"), "{err}");
}

#[test]
fn a_touch_call_generates_a_dynamic_value() {
    assert!(generated("touches(\"src/lib.rs\")").is_ok());
}

#[test]
fn a_clock_call_in_boolean_position_is_refused() {
    let err = generated("now()").unwrap_err();
    assert!(err.contains("unknown function"), "{err}");
}

#[test]
fn date_and_comparison_call_errors_keep_their_examples() {
    for (source, needle) in [
        ("date() == \"x\"", "takes one field"),
        ("date(1 + 2) == \"x\"", "date():"),
        ("title == stale(30)", "can't be a comparison value"),
    ] {
        let err = generated(source).unwrap_err();
        assert!(err.contains(needle), "{source}: {err}");
    }
}

#[test]
fn a_boolean_call_with_an_unknown_name_reaches_the_fallback() {
    let config = Config::default();
    let node = tree("bogus(1)");
    let err = emitter(&config)
        .call_bool("bogus", &node, "task")
        .unwrap_err();
    assert!(err.to_string().contains("bogus"), "{err}");
}

#[test]
fn a_non_comparison_operator_has_no_symbol() {
    assert_eq!(comparison_symbol(&Operator::Add), None);
}

#[test]
fn quoted_escapes_control_characters() {
    assert_eq!(quoted("a\nb\rc\td\\\"e"), "\"a\\nb\\rc\\td\\\\\\\"e\"");
}

#[test]
fn a_match_all_filter_generates_true() {
    let generated = generate(&Filter::parse("").unwrap(), &Config::default()).unwrap();
    assert_eq!(generated.source, "true");
    assert!(Filter::parse_old("").unwrap().tree().is_none());
}

/// `source`'s generated old-language Typst, or the refusal generation raised.
fn generated(source: &str) -> Result<String, String> {
    generate(&Filter::parse_old(source).unwrap(), &Config::default())
        .map(|generated| generated.source)
        .map_err(|err| err.to_string())
}

/// The old-language emitter still reads the value calls and refuses every
/// malformed one by name. A retired helper word reads as an unknown function.
#[test]
fn the_old_path_still_generates_and_refuses_its_value_calls() {
    for (source, needle) in [
        (r#"stale("many")"#, "whole number"),
        ("old() == \"x\"", "old() takes"),
        ("old(kind) == \"x\"", "double quotes"),
        (r#"old("derived.changes") != "x""#, "cannot know"),
    ] {
        let err = generated(source).unwrap_err();
        assert!(err.contains(needle), "{source}: {err}");
    }
    for retired in [
        "has(title)",
        "miss(title)",
        "has_tag(\"x\")",
        "has_link(\"x\")",
        "contains(\"x\")",
        "starts_with(\"x\", title)",
        "matches(title, \"x\")",
        "word(title, 1)",
        "len(tags)",
        "in_dict(\"verbs\", title)",
        "count(status == \"wip\")",
    ] {
        let err = generated(retired).unwrap_err();
        assert!(err.contains("unknown function"), "{retired}: {err}");
    }
}
