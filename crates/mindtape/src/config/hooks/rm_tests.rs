#![allow(clippy::unwrap_used)]

use super::{matching_rm_hooks, validate_rm_hooks};
use crate::config::{Config, parse_config};
use crate::graph::ready::Readiness;
use crate::model::{Status, Task};
use crate::test_support::bare_task;

/// A task at `status` carrying `tags`.
fn task(status: &str, tags: &[&str]) -> Task {
    let mut task = bare_task("t");
    task.status = Some(Status {
        name: status.to_owned(),
        date: None,
        note: None,
    });
    task.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
    task
}

fn config(toml: &str) -> Config {
    parse_config(toml).unwrap()
}

/// The `when` of each hook that fires for `task`, in declaration order.
fn fired(config: &Config, task: &Task) -> Vec<String> {
    matching_rm_hooks(config, task, &Readiness::empty())
        .unwrap()
        .iter()
        .map(|hook| hook.when.clone())
        .collect()
}

/// Every problem `validate_rm_hooks` reports, joined.
fn problems(toml: &str) -> String {
    validate_rm_hooks(&config(toml))
        .iter()
        .map(|problem| problem.text.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

#[test]
fn a_hook_fires_on_the_tasks_its_when_matches() {
    let config = config(
        "[[on.rm]]\nwhen = '\"chore\" in tags'\nbefore = [{ show = \"a\" }]\n\
         [[on.rm]]\nwhen = 'status != none and status.name == \"done\"'\nbefore = [{ show = \"b\" }]\n\
         [[on.rm]]\nwhen = ''\nbefore = [{ show = \"c\" }]\n",
    );
    assert_eq!(
        fired(&config, &task("done", &["chore"])),
        [
            r#""chore" in tags"#,
            r#"status != none and status.name == "done""#,
            ""
        ]
    );
    assert_eq!(fired(&config, &task("wip", &[])), [""]);
    assert!(fired(&Config::default(), &task("wip", &[])).is_empty());
}

#[test]
fn an_unevaluable_when_names_its_section_and_index() {
    let config = config("[[on.rm]]\nwhen = 'no_such_field == 1'\nbefore = [{ show = \"x\" }]\n");
    let err = matching_rm_hooks(&config, &task("wip", &[]), &Readiness::empty()).unwrap_err();
    assert_eq!((err.section, err.index), ("on.rm", 0));
    assert!(err.to_string().contains("on.rm[0].when"), "{err}");
}

/// Every problem `validate_rm_hooks` reports, each from a config that is
/// otherwise well-formed.
#[test]
fn validation_reports_each_problem() {
    let bad_when = "[[on.rm]]\nwhen = 'no_such_field == 1'\nbefore = [{ show = \"x\" }]\n";
    assert!(problems(bad_when).contains("on.rm[0].when"));
    assert!(problems("[[on.rm]]\nwhen = ''\nbefore = []\n").contains("no actions"));
    let ghost = "[[on.rm]]\nwhen = ''\nbefore = [{ list = \"@ghost\" }]\n";
    assert!(problems(ghost).contains("on.rm[0].before[0].list"));
    let no_kind = "[[on.rm]]\nwhen = ''\nbefore = [{ title = \"x\" }]\n";
    assert!(problems(no_kind).contains("on.rm[0].before[0]"));
    let blank = "[[on.rm]]\nwhen = ''\nbefore = [{ run = \"\" }]\n";
    assert!(problems(blank).contains("on.rm[0].before[0].run: empty command"));
    // A removal leaves no file to move, so `dir` has nothing to act on in
    // either list.
    let before = "[[on.rm]]\nwhen = ''\nbefore = [{ dir = \".archive\" }]\n";
    assert!(problems(before).contains("on.rm[0].before[0].dir"));
    let after =
        "[[on.rm]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ dir = \".archive\" }]\n";
    assert!(problems(after).contains("on.rm[0].after[0].dir"));
}

/// A removal stamps no status, so `into(...)` is not a filter function here:
/// the load refuses it rather than letting the hook quietly never fire.
#[test]
fn into_is_not_a_removal_predicate() {
    let toml = "[[on.rm]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"x\" }]\n";
    assert!(problems(toml).contains("on.rm[0].when"));
    assert!(config(toml).validate().is_err());
}

/// A valid hook passes both the module check and the whole-config check
/// `mt check` runs, whether its gate runs a command or refuses on `when`
/// alone.
#[test]
fn a_valid_hook_passes_validation() {
    for actions in [
        r#"{ list = "@wip", title = "T" }, { run = "true", gate = true }"#,
        r#"{ gate = true, message = "clean the worktree first" }"#,
    ] {
        let toml = format!(
            "[views.wip]\nfilter = 'status == \"wip\"'\n\
             [[on.rm]]\nname = \"clean\"\nwhen = '\"chore\" in tags and not terminal'\n\
             before = [{actions}]\n"
        );
        assert!(validate_rm_hooks(&config(&toml)).is_empty(), "{toml}");
        assert!(config(&toml).validate().is_ok(), "{toml}");
    }
}

/// Two entries sharing a name can only come from one file, and the whole-config
/// check reports both.
#[test]
fn two_hooks_in_one_file_cannot_share_a_name() {
    let config = config(
        "[[on.rm]]\nname = \"clean\"\nwhen = ''\nbefore = [{ show = \"a\" }]\n\
         [[on.rm]]\nname = \"clean\"\nwhen = ''\nbefore = [{ show = \"b\" }]\n",
    );
    let err = config.validate().unwrap_err();
    assert!(err.text.contains("on.rm"), "{err}");
}

/// A malformed hook is a load error, so no command ever reaches the run path.
#[test]
fn a_malformed_hook_fails_config_validation() {
    let toml = "[[on.rm]]\nwhen = 'no_such_field == 1'\nbefore = [{ show = \"x\" }]\n";
    assert!(config(toml).validate().is_err());
}
