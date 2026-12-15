//! The task half of a `scope = "task"` commit rule: the task-scope facts,
//! the state wrappers and the `into(...)` prelude function.
//!
//! A task-scope rule runs once per task the commit changes or names
//! ([`crate::commit::CommitRecord::tasks`]). Its outer expression reads the
//! commit record and the task-scope facts `named`, `retires-other` and
//! `records-other`, plus:
//!
//! - `head(<expr>)`, `staged(<expr>)`, `worktree(<expr>)`: a Typst filter
//!   expression over the task as that state holds it, against that state's
//!   whole task set. In a hook, `head` reads `HEAD` (`HEAD^` under amend) and
//!   `staged` reads the index. In a range check, `head` reads the parent tree
//!   and `staged` reads the commit's tree. `worktree` exists only when
//!   checking the working tree. The wrapper returns the expression's value, so
//!   `worktree(status.name) == staged(status.name)` compares two states.
//! - `into("s")`: the staged status is `s` and the head status is not.
//! - `exists`, inside a wrapper: whether the state holds the task's file.
//!
//! Each wrapper's inner expression compiles as the filter query does and reads
//! the state's own task record, readiness and existence. The outer commit
//! query receives each wrapper's value as a parameter.

use typst::foundations::Value;

use crate::commit::CommitRecord;
use crate::commit::expr::CommitExpr;
use crate::commit::scan::{self, Shift, StateCallScan};
use crate::commit::task_stem;
use crate::commit::tasks::{CommitStates, ProjectState};
use crate::config::Config;
use crate::expr::{byte_offset, line_column};
use crate::filter::{Ctx, Filter, FilterError, answer_value_ctx};
use crate::model::{Status, Task};
use crate::problem::Problem;
use crate::suggest::Unknown;

/// The task a task-scope rule is evaluating, and the states it reads.
#[derive(Debug, Clone, Copy)]
pub struct TaskScope<'a> {
    /// The task's stem.
    pub stem: &'a str,
    /// The project in every state the check reads the commit against.
    pub states: &'a CommitStates,
    /// The config the inner filter expressions resolve against.
    pub config: &'a Config,
    /// The load-time dry run: `changed()` checks its arguments and never
    /// reads git.
    pub(crate) dry: bool,
}

impl<'a> TaskScope<'a> {
    /// The scope of the task `stem` over `states`.
    #[must_use]
    pub const fn new(stem: &'a str, states: &'a CommitStates, config: &'a Config) -> Self {
        Self {
            stem,
            states,
            config,
            dry: false,
        }
    }

    /// `named`: the trailer references this task.
    pub(crate) fn named(&self, commit: &CommitRecord) -> bool {
        commit.refs.iter().any(|stem| stem == self.stem)
    }

    /// `retires-other`: the head state holds a task, not this one, that the
    /// staged state does not.
    pub(crate) fn retires_other(&self) -> bool {
        self.states.head.tasks.iter().any(|task| {
            let stem = task_stem(task);
            stem != self.stem && self.states.staged.task(&stem).is_none()
        })
    }

    /// `records-other`: the commit changes a task file other than this one.
    pub(crate) fn records_other(&self, commit: &CommitRecord) -> bool {
        commit.changed_tasks.iter().any(|stem| stem != self.stem)
    }

    /// The staged status name as `into()` compares it.
    pub(crate) fn staged_status(&self) -> Value {
        self.status_in(&self.states.staged)
    }

    /// The head status name as `into()` compares it.
    pub(crate) fn head_status(&self) -> Value {
        self.status_in(&self.states.head)
    }

    fn status_in(&self, state: &ProjectState) -> Value {
        state
            .task(self.stem)
            .and_then(|task| task.status.as_ref())
            .map_or(Value::None, |status| {
                Value::Str(status.name.as_str().into())
            })
    }

    fn state(&self, name: &str) -> Result<&'a ProjectState, FilterError> {
        match name {
            "head" => Ok(&self.states.head),
            "staged" => Ok(&self.states.staged),
            _ => self.states.worktree.as_ref().ok_or_else(|| {
                FilterError::Invalid("worktree(): there is no working tree to read".to_owned())
            }),
        }
    }
}

/// One wrapper call, compiled as a filter query against its state.
pub(crate) struct StateCall {
    pub(crate) name: &'static str,
    pub(crate) filter: Filter,
    pub(crate) inner_start: usize,
    pub(crate) inner_source: String,
}

impl StateCall {
    /// Evaluate this wrapper over the task in its state.
    pub(crate) fn eval(&self, scope: &TaskScope<'_>) -> Result<Value, FilterError> {
        let state = scope.state(self.name)?;
        let mut absent = Task {
            id: scope.stem.to_owned(),
            ..Task::default()
        };
        absent.status = Some(Status {
            name: String::new(),
            date: None,
            note: None,
        });
        let found = state.task(scope.stem);
        let task = found.unwrap_or(&absent);
        let ctx = Ctx::in_state(
            task,
            scope.config,
            &state.readiness,
            found.is_some(),
            scope.dry,
        );
        answer_value_ctx(&self.filter, &ctx)
    }

    /// Place a filter error from the inner source on the author's outer source.
    pub(crate) fn relocate(&self, err: FilterError, outer: &str) -> FilterError {
        relocate_inner(err, outer, self.inner_start, &self.inner_source)
    }
}

/// A task-scope source with every state wrapper replaced by a parameter, and
/// the compiled wrapper calls in parameter order.
pub(crate) struct Prepared {
    pub(crate) source: String,
    pub(crate) shifts: Vec<Shift>,
    pub(crate) calls: Vec<StateCall>,
}

/// Replace every wrapper call in `source` with `__s<index>` and compile its
/// inner expression as a Typst filter over the task record.
///
/// # Errors
/// A malformed wrapper, an inner expression that does not compile against
/// `config`, or a status the legend does not declare.
pub(crate) fn prepare(source: &str, config: &Config) -> Result<Prepared, FilterError> {
    let legend = &config.tasks.status;
    if let Some(name) = crate::config::hooks::into_targets(source)
        .into_iter()
        .find(|name| !legend.is_empty() && !legend.contains(name))
    {
        return Err(FilterError::UnknownStatus {
            unknown: Unknown::among(&name, legend.values()),
            value: name,
        });
    }
    let scanned = scan::state_calls(source)
        .map_err(|err| scan::error_at(source, err.offset, err.problem, err.hint))?;
    let mut rewritten = String::with_capacity(source.len());
    let mut shifts = Vec::new();
    let mut calls = Vec::new();
    let mut copied = 0;
    for (index, call) in scanned.into_iter().enumerate() {
        let inner = source.get(call.inner.clone()).unwrap_or_default();
        if call.comma || inner.trim().is_empty() {
            return Err(takes_one_expression(source, &call));
        }
        let filter = Filter::parse(inner)
            .map_err(|err| relocate_inner(err, source, call.inner.start, inner))?;
        filter
            .compile_raw(config)
            .map_err(|err| relocate_inner(err, source, call.inner.start, inner))?;
        filter
            .check_statuses(&config.tasks.status)
            .map_err(|err| relocate_inner(err, source, call.inner.start, inner))?;
        let placeholder = format!("__s{index}");
        rewritten.push_str(source.get(copied..call.call.start).unwrap_or_default());
        let rewritten_start = rewritten.len();
        rewritten.push_str(&placeholder);
        shifts.push(Shift {
            original: call.call.clone(),
            rewritten: rewritten_start..rewritten.len(),
        });
        copied = call.call.end;
        calls.push(StateCall {
            name: call.name,
            filter,
            inner_start: call.inner.start,
            inner_source: inner.to_owned(),
        });
    }
    rewritten.push_str(source.get(copied..).unwrap_or_default());
    Ok(Prepared {
        source: rewritten,
        shifts,
        calls,
    })
}

fn takes_one_expression(source: &str, call: &StateCallScan) -> FilterError {
    let message = format!(
        "{}() takes one expression: {}(status.name == \"done\")",
        call.name, call.name
    );
    scan::error_at(source, call.call.start, message, None)
}

/// Map an inner filter error's place to its byte offset in `outer`.
fn relocate_inner(
    mut err: FilterError,
    outer: &str,
    inner_start: usize,
    inner_source: &str,
) -> FilterError {
    if let FilterError::Expr(diagnostic) = &mut err
        && let Some(offset) = byte_offset(inner_source, diagnostic.line, diagnostic.column)
        && let Some((line, column)) = line_column(outer, inner_start + offset)
    {
        diagnostic.line = line;
        diagnostic.column = column;
    }
    err
}

/// What makes one task-scope expression unusable, if anything. That is an
/// `into(...)` for a status the legend lacks, a syntax or compile error, or a
/// dry-run error over the probe task.
#[must_use]
pub(crate) fn task_expr_problem(source: &str, config: &Config) -> Option<Problem> {
    if let Some(problem) = into_problem(source, config) {
        return Some(problem);
    }
    let probe = ProjectState::probe(config);
    let states = CommitStates {
        head: probe.clone(),
        staged: probe.clone(),
        worktree: Some(probe),
    };
    let scope = TaskScope {
        dry: true,
        ..TaskScope::new("", &states, config)
    };
    CommitExpr::parse_task(source, config)
        .and_then(|expr| expr.matches_task(&CommitRecord::default(), &scope))
        .err()
        .map(|err| crate::commit::expr::problem_of_commit(err, true, source))
}

/// Every `into("name")` naming a status the legend does not declare, as the
/// first load problem.
pub(crate) fn into_problem(source: &str, config: &Config) -> Option<Problem> {
    let legend = &config.tasks.status;
    if legend.is_empty() {
        return None;
    }
    let name = crate::config::hooks::into_targets(source)
        .into_iter()
        .find(|name| !legend.contains(name))?;
    let needle = format!("\"{name}\"");
    let offset = source
        .find(&needle)
        .or_else(|| scan::find_identifier(source, "into"))
        .unwrap_or(0);
    let (line, column) = line_column(source, offset).unwrap_or((1, 1));
    let problem = Problem::new(format!(
        "into({name:?}) names no configured status (line {line}, column {column})"
    ));
    Some(problem.with(Unknown::among(&name, legend.values())))
}

#[cfg(test)]
#[path = "task_expr_tests.rs"]
mod tests;
