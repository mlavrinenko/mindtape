//! `display`: how the table shows a value, on a declared field
//! (`[tasks.fields.<name>]`) or on a collector (`[[tasks.collectors]]`).
//!
//! A rule is `{ when = "...", value = "...", color = "..." }`. The rules run
//! in order, and the first one whose `when` matches wins. `when` is an
//! expression over `value`, the field's or the collector's own value: the same
//! `evalexpr` parser and comparison rules as [`crate::filter`], with no task
//! fields and no functions. An absent `when` matches every value. `value`
//! replaces the cell text, and `color` colors it. The raw value still backs a
//! filter, a sort, `--json` and CSV. `display` changes the table cell only.
//!
//! Config load checks each `when` once ([`validate_display`], called from
//! [`crate::config::Config::validate`]). A malformed rule is one config error
//! rather than one blank cell per task.

use evalexpr::{DefaultNumericTypes, Node, Operator, Value, build_operator_tree};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::filter::compare::compare_values;
use crate::filter::expr::{connective, describe, restore_name, unwrap_root};
use crate::filter::parse_error;
use crate::model::fields::FieldValue;
use crate::problem::Problem;

/// A display rule carries the condition that selects it, the text it shows,
/// and the color it takes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DisplayRule {
    /// The expression over `value` that selects this rule. Absent matches every
    /// value.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The text the cell shows in place of the value.
    pub value: String,
    /// The cell's color, a name the render layer knows. An unknown name renders
    /// uncolored, the same as a legend's color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl DisplayRule {
    /// Whether this rule selects `value`. A missing or record value doesn't
    /// match any rule. The cell stays blank. A malformed `when` doesn't match
    /// anything. [`validate_display`] rejects it at config load.
    #[must_use]
    pub fn matches(&self, value: &FieldValue) -> bool {
        if matches!(value, FieldValue::Missing | FieldValue::Record) {
            return false;
        }
        match &self.when {
            None => true,
            Some(source) => DisplayWhen::parse(source)
                .map(|when| when.matches(value))
                .unwrap_or(false),
        }
    }

    /// Check this rule's `when` at config load.
    fn check(&self) -> Result<(), String> {
        match &self.when {
            None => Ok(()),
            Some(source) => DisplayWhen::parse(source).map(|_| ()),
        }
    }
}

impl crate::config::tasks::FieldConfig {
    /// The first display rule that selects `value`, or `None` when the field
    /// declares none or none matches.
    #[must_use]
    pub fn display_for(&self, value: &FieldValue) -> Option<&DisplayRule> {
        first_match(&self.display, value)
    }
}

impl crate::config::CollectorSpec {
    /// The first display rule that selects `value`, or `None` when the
    /// collector declares none or none matches.
    #[must_use]
    pub fn display_for(&self, value: &FieldValue) -> Option<&DisplayRule> {
        first_match(&self.display, value)
    }
}

/// The first rule in `rules` that selects `value`.
fn first_match<'a>(rules: &'a [DisplayRule], value: &FieldValue) -> Option<&'a DisplayRule> {
    rules.iter().find(|rule| rule.matches(value))
}

/// A parsed `when` expression over `value`.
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

    /// Whether `value` satisfies the expression.
    fn matches(&self, value: &FieldValue) -> bool {
        eval_bool(&self.tree, value).unwrap_or(false)
    }
}

/// Reject a name other than `value`, a function call, and an operator the
/// display grammar does not have.
fn check(node: &Node<DefaultNumericTypes>) -> Result<(), String> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::VariableIdentifierRead { identifier } => {
            if identifier == "value" {
                Ok(())
            } else {
                Err(format!(
                    "a display rule reads `value`, not `{}`",
                    restore_name(identifier)
                ))
            }
        }
        Operator::FunctionIdentifier { identifier } => Err(format!(
            "a display rule has no functions; `{}(...)` is not available",
            restore_name(identifier)
        )),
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

/// The boolean walk: `&&`, `||`, `!`, parentheses, and comparisons.
fn eval_bool(node: &Node<DefaultNumericTypes>, value: &FieldValue) -> Result<bool, String> {
    if let Some(result) = connective(node, &|child| eval_bool(child, value), |text| text) {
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
            Ok(compare_values(
                node.operator(),
                &resolve(lhs, value)?,
                &resolve(rhs, value)?,
            ))
        }
        Operator::Const {
            value: Value::Boolean(flag),
        } => Ok(*flag),
        Operator::VariableIdentifierRead { identifier } if identifier == "value" => {
            Err("compare `value` to something".to_owned())
        }
        _ => Err(format!(
            "{} isn't a condition a display rule has",
            describe(node)
        )),
    }
}

/// One side of a comparison: `value` or a literal.
fn resolve(node: &Node<DefaultNumericTypes>, value: &FieldValue) -> Result<FieldValue, String> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::VariableIdentifierRead { identifier } if identifier == "value" => {
            Ok(value.clone())
        }
        Operator::Const { value } => literal(value),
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

/// A literal as a comparable value. A bool reads as its text, the way a bool
/// field does.
fn literal(value: &Value<DefaultNumericTypes>) -> Result<FieldValue, String> {
    match value {
        Value::String(text) => Ok(FieldValue::Str(text.clone())),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        Value::Int(num) => Ok(FieldValue::Num(*num as f64)),
        Value::Float(num) => Ok(FieldValue::Num(*num)),
        Value::Boolean(flag) => Ok(FieldValue::Str(flag.to_string())),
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
        ));
    }
    for spec in &config.tasks.collectors {
        problems.extend(rule_problems(
            &spec.display,
            &format!("tasks.collectors.{}", spec.name),
        ));
    }
    problems
}

/// The problems in one `display` list, each naming the rule's own path.
fn rule_problems(rules: &[DisplayRule], at: &str) -> Vec<Problem> {
    rules
        .iter()
        .enumerate()
        .filter_map(|(index, rule)| {
            rule.check()
                .err()
                .map(|text| Problem::new(format!("{at}.display[{index}].when: {text}")))
        })
        .collect()
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
