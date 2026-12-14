//! `display`: how the table shows a value, on a declared field
//! (`[tasks.fields.<name>]`) or on a collector (`[[tasks.collectors]]`).
//!
//! A rule is `{ when = "...", value = "...", color = "..." }`. The rules run
//! in order, and the first one whose `when` matches wins. `when` is a Typst
//! expression over `value`, the field's or the collector's own value, and over
//! `terminal`, the task's terminal state. `value` arrives typed: a date or
//! date-time as a `datetime`, a boolean as a `bool`, a number as an `int` or
//! `float`, text as a `str`, and an absent value as `none`. A date compares
//! against `datetime.today()`, and a span before it is a subtraction of
//! `duration`, such as `datetime.today() - duration(days: 7)`. A date
//! expression needs a field or collector whose type is a date or date-time. An
//! absent `when` matches every value. `value` replaces the cell text, and
//! `color` colors it. A rule with no `value` keeps the raw cell text and
//! applies the color alone. The raw value still backs a filter, a sort, `--json`
//! and CSV. `display` changes the table cell only.
//!
//! Config load checks each `when` once ([`validate_display`], called from
//! [`crate::config::Config::validate`]). A malformed rule is one config error
//! rather than one blank cell per task.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use typst::foundations::Value;

use crate::config::Config;
use crate::config::value_type::{Atom, Shape};
use crate::expr::{Compiled, resolved};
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
    /// or the collector declares. A date expression compares a date, so a rule
    /// that reads one on any other type is a config error.
    fn check(&self, ty: &Shape) -> Result<(), String> {
        let Some(source) = &self.when else {
            return Ok(());
        };
        let mut when = DisplayWhen::parse(source)?;
        when.check_names()?;
        if ty.is_atom(Atom::Date) || ty.is_atom(Atom::DateTime) || !uses_date_call(source) {
            return Ok(());
        }
        Err("`datetime` compares a date, and this field is not one".to_owned())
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

thread_local! {
    /// One compiled query per `when` source on this thread, so a listing over
    /// every row compiles each rule once.
    static COMPILED: RefCell<HashMap<String, Rc<RefCell<Compiled>>>> =
        RefCell::new(HashMap::new());
}

/// A parsed `when` expression over `value` and `terminal`.
struct DisplayWhen {
    query: Rc<RefCell<Compiled>>,
}

impl DisplayWhen {
    /// Parse and check one `when` expression.
    fn parse(source: &str) -> Result<Self, String> {
        if let Some(query) = COMPILED.with(|cache| cache.borrow().get(source).cloned()) {
            return Ok(Self { query });
        }
        let query = Compiled::new(source, &["value", "terminal"]).map_err(|err| err.to_string())?;
        let query = Rc::new(RefCell::new(query));
        COMPILED.with(|cache| {
            cache
                .borrow_mut()
                .insert(source.to_owned(), Rc::clone(&query));
        });
        Ok(Self { query })
    }

    /// Resolve every name the expression reads at config load. Typst fixes a
    /// function body's names when it runs. A dry call catches an unknown
    /// variable as a config error instead of a silent non-match.
    fn check_names(&mut self) -> Result<(), String> {
        match self
            .query
            .borrow_mut()
            .call(&[Value::None, Value::Bool(false)])
        {
            Err(err) if err.message.starts_with("unknown variable:") => Err(err.to_string()),
            _ => Ok(()),
        }
    }

    /// Whether `value` satisfies the expression on a task whose terminal state
    /// is `terminal`, read as the atom `atom`.
    fn matches(&self, value: &FieldValue, terminal: bool, atom: Option<Atom>) -> bool {
        let args = [resolved(value.clone(), atom), Value::Bool(terminal)];
        let result = self.query.borrow_mut().call(&args);
        matches!(result, Ok(Value::Bool(true)))
    }
}

/// Whether `source` calls `datetime`, the date expression a display rule may
/// use only on a date or date-time field.
fn uses_date_call(source: &str) -> bool {
    fn walk(node: &typst_syntax::SyntaxNode) -> bool {
        if node.kind() == typst_syntax::SyntaxKind::Ident && node.leaf_text().as_str() == "datetime"
        {
            return true;
        }
        node.children().any(walk)
    }
    walk(&typst_syntax::parse_code(source))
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
