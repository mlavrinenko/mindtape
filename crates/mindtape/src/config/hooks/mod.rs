//! `[[on.flip]]` binds actions to a task changing status, and `[[on.rm]]` to a
//! task's removal.
//!
//! One user-extensible mechanism for "when a task changes, do something".
//! Printing the open set on the way into work and running a machine-checkable
//! command before a task may close are the same idea seen twice. Both are
//! actions on a flip. Two separate tables would give `Mindtape` two mechanisms
//! for one concept, so there is one table, a few action kinds, and the config
//! states what fires where.
//!
//! ```toml
//! [[on.flip]]
//! when = 'into("wip")'
//! before = [{ list = "@wip", title = "Already in flight" }]
//!
//! [[on.flip]]
//! name = "tests-pass"
//! when = 'into("done") and not ("chore" in tags)'
//! before = [{ run = "just check", gate = true, message = "tests must pass" }]
//! after = [{ run = "just fmt" }]
//! ```
//!
//! `[[on.flip]]` entries append across packs and layers, a later entry named
//! like an earlier one replaces it in place, and `disable` drops one by name
//! ([`crate::config::packs`]), as for `[[tasks.rules]]`.
//!
//! A hook's `before` actions run before the write, so a gate can still refuse
//! it. Its `after` actions run once the write has landed, once per task the
//! hook's `when` matched. They cannot refuse anything: the write already
//! happened, so `gate` is a config error there and a failing command only
//! warns. That is the phase a project uses to refresh what its own write
//! staled, such as a memoized check over the task files.
//!
//! `dir` is the one action that moves a file rather than printing or running
//! something, so it is `after`-only: a project archives a closed task with
//! `after = [{ dir = ".archive" }]`. It takes the date macros and nothing else,
//! and the first matching hook's `dir` wins.
//!
//! `when` is a [filter expression](crate::filter) over the task **as it stands
//! before the write**, so `status.name == "wip"` names the status the task leaves.
//! It also reads two predicates for the status the flip stamps.
//! `into("name")` matches one status, and `into_terminal()` matches any status
//! the legend marks `terminal = true`. Neither is a filter function: the
//! scanner in `into.rs` rewrites each, per transition, into a filter-language
//! constant ([`desugar_into`]) before the expression parses. The whole filter
//! language then composes with them and the evaluator stays unaware of them,
//! the same trick `@view` sugar plays in [`crate::filter::views`].
//!
//! Only `mt flip` and `mt rm` run actions. `mt check`, `mt ls` and every other
//! read command run none, because `mt check` runs inside editors and commit
//! hooks, where a test suite firing would be a surprise. The one config command
//! a read runs is a `[[tasks.waits]]` checker ([`crate::waits`]), which must
//! answer from local state. [`crate::shell`] runs both and states the trust
//! boundary.
//!
//! This module holds the shape and the selection (which hooks fire for a given
//! transition). Running the actions is the CLI's job.
//!
//! # Files
//!
//! - `into.rs`: the `into("status")` and `into_terminal()` scanner a flip's
//!   `when` is rewritten with.
//! - `rm.rs`: `[[on.rm]]`, actions bound to a removal.
//! - `validate.rs`: the load-time checks both hook arrays share.

use std::cell::RefCell;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::Config;
use crate::config::add_hooks::AddHook;
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::shell::ConfigCommand;

/// Hooks keyed by the event that fires them.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct OnConfig {
    /// `[[on.flip]]` entries, in declaration order.
    pub flip: Vec<FlipHook>,
    /// `[[on.add]]` entries, in declaration order. Their shape and validation
    /// live in the add-hook config module.
    pub add: Vec<AddHook>,
    /// `[[on.rm]]` entries, in declaration order. Their shape and validation
    /// live in the rm-hook config module.
    pub rm: Vec<RmHook>,
}

/// One `[[on.flip]]` entry: which transitions it fires on, and what it does.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FlipHook {
    /// Optional name. A later entry with the same name, from a nearer layer
    /// or a pack, replaces an earlier one in place, and `disable` drops it by
    /// name. An unnamed entry always appends and is never replaced. Also the
    /// label `mt config show --origin` prints.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Filter over the task the flip acts on, plus `into("status")` for the
    /// status the flip stamps and `into_terminal()` for any status the legend
    /// marks terminal. Empty fires on every flip.
    #[schemars(extend("x-expression" = "filter"))]
    pub when: String,
    /// Actions to run before the write, in declaration order.
    pub before: Vec<FlipAction>,
    /// Actions to run once the write has landed, in declaration order. They run
    /// once per task this hook's `when` matched. A non-zero exit warns and
    /// never refuses the flip: the write already happened, so `gate` is a
    /// config error here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<FlipAction>,
}

/// The fields every `[[on.*]]` hook carries, so one selection, one listing and
/// one load-time check read both hook arrays.
pub(crate) trait HookFields {
    /// The hook's `name`, `when` and `before`, in that order.
    fn parts(&self) -> (Option<&str>, &str, &[FlipAction]);

    /// The hook's after-the-write actions, in declaration order.
    fn after(&self) -> &[FlipAction];
}

/// Implement [`HookFields`] for a hook struct whose fields are `name`, `when`,
/// `before` and the after-the-write list `$field`. Every `[[on.*]]` entry
/// shares that shape.
macro_rules! impl_hook_fields {
    ($hook:ty, $field:ident) => {
        impl HookFields for $hook {
            fn parts(&self) -> (Option<&str>, &str, &[FlipAction]) {
                (self.name.as_deref(), &self.when, &self.before)
            }

            fn after(&self) -> &[FlipAction] {
                &self.$field
            }
        }
    };
}

impl_hook_fields!(FlipHook, after);

/// One action of an `[[on.flip]]` or `[[on.rm]]` entry. Set exactly one of
/// `show`, `list`, `run` and `dir`, or set `gate = true` with no `run`.
// The kinds share one flat TOML shape, so a mistyped or conflicting entry
// fails as a config error naming the problem, rather than as a parse error.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FlipAction {
    /// Print a message with `{ show = "text" }`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<String>,
    /// Print the matching tasks with `{ list = "filter or @view" }`.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<String>,
    /// Run a command with `{ run = "command" }`, through the platform shell
    /// (`sh -c`, or `cmd /C` on Windows), or with `{ run = ["program", "arg"] }`,
    /// directly with no shell. A gating action may omit it, and then the gate
    /// refuses the write whenever the entry's `when` matches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<ConfigCommand>,
    /// Move the task's file into this project-root-relative folder, keeping its
    /// name, with `{ dir = ".archive" }`. Every edge follows the file. Takes the
    /// date macros `{date}`, `{date:FMT}`, `{yy}`, `{mm}` and `{dd}`. `after`
    /// only, and the first matching hook's `dir` wins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    /// Heading printed above a `list`'s table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Explanation printed when `run` exits non-zero, or when a gate with no
    /// `run` refuses the write.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Whether a non-zero exit from `run` refuses the write. With no `run`, the
    /// gate refuses every write the entry's `when` matches. Applies to a `run`
    /// action or a gate with no `run`.
    pub gate: bool,
}

/// A [`FlipAction`] resolved to the one kind it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind<'a> {
    /// Print `.0` verbatim.
    Show(&'a str),
    /// Print the tasks matching `filter`, under an optional `title`.
    List {
        /// Filter expression or `@view` reference.
        filter: &'a str,
        /// Heading printed above the table.
        title: Option<&'a str>,
    },
    /// Execute `command`, or nothing when `command` is `None`: a gate
    /// declaring no `run` refuses unconditionally whenever its hook's `when`
    /// matches. `kind()` only ever produces a `None` command alongside
    /// `gate: true`.
    Run {
        /// The command, either a line for the platform shell or an array that
        /// runs without a shell. `None` for a run-less gate.
        command: Option<&'a ConfigCommand>,
        /// Whether a non-zero exit (or, with no command, always) refuses the
        /// write.
        gate: bool,
        /// Explanation printed on a non-zero exit or an unconditional refusal.
        message: Option<&'a str>,
    },
    /// Move the task's file into the folder `.0` names, project-root-relative.
    Dir(&'a str),
}

impl FlipAction {
    /// Resolve which kind this action declares.
    ///
    /// # Errors
    /// Returns a message that specifies the problem when the action has no
    /// kind (no `show` / `list` / `run` / `dir`, and no `gate = true` either),
    /// more than one, or a modifier belonging to a different kind (`title`
    /// outside `list`, `gate` / `message` outside `run`).
    pub fn kind(&self) -> Result<ActionKind<'_>, String> {
        let kinds = [
            self.show.is_some(),
            self.list.is_some(),
            self.run.is_some(),
            self.dir.is_some(),
        ];
        if kinds.iter().filter(|declared| **declared).count() > 1 {
            return Err("action declares more than one of show, list, run and dir".to_owned());
        }
        if let Some(text) = self.show.as_deref() {
            self.reject_modifiers()?;
            return Ok(ActionKind::Show(text));
        }
        if let Some(filter) = self.list.as_deref() {
            reject(&[
                ("gate", self.gate, "run"),
                ("message", self.message.is_some(), "run"),
            ])?;
            return Ok(ActionKind::List {
                filter,
                title: self.title.as_deref(),
            });
        }
        if let Some(dir) = self.dir.as_deref() {
            self.reject_modifiers()?;
            return Ok(ActionKind::Dir(dir));
        }
        // A command runs it; `gate = true` alone (no command) still resolves —
        // a run-less gate that refuses unconditionally.
        if self.run.is_some() || self.gate {
            reject(&[("title", self.title.is_some(), "list")])?;
            return Ok(ActionKind::Run {
                command: self.run.as_ref(),
                gate: self.gate,
                message: self.message.as_deref(),
            });
        }
        Err("action declares no kind: set show, list, run, dir or gate = true".to_owned())
    }

    /// Reject a `title`, `gate` or `message` that belongs to another kind.
    ///
    /// # Errors
    /// Returns the message [`reject`] builds for the first one present.
    fn reject_modifiers(&self) -> Result<(), String> {
        reject(&[
            ("title", self.title.is_some(), "list"),
            ("gate", self.gate, "run"),
            ("message", self.message.is_some(), "run"),
        ])
    }
}

/// Reject any modifier in `set` that is present but belongs to another action
/// kind, naming the kind that owns it.
fn reject(set: &[(&str, bool, &str)]) -> Result<(), String> {
    for (name, present, owner) in set {
        if *present {
            return Err(format!(
                "{} applies only to {owner} actions",
                crate::config::quote(name)
            ));
        }
    }
    Ok(())
}

/// A hook whose `when` expression failed to evaluate.
#[derive(Debug, Error)]
#[error("{section}[{index}].when: {source}: {}", crate::config::quote(.when))]
pub struct HookError {
    /// The hook array the entry sits in: `on.flip` or `on.rm`.
    pub section: &'static str,
    /// Position of the offending hook in that array.
    pub index: usize,
    /// The `when` expression that failed.
    pub when: String,
    /// The underlying filter failure. Boxed, so a `Result` that carries a
    /// `HookError` stays under clippy's `result_large_err` size.
    #[source]
    pub source: Box<FilterError>,
}

/// The `[[on.flip]]` hooks that fire when the flip stamps `task` `target`, in
/// declaration order, each with its position in `config.on.flip`. The position
/// is what a caller remembers to run the hook's `after` actions once the write
/// lands.
///
/// `task` is the artifact as it stands before the write, so `when` reads the
/// status the task leaves. `target` answers `into(...)`. The caller computes
/// `readiness` over the whole loaded set (see [`Readiness::compute`]) for the
/// `ready` / `blocked` predicates.
///
/// # Errors
/// Returns [`HookError`] when a `when` expression fails to parse or names an
/// unknown field or view.
pub fn matching_flip_hooks<'a>(
    config: &'a Config,
    task: &Task,
    target: &str,
    readiness: &Readiness,
) -> Result<Vec<(usize, &'a FlipHook)>, HookError> {
    matching(&config.on.flip, "on.flip", |hook| {
        fires(hook, task, target, config, readiness)
    })
}

/// The hooks of `hooks` whose `when` matches, in declaration order, each with
/// its position in the array. `section` is the array they sit in, for the error
/// a bad `when` reports.
///
/// # Errors
/// Returns [`HookError`] when a `when` expression fails to parse or names an
/// unknown field or view.
pub(crate) fn matching<'a, H: HookFields>(
    hooks: &'a [H],
    section: &'static str,
    fires: impl Fn(&H) -> Result<bool, FilterError>,
) -> Result<Vec<(usize, &'a H)>, HookError> {
    let mut hits = Vec::new();
    for (index, hook) in hooks.iter().enumerate() {
        let hit = fires(hook).map_err(|source| HookError {
            section,
            index,
            when: hook.parts().1.to_owned(),
            source: Box::new(source),
        })?;
        if hit {
            hits.push((index, hook));
        }
    }
    Ok(hits)
}

/// Whether one hook's `when` matches this transition.
fn fires(
    hook: &FlipHook,
    task: &Task,
    target: &str,
    config: &Config,
    readiness: &Readiness,
) -> Result<bool, FilterError> {
    let source = desugar_into(&hook.when, target, &config.tasks.status);
    hook_filter(&source)?.matches_with(task, config, readiness)
}

thread_local! {
    /// Parsed hook filters, shared by every task call in a flip or removal.
    /// A clone shares the compiled query cache, keyed by its config, so a
    /// batch parses and compiles each hook's `when` once rather than once per
    /// task.
    static HOOK_FILTERS: RefCell<HashMap<String, Filter>> = RefCell::new(HashMap::new());
}

/// Parse `source` as a hook filter, reusing the cached parse when this thread
/// already saw the same expression.
pub(super) fn hook_filter(source: &str) -> Result<Filter, FilterError> {
    if let Some(filter) = HOOK_FILTERS.with(|cache| cache.borrow().get(source).cloned()) {
        return Ok(filter);
    }
    let filter = Filter::parse(source)?;
    HOOK_FILTERS.with(|cache| {
        cache.borrow_mut().insert(source.to_owned(), filter.clone());
    });
    Ok(filter)
}

mod into;
pub(crate) use into::{
    ALWAYS, NEVER, desugar_into_terminal, is_ident_char, parse_named_call, scan_expression,
    uses_into_terminal,
};
pub use into::{desugar_into, into_targets, rewrite_into};

mod rm;
pub use rm::{RmHook, matching_rm_hooks};

mod validate;
pub(crate) use validate::{
    after_problems, no_dir_problems, validate_flip_hooks, validate_rm_hooks,
};

#[cfg(test)]
mod into_tests;

#[cfg(test)]
mod rm_tests;

#[cfg(test)]
mod tests;
