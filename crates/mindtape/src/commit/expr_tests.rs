#![allow(clippy::unwrap_used)]

use super::{CommitExpr, commit_expr_problem};
use crate::commit::CommitRecord;
use crate::config::Config;
use crate::parse_config;

fn commit() -> CommitRecord {
    CommitRecord {
        subject: "docs: fix a typo".to_owned(),
        refs: vec!["parser".to_owned()],
        files: vec!["docs/guide.md".to_owned(), "src/lib.rs".to_owned()],
        changed_tasks: Vec::new(),
        renamed_from: Vec::new(),
        tasks_only: false,
        in_range: false,
        is_merge: false,
        tasks: Vec::new(),
        trailers: vec!["Changelog: none".to_owned(), "Refs: parser".to_owned()],
    }
}

fn eval(expr: &str) -> bool {
    eval_commit(expr, &commit())
}

fn eval_commit(expr: &str, record: &CommitRecord) -> bool {
    let config = Config::default();
    CommitExpr::parse(expr, &config)
        .unwrap()
        .matches(record, &config)
        .unwrap()
}

/// Evaluate `expr` over the fixture commit with the two range flags set.
fn eval_with(expr: &str, in_range: bool, is_merge: bool) -> bool {
    eval_commit(
        expr,
        &CommitRecord {
            in_range,
            is_merge,
            ..commit()
        },
    )
}

fn problem_of(expr: &str) -> Option<String> {
    commit_expr_problem(expr, &Config::default()).map(|problem| problem.text)
}

/// `src/old.rs` renamed to `src/new.rs`, beside an edit to `docs/a.md`.
fn renamed() -> CommitRecord {
    CommitRecord {
        files: vec![
            "docs/a.md".to_owned(),
            "src/new.rs".to_owned(),
            "src/old.rs".to_owned(),
        ],
        renamed_from: vec!["src/old.rs".to_owned()],
        ..CommitRecord::default()
    }
}

#[test]
fn trailers_are_read_as_whole_lines() {
    assert!(eval(
        "trailers.any(t => t.contains(regex(\"^Changelog: none$\")))"
    ));
    assert!(!eval(
        "trailers.any(t => t.contains(regex(\"^Changelog: yes\")))"
    ));
    assert!(eval("trailers.len() > 0"));
    assert!(
        CommitExpr::parse("trailers.len() == 0", &Config::default())
            .unwrap()
            .matches(&CommitRecord::default(), &Config::default())
            .unwrap()
    );
}

#[test]
fn a_changelog_rule_reads_files_and_trailers_together() {
    let expr = "not files.any(f => f.contains(regex(\"^crates/\"))) \
        or files.any(f => f.contains(regex(\"^CHANGELOG[.]md$\"))) \
        or trailers.any(t => t.contains(regex(\"^Changelog: none$\")))";
    assert!(eval(expr));
}

#[test]
fn count_files_counts_a_rename_once_as_its_destination() {
    let config = Config::default();
    let holds = |expr: &str| {
        CommitExpr::parse(expr, &config)
            .unwrap()
            .matches(&renamed(), &config)
            .unwrap()
    };
    assert!(holds("count_paths(files, \"src/**\") == 1"));
    assert!(holds("count_paths(files) == 2"));
    // The source side no longer counts, so a rename into an excluded path is free.
    assert!(holds("count_paths(files, \"!src/new.rs\") == 1"));
    // `files` itself still sees both sides.
    assert!(holds(
        "files.any(f => f.contains(regex(\"^src/old[.]rs$\")))"
    ));
}

#[test]
fn a_named_path_set_is_read_where_a_glob_is() {
    let config = parse_config(
        "[dicts.source]\ncase = \"exact\"\nvalues = [\"src/**\", \"!**/*test*.rs\"]\n",
    )
    .unwrap();
    let holds = |expr: &str, commit: &CommitRecord| {
        CommitExpr::parse(expr, &config)
            .unwrap()
            .matches(commit, &config)
            .unwrap()
    };
    assert!(holds("count_paths(files, \"@source\") == 1", &renamed()));
    assert!(holds("count_paths(files, \"@source\") == 1", &commit()));
    assert!(commit_expr_problem("count_paths(files, \"@nosuch\") == 1", &config).is_some());
    let folded = parse_config("[dicts.source]\nvalues = [\"src/**\"]\n").unwrap();
    let problem = commit_expr_problem("count_paths(files, \"@source\") == 1", &folded).unwrap();
    assert!(problem.contains("exact"), "{problem}");
}

#[test]
fn in_range_is_true_only_for_a_commit_read_from_a_range() {
    assert!(eval_with("in-range", true, false));
    assert!(!eval_with("in-range", false, false));
    assert!(eval_with("not in-range", false, false));
    assert!(problem_of("in-range").is_none());
    let refused = problem_of("status == \"wip\"").unwrap();
    assert!(
        refused.contains("subject, refs, files, trailers, tasks-only, in-range, is-merge;"),
        "{refused}"
    );
}

#[test]
fn is_merge_is_true_only_for_a_merge() {
    assert!(eval_with("is-merge", false, true));
    assert!(!eval_with("is-merge", false, false));
    assert!(eval_with("not is-merge", false, false));
    assert!(problem_of("is-merge").is_none());
}

#[test]
fn fields_read_the_commit() {
    assert!(eval(
        "refs.len() > 0 and files.len() > 0 and subject.len() > 0"
    ));
    assert!(!eval("refs.len() == 0"));
    assert!(!eval("tasks-only"));
    assert!(eval("subject == \"docs: fix a typo\""));
    assert!(eval("subject != \"feat\" and subject > \"a\""));
    assert!(eval(""));
}

#[test]
fn count_files_counts_what_the_globs_admit() {
    assert!(eval("count_paths(files, \"**\") == 2"));
    assert!(eval("count_paths(files) == 2"));
    assert!(eval("count_paths(files, \"!docs/**\") == 1"));
    assert!(eval(
        "count_paths(files, \"src/**\", \"docs/**\", \"!**/*.md\") <= 1"
    ));
    assert!(!eval("count_paths(files, \"nothing/**\") > 0"));
}

#[test]
fn count_files_refuses_other_fields_and_bad_globs() {
    for expr in [
        "count_paths(refs, \"**\") == 1",
        "count_paths() == 1",
        "count_paths(files, \"[\") == 1",
        "count_paths(files, refs) == 1",
    ] {
        assert!(problem_of(expr).is_some(), "{expr}");
    }
}

#[test]
fn matches_over_a_list_is_any_entry() {
    assert!(eval("files.any(f => f.contains(regex(\"^docs/\")))"));
    assert!(eval("files.any(f => f.contains(regex(\"^src/\")))"));
    assert!(!eval("files.any(f => f.contains(regex(\"^services/\")))"));
    assert!(eval("refs.any(r => r.contains(regex(\"^pars\")))"));
    assert!(eval("subject.contains(regex(\"^docs\"))"));
    assert!(eval(
        "files.filter(f => f.contains(regex(\"^docs/\"))).len() == 1"
    ));
}

#[test]
fn an_empty_commit_has_nothing() {
    let empty = CommitRecord::default();
    let config = Config::default();
    let holds = |expr: &str| {
        CommitExpr::parse(expr, &config)
            .unwrap()
            .matches(&empty, &config)
            .unwrap()
    };
    assert!(holds(
        "refs.len() == 0 and files.len() == 0 and subject.len() == 0"
    ));
}

#[test]
fn a_task_field_is_refused_naming_what_a_commit_rule_reads() {
    let problem = problem_of("status == \"wip\"").unwrap();
    assert!(problem.contains("status"), "{problem}");
    assert!(
        problem.contains("subject, refs, files, trailers, tasks-only"),
        "{problem}"
    );
    assert!(problem_of("terminal").is_some());
    assert!(problem_of("has(title)").is_some());
}

#[test]
fn malformed_expressions_are_named() {
    for bad in [
        "files.any(",
        "subject",
        "1 + 2",
        "subject ==",
        "refs",
        "subject.contains(regex(\"(\"))",
    ] {
        assert!(problem_of(bad).is_some(), "{bad} should be refused");
    }
    assert!(problem_of("not tasks-only or refs.len() > 0").is_none());
}

#[test]
fn a_compile_error_carries_the_author_line_and_column() {
    let problem = problem_of("(not tasks-only\nand bogus)").unwrap();
    assert!(problem.contains("(line 2, column 5)"), "{problem}");
}

#[test]
fn a_derived_field_is_refused_in_a_commit_rule() {
    let problem = problem_of("derived.changes == \"x\"").unwrap();
    assert!(
        problem.contains("not available to commit rules"),
        "{problem}"
    );
}

#[test]
fn debug_and_scope_mismatches_are_refused() {
    let config = Config::default();
    let commit = CommitExpr::parse("subject == \"x\"", &config).unwrap();
    let task_scope = CommitExpr::parse_task("named", &config).unwrap();
    assert!(format!("{commit:?}").contains("task_scope: false"));
    assert!(format!("{task_scope:?}").contains("task_scope: true"));
    let states = crate::commit::tasks::CommitStates::default();
    let scope = crate::commit::task_expr::TaskScope::new("x", &states, &config);
    let err = commit
        .matches_task(&CommitRecord::default(), &scope)
        .unwrap_err();
    assert!(err.to_string().contains("reads no task"), "{err}");
    let err = task_scope
        .matches(&CommitRecord::default(), &config)
        .unwrap_err();
    assert!(err.to_string().contains("reads one task"), "{err}");
    let err = task_scope.run(&CommitRecord::default(), None).unwrap_err();
    assert!(err.to_string().contains("reads one task"), "{err}");
}

#[test]
fn duplicate_and_multiple_count_path_calls_compile() {
    assert!(eval(
        "count_paths(files, \"**\") == 2 and count_paths(files, \"**\") == 2"
    ));
    assert!(eval(
        "count_paths(files, \"**\") == 2 and count_paths(files, \"!docs/**\") == 1"
    ));
}

#[test]
fn problem_variants_keep_their_places_and_hints() {
    let config = parse_config("[[tasks.status]]\nvalue = \"done\"\n").unwrap();
    let err = CommitExpr::parse_task("into(\"dnoe\")", &config).unwrap_err();
    let problem = super::problem_of_commit(err, true, "into(\"dnoe\")");
    assert!(problem.text.contains("dnoe"), "{problem}");
    let problem = super::problem_of_commit(
        crate::filter::FilterError::UndeclaredXField {
            name: "x-a".to_owned(),
            root: "x-a".to_owned(),
        },
        true,
        "x-a == 1",
    );
    assert!(problem.text.contains("x-a"), "{problem}");
    for err in [
        crate::filter::FilterError::UnknownField("x-a".to_owned()),
        crate::filter::FilterError::UnknownPath {
            name: "x-a".to_owned(),
            root: "x-a".to_owned(),
            declared: "date".to_owned(),
        },
        crate::filter::FilterError::UnknownProperty {
            name: "x-a".to_owned(),
            dictionary: "d".to_owned(),
            property: "p".to_owned(),
            known: Vec::new(),
        },
        crate::filter::FilterError::NoDictionary {
            name: "x-a".to_owned(),
            root: "x-a".to_owned(),
        },
    ] {
        let problem = super::problem_of_commit(err, true, "x-a == 1");
        assert!(problem.text.contains("x-a"), "{problem}");
    }
    let problem = super::problem_of_commit(
        crate::filter::FilterError::Invalid("already (line 1, column 1)".to_owned()),
        false,
        "",
    );
    assert!(problem.text.contains("already"), "{problem}");
}

#[test]
fn a_task_reading_in_a_commit_rule_says_scope_task() {
    for expr in [
        "named",
        "staged(exists)",
        "head(status) == \"wip\"",
        "into(\"done\")",
    ] {
        let problem = problem_of(expr).unwrap();
        assert!(problem.contains("scope = \"task\""), "{expr}: {problem}");
    }
}
