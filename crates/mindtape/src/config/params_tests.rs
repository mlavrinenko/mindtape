#![allow(clippy::unwrap_used)]

use super::{CallError, rewrite_calls};
use crate::filter::Filter;

/// `expr` with every `param()` call naming `p` replaced by `7`.
fn rewrite(expr: &str) -> Result<String, CallError> {
    rewrite_calls(expr, true, |name| (name == "p").then(|| "7".to_owned()))
}

/// `expr` in Typst, where a hyphen around a value separates subtraction.
fn rewrite_typst(expr: &str) -> Result<String, CallError> {
    rewrite_calls(expr, false, |name| (name == "p").then(|| "7".to_owned()))
}

#[test]
fn a_typst_formula_spaces_a_hyphen_around_param_as_subtraction() {
    for (expr, expected) in [
        ("ease-param(\"p\")", "ease - 7"),
        ("param(\"p\")-ease", "7 -ease"),
    ] {
        assert_eq!(rewrite_typst(expr).unwrap(), expected, "{expr}");
    }
}

#[test]
fn a_call_with_spaces_around_its_argument_is_rewritten() {
    assert_eq!(rewrite("x <= param ( \"p\" ) + 1").unwrap(), "x <= 7 + 1");
}

#[test]
fn a_longer_name_holding_param_is_no_call() {
    for expr in [
        "my-param(\"p\")",
        "x.param(\"p\")",
        "params(\"p\")",
        "_param(\"p\")",
    ] {
        assert_eq!(rewrite(expr).unwrap(), expr);
    }
}

#[test]
fn a_call_after_a_number_and_a_minus_is_a_call() {
    assert_eq!(rewrite("5-param(\"p\")").unwrap(), "5-7");
}

#[test]
fn a_bare_param_with_no_parenthesis_is_a_field() {
    assert_eq!(rewrite("param == 3").unwrap(), "param == 3");
}

#[test]
fn an_escaped_quote_inside_a_string_keeps_the_string_open() {
    let expr = r#"title == "a \" param(\"p\")" && param("p")"#;
    assert_eq!(
        rewrite(expr).unwrap(),
        r#"title == "a \" param(\"p\")" && 7"#
    );
}

#[test]
fn a_call_that_is_not_one_quoted_name_is_malformed() {
    for expr in ["param(p)", "param(\"p\"", "param(\"p\", 2)", "param(\"p"] {
        assert_eq!(rewrite(expr), Err(CallError::Malformed), "{expr}");
    }
}

#[test]
fn an_unknown_name_is_reported_with_its_escapes_read() {
    assert_eq!(
        rewrite(r#"param("q\"")"#),
        Err(CallError::Unknown("q\"".to_owned()))
    );
}

#[test]
fn a_string_literal_parses_back_as_the_same_string() {
    let literal = super::literal(&toml::Value::String(r#"a "b" \ c"#.to_owned()));
    let filter = Filter::parse(&format!("title == {literal}")).unwrap();
    let task = crate::model::Task {
        title: r#"a "b" \ c"#.to_owned(),
        ..crate::model::Task::default()
    };
    assert!(
        filter
            .matches(&task, &crate::config::Config::default())
            .unwrap()
    );
}

#[test]
fn a_hyphen_before_another_hyphen_joins_no_name() {
    assert_eq!(rewrite("x--param(\"p\")").unwrap(), "x--7");
}

#[test]
fn a_string_array_at_a_named_step_holds_no_expression() {
    let mut layer: toml::Table = toml::from_str("[tasks]\nroots = ['param(\"p\")']\n").unwrap();
    super::refuse_param_calls(&mut layer).unwrap();
}

#[test]
fn an_array_where_a_table_belongs_is_not_stepped_into_by_name() {
    let text = "tasks = [{ x = { when = 'param(\"p\")' } }]\n";
    let mut layer: toml::Table = toml::from_str(text).unwrap();
    super::refuse_param_calls(&mut layer).unwrap();
}
