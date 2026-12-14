//! The Typst side of a filter: a record-native query compiled once per source
//! and called per task.
//!
//! A filter such as `status == "wip"` or `has_tag("found") && !terminal`
//! reaches a task as the Typst record [`crate::expr::task_value`] builds.
//! [`codegen`] writes the parsed tree as Typst over that record, and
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
//! `touches()`, `count_paths()` and `count()` over the loaded set's cache) gets
//! one `__mt_dyn_<n>` parameter per computed value, filled per call by
//! [`Query::answer`].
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
use std::rc::Rc;

use typst::foundations::{Array, Value};

use crate::config::Config;
use crate::expr::{Compiled, task_value};
use crate::filter::codegen::{self, Dyn, Generated};
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;

/// The parameters every compiled query takes, in order. One parameter per
/// computed value follows them.
const PARAMS: [&str; 7] = [
    "task",
    "__mt_tasks",
    "__mt_old",
    "__mt_now",
    "__mt_terminal",
    "__mt_ready",
    "__mt_blocked",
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
/// Whatever [`Query::answer`] refuses.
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
    filter.query.borrow_mut().answer(filter, &ctx)
}

/// The one compiled function a filter keeps, keyed by the prelude, the
/// generated source and the git root. A later call with the same key reuses
/// it. A different config rebuilds it.
#[derive(Default)]
pub(crate) struct Query {
    key: Option<String>,
    compiled: Option<Compiled>,
    generated: Option<Generated>,
    /// The config-dependent prelude sections, built once per config.
    prelude: crate::filter::prelude::Cache,
    /// `changed()` gives one value per run. The first answer stays.
    changed: Vec<Option<Value>>,
}

impl Query {
    /// The query's answer on `task`, or the reason it could not answer.
    ///
    /// # Errors
    /// [`FilterError::Expr`] for a Typst compile or runtime error, and the
    /// walk's own refusals for the words the language rejects from the tree.
    pub(crate) fn answer(
        &mut self,
        filter: &Filter,
        ctx: &crate::filter::Ctx<'_>,
    ) -> Result<bool, FilterError> {
        filter.check_statuses(&ctx.config.tasks.status)?;
        self.prepare(filter, ctx.config)?;
        if ctx.old.is_some() {
            codegen::validate_old_fields(filter, ctx.config)?;
        }
        // `tasks` is the loaded set only for a query that reads it. The
        // generated old-language sources do not: a set-wide `count(...)` is a
        // precomputed value. Building one record per task on every call would
        // make a listing quadratic, so pass the empty set until a generated
        // source names `tasks`.
        let mut args = vec![
            task_value(ctx.task, ctx.config),
            Value::Array(Array::new()),
            ctx.old
                .map_or(Value::None, |old| task_value(old, ctx.config)),
            Value::Str(crate::date::now_iso().into()),
            Value::Bool(ctx.task.is_terminal(&ctx.config.tasks.status.terminal())),
            Value::Bool(ctx.readiness.is_ready(ctx.task)),
            Value::Bool(ctx.readiness.is_blocked(ctx.task)),
        ];
        let count = self
            .generated
            .as_ref()
            .map_or(0, |generated| generated.dyns.len());
        for index in 0..count {
            args.push(self.dynamic(index, ctx)?);
        }
        let compiled = self
            .compiled
            .as_mut()
            .ok_or_else(|| FilterError::Invalid("the filter did not compile".to_owned()))?;
        let value = compiled.call(&args).map_err(type_error)?;
        bool_answer(value)
    }

    /// Compile `filter` against `config` when the generated source differs.
    ///
    /// The key carries the module and call preludes, the generated source and
    /// the git root. The preludes cover the declared fields and dictionaries.
    /// The source covers everything generation reads from the config: views,
    /// the `contains()` defaults, the estimate units and a field's date atom.
    /// The root covers `changed()`.
    fn prepare(&mut self, filter: &Filter, config: &Config) -> Result<(), FilterError> {
        let prelude = self.prelude.source(config);
        let generated = codegen::generate(filter, config)?;
        let mut key = String::with_capacity(
            prelude.module.len() + prelude.call.len() + generated.source.len() + 64,
        );
        key.push_str(&prelude.module);
        key.push('\0');
        key.push_str(&prelude.call);
        key.push('\0');
        key.push_str(&generated.source);
        key.push('\0');
        key.push_str(&crate::slash_path(config.git.root()));
        if self.key.as_deref() == Some(key.as_str()) {
            return Ok(());
        }
        let mut params: Vec<String> = PARAMS.iter().map(|name| (*name).to_owned()).collect();
        for index in 0..generated.dyns.len() {
            params.push(format!("__mt_dyn_{index}"));
        }
        let refs: Vec<&str> = params.iter().map(String::as_str).collect();
        let compiled =
            Compiled::with_preludes(&generated.source, &refs, &prelude.module, &prelude.call)?;
        self.changed = vec![None; generated.dyns.len()];
        self.generated = Some(generated);
        self.compiled = Some(compiled);
        self.key = Some(key);
        Ok(())
    }

    /// The value behind one `__mt_dyn_<index>` parameter.
    fn dynamic(
        &mut self,
        index: usize,
        ctx: &crate::filter::Ctx<'_>,
    ) -> Result<Value, FilterError> {
        let slot = match self
            .generated
            .as_ref()
            .and_then(|generated| generated.dyns.get(index))
        {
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
            Dyn::Count(node) => {
                let total = ctx.readiness.set().count(&node, ctx.task, |counted| {
                    crate::filter::eval_bool(&node, &ctx.over(counted))
                })?;
                #[allow(clippy::cast_precision_loss)]
                Ok(Value::Float(total as f64))
            }
            Dyn::DaysAgo(days) => Ok(Value::Str(crate::date::days_ago_iso(days).into())),
            Dyn::Ago(spec) => Ok(Value::Str(
                crate::date::ago_iso(&spec)
                    .map_err(FilterError::Invalid)?
                    .into(),
            )),
            Dyn::DictField(name) => {
                let value = crate::filter::field_value(ctx.task, &name, ctx.config)?;
                let atom = crate::model::fields::atom_of(ctx.config, &name);
                Ok(crate::expr::resolved(value, atom))
            }
        }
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
        if reason.starts_with("starts_with() reads text") {
            return FilterError::call(reason, "starts_with(\"fix\", title)");
        }
        if reason.starts_with("date() reads a date or a timestamp") {
            return FilterError::call(reason, "date(modified) == status.date");
        }
        if reason.starts_with("len() reads a list field") {
            return FilterError::call(reason, "len(derived.changes) <= 5");
        }
        if reason.starts_with("old() reads the draft") {
            return FilterError::call(reason, "old(\"kind\") == \"feat\"");
        }
        if reason.starts_with("'exists' reads a commit state") {
            return FilterError::call(reason, "head(exists)");
        }
        return FilterError::Invalid(reason.to_owned());
    }
    let mismatch = message.contains("; word(), matches() and in_dict() read text fields")
        || message.contains("old() reads a number here")
        || message.contains("old() reads a boolean here");
    if mismatch {
        FilterError::Invalid(message.to_owned())
    } else {
        FilterError::Expr(err)
    }
}

/// Rewrite the words a project writes into their Typst spelling, outside string
/// literals. The translator's own tests read this. The engine generates its
/// Typst from the parsed tree.
#[cfg(test)]
#[path = "record_internal_tests.rs"]
mod internal_tests;

#[cfg(test)]
pub(crate) fn translate(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 16);
    let (mut i, mut in_string, mut escaped) = (0, false, false);
    while let Some(&ch) = chars.get(i) {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
                i += 1;
            }
            '&' | '|' if chars.get(i + 1) == Some(&ch) => {
                out.push_str(if ch == '&' { " and " } else { " or " });
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push_str("!=");
                i += 2;
            }
            '!' => {
                out.push_str("not ");
                i += 1;
            }
            c if is_ident_start(c) => {
                let start = i;
                while chars.get(i).is_some_and(|&next| is_ident_continue(next)) {
                    i += 1;
                }
                let token: String = chars
                    .get(start..i)
                    .map_or_else(String::new, |slice| slice.iter().collect());
                if is_nullary(&token)
                    && chars.get(i) == Some(&'(')
                    && chars.get(i + 1) == Some(&')')
                {
                    out.push_str(&token);
                    i += 2;
                } else {
                    out.push_str(map_name(&token));
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
fn is_nullary(name: &str) -> bool {
    matches!(name, "terminal" | "ready" | "blocked")
}

#[cfg(test)]
fn map_name(token: &str) -> &str {
    match token {
        "status.name" => "status",
        "status.date" => "status_date",
        "status.note" => "status_note",
        "status.index" => "status_index",
        other => other,
    }
}

#[cfg(test)]
fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

#[cfg(test)]
fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}
