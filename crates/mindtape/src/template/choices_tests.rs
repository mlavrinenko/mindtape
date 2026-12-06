//! Tests for reading a `choices: (...)` argument and rendering one entry back.
#![allow(clippy::unwrap_used)]

use crate::config::FieldLiteral;

use super::{literal_source, parse_literal_array};

#[test]
fn a_string_array_reads_as_strings() {
    assert_eq!(
        parse_literal_array(r#"("bug", "feat")"#),
        vec![
            FieldLiteral::Str("bug".to_owned()),
            FieldLiteral::Str("feat".to_owned())
        ]
    );
}

#[test]
fn a_number_array_keeps_each_number_s_own_type() {
    assert_eq!(
        parse_literal_array("(1, 2.5, 3)"),
        vec![
            FieldLiteral::Int(1),
            FieldLiteral::Float(2.5),
            FieldLiteral::Int(3)
        ]
    );
}

#[test]
fn a_bool_array_reads_as_bools() {
    assert_eq!(
        parse_literal_array("(true, false)"),
        vec![FieldLiteral::Bool(true), FieldLiteral::Bool(false)]
    );
}

/// A singleton array keeps its trailing comma, and a grouping paren reads as
/// the one literal it wraps.
#[test]
fn a_singleton_or_a_grouping_paren_reads_as_one_literal() {
    for source in ["(1,)", "(1)"] {
        assert_eq!(
            parse_literal_array(source),
            vec![FieldLiteral::Int(1)],
            "{source}"
        );
    }
}

#[test]
fn a_bare_literal_reads_as_a_one_entry_list() {
    assert_eq!(
        parse_literal_array(r#""only""#),
        vec![FieldLiteral::Str("only".to_owned())]
    );
}

#[test]
fn none_and_an_empty_array_read_as_no_choices() {
    assert!(parse_literal_array("none").is_empty());
    assert!(parse_literal_array("()").is_empty());
}

#[test]
fn an_entry_a_slot_cannot_render_drops_out() {
    assert_eq!(
        parse_literal_array("(1, 12pt, ..rest, (a: 1), 2)"),
        vec![FieldLiteral::Int(1), FieldLiteral::Int(2)]
    );
}

#[test]
fn an_escaped_string_reads_unescaped() {
    assert_eq!(
        parse_literal_array(r#"("a\"b", "c\\d")"#),
        vec![
            FieldLiteral::Str("a\"b".to_owned()),
            FieldLiteral::Str("c\\d".to_owned())
        ]
    );
}

#[test]
fn a_string_renders_quoted_and_a_number_bare() {
    assert_eq!(literal_source(&FieldLiteral::Str("a".to_owned())), r#""a""#);
    assert_eq!(literal_source(&FieldLiteral::Int(3)), "3");
    assert_eq!(literal_source(&FieldLiteral::Float(1.5)), "1.5");
    assert_eq!(literal_source(&FieldLiteral::Float(2.0)), "2");
    assert_eq!(literal_source(&FieldLiteral::Bool(true)), "true");
}

/// A list and a record render as the Typst source a task file writes.
#[test]
fn a_list_and_a_record_render_as_typst_source() {
    assert_eq!(
        literal_source(&FieldLiteral::List(vec![
            FieldLiteral::Int(1),
            FieldLiteral::Str("two".to_owned())
        ])),
        r#"(1, "two")"#
    );
    assert_eq!(
        literal_source(&FieldLiteral::Record(std::collections::BTreeMap::from([(
            "impact".to_owned(),
            FieldLiteral::Int(3)
        )]))),
        r#"("impact": 3)"#
    );
}

#[test]
fn a_quote_in_a_string_renders_escaped() {
    assert_eq!(
        literal_source(&FieldLiteral::Str("a\"b".to_owned())),
        r#""a\"b""#
    );
}

/// A source with no expression at all reads as no choices.
#[test]
fn an_empty_source_reads_as_no_choices() {
    assert!(parse_literal_array("").is_empty());
}
