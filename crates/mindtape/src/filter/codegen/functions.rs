//! The value-producing calls the old-language generator turns into prelude
//! calls: dates, staleness, old and the precomputed values. Split out of
//! `codegen.rs` for the file-size gate.

use evalexpr::{DefaultNumericTypes, Node, Operator};

use crate::config::Atom;
use crate::filter::FilterError;
use crate::filter::expr::{call_args, extract_literal};
use crate::model::fields;

use super::helpers::{
    ago_spec, arity_error, check_arity, comparison_field, exists_error, is_operand, is_predicate,
    non_boolean_error, predicate_param, quoted, single_literal,
};
use super::{Dyn, Emitter};

impl Emitter<'_> {
    /// Refuse every call the language does not define.
    pub(super) fn validate_calls(
        calls: &std::collections::BTreeSet<String>,
    ) -> Result<(), FilterError> {
        let known: Vec<&str> = crate::filter::functions()
            .iter()
            .map(|entry| entry.name)
            .collect();
        for call in calls {
            if !super::super::eval::is_word(call) && !matches!(call.as_str(), "now" | "ago") {
                return Err(FilterError::UnknownFunction {
                    name: call.clone(),
                    nearest: crate::suggest::nearest_owned(call, &known),
                });
            }
        }
        Ok(())
    }

    pub(super) fn bare_bool(name: &str) -> Result<String, FilterError> {
        if is_predicate(name) {
            return Ok(predicate_param(name).to_owned());
        }
        if name == "exists" {
            return Err(exists_error());
        }
        if super::super::eval::is_word(name) || matches!(name, "now" | "ago") {
            return Err(FilterError::Invalid(format!(
                "'{name}' is a function that needs arguments, not a condition on its own"
            )));
        }
        Err(FilterError::call(
            format!("'{name}' is a field, not a condition"),
            "status == \"wip\"",
        ))
    }

    pub(super) fn call_bool(
        &mut self,
        name: &str,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<String, FilterError> {
        let args = call_args(node.children());
        match name {
            "terminal" | "ready" | "blocked" => {
                if args.is_empty() {
                    return Ok(predicate_param(name).to_owned());
                }
                return Err(arity_error(name));
            }
            "exists" => return Err(exists_error()),
            "changed" | "count_paths" | "old" | "date" => {
                return Err(non_boolean_error(name));
            }
            "stale" => return self.stale(&args, current),
            "touches" => {
                check_arity(name, args.len())?;
                return Ok(self.push_dyn(Dyn::Touches(node.clone())));
            }
            "in_view" => return self.in_view(&args, current),
            "now" | "ago" => {
                let known: Vec<&str> = crate::filter::functions()
                    .iter()
                    .map(|entry| entry.name)
                    .collect();
                return Err(FilterError::UnknownFunction {
                    name: name.to_owned(),
                    nearest: crate::suggest::nearest_owned(name, &known),
                });
            }
            _ => {}
        }
        check_arity(name, args.len())?;
        Err(FilterError::Invalid(format!(
            "'{name}(...)' is not a condition this filter can read"
        )))
    }

    fn stale(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let days = single_literal(args, "stale")?;
        let count: u64 = days.parse().map_err(|_| {
            FilterError::call(
                format!("stale() takes a whole number of days, not '{days}'"),
                "stale(30)",
            )
        })?;
        let threshold = self.push_dyn(Dyn::DaysAgo(count));
        let reviewed = self.field("reviewed", current)?;
        let status_date = self.field("status.date", current)?;
        Ok(format!(
            "__mt_stale({reviewed}, {status_date}, {threshold})"
        ))
    }

    pub(super) fn date_value(
        &mut self,
        children: &[Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let args = call_args(children);
        let [arg] = args.as_slice() else {
            return Err(FilterError::call(
                "date() takes one field or date",
                "date(modified) == status.date",
            ));
        };
        let value = if is_operand(arg) {
            self.operand(arg, current)?
        } else {
            match extract_literal(arg) {
                Ok(literal) => quoted(&literal),
                Err(err) => return Err(FilterError::Invalid(format!("date(): {err}"))),
            }
        };
        Ok(format!("__mt_date({value})"))
    }

    pub(super) fn old_value(children: &[Node<DefaultNumericTypes>]) -> Result<String, FilterError> {
        Ok(format!(
            "__mt_old_value({})",
            quoted(&Self::old_name(children)?)
        ))
    }

    fn old_name(children: &[Node<DefaultNumericTypes>]) -> Result<String, FilterError> {
        const EXAMPLE: &str = "old(\"kind\") == \"feat\"";
        let args = call_args(children);
        let [arg] = args.as_slice() else {
            return Err(FilterError::call("old() takes one field name", EXAMPLE));
        };
        let name = extract_literal(arg).map_err(|_| {
            FilterError::call("old() takes its field name in double quotes", EXAMPLE)
        })?;
        let root = name.split(['.', '[']).next().unwrap_or(&name);
        if crate::rules::typst::add_unsafe(root) {
            return Err(FilterError::call(
                format!(
                    "old(\"{name}\") reads a value the add cannot know until the task is filed"
                ),
                EXAMPLE,
            ));
        }
        Ok(name)
    }

    pub(super) fn resolve_literal(
        &mut self,
        node: &Node<DefaultNumericTypes>,
    ) -> Result<(String, bool), FilterError> {
        let node = crate::filter::expr::unwrap_root(node);
        if let Operator::FunctionIdentifier { identifier } = node.operator() {
            return match identifier.as_str() {
                "now" => Ok(("__mt_now".to_owned(), false)),
                "ago" => {
                    let spec = ago_spec(node.children())?;
                    let text = crate::date::ago_iso(&spec).map_err(FilterError::Invalid)?;
                    let instant = crate::date::parse_datetime(&text).is_some();
                    Ok((self.push_dyn(Dyn::Ago(spec)), instant))
                }
                other => Err(FilterError::Invalid(format!(
                    "'{other}(...)' can't be a comparison value; only 'now()' and 'ago()' can"
                ))),
            };
        }
        Ok((
            quoted(&extract_literal(node).map_err(FilterError::Invalid)?),
            false,
        ))
    }

    pub(super) fn field_atom(&self, node: &Node<DefaultNumericTypes>) -> Option<Atom> {
        comparison_field(node).and_then(|name| fields::atom_of(self.config, &name))
    }

    pub(super) fn push_dyn(&mut self, value: Dyn) -> String {
        let index = self.dyns.len();
        self.dyns.push(value);
        format!("__mt_dyn_{index}")
    }
}
