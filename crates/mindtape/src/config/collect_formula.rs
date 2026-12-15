//! The `formula` collector query reads a Typst expression over one record
//! field's leaves, and this module holds its load-time check.
//!
//! The query carries the record in `field` and the expression in `formula`.
//! Each key of that record is a bare name, so
//! `round(impact * confidence * ease * 0.09)` reads an `x-priority` record of
//! `impact`, `confidence` and `ease`. `round` is the one prelude alias, bound to
//! `calc.round`, and `if`, comparisons and arithmetic are Typst's own. The
//! collection itself lives in [`crate::collect`]. This module holds config shape
//! and the load-time checks.
//!
//! Config load parses the formula, runs the static leaf scan, and compiles it.
//! A syntax error, an assignment, a read of the reserved `round` leaf, or a
//! module misuse the scan can see is one config error about the collector.
//! A `field` no task can satisfy is one too. An unknown record leaf is not a
//! load error, because record keys are runtime data. It surfaces as a per-task
//! `Problem` at `derived.<name>` with the nearest-key hint. A formula cannot
//! read a leaf named `round` because the prelude owns it. A record may carry
//! that key when no formula reads it.

use serde::{Deserialize, Serialize};

use crate::collect::formula::compile_formula;
use crate::config::Config;
use crate::config::collect::validate_field;
use crate::problem::Problem;

/// A Typst expression over the leaves of one record field.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FormulaQuery {
    /// The Typst expression to evaluate. Each key of the record `field` names
    /// is a bare name, and `round` names `calc.round`.
    #[schemars(extend("x-expression" = "formula"))]
    pub formula: String,
    /// The record field whose keys the formula reads, such as `x-priority`.
    pub field: String,
}

/// A formula query's load-time checks: `field` names a declared `x-` record
/// root, and the expression compiles.
pub(crate) fn validate_formula(
    query: &FormulaQuery,
    path: &str,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    validate_record_field(query, path, config, problems);
    if let Err(err) = compile_formula(&query.formula) {
        let mut problem = Problem::new(format!("{path}.query.formula: {err}"));
        if let Some(hint) = &err.hint {
            problem = problem.hint(hint.clone());
        }
        problems.push(problem);
    }
}

/// A formula reads a record, so `field` names a declared `x-` root. A canonical
/// field and an undeclared root each name the table to write, because neither
/// can carry a record a task satisfies.
fn validate_record_field(
    query: &FormulaQuery,
    path: &str,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    let field = &query.field;
    if field.trim().is_empty() {
        problems.push(Problem::new(format!(
            "{path}.query.field: must name a record field"
        )));
        return;
    }
    let root = crate::model::fields::root_of(field);
    if crate::model::fields::is_extra(root) {
        validate_field(field, path, config, problems);
    } else {
        problems.push(Problem::new(format!(
            "{path}.query.field: {field} is not an x-field; a formula reads a record, so name one \
             declared in [tasks.fields]"
        )));
    }
}
