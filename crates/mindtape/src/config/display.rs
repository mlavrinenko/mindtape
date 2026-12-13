//! `display`: how the table shows a value, on a declared field
//! (`[tasks.fields.<name>]`) or on a collector (`[[tasks.collectors]]`).
//!
//! A rule is `{ when = "...", value = "...", color = "..." }`. The rules run
//! in order, and the first one whose `when` matches wins. `when` is an
//! expression over `value`, the field's or the collector's own value, and over
//! `terminal`, the task's terminal state. It uses the same `evalexpr` parser
//! and comparison rules as [`crate::filter`], with no task fields. A comparison
//! side may be `now()` or `ago("...")`, the date calls a filter reads, on a
//! field or a collector whose type is a date or a date-time. An absent `when` matches every
//! value. `value` replaces the cell text, and `color` colors it. A rule with no
//! `value` keeps the raw cell text and applies the color alone. The raw value
//! still backs a filter, a sort, `--json` and CSV. `display` changes the table
//! cell only.
//!
//! Config load checks each `when` once ([`validate_display`], called from
//! [`crate::config::Config::validate`]). A malformed rule is one config error
//! rather than one blank cell per task.

use evalexpr::{DefaultNumericTypes, Node, Operator, Value, build_operator_tree};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::config::value_type::{Atom, Shape};
use crate::filter::compare::compare_values;
use crate::filter::expr::{
    connective, describe, is_instant_ago, resolve_now_or_literal, restore_name, unwrap_root,
};
use crate::filter::parse_error;
use crate::model::fields::FieldValue;
use crate::problem::Problem;

/// A display rule carries the condition that selects it, the text it shows,
/// and the color it takes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DisplayRule {
    /// The expression over `value` and `terminal` that selects this rule.
    /// Absent matches every value.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The text the cell shows in place of the value. Absent keeps the raw cell
    /// text and applies the color alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The cell's color, a name the render layer knows. An unknown name renders
    /// uncolored, the same as a legend's color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl DisplayRule {
    /// Whether this rule selects `value` on a task whose terminal state is
    /// `terminal`, read as the atom `ty` declares. A missing or record value
    /// doesn't match any rule. The cell stays blank. A malformed `when` doesn't
    /// match anything. [`validate_display`] rejects it at config load.
    #[must_use]
    pub fn matches(&self, value: &FieldValue, terminal: bool, atom: Option<Atom>) -> bool {
        if matches!(value, FieldValue::Missing | FieldValue::Record(_)) {
            return false;
        }
        match &self.when {
            None => true,
            Some(source) => DisplayWhen::parse(source)
                .map(|when| when.matches(value, terminal, atom))
                .unwrap_or(false),
        }
    }

    /// Check this rule's `when` at config load, against the type `ty` the field
    /// or the collector declares. A date call compares a date, so a rule that
    /// reads one on any other type is a config error.
    fn check(&self, ty: &Shape) -> Result<(), String> {
        let Some(source) = &self.when else {
            return Ok(());
        };
        let when = DisplayWhen::parse(source)?;
        if ty.is_atom(Atom::Date) || ty.is_atom(Atom::DateTime) || !uses_date_call(&when.tree) {
            return Ok(());
        }
        Err("`now()` and `ago()` compare a date, and this field is not one".to_owned())
    }
}

impl crate::config::tasks::FieldConfig {
    /// The first display rule that selects `value` on a task whose terminal
    /// state is `terminal`, or `None` when the field declares none or none
    /// matches.
    #[must_use]
    pub fn display_for(&self, value: &FieldValue, terminal: bool) -> Option<&DisplayRule> {
        first_match(&self.display, value, terminal, self.ty.ty().single_atom())
    }
}

impl crate::config::CollectorSpec {
    /// The first display rule that selects `value` on a task whose terminal
    /// state is `terminal`, or `None` when the collector declares none or none
    /// matches.
    #[must_use]
    pub fn display_for(&self, value: &FieldValue, terminal: bool) -> Option<&DisplayRule> {
        first_match(&self.display, value, terminal, self.returns.single_atom())
    }
}

/// The first rule in `rules` that selects `value`.
fn first_match<'a>(
    rules: &'a [DisplayRule],
    value: &FieldValue,
    terminal: bool,
    atom: Option<Atom>,
) -> Option<&'a DisplayRule> {
    rules
        .iter()
        .find(|rule| rule.matches(value, terminal, atom))
}

/// A parsed `when` expression over `value` and `terminal`.
struct DisplayWhen {
    tree: Node<DefaultNumericTypes>,
}

impl DisplayWhen {
    /// Parse and check one `when` expression.
    fn parse(source: &str) -> Result<Self, String> {
        let tree = build_operator_tree::<DefaultNumericTypes>(source)
            .map_err(|err| parse_error::plain_parse_error(&err))?;
        check(&tree)?;
        Ok(Self { tree })
    }

    /// Whether `value` satisfies the expression on a task whose terminal state
    /// is `terminal`, read as the atom `atom`.
    fn matches(&self, value: &FieldValue, terminal: bool, atom: Option<Atom>) -> bool {
        eval_bool(&self.tree, value, terminal, atom).unwrap_or(false)
    }
}

/// Reject a name other than `value` and `terminal`, a function call other than
/// `now()` and `ago()`, and an operator the display grammar does not have.
fn check(node: &Node<DefaultNumericTypes>) -> Result<(), String> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::VariableIdentifierRead { identifier } => {
            only(identifier, &["value", "terminal"], |name| {
                format!("a display rule reads `value` and `terminal`, not `{name}`")
            })
        }
        Operator::FunctionIdentifier { identifier } => only(identifier, &["now", "ago"], |name| {
            format!(
                "a display rule has no function `{name}(...)`; only `now()` and `ago()` are available"
            )
        }),
        Operator::Const { .. } => Ok(()),
        Operator::Eq
        | Operator::Neq
        | Operator::Lt
        | Operator::Gt
        | Operator::Leq
        | Operator::Geq
        | Operator::And
        | Operator::Or => {
            let [left, right] = node.children() else {
                return Err("the display rule is incomplete".to_owned());
            };
            check(left)?;
            check(right)
        }
        Operator::Not | Operator::Neg | Operator::RootNode => {
            let [child] = node.children() else {
                return Err("the display rule is incomplete".to_owned());
            };
            check(child)
        }
        _ => Err(format!(
            "{} isn't an operator a display rule has",
            describe(node)
        )),
    }
}

/// `Ok` when `identifier` is one of `allowed`, and `refusal`'s message naming
/// it otherwise.
fn only(
    identifier: &str,
    allowed: &[&str],
    refusal: impl Fn(&str) -> String,
) -> Result<(), String> {
    if allowed.contains(&identifier) {
        return Ok(());
    }
    Err(refusal(&restore_name(identifier)))
}

/// Whether `node` holds a `now()` or `ago()` call.
fn uses_date_call(node: &Node<DefaultNumericTypes>) -> bool {
    if let Operator::FunctionIdentifier { identifier } = node.operator() {
        return matches!(identifier.as_str(), "now" | "ago");
    }
    node.children().iter().any(uses_date_call)
}

/// The atom a comparison reads: `atom`, unless the right side is a clock-unit
/// `ago()`. That span is an instant, so a `date` field must not truncate it.
fn comparison_atom(
    rhs: &Node<DefaultNumericTypes>,
    right: &FieldValue,
    atom: Option<Atom>,
) -> Option<Atom> {
    match right {
        FieldValue::Str(text) if is_instant_ago(rhs, text) => None,
        _ => atom,
    }
}

/// The boolean walk: `&&`, `||`, `!`, parentheses, `terminal`, and comparisons.
fn eval_bool(
    node: &Node<DefaultNumericTypes>,
    value: &FieldValue,
    terminal: bool,
    atom: Option<Atom>,
) -> Result<bool, String> {
    let eval = |child: &Node<DefaultNumericTypes>| eval_bool(child, value, terminal, atom);
    if let Some(result) = connective(node, &eval, |text| text) {
        return result;
    }
    match node.operator() {
        Operator::Eq
        | Operator::Neq
        | Operator::Lt
        | Operator::Gt
        | Operator::Leq
        | Operator::Geq => {
            let (lhs, rest) = node
                .children()
                .split_first()
                .expect("a parsed comparison has two operands");
            let rhs = rest.first().expect("a parsed comparison has two operands");
            let left = resolve(lhs, value)?;
            let right = resolve(rhs, value)?;
            Ok(compare_values(
                node.operator(),
                &left,
                &right,
                comparison_atom(rhs, &right, atom),
            ))
        }
        Operator::Const {
            value: Value::Boolean(flag),
        } => Ok(*flag),
        Operator::VariableIdentifierRead { identifier } if identifier == "value" => {
            Err("compare `value` to something".to_owned())
        }
        Operator::VariableIdentifierRead { identifier } if identifier == "terminal" => Ok(terminal),
        _ => Err(format!(
            "{} isn't a condition a display rule has",
            describe(node)
        )),
    }
}

/// One side of a comparison: `value`, a literal, or a date call.
fn resolve(node: &Node<DefaultNumericTypes>, value: &FieldValue) -> Result<FieldValue, String> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::VariableIdentifierRead { identifier } if identifier == "value" => {
            Ok(value.clone())
        }
        Operator::Const { value } => literal(value),
        Operator::FunctionIdentifier { .. } => resolve_now_or_literal(node).map(FieldValue::Str),
        Operator::Neg => {
            let child = node
                .children()
                .first()
                .expect("a parsed negation has its operand");
            match resolve(child, value)? {
                FieldValue::Num(num) => Ok(FieldValue::Num(-num)),
                _ => Err("'-' negates a number".to_owned()),
            }
        }
        _ => Err(format!(
            "expected `value` or a literal, got {}",
            describe(node)
        )),
    }
}

/// A literal as a comparable value. A bool is a boolean value, the same one a
/// boolean field and a boolean collector carry.
fn literal(value: &Value<DefaultNumericTypes>) -> Result<FieldValue, String> {
    match value {
        Value::String(text) => Ok(FieldValue::Str(text.clone())),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        Value::Int(num) => Ok(FieldValue::Num(*num as f64)),
        Value::Float(num) => Ok(FieldValue::Num(*num)),
        Value::Boolean(flag) => Ok(FieldValue::Bool(*flag)),
        other => Err(format!("'{other}' isn't a literal a display rule reads")),
    }
}

/// Load-time check of every `display` rule in `config`: a declared field's and
/// a collector's.
pub(crate) fn validate_display(config: &Config) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (name, field) in &config.tasks.fields {
        problems.extend(rule_problems(
            &field.display,
            &format!("tasks.fields.{name}"),
            field.ty.ty(),
        ));
    }
    for spec in &config.tasks.collectors {
        problems.extend(rule_problems(
            &spec.display,
            &format!("tasks.collectors.{}", spec.name),
            &spec.returns,
        ));
    }
    problems
}

/// The problems in one `display` list, each naming the rule's own path.
fn rule_problems(rules: &[DisplayRule], at: &str, ty: &Shape) -> Vec<Problem> {
    rules
        .iter()
        .enumerate()
        .filter_map(|(index, rule)| {
            rule.check(ty)
                .err()
                .map(|text| Problem::new(format!("{at}.display[{index}].when: {text}")))
        })
        .collect()
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
