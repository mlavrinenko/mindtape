//! These tests exercise a malformed tree, an unknown name, a non-comparison
//! operator, the string escaping every literal shares, and the old-language
//! string call arms. The differential oracle keeps those arms until
//! `evalexpr` goes.

#![allow(clippy::unwrap_used)]

use evalexpr::{DefaultNumericTypes, Operator, build_operator_tree};

use super::helpers::{comparison_symbol, quoted};
use super::{Emitter, generate};
use crate::config::Config;
use crate::filter::Filter;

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
}

/// `source`'s generated old-language Typst, or the refusal generation raised.
fn generated(source: &str) -> Result<String, String> {
    generate(&Filter::parse(source).unwrap(), &Config::default())
        .map(|generated| generated.source)
        .map_err(|err| err.to_string())
}

/// The old-language emitter still reads the tags text and the estimate dict.
/// It still refuses every malformed string call by name. The native tests
/// leave these arms to the differential oracle until the old parser goes.
#[test]
fn the_old_path_still_generates_and_refuses_its_string_calls() {
    let tags = generated(r#"matches(tags, "^x")"#).unwrap();
    assert!(tags.contains("__mt_tags_text()"), "{tags}");
    let estimate = generated("has(estimate)").unwrap();
    assert!(estimate.contains("__mt_present_estimate("), "{estimate}");

    for (source, needle) in [
        (r#"contains("x", bogus)"#, "bogus"),
        (r#"starts_with("fix", bogus)"#, "starts_with"),
        ("starts_with(title, title)", "starts_with"),
        (r#"matches(title, "[")"#, "bad regex"),
        ("matches(title, kind)", "pattern"),
        ("in_dict(title, word(title, 1))", "quoted string"),
        (r#"in_dict("verb", word(title, 1))"#, "verb"),
        (r#"stale("many")"#, "whole number"),
        ("old() == \"x\"", "old() takes"),
        ("old(kind) == \"x\"", "double quotes"),
        (r#"old("derived.changes") != "x""#, "cannot know"),
        (r#"in_dict("mindtape-verbs", word(title))"#, "word()"),
        (
            r#"in_dict("mindtape-verbs", word(title, 0))"#,
            "counts from 1",
        ),
        (r#"in_dict("mindtape-verbs", has(title))"#, "not text"),
        (
            r#"in_dict("mindtape-verbs", title + id)"#,
            "expected a string",
        ),
    ] {
        let err = generated(source).unwrap_err();
        assert!(err.contains(needle), "{source}: {err}");
    }
}
