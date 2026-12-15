#![allow(clippy::unwrap_used)]

use super::{TaskScope, task_expr_problem};
use crate::commit::CommitRecord;
use crate::commit::expr::{CommitExpr, commit_expr_problem};
use crate::commit::tasks::{CommitStates, ProjectState};
use crate::config::{Config, parse_config};
use crate::model::{Status, Task};
use crate::test_support::bare_task;
use crate::test_support::tempdir;

fn config() -> Config {
    parse_config("[tasks]\nroots = [\"tasks\"]\n").unwrap()
}

fn at(status: &str) -> Task {
    let mut task = bare_task("parser");
    task.status = Some(Status {
        name: status.to_owned(),
        date: Some("2026-06-01".to_owned()),
        note: None,
    });
    task
}

/// `parser` wip at `HEAD`, closed in the index, and absent from the working
/// tree.
fn states(config: &Config) -> CommitStates {
    CommitStates {
        head: ProjectState::new(
            vec![at("wip")],
            config,
            std::path::Path::new(""),
            Vec::new(),
        ),
        staged: ProjectState::new(
            vec![at("done")],
            config,
            std::path::Path::new(""),
            Vec::new(),
        ),
        worktree: Some(ProjectState::new(
            Vec::new(),
            config,
            std::path::Path::new(""),
            Vec::new(),
        )),
    }
}

fn commit(refs: &[&str]) -> CommitRecord {
    CommitRecord {
        refs: refs.iter().map(|stem| (*stem).to_owned()).collect(),
        ..CommitRecord::default()
    }
}

fn commit_with(refs: &[&str], changed_tasks: &[&str]) -> CommitRecord {
    CommitRecord {
        refs: refs.iter().map(|stem| (*stem).to_owned()).collect(),
        changed_tasks: changed_tasks
            .iter()
            .map(|stem| (*stem).to_owned())
            .collect(),
        ..CommitRecord::default()
    }
}

fn holds(expr: &str, commit: &CommitRecord) -> bool {
    let config = config();
    let states = states(&config);
    let scope = TaskScope::new("parser", &states, &config);
    CommitExpr::parse_task(expr, &config)
        .unwrap()
        .matches_task(commit, &scope)
        .unwrap()
}

#[test]
fn each_wrapper_reads_its_own_state() {
    let none = commit(&[]);
    assert!(holds("head(status.name == \"wip\")", &none));
    assert!(holds(
        "staged(status.name == \"done\") and staged(terminal)",
        &none
    ));
    assert!(holds(
        "head(exists) and staged(exists) and not worktree(exists)",
        &none
    ));
    assert!(holds("head(status.name) != staged(status.name)", &none));
    assert!(holds("staged(status.name) == \"done\"", &none));
    assert!(holds(
        "staged(tasks.filter(t => t.terminal).len() == 1)",
        &none
    ));
}

#[test]
fn into_is_a_flip_between_head_and_staged() {
    let none = commit(&[]);
    assert!(holds("into(\"done\")", &none));
    assert!(!holds("into(\"wip\")", &none));
    assert!(holds("into(\"done\") and named", &commit(&["parser"])));
}

/// `into_terminal()` reads the status a flip stamps, and a commit rule has no
/// target status. The prelude defines `into(...)` alone.
#[test]
fn into_terminal_is_unknown_in_a_commit_rule() {
    let config = config();
    let problem = task_expr_problem("into_terminal()", &config).unwrap();
    assert!(problem.contains("into_terminal"), "{problem}");
}

#[test]
fn named_reads_the_trailer() {
    assert!(holds("named", &commit(&["parser"])));
    assert!(!holds("named", &commit(&["lexer"])));
}

fn named_task(stem: &str) -> Task {
    bare_task(stem)
}

/// `parser` closed in the index, while `HEAD` also held `lexer`, which the
/// index keeps or drops.
fn with_lexer(config: &Config, keep: bool) -> CommitStates {
    let at_root = std::path::Path::new("");
    let mut staged = vec![at("done")];
    if keep {
        staged.push(named_task("lexer"));
    }
    CommitStates {
        head: ProjectState::new(
            vec![at("wip"), named_task("lexer")],
            config,
            at_root,
            Vec::new(),
        ),
        staged: ProjectState::new(staged, config, at_root, Vec::new()),
        worktree: None,
    }
}

fn reads(expr: &str, states: &CommitStates, commit: &CommitRecord, stem: &str) -> bool {
    let config = config();
    let scope = TaskScope::new(stem, states, &config);
    CommitExpr::parse_task(expr, &config)
        .unwrap()
        .matches_task(commit, &scope)
        .unwrap()
}

fn retires_other(states: &CommitStates, stem: &str) -> bool {
    reads("retires-other", states, &commit(&[]), stem)
}

#[test]
fn retires_other_sees_a_task_the_index_drops() {
    let config = config();
    assert!(retires_other(&with_lexer(&config, false), "parser"));
    assert!(!retires_other(&with_lexer(&config, true), "parser"));
}

#[test]
fn retires_other_ignores_the_task_itself() {
    let config = config();
    // `lexer` is the one the index drops, so for `lexer` there is no other.
    assert!(!retires_other(&with_lexer(&config, false), "lexer"));
    // Nothing leaves: the one-task fixture retires nothing.
    assert!(!retires_other(&states(&config), "parser"));
}

fn records_other(states: &CommitStates, commit: &CommitRecord, stem: &str) -> bool {
    reads("records-other", states, commit, stem)
}

#[test]
fn records_other_counts_a_changed_task_not_this_one() {
    let config = config();
    let states = states(&config);
    assert!(records_other(
        &states,
        &commit_with(&[], &["lexer"]),
        "parser"
    ));
}

#[test]
fn records_other_ignores_the_task_itself() {
    let config = config();
    let states = states(&config);
    assert!(!records_other(
        &states,
        &commit_with(&[], &["parser"]),
        "parser"
    ));
    assert!(!records_other(&states, &commit_with(&[], &[]), "parser"));
}

#[test]
fn the_task_flags_are_bare_when_and_need_a_task_rule() {
    let config = config();
    let states = with_lexer(&config, false);
    assert!(reads("retires-other", &states, &commit(&[]), "parser"));
    assert!(reads(
        "records-other",
        &states,
        &commit_with(&[], &["lexer"]),
        "parser"
    ));
    for name in ["retires-other", "records-other"] {
        let problem = commit_expr_problem(name, &config).unwrap();
        assert!(problem.contains("scope = \"task\""), "{problem}");
    }
}

#[test]
fn a_missing_working_tree_is_an_error_not_a_guess() {
    let config = config();
    let states = CommitStates {
        worktree: None,
        ..states(&config)
    };
    let scope = TaskScope::new("parser", &states, &config);
    let err = CommitExpr::parse_task("worktree(exists)", &config)
        .unwrap()
        .matches_task(&commit(&[]), &scope)
        .unwrap_err();
    assert!(err.to_string().contains("no working tree"), "{err}");
}

#[test]
fn a_bare_task_field_is_refused_naming_the_wrappers() {
    let config = config();
    for bare in ["status == \"done\"", "terminal", "exists", "has(estimate)"] {
        let problem = task_expr_problem(bare, &config).unwrap();
        assert!(problem.contains("staged("), "{bare}: {problem}");
    }
}

#[test]
fn a_task_rule_reaches_a_native_view() {
    let config = parse_config(
        "[views.done]\nfilter = 'status.name == \"done\"'\n\
         [views.all]\nfilter = ''\n",
    )
    .unwrap();
    let states = states(&config);
    let scope = TaskScope::new("parser", &states, &config);
    for expr in [
        "staged(in_view(\"done\"))",
        "staged(in_view(\"all\"))",
        "staged(@done)",
    ] {
        assert!(
            CommitExpr::parse_task(expr, &config)
                .unwrap()
                .matches_task(&commit(&[]), &scope)
                .unwrap(),
            "{expr}"
        );
    }
}

#[test]
fn a_well_formed_task_expression_passes_the_dry_run() {
    let config = config();
    for good in [
        "into(\"done\") or into(\"wip\")",
        "named and (not tasks-only or staged(\"decision\" in tags))",
        "worktree(status.name) != staged(status.name)",
        "staged(changed(\"staged\", \"src/**\") <= 3)",
        "head(ready) or head(blocked)",
        "staged(estimate.len() > 0)",
        "staged(tags.len() <= 2)",
        "staged(status != none and status.name == \"wip\")",
        "staged(status.name == \"wip\")",
        "staged(tasks.filter(t => t.terminal).len() == 1)",
        "staged(title.contains(regex(\"^Fix\")))",
    ] {
        assert_eq!(task_expr_problem(good, &config), None, "{good}");
    }
}

#[test]
fn retired_helper_words_are_refused_inside_a_wrapper() {
    let config = config();
    for bad in [
        "staged(has_link(\"depends-on\"))",
        "staged(miss(estimate))",
        "staged(contains(\"login\"))",
        "staged(starts_with(\"fix\", title))",
        "staged(matches(title, \"^Fix\"))",
        "staged(in_dict(\"mindtape-verbs\", word(title, 1)))",
        "staged(len(tags) <= 2)",
        "staged(count(terminal) <= 1)",
    ] {
        assert!(task_expr_problem(bad, &config).is_some(), "{bad}");
    }
}

#[test]
fn a_malformed_wrapper_or_status_is_refused() {
    let empty = Config::default();
    assert_eq!(task_expr_problem("into(\"done\")", &empty), None);
    let config = config();
    assert!(
        task_expr_problem("into(\"dnoe\")", &config)
            .unwrap()
            .contains("dnoe")
    );
    assert!(task_expr_problem("staged(status, title)", &config).is_some());
    assert!(task_expr_problem("staged(bogus == 1)", &config).is_some());
    assert!(task_expr_problem("staged()", &config).is_some());
}

#[test]
fn an_outer_wrapper_error_keeps_its_line_and_column() {
    let config = config();
    let problem = task_expr_problem("staged(tags.len() > 0) and bogus", &config).unwrap();
    assert!(problem.contains("bogus"), "{problem}");
    assert!(problem.contains("line 1"), "{problem}");
    assert!(task_expr_problem("staged(tags) and (", &config).is_some());
}

#[test]
fn a_wrapper_status_error_keeps_its_variant() {
    let config = config();
    let problem = task_expr_problem("staged(status.name == \"dnoe\")", &config).unwrap();
    assert!(problem.text.contains("dnoe"), "{problem}");
    let problem = task_expr_problem("staged(x-missing == 1)", &config).unwrap();
    assert!(problem.text.contains("x-missing"), "{problem}");
    let err = CommitExpr::parse_task("into(\"dnoe\")", &config).unwrap_err();
    assert!(err.to_string().contains("dnoe"), "{err}");
}

#[test]
fn an_inner_error_carries_the_outer_line_and_column() {
    let problem = task_expr_problem("named and staged(\n  bogus == 1\n)", &config()).unwrap();
    assert!(problem.contains("(line 2, column 3)"), "{problem}");
}

#[test]
fn a_commit_rule_refuses_every_task_reading() {
    for task_only in [
        "named",
        "staged(terminal)",
        "head(status.name) == \"wip\"",
        "into(\"done\")",
    ] {
        let problem = commit_expr_problem(task_only, &Config::default()).unwrap();
        assert!(
            problem.contains("scope = \"task\""),
            "{task_only}: {problem}"
        );
    }
}

#[test]
fn an_absent_task_stand_in_carries_its_stem_as_id() {
    let none = commit(&[]);
    assert!(holds("worktree(id) == \"parser\"", &none));
    assert!(!holds("worktree(status.name == \"wip\")", &none));
    assert!(holds("worktree(status.name != \"wip\")", &none));
}

#[test]
fn changed_passes_the_dry_run_even_where_git_cannot_answer() {
    let mut config = config();
    let dir = tempdir();
    config.git.set_root(dir.path());
    assert_eq!(
        task_expr_problem("staged(changed(\"staged\", \"src/**\") <= 3)", &config),
        None,
        "the load-time dry run must not read git"
    );
}
