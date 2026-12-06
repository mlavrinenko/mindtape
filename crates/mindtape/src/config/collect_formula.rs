//! The `formula` collector query reads an evalexpr expression over one record
//! field's leaves, and this module holds its load-time check.
//!
//! The query carries the record in `field` and the expression in `formula`.
//! Each key of that record is a variable, so
//! `round(impact * confidence * ease * 0.09)` reads an `x-priority` record of
//! `impact`, `confidence` and `ease`. The collection itself lives in
//! [`crate::collect`]. This module is config shape and the load-time parse, so
//! an expression that does not parse is one config error about the collector
//! rather than one problem per task.

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::config::collect::validate_field;
use crate::problem::Problem;

/// An evalexpr expression over the leaves of one record field.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FormulaQuery {
    /// The expression to evaluate, in evalexpr syntax. Each key of the record
    /// `field` names is a variable.
    pub formula: String,
    /// The record field whose keys the formula reads, such as `x-priority`.
    pub field: String,
}

/// A formula query's load-time checks: `field` carries a name, the expression
/// parses, and a declared record root appears in `[tasks.fields]`.
pub(crate) fn validate_formula(
    query: &FormulaQuery,
    path: &str,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    if query.field.trim().is_empty() {
        problems.push(Problem::new(format!(
            "{path}.query.field: must name a record field"
        )));
    }
    if let Err(err) = crate::framework::eval::parse_check(&query.formula) {
        problems.push(Problem::new(format!("{path}.query.formula: {err}")));
    }
    validate_field(&query.field, path, config, problems);
}
