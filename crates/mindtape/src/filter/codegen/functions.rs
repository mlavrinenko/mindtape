//! The helper words the generator turns into prelude calls: presence,
//! membership, text, dates, staleness and the value-producing calls. Split out
//! of `codegen.rs` for the file-size gate.

use evalexpr::{DefaultNumericTypes, Node, Operator};

use crate::config::Atom;
use crate::filter::FilterError;
use crate::filter::expr::{call_args, describe, extract_identifier, extract_literal};
use crate::model::collection;
use crate::model::fields;

use super::helpers::{
    ago_spec, arity_error, atom_literal, check_arity, comparison_field, exists_error, is_operand,
    is_predicate, non_boolean_error, predicate_param, quoted, single_identifier, single_literal,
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
            "changed" | "count" | "len" | "count_paths" | "old" | "date" | "word" => {
                return Err(non_boolean_error(name));
            }
            "has" => return self.has(&args, current),
            "miss" => {
                let [field] = args.as_slice() else {
                    return Err(arity_error(name));
                };
                let field = extract_identifier(field).map_err(FilterError::Invalid)?;
                return Ok(format!("__mt_not({})", self.present(&field, current)?));
            }
            "has_tag" => {
                let tag = single_literal(&args, name)?;
                return Ok(format!("__mt_has_tag({})", quoted(&tag)));
            }
            "has_link" => {
                let kind = single_literal(&args, name)?;
                return Ok(format!("__mt_has_link({})", quoted(&kind)));
            }
            "contains" => return self.contains(&args, current),
            "starts_with" => return self.starts_with(&args, current),
            "matches" => return self.matches(&args, current),
            "in_dict" => return self.in_dict(&args, current),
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

    /// A field read in text position. `tags` is the one collection a text call
    /// reads. It reads the authored and derived tags joined as `contains()` has
    /// always read them.
    fn text_field(&mut self, name: &str, current: &str) -> Result<String, FilterError> {
        if name == fields::TAGS_FIELD {
            return Ok("__mt_tags_text()".to_owned());
        }
        self.field(name, current)
    }

    fn present(&mut self, name: &str, current: &str) -> Result<String, FilterError> {
        // `body`, `note` and `derived` are record keys a text call may read,
        // but none is a field a presence test names (the walk refused them).
        if matches!(name, "body" | "note" | "derived") {
            return Err(FilterError::UnknownField(name.to_owned()));
        }
        let value = self.field(name, current)?;
        if collection::collection(name).is_some() {
            Ok(format!("__mt_present_collection({value})"))
        } else if name == "estimate" {
            Ok(format!("__mt_present_estimate({value})"))
        } else {
            Ok(format!("__mt_present({value})"))
        }
    }

    fn has(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        match args {
            [field] => {
                let name = extract_identifier(field).map_err(FilterError::Invalid)?;
                self.present(&name, current)
            }
            [field, value] => {
                let name = extract_identifier(field).map_err(FilterError::Invalid)?;
                let value = extract_literal(value).map_err(FilterError::Invalid)?;
                if let Some(refusal) =
                    collection::collection(&name).and_then(collection::Collection::text_refusal)
                {
                    return Err(FilterError::call(refusal, "has_link(\"depends-on\")"));
                }
                let expr = self.field(&name, current)?;
                Ok(format!(
                    "__mt_has_value({expr}, {}, {})",
                    quoted(&value),
                    atom_literal(fields::atom_of(self.config, &name))
                ))
            }
            _ => Err(FilterError::call(
                "has() takes a field and an optional value",
                "has(x-machine, \"alpha\")",
            )),
        }
    }

    fn contains(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let Some((needle, fields_nodes)) = args.split_first() else {
            return Err(FilterError::call(
                "contains() needs the text to look for",
                "contains(\"login\", title)",
            ));
        };
        let needle = extract_literal(needle).map_err(FilterError::Invalid)?;
        let names: Vec<String> = if fields_nodes.is_empty() {
            crate::filter::predicates::default_contains_fields(self.config)
        } else {
            fields_nodes
                .iter()
                .map(|node| extract_identifier(node).map_err(FilterError::Invalid))
                .collect::<Result<Vec<_>, _>>()?
        };
        let mut values = Vec::with_capacity(names.len());
        for name in &names {
            if !fields::is_contains_field(name) {
                return Err(FilterError::UnknownField(name.clone()));
            }
            values.push(self.text_field(name, current)?);
        }
        Ok(format!(
            "__mt_contains({}, ({} ,))",
            quoted(&needle),
            values.join(", ")
        ))
    }

    fn starts_with(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        const EXAMPLE: &str = "starts_with(\"fix\", title)";
        let [needle, field] = args else {
            return Err(FilterError::call(
                "starts_with() takes the text and a field",
                EXAMPLE,
            ));
        };
        let needle = extract_literal(needle).map_err(|err| {
            FilterError::call(
                format!("starts_with() takes the text first: {err}"),
                EXAMPLE,
            )
        })?;
        let name = extract_identifier(field).map_err(|err| {
            FilterError::call(
                format!("starts_with() takes one field second: {err}"),
                EXAMPLE,
            )
        })?;
        if !fields::is_contains_field(&name) {
            return Err(FilterError::call(
                format!("starts_with() reads a field contains() searches, not '{name}'"),
                EXAMPLE,
            ));
        }
        let expr = self.text_field(&name, current)?;
        Ok(format!(
            "__mt_starts_with({}, {expr}, {})",
            quoted(&needle),
            quoted(&name)
        ))
    }

    fn matches(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let [value, pattern] = args else {
            return Err(FilterError::call(
                "matches() takes two arguments",
                "matches(title, \"^Add \")",
            ));
        };
        let pattern = extract_literal(pattern).map_err(|_| {
            FilterError::call(
                "matches() takes its pattern second, as a quoted string",
                "matches(title, \"^Add \")",
            )
        })?;
        regex::Regex::new(&pattern).map_err(|err| {
            FilterError::Invalid(format!(
                "matches() was given a bad regex '{pattern}': {err}"
            ))
        })?;
        let (expr, name) = self.string_arg(value, current)?;
        Ok(format!(
            "__mt_matches({expr}, {}, {})",
            quoted(&pattern),
            quoted(&name)
        ))
    }

    fn in_dict(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let [name_node, value] = args else {
            return Err(arity_error("in_dict"));
        };
        let name = extract_literal(name_node).map_err(|_| {
            FilterError::call(
                "in_dict() takes the dictionary name first, as a quoted string",
                "in_dict(\"verbs\", word(title, 1))",
            )
        })?;
        let dicts = self.config.compiled_dicts();
        if dicts.get(&name).is_none() {
            return Err(FilterError::UnknownDict {
                unknown: crate::suggest::Unknown::among(&name, dicts.names()),
                name,
            });
        }
        let (expr, field) = self.string_arg(value, current)?;
        Ok(format!(
            "__mt_in_dict({}, {expr}, {})",
            quoted(&name),
            quoted(&field)
        ))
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

    pub(super) fn old_text(children: &[Node<DefaultNumericTypes>]) -> Result<String, FilterError> {
        Ok(format!(
            "__mt_old_text({})",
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

    pub(super) fn len_value(
        &mut self,
        children: &[Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let name = single_identifier(&call_args(children), "len")?;
        Ok(format!("__mt_len({})", self.field(&name, current)?))
    }

    fn word_value(
        &mut self,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<String, FilterError> {
        let args = call_args(node.children());
        let [value, index] = args.as_slice() else {
            return Err(arity_error("word"));
        };
        let literal = extract_literal(index).map_err(FilterError::Invalid)?;
        let position = literal
            .parse::<usize>()
            .ok()
            .filter(|position| *position >= 1)
            .ok_or_else(|| {
                FilterError::call(
                    format!("word() counts from 1, not '{literal}'"),
                    "word(title, 1)",
                )
            })?;
        let (expr, name) = self.string_arg(value, current)?;
        Ok(format!("__mt_word({expr}, {position}, {})", quoted(&name)))
    }

    fn string_arg(
        &mut self,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<(String, String), FilterError> {
        let node = crate::filter::expr::unwrap_root(node);
        match node.operator() {
            Operator::Const { .. } | Operator::Neg => Ok((
                quoted(&extract_literal(node).map_err(FilterError::Invalid)?),
                String::new(),
            )),
            Operator::VariableIdentifierRead { identifier } => {
                let name = crate::filter::expr::restore_name(identifier).into_owned();
                if let Some(refusal) =
                    collection::collection(&name).and_then(collection::Collection::text_refusal)
                {
                    return Err(FilterError::Invalid(refusal));
                }
                let expr = self.text_field(&name, current)?;
                Ok((expr, name))
            }
            Operator::FunctionIdentifier { identifier } => match identifier.as_str() {
                "word" => Ok((self.word_value(node, current)?, String::new())),
                "old" => Ok((Self::old_text(node.children())?, String::new())),
                other => Err(FilterError::call(
                    format!(
                        "'{other}(...)' is a condition, not text; only word(...) and old(...) give text"
                    ),
                    "in_dict(\"verbs\", word(title, 1))",
                )),
            },
            _ => Err(FilterError::Invalid(format!(
                "expected a string, a field, word(...) or old(...), got {}",
                describe(node)
            ))),
        }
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
