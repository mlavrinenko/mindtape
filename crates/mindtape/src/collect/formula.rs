//! The formula collector evaluates a Typst expression over the leaves of one
//! record field and publishes the result as `derived.<name>`.
//!
//! The expression compiles once, when the collector compiles, and each task
//! binds the leaves it reads to its own record's values. The expression becomes
//! one Typst function over the record's leaf names. `round` names `calc.round`,
//! the one prelude alias, and `if`, comparisons and arithmetic are Typst's own.
//! A leaf the expression never reads is not a parameter, so a record may carry
//! a sub-record or a list beside the numbers a formula scores. `round` belongs
//! to the prelude, so a formula cannot read a leaf named `round`. A record may
//! carry that key when no formula reads it. A field access on a Typst module
//! such as `calc`, `datetime`, `math` or `sys` reads the library, never the
//! record. An assignment is no expression, so config load refuses one.
//!
//! Four cases each give one [`Problem`] that references the field. The first
//! is a record the task lacks. The second is a field that is not a record. The
//! third is a leaf the record does not carry. The fourth is a leaf that is not
//! a number, a boolean or text. [`crate::validate()`] reports each as a
//! `Collector` violation at `derived.<name>`. Config load parses the formula,
//! runs the static leaf scan and compiles it through
//! [`crate::config::collect_formula::validate_formula`]. Config load refuses a
//! syntax error, an assignment, a read of `round`, or module misuse the scan
//! sees. A leaf the record lacks is runtime data, so it is one of the per-task
//! problems above.
//!
//! The collector checks the result against its `returns`, as a Typst query does.
//! An integral result of an integer `returns` becomes an [`HVal::Int`].
//! `--json` and CSV then read `6` rather than `6.0`.

use std::cell::RefCell;

use typst::foundations::{Repr, Value};
use typst_harvest::HVal;

use crate::config::collect::{Atom, CollectorSpec, FormulaQuery, Shape};
use crate::expr::{Compiled, ExprError};
use crate::model::Task;
use crate::problem::Problem;

use super::formula_scan::{FORMULA_PRELUDE, formula_leaves};

/// The largest whole number an `f64` holds exactly, `2^53`.
const EXACT_INT: f64 = 9_007_199_254_740_992.0;

/// One formula collector, compiled once for a run.
pub(crate) struct CompiledFormula {
    query: RefCell<Compiled>,
    leaves: Vec<String>,
    returns: Shape,
    name: String,
    formula: String,
    field: String,
}

impl CompiledFormula {
    /// Compile `query`'s expression. `None` when it does not compile, which
    /// config load refuses, so only a config built in code reaches that.
    pub(crate) fn new(spec: &CollectorSpec, query: &FormulaQuery) -> Option<Self> {
        let (compiled, leaves) = compile_formula(&query.formula).ok()?;
        Some(Self {
            query: RefCell::new(compiled),
            leaves,
            returns: spec.returns.clone(),
            name: spec.name.clone(),
            formula: query.formula.clone(),
            field: query.field.clone(),
        })
    }

    /// The value the expression produced, or one problem that references the
    /// field. A wrong-typed value is a problem too.
    pub(crate) fn evaluate(&self, task: &Task) -> Result<HVal, Problem> {
        let args = self.args(task)?;
        let value = match self.query.borrow_mut().call(&args) {
            Ok(value) => value,
            Err(err) => {
                let hint = err.hint.clone();
                let mut problem =
                    self.problem(&format!("formula `{}` failed: {err}", self.formula));
                if let Some(hint) = hint {
                    problem = problem.hint(hint);
                }
                return Err(problem);
            }
        };
        let value = hval_of(&value, &self.returns).map_err(|msg| self.problem(&msg))?;
        super::checked(value, &self.returns).map_err(|msg| self.problem(&msg))
    }

    /// One problem at `derived.<name>`.
    fn problem(&self, message: &str) -> Problem {
        Problem::new(format!("derived.{}: {message}", self.name))
    }

    /// The arguments for `task`: each leaf the expression reads, in parameter
    /// order. A record the task lacks, a field that is not a record, and a
    /// leaf the record does not carry each give a message that states the key.
    /// So does a leaf that is not a number, a boolean or text.
    fn args(&self, task: &Task) -> Result<Vec<Value>, Problem> {
        let Some(record) = crate::model::fields::walk(task, &self.field) else {
            return Err(self.problem(&format!("no `{}` record on the task", self.field)));
        };
        let HVal::Dict(leaves) = record else {
            return Err(self.problem(&format!(
                "`{}` is {}, and a formula reads a record",
                self.field,
                record.to_typst()
            )));
        };
        let mut args = Vec::with_capacity(self.leaves.len());
        for name in &self.leaves {
            let Some(leaf) = leaves.get(name) else {
                let known: Vec<&str> = leaves.keys().map(String::as_str).collect();
                let mut problem = self.problem(&format!(
                    "`{}` has no `{name}` key, and the formula reads it",
                    self.field
                ));
                if let Some(near) = crate::suggest::nearest_owned(name, &known) {
                    problem = problem.hint(format!("did you mean `{near}`?"));
                }
                return Err(problem);
            };
            args.push(value_of(name, leaf).map_err(|msg| self.problem(&msg))?);
        }
        Ok(args)
    }
}

/// Compile `source` as one Typst function over the bare leaf names it reads.
/// Returns the compiled query and the leaf names in call order.
///
/// # Errors
/// Returns [`ExprError`] when `source` fails to compile as Typst, reads a
/// prelude name as a leaf, or assigns a value.
pub(crate) fn compile_formula(source: &str) -> Result<(Compiled, Vec<String>), ExprError> {
    let leaves = formula_leaves(source)?;
    let params: Vec<&str> = leaves.iter().map(String::as_str).collect();
    let query = Compiled::with_prelude(source, &params, FORMULA_PRELUDE)?;
    Ok((query, leaves))
}

/// `leaf` as a Typst value. A leaf that is not a number, a boolean or text has
/// no variable, so it gives a message that states the key.
fn value_of(name: &str, leaf: &HVal) -> Result<Value, String> {
    match leaf {
        HVal::Int(num) => Ok(Value::Int(*num)),
        HVal::Float(num) => Ok(Value::Float(*num)),
        HVal::Bool(flag) => Ok(Value::Bool(*flag)),
        HVal::Str(text) | HVal::Date(text) => Ok(Value::Str(text.as_str().into())),
        HVal::Null | HVal::Array(_) | HVal::Dict(_) => Err(format!(
            "`{name}` is {}, and a formula reads a number, a boolean or text",
            leaf.to_typst()
        )),
    }
}

/// `value` as the collector publishes it. An integral result of an integer
/// `returns` becomes an [`HVal::Int`], so `--json` and CSV read `6`, not `6.0`.
fn hval_of(value: &Value, returns: &Shape) -> Result<HVal, String> {
    match value {
        Value::Int(num) => Ok(HVal::Int(*num)),
        Value::Float(num) if wants_int(returns) && num.fract() == 0.0 && num.abs() <= EXACT_INT => {
            // A whole float at or below 2^53 converts exactly.
            #[allow(clippy::cast_possible_truncation)]
            let whole = *num as i64;
            Ok(HVal::Int(whole))
        }
        Value::Float(num) => Ok(HVal::Float(*num)),
        Value::Bool(flag) => Ok(HVal::Bool(*flag)),
        Value::Str(text) => Ok(HVal::Str(text.as_str().to_owned())),
        other => Err(format!(
            "the formula returned {}, and a collector publishes one value",
            other.repr()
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
