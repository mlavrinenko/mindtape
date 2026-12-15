//! Regression tests for the board's Typst `hide` surface. Only plain-identifier
//! column names bind. Field and method names never read a cell. The load-time
//! probe uses representative cells and rejects runtime errors.

use super::Cell;
use super::tests::{hide_board, mentions, top_cell};
use crate::at::{AtConfig, AtError};

#[test]
fn non_identifier_column_names_do_not_break_an_unrelated_hide() {
    for name in ["(x, y)", "x = none", "123", "let", "none", "true"] {
        let board = hide_board(
            "other == 0",
            &[(name, "filter", ""), ("other", "filter", "")],
        );
        assert!(board.hides(&[Cell::Count(1), Cell::Count(0)]), "{name}");
        assert!(!board.hides(&[Cell::Count(1), Cell::Count(1)]), "{name}");
    }
}

#[test]
fn a_hide_referencing_a_pattern_column_reports_an_unknown_name() {
    for name in ["(x, y)", "x = none"] {
        let toml = format!(
            "[board]\nhide = \"x == 0\"\n\
             [[board.columns]]\nname = {name:?}\nfilter = \"\"\n"
        );
        match AtConfig::parse(&toml) {
            Err(AtError::Board { message, .. }) => {
                mentions(&message, &["hide: unknown variable: x (line 1, column 1)"]);
            }
            other => panic!("expected a board error, got {other:?}"),
        }
    }
}

#[test]
fn a_literal_column_name_stays_unbound() {
    for name in ["true", "none"] {
        let hide = format!("{name} == {name}");
        let board = hide_board(&hide, &[(name, "filter", "")]);
        assert!(
            board.hides(&[Cell::Failed("column 'x': boom".to_owned())]),
            "{name}"
        );
    }
}

#[test]
fn method_and_field_names_do_not_read_failed_columns() {
    for name in ["len", "contains", "at", "today", "weekday"] {
        let hide = match name {
            "len" => "\"x\".len() > 0",
            "contains" => "\"abc\".contains(\"a\")",
            "at" => "\"abc\".at(0) == \"a\"",
            _ => "datetime.today().weekday() > 0",
        };
        let board = hide_board(hide, &[(name, "filter", "")]);
        let cells = [Cell::Failed(format!("column '{name}': boom"))];
        assert!(board.hides(&cells), "{name}: {hide}");
    }
}

#[test]
fn reading_a_failed_column_still_reports_its_failure() {
    for (name, hide) in [("len", "len > 0"), ("contains", "contains > 0")] {
        let board = hide_board(hide, &[(name, "filter", "")]);
        let cells = [Cell::Failed(format!("column '{name}': boom"))];
        assert!(!board.hides(&cells), "{name}");
        let Err(err) = board.eval_hide(&cells) else {
            panic!("expected a failed read, got {cells:?}");
        };
        assert!(err.contains("boom"), "{err}");
    }
}

#[test]
fn a_hide_that_fails_on_an_empty_top_still_loads() {
    let board = hide_board("next.at(0) == \"a\"", &[("next", "top", "")]);
    assert!(!board.hides(&[Cell::Top(None)]));
    assert!(board.hides(&[top_cell("a")]));
    assert!(!board.hides(&[top_cell("b")]));
}

#[test]
fn a_hide_that_fails_at_runtime_leaves_the_row_visible() {
    let typed = hide_board(
        "if open == 1 { true } else { open }",
        &[("open", "filter", "")],
    );
    assert!(typed.hides(&[Cell::Count(1)]));
    assert!(!typed.hides(&[Cell::Count(2)]));
}

#[test]
fn input_independent_runtime_errors_fail_load() {
    for hide in ["\"x\" + 1", "str() == \"x\"", "open.foo"] {
        let toml = format!(
            "[board]\nhide = {hide:?}\n\
             [[board.columns]]\nname = \"open\"\nfilter = \"\"\n"
        );
        let Err(AtError::Board { message, .. }) = AtConfig::parse(&toml) else {
            panic!("expected a board error for {hide}");
        };
        mentions(&message, &["hide:", "(line 1, column"]);
    }
}
