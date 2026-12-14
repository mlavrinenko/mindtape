//! The filter-expression query language, evaluated over live tasks.
//!
//! `evalexpr` is only a parser: the walk reads its syntax tree and evaluates it
//! against each [`Task`] in memory, never against a database.
//!
//! # Syntax
//!
//! Comparable fields: every [`crate::model::fields::FIELDS`] entry, including
//! the dotted properties of a nested value (`status.name`, `status.date`,
//! `status.note`, `status.index`), plus a dictionary item's property through a
//! declared `x-<ns>` field (`x-assignee.roles`, see
//! `crate::model::dict_field`). `priority` is numeric, so
//! they compare numerically against a number literal, such as
//! `priority >= 7`. The `estimate` dict itself supports presence only
//! (`has(estimate)` / `miss(estimate)`). One unit of it reads as a number,
//! `estimate.<unit>` (see [`crate::filter::predicates::estimate_unit`]). An
//! `x-<ns>` extension slot reads even when `[tasks.fields]` doesn't declare it
//! (see [`crate::filter::predicates::extra_value`]). A scalar compares like a
//! core field, a list equals and orders against nothing, and a dict supports
//! presence only. The same vocabulary backs `--sort`, see
//! [`crate::sort::is_sort_field`], `estimate.<unit>` aside.
//!
//! Names follow Typst's identifier rule: a `-` between name characters is part
//! of the name (`x-goals`, `estimate.src-files`), see [`crate::filter::expr::join_kebab_names`].
//!
//! Operators: `==`, `!=`, `<`, `>`, `<=`, `>=`, `&&`, `||`, `!`, parentheses.
//!
//! Functions: `has(field)`, `miss(field)`, `has(field, value)` (a list holds
//! the element, a scalar equals it, a dict has the key), `has_tag("name")`,
//! `contains("substr")`, `contains("substr", field, ...)`. The substring match
//! is case-insensitive and takes the needle first. Fields are optional and
//! default to `title`, `id`, `body` (an explicit field draws from
//! [`crate::model::fields::is_contains_field`]). `stale(N)`,
//! `has_link("kind")` (does the task carry a `links:` edge of that kind, built-in
//! or a project's custom `[[tasks.links.kinds]]`), `in_view("name")` (also
//! written `@name`, which desugars to it): matches when the named view's
//! filter matches.
//!
//! Three functions read a string rather than compare one, and may take the
//! result of another call as an argument (see [`crate::filter::strings`]).
//! `word(field, n)` gives the n-th whitespace-separated word, counting from 1,
//! punctuation-trimmed. `matches(field, "regex")` tests a regex.
//! `in_dict("name", <string expr>)` tests membership in a `[dicts.<name>]` set
//! or a built-in one, under that dictionary's `case`. Canonically:
//! `in_dict("verbs", word(title, 1))`. `old("field")` also gives text there, so
//! `matches(old("title"), "^Add")` reads the draft before the hook's actions
//! ran.
//!
//! `changed("<states>", "<glob>"…)` counts the distinct paths git reports
//! changed in `staged`, `worktree`, or both joined with `+`, narrowed by
//! include globs and `!`-prefixed exclude globs (see [`crate::git::state`]).
//! It is a count, so it only appears in a comparison, against a literal or a
//! field: `changed("staged", "src/**") <= estimate.files`. Either side of a
//! comparison can reference a field when the other is a field or a count.
//!
//! `touches("<path>")` matches a task named by the `[commits] trailer` of a
//! commit that changed the repository-relative path (see [`crate::commit::refs`]).
//!
//! `count(<expr>)` is a count too: how many tasks of the whole loaded set
//! match `<expr>`, each read as the task in context (see
//! [`crate::filter::aggregate`]). `count(status == "wip") <= 1`.
//!
//! `now()` evaluates to the current local instant (`YYYY-MM-DDTHH:MM:SS`) and
//! may appear on the right-hand side of a comparison: `start <= now()`,
//! `due < now()`. A `date` field truncates it to its date, so `due < now()`
//! still means overdue, and a `date-time` field compares it as an instant, so
//! `x-reviewed.at < now()` holds for a review earlier today.
//!
//! `date(<value>)` is the date part of a date or timestamp field or literal,
//! `YYYY-MM-DD`. `date(modified) == status.date` then matches a task whose
//! file changed on the day the status records. A value that is neither is an
//! error naming `date()`.
//!
//! Dependency-aware predicates `ready` and `blocked` answer "what can start
//! " over the whole loaded set (see [`Readiness`]). They take no argument and
//! accept a bare spelling (`ready`) or a call (`ready()`). The `terminal`
//! predicate (bare or `terminal()`) matches a task whose status carries the
//! terminal flag in config.

//! # Files
//!
//! The walk and its words: `eval.rs`, `compare.rs`, `aggregate.rs`, `len.rs`,
//! `links.rs`, `predicates.rs`, `prefix.rs`, `paths.rs`, `set.rs`, `strings.rs`,
//! `views.rs`. Helpers: `expr.rs`, `parse_error.rs`, `problems.rs`. Config
//! filters: `condition.rs`, `condition_env.rs`. The Typst query: `record.rs`.
//! Errors: `error.rs`.

pub(crate) mod aggregate;
mod codegen;
pub(crate) mod compare;
mod context;
pub(crate) use context::{Ctx, declared_extra, field_value};
pub mod condition;
pub mod condition_env;
mod error;
pub use error::{FilterError, ROLE_HINT, declared_type_hint, removed_field_hint};
pub(crate) mod expr;
pub(crate) mod len;
pub(crate) mod links;
mod native;
mod native_prelude;
mod native_scan;
mod native_scan_calls;
mod native_view;
pub(crate) mod parse_error;
mod problems;
pub(crate) use problems::{
    expr_problem, expr_problem_add, expr_problem_in_set, problem_of, undeclared_extra,
    unknown_derived, unknown_extra_path,
};
pub mod paths;
mod prelude;
mod record;
mod record_native;
#[cfg(test)]
mod record_translate;
pub use paths::path_dependent_fields;
pub(crate) mod predicates;
mod predicates_literal;
pub(crate) mod prefix;
pub(crate) mod strings;
pub use strings::DictMiss;
mod typst_source;
pub(crate) mod views;

use std::collections::BTreeSet;

use evalexpr::{DefaultNumericTypes, Node, build_operator_tree};

use crate::config::Config;
use crate::filter::expr::{collect_tag_reads, join_kebab_names, restore_name};
use crate::filter::views::{collect_view_refs, desugar_with_map};
use crate::graph::ready::Readiness;
use crate::model::Task;

/// The inputs one filter evaluation reads, grouped to keep the internal
/// `eval_with_old` seam under the argument limit.
#[derive(Clone, Copy)]
pub(crate) struct Eval<'a> {
    pub(crate) task: &'a Task,
    pub(crate) old: Option<&'a Task>,
    pub(crate) config: &'a Config,
    pub(crate) readiness: &'a Readiness,
    pub(crate) dry: bool,
}

/// A parsed filter expression, or the match-all filter for an empty or
/// whitespace-only expression, such as `mt ls ''`.
///
/// A non-empty filter sets exactly one of `tree` and `native`. The first is
/// the old `evalexpr` tree, which [`codegen`] renders as Typst. The second is
/// the author's own Typst source, which compiles unchanged. [`Filter::parse`]
/// decides which by the lexical rule in [`native::looks_native`].
#[derive(Clone)]
pub struct Filter {
    tree: Option<Node<DefaultNumericTypes>>,
    /// Boxed: a native source's scan is much larger than the old tree, and
    /// every stored rule holds a `Filter`.
    native: Option<Box<native::Native>>,
    /// The compiled Typst query, built on the first match.
    query: record::Cache,
}

impl std::fmt::Debug for Filter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Filter")
            .field("tree", &self.tree)
            .field("native", &self.native.as_ref().map(|native| &native.source))
            .finish()
    }
}

impl Filter {
    /// Build the match-all filter for an empty or whitespace-only expression.
    fn match_all() -> Self {
        Self {
            tree: None,
            native: None,
            query: record::cache(),
        }
    }

    /// Parse a filter expression. The parser desugars `@name` view sugar to
    /// `in_view("name")` first. An empty or whitespace-only expression gives
    /// the match-all filter.
    ///
    /// A source that [`native::looks_native`] recognizes keeps its own text,
    /// hyphens and all. Every other source takes the old parser. Its `&&`,
    /// `||`, `!` and kebab-name rewrite still apply.
    ///
    /// # Errors
    /// Returns [`FilterError::Parse`] on an old-language syntax error. A
    /// native source's syntax error surfaces when it compiles, so it carries
    /// the author's line and column.
    pub fn parse(expr: &str) -> Result<Self, FilterError> {
        let desugared = desugar_with_map(expr);
        if desugared.text.trim().is_empty() {
            return Ok(Self::match_all());
        }
        if native::looks_native(&desugared.text) {
            return Ok(Self {
                tree: None,
                native: Some(Box::new(native::Native::parse(expr, desugared))),
                query: record::cache(),
            });
        }
        let desugared = join_kebab_names(&desugared.text);
        parse_error::refuse_stray_symbol(&desugared)?;
        let tree = build_operator_tree::<DefaultNumericTypes>(&desugared)
            .map_err(|err| FilterError::Parse(parse_error::plain_parse_error(&err)))?;
        Ok(Self {
            tree: Some(tree),
            native: None,
            query: record::cache(),
        })
    }

    /// The native source and its static facts, when this filter is Typst.
    pub(crate) fn native(&self) -> Option<&native::Native> {
        self.native.as_deref()
    }

    /// The static facts of a native filter.
    fn scan(&self) -> Option<&native_scan::Scan> {
        self.native.as_ref().map(|native| &native.scan)
    }

    /// Refuse an `x-` name `[tasks.fields]` does not declare, and a dotted path
    /// its type does not carry, before the filter evaluates any task.
    /// [`crate::select`] calls it, so a filter over an empty set still refuses
    /// the name.
    ///
    /// # Errors
    /// [`FilterError::UndeclaredXField`] or [`FilterError::UnknownPath`].
    pub fn check_declared(&self, config: &Config) -> Result<(), FilterError> {
        problems::check_declared(&self.names(), config)
    }

    /// Refuse a string compared with `status` that the legend does not
    /// declare. An empty legend accepts any status.
    ///
    /// # Errors
    /// [`FilterError::UnknownStatus`] for the first such comparison.
    pub(crate) fn check_statuses(&self, legend: &crate::config::Legend) -> Result<(), FilterError> {
        if let Some(scan) = self.scan() {
            return native::check_statuses(scan, legend);
        }
        self.tree
            .as_ref()
            .map_or(Ok(()), |tree| compare::check_statuses(tree, legend))
    }

    /// The names of the views this filter references through `in_view` / `@`,
    /// in traversal order (may contain duplicates). Empty for the match-all
    /// filter.
    #[must_use]
    pub fn view_refs(&self) -> Vec<String> {
        if let Some(scan) = self.scan() {
            return scan.views.clone();
        }
        self.collect_with(collect_view_refs)
    }

    /// Every bare name the filter reads (a field, or a predicate written bare
    /// such as `ready`), as written. Empty for the match-all filter.
    #[must_use]
    pub fn names(&self) -> std::collections::BTreeSet<String> {
        if let Some(scan) = self.scan() {
            return scan.names.clone();
        }
        self.tree
            .iter()
            .flat_map(Node::iter_variable_identifiers)
            .map(|name| restore_name(name).into_owned())
            .collect()
    }

    /// Every function the filter calls, as written. Empty for the match-all
    /// filter. A call is not a bare name, so [`Self::names`] misses it.
    #[must_use]
    pub fn calls(&self) -> BTreeSet<String> {
        if let Some(scan) = self.scan() {
            return scan.calls.clone();
        }
        let mut calls = BTreeSet::new();
        for name in self.tree.iter().flat_map(Node::iter_function_identifiers) {
            calls.insert(restore_name(name).into_owned());
        }
        calls
    }

    /// Every tag the filter reads through `has_tag("name")` or
    /// `has(tags, "name")`, whatever the spacing of either call, in sorted
    /// order. Empty for the match-all filter.
    #[must_use]
    pub fn tag_reads(&self) -> BTreeSet<String> {
        if let Some(scan) = self.scan() {
            return scan.tags.clone();
        }
        self.collect_with(collect_tag_reads)
    }

    /// Fill a fresh collection with whatever `walk` gathers from this filter's
    /// parsed tree. Empty for the match-all filter.
    fn collect_with<T: Default>(&self, walk: fn(&Node<DefaultNumericTypes>, &mut T)) -> T {
        let mut out = T::default();
        if let Some(tree) = &self.tree {
            walk(tree, &mut out);
        }
        out
    }

    /// Whether `task` satisfies the filter, resolving framework scores against
    /// `config`. The `ready` / `blocked` predicates are unavailable here (no
    /// task-set context). Use [`matches_with`](Self::matches_with) for those.
    ///
    /// # Errors
    /// Returns [`FilterError`] on an unknown field or unsupported operator.
    pub fn matches(&self, task: &Task, config: &Config) -> Result<bool, FilterError> {
        self.matches_with(task, config, &Readiness::empty())
    }

    /// Whether `task` satisfies the filter, with `readiness` answering the
    /// `ready` / `blocked` predicates. `readiness` must cover the full loaded
    /// set (see [`Readiness::compute`]).
    ///
    /// # Errors
    /// Returns [`FilterError`] on an unknown field or unsupported operator.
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
    /// Returns [`FilterError`] on an unknown field or unsupported operator.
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
        if self.tree.is_none() && self.native.is_none() {
            return Ok(true);
        }
        record::answer(self, task, old, config, readiness)
    }

    /// Why the filter read false for `task`: the first `in_dict()` call
    /// outside any `!` whose dictionary lacks its word (see
    /// [`strings::dict_miss`]). `None` when no such call missed.
    #[must_use]
    pub fn dict_miss(&self, task: &Task, config: &Config) -> Option<DictMiss> {
        // A native query records no walk to explain, so there is no call tree
        // to find the `in_dict()` miss in. The follow-up load check rewrites
        // this answer from the compiled query.
        if self.native.is_some() {
            return None;
        }
        strings::dict_miss(self.tree.as_ref()?, task, config)
    }

    /// Evaluate against `task`. `dry` checks every `changed()` call's
    /// arguments without reading git (see [`expr_problem`]).
    fn eval(
        &self,
        task: &Task,
        config: &Config,
        readiness: &Readiness,
        dry: bool,
    ) -> Result<bool, FilterError> {
        self.eval_with_old(Eval {
            task,
            old: None,
            config,
            readiness,
            dry,
        })
    }

    /// [`Self::eval`] with the pre-hook draft `old()` reads, when one exists.
    pub(crate) fn eval_with_old(&self, eval: Eval<'_>) -> Result<bool, FilterError> {
        let ctx = Ctx {
            task: eval.task,
            config: eval.config,
            readiness: eval.readiness,
            depth: 0,
            dry: eval.dry,
            exists: None,
            old: eval.old,
        };
        if self.native.is_some() {
            return record::answer_ctx(self, &ctx);
        }
        match &self.tree {
            None => Ok(true),
            Some(tree) => eval_bool(tree, &ctx),
        }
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

/// The tree walk, split out to keep this file under its line budget. See
/// [`eval_bool`].
mod eval;
pub(crate) use eval::eval_bool;
pub use eval::{Arity, FilterFunction};

/// The registry of the language's predicates and functions.
#[must_use]
pub const fn functions() -> &'static [FilterFunction] {
    &eval::FUNCTIONS
}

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
#[path = "record_diff_tests.rs"]
mod record_diff_tests;

#[cfg(test)]
#[path = "record_regression_tests.rs"]
mod record_regression_tests;

#[cfg(test)]
#[path = "record_config_tests.rs"]
mod record_config_tests;
