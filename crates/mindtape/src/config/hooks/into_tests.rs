#![allow(clippy::unwrap_used)]

use super::tests::{config_with, task_at};
use super::{
    ALWAYS, NEVER, desugar_into, matching_flip_hooks, validate_flip_hooks, validate_rm_hooks,
};
use crate::graph::ready::Readiness;
use crate::problem::Problem;

/// Every problem a hook check reports, joined.
fn joined(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|problem| problem.text.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

/// The archive hook the task's TO-BE writes: the class, not the list.
const ARCHIVE: &str = r#"
[[on.flip]]
when = "into_terminal()"
before = [{ show = "archiving" }]
"#;

/// The predicate fires on every status the legend marks terminal, and on no
/// other.
#[test]
fn into_terminal_fires_on_a_flip_into_a_terminal_status() {
    let config = config_with(ARCHIVE);
    let task = task_at("t", "wip");
    let ready = Readiness::empty();
    for target in ["done", "cancelled", "failed"] {
        let fired = matching_flip_hooks(&config, &task, target, &ready).unwrap();
        assert_eq!(fired.len(), 1, "into_terminal() must fire on {target}");
    }
    assert!(
        matching_flip_hooks(&config, &task, "wip", &ready)
            .unwrap()
            .is_empty(),
        "into_terminal() must not fire on a flip into wip"
    );
}

/// A status a project adds to its legend later matches the same hook.
#[test]
fn into_terminal_follows_a_status_added_to_the_legend() {
    let config = config_with(
        "[tasks]\nstatus = [\n  { value = \"open\" },\n  { value = \"archived\", terminal = true },\n]\n\
         [[on.flip]]\nwhen = \"into_terminal()\"\nbefore = [{ show = \"x\" }]\n",
    );
    let fired = matching_flip_hooks(
        &config,
        &task_at("t", "open"),
        "archived",
        &Readiness::empty(),
    )
    .unwrap();
    assert_eq!(fired.len(), 1);
}

/// The predicate is a filter atom, so the rest of the language composes with
/// it, `into("name")` included.
#[test]
fn into_terminal_composes_with_into_and_the_filter_language() {
    let config = config_with(
        "[[on.flip]]\nwhen = 'into_terminal() and into(\"done\")'\nbefore = [{ show = \"x\" }]\n\
         [[on.flip]]\nwhen = 'into_terminal() and \"api\" in tags'\nbefore = [{ show = \"y\" }]\n",
    );
    let mut tagged = task_at("t", "wip");
    tagged.tags = vec!["api".to_owned()];
    let ready = Readiness::empty();

    let done = matching_flip_hooks(&config, &tagged, "done", &ready).unwrap();
    assert_eq!(done.len(), 2, "both hooks match a tagged flip into done");

    let cancelled = matching_flip_hooks(&config, &tagged, "cancelled", &ready).unwrap();
    assert_eq!(cancelled.len(), 1, "only the tag hook matches cancelled");
    assert!(
        cancelled
            .first()
            .unwrap()
            .1
            .when
            .contains("\"api\" in tags")
    );
}

/// A legend with no terminal status gives the predicate nothing to match. The
/// load refuses it rather than letting the hook quietly never fire.
#[test]
fn a_legend_with_no_terminal_status_refuses_into_terminal() {
    let config = config_with(
        "[tasks]\nstatus = [{ value = \"open\" }, { value = \"closed\" }]\n\
         [[on.flip]]\nwhen = \"into_terminal()\"\nbefore = [{ show = \"x\" }]\n",
    );
    let problems = joined(&validate_flip_hooks(&config));
    assert!(problems.contains("on.flip[0].when"), "{problems}");
    assert!(problems.contains("into_terminal()"), "{problems}");
    assert!(config.validate().is_err());
}

/// An empty legend counts as no terminal status.
#[test]
fn an_empty_legend_refuses_into_terminal() {
    let config = config_with(
        "[tasks]\nstatus = []\n\
         [[on.flip]]\nwhen = \"into_terminal()\"\nbefore = [{ show = \"x\" }]\n",
    );
    assert!(joined(&validate_flip_hooks(&config)).contains("into_terminal()"));
    assert!(config.validate().is_err());
}

/// The refusal is about the predicate, not the legend: a hook that uses
/// `into(...)` still loads.
#[test]
fn a_legend_with_no_terminal_status_accepts_other_hooks() {
    let config = config_with(
        "[tasks]\nstatus = [{ value = \"open\" }, { value = \"closed\" }]\n\
         [[on.flip]]\nwhen = 'into(\"closed\")'\nbefore = [{ show = \"x\" }]\n",
    );
    assert_eq!(joined(&validate_flip_hooks(&config)), "");
}

/// A removal stamps no status, so the predicate has nothing to match there.
#[test]
fn into_terminal_is_not_a_removal_predicate() {
    let config =
        config_with("[[on.rm]]\nwhen = \"into_terminal()\"\nbefore = [{ show = \"x\" }]\n");
    let problems = joined(&validate_rm_hooks(&config));
    assert!(problems.contains("on.rm[0].when"), "{problems}");
    assert!(problems.contains("stamps no status"), "{problems}");
    assert!(!problems.contains("unknown function"), "{problems}");
    assert!(config.validate().is_err());
}

/// The desugar reads the legend's terminal flag for the status the flip
/// stamps, the same way `into(...)` becomes a constant.
#[test]
fn desugar_into_rewrites_into_terminal_per_transition() {
    let config = config_with("");
    let legend = &config.tasks.status;
    assert_eq!(desugar_into("into_terminal()", "done", legend), ALWAYS);
    assert_eq!(desugar_into("into_terminal()", "wip", legend), NEVER);
    assert_eq!(
        desugar_into("into_terminal() and into(\"done\")", "done", legend),
        format!("{ALWAYS} and {ALWAYS}")
    );
}

/// The scanner reads a call, not a word: a literal and a longer identifier
/// both pass through.
#[test]
fn into_terminal_skips_string_literals_and_longer_identifiers() {
    let config = config_with("");
    let legend = &config.tasks.status;
    for expr in [
        r#"title.contains("into_terminal()")"#,
        "zinto_terminal()",
        "into_terminal",
    ] {
        assert_eq!(desugar_into(expr, "done", legend), expr);
    }
}
