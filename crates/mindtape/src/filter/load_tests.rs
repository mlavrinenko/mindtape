//! Config load checks every stored filter expression by compiling it once.
//! An unknown name, a wrong type and a syntax error each carry the key, the
//! line and the column.

#![allow(clippy::unwrap_used)]

use crate::config::layers::load_config_layered_from;
use crate::filter::Filter;
use crate::parse_config;
use crate::test_support::{home_and_project, write_file};

#[test]
fn text_only_value_covers_prose_and_tags() {
    let task = crate::model::Task {
        body: "prose".to_owned(),
        tags: vec!["backend".to_owned()],
        derived_tags: vec!["auth".to_owned()],
        links: vec![crate::test_support::noted_edge(
            "other.typ",
            "related",
            "why",
        )],
        ..Default::default()
    };
    for (name, expected) in [
        ("body", Some("prose")),
        ("note", Some("why")),
        ("tags", Some("backend auth")),
        ("title", None),
    ] {
        assert_eq!(
            super::predicates::text_only_value(&task, name).as_deref(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn field_value_resolves_each_registry() {
    let config = parse_config(
        "[tasks.fields.x-kind]\ntype = \"string\"\n\n\
         [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n",
    )
    .unwrap();
    let mut task = crate::model::Task {
        title: "Sample".to_owned(),
        ..Default::default()
    };
    task.extras.insert(
        "x-kind".to_owned(),
        typst_harvest::HVal::Str("bug".to_owned()),
    );
    assert_eq!(
        super::field_value(&task, "x-kind", &config).unwrap(),
        crate::model::fields::FieldValue::Str("bug".to_owned())
    );
    task.extras.insert(
        "x-goals".to_owned(),
        typst_harvest::HVal::Dict(std::collections::BTreeMap::from([(
            "product".to_owned(),
            typst_harvest::HVal::Str("p".to_owned()),
        )])),
    );
    assert!(matches!(
        super::field_value(&task, "x-goals", &config),
        Err(crate::FilterError::Invalid(message)) if message.contains("holds a dict")
    ));
    assert_eq!(
        super::field_value(&task, "title", &config).unwrap(),
        crate::model::fields::FieldValue::Str("Sample".to_owned())
    );
    assert!(matches!(
        super::field_value(&task, "missing", &config),
        Err(crate::FilterError::UnknownField(name)) if name == "missing"
    ));
    task.estimate.insert("files".to_owned(), 3.0);
    assert_eq!(
        super::field_value(&task, "estimate.files", &config).unwrap(),
        crate::model::fields::FieldValue::Num(3.0)
    );
    let units = parse_config("[tasks.estimate]\nunits = [\"hours\"]\n").unwrap();
    assert!(matches!(
        super::field_value(&task, "estimate.files", &units),
        Err(crate::FilterError::UnknownField(name)) if name == "estimate.files"
    ));
    let change_cfg = super::derived_tests::config();
    let changed = crate::model::Task {
        derived: super::derived_tests::changes(&["src/a.rs"]),
        ..Default::default()
    };
    assert!(matches!(
        super::field_value(&changed, "derived.changes", &change_cfg).unwrap(),
        crate::model::fields::FieldValue::List(_)
    ));
    assert!(matches!(
        super::field_value(&changed, "derived.nope", &change_cfg),
        Err(crate::FilterError::UnknownField(name)) if name == "derived.nope"
    ));
}

#[test]
fn declared_extra_covers_its_paths() {
    let task = crate::model::Task::default();
    let config = crate::Config::default();
    let readiness = crate::Readiness::empty();
    let ctx = crate::filter::Ctx::in_state(&task, &config, &readiness, true, false);
    assert!(!ctx.dry);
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
