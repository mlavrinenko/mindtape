//! The context threaded through the filter walk and the field resolver.
//!
//! Split out of `filter/mod.rs` for the file-size gate. [`Ctx`] carries the
//! task under test, the config, the readiness oracle, the `in_view` depth, the
//! dry-run flag, and, for an `[[on.add]]` `when` only, the pre-hook draft
//! `old("field")` reads.

use crate::config::Config;
use crate::filter::{FilterError, Readiness};
use crate::model::Task;
use crate::model::fields::{self, FieldValue};

/// Shared context threaded through the filter walk. It holds the task under
/// test, the config (framework scores, terminal set, view lookup), the
/// readiness oracle (`ready` / `blocked`), and the current `in_view` recursion
/// depth. It also records whether this is the load-time dry run, and the
/// pre-hook draft when one exists.
pub(crate) struct Ctx<'a> {
    pub(crate) task: &'a Task,
    pub(crate) config: &'a Config,
    pub(crate) readiness: &'a Readiness,
    pub(crate) depth: usize,
    pub(crate) dry: bool,
    /// Whether the task exists in the commit state the caller reads: `Some`
    /// only under a task-scope commit rule's `head(...)` / `staged(...)` /
    /// `worktree(...)`, where `exists` means something.
    pub(crate) exists: Option<bool>,
    /// The task before any `[[on.add]]` action ran. `Some` only inside an
    /// add hook's `when`. Every other caller leaves it `None`, so `old()`
    /// refuses there instead of inventing a value.
    pub(crate) old: Option<&'a Task>,
    /// Whether the expression is the legacy inner filter of a task-scope
    /// commit rule (`head(...)` / `staged(...)` / `worktree(...)`), which
    /// still uses the old helper words until the commit record migrates to
    /// Typst. Every filter surface rejects a retired word.
    pub(crate) legacy: bool,
}

impl<'a> Ctx<'a> {
    /// A context reading `task` as one commit state holds it
    /// ([`crate::commit::task_expr`]): `exists` answers whether the state holds
    /// the file at all, and `readiness` covers that state's task set.
    pub(crate) fn in_state(
        task: &'a Task,
        config: &'a Config,
        readiness: &'a Readiness,
        exists: bool,
        dry: bool,
    ) -> Self {
        Ctx {
            task,
            config,
            readiness,
            depth: 0,
            dry,
            exists: Some(exists),
            old: None,
            legacy: true,
        }
    }

    /// The same context evaluating `task` instead: what `count` hands its
    /// argument for each task it counts.
    pub(crate) fn over<'b>(&self, task: &'b Task) -> Ctx<'b>
    where
        'a: 'b,
    {
        Ctx {
            task,
            config: self.config,
            readiness: self.readiness,
            depth: self.depth,
            dry: self.dry,
            // Every task of a state's set is present in it.
            exists: self.exists.map(|_| true),
            // The pre-hook draft belongs to the task being added, not to a
            // sibling `count(...)` walks.
            old: None,
            legacy: self.legacy,
        }
    }

    /// The same context one `in_view` level deeper.
    pub(crate) fn deeper(&self) -> Ctx<'a> {
        Ctx {
            task: self.task,
            config: self.config,
            readiness: self.readiness,
            depth: self.depth + 1,
            dry: self.dry,
            exists: self.exists,
            old: self.old,
            legacy: self.legacy,
        }
    }
}

/// Resolve a field name to its value on `task`, via the shared
/// [`crate::model::fields`] registry, the single place that wires every
/// generically comparable field. A collection field (`tags`, `links`) reads
/// from [`crate::model::collection`] first, since its value is a list of text
/// or records rather than a scalar. A field usable here is usable in `--sort`
/// too. `pub(crate)` so [`crate::filter::predicates`]'s
/// `present`/`contains_value` can share it.
pub(crate) fn field_value(
    task: &Task,
    name: &str,
    config: &Config,
) -> Result<FieldValue, FilterError> {
    if let Some(field) = crate::model::collection::collection(name) {
        return Ok((field.get)(task));
    }
    if let Some(value) = crate::filter::predicates::estimate_unit(task, name, config) {
        return value;
    }
    if fields::is_derived(name) {
        return fields::derived(task, name, config)
            .ok_or_else(|| FilterError::UnknownField(name.to_owned()));
    }
    if fields::is_extra(name) {
        declared_extra(name, config)?;
        return crate::filter::predicates::extra_value(task, name, config);
    }
    fields::get(name)
        .map(|def| (def.get)(task, config))
        .ok_or_else(|| FilterError::UnknownField(name.to_owned()))
}

/// Refuse an `x-` name `[tasks.fields]` does not declare. A filter reads only
/// a declared field, the same rule the loader applies to a task file.
pub(crate) fn declared_extra(name: &str, config: &Config) -> Result<(), FilterError> {
    if config.tasks.declares(name) {
        return Ok(());
    }
    Err(FilterError::UndeclaredXField {
        name: name.to_owned(),
        root: fields::root_of(name).to_owned(),
    })
}
