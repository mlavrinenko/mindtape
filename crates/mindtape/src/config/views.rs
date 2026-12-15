//! `[views]` config: named query bundles.
//!
//! A view holds a filter plus optional sort and column set. The CLI references
//! it by an `@name` sigil, and the filter language by `in_view("name")`.
//! Validated at config load ([`validate_views_with`]): each filter parses and
//! compiles, sort specs and columns are legal, every `in_view` / `@` reference
//! resolves to a declared view, and the reference graph is acyclic.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::config::ls::is_column;
use crate::config::ls_columns::unknown_column;
use crate::config::name_cycle::find_cycle;
use crate::filter::{Filter, Probe, check_filter};
use crate::model::Task;
use crate::problem::Problem;
use crate::sort::validate_sort_spec_with;
use crate::suggest::Unknown;

/// One named query bundle.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct ViewSpec {
    /// Filter expression (the filter facet). May reference other views via
    /// `in_view("other")` or the `@other` sugar. Empty means match-all.
    #[schemars(extend("x-expression" = "filter"))]
    pub filter: String,
    /// Sort chain applied when this view drives sort (bundle mode or
    /// `--sort @name`). Same spec grammar as `--sort`. Empty means the default
    /// order.
    pub sort: Vec<String>,
    /// Column set applied when this view drives columns (bundle mode or
    /// `--columns @name`). Empty means the default column set.
    pub columns: Vec<String>,
    /// Human description, shown by `mt config show --resolved` and in a
    /// listing's footer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Validate every `[views]` entry: filter parses, sort specs and columns are
/// legal, each `in_view` / `@` reference resolves, and the reference graph has
/// no cycle. Returns one message per problem.
#[must_use]
pub fn validate_views(views: &BTreeMap<String, ViewSpec>) -> Vec<Problem> {
    validate_views_with(views, &Config::default())
}

/// [`validate_views`] over a project's config too, so a view's sort may
/// reference a scalar derived field or an `x-<ns>` path its declared type
/// carries. A list, a record or a path the type does not carry then fails at
/// load.
#[must_use]
pub fn validate_views_with(views: &BTreeMap<String, ViewSpec>, config: &Config) -> Vec<Problem> {
    let mut effective = config.clone();
    if effective.views != *views {
        effective.views = views.clone();
    }
    let probe = crate::filter::probe_task(&effective);
    let mut problems = Vec::new();
    let mut graph = parse_view_filters(views, &mut problems);
    add_cycles(&graph.refs, &mut graph.invalid, &mut problems);
    propagate_invalid(&graph.refs, &mut graph.invalid);
    let mut checker = ViewChecker {
        filters: &graph.filters,
        refs: &graph.refs,
        invalid: &graph.invalid,
        effective: &effective,
        probe: &probe,
        problems: &mut problems,
        done: BTreeSet::new(),
        failed: BTreeSet::new(),
        visiting: BTreeSet::new(),
    };
    let names: Vec<String> = graph.filters.keys().cloned().collect();
    for name in &names {
        checker.check(name);
    }
    validate_view_facets(views, config, &mut problems);
    problems
}

/// The parsed view filters, their reference graph, and the views already
/// known to be invalid.
struct ViewGraph {
    filters: BTreeMap<String, Filter>,
    refs: BTreeMap<String, Vec<String>>,
    invalid: BTreeSet<String>,
}

/// Parse every view filter once, collect its view references, and report parse
/// errors and unknown view targets.
fn parse_view_filters(
    views: &BTreeMap<String, ViewSpec>,
    problems: &mut Vec<Problem>,
) -> ViewGraph {
    let mut graph = ViewGraph {
        filters: BTreeMap::new(),
        refs: BTreeMap::new(),
        invalid: BTreeSet::new(),
    };
    for (name, spec) in views {
        match Filter::parse(&spec.filter) {
            Ok(filter) => {
                let named = filter.view_refs();
                for target in &named {
                    if !views.contains_key(target) {
                        graph.invalid.insert(name.clone());
                        problems.push(
                            Problem::new(format!(
                                "views.{name}: unknown view: {}",
                                crate::config::quote(target)
                            ))
                            .with(Unknown::near(
                                target,
                                &views.keys().map(String::as_str).collect::<Vec<_>>(),
                            )),
                        );
                    }
                }
                graph.refs.insert(name.clone(), named);
                graph.filters.insert(name.clone(), filter);
            }
            Err(err) => {
                problems.push(format!("views.{name}.filter: {err}").into());
                graph.refs.insert(name.clone(), Vec::new());
                graph.invalid.insert(name.clone());
            }
        }
    }
    graph
}

/// Report the first reference cycle and mark every view on it invalid.
fn add_cycles(
    refs: &BTreeMap<String, Vec<String>>,
    invalid: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) {
    let borrowed: BTreeMap<&str, Vec<String>> = refs
        .iter()
        .map(|(name, deps)| (name.as_str(), deps.clone()))
        .collect();
    let Some(cycle) = find_cycle(&borrowed) else {
        return;
    };
    problems.push(format!("views: reference cycle: {}", cycle.join(" -> ")).into());
    for node in cycle {
        invalid.insert(node);
    }
}

/// Any view that reaches an invalid view is invalid too. Its check skips
/// instead of repeating the dependency's error under its own path.
fn propagate_invalid(refs: &BTreeMap<String, Vec<String>>, invalid: &mut BTreeSet<String>) {
    loop {
        let mut changed = false;
        for (name, deps) in refs {
            if !invalid.contains(name) && deps.iter().any(|dep| invalid.contains(dep)) {
                invalid.insert(name.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// One dependency-first walk of the view graph. Each view's error reports once
/// under its own name, and the walk skips its dependents.
struct ViewChecker<'a> {
    filters: &'a BTreeMap<String, Filter>,
    refs: &'a BTreeMap<String, Vec<String>>,
    invalid: &'a BTreeSet<String>,
    effective: &'a Config,
    probe: &'a Task,
    problems: &'a mut Vec<Problem>,
    done: BTreeSet<String>,
    failed: BTreeSet<String>,
    visiting: BTreeSet<String>,
}

impl ViewChecker<'_> {
    fn check(&mut self, name: &str) {
        if self.invalid.contains(name)
            || self.done.contains(name)
            || self.failed.contains(name)
            || !self.visiting.insert(name.to_owned())
        {
            return;
        }
        let deps = self.refs.get(name).cloned().unwrap_or_default();
        for dep in &deps {
            self.check(dep);
        }
        self.visiting.remove(name);
        self.done.insert(name.to_owned());
        let dependency_failed = deps.iter().any(|dep| self.failed.contains(dep));
        if dependency_failed {
            self.failed.insert(name.to_owned());
            return;
        }
        if let Some(filter) = self.filters.get(name)
            && let Err(problem) = check_filter(
                filter,
                Probe {
                    task: self.probe,
                    set: true,
                    old: None,
                },
                self.effective,
            )
        {
            self.failed.insert(name.to_owned());
            self.problems
                .push(problem.under(&format!("views.{name}.filter")));
        }
    }
}

/// Validate every view's sort specs and columns.
fn validate_view_facets(
    views: &BTreeMap<String, ViewSpec>,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    for (name, spec) in views {
        for spec_str in &spec.sort {
            if let Err(msg) = validate_sort_spec_with(spec_str, config) {
                problems.push(msg.under(&format!("views.{name}.sort")));
            }
        }
        for col in &spec.columns {
            if !is_column(col, &config.tasks) {
                problems.push(
                    unknown_column(col, &config.tasks).under(&format!("views.{name}.columns")),
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;
