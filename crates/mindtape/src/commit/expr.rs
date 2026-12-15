//! The expression language of a `scope = "commit"` rule: one compiled Typst
//! query over the commit record.
//!
//! The record's fields are:
//!
//! - `subject`: the message's first line.
//! - `refs`: the refs the task trailer names, task stems and external refs
//!   as written.
//! - `files`: every path the commit changes, repository-relative.
//! - `trailers`: every trailer line of the message as `Key: value`, whatever
//!   its key.
//! - `tasks-only`: whether the commit changes only task files.
//! - `in-range`: whether the commit came from `mt check --commits`.
//! - `is-merge`: whether the commit has more than one parent.
//!
//! A `scope = "task"` rule also reads the task-scope facts `named`,
//! `retires-other` and `records-other`, the state wrappers `head(...)`,
//! `staged(...)` and `worktree(...)` ([`crate::commit::task_expr`]), and the
//! prelude function `into("status")`.
//!
//! `count_paths(files, "glob"…)` counts how many of the commit's files the
//! globs admit, with the same `"!glob"` excludes, `"@name"` path sets and
//! rename-at-destination rule as `changed()`. A rename counts once, at its
//! destination, while `files` itself and `files.filter(...)` still see both
//! sides.
//!
//! Every expression compiles at parse time. A name Typst cannot resolve, a
//! syntax error, or a bad path set is one placed compile error.

use std::cell::RefCell;

use typst::foundations::{Array, Value};

use crate::commit::CommitRecord;
use crate::commit::scan::{self, Shift};
use crate::commit::task_expr::{StateCall, TaskScope};
use crate::config::Config;
use crate::expr::{Compiled, ExprError, byte_offset, line_column};
use crate::filter::predicates::path_set_error;
use crate::filter::typst_source::quoted;
use crate::filter::{FilterError, problem_of};
use crate::git::state::PathFilter;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// The commit fields listed in an unknown-name refusal message.
const COMMIT_FIELDS: &str = "subject, refs, files, trailers, tasks-only, in-range, is-merge";

/// The fixed parameters every commit query takes, in order.
const BASE_PARAMS: [&str; 7] = [
    "__mt_subject",
    "__mt_refs",
    "__mt_files",
    "__mt_trailers",
    "__mt_tasks_only",
    "__mt_in_range",
    "__mt_is_merge",
];

/// The task-scope parameters that follow the commit fields.
const TASK_PARAMS: [&str; 5] = [
    "__mt_named",
    "__mt_retires_other",
    "__mt_records_other",
    "__mt_staged_status",
    "__mt_head_status",
];

/// The names a commit query binds, for unknown-name hints.
const COMMIT_NAMES: [&str; 8] = [
    "subject",
    "refs",
    "files",
    "trailers",
    "tasks-only",
    "in-range",
    "is-merge",
    "count_paths",
];

/// The names a task-scope query binds besides the commit fields.
const TASK_NAMES: [&str; 7] = [
    "named",
    "retires-other",
    "records-other",
    "head",
    "staged",
    "worktree",
    "into",
];

/// A parsed commit-scope expression, compiled once as one Typst query.
pub struct CommitExpr {
    query: RefCell<Compiled>,
    wrappers: Vec<StateCall>,
    counts: Vec<PathFilter>,
    task_scope: bool,
    source: String,
    rewritten: String,
    shifts: Vec<Shift>,
}

impl std::fmt::Debug for CommitExpr {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CommitExpr")
            .field("task_scope", &self.task_scope)
            .field("wrappers", &self.wrappers.len())
            .field("counts", &self.counts.len())
            .finish()
    }
}

impl CommitExpr {
    /// Compile a `scope = "commit"` expression over `config`.
    ///
    /// # Errors
    /// [`FilterError`] on a syntax or compile error, a task reading, or a bad
    /// path set.
    pub fn parse(source: &str, config: &Config) -> Result<Self, FilterError> {
        Self::compile(source, config, false)
    }

    /// Compile a `scope = "task"` expression over `config`, with the task
    /// facts, state wrappers and `into(...)` in its query.
    ///
    /// # Errors
    /// [`FilterError`] on a syntax or compile error, a malformed wrapper, or a
    /// bad path set.
    pub fn parse_task(source: &str, config: &Config) -> Result<Self, FilterError> {
        Self::compile(source, config, true)
    }

    /// Whether `commit` satisfies the expression.
    ///
    /// # Errors
    /// [`FilterError`] when the compiled query fails at run time.
    pub fn matches(&self, commit: &CommitRecord, _config: &Config) -> Result<bool, FilterError> {
        if self.task_scope {
            return Err(FilterError::Invalid(
                "a task-scope commit rule reads one task".to_owned(),
            ));
        }
        self.run(commit, None)
    }

    /// Whether `commit` satisfies the task-scope expression for the task
    /// `scope` names.
    ///
    /// # Errors
    /// [`FilterError`] when a wrapper's state is absent or the compiled query
    /// fails at run time.
    pub fn matches_task(
        &self,
        commit: &CommitRecord,
        scope: &TaskScope<'_>,
    ) -> Result<bool, FilterError> {
        if !self.task_scope {
            return Err(FilterError::Invalid(
                "a commit-scope rule reads no task".to_owned(),
            ));
        }
        self.run(commit, Some(scope))
    }

    fn compile(source: &str, config: &Config, task_scope: bool) -> Result<Self, FilterError> {
        let effective = if source.trim().is_empty() {
            "true"
        } else {
            source
        };
        let (rewritten, shifts, wrappers) = if task_scope {
            let prepared = crate::commit::task_expr::prepare(effective, config)?;
            (prepared.source, prepared.shifts, prepared.calls)
        } else {
            reject_state_calls(effective)?;
            (effective.to_owned(), Vec::new(), Vec::new())
        };
        let count_scans = scan::count_path_calls(&rewritten).map_err(|err| {
            let offset = scan::map_offset(&shifts, err.offset);
            scan::error_at(source, offset, err.problem, err.hint)
        })?;
        let (counts, sets) = resolve_counts(count_scans, config, source, &shifts)?;
        let params = params(task_scope, wrappers.len(), counts.len());
        let refs: Vec<&str> = params.iter().map(String::as_str).collect();
        let call = call_prelude(task_scope, &sets);
        let compiled = Compiled::with_preludes(&rewritten, &refs, "", &call)
            .map_err(|err| FilterError::Expr(relocate(err, source, &rewritten, &shifts)))?;
        Ok(Self {
            query: RefCell::new(compiled),
            wrappers,
            counts,
            task_scope,
            source: source.to_owned(),
            rewritten,
            shifts,
        })
    }

    fn run(
        &self,
        commit: &CommitRecord,
        scope: Option<&TaskScope<'_>>,
    ) -> Result<bool, FilterError> {
        let mut args = commit_args(commit);
        if self.task_scope {
            let scope = scope.ok_or_else(|| {
                FilterError::Invalid("a task-scope commit rule reads one task".to_owned())
            })?;
            args.push(Value::Bool(scope.named(commit)));
            args.push(Value::Bool(scope.retires_other()));
            args.push(Value::Bool(scope.records_other(commit)));
            args.push(scope.staged_status());
            args.push(scope.head_status());
            for call in &self.wrappers {
                let value = call
                    .eval(scope)
                    .map_err(|err| call.relocate(err, &self.source))?;
                args.push(value);
            }
        }
        for filter in &self.counts {
            let files = commit.files.iter().map(String::as_str);
            let count = filter.count(files, &commit.renamed_from);
            args.push(Value::Float(count as f64));
        }
        let outcome = self.query.borrow_mut().call(&args);
        let value = outcome.map_err(|err| FilterError::Expr(self.relocate(err)))?;
        match value {
            Value::Bool(flag) => Ok(flag),
            other => Err(FilterError::Invalid(format!(
                "a commit rule must answer a bool, not {}",
                other.ty()
            ))),
        }
    }

    fn relocate(&self, mut err: ExprError) -> ExprError {
        if !self.shifts.is_empty()
            && let Some(offset) = byte_offset(&self.rewritten, err.line, err.column)
            && let Some((line, column)) =
                line_column(&self.source, scan::map_offset(&self.shifts, offset))
        {
            err.line = line;
            err.column = column;
        }
        err
    }
}

fn reject_state_calls(source: &str) -> Result<(), FilterError> {
    let calls = scan::state_calls(source)
        .map_err(|err| scan::error_at(source, err.offset, err.problem, err.hint))?;
    if let Some(call) = calls.first() {
        let message = format!(
            "{}(...) reads a task, and only a commit rule with scope = \"task\" has one",
            call.name
        );
        return Err(scan::error_at(source, call.call.start, message, None));
    }
    Ok(())
}

fn resolve_counts(
    scans: Vec<scan::CountCallScan>,
    config: &Config,
    source: &str,
    shifts: &[Shift],
) -> Result<(Vec<PathFilter>, Vec<Vec<String>>), FilterError> {
    let mut filters = Vec::new();
    let mut sets_list: Vec<Vec<String>> = Vec::new();
    for call in scans {
        if sets_list.iter().any(|known| known == &call.sets) {
            continue;
        }
        match PathFilter::resolve(&call.sets, config.compiled_dicts()) {
            Ok(filter) => {
                sets_list.push(call.sets);
                filters.push(filter);
            }
            Err(err) => {
                let filter_err = path_set_error(err, "count_paths():");
                return Err(match filter_err {
                    FilterError::UnknownPathSet { .. } => filter_err,
                    other => {
                        let offset = scan::map_offset(shifts, call.offset);
                        scan::error_at(source, offset, other.to_string(), None)
                    }
                });
            }
        }
    }
    Ok((filters, sets_list))
}

fn params(task_scope: bool, wrappers: usize, counts: usize) -> Vec<String> {
    let mut out: Vec<String> = BASE_PARAMS.iter().map(|name| (*name).to_owned()).collect();
    if task_scope {
        out.extend(TASK_PARAMS.iter().map(|name| (*name).to_owned()));
    }
    for index in 0..wrappers {
        out.push(format!("__s{index}"));
    }
    for index in 0..counts {
        out.push(format!("__mt_count_{index}"));
    }
    out
}

fn call_prelude(task_scope: bool, count_sets: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str("let subject = __mt_subject\n");
    out.push_str("let refs = __mt_refs\n");
    out.push_str("let files = __mt_files\n");
    out.push_str("let trailers = __mt_trailers\n");
    out.push_str("let tasks-only = __mt_tasks_only\n");
    out.push_str("let in-range = __mt_in_range\n");
    out.push_str("let is-merge = __mt_is_merge\n");
    if task_scope {
        out.push_str("let named = __mt_named\n");
        out.push_str("let retires-other = __mt_retires_other\n");
        out.push_str("let records-other = __mt_records_other\n");
        out.push_str(
            "let into(target) = (__mt_staged_status == target) and (__mt_head_status != target)\n",
        );
    }
    if !count_sets.is_empty() {
        out.push_str("let count_paths(value, ..sets) = ");
        for (index, sets) in count_sets.iter().enumerate() {
            if index > 0 {
                out.push_str(" else ");
            }
            out.push_str("if sets.pos() == ");
            out.push_str(&tuple(sets));
            out.push_str(" { __mt_count_");
            out.push_str(&index.to_string());
            out.push_str(" }");
        }
        out.push_str(" else { panic(");
        out.push_str(&quoted(
            "count_paths() reads path sets this query did not precompute",
        ));
        out.push_str(") }\n");
    }
    out
}

fn tuple(items: &[String]) -> String {
    let mut out = String::from("(");
    for item in items {
        out.push_str(&quoted(item));
        out.push_str(", ");
    }
    out.push(')');
    out
}

fn commit_args(commit: &CommitRecord) -> Vec<Value> {
    vec![
        Value::Str(commit.subject.as_str().into()),
        strings(&commit.refs),
        strings(&commit.files),
        strings(&commit.trailers),
        Value::Bool(commit.tasks_only),
        Value::Bool(commit.in_range),
        Value::Bool(commit.is_merge),
    ]
}

fn strings(items: &[String]) -> Value {
    let array: Array = items
        .iter()
        .map(|item| Value::Str(item.as_str().into()))
        .collect();
    Value::Array(array)
}

fn relocate(mut err: ExprError, source: &str, rewritten: &str, shifts: &[Shift]) -> ExprError {
    if shifts.is_empty() {
        return err;
    }
    if let Some(offset) = byte_offset(rewritten, err.line, err.column) {
        let original = scan::map_offset(shifts, offset);
        if let Some((line, column)) = line_column(source, original) {
            err.line = line;
            err.column = column;
        }
    }
    err
}

/// What makes one commit-scope expression unusable, if anything.
#[must_use]
pub(crate) fn commit_expr_problem(source: &str, config: &Config) -> Option<Problem> {
    match CommitExpr::parse(source, config) {
        Err(err) => Some(problem_of_commit(err, false, source)),
        Ok(expr) => expr
            .matches(&CommitRecord::default(), config)
            .err()
            .map(|err| problem_of_commit(err, false, source)),
    }
}

/// `err` as the load problem a commit or task-scope rule reports, with the
/// author's line and column and a nearest-name hint.
pub(crate) fn problem_of_commit(err: FilterError, task_scope: bool, source: &str) -> Problem {
    match err {
        FilterError::Expr(diagnostic) => expr_problem(&diagnostic, task_scope),
        FilterError::UnknownPathSet { ref name, .. } => {
            let needle = format!("@{name}");
            place_unpositioned(problem_of(&err), Some(&needle), source)
        }
        FilterError::UnknownStatus { ref value, .. } => {
            let needle = format!("\"{value}\"");
            place_unpositioned(problem_of(&err), Some(&needle), source)
        }
        FilterError::UndeclaredXField { ref name, .. }
        | FilterError::UnknownField(ref name)
        | FilterError::UnknownPath { ref name, .. }
        | FilterError::UnknownProperty { ref name, .. }
        | FilterError::NoDictionary { ref name, .. } => {
            place_unpositioned(problem_of(&err), Some(name), source)
        }
        other => place_unpositioned(problem_of(&other), None, source),
    }
}

fn expr_problem(diagnostic: &ExprError, task_scope: bool) -> Problem {
    let (line, column) = (diagnostic.line, diagnostic.column);
    if let Some(name) = unknown_name(&diagnostic.message) {
        if name == "derived" {
            return Problem::new(format!(
                "`derived.` fields are not available to commit rules (line {line}, column {column})"
            ));
        }
        let text = if task_scope {
            format!(
                "`{name}` isn't a commit field; read a task field through a state: \
                 staged({name}), head({name}) or worktree({name}); a commit rule reads \
                 {COMMIT_FIELDS} (line {line}, column {column})"
            )
        } else {
            format!(
                "`{name}` isn't a commit field; a commit rule reads {COMMIT_FIELDS}; \
                 a task field needs scope = \"task\" and a state: staged(...), head(...) \
                 or worktree(...) (line {line}, column {column})"
            )
        };
        let known = known_names(task_scope);
        let unknown = Unknown::near(name, &known);
        let mut problem = Problem::new(text);
        if unknown.nearest.is_some() {
            problem = problem.with(unknown);
        }
        if let Some(hint) = &diagnostic.hint {
            problem = problem.hint(hint.clone());
        }
        return problem;
    }
    let placed = format!("{} (line {line}, column {column})", diagnostic.message);
    let problem = Problem::new(placed);
    match &diagnostic.hint {
        Some(hint) => problem.hint(hint.clone()),
        None => problem,
    }
}

fn unknown_name(message: &str) -> Option<&str> {
    message
        .strip_prefix("unknown variable: ")
        .or_else(|| message.strip_prefix("unknown function: "))
        .map(str::trim)
}

fn known_names(task_scope: bool) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = COMMIT_NAMES.to_vec();
    if task_scope {
        names.extend(TASK_NAMES);
    }
    names
}

fn place_unpositioned(mut problem: Problem, needle: Option<&str>, source: &str) -> Problem {
    if problem.text.contains(" (line ") {
        return problem;
    }
    let offset = needle.and_then(|needle| source.find(needle)).unwrap_or(0);
    let (line, column) = line_column(source, offset).unwrap_or((1, 1));
    problem
        .text
        .push_str(&format!(" (line {line}, column {column})"));
    problem
}

#[cfg(test)]
#[path = "expr_tests.rs"]
mod tests;
