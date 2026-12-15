//! Unit tests for the board: parsing `[board]` and its per-set override,
//! evaluating one project's row, and hiding and sorting rows.

#![allow(clippy::unwrap_used)]

use std::cmp::Ordering;

use super::{Board, Cell, TopTask};
use crate::at::{AtConfig, AtError};
use crate::config::Config;
use crate::model::Task;
use crate::test_support::{dep_config, dep_task};

/// A config with `wip` and `done`, plus a `wip` view.
fn with_view() -> Config {
    dep_config("[views.wip]\nfilter = 'status != none and status.name == \"wip\"'\n")
}

/// Two open tasks, one blocked on the other, and one done.
fn tasks() -> Vec<Task> {
    vec![
        dep_task("a", "wip", &[]),
        dep_task("b", "wip", &["a.typ"]),
        dep_task("c", "done", &[]),
    ]
}

pub(super) fn board(toml: &str) -> Board {
    AtConfig::parse(toml).unwrap().board("any").clone()
}

/// A board whose `hide` is `hide`, with one column per `(name, key, expr)`
/// where `key` is `filter` or `top`.
pub(super) fn hide_board(hide: &str, columns: &[(&str, &str, &str)]) -> Board {
    let mut toml = format!("[board]\nhide = {hide:?}\n");
    for (name, key, expr) in columns {
        toml.push_str(&format!(
            "[[board.columns]]\nname = {name:?}\n{key} = {expr:?}\n"
        ));
    }
    board(&toml)
}

/// Assert that `message` contains every needle.
pub(super) fn mentions(message: &str, needles: &[&str]) {
    for needle in needles {
        assert!(message.contains(needle), "{needle:?} not in {message}");
    }
}

fn counts(cells: &[Cell]) -> Vec<Option<usize>> {
    cells
        .iter()
        .map(|cell| match cell {
            Cell::Count(n) => Some(*n),
            _ => None,
        })
        .collect()
}

/// Assert that `AtConfig::parse` refuses `toml` as a bad board, with `needle`
/// in the message.
pub(super) fn refused(toml: &str, needle: &str) {
    match AtConfig::parse(toml) {
        Err(err @ AtError::Board { .. }) => {
            let message = err.to_string();
            assert!(message.contains(needle), "{needle:?} not in {message}");
        }
        other => panic!("expected a board error, got {other:?}"),
    }
}

/// The failure message of a row's one failed cell.
fn failed_message(cells: &[Cell]) -> &str {
    let [Cell::Failed(message)] = cells else {
        panic!("expected one failed cell, got {cells:?}");
    };
    message
}

/// The counts of one `@wip` column with a `terminal` fallback, under `config`.
fn wip_counts(config: &Config) -> Vec<Option<usize>> {
    let board =
        board("[[board.columns]]\nname = \"wip\"\nfilter = \"@wip\"\nfallback = \"terminal\"\n");
    counts(&board.row(&tasks(), config))
}

#[test]
fn filter_cells_count_the_matching_tasks() {
    let board = board(
        "[[board.columns]]\nname = \"all\"\nfilter = \"\"\n\
         [[board.columns]]\nname = \"ready\"\nfilter = \"ready\"\n\
         [[board.columns]]\nname = \"blocked\"\nfilter = \"blocked\"\n",
    );
    let cells = board.row(&tasks(), &with_view());
    assert_eq!(counts(&cells), [Some(3), Some(1), Some(1)]);
}

#[test]
fn a_view_cell_uses_the_projects_view() {
    assert_eq!(wip_counts(&with_view()), [Some(2)]);
}

#[test]
fn a_view_cell_falls_back_when_the_project_lacks_the_view() {
    assert_eq!(wip_counts(&dep_config("")), [Some(1)]);
}

#[test]
fn a_view_cell_without_a_fallback_fails_naming_the_column() {
    let board = board("[[board.columns]]\nname = \"wip\"\nfilter = \"@wip\"\n");
    let cells = board.row(&tasks(), &dep_config(""));
    let [Cell::Failed(message)] = cells.as_slice() else {
        panic!("expected one failed cell, got {cells:?}");
    };
    assert!(message.contains("wip"), "{message}");
    assert!(message.contains("unknown view"), "{message}");
}

#[test]
fn a_status_the_legend_lacks_fails_even_with_no_tasks() {
    let board = board(
        "[[board.columns]]\nname = \"doing\"\nfilter = 'status != none and status.name == \"doing\"'\n",
    );
    let cells = board.row(&[], &dep_config(""));
    let message = failed_message(&cells);
    assert!(message.starts_with("column 'doing': "), "{message}");
}

#[test]
fn a_top_cell_is_the_first_task_of_the_listing() {
    let board = board("[[board.columns]]\nname = \"next\"\ntop = \"not terminal\"\n");
    let cells = board.row(&tasks(), &with_view());
    let [Cell::Top(Some(top))] = cells.as_slice() else {
        panic!("expected a top task, got {cells:?}");
    };
    // The ready task outranks the blocked one in the default order.
    assert_eq!(top.id, "a");
    assert_eq!(top.title, "a");
}

#[test]
fn a_top_cell_over_no_match_is_empty() {
    let board = board("[[board.columns]]\nname = \"next\"\ntop = \"ready\"\n");
    let cells = board.row(&[dep_task("c", "done", &[])], &with_view());
    assert_eq!(cells, [Cell::Top(None)]);
}

#[test]
fn hide_reads_cells_by_column_name() {
    let board = hide_board(
        "open == 0 and next == \"\"",
        &[("open", "filter", "not terminal"), ("next", "top", "ready")],
    );
    assert!(board.hides(&[Cell::Count(0), Cell::Top(None)]));
    assert!(!board.hides(&[Cell::Count(2), Cell::Top(None)]));
}

#[test]
fn a_failed_cell_never_hides_its_row() {
    let board = hide_board("open == 0", &[("open", "filter", "")]);
    assert!(!board.hides(&[Cell::Failed("column 'open': boom".to_owned())]));
    assert!(!board.hides(&[]));
}

#[test]
fn an_empty_hide_hides_nothing() {
    let board = board("[board]\nhide = \"\"\n");
    assert!(!board.hides(&[Cell::Count(0), Cell::Count(0), Cell::Count(0)]));
}

#[test]
fn sort_orders_rows_by_column_and_keeps_failures_last() {
    let board = board(
        "[board]\nsort = [\"ready:desc\", \"open\"]\n\
         [[board.columns]]\nname = \"open\"\nfilter = \"not terminal\"\n\
         [[board.columns]]\nname = \"ready\"\nfilter = \"ready\"\n",
    );
    let failed = Cell::Failed("column 'ready': boom".to_owned());
    let mut rows = vec![
        ("broken", vec![Cell::Count(1), failed]),
        ("few", vec![Cell::Count(1), Cell::Count(1)]),
        ("many", vec![Cell::Count(9), Cell::Count(4)]),
        ("tied", vec![Cell::Count(0), Cell::Count(1)]),
    ];
    board.sort_rows(&mut rows, |row| &row.1);
    let order: Vec<&str> = rows.iter().map(|row| row.0).collect();
    assert_eq!(order, ["many", "tied", "few", "broken"]);
}

#[test]
fn sort_orders_top_cells_by_title() {
    let board =
        board("[board]\nsort = [\"next\"]\n[[board.columns]]\nname = \"next\"\ntop = \"\"\n");
    let top = |title: &str| {
        Cell::Top(Some(TopTask {
            id: title.to_owned(),
            title: title.to_owned(),
            file: format!("{title}.typ").into(),
        }))
    };
    let mut rows = vec![
        ("b", vec![top("b")]),
        ("none", vec![Cell::Top(None)]),
        ("a", vec![top("a")]),
    ];
    board.sort_rows(&mut rows, |row| &row.1);
    let order: Vec<&str> = rows.iter().map(|row| row.0).collect();
    assert_eq!(order, ["none", "a", "b"]);
}

#[test]
fn a_sets_board_overrides_the_global_one_key_by_key() {
    let at = AtConfig::parse(
        "[board]\nsort = [\"open\"]\nhide = \"\"\n\
         [at.home]\ninclude = [\"~/projects/*\"]\n\
         [at.home.board]\nsort = [\"ready:desc\"]\n",
    )
    .unwrap();
    assert_eq!(at.board("home").sort(), ["ready:desc"]);
    assert_eq!(at.board("home").hide(), None);
    assert_eq!(at.board("other").sort(), ["open"]);
    assert_eq!(at.board("home").columns(), at.board("other").columns());
}

#[test]
fn the_shipped_board_names_no_status() {
    let shipped = board("");
    let names: Vec<&str> = shipped.columns().iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["open", "ready", "blocked", "next"]);
    for column in shipped.columns() {
        let exprs = [&column.filter, &column.top, &column.fallback];
        assert!(
            exprs
                .iter()
                .all(|expr| !expr.as_deref().unwrap_or("").contains("status"))
        );
    }
    // It evaluates under a legend that declares neither `wip` nor `done`.
    let config = crate::config::parse_config("[[tasks.status]]\nvalue = \"todo\"\n").unwrap();
    let cells = shipped.row(&[dep_task("x", "todo", &[])], &config);
    assert!(
        cells.iter().all(|cell| !matches!(cell, Cell::Failed(_))),
        "{cells:?}"
    );
}

#[test]
fn a_column_needs_exactly_one_of_filter_and_top() {
    refused(
        "[[board.columns]]\nname = \"x\"\nfilter = \"\"\ntop = \"\"\n",
        "[board]",
    );
    refused("[[board.columns]]\nname = \"x\"\n", "filter");
    refused("[[board.columns]]\nname = \"\"\nfilter = \"\"\n", "name");
}

#[test]
fn column_names_are_unique() {
    let twice = "[[board.columns]]\nname = \"x\"\nfilter = \"\"\n";
    refused(&format!("{twice}{twice}"), "'x'");
}

#[test]
fn a_cell_filter_that_does_not_parse_is_refused() {
    refused("[[board.columns]]\nname = \"x\"\nfilter = \"((\"\n", "'x'");
}

#[test]
fn sort_and_hide_name_only_columns() {
    refused("[board]\nsort = [\"nope:desc\"]\n", "nope");
    refused("[board]\nsort = [\"open:up\"]\n", "up");
    refused("[board]\nhide = \"nope > 1\"\n", "nope");
}

#[test]
fn a_bad_set_board_names_its_set() {
    refused(
        "[at.home]\ninclude = [\"~/a\"]\n[at.home.board]\nsort = [\"nope\"]\n",
        "[at.home.board]",
    );
}

#[test]
fn hide_compares_numbers_whole_or_not() {
    let board = board("[board]\nhide = \"open > 1 or ready < 0.5\"\n");
    let row = |open, ready| [Cell::Count(open), Cell::Count(ready), Cell::Count(0)];
    assert!(board.hides(&row(2, 1)));
    assert!(!board.hides(&row(1, 1)));
    assert!(board.hides(&row(1, 0)));
}

#[test]
fn the_shipped_board_hides_a_project_with_nothing_open() {
    assert_eq!(board("").hide(), Some("open == 0"));
}

#[test]
fn failed_cells_sort_after_any_value_and_tie_with_each_other() {
    let failed = Cell::Failed("column 'x': boom".to_owned());
    let count = Cell::Count(1);
    for descending in [false, true] {
        let order = |left, right| super::compare_cells(left, right, descending);
        assert_eq!(order(Some(&failed), Some(&count)), Ordering::Greater);
        assert_eq!(order(None, Some(&count)), Ordering::Greater);
        assert_eq!(order(Some(&count), Some(&failed)), Ordering::Less);
        assert_eq!(order(Some(&failed), None), Ordering::Equal);
    }
}

#[test]
fn a_bad_column_expression_names_its_column_and_location() {
    for key in ["filter", "top"] {
        let toml = format!("[[board.columns]]\nname = \"x\"\n{key} = \"not (\"\n");
        match AtConfig::parse(&toml) {
            Err(AtError::Board { message, .. }) => {
                mentions(&message, &["column 'x':", "(line 1, column"]);
            }
            other => panic!("expected a board error, got {other:?}"),
        }
    }
}

#[test]
fn a_cell_compile_error_names_its_column_and_location() {
    let board = board("[[board.columns]]\nname = \"x\"\nfilter = \"nope >= 1\"\n");
    let cells = board.row(&tasks(), &with_view());
    let [Cell::Failed(message)] = cells.as_slice() else {
        panic!("expected one failed cell, got {cells:?}");
    };
    assert!(message.starts_with("column 'x': "), "{message}");
    mentions(message, &["nope", "(line 1, column 1)"]);
}

#[test]
fn a_bad_hide_reports_its_line_and_location() {
    refused(
        "[board]\nhide = \"\"\"(open == 0\n and nope)\"\"\"\n",
        "hide: unknown variable: nope (line 2, column 6)",
    );
}

#[test]
fn a_hide_that_answers_a_number_is_refused() {
    refused("[board]\nhide = \"open + 1\"\n", "hide: must answer a bool");
}

#[test]
fn board_equality_and_debug_cover_its_configuration() {
    let board = hide_board("open == 0", &[("open", "filter", "")]);
    let same = hide_board("open == 0", &[("open", "filter", "")]);
    let other = hide_board("open > 0", &[("open", "filter", "")]);
    assert_eq!(board, same);
    assert_ne!(board, other);
    let debug = format!("{board:?}");
    assert!(debug.contains("Board"), "{debug}");
    assert!(debug.contains("open == 0"), "{debug}");
}

/// A top cell showing a task with `title`.
pub(super) fn top_cell(title: &str) -> Cell {
    Cell::Top(Some(TopTask {
        id: "id".to_owned(),
        title: title.to_owned(),
        file: "id.typ".into(),
    }))
}

#[test]
fn hide_reads_a_top_cells_title_or_an_empty_top() {
    let board = hide_board(
        "next == \"ship it\" or next == \"\"",
        &[("next", "top", "")],
    );
    assert!(board.hides(&[top_cell("ship it")]));
    assert!(!board.hides(&[top_cell("other")]));
    let empty = Cell::Top(None);
    assert!(board.hides(&[empty]));
}

#[test]
fn an_unread_failed_cell_does_not_stop_a_hide() {
    let columns = [("open", "filter", ""), ("other", "filter", "")];
    let board = hide_board("open == 0", &columns);
    assert!(board.hides(&[Cell::Count(0), Cell::Failed("boom".to_owned())]));
    assert!(!board.hides(&[Cell::Count(1), Cell::Failed("boom".to_owned())]));
}

#[test]
fn column_filters_read_the_shared_task_record() {
    let config = crate::config::parse_config(crate::test_support::FORMULA_PACK).unwrap();
    let mut task = dep_task("a", "wip", &[]);
    task.tags.push("urgent".to_owned());
    task.derived
        .insert("priority".to_owned(), typst_harvest::HVal::Int(8));
    let board = board(
        "[[board.columns]]\nname = \"hot\"\n\
         filter = 'priority >= 7 and \"urgent\" in tags'\n\
         [[board.columns]]\nname = \"solo\"\n\
         filter = 'task.title == \"a\" and tasks.len() == 1'\n\
         [[board.columns]]\nname = \"next\"\n\
         top = 'status != none and status.name == \"wip\"'\n",
    );
    let cells = board.row(&[task], &config);
    assert_eq!(counts(&cells), [Some(1), Some(1), None]);
    let [_, _, Cell::Top(Some(top))] = cells.as_slice() else {
        panic!("expected a top task, got {cells:?}");
    };
    assert_eq!(top.id, "a");
}

#[test]
fn a_bad_fallback_names_its_column_and_location() {
    let toml = "[[board.columns]]\nname = \"x\"\nfilter = \"ready\"\nfallback = \"not (\"\n";
    match AtConfig::parse(toml) {
        Err(AtError::Board { message, .. }) => {
            mentions(&message, &["column 'x': ", "(line 1, column"]);
        }
        other => panic!("expected a board error, got {other:?}"),
    }
}

#[test]
fn an_unknown_status_is_reported_before_an_unknown_name() {
    let board = board("[[board.columns]]\nname = \"x\"\nfilter = 'nope and status == \"doing\"'\n");
    let cells = board.row(&[], &dep_config(""));
    let message = failed_message(&cells);
    assert!(message.contains("unknown status"), "{message}");
}
