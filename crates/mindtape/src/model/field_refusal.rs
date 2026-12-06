//! The refusal a field's rules give, in `mt`'s voice.
//!
//! The compiled validator reports a keyword, the pointer into the value
//! and the values an `enum` allows. This module turns that into the sentence a
//! reader sees: the value it refused, the path to the leaf, and the nearest
//! allowed value. [`Descriptor::breaches`] decides whether a value breaches at
//! all, and [`mod@crate::validate`] joins the leaf onto the field's name.

use serde_json::Value;
use typst_harvest::HVal;

use crate::config::field_literal::FieldLiteral;
use crate::config::schema_validator::Refusal;
use crate::config::value_type::Shape;
use crate::model::Task;
use crate::model::field_descriptor::{Breach, Cardinality, Descriptor, canonical_text, rendered};
use crate::problem::Problem;
use crate::suggest::Unknown;

/// The values `options` names, rendered by `shape`, so a number, a bool and a
/// date meet their own literals.
fn leaf_options(shape: &Shape, options: &[Value]) -> Vec<String> {
    options
        .iter()
        .filter_map(|option| serde_json::from_value::<FieldLiteral>(option.clone()).ok())
        .filter_map(|literal| canonical_text(shape, &literal))
        .collect()
}

impl Descriptor<'_> {
    /// The refusal the validator gives, in `mt`'s voice. An `enum` miss quotes
    /// the value, a `type` miss states the type the field declares, and every
    /// other keyword quotes the schema of the leaf it refused.
    pub(super) fn render_refusal(&self, task: &Task, value: &HVal, refusal: &Refusal) -> Problem {
        match refusal.keyword.as_str() {
            "enum" => self.offending(value, &refusal.pointer).map_or_else(
                || self.constraint_problem(value, &refusal.pointer),
                |(shape, text)| self.refusal(task, &text, &leaf_options(shape, &refusal.options)),
            ),
            "type" => self.type_refusal(value).problem,
            _ => self.constraint_problem(value, &refusal.pointer),
        }
    }

    /// The refusal of one config literal, in `mt`'s voice: the key it sits
    /// under, the leaf the keyword refused, and the bound it missed. No task:
    /// the check runs before any task reads the example.
    pub(crate) fn render_literal_refusal(
        &self,
        key: &str,
        value: &HVal,
        refusal: &Refusal,
    ) -> Problem {
        let (node, shape, leaf) =
            self.leaf(value, &refusal.pointer)
                .unwrap_or((value, self.ty.as_ref(), String::new()));
        let at = at_leaf(key, (!leaf.is_empty()).then_some(leaf.as_str()));
        Problem::new(format!("{at}: {}", literal_sentence(node, shape, refusal)))
    }

    /// The refusal of one `default` or `examples` entry, or `None` when the
    /// field's rules hold it. The same rules a task's value meets: the allowed
    /// values compare canonically, and the validator reads every other
    /// keyword. A config built in memory carries no validator, and the caller
    /// reads the type alone.
    pub(crate) fn literal_refusal(&self, key: &str, literal: &FieldLiteral) -> Option<Problem> {
        if let Some((leaf, problem)) = self.literal_allowed_refusal(literal) {
            let leaf = (!leaf.is_empty()).then_some(leaf.as_str());
            return Some(problem.under(&at_leaf(key, leaf)));
        }
        let validator = self.validator?;
        let value = literal_hval(self.ty.as_ref(), literal);
        let json = serde_json::to_value(&value).ok()?;
        let refusal = validator.refusal(&json, |refusal| self.allowed_answers(refusal))?;
        Some(self.render_literal_refusal(key, &value, &refusal))
    }

    /// The refusal of one config literal outside the field's allowed values,
    /// with the leaf the entry sits at. `None` when the field declares none, or
    /// when every value it holds passes.
    fn literal_allowed_refusal(&self, literal: &FieldLiteral) -> Option<(String, Problem)> {
        if self.allowed.is_empty() {
            return None;
        }
        let entries: Vec<(String, &FieldLiteral)> = match literal {
            FieldLiteral::List(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (format!("[{index}]"), item))
                .collect(),
            literal => vec![(String::new(), literal)],
        };
        entries.into_iter().find_map(|(leaf, entry)| {
            let text = canonical_text(self.ty.as_ref(), entry)?;
            (!self.allows(&text)).then(|| (leaf, self.allowed_problem(&text, "", self.hinted())))
        })
    }

    /// The text of the value at `pointer` and the shape that holds it, or
    /// `None` when the shape has no text for it, as a record's own `enum`.
    fn offending<'s>(&'s self, value: &'s HVal, pointer: &str) -> Option<(&'s Shape, String)> {
        let (node, shape, _) = self.leaf(value, pointer)?;
        rendered(shape, node).map(|text| (shape, text))
    }

    /// The dotted path a message spells for the leaf `pointer` names:
    /// `product.effect`, or `tags[1]` for a list entry. `None` when the
    /// pointer is empty or the shape has no such leaf.
    pub(super) fn leaf_path(&self, value: &HVal, pointer: &str) -> Option<String> {
        self.leaf(value, pointer)
            .map(|(_, _, path)| path)
            .filter(|path| !path.is_empty())
    }

    /// The value `pointer` names, the shape that holds it, and the dotted path
    /// a message spells for it. `None` when the shape has no such leaf.
    fn leaf<'s>(&'s self, value: &'s HVal, pointer: &str) -> Option<(&'s HVal, &'s Shape, String)> {
        let mut shape = self.ty.as_ref();
        let mut node = value;
        let mut path = String::new();
        for segment in pointer.split('/').filter(|segment| !segment.is_empty()) {
            node = node
                .get(segment)
                .or_else(|| node.as_array()?.get(segment.parse::<usize>().ok()?))?;
            if let Some(inner) = shape.field(segment) {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(segment);
                shape = inner;
            } else {
                shape = shape.entry_type()?;
                path.push('[');
                path.push_str(segment);
                path.push(']');
            }
        }
        Some((node, shape, path))
    }

    /// The refusal of a value outside the constraints its `type` spells, with
    /// the key that declares them. A refusal that points at a leaf quotes the
    /// leaf's own value and schema. The message stays about the leaf.
    fn constraint_problem(&self, value: &HVal, pointer: &str) -> Problem {
        let (node, shape) = self
            .leaf(value, pointer)
            .map_or((value, self.ty.as_ref()), |(node, shape, _)| (node, shape));
        Problem::new(format!(
            "{} is outside `type = {}`",
            node.to_typst(),
            shape.describe()
        ))
        .hint(format!("{} declares it", self.path))
    }

    /// The refusal of a value the field's type does not accept, with where the
    /// type comes from. `tags` has no `type` key to name.
    ///
    /// A record the project closes reports the key it doesn't declare rather
    /// than the value.
    pub(super) fn type_refusal(&self, value: &HVal) -> Breach {
        if let Some(key) = self.undeclared_key(value) {
            return Breach {
                problem: Problem::new("a record does not declare this key").hint(self.type_hint()),
                leaf: Some(key),
            };
        }
        self.type_problem(self.ty.as_ref(), value).into()
    }

    /// The refusal of a value the shape rejects. A value of the right kind with
    /// a leaf of the wrong type reports that leaf, which is the leaf the
    /// validator names. Every other value reports the type the field declares.
    ///
    /// The validator answers only for the leaf, and a config built in memory
    /// carries none.
    pub(super) fn shape_refusal(&self, value: &HVal) -> Breach {
        self.leaf_type_refusal(value)
            .unwrap_or_else(|| self.type_refusal(value))
    }

    /// The refusal of the leaf the validator reports inside a value the shape
    /// rejects, or `None` when the validator doesn't report a leaf.
    ///
    /// A `type` refusal at the value itself doesn't report a leaf, and the
    /// value then reads as the type the field declares. A `required` or an
    /// `additionalProperties` refusal sits at the value too, and the record
    /// around it is what the reader needs to see.
    fn leaf_type_refusal(&self, value: &HVal) -> Option<Breach> {
        let validator = self.validator?;
        let json = serde_json::to_value(value).ok()?;
        let refusal = validator.refusal(&json, |refusal| {
            refusal.keyword != "type" || refusal.pointer.is_empty()
        })?;
        let (node, shape, path) = self.leaf(value, &refusal.pointer)?;
        if path.is_empty() {
            return None;
        }
        Some(Breach {
            problem: self.type_problem(shape, node),
            leaf: Some(path),
        })
    }

    /// The refusal of `value` as `shape` names it: `takes a string, got 1`.
    fn type_problem(&self, shape: &Shape, value: &HVal) -> Problem {
        let problem = Problem::new(format!("takes {}, got {}", shape.named(), value.to_typst()));
        if self.path.starts_with("[tasks.fields.") {
            problem.hint(self.type_hint())
        } else {
            problem
        }
    }

    /// The first key `value` carries that the field's closed record does not
    /// declare, when the record holds the value without it. A value the record
    /// refuses for another reason keeps the type refusal.
    fn undeclared_key(&self, value: &HVal) -> Option<String> {
        let HVal::Dict(entries) = value else {
            return None;
        };
        let Shape::Record(record, _) = self.ty.resolved() else {
            return None;
        };
        if record.allows_undeclared() {
            return None;
        }
        let key = entries
            .keys()
            .find(|name| !record.properties().contains_key(*name))?;
        let mut rest = entries.clone();
        rest.retain(|name, _| record.properties().contains_key(name));
        self.ty.accepts(&HVal::Dict(rest)).then_some(key.clone())
    }

    /// Where the type comes from: the key the project wrote, or the default it
    /// left in place.
    fn type_hint(&self) -> String {
        if self.ty_declared {
            format!("{} declares `type = {}`", self.path, self.ty.describe())
        } else {
            format!(
                "{} declares no `type`, so it defaults to {}",
                self.path,
                self.ty.describe()
            )
        }
    }

    /// The allowed values a refusal offers as the nearest entry: the field's
    /// own set when it asks for a hint, and nothing otherwise.
    pub(super) fn hinted(&self) -> &[String] {
        if self.hint { &self.allowed } else { &[] }
    }

    /// The refusal of one value outside the allowed values, with the nearest
    /// entry among `among` when there is one to offer.
    pub(super) fn refusal(&self, task: &Task, text: &str, among: &[String]) -> Problem {
        let derived =
            if self.cardinality == Cardinality::Many && !task.tags.iter().any(|tag| tag == text) {
                " derived from folder"
            } else {
                ""
            };
        self.allowed_problem(text, derived, among)
    }

    /// The refusal of one value outside the allowed values. `derived` marks a
    /// tag the folder named rather than the file, and `among` offers the
    /// nearest entry when there is one.
    fn allowed_problem(&self, text: &str, derived: &str, among: &[String]) -> Problem {
        let problem = Problem::new(format!("`{text}`{derived} is not an allowed {}", self.noun));
        if among.is_empty() {
            problem
        } else {
            problem.with(Unknown::among(text, among.iter().map(String::as_str)))
        }
    }
}

/// The sentence a config literal's refusal spells: the value, the keyword it
/// misses and the bound it misses it by. A `type` miss states the shape, and
/// every other keyword quotes the schema of the leaf it refused.
fn literal_sentence(node: &HVal, shape: &Shape, refusal: &Refusal) -> String {
    let value = node.to_typst();
    let phrase = match refusal.keyword.as_str() {
        "maximum" => "is not at most",
        "minimum" => "is not at least",
        "exclusiveMaximum" => "is not less than",
        "exclusiveMinimum" => "is not more than",
        "pattern" => "does not match",
        "required" => "is missing",
        "type" => return format!("{value} is not {}", shape.named()),
        _ => return format!("{value} is outside `type = {}`", shape.describe()),
    };
    let bound = refusal
        .detail
        .as_ref()
        .map_or_else(|| shape.describe(), spelled);
    format!("{value} {phrase} {bound}")
}

/// A JSON value as the config spells it: a string quoted, a number and a bool
/// bare.
fn spelled(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        other => other.to_string(),
    }
}

/// The value a config literal holds, read through the field's type: a string
/// entry parses through the type, and any other literal is the value it
/// spells. A list field's scalar entry is the one-element list it fills.
fn literal_hval(ty: &Shape, literal: &FieldLiteral) -> HVal {
    let value = match literal {
        FieldLiteral::Str(text) => ty
            .entry_type()
            .and_then(|entry| entry.parse_text(text))
            .unwrap_or_else(|| literal.to_hval()),
        literal => literal.to_hval(),
    };
    if ty.is_list() && !matches!(literal, FieldLiteral::List(_)) {
        HVal::Array(vec![value])
    } else {
        value
    }
}

/// `name` with the leaf a problem names appended: `x-goals.product.effect`,
/// or `x-tags[1]` for a list entry. `name` alone when the problem is about the
/// whole value.
pub(crate) fn at_leaf(name: &str, leaf: Option<&str>) -> String {
    match leaf {
        Some(leaf) if leaf.starts_with('[') => format!("{name}{leaf}"),
        Some(leaf) => format!("{name}.{leaf}"),
        None => name.to_owned(),
    }
}
