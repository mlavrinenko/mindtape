//! The Typst side of a filter: a record-native query compiled once per source
//! and called per task.
//!
//! A filter such as `status.name == "wip"` or `"found" in tags`
//! reads the same values as [`crate::expr::task_value`]. A query that only
//! names bare fields gets a projection of that record. A query that names
//! `task` gets it whole. [`crate::filter::prelude`] selects the definitions
//! the source and its views need. Each filter compiles once per configuration
//! with [`Compiled::with_preludes`] and reuses the result across rows.
//!
//! # Values the caller injects
//!
//! The wrapper takes the task record, the loaded set, the pre-hook `old` draft,
//! `now()`, and the predicates [`Readiness`] and the status legend answer. A
//! word that reads something a pure Typst prelude cannot (`changed()`,
//! `touches()`, `count_paths()` and the loaded set's array) gets one
//! `__mt_dyn_<n>` parameter per computed value, filled per call by
//! [`Query::answer_value`].
//!
//! # Failure
//!
//! A name Typst cannot compile is a [`FilterError::Expr`] carrying Typst's
//! message and place. Every refusal the language states itself, including a
//! value the prelude rejects at call time (`touches("a", "b")`, `stale("x")`,
//! a missing `old()` draft), stays a [`FilterError::Invalid`] or
//! [`FilterError::Call`] with its example.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use typst::foundations::{Array, Datetime, Value};
use typst_harvest::HVal;

use crate::config::Config;
use crate::expr::{Compiled, project_with, task_value, tasks_value_with, timestamp};
use crate::filter::error_map::{enrich_compile_error, public_error};
use crate::filter::prelude::{Inputs, Key};
use crate::filter::record_native::Dyn;
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;

/// Keep parameter names beside their readers so the wrapper and its caller
/// agree on order even when most of the parameters are absent.
type Reader = fn(&mut Query, &crate::filter::Ctx<'_>) -> Value;

const PARAMS: [(&str, Reader); 10] = [
    ("task", |query, ctx| {
        let links = if query.inputs.field("links") && !ctx.task.links.is_empty() {
            ctx.readiness.set().links()
        } else {
            None
        };
        project_with(ctx.task, ctx.config, |name| query.inputs.field(name), links)
    }),
    ("__mt_tasks", |query, ctx| {
        if query.reads_tasks {
            query.tasks_argument(ctx)
        } else {
            Value::Array(Array::new())
        }
    }),
    ("__mt_old", |_, ctx| {
        ctx.old
            .map_or(Value::None, |old| task_value(old, ctx.config))
    }),
    ("__mt_now", |_, _| Value::Str(crate::date::now_iso().into())),
    ("__mt_terminal", |_, ctx| {
        Value::Bool(ctx.task.is_terminal(&ctx.config.tasks.status.terminal()))
    }),
    ("__mt_ready", |_, ctx| {
        Value::Bool(ctx.readiness.is_ready(ctx.task))
    }),
    ("__mt_blocked", |_, ctx| {
        Value::Bool(ctx.readiness.is_blocked(ctx.task))
    }),
    ("__mt_exists_state", |_, ctx| {
        Value::Bool(ctx.exists.unwrap_or(false))
    }),
    ("__mt_today", |_, _| today_value()),
    ("__mt_now_stamp", |_, _| stamp_value()),
];

/// The per-filter compiled-query cache, shared by a clone.
pub(crate) type Cache = Rc<RefCell<Query>>;

/// A fresh cache that has no compiled query yet.
pub(crate) fn cache() -> Cache {
    Rc::new(RefCell::new(Query::default()))
}

/// The Typst answer to `filter` on `task`, with `old` answering `old()` when
/// the caller is an add hook.
///
/// # Errors
/// Whatever [`Query::answer_value`] refuses.
pub(crate) fn answer(
    filter: &Filter,
    task: &Task,
    old: Option<&Task>,
    config: &Config,
    readiness: &Readiness,
) -> Result<bool, FilterError> {
    let ctx = crate::filter::Ctx {
        task,
        config,
        readiness,
        dry: false,
        exists: None,
        old,
    };
    answer_ctx(filter, &ctx)
}

/// [`answer`] over a caller-built context. A dry run keeps its `dry` flag this
/// way. A commit state keeps its `exists`.
///
/// # Errors
/// Whatever the language refuses before or during the call.
pub(crate) fn answer_ctx(
    filter: &Filter,
    ctx: &crate::filter::Ctx<'_>,
) -> Result<bool, FilterError> {
    answer_value_ctx(filter, ctx).and_then(bool_answer)
}

/// [`answer_ctx`] for a task-scope state wrapper, whose expression yields a
/// value to compare or combine rather than only a condition.
pub(crate) fn answer_value_ctx(
    filter: &Filter,
    ctx: &crate::filter::Ctx<'_>,
) -> Result<Value, FilterError> {
    filter.check_statuses(&ctx.config.tasks.status)?;
    let answer = filter.query.borrow_mut().answer_value(filter, ctx);
    let answer = match answer {
        Err(FilterError::Expr(mut err)) => {
            if let Some(native) = filter.native() {
                native.relocate(&mut err);
            }
            enrich_compile_error(&mut err, ctx.config);
            Err(FilterError::Expr(err))
        }
        other => other,
    };
    answer.map_err(|err| public_error(err, ctx.config))
}

/// Compile `filter`'s Typst query against `config` without calling it. The
/// compile diagnostic lands in the author's own source.
///
/// # Errors
/// Whatever `record_native::prepare` or the Typst compile refuses.
pub(crate) fn compile(filter: &Filter, config: &Config) -> Result<(), FilterError> {
    filter.query.borrow_mut().prepare(filter, config)
}

/// The compiled function and its inputs for one filter and configuration.
#[derive(Default)]
pub(crate) struct Query {
    key: Option<Key>,
    inputs: Inputs,
    compiled: Option<Compiled>,
    dyns: Vec<Dyn>,
    /// A local binding named `tasks` does not need the loaded set.
    reads_tasks: bool,
    /// Whether the query reads the bare `tasks` array, which has no answer
    /// without a loaded set.
    uses_tasks: bool,
    /// The query builds this Typst array once per snapshot and reuses it for
    /// every task call. The `Weak` names the snapshot the value came from, so
    /// a later set never reads the old one's array.
    tasks_cache: Option<(Weak<[Task]>, Value)>,
    #[cfg(test)]
    tasks_builds: usize,
    #[cfg(test)]
    compiles: usize,
    /// Whether the query or a native view reads `exists`, which only a commit
    /// state can answer.
    reads_exists: bool,
    /// Every view source parsed once, keyed by the text, so a listing does not
    /// scan each view per task.
    views: BTreeMap<String, Filter>,
}

impl Query {
    /// The query's value on `task`, without demanding a bool. A task-scope
    /// state wrapper reads a field or a comparison through this path.
    ///
    /// # Errors
    /// [`FilterError::Expr`] for a Typst compile or runtime error, and the
    /// language's own refusals for values the prelude rejects.
    pub(crate) fn answer_value(
        &mut self,
        filter: &Filter,
        ctx: &crate::filter::Ctx<'_>,
    ) -> Result<Value, FilterError> {
        self.prepare(filter, ctx.config)?;
        if self.uses_tasks && ctx.readiness.set().tasks().is_none() {
            return Err(FilterError::Invalid(
                "tasks reads every task, and this expression sees only one".to_owned(),
            ));
        }
        if self.reads_exists {
            // The prelude binds `exists` to a boolean for an ordinary listing,
            // but an ordinary listing has no commit state for the predicate to
            // read. Refuse instead of answering every task false.
            crate::filter::predicates::exists(ctx)?;
        }
        let mut args = Vec::new();
        for (name, read) in PARAMS {
            if self.inputs.reads(name) {
                args.push(read(self, ctx));
            }
        }
        let count = self.dyns.len();
        for index in 0..count {
            args.push(self.dynamic(index, ctx)?);
        }
        let compiled = self
            .compiled
            .as_mut()
            .ok_or_else(|| FilterError::Invalid("the filter did not compile".to_owned()))?;
        compiled.call(&args).map_err(type_error)
    }

    /// The filter and its clones share one immutable source. Check the config
    /// before building view functions, dictionaries or the query wrapper.
    fn prepare(&mut self, filter: &Filter, config: &Config) -> Result<(), FilterError> {
        use crate::filter::record_native;

        if self.key.as_ref().is_some_and(|key| key.matches(config)) {
            return Ok(());
        }
        let prepared = record_native::prepare(filter, config, &mut self.views)?;
        let prelude = prepared.prelude;
        let mut params: Vec<_> = PARAMS
            .into_iter()
            .filter(|(name, _)| prelude.inputs.reads(name))
            .map(|(name, _)| name.to_owned())
            .collect();
        for index in 0..prepared.dyns.len() {
            params.push(format!("__mt_dyn_{index}"));
        }
        let refs: Vec<&str> = params.iter().map(String::as_str).collect();
        let compiled =
            Compiled::with_preludes(&prepared.source, &refs, &prelude.module, &prelude.call)?;
        filter.check_declared(config)?;
        self.tasks_cache = None;
        self.inputs = prelude.inputs;
        self.reads_tasks = prepared.reads_tasks;
        self.uses_tasks = prepared.uses_tasks;
        self.reads_exists = prepared.reads_exists;
        self.dyns = prepared.dyns;
        self.compiled = Some(compiled);
        self.key = Some(Key::new(config));
        #[cfg(test)]
        {
            self.compiles += 1;
        }
        Ok(())
    }

    /// The loaded set as the Typst array the call passes. The query builds it
    /// once per snapshot. A listing over `n` tasks pays `n` records rather
    /// than `n²`.
    fn tasks_argument(&mut self, ctx: &crate::filter::Ctx<'_>) -> Value {
        let Some(tasks) = ctx.readiness.set().shared() else {
            return Value::None;
        };
        if let Some((known, value)) = &self.tasks_cache
            && known
                .upgrade()
                .is_some_and(|known| Arc::ptr_eq(&known, &tasks))
        {
            return value.clone();
        }
        let value = tasks_value_with(&tasks, ctx.config, ctx.readiness.set().links());
        self.tasks_cache = Some((Arc::downgrade(&tasks), value.clone()));
        #[cfg(test)]
        {
            self.tasks_builds += 1;
        }
        value
    }

    /// [`Self::tasks_argument`] builds one array per snapshot. The tests read
    /// the count to pin the 1,269-task budget.
    #[cfg(test)]
    pub(crate) fn tasks_builds(&self) -> usize {
        self.tasks_builds
    }

    /// How many times the query compiled.
    #[cfg(test)]
    pub(crate) fn compiles(&self) -> usize {
        self.compiles
    }

    /// The value behind one `__mt_dyn_<index>` parameter.
    fn dynamic(
        &mut self,
        index: usize,
        ctx: &crate::filter::Ctx<'_>,
    ) -> Result<Value, FilterError> {
        let slot = match self.dyns.get(index) {
            Some(entry) => entry.clone(),
            None => {
                return Err(FilterError::Invalid(
                    "the filter lost its precomputed values".to_owned(),
                ));
            }
        };
        match slot {
            Dyn::DictField(name) => {
                if !crate::model::dict_field::is_property(ctx.config, &name) {
                    return Ok(extra_record_value(ctx.task, &name, ctx.config));
                }
                let value = crate::filter::field_value(ctx.task, &name, ctx.config)?;
                let atom = crate::model::fields::atom_of(ctx.config, &name);
                Ok(crate::expr::resolved(value, atom))
            }
            Dyn::NativeChanged { states, globs } => Ok(Value::Float(
                crate::filter::predicates::changed_literal(&states, &globs, ctx.config, ctx.dry)?,
            )),
            Dyn::NativeTouches(path) => Ok(Value::Bool(crate::filter::predicates::touches_path(
                &path, ctx,
            )?)),
            Dyn::NativeCountPaths { field, sets } => Ok(Value::Float(
                crate::filter::predicates::count_paths_named(&field, &sets, ctx)?,
            )),
        }
    }
}

/// The local day, as the `datetime` a native `date()` / `stale()` compares.
fn today_value() -> Value {
    let (year, month, day) = crate::date::today_ymd();
    Datetime::from_ymd(year, month, day).map_or(Value::None, Value::Datetime)
}

/// The local instant, as the `datetime` a native `now()` and `ago()` read.
fn stamp_value() -> Value {
    timestamp(&crate::date::now_iso()).map_or(Value::None, Value::Datetime)
}

/// A declared `x-<ns>` record path as Typst reads it. A dict leaf arrives
/// whole, and a scalar leaf reads through its declared atom, so a `date` or
/// `date-time` leaf is a real `datetime`.
fn extra_record_value(task: &Task, name: &str, config: &Config) -> Value {
    let Some(raw) = crate::model::fields::walk(task, name) else {
        return Value::None;
    };
    match raw {
        HVal::Dict(_) | HVal::Array(_) => raw.to_value(),
        scalar => crate::expr::resolved(
            crate::model::fields::from_hval(scalar),
            crate::model::fields::atom_of(config, name),
        ),
    }
}

/// A compiled query must answer a condition. Any other value is a defect in
/// generation, reported with the type it gave.
fn bool_answer(value: Value) -> Result<bool, FilterError> {
    match value {
        Value::Bool(flag) => Ok(flag),
        other => Err(FilterError::Invalid(format!(
            "the filter answered {}, not a condition",
            other.ty()
        ))),
    }
}

/// A `panic()` the prelude raises is a value-type refusal the language states
/// itself, so it becomes the language's own `Invalid` or `Call`. A Typst
/// diagnostic keeps its message and place.
fn type_error(err: crate::expr::ExprError) -> FilterError {
    let message = err.message.as_str();
    // Every `panic()` a filter reaches is the prelude's: the language has no
    // panic of its own. Strip Typst's prefix and report it as the language
    // error it is, with the example its `Call` carries where it has one.
    if let Some(reason) = message.strip_prefix("panicked with: ") {
        let examples = [
            (
                "date() reads a date or a timestamp",
                "date(modified) == status.date",
            ),
            ("old() reads the draft", "old(\"kind\") == \"feat\""),
            ("'exists' reads a commit state", "head(exists)"),
            ("stale() takes a whole number", "stale(30)"),
        ];
        if let Some((_, example)) = examples
            .into_iter()
            .find(|(prefix, _)| reason.starts_with(prefix))
        {
            return FilterError::call(reason, example);
        }
        return FilterError::Invalid(reason.to_owned());
    }
    FilterError::Expr(err)
}

/// The record engine's internal tests, split out of this file for the line
/// cap.
#[cfg(test)]
#[path = "record_internal_tests.rs"]
mod internal_tests;
