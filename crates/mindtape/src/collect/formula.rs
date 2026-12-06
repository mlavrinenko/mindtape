//! The formula collector evaluates an evalexpr expression over the leaves of
//! one record field and publishes the result as `derived.<name>`.
//!
//! The expression parses once, when the collector compiles, and each task binds
//! the variables it reads to its own record's leaves. A leaf the expression
//! never reads is not a variable, so a record may carry a sub-record or a list
//! beside the numbers a formula scores. Four cases each give one [`Problem`]
//! that references the field. The first is a record the task lacks. The second
//! is a field that is not a record. The third is a variable the record does not
//! carry. The fourth is a leaf that is not a number, a boolean or text.
//! [`crate::validate()`] reports each as a `Collector` violation at
//! `derived.<name>`. Config load refuses an expression that does not parse or
//! assigns a variable, through
//! [`crate::config::collect_formula::validate_formula`].
//!
//! The collector checks the result against its `returns`, as a Typst query does.
//! An integral result of an integer `returns` becomes an [`HVal::Int`].
//! `--json` and CSV then read `6` rather than `6.0`.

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
        let context = self.context(task).map_err(fail)?;
        let value = self
            .tree
            .eval_with_context(&context)
            .map_err(|err| fail(format!("formula `{}` failed: {err}", self.formula)))?;
        let value = hval_of(&value, &self.returns).map_err(fail)?;
        super::checked(value, &self.returns).map_err(fail)
    }

    /// The evaluation context for `task`: each variable the expression reads,
    /// bound to its leaf's typed value. A record the task lacks, a field that
    /// is not a record, and a variable the record does not carry each give a
    /// message that states the key. So does a leaf that is not a number, a
    /// boolean or text. A leaf the expression never reads is not a variable, so
    /// a record may carry a sub-record or a list beside the numbers a formula
    /// scores.
    fn context(&self, task: &Task) -> Result<HashMapContext, String> {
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
        let mut context = HashMapContext::<DefaultNumericTypes>::new();
        for name in self.tree.iter_variable_identifiers() {
            let Some(leaf) = leaves.get(name) else {
                return Err(format!(
                    "`{}` has no `{name}` key, and the formula reads it",
                    self.field
                ));
            };
            // Fresh keys never clash, so a set error cannot occur here.
            let _ = context.set_value(name.to_owned(), value_of(name, leaf)?);
        }
        Ok(context)
    }
}

/// `leaf` as an evalexpr value. A leaf that is not a number, a boolean or text
/// has no variable, so it gives a message that states the key.
fn value_of(name: &str, leaf: &HVal) -> Result<Value<DefaultNumericTypes>, String> {
    match leaf {
        HVal::Int(num) => Ok(Value::Int(*num)),
        HVal::Float(num) => Ok(Value::Float(*num)),
        HVal::Bool(flag) => Ok(Value::Boolean(*flag)),
        HVal::Str(text) | HVal::Date(text) => Ok(Value::String(text.clone())),
        HVal::Null | HVal::Array(_) | HVal::Dict(_) => Err(format!(
            "`{name}` is {}, and a formula reads a number, a boolean or text",
            leaf.to_typst()
        )),
    }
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
