//! Config load checks every stored filter expression by compiling it once.
//! An unknown name, a wrong type and a syntax error each carry the key, the
//! line and the column.

#![allow(clippy::unwrap_used)]

use crate::config::layers::load_config_layered_from;
use crate::filter::Filter;
use crate::parse_config;
use crate::test_support::{home_and_project, write_file};

#[test]
fn context_depth_and_declared_extra_cover_their_paths() {
    let task = crate::model::Task::default();
    let config = crate::Config::default();
    let readiness = crate::Readiness::empty();
    let ctx = crate::filter::Ctx::in_state(&task, &config, &readiness, true, false);
    assert_eq!(ctx.deeper().depth, 1);
    assert!(matches!(
        super::context::declared_extra("x-missing", &config),
        Err(crate::FilterError::UndeclaredXField { .. })
    ));
    let declared = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    assert!(super::context::declared_extra("x-kind", &declared).is_ok());
}

#[test]
fn checking_a_match_all_filter_succeeds() {
    assert!(
        Filter::parse("")
            .unwrap()
            .check(&crate::Config::default())
            .is_ok()
    );
}

#[test]
fn an_unknown_name_is_one_error_with_its_key_line_column_and_hint() {
    let config =
        parse_config("[[tasks.rules]]\nname = \"r\"\nassert = 'stauts == \"done\"'\n").unwrap();
    let problem = config.validate().unwrap_err();
    assert!(
        problem
            .text
            .contains("tasks.rules[0].assert: unknown variable: stauts (line 1, column 1)"),
        "{problem}"
    );
    assert_eq!(
        problem
            .unknown
            .as_ref()
            .and_then(|unknown| unknown.nearest.as_deref()),
        Some("status")
    );
}

#[test]
fn a_wrong_type_is_one_error_with_its_key_line_and_column() {
    let config =
        parse_config("[[tasks.rules]]\nname = \"r\"\nassert = 'topo < \"eight\"'\n").unwrap();
    let problem = config.validate().unwrap_err();
    assert!(problem.text.contains("tasks.rules[0].assert:"), "{problem}");
    assert!(problem.text.contains("cannot compare"), "{problem}");
    assert!(problem.text.contains("(line 1, column 1)"), "{problem}");
}

#[test]
fn a_syntax_error_is_one_error_with_its_key_line_and_column() {
    let config = parse_config("[[tasks.rules]]\nname = \"r\"\nassert = 'status =='\n").unwrap();
    let problem = config.validate().unwrap_err();
    assert!(problem.text.contains("tasks.rules[0].assert:"), "{problem}");
    assert!(problem.text.contains("line 1, column"), "{problem}");
}

#[test]
fn a_param_rewritten_name_reports_its_rewritten_column() {
    let (_tmp, home, project) = home_and_project();
    write_file(
        &project,
        "team.toml",
        "[params]\nmax = 5\n\n[[tasks.rules]]\nname = \"r\"\n\
         assert = 'param(\"max\") == 5 and stauts == \"x\"'\n",
    );
    write_file(
        &project,
        ".mindtape/config.toml",
        "extends = [\"./team.toml\"]\n",
    );
    let err = load_config_layered_from(&project, Some(&home), None).unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("tasks.rules[0].assert: unknown variable: stauts (line 1, column 12)"),
        "{text}"
    );
}

#[test]
fn optional_fields_and_collection_reads_load() {
    for expr in [
        "status.name == \"wip\"",
        "task.status.name == \"wip\"",
        "tasks.any(t => t.status.name == \"wip\")",
        "x-machine.starts-with(\"a\")",
        "estimate.at(\"files\", default: 0) >= 0",
        "tags.at(0) == \"probe\"",
    ] {
        let config = parse_config(&format!(
            "[tasks.fields.x-machine]\ntype = \"string\"\n\
             [[tasks.rules]]\nname = \"r\"\nassert = '{expr}'\n"
        ))
        .unwrap();
        assert!(config.validate().is_ok(), "{expr}: {:?}", config.validate());
    }
}

#[test]
fn wrong_types_at_optional_fields_fail_at_load() {
    for (field, expr) in [
        ("", "topo < \"eight\""),
        ("", "progress < \"eight\""),
        (
            "[tasks.fields.x-due]\ntype = \"date\"\n",
            "x-due < \"eight\"",
        ),
        ("", "estimate.files > \"x\""),
    ] {
        let config = parse_config(&format!(
            "{field}\
[[tasks.rules]]\nname = \"r\"\nassert = '{expr}'\n"
        ))
        .unwrap();
        let problem = config.validate().unwrap_err();
        assert!(
            problem.text.contains("tasks.rules[0].assert:")
                && problem.text.contains("cannot compare")
                && problem.text.contains("(line 1, column 1)"),
            "{expr}: {problem}"
        );
    }
}

#[test]
fn an_unknown_status_has_line_and_column() {
    let config = parse_config("[views.broken]\nfilter = 'status.name == \"wpi\"'\n").unwrap();
    let problem = config.validate().unwrap_err();
    assert!(
        problem.text.contains("unknown status in filter: 'wpi'")
            && problem.text.contains("(line 1, column 16)"),
        "{problem}"
    );
}

#[test]
fn an_unknown_path_and_a_removed_field_carry_their_places_and_hints() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = \"string\"\n\
         [[tasks.rules]]\nname = \"path\"\nassert = 'x-machine.nope == none'\n",
    )
    .unwrap();
    let path = config.validate().unwrap_err();
    assert!(path.text.contains("x-machine.nope"), "{path}");
    assert!(path.text.contains("(line 1, column 1)"), "{path}");

    for (expr, hint) in [
        ("role == \"maintainer\"", "x-assignee.roles"),
        ("assignee == \"max\"", "x-assignee"),
    ] {
        let config = parse_config(&format!(
            "[[tasks.rules]]\nname = \"r\"\nassert = '{expr}'\n"
        ))
        .unwrap();
        let problem = config.validate().unwrap_err();
        assert!(
            problem.hint.as_deref().is_some_and(|h| h.contains(hint)),
            "{expr}: {problem:?}"
        );
    }
}

#[test]
fn an_undeclared_and_a_derived_error_carry_their_place() {
    let config = parse_config(
        "[[tasks.rules]]\nname = \"a\"\nassert = 'x-machnie == none'\n\
         [[tasks.rules]]\nname = \"b\"\nassert = 'derived.nope == none'\n",
    )
    .unwrap();
    let problem = config.validate().unwrap_err();
    assert!(
        problem.text.contains(
            "tasks.rules[0].assert: undeclared x-field: x-machnie; declare it in \
         [tasks.fields.x-machnie] (line 1, column 1)"
        ),
        "{problem}"
    );
    assert!(
        problem.text.contains(
            "tasks.rules[1].assert: unknown derived field: derived.nope (line 1, column 1)"
        ),
        "{problem}"
    );
}
