//! `generate` reads the parsed `evalexpr` tree as syntax and writes the
//! Typst expression the prelude answers. Field names become record reads.
//! Comparison operators become the prelude's coerced comparisons. Every helper
//! word becomes its prelude function. The source keeps the author's spelling of
//! a name. It does not keep their byte offsets. A compile error then points
//! into this generated text.
//!
//! # What is not generated here
//!
//! `changed()`, `touches()`, `count_paths()` and `count(...)` need Rust data a
//! pure prelude cannot compute per row: git's status, a commit's trailer, a
//! glob set, the loaded set's cache. Each becomes a [`Dyn`] parameter the
//! caller fills per call. Generation inlines a view (`in_view("name")` /
//! `@name`) and keeps the walk's depth guard.
//!
//! # Files
//!
//! - `functions.rs`: the helper words, from `has()` through `word()`.
//! - `helpers.rs`: the tree access, arity and operator helpers.

mod functions;
mod helpers;

use evalexpr::{DefaultNumericTypes, Node, Operator, Value as EvalValue};

use crate::config::Config;
use crate::filter::expr::{call_args, describe, extract_identifier, extract_literal};
use crate::filter::{Filter, FilterError};
use crate::model::collection;
use crate::model::fields;

use helpers::{
    atom_literal, check_unit, children, comparison_symbol, incomplete, is_derived_bare, is_operand,
    key_list, quoted, side_name, single_literal,
};

/// The maximum `in_view` nesting the generated source inlines before it calls
/// the source a cycle, matching the walk's own guard.
const MAX_VIEW_DEPTH: usize = 64;

/// A value the caller computes on its own and passes as one parameter.
#[derive(Clone)]
pub(crate) enum Dyn {
    /// `changed(...)`'s distinct path count.
    Changed(Node<DefaultNumericTypes>),
    /// `touches("path")` on the task under test.
    Touches(Node<DefaultNumericTypes>),
    /// `count_paths(...)` on the task under test.
    CountPaths(Node<DefaultNumericTypes>),
    /// `count(...)` over the loaded set, kept on the walk for its run cache.
    Count(Node<DefaultNumericTypes>),
    /// `ago("...")`'s local date or timestamp, read per call.
    Ago(String),
    /// `stale(n)`'s threshold date, `n` days before today.
    DaysAgo(u64),
    /// A property a dictionary item carries, which only the task's item can
    /// answer (`x-assignee.kind`).
    DictField(String),
    /// A native source's `changed("…")` call with literal arguments.
    NativeChanged {
        /// The git states to read.
        states: String,
        /// The include and `!`-exclude globs.
        globs: Vec<String>,
    },
    /// A native source's `touches("path")` call.
    NativeTouches(String),
    /// A native source's `count_paths(field, "set"…)` call.
    NativeCountPaths {
        /// The `[path]` derived field, as written.
        field: String,
        /// The path sets to count in.
        sets: Vec<String>,
    },
}

/// The generated expression and the precomputed values it reads.
pub(crate) struct Generated {
    pub(crate) source: String,
    pub(crate) dyns: Vec<Dyn>,
}

/// Write `filter` as a Typst expression, or explain what the language refuses.
///
/// # Errors
/// A name, call or operator the language does not have, a structural error,
/// and every refusal the old walk raised from the tree alone.
#[cfg(test)]
pub(crate) fn generate(filter: &Filter, config: &Config) -> Result<Generated, FilterError> {
    generate_with_dyns(filter, config, Vec::new())
}

/// Generation starting the precomputed values at `dyns`: the values a native
/// view function already added to the query's parameter list.
///
/// # Errors
/// The same refusals as `generate`, and a native filter, which has no
/// generated source.
pub(crate) fn generate_with_dyns(
    filter: &Filter,
    config: &Config,
    dyns: Vec<Dyn>,
) -> Result<Generated, FilterError> {
    if filter.native().is_some() {
        return Err(FilterError::Invalid(
            "a native Typst query has no generated source".to_owned(),
        ));
    }
    let mut emitter = Emitter {
        config,
        dyns,
        depth: 0,
    };
    Emitter::validate_calls(&filter.calls())?;
    let source = match &filter.tree {
        Some(tree) => emitter.bool(tree, "task")?,
        None => "true".to_owned(),
    };
    Ok(Generated {
        source,
        dyns: emitter.dyns,
    })
}

/// Refuse every `old("field")` name the config does not know over `filter`
/// and the views it reaches. [`crate::filter::record::Query::answer`] calls
/// this only when the caller holds a draft. The walk checked the names only
/// after it had a draft. An `old()` outside an add hook reports that first,
/// whatever its field names.
///
/// # Errors
/// [`FilterError::UnknownField`], [`FilterError::UndeclaredXField`], an
/// estimate unit outside the declared list, or a collection `old()` cannot
/// read.
pub(crate) fn validate_old_fields(filter: &Filter, config: &Config) -> Result<(), FilterError> {
    let emitter = Emitter {
        config,
        dyns: Vec::new(),
        depth: 0,
    };
    let mut seen = std::collections::BTreeSet::new();
    if let Some(tree) = &filter.tree {
        emitter.validate_old_tree(tree, &mut seen)?;
    }
    Ok(())
}

/// The state one generation pass threads: the config, the values it computes
/// ahead of time, and the current `in_view` depth.
struct Emitter<'a> {
    pub(super) config: &'a Config,
    pub(super) dyns: Vec<Dyn>,
    depth: usize,
}

impl Emitter<'_> {
    fn bool(
        &mut self,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<String, FilterError> {
        let node = crate::filter::expr::unwrap_root(node);
        match node.operator() {
            Operator::RootNode => Err(incomplete()),
            Operator::And | Operator::Or => {
                let [left, right] = children(node)?;
                let call = if matches!(node.operator(), Operator::And) {
                    "__mt_and"
                } else {
                    "__mt_or"
                };
                Ok(format!(
                    "{call}({}, {})",
                    self.bool(left, current)?,
                    self.bool(right, current)?
                ))
            }
            Operator::Not => match node.children() {
                [child] => Ok(format!("__mt_not({})", self.bool(child, current)?)),
                _ => Err(incomplete()),
            },
            Operator::Eq
            | Operator::Neq
            | Operator::Lt
            | Operator::Gt
            | Operator::Leq
            | Operator::Geq => self.comparison(node, current),
            Operator::FunctionIdentifier { identifier } => self.call_bool(
                &crate::filter::expr::restore_name(identifier),
                node,
                current,
            ),
            Operator::VariableIdentifierRead { identifier } => {
                Self::bare_bool(&crate::filter::expr::restore_name(identifier))
            }
            Operator::Const {
                value: EvalValue::Boolean(flag),
            } => Ok(flag.to_string()),
            Operator::Const { .. } => Err(FilterError::Unsupported(format!(
                "{} on its own isn't a condition",
                describe(node)
            ))),
            other => Err(FilterError::Unsupported(format!(
                "{} isn't an operator the filter language has",
                crate::filter::expr::operator_symbol(other).map_or_else(
                    || "an operator the filter language doesn't have".to_owned(),
                    |symbol| format!("'{symbol}'")
                )
            ))),
        }
    }

    fn comparison(
        &mut self,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<String, FilterError> {
        let [lhs, rhs] = children(node)?;
        let op = comparison_symbol(node.operator()).ok_or_else(incomplete)?;
        crate::filter::predicates::refuse_derived_collection(lhs, self.config)?;
        crate::filter::predicates::refuse_derived_collection(rhs, self.config)?;
        if is_operand(rhs) {
            let left = self.operand(lhs, current)?;
            let right = self.operand(rhs, current)?;
            return Ok(format!(
                "__mt_cmp_values_named({}, {left}, {right}, {}, {})",
                quoted(op),
                quoted(&side_name(lhs)),
                quoted(&side_name(rhs))
            ));
        }
        let (literal, instant) = self.resolve_literal(rhs)?;
        let atom = if instant { None } else { self.field_atom(lhs) };
        let left = self.operand(lhs, current)?;
        Ok(format!(
            "__mt_cmp_lit_named({}, {left}, {}, {}, {})",
            quoted(op),
            literal,
            atom_literal(atom),
            quoted(&side_name(lhs))
        ))
    }

    fn operand(
        &mut self,
        node: &Node<DefaultNumericTypes>,
        current: &str,
    ) -> Result<String, FilterError> {
        let node = crate::filter::expr::unwrap_root(node);
        match node.operator() {
            Operator::VariableIdentifierRead { identifier } => {
                self.operand_field(&crate::filter::expr::restore_name(identifier), current)
            }
            Operator::FunctionIdentifier { identifier } => match identifier.as_str() {
                "old" => Self::old_value(node.children()),
                "date" => self.date_value(node.children(), current),
                "changed" => Ok(self.push_dyn(Dyn::Changed(node.clone()))),
                "count" => {
                    let args = call_args(node.children());
                    let [arg] = args.as_slice() else {
                        return Err(FilterError::call(
                            "count() takes one condition",
                            "count(status == \"wip\") <= 1",
                        ));
                    };
                    Ok(self.push_dyn(Dyn::Count(Node::clone(*arg))))
                }
                "len" => self.len_value(node.children(), current),
                "count_paths" => Ok(self.push_dyn(Dyn::CountPaths(node.clone()))),
                _ => Err(FilterError::Invalid(
                    extract_identifier(node).err().unwrap_or_default(),
                )),
            },
            _ => Err(FilterError::Invalid(
                extract_identifier(node).err().unwrap_or_default(),
            )),
        }
    }

    fn operand_field(&mut self, name: &str, current: &str) -> Result<String, FilterError> {
        if matches!(name, "estimate" | "derived") {
            return Err(FilterError::UnknownField(name.to_owned()));
        }
        if let Some(field) = collection::collection(name)
            && let Some(refusal) = field.text_refusal()
        {
            return Err(FilterError::call(
                format!("a comparison reads a scalar, and {refusal}"),
                "has_link(\"depends-on\")",
            ));
        }
        self.field(name, current)
    }

    fn field(&mut self, name: &str, current: &str) -> Result<String, FilterError> {
        match name {
            "status" | "status.name" => return Ok(format!("__mt_status_name({current})")),
            "status.date" => return Ok(format!("__mt_status_part({current}, \"date\")")),
            "status.note" => return Ok(format!("__mt_status_part({current}, \"note\")")),
            "status.index" => return Ok(format!("__mt_status_part({current}, \"index\")")),
            "estimate" => return Ok(format!("{current}.at(\"estimate\", default: none)")),
            _ => {}
        }
        if let Some(unit) = name.strip_prefix("estimate.") {
            self.check_unit(name, unit)?;
            return Ok(format!(
                "__mt_get({current}.at(\"estimate\", default: none), {})",
                quoted(unit)
            ));
        }
        if let Some(rest) = name.strip_prefix("derived.") {
            if fields::derived_type(self.config, name).is_none() {
                return Err(FilterError::UnknownField(name.to_owned()));
            }
            return Ok(format!(
                "__mt_path({current}.at(\"derived\", default: none), ({}))",
                key_list(rest)
            ));
        }
        if is_derived_bare(self.config, name) {
            return Ok(format!(
                "__mt_get({current}.at(\"derived\", default: none), {})",
                quoted(name)
            ));
        }
        if crate::model::dict_field::is_property(self.config, name) {
            return Ok(self.push_dyn(Dyn::DictField(name.to_owned())));
        }
        if fields::is_extra(name) {
            let (root, rest) = fields::split_path(name);
            if !self.config.tasks.declares(root) {
                return Err(FilterError::UndeclaredXField {
                    name: name.to_owned(),
                    root: root.to_owned(),
                });
            }
            let base = format!("{current}.at({}, default: none)", quoted(root));
            return Ok(match rest {
                None => base,
                Some(rest) => format!("__mt_path({base}, ({}))", key_list(rest)),
            });
        }
        if fields::get(name).is_some()
            || collection::collection(name).is_some()
            || matches!(name, "body" | "note")
        {
            return Ok(format!("{current}.at({}, default: none)", quoted(name)));
        }
        Err(FilterError::UnknownField(name.to_owned()))
    }

    fn check_unit(&self, name: &str, unit: &str) -> Result<(), FilterError> {
        check_unit(name, unit, self.config)
    }

    fn in_view(
        &mut self,
        args: &[&Node<DefaultNumericTypes>],
        current: &str,
    ) -> Result<String, FilterError> {
        let name = single_literal(args, "in_view")?;
        let spec = self
            .config
            .views
            .get(&name)
            .ok_or_else(|| FilterError::UnknownView(name.clone()))?;
        if self.depth >= MAX_VIEW_DEPTH {
            return Err(FilterError::Invalid(format!(
                "view '{name}' is nested too deep; check the views for a cycle"
            )));
        }
        let view = Filter::parse(&spec.filter)?;
        if view.native().is_some() {
            return Ok(format!(
                "{}()",
                crate::filter::native::view_function_name(self.config, &name)
            ));
        }
        Self::validate_calls(&view.calls())?;
        match &view.tree {
            None => Ok("true".to_owned()),
            Some(tree) => {
                self.depth += 1;
                let source = self.bool(tree, current);
                self.depth -= 1;
                source
            }
        }
    }

    /// Check every `old()` in `node` and in the views it names.
    fn validate_old_tree(
        &self,
        node: &Node<DefaultNumericTypes>,
        seen: &mut std::collections::BTreeSet<String>,
    ) -> Result<(), FilterError> {
        let node = crate::filter::expr::unwrap_root(node);
        if let Operator::FunctionIdentifier { identifier } = node.operator() {
            // `count(...)` evaluates its argument with the draft cleared, so an
            // `old()` inside it reports the hook-context error, never a name.
            if identifier == "count" {
                return Ok(());
            }
            let args = call_args(node.children());
            if identifier == "old"
                && let [arg] = args.as_slice()
                && let Ok(name) = extract_literal(arg)
            {
                self.validate_old_field(&name)?;
            }
            if identifier == "in_view"
                && let [arg] = args.as_slice()
                && let Ok(name) = extract_literal(arg)
                && seen.insert(name.clone())
                && let Some(spec) = self.config.views.get(&name)
            {
                let view = Filter::parse(&spec.filter)?;
                if let Some(tree) = &view.tree {
                    self.validate_old_tree(tree, seen)?;
                }
            }
        }
        for child in node.children() {
            self.validate_old_tree(child, seen)?;
        }
        Ok(())
    }

    /// Refuse a name `old()` cannot read before the query reads any task. The
    /// walk checked the same registry at evaluation time. A typo must not
    /// quietly read `none`.
    fn validate_old_field(&self, name: &str) -> Result<(), FilterError> {
        if let Some(refusal) =
            collection::collection(name).and_then(collection::Collection::text_refusal)
        {
            return Err(FilterError::Invalid(refusal));
        }
        if name == "estimate" {
            return Err(FilterError::UnknownField(name.to_owned()));
        }
        if let Some(unit) = name.strip_prefix("estimate.") {
            return self.check_unit(name, unit);
        }
        if fields::is_extra(name) {
            let root = fields::root_of(name);
            if !self.config.tasks.declares(root) {
                return Err(FilterError::UndeclaredXField {
                    name: name.to_owned(),
                    root: root.to_owned(),
                });
            }
            return Ok(());
        }
        if fields::get(name).is_some() || matches!(name, "body" | "note" | "tags") {
            return Ok(());
        }
        Err(FilterError::UnknownField(name.to_owned()))
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
