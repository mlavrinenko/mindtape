//! Unit tests for the native dialect's parsing details and view naming.

use super::{Native, remap, rewrite, view_function_name};
use crate::config::Config;
use crate::expr::ExprError;
use crate::filter::views::desugar_with_map;

#[test]
fn a_parser_diagnostic_reports_its_own_line_and_column() {
    let err = super::syntax_error("status ==\n").expect("a syntax error");
    assert_eq!(err.line, 1, "{err:?}");
    assert!(err.column > 1, "{err:?}");
}

#[test]
fn old_spellings_are_refused_by_the_native_parser() {
    for source in [
        "topo >= 7 && status != \"done\"",
        "!has(start)",
        "has_tag(\"found\")",
        "contains(\"bug\", title)",
    ] {
        let err = crate::filter::Filter::parse(source)
            .and_then(|filter| filter.check(&Config::default()))
            .err()
            .unwrap_or_else(|| panic!("{source} loaded as Typst"));
        assert!(!err.to_string().is_empty(), "{source}");
    }
}

#[test]
fn comments_and_strings_are_not_markers() {
    for source in [
        "title == \"a and b\"",
        "title == \"a none b\"",
        "title == \"a in b\"",
        "title == \"a task b\"",
        "title == \"x\" // and none",
        "title == \"x\" /* tasks */",
        "title == \"x\" /* outer /* inner */ and none */",
    ] {
        assert!(crate::filter::Filter::parse(source).is_ok(), "{source}");
    }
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

fn rewritten(source: &str) -> String {
    rewrite(source).0
}

#[test]
fn a_property_and_a_record_leaf_become_the_extra_call() {
    assert_eq!(
        rewritten("x-assignee.kind == \"human\""),
        "__mt_extra(\"x-assignee.kind\") == \"human\""
    );
    assert_eq!(
        rewritten("x-goals.product.effect == \"helps\""),
        "__mt_extra(\"x-goals.product.effect\") == \"helps\""
    );
}

#[test]
fn the_record_prefix_and_spacing_are_dropped() {
    assert_eq!(
        rewritten("task . x-assignee . roles == none"),
        "__mt_extra(\"x-assignee.roles\") == none"
    );
}

#[test]
fn a_method_call_ends_the_chain() {
    assert_eq!(
        rewritten("x-assignee.roles.contains(\"maintainer\")"),
        "__mt_extra(\"x-assignee.roles\").contains(\"maintainer\")"
    );
    assert_eq!(
        rewritten("x-goals.at(\"product\", default: (:))"),
        "x-goals.at(\"product\", default: (:))"
    );
}

#[test]
fn a_bare_slot_and_a_non_extra_chain_stay_as_written() {
    for source in [
        "x-assignee == \"max\"",
        "x-kind == \"fix\"",
        "task.x-assignee",
        "task == none",
        "x-assignee. == none",
    ] {
        assert_eq!(rewritten(source), source, "{source}");
    }
}

#[test]
fn a_string_and_a_comment_keep_their_text() {
    for source in [
        "title.contains(\"x-assignee.kind\")",
        "title == \"x\" // x-assignee.kind",
        "/* x-assignee.kind */ title != none",
    ] {
        assert_eq!(rewritten(source), source, "{source}");
    }
}

#[test]
fn a_rewrite_records_the_author_range_and_the_call() {
    let (text, shifts) = rewrite("x-assignee.kind and true");
    assert_eq!(text, "__mt_extra(\"x-assignee.kind\") and true");
    let [shift] = shifts.as_slice() else {
        panic!("expected one shift, got {shifts:?}");
    };
    assert_eq!(
        &"x-assignee.kind and true"[shift.original.clone()],
        "x-assignee.kind"
    );
    assert_eq!(
        &text[shift.rewritten.clone()],
        "__mt_extra(\"x-assignee.kind\")"
    );
}
