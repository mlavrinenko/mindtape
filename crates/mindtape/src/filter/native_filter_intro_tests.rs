//! The native dialect's introspection, commit-state `exists`, `@`-span
//! placement, computed-call refusals and declared-field checks. Split out of
//! `native_filter_tests.rs` for the file-size gate.

use std::collections::BTreeSet;

use super::native_filter::{
    assert_call, assert_call_name, assert_name, declared_error, expr_error, failed, failed_with,
    parsed, status_error, view_config, view_match,
};
use super::sample;
use crate::config::Config;
use crate::filter::FilterError;
use crate::graph::ready::Readiness;
use crate::parse_config;
#[test]
fn exists_refuses_outside_a_commit_state() {
    for expr in ["not exists and true", "exists or true"] {
        assert_call(&failed(expr), "commit state");
    }
    let problem = crate::filter::expr_problem("exists and true", &sample(), &Config::default());
    assert!(problem.is_some(), "the load-time dry run must refuse it");
}

#[test]
fn exists_answers_inside_a_commit_state() {
    let config = Config::default();
    let task = sample();
    let readiness = Readiness::empty();
    let filter = parsed("exists and true");
    let present = crate::filter::Ctx::in_state(&task, &config, &readiness, true, false);
    assert!(crate::filter::record::answer_ctx(&filter, &present).unwrap());
    let absent = crate::filter::Ctx::in_state(&task, &config, &readiness, false, false);
    assert!(!crate::filter::record::answer_ctx(&filter, &absent).unwrap());
}

#[test]
fn exists_inside_a_native_view_refuses_outside_a_commit_state() {
    let config = view_config("v", "exists and true");
    assert_call(
        &failed_with("@v and true", &sample(), &config),
        "commit state",
    );
}

#[test]
fn at_sugar_does_not_shift_the_reported_column() {
    let config = view_config("v", "");
    let (message, place) = expr_error(failed_with("@v and stauts == none", &sample(), &config));
    assert_eq!(message, "unknown variable: stauts");
    assert_eq!(place, (1, 8));
    let (_, place) = expr_error(failed_with(
        "(status != none\nand @v and stauts == none)",
        &sample(),
        &config,
    ));
    assert_eq!(place, (2, 12));
}

#[test]
fn native_introspection_sees_task_prefixed_tags() {
    for source in [
        "task.tags.contains(\"found\") and true",
        "\"found\" in task.tags and true",
        "has(task.tags, \"found\") and true",
    ] {
        let filter = parsed(source);
        assert_eq!(
            filter.tag_reads(),
            BTreeSet::from(["found".to_owned()]),
            "{source}"
        );
        assert_name(&filter, "tags");
    }
}

#[test]
fn native_introspection_reads_task_prefixed_names_and_statuses() {
    let legend = parse_config("[[tasks.status]]\nvalue = \"wip\"\n").unwrap();
    let filter = parsed("task.status.name == \"typo\" and task.path != none");
    assert_name(&filter, "status.name");
    assert_name(&filter, "path");
    assert!(filter.reads_path());
    let err = status_error(&filter, &legend.tasks.status);
    assert!(
        matches!(&err, FilterError::UnknownStatus { value, .. } if value == "typo"),
        "{err:?}"
    );
    let err = declared_error(
        &parsed("task.x-missing == none and true"),
        &Config::default(),
    );
    assert!(
        matches!(&err, FilterError::UndeclaredXField { name, .. } if name == "x-missing"),
        "{err:?}"
    );
}

#[test]
fn native_set_reads_include_the_loaded_tasks() {
    assert!(parsed("tasks.len() > 0").reads_set());
    let config = parse_config("[views.v]\nfilter = 'tasks.len() > 0'\n").unwrap();
    assert!(parsed("@v and true").reads_set_in(&config));
}

#[test]
fn codegen_refuses_a_native_filter() {
    let filter = parsed("status == none");
    let Err(err) =
        crate::filter::codegen::generate_with_dyns(&filter, &Config::default(), Vec::new())
    else {
        panic!("a native filter generated old-language source");
    };
    assert!(
        matches!(&err, FilterError::Invalid(message) if message.contains("no generated source")),
        "{err:?}"
    );
}

#[test]
fn a_named_rest_argument_is_refused_not_ignored() {
    let cases = [
        (
            "has(tags, tag: \"backend\") and true",
            "has() takes a field and an optional value",
        ),
        (
            "contains(\"backend\", field: tags) and true",
            "contains() takes its fields positionally",
        ),
    ];
    for (expr, problem) in cases {
        let err = failed(expr);
        assert!(err.to_string().contains(problem), "{expr}: {err}");
    }
}

#[test]
fn a_named_or_spread_computed_argument_is_refused_not_ignored() {
    let config = Config::default();
    let task = sample();
    for expr in [
        "changed(\"worktree\", globs: \"src/**\") >= 0 and true",
        "changed(\"worktree\", ..globs) >= 0 and true",
        "touches(path: \"src/lib.rs\") == false and true",
        "count_paths(derived.changes, sets: \"@source\") >= 0 and true",
    ] {
        let err = failed_with(expr, &task, &config);
        assert!(
            err.to_string().contains("positional") || err.to_string().contains("quoted strings"),
            "{expr}: {err}"
        );
    }
}

#[test]
fn a_non_literal_view_reference_is_refused() {
    assert_call(
        &failed_with("in_view(name) and true", &sample(), &Config::default()),
        "in_view() takes one view name",
    );
    let config = view_config("v", "in_view(name) and true");
    assert_call(
        &failed_with("@v and true", &sample(), &config),
        "in_view() takes one view name",
    );
}

#[test]
fn two_views_reaching_one_dependency_compile_it_once() {
    assert!(view_match(
        "[views.a]\nfilter = '@c'\n[views.b]\nfilter = '@c'\n[views.c]\nfilter = ''\n",
        "in_view(\"a\") and in_view(\"b\") and true"
    ));
}

#[test]
fn count_paths_over_two_fields_with_one_set_is_refused() {
    let err = failed_with(
        "count_paths(derived.a, \"@source\") + count_paths(derived.b, \"@source\") > 0 and true",
        &sample(),
        &Config::default(),
    );
    assert!(err.to_string().contains("two fields"), "{err}");
}

#[test]
fn two_computed_calls_of_one_kind_share_a_dispatcher() {
    let expr = "changed(\"worktree\") >= 0 and changed(\"staged\") <= 1 and true";
    assert!(
        crate::filter::expr_problem(expr, &sample(), &Config::default()).is_none(),
        "two changed() calls must compile in one prelude"
    );
}

#[test]
fn a_native_touches_git_error_surfaces() {
    let dir = crate::test_support::tempdir();
    let mut config = Config::default();
    config.git.set_root(dir.path());
    let err = failed_with("touches(\"src/a.rs\") and true", &sample(), &config);
    assert!(
        matches!(
            &err,
            FilterError::Git {
                call: "touches",
                ..
            }
        ),
        "{err:?}"
    );
}

#[test]
fn a_declared_status_literal_passes_the_legend() {
    let legend = parse_config("[[tasks.status]]\nvalue = \"wip\"\n").unwrap();
    assert!(
        parsed("status.name == \"wip\" and true")
            .check_statuses(&legend.tasks.status)
            .is_ok()
    );
}
#[test]
fn native_introspection_names_calls_tags_views_and_set_reads() {
    let filter = parsed(
        "x-kind != none and has_tag(\"found\") and in_view(\"v\") and count(t => t.topo > 1) >= 0",
    );
    assert_name(&filter, "x-kind");
    assert_name(&filter, "topo");
    assert_call_name(&filter, "has_tag");
    assert_call_name(&filter, "count");
    assert_eq!(
        filter.tag_reads(),
        std::collections::BTreeSet::from(["found".to_owned()])
    );
    assert_eq!(filter.view_refs(), ["v"]);
    assert!(filter.reads_set());
    assert!(!filter.reads_path());
    assert!(filter.dict_miss(&sample(), &Config::default()).is_none());
}

#[test]
fn native_reads_path_sees_the_file_fields() {
    let filter = parsed("path == \"tasks/add-auth.typ\" and true");
    assert!(filter.reads_path());
}

#[test]
fn native_check_declared_refuses_an_undeclared_x_path() {
    let config = parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\" } } } }\n",
    )
    .unwrap();
    let err = declared_error(&parsed("x-goals.product.nope == none and true"), &config);
    assert!(
        matches!(&err, FilterError::UnknownPath { name, root, .. } if name == "x-goals.product.nope" && root == "x-goals"),
        "{err:?}"
    );
}
