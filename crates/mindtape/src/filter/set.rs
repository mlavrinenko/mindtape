//! The names a task takes from the tasks around it, and a filter's static
//! facts. Those facts are the names, calls, tags, views, declared names and
//! status legend, plus the query's build counters. Split out of `mod.rs` for
//! the line cap. [`Filter::reads_set`](crate::filter::Filter::reads_set) reads
//! the set fields.

use std::collections::BTreeSet;

use evalexpr::{DefaultNumericTypes, Node};

use crate::config::Config;
use crate::filter::Filter;
use crate::filter::FilterError;
use crate::filter::expr::{collect_tag_reads, restore_name};
use crate::filter::views::collect_view_refs;
use crate::model::fields;

use super::native;
use super::native_scan::Scan;

impl Filter {
    /// Whether `word` names a filter term on its own: a predicate or function
    /// of the language, a task field, or a view, dictionary, field or status
    /// the config declares. A caller that reads a bare token as either a task
    /// reference or a filter checks this first. That way a term never
    /// addresses a task whose stem hash happens to spell it.
    #[must_use]
    pub fn names_term(word: &str, config: &Config) -> bool {
        super::eval::is_word(word)
            || fields::get(word).is_some()
            || (fields::is_derived(word) && fields::derived_type(config, word).is_some())
            || config.views.contains_key(word)
            || config.dicts.contains_key(word)
            || config.tasks.fields.contains_key(word)
            || config
                .tasks
                .status
                .entries
                .iter()
                .any(|entry| entry.value == word)
    }

    /// Whether the filter reads the whole task set rather than one task: it
    /// calls `count(...)`, or names a field a task takes from the others
    /// ([`SET_FIELDS`]). Such an expression can answer differently for the
    /// same task as the set around it changes.
    #[must_use]
    pub fn reads_set(&self) -> bool {
        if self
            .native()
            .is_some_and(|native| native.scan.reads_tasks())
        {
            return true;
        }
        self.names()
            .iter()
            .any(|name| SET_FIELDS.contains(&name.as_str()))
            || self.calls().iter().any(|name| is_set_function(name))
    }

    /// Whether the filter reads where the task's file lives (`path` or `dir`,
    /// [`crate::filter::path_dependent_fields`]). A task with no file yet,
    /// such as a filled template example, has no value for either.
    #[must_use]
    pub fn reads_path(&self) -> bool {
        let dependent = crate::filter::path_dependent_fields();
        self.names()
            .iter()
            .any(|name| dependent.iter().any(|field| *field == name))
    }

    /// [`Self::reads_set`], following `in_view` into the named views. A view
    /// that calls `count(...)` makes the filter reading it set-aware too.
    #[must_use]
    pub fn reads_set_in(&self, config: &Config) -> bool {
        let mut seen = BTreeSet::new();
        self.any_through(config, &mut seen, Filter::reads_set)
    }

    /// Whether this filter or any view it reaches, directly or through another
    /// view, satisfies `holds`. `seen` breaks a view cycle.
    fn any_through(
        &self,
        config: &Config,
        seen: &mut BTreeSet<String>,
        holds: fn(&Filter) -> bool,
    ) -> bool {
        if holds(self) {
            return true;
        }
        for view in self.view_refs() {
            if !seen.insert(view.clone()) {
                continue;
            }
            if let Some(spec) = config.views.get(&view)
                && Filter::parse(&spec.filter)
                    .is_ok_and(|filter| filter.any_through(config, seen, holds))
            {
                return true;
            }
        }
        false
    }
}

/// The names a task takes from the tasks around it: the `links:` graph through
/// `ready`, `blocked`, `blocks` and `topo`, and its children's `children` and
/// `progress`.
pub(crate) const SET_FIELDS: [&str; 6] =
    ["ready", "blocked", "blocks", "topo", "children", "progress"];

/// The functions whose answer depends on the set, not just the task. A bare
/// `ready` is a set field above, and `ready()` is a call the name walk cannot
/// see.
pub(crate) const SET_FUNCTIONS: [&str; 3] = ["ready", "blocked", "count"];

/// Whether `name` calls a function whose answer depends on the entire task set.
pub(crate) fn is_set_function(name: &str) -> bool {
    SET_FUNCTIONS.contains(&name)
}

/// Every name `source` reads, following `in_view` into the named views.
/// `read` picks the kind: [`Filter::names`] for bare identifiers, [`Filter::calls`]
/// for functions, whose call form the bare-name walk cannot see.
pub(crate) fn reads_in(
    source: &str,
    config: &Config,
    read: fn(&Filter) -> BTreeSet<String>,
) -> BTreeSet<String> {
    let mut reads = BTreeSet::new();
    let mut seen = BTreeSet::new();
    collect_reads(source, config, read, &mut reads, &mut seen);
    reads
}

/// Every function `source` calls, following `in_view` into the named views.
pub(crate) fn calls_in(source: &str, config: &Config) -> BTreeSet<String> {
    reads_in(source, config, Filter::calls)
}

fn collect_reads(
    source: &str,
    config: &Config,
    read: fn(&Filter) -> BTreeSet<String>,
    reads: &mut BTreeSet<String>,
    seen: &mut BTreeSet<String>,
) {
    let Ok(filter) = Filter::parse(source) else {
        return;
    };
    reads.extend(read(&filter));
    for view in filter.view_refs() {
        if !seen.insert(view.clone()) {
            continue;
        }
        if let Some(spec) = config.views.get(&view) {
            collect_reads(&spec.filter, config, read, reads, seen);
        }
    }
}

impl Filter {
    /// The static facts of a native filter.
    fn scan(&self) -> Option<&Scan> {
        self.native.as_ref().map(|native| &native.scan)
    }

    /// How many loaded-set arrays the query builds, and how many times it
    /// compiles. A listing pays one build, not one per task.
    #[cfg(test)]
    pub(crate) fn query_builds(&self) -> (usize, usize) {
        let query = self.query.borrow();
        (query.tasks_builds(), query.compiles())
    }

    /// Refuse an `x-` name `[tasks.fields]` does not declare, and a dotted path
    /// its type does not carry, before the filter evaluates any task.
    /// [`crate::select`] calls it, so a filter over an empty set still refuses
    /// the name.
    ///
    /// # Errors
    /// [`FilterError::UndeclaredXField`] or [`FilterError::UnknownPath`].
    pub fn check_declared(&self, config: &Config) -> Result<(), FilterError> {
        super::problems::check_declared(&self.names(), config)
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
            .map_or(Ok(()), |tree| super::compare::check_statuses(tree, legend))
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
    pub fn names(&self) -> BTreeSet<String> {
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
}
