//! Filter expressions: one Typst expression evaluated over each live task.
//!
//! A filter reaches a task as the Typst record [`crate::expr::task_value`]
//! builds. Every field the record holds binds as a bare name, and a nested
//! value reads by its dotted path (`status.name`, `status.date`,
//! `x-assignee.roles`). Standard Typst values, operators, methods and globals
//! are available. The prelude adds the words pure Typst cannot answer:
//! `ready`, `blocked`, `exists`, `now()`, `date()`, `ago()`, `stale()`,
//! `old()` and `in_view()`, plus `changed()`, `touches()` and `count_paths()`,
//! whose literal arguments Rust computes ahead of time and passes as query
//! parameters. `tasks` is the whole loaded set, so
//! `tasks.filter(...).len()` counts tasks matching a condition.
//!
//! `@name` desugars to `in_view("name")`. A `[dicts.<name>]` section binds an
//! array under its own name, so `lower(title) in verbs` tests membership. The
//! record fields and their value shapes live in `expr/value.rs`. The static
//! facts introspection reads come from `native_scan.rs`.
//!
//! # Files
//!
//! The Typst query: `prelude.rs`, `native.rs`, `native_prelude.rs`,
//! `native_scan.rs`, `native_scan_calls.rs`, `native_view.rs`, `record.rs`,
//! `record_native.rs`. Static facts and helpers: `set.rs`, `views.rs`,
//! `paths.rs`, `aggregate.rs`, `links.rs`, `predicates.rs`,
//! `predicates_literal.rs`, `context.rs`, `vocabulary.rs`,
//! `typst_source.rs`. Load-time checks and diagnostics: `probe.rs`,
//! `problems.rs`, `error.rs`, `error_map.rs`. Config conditions:
//! `condition.rs`, `condition_env.rs`, `condition_names.rs`.
pub(crate) mod aggregate;
mod context;
mod error_map;
pub(crate) use context::{Ctx, field_value};
pub(crate) use record::answer_value_ctx;
pub mod condition;
pub mod condition_env;
mod condition_names;
mod error;
pub use condition::Arity;
pub use error::{FilterError, ROLE_HINT, declared_type_hint, removed_field_hint};
pub(crate) mod links;
pub(crate) mod native;
mod native_prelude;
mod native_scan;
mod native_scan_calls;
mod native_view;
mod probe;
mod problems;
pub(crate) use error_map::{public_error, unknown_variable};
pub(crate) use probe::probe_task;
#[cfg(test)]
pub(crate) use problems::unknown_extra_path;
pub(crate) use problems::{
    Probe, check_filter, expr_problem, expr_problem_add, expr_problem_in_set, problem_of,
};
pub mod paths;
mod prelude;
mod record;
mod record_native;
mod vocabulary;
pub use paths::path_dependent_fields;
pub use predicates::default_contains_fields;
pub use vocabulary::{vocabulary, vocabulary_entries, vocabulary_names};
pub(crate) mod predicates;
mod predicates_literal;
pub(crate) mod typst_source;
pub(crate) mod views;

use std::collections::BTreeSet;

use crate::config::Config;
use crate::filter::views::desugar_with_map;
use crate::graph::ready::Readiness;
use crate::model::Task;

/// A parsed filter expression, or the match-all filter for an empty or
/// whitespace-only expression, such as `mt ls ''`.
///
/// A non-empty filter keeps its Typst source and static scan in `native`.
/// [`Filter::parse`] always produces a native filter.
#[derive(Clone)]
pub struct Filter {
    /// Boxed: a native source's scan is much larger than a pointer, and every
    /// stored rule holds a `Filter`.
    native: Option<Box<native::Native>>,
    /// The compiled Typst query, built on the first match.
    query: record::Cache,
}

impl std::fmt::Debug for Filter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Filter")
            .field("native", &self.native.as_ref().map(|native| &native.source))
            .finish()
    }
}

impl Filter {
    /// Build the match-all filter for an empty or whitespace-only expression.
    fn match_all() -> Self {
        Self {
            native: None,
            query: record::cache(),
        }
    }

    /// Parse a filter expression as Typst. The parser desugars `@name` view
    /// sugar to `in_view("name")` first. An empty or whitespace-only expression
    /// gives the match-all filter.
    ///
    /// # Errors
    /// Returns [`FilterError::Expr`] for a Typst syntax error, placed in the
    /// author's own source with line and column.
    pub fn parse(expr: &str) -> Result<Self, FilterError> {
        let desugared = desugar_with_map(expr);
        if desugared.text.trim().is_empty() {
            return Ok(Self::match_all());
        }
        let native = native::Native::parse(expr, desugared);
        if let Some(mut err) = native::syntax_error(&native.source) {
            native.relocate(&mut err);
            return Err(FilterError::Expr(err));
        }
        Ok(Self {
            native: Some(Box::new(native)),
            query: record::cache(),
        })
    }

    /// The author's source text for a native filter.
    pub(crate) fn source(&self) -> Option<&str> {
        self.native.as_ref().map(|native| native.original())
    }

    /// Compile this filter's Typst query against `config` once, returning the
    /// error a caller reports. A match-all filter compiles nothing.
    pub(crate) fn compile_raw(&self, config: &Config) -> Result<(), FilterError> {
        if self.native.is_none() {
            return Ok(());
        }
        record::compile(self, config)
    }

    /// [`Self::compile_raw`], with an undeclared bare `x-` name mapped to the
    /// language's own refusal, the shape a command-line filter reports.
    pub(crate) fn compile(&self, config: &Config) -> Result<(), FilterError> {
        self.compile_raw(config)
            .map_err(|err| public_error(err, config))
    }

    /// Compile and dry-run this filter over the config's representative probe
    /// task. A listing over an empty set still validates an unknown name or a
    /// wrong type instead of exiting 0 because no task was ever asked.
    pub(crate) fn check(&self, config: &Config) -> Result<(), FilterError> {
        if self.native.is_none() {
            return Ok(());
        }
        self.compile(config)?;
        let mut task = probe::probe_task(config);
        probe::add_estimate_units(&mut task, self.names().iter().map(String::as_str));
        if let Some(source) = self.source() {
            probe::add_estimate_literals(&mut task, source);
        }
        let readiness = Readiness::compute(std::slice::from_ref(&task), config);
        let ctx = Ctx {
            task: &task,
            config,
            readiness: &readiness,
            dry: true,
            exists: None,
            old: None,
        };
        record::answer_ctx(self, &ctx)?;
        Ok(())
    }

    /// The native source and its static facts, when this filter is Typst.
    pub(crate) fn native(&self) -> Option<&native::Native> {
        self.native.as_deref()
    }

    /// Whether `task` satisfies the filter, resolving framework scores against
    /// `config`. The `ready` / `blocked` predicates are unavailable here (no
    /// task-set context). Use [`matches_with`](Self::matches_with) for those.
    ///
    /// # Errors
    /// Returns [`FilterError`] on an unknown field or a value the language
    /// refuses.
    pub fn matches(&self, task: &Task, config: &Config) -> Result<bool, FilterError> {
        self.matches_with(task, config, &Readiness::empty())
    }

    /// Whether `task` satisfies the filter, with `readiness` answering the
    /// `ready` / `blocked` predicates. `readiness` must cover the full loaded
    /// set (see [`Readiness::compute`]).
    ///
    /// # Errors
    /// Returns [`FilterError`] on an unknown field or a value the language
    /// refuses.
    pub fn matches_with(
        &self,
        task: &Task,
        config: &Config,
        readiness: &Readiness,
    ) -> Result<bool, FilterError> {
        self.answer(task, None, config, readiness)
    }

    /// Whether `task` satisfies the filter, with `old` answering the `old()`
    /// predicate: the task before an `[[on.add]]` hook's actions ran. Only an
    /// add hook has such a draft. Every other caller uses
    /// [`Self::matches_with`].
    ///
    /// # Errors
    /// Returns [`FilterError`] on an unknown field or a value the language
    /// refuses.
    pub fn matches_add(
        &self,
        task: &Task,
        old: &Task,
        config: &Config,
        readiness: &Readiness,
    ) -> Result<bool, FilterError> {
        self.answer(task, Some(old), config, readiness)
    }

    /// The compiled answer, or true for the match-all filter.
    fn answer(
        &self,
        task: &Task,
        old: Option<&Task>,
        config: &Config,
        readiness: &Readiness,
    ) -> Result<bool, FilterError> {
        if self.native.is_none() {
            return Ok(true);
        }
        record::answer(self, task, old, config, readiness)
    }
}

/// Every bare name a saved expression reads, following `in_view` into the
/// named views. Empty for an expression that does not parse.
#[must_use]
pub(crate) fn names_in(source: &str, config: &Config) -> BTreeSet<String> {
    set::reads_in(source, config, Filter::names)
}

/// The names a filter takes from the whole task set, split out to keep this
/// file under its line budget. See [`Filter::reads_set`].
mod set;
pub(crate) use set::calls_in;

/// Whether `name` calls a function whose answer depends on the entire task set.
#[must_use]
pub(crate) fn is_set_function(name: &str) -> bool {
    set::is_set_function(name)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "derived_tests.rs"]
mod derived_tests;

#[cfg(test)]
#[path = "modified_tests.rs"]
mod modified_tests;

#[cfg(test)]
#[path = "date_tests.rs"]
mod date_tests;

#[cfg(test)]
#[path = "datetime_tests.rs"]
mod datetime_tests;

#[cfg(test)]
#[path = "dict_field_tests.rs"]
mod dict_field_tests;

#[cfg(test)]
#[path = "record_tests.rs"]
mod record_tests;

#[cfg(test)]
#[path = "record_regression_tests.rs"]
mod record_regression_tests;

#[cfg(test)]
#[path = "record_config_tests.rs"]
mod record_config_tests;

#[cfg(test)]
#[path = "load_tests.rs"]
mod load_tests;

#[cfg(test)]
#[path = "strings_tests.rs"]
mod strings_tests;
