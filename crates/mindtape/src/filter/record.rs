//! The Typst side of a filter: a record-native query compiled once per source
//! and called per task.
//!
//! A filter such as `status.name == "wip"` or `"found" in tags`
//! reaches a task as the Typst record [`crate::expr::task_value`] builds.
//! `codegen` writes the parsed tree as Typst over that record, and
//! [`crate::filter::prelude`] defines every word the language documents. The
//! query compiles once with [`Compiled::with_preludes`], keyed by the module
//! and call preludes, the generated source and the git root. Every task call
//! reuses it.
//!
//! # Values the caller injects
//!
//! The wrapper takes the task record, the loaded set, the pre-hook `old` draft,
//! `now()`, and the three predicates [`Readiness`] and the status legend answer.
//! A word that reads something a pure Typst prelude cannot (`changed()`,
//! `touches()`, `count_paths()` and the loaded set's array) gets one
//! `__mt_dyn_<n>` parameter per computed value, filled per call by
//! [`Query::answer_value`].
//!
//! # Failure
//!
//! A name Typst cannot compile is a [`FilterError::Expr`] carrying Typst's
//! message and place. Every refusal the language states itself, including a
//! value the prelude rejects at call time (`starts_with("x", depth)`,
//! `len(topo)`, a missing `old()` draft), stays a [`FilterError::Invalid`] or
//! [`FilterError::Call`] with the example the walk carried. There is no silent
//! fall back to the old walk: the walk survives as the differential oracle in
//! tests and as the loader's dry-run checks.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use typst::foundations::{Array, Datetime, Value};
use typst_harvest::HVal;

use crate::config::Config;
use crate::expr::{Compiled, task_value, tasks_value, timestamp};
use crate::filter::codegen::Dyn;
use crate::filter::error_map::{enrich_compile_error, public_error};
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;

/// The parameters every compiled query takes, in order. One parameter per
/// computed value follows them.
///
/// The last three are the native dialect's: whether a commit state exists, and
/// the local day and instant `date()` / `now()` / `ago()` read. An old query
/// ignores them.
const PARAMS: [&str; 10] = [
    "task",
    "__mt_tasks",
    "__mt_old",
    "__mt_now",
    "__mt_terminal",
    "__mt_ready",
    "__mt_blocked",
    "__mt_exists_state",
    "__mt_today",
    "__mt_now_stamp",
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
        depth: 0,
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

/// The one compiled function a filter keeps, keyed by the prelude, the
/// generated source and the git root. A later call with the same key reuses
/// it. A different config rebuilds it.
#[derive(Default)]
pub(crate) struct Query {
    key: Option<String>,
    compiled: Option<Compiled>,
    dyns: Vec<Dyn>,
    /// Whether the query reads the loaded set. A call passes it when set.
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
    /// The config-dependent prelude sections, built once per config.
    prelude: crate::filter::prelude::Cache,
    /// `changed()` gives one value per run. The first answer stays.
    changed: Vec<Option<Value>>,
}

impl Query {
    /// The query's value on `task`, without demanding a bool. A task-scope
    /// state wrapper reads a field or a comparison through this path.
    ///
    /// # Errors
    /// [`FilterError::Expr`] for a Typst compile or runtime error, and the
    /// walk's own refusals for the words the language rejects from the tree.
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
            // read. Refuse with the same message the old walk gives instead of
            // answering every task false.
            crate::filter::predicates::exists(ctx)?;
        }
        if ctx.old.is_some() && filter.native().is_none() {
            crate::filter::codegen::validate_old_fields(filter, ctx.config)?;
        }
        // `tasks` is the loaded set only for a query that reads it. A generated
        // old-language source does not: a set-wide `count(...)` is a
        // precomputed value. Building one record per task on every call would
        // make a listing quadratic, so pass the empty set until a native
        // source names `tasks` or calls `count(...)`.
        let tasks = if self.reads_tasks {
            self.tasks_argument(ctx)
        } else {
            Value::Array(Array::new())
        };
        let mut args = vec![
            task_value(ctx.task, ctx.config),
            tasks,
            ctx.old
                .map_or(Value::None, |old| task_value(old, ctx.config)),
            Value::Str(crate::date::now_iso().into()),
            Value::Bool(ctx.task.is_terminal(&ctx.config.tasks.status.terminal())),
            Value::Bool(ctx.readiness.is_ready(ctx.task)),
            Value::Bool(ctx.readiness.is_blocked(ctx.task)),
            Value::Bool(ctx.exists.unwrap_or(false)),
            today_value(),
            stamp_value(),
        ];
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

    /// Compile `filter` against `config` when the generated source differs.
    ///
    /// The key carries the module and call preludes, the generated source and
    /// the git root. The preludes cover the declared fields and dictionaries.
    /// The source covers everything generation reads from the config: views,
    /// the `contains()` defaults, the estimate units and a field's date atom.
    /// The root covers `changed()`.
    fn prepare(&mut self, filter: &Filter, config: &Config) -> Result<(), FilterError> {
        use crate::filter::record_native;

        let prelude = self.prelude.source(config);
        let prepared = record_native::prepare(filter, config, prelude.call, &mut self.views)?;
        let mut key = String::with_capacity(
            prelude.module.len() + prepared.call.len() + prepared.source.len() + 64,
        );
        key.push_str(&prelude.module);
        key.push('\0');
        key.push_str(&prepared.call);
        key.push('\0');
        key.push_str(&prepared.source);
        key.push('\0');
        key.push_str(&crate::slash_path(config.git.root()));
        if self.key.as_deref() == Some(key.as_str()) {
            return Ok(());
        }
        let mut params: Vec<String> = PARAMS.iter().map(|name| (*name).to_owned()).collect();
        for index in 0..prepared.dyns.len() {
            params.push(format!("__mt_dyn_{index}"));
        }
        let refs: Vec<&str> = params.iter().map(String::as_str).collect();
        let compiled =
            Compiled::with_preludes(&prepared.source, &refs, &prelude.module, &prepared.call)?;
        if filter.native().is_some() {
            filter.check_declared(config)?;
        }
        self.changed = vec![None; prepared.dyns.len()];
        self.tasks_cache = None;
        self.reads_tasks = prepared.reads_tasks;
        self.uses_tasks = prepared.uses_tasks;
        self.reads_exists = prepared.reads_exists;
        self.dyns = prepared.dyns;
        self.compiled = Some(compiled);
        self.key = Some(key);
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
        let value = tasks_value(&tasks, ctx.config);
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
            Dyn::Changed(node) => {
                if let Some(value) = self.changed.get(index).and_then(Clone::clone) {
                    return Ok(value);
                }
                let count =
                    crate::filter::predicates::changed_count(node.children(), ctx.config, false)?;
                let value = Value::Float(count);
                if let Some(slot) = self.changed.get_mut(index) {
                    *slot = Some(value.clone());
                }
                Ok(value)
            }
            Dyn::Touches(node) => Ok(Value::Bool(crate::filter::predicates::touches(
                node.children(),
                ctx,
            )?)),
            Dyn::CountPaths(node) => Ok(Value::Float(
                crate::filter::predicates::count_paths_value(node.children(), ctx)?,
            )),
            Dyn::DaysAgo(days) => Ok(Value::Str(crate::date::days_ago_iso(days).into())),
            Dyn::Ago(spec) => Ok(Value::Str(
                crate::date::ago_iso(&spec)
                    .map_err(FilterError::Invalid)?
                    .into(),
            )),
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
/// itself, so it becomes the same `Invalid` or `Call` the walk reported. A
/// Typst diagnostic keeps its message and place.
fn type_error(err: crate::expr::ExprError) -> FilterError {
    let message = err.message.as_str();
    // Every `panic()` a filter reaches is the prelude's: the language has no
    // panic of its own. Strip Typst's prefix and report it as the language
    // error it is, with the example the walk's `Call` carried where it had
    // one.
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

/// The translator's own tests, and the translator the record tests read.
/// The module splits both out of this file for the line cap.
#[cfg(test)]
#[path = "record_internal_tests.rs"]
mod internal_tests;

#[cfg(test)]
pub(crate) use super::record_translate::translate;
