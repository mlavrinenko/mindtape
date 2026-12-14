//! Unit tests for the native dialect's detection and view naming.

use super::{Native, looks_native, remap, view_function_name};
use crate::config::Config;
use crate::expr::ExprError;
use crate::filter::views::desugar_with_map;

/// Every source in `sources` must keep the old parser.
fn old(sources: &[&str]) {
    for source in sources {
        assert!(!looks_native(source), "{source}");
    }
}

/// Every source in `sources` must opt into the native dialect.
fn native(sources: &[&str]) {
    for source in sources {
        assert!(looks_native(source), "{source}");
    }
}

#[test]
fn markers_opt_in() {
    native(&[
        "a and b",
        "a or b",
        "not a",
        "status == none",
        "x in tags",
        "priority > 5 and status == \"wip\"",
    ]);
    native(&[
        "datetime(year: 2026, month: 1, day: 1)",
        "title.contains(\"bug\")",
        "title.starts-with(\"Fix\")",
        "tasks.filter(t => t.terminal)",
        "regex(\"^x\")",
        "str(topo) < \"eight\"",
    ]);
    native(&[
        "task.status.name == \"wip\"",
        "tasks.len() > 0",
        "task . status == none",
        "title == \"x\" /* outer /* inner */ and */ or true",
    ]);
}

/// A bare `task` or `tasks` is not a marker. An old expression could spell one
/// as an unknown field. The native record would answer that comparison false
/// instead of refusing it.
#[test]
fn non_markers_stay_old() {
    old(&["task == \"x\"", "tasks == 1", "tasks == \"x\""]);
    old(&[
        "x-and == \"x\"",
        "x-in == \"x\"",
        "x-task == \"x\"",
        "x-or == \"x\"",
        "x-not == \"x\"",
    ]);
    old(&[
        "status == \"wip\"",
        "topo >= 7 && status != \"done\"",
        "!has(start)",
        "has_tag(\"found\")",
        "x-kind == \"feature\"",
        "contains(\"bug\", title)",
    ]);
    old(&[
        "title == \"a and b\"",
        "title == \"a none b\"",
        "title == \"a in b\"",
        "title == \"a task b\"",
        "title == \"x\" // and none",
        "title == \"x\" /* tasks */",
        // Typst nests block comments; the marker after the inner close is
        // still inside the outer comment.
        "title == \"x\" /* outer /* inner */ and none */",
    ]);
}

#[test]
fn a_place_outside_the_source_is_left_alone() {
    let native = Native::parse("@v", desugar_with_map("@v"));
    let mut err = ExprError {
        message: "unknown variable: stauts".to_owned(),
        hint: None,
        line: 9,
        column: 1,
    };
    native.relocate(&mut err);
    assert_eq!((err.line, err.column), (9, 1));
}

#[test]
fn a_place_before_a_rewrite_keeps_its_offset() {
    let desugared = desugar_with_map("topo and @v");
    assert_eq!(remap(&desugared.shifts, 0), 0);
}

#[test]
fn a_place_inside_a_rewrite_points_at_the_at() {
    let desugared = desugar_with_map("topo and @v");
    let Some(shift) = desugared.shifts.first() else {
        panic!("expected one shift, got {:?}", desugared.shifts);
    };
    assert_eq!(
        remap(&desugared.shifts, shift.rewritten.start + 1),
        shift.original.start
    );
}

#[test]
fn a_view_function_is_named_by_the_config_order() {
    let mut config = Config::default();
    config.views.insert("a".to_owned(), Default::default());
    config.views.insert("b".to_owned(), Default::default());
    assert_eq!(view_function_name(&config, "a"), "__mt_view_0");
    assert_eq!(view_function_name(&config, "b"), "__mt_view_1");
}
