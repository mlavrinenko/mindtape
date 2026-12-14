//! These tests exercise a malformed tree, an unknown name, a non-comparison
//! operator, and the string escaping every literal shares.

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
