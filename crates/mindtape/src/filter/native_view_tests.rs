//! The view-call rewriter and its literal reader, exercised directly: the
//! branches a config-driven view cannot easily spell.

use crate::config::Config;

use super::{literal_view_call, rewrite_view_calls};

/// The literal view call at the start of `source`.
fn literal(source: &str) -> Option<(String, usize)> {
    let chars: Vec<char> = source.chars().collect();
    literal_view_call(&chars, 0)
}

fn config(names: &[&str]) -> Config {
    let mut config = Config::default();
    for name in names {
        config.views.insert((*name).to_owned(), Default::default());
    }
    config
}

#[test]
fn a_literal_call_becomes_the_view_function() {
    let config = config(&["a"]);
    assert_eq!(
        rewrite_view_calls("in_view(\"a\") and title != none", &config),
        "__mt_view_0() and title != none"
    );
}

#[test]
fn a_string_and_a_line_comment_keep_their_text() {
    let config = config(&["a", "b"]);
    let source = "title.contains(\"in_view(\\\"a\\\")\") // in_view(\"b\")";
    assert_eq!(
        rewrite_view_calls(source, &config),
        "title.contains(\"in_view(\\\"a\\\")\") // in_view(\"b\")"
    );
}

#[test]
fn a_block_comment_keeps_its_text_even_when_nested() {
    let config = config(&["a"]);
    let source = "/* outer /* inner */ in_view(\"a\") */";
    assert_eq!(rewrite_view_calls(source, &config), source);
}

#[test]
fn a_literal_reader_skips_whitespace_around_the_name() {
    assert_eq!(literal(" (  \"a\"  )tail"), Some(("a".to_owned(), 10)));
}

#[test]
fn a_non_parenthesised_reference_is_not_a_view_call() {
    assert_eq!(literal(" title"), None);
}

#[test]
fn a_non_string_argument_is_not_a_view_call() {
    assert_eq!(literal(" (name)"), None);
}

#[test]
fn a_call_without_a_closing_parenthesis_is_not_a_view_call() {
    assert_eq!(literal(" (\"a\""), None);
}
