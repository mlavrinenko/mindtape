//! The `formula` collector query reads an evalexpr expression over one record
//! field's leaves, and this module holds its load-time check.
//!
//! The query carries the record in `field` and the expression in `formula`.
//! Each key of that record is a variable, so
//! `round(impact * confidence * ease * 0.09)` reads an `x-priority` record of
//! `impact`, `confidence` and `ease`. The collection itself lives in
//! [`crate::collect`]. This module is config shape and the load-time checks. A
//! field no task can satisfy is one config error about the collector, and so is
//! an expression that does not parse or assigns a variable. Neither becomes one
//! problem per task.

use evalexpr::{DefaultNumericTypes, Node, Operator, build_operator_tree};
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
    #[schemars(extend("x-expression" = "formula"))]
    pub formula: String,
    /// The record field whose keys the formula reads, such as `x-priority`.
    pub field: String,
}

/// A formula query's load-time checks: `field` names a declared `x-` record
/// root, and the expression parses and reads rather than assigns.
pub(crate) fn validate_formula(
    query: &FormulaQuery,
    path: &str,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    validate_record_field(query, path, config, problems);
    match parse_tree(&query.formula) {
        Ok(tree) => {
            if let Some(name) = assigned(&tree) {
                problems.push(Problem::new(format!(
                    "{path}.query.formula: assigns `{name}`; a formula is an expression, not a \
                     statement"
                )));
            }
        }
        Err(err) => problems.push(Problem::new(format!("{path}.query.formula: {err}"))),
    }
}

/// Parse `expr` into the tree a formula evaluates. The message quotes the
/// expression. A config error then points at the one that failed.
fn parse_tree(expr: &str) -> Result<Node<DefaultNumericTypes>, String> {
    build_operator_tree::<DefaultNumericTypes>(expr)
        .map_err(|err| format!("invalid expression '{expr}': {err}"))
}

/// The first variable `tree` assigns, if it assigns one. A formula is an
/// expression, so an assignment has no meaning here.
fn assigned(tree: &Node<DefaultNumericTypes>) -> Option<&str> {
    tree.iter().find_map(|node| match node.operator() {
        Operator::VariableIdentifierWrite { identifier } => Some(identifier.as_str()),
        _ => None,
    })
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
