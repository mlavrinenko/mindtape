//! Load-time checks for `[[on.flip]]` and `[[on.rm]]`.
//!
//! A malformed hook is one config error at load, not a surprise halfway
//! through a batch write with some tasks already changed. The check desugars a
//! `when` that has an `into(...)` or an `into_terminal()`, parses it, and
//! dry-runs it against a probe task. Each action must resolve to exactly one
//! kind, and a `list` filter must parse. The check compares a flip's
//! `into(...)` names with the status legend, and refuses `into_terminal()` in a
//! legend with no terminal status or in a removal hook.
//!
//! Each kind is also checked against the list it sits in. `gate` cannot refuse
//! a write that already landed, so it is an `after` error. `dir` moves a file
//! the write has not landed yet, so it is a `before` error, and only a flip's
//! `after` list can hold one at all.
//!
//! Both hook arrays share [`validate_hooks`], so a rule added here covers
//! `[[on.rm]]` as well.

use crate::config::Config;
use crate::model::Task;
use crate::problem::Problem;
use crate::suggest::Unknown;

use super::{
    ActionKind, FlipAction, HookFields, desugar_into, desugar_into_terminal, into_targets,
    uses_into_terminal,
};

/// Check every `[[on.flip]]` entry at config load, returning one message per
/// problem, prefixed with its dotted TOML path.
pub(crate) fn validate_flip_hooks(config: &Config) -> Vec<Problem> {
    let mut problems = into_problems(config);
    problems.extend(validate_hooks(&config.on.flip, "on.flip", config, |when| {
        desugar_into(when, "", &config.tasks.status)
    }));
    problems
}

/// Check every `[[on.rm]]` entry at config load, returning one message per
/// problem, prefixed with its dotted TOML path.
pub(crate) fn validate_rm_hooks(config: &Config) -> Vec<Problem> {
    let mut problems = rm_into_problems(config);
    problems.extend(validate_hooks(&config.on.rm, "on.rm", config, |when| {
        desugar_into_terminal(when, false)
    }));
    for (index, hook) in config.on.rm.iter().enumerate() {
        problems.extend(no_dir_problems(
            &format!("on.rm[{index}].after"),
            hook.after(),
        ));
    }
    problems
}

/// Every `into(...)` name a flip hook names that the status legend does not
/// declare, and every `into_terminal()` in a legend with no terminal status. An
/// empty legend unconstrains the names rather than rejecting every one, and it
/// counts as no terminal status.
fn into_problems(config: &Config) -> Vec<Problem> {
    let legend = &config.tasks.status;
    let terminal = legend.terminal();
    let mut problems = Vec::new();
    for (index, hook) in config.on.flip.iter().enumerate() {
        for name in into_targets(&hook.when) {
            if !legend.is_empty() && !legend.contains(&name) {
                let known = legend.values();
                problems.push(
                    Problem::new(format!(
                        "on.flip[{index}].when: unknown status: {} in into()",
                        crate::config::quote(&name)
                    ))
                    .with(Unknown::near(&name, &known)),
                );
            }
        }
        if terminal.is_empty() && uses_into_terminal(&hook.when) {
            problems.push(Problem::new(format!(
                "on.flip[{index}].when: into_terminal() needs a terminal status; \
                 mark one with `terminal = true` in [[tasks.status]]"
            )));
        }
    }
    problems
}

/// Every `into_terminal()` in an `[[on.rm]]` `when`. A removal stamps no
/// status, so the predicate has nothing to match.
fn rm_into_problems(config: &Config) -> Vec<Problem> {
    config
        .on
        .rm
        .iter()
        .enumerate()
        .filter(|(_, hook)| uses_into_terminal(&hook.when))
        .map(|(index, _)| {
            Problem::new(format!(
                "on.rm[{index}].when: into_terminal() matches a flip into a terminal status, \
                 and a removal stamps no status"
            ))
        })
        .collect()
}

/// Check one hook array: each `when` parses and dry-runs, each entry declares
/// an action, and each action resolves to one kind with a `list` filter that
/// parses. `prepare` rewrites a `when` before it parses, which is where a
/// flip's `into(...)` becomes a filter constant.
fn validate_hooks<H: HookFields>(
    hooks: &[H],
    section: &str,
    config: &Config,
    prepare: impl Fn(&str) -> String,
) -> Vec<Problem> {
    let probe = crate::filter::probe_task(config);
    let mut problems = Vec::new();
    for (index, hook) in hooks.iter().enumerate() {
        let (_, when, before) = hook.parts();
        if let Some(problem) = crate::filter::expr_problem_in_set(&prepare(when), &probe, config) {
            problems.push(problem.under(&format!("{section}[{index}].when")));
        }
        if before.is_empty() && hook.after().is_empty() {
            problems.push(Problem::new(format!(
                "{section}[{index}]: no actions declared"
            )));
        }
        problems.extend(phase_problems(
            &format!("{section}[{index}].before"),
            before,
            &probe,
            config,
            Phase::Before(section),
        ));
        problems.extend(after_problems(
            &format!("{section}[{index}].after"),
            hook.after(),
            &probe,
            config,
        ));
    }
    problems
}

/// Which list an action sits in, and so what it may not do there.
#[derive(Clone, Copy)]
enum Phase<'a> {
    /// Before the write: there is no landed file for `dir` to move. The
    /// section says whether any list of that hook can move one.
    Before(&'a str),
    /// After the write: there is no pending write for `gate` to refuse.
    After,
}

/// Load-time problems in one hook's action list: everything
/// [`action_problems`] answers for, plus the one kind `phase` rules out. `at`
/// is the dotted path the actions sit under.
///
/// An action that already failed [`FlipAction::kind`] earns one problem, not
/// two. One mistake earns one message, and the kind check owns it.
fn phase_problems(
    at: &str,
    actions: &[FlipAction],
    probe: &Task,
    config: &Config,
    phase: Phase<'_>,
) -> Vec<Problem> {
    let mut problems = action_problems(at, actions, probe, config);
    for (slot, action) in actions.iter().enumerate() {
        if action.kind().is_err() {
            continue;
        }
        let refusal = match phase {
            Phase::Before(section) if action.dir.is_some() => {
                Some(dir_in_before(section, at, slot))
            }
            Phase::After if action.gate => Some(format!(
                "{at}[{slot}].gate: an after action runs once the write has landed, so it \
                 cannot refuse it; drop `gate` and let a failing command warn"
            )),
            _ => None,
        };
        problems.extend(refusal.map(Problem::new));
    }
    problems
}

/// The refusal for a `dir` in a `before` list. A flip's `after` list is where
/// it belongs. An `[[on.rm]]` has no list that can move a file, so pointing
/// there sends the reader to a list that refuses it too.
fn dir_in_before(section: &str, at: &str, slot: usize) -> String {
    if section == "on.rm" {
        return format!("{at}[{slot}].dir: dir applies only to a flip's after list");
    }
    format!(
        "{at}[{slot}].dir: dir moves the task's file, so it runs once the write has landed; \
         move it to `after`"
    )
}

/// Refuse a `dir` action in a list that cannot move a file: `[[on.rm]]`'s
/// `after`, where the file is already gone, and `[[on.add]]`'s, where the
/// destination is a `before` action's job. `at` is the dotted path the actions
/// sit under.
pub(crate) fn no_dir_problems(at: &str, actions: &[FlipAction]) -> Vec<Problem> {
    actions
        .iter()
        .enumerate()
        .filter(|(_, action)| action.dir.is_some())
        .map(|(slot, _)| {
            Problem::new(format!(
                "{at}[{slot}].dir: dir applies only to a flip's after list"
            ))
        })
        .collect()
}

/// Load-time problems in one hook's after-the-write actions: everything a
/// `before` entry answers for, plus a `gate`, which cannot refuse a write that
/// already landed. `at` is the dotted path the actions sit under.
pub(crate) fn after_problems(
    at: &str,
    actions: &[FlipAction],
    probe: &Task,
    config: &Config,
) -> Vec<Problem> {
    phase_problems(at, actions, probe, config, Phase::After)
}

/// Load-time problems in one hook's before-the-write actions: an unresolvable
/// kind, or a `list` filter that does not parse or evaluate. `at` is the dotted
/// path the actions sit under, such as `on.flip[0].before`.
fn action_problems(
    at: &str,
    actions: &[FlipAction],
    probe: &Task,
    config: &Config,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (slot, action) in actions.iter().enumerate() {
        let at = format!("{at}[{slot}]");
        match action.kind() {
            Err(message) => problems.push(Problem::new(format!("{at}: {message}"))),
            Ok(ActionKind::List { filter, .. }) => {
                if let Some(problem) = crate::filter::expr_problem_in_set(filter, probe, config) {
                    problems.push(problem.under(&format!("{at}.list")));
                }
            }
            Ok(ActionKind::Run {
                command: Some(command),
                ..
            }) if command.is_blank() => {
                problems.push(Problem::new(format!("{at}.run: empty command")));
            }
            Ok(ActionKind::Dir(text)) => {
                if let Err(message) = crate::config::add_hooks_dir::validate_date_dir(text) {
                    problems.push(Problem::new(format!("{at}.dir: {message}")));
                }
            }
            Ok(_) => {}
        }
    }
    problems
}
