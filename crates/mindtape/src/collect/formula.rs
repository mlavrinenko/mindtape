//! The formula collector evaluates an evalexpr expression over the leaves of
//! one record field and publishes the result as `derived.<name>`.
//!
//! The expression parses once, when the collector compiles, and each task binds
//! its own record's leaves as variables. Three cases each give one [`Problem`]
//! that references the field. The first is a record the task lacks. The second
//! is a leaf that is not a number, a boolean or text. The third is a variable
//! the record does not carry. [`crate::validate()`] reports each as a
//! `Collector` violation at `derived.<name>`. Config load refuses an expression
//! that does not parse
//! ([`crate::config::collect_formula::validate_formula`]).
//!
//! The collector checks the result against its `returns`, as a Typst query does.
//! An integral result of an integer `returns` becomes an [`HVal::Int`].
//! `--json` and CSV then read `6` rather than `6.0`.

use std::collections::BTreeMap;

use evalexpr::{
    ContextWithMutableVariables, DefaultNumericTypes, HashMapContext, Node, Value,
    build_operator_tree,
};
use typst_harvest::HVal;

use crate::config::collect::{Atom, CollectorSpec, FormulaQuery, Shape};
use crate::model::Task;
use crate::problem::Problem;

/// The largest whole number an `f64` holds exactly, `2^53`.
const EXACT_INT: f64 = 9_007_199_254_740_992.0;

/// One formula collector, parsed once for a run.
pub(crate) struct CompiledFormula {
    tree: Node<DefaultNumericTypes>,
    returns: Shape,
    name: String,
    formula: String,
    field: String,
}

impl CompiledFormula {
    /// Parse `query`'s expression. `None` when it does not parse, which config
    /// load refuses, so only a config built in code reaches that.
    pub(crate) fn new(spec: &CollectorSpec, query: &FormulaQuery) -> Option<Self> {
        let tree = build_operator_tree::<DefaultNumericTypes>(&query.formula).ok()?;
        Some(Self {
            tree,
            returns: spec.returns.clone(),
            name: spec.name.clone(),
            formula: query.formula.clone(),
            field: query.field.clone(),
        })
    }

    /// The value the expression produced, or one problem that references the
    /// field. A wrong-typed value is a problem too.
    pub(crate) fn evaluate(&self, task: &Task) -> Result<HVal, Problem> {
        let fail = |message: String| Problem::new(format!("derived.{}: {message}", self.name));
        let leaves = self.leaves(task).map_err(fail)?;
        let context = context_of(leaves).map_err(fail)?;
        let value = self
            .tree
            .eval_with_context(&context)
            .map_err(|err| fail(format!("formula `{}` failed: {err}", self.formula)))?;
        let value = hval_of(&value, &self.returns).map_err(fail)?;
        super::checked(value, &self.returns).map_err(fail)
    }

    /// The record `field` reads, as its leaves. A missing record, a field that
    /// is not a record, and a variable the record does not carry each give a
    /// message that states the key.
    fn leaves<'a>(&self, task: &'a Task) -> Result<&'a BTreeMap<String, HVal>, String> {
        let Some(record) = crate::model::fields::walk(task, &self.field) else {
            return Err(format!("no `{}` record on the task", self.field));
        };
        let HVal::Dict(leaves) = record else {
            return Err(format!(
                "`{}` is {}, and a formula reads a record",
                self.field,
                record.to_typst()
            ));
        };
        for name in self.tree.iter_variable_identifiers() {
            if !leaves.contains_key(name) {
                return Err(format!(
                    "`{}` has no `{name}` key, and the formula reads it",
                    self.field
                ));
            }
        }
        Ok(leaves)
    }
}

/// The evaluation context binding each leaf to its typed value. A leaf that is
/// not a number, a boolean or text has no variable, so it gives a message that
/// states the key.
fn context_of(leaves: &BTreeMap<String, HVal>) -> Result<HashMapContext, String> {
    let mut context = HashMapContext::<DefaultNumericTypes>::new();
    for (name, leaf) in leaves {
        let value = match leaf {
            HVal::Int(num) => Value::Int(*num),
            HVal::Float(num) => Value::Float(*num),
            HVal::Bool(flag) => Value::Boolean(*flag),
            HVal::Str(text) | HVal::Date(text) => Value::String(text.clone()),
            HVal::Null | HVal::Array(_) | HVal::Dict(_) => {
                return Err(format!(
                    "`{name}` is {}, and a formula reads a number, a boolean or text",
                    leaf.to_typst()
                ));
            }
        };
        // Fresh keys never clash, so a set error cannot occur here.
        let _ = context.set_value(name.clone(), value);
    }
    Ok(context)
}

/// `value` as the collector publishes it. An integral result of an integer
/// `returns` becomes an [`HVal::Int`], so `--json` and CSV read `6`, not `6.0`.
fn hval_of(value: &Value<DefaultNumericTypes>, returns: &Shape) -> Result<HVal, String> {
    match value {
        Value::Int(num) => Ok(HVal::Int(*num)),
        Value::Float(num) if wants_int(returns) && num.fract() == 0.0 && num.abs() <= EXACT_INT => {
            // A whole float at or below 2^53 converts exactly.
            #[allow(clippy::cast_possible_truncation)]
            let whole = *num as i64;
            Ok(HVal::Int(whole))
        }
        Value::Float(num) => Ok(HVal::Float(*num)),
        Value::Boolean(flag) => Ok(HVal::Bool(*flag)),
        Value::String(text) => Ok(HVal::Str(text.clone())),
        Value::Tuple(_) | Value::Empty => Err(format!(
            "the formula returned {value}, and a collector publishes one value"
        )),
    }
}

/// Whether `shape` reads a whole number and not a fractional one. An integral
/// result of such a shape becomes an integer.
fn wants_int(shape: &Shape) -> bool {
    shape
        .atoms()
        .is_some_and(|atoms| atoms.allows(Atom::Int) && !atoms.allows(Atom::Number))
}

#[cfg(test)]
#[path = "formula_tests.rs"]
mod tests;
