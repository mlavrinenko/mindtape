//! `[views]` config: named query bundles.
//!
//! A view holds a filter plus optional sort and column set. The CLI references
//! it by an `@name` sigil, and the filter language by `in_view("name")`.
//! Validated at config load ([`validate_views`]): each filter
//! parses, sort specs and columns are legal, every `in_view` / `@` reference
//! resolves to a declared view, and the reference graph is acyclic.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::config::ls::is_column;
use crate::config::ls_columns::unknown_column;
use crate::config::name_cycle::find_cycle;
use crate::filter::Filter;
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
    let mut problems = Vec::new();
    let mut refs: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, spec) in views {
        match Filter::parse(&spec.filter) {
            Ok(filter) => {
                let named = filter.view_refs();
                for target in &named {
                    if !views.contains_key(target) {
                        problems.push(
                            Problem::new(format!(
                                "views.{name}: unknown view: {}",
                                super::quote(target)
                            ))
                            .with(Unknown::near(
                                target,
                                &views.keys().map(String::as_str).collect::<Vec<_>>(),
                            )),
                        );
                    }
                }
                refs.insert(name.as_str(), named);
            }
            Err(err) => problems.push(format!("views.{name}.filter: {err}").into()),
        }
        for spec_str in &spec.sort {
            if let Err(msg) = validate_sort_spec_with(spec_str, config) {
                problems.push(msg.under(&format!("views.{name}.sort")));
            }
        }
        for col in &spec.columns {
            if !is_column(col, &config.tasks.fields) {
                problems.push(
                    unknown_column(col, &config.tasks.fields)
                        .under(&format!("views.{name}.columns")),
                );
            }
        }
    }
    if let Some(cycle) = find_cycle(&refs) {
        problems.push(format!("views: reference cycle: {}", cycle.join(" -> ")).into());
    }
    problems
}

/// Refuse a view whose filter compares `status` with a value the legend does
/// not declare, one message per view. A filter that does not parse is
/// [`validate_views`]'s to report.
#[must_use]
pub fn validate_view_statuses(
    views: &BTreeMap<String, ViewSpec>,
    legend: &crate::config::Legend,
) -> Vec<Problem> {
    views
        .iter()
        .filter_map(|(name, spec)| {
            let err = Filter::parse(&spec.filter)
                .ok()?
                .check_statuses(legend)
                .err()?;
            Some(crate::filter::problem_of(&err).under(&format!("views.{name}.filter")))
        })
        .collect()
}

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;
