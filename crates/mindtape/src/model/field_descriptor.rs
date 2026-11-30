//! One descriptor per described field: `[tasks.fields.<name>]`,
//! `[tasks.assignee]` and `[tasks.tags]` each declare allowed values, a
//! requirement and a `values-when` exemption, and validation, the `mt add`
//! slot splice and choice inheritance all read the [`Descriptor`] built here.
//! A task's value comes through [`crate::model::fields::held`].

use std::borrow::Cow;

use typst_harvest::HVal;

use crate::config::field_literal::FieldLiteral;
use crate::config::schema_validator::{Refusal, SchemaValidator};
use crate::config::tasks::FieldExample;
use crate::config::value_type::{Atom, Atoms, Shape};
use crate::config::{Config, Requirement, RequirementRule};
use crate::emit::format::typ_array;
use crate::filter::Filter;
use crate::model::Task;
use crate::model::fields::{FieldValue, from_extra};
use crate::model::numeric::format_num;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// How many values a described field takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    /// One string.
    One,
    /// A non-empty list of distinct strings, each allowed.
    Multiple,
    /// A list that may be empty or repeat an entry, with each entry allowed.
    Many,
}

impl Cardinality {
    /// Whether the field holds a list.
    #[must_use]
    pub fn is_list(self) -> bool {
        self != Self::One
    }
}

/// One field's rules, whichever config table declared them: `[tasks.fields]`,
/// `[tasks.assignee]` or `[tasks.tags]`. Validation, the `mt add` slot splice
/// and choice inheritance all read it. A field's allowed values, default,
/// requirement and exemption then live in one place.
#[derive(Debug, Clone)]
pub struct Descriptor<'a> {
    /// The field's name: `kind`, `assignee`, `tags` or an `x-<ns>` name.
    pub name: Cow<'a, str>,
    /// The config table that declares it, as the fill note names it.
    pub path: String,
    /// What the field holds, in the type expression its config spells.
    pub ty: Cow<'a, Shape>,
    /// The compiled validator behind `ty`, when the config came from disk.
    /// `None` for a config built in memory, where the shape check runs alone.
    pub(crate) validator: Option<&'a SchemaValidator>,
    /// Whether the config wrote the field's `type` key. `assignee` and `tags`
    /// have no such key, so they read as declared.
    pub ty_declared: bool,
    /// Allowed values, normalized to the text a held value renders as. Empty
    /// accepts any value. A list field's `enum` sits inside `items`, and the
    /// entry type carries it.
    pub allowed: Cow<'a, [String]>,
    /// The field's `required` rule, compiled.
    pub must: RequirementRule,
    /// The `required` rule as written.
    pub required: &'a Requirement,
    /// What `mt add` fills in for a required field nobody set, as the literal
    /// the config wrote. [`literal_of`] renders it as the Typst source `ty`
    /// spells.
    pub default: Option<FieldLiteral>,
    /// The tasks held to `allowed`, `None` for every task.
    pub when: Option<Filter>,
    /// How many values the field takes.
    pub cardinality: Cardinality,
    /// The word a message uses for an allowed value.
    pub noun: &'a str,
    /// Whether a rejection message specifies the nearest allowed value.
    pub hint: bool,
    /// The variable a slot for the field reads first.
    pub env: Option<&'static str>,
    /// The configured example, as the Typst source a slot shows.
    pub example: Option<String>,
}

/// `TAGS_VALUES_WHEN` is the filter default for `[tasks.tags]`. A closed task
/// keeps a tag dropped from `allowed`. Retiring a tag is then one edit rather
/// than a rewrite of every closed task that carried it.
const TAGS_VALUES_WHEN: &str = "!terminal";

/// `text` as the Typst literal `ty` spells: a string quoted, a number bare, a
/// bool bare, a date as `on(y, m, d)`, and a list as an array of its entries.
/// Text the type cannot read stays quoted. A message then still shows what the
/// project wrote.
fn literal(ty: &Shape, text: &str) -> String {
    let Some(entry) = ty.entry_type() else {
        return format!("{text:?}");
    };
    match entry.parse_text(text) {
        Some(HVal::Str(text)) => format!("{text:?}"),
        Some(HVal::Int(num)) => num.to_string(),
        Some(HVal::Float(num)) => format_num(num),
        Some(HVal::Bool(flag)) => flag.to_string(),
        Some(HVal::Date(text)) => date_literal(&text),
        _ => format!("{text:?}"),
    }
}

/// A config literal as the Typst source `ty` spells. A string entry reads as
/// the type first, so `"3"` on a `number` field renders `3`. Any other literal
/// is already the value it denotes.
#[must_use]
pub(crate) fn literal_of(ty: &Shape, entry: &FieldLiteral) -> String {
    match entry {
        FieldLiteral::Str(text) => literal(ty, text),
        FieldLiteral::Int(num) => num.to_string(),
        FieldLiteral::Float(num) => format_num(*num),
        FieldLiteral::Bool(flag) => flag.to_string(),
    }
}

/// The one normalization of an `enum`, `default` or `example` entry: the text
/// the field's own type renders it as, or `None` when the type cannot hold it.
///
/// A list descends to its element type, and a list field's entries meet the
/// element rather than the list. A string entry parses as the type, so `"3.0"`
/// on a `number` field reads `3` and `"2026-1-1"` on a `date` field reads
/// `2026-01-01`. Any other literal is the value it denotes. The render is
/// [`from_extra`]'s, so an allowed value and a held value compare as one text.
#[must_use]
pub fn canonical_text(ty: &Shape, literal: &FieldLiteral) -> Option<String> {
    let value = match literal {
        FieldLiteral::Str(text) => ty.entry_type()?.parse_text(text)?,
        literal => literal.to_hval(),
    };
    rendered(ty, &value)
}

/// A held value as the text `allowed` compares, or `None` when the type does
/// not hold it. The render [`canonical_text`] shares, so a config entry and a
/// task's value can never disagree on what a value reads as. A list descends to
/// its element type, so one entry of a list field reads like a scalar.
fn rendered(ty: &Shape, value: &HVal) -> Option<String> {
    match from_extra(value, ty.entry_type()) {
        Some(FieldValue::Str(text)) => Some(text),
        Some(FieldValue::Num(num)) => Some(format_num(num)),
        Some(FieldValue::List(_) | FieldValue::Record | FieldValue::Missing) | None => None,
    }
}

/// A `YYYY-MM-DD` date as the prelude's `on(y, m, d)` call.
fn date_literal(text: &str) -> String {
    crate::date::parse_ymd(text).map_or_else(
        || format!("{text:?}"),
        |(year, month, day)| format!("on({year}, {month}, {day})"),
    )
}

/// A `[tasks.fields.<name>] example` as the Typst source a slot shows.
fn example_source(ty: &Shape, example: &FieldExample) -> String {
    match example {
        FieldExample::One(literal) => literal_of(ty, literal),
        FieldExample::Many(items) => typ_array(
            &items
                .iter()
                .map(|item| literal_of(ty, item))
                .collect::<Vec<_>>(),
        ),
    }
}

/// The environment variable an assignee slot reads: the actor running the CLI.
const PRINCIPAL_ENV: &str = "MINDTAPE_PRINCIPAL";

/// Every described field of `config`: each `[tasks.fields]` entry, then
/// `assignee`, then `tags`.
#[must_use]
pub fn descriptors(config: &Config) -> Vec<Descriptor<'_>> {
    let tasks = &config.tasks;
    let when = |source: Option<&str>| source.and_then(|source| Filter::parse(source).ok());
    let mut out: Vec<Descriptor<'_>> = tasks
        .fields
        .iter()
        .map(|(name, field)| field_descriptor(name, field, &when, config.field_validator(name)))
        .collect();
    let assignee = &tasks.assignee;
    out.push(Descriptor {
        name: Cow::Borrowed("assignee"),
        path: "[tasks.assignee]".to_owned(),
        ty: Cow::Owned(Shape::atom(Atom::String)),
        validator: None,
        ty_declared: true,
        allowed: Cow::Borrowed(assignee.allowed.as_slice()),
        must: RequirementRule::compile(&assignee.required),
        required: &assignee.required,
        default: None,
        when: when(assignee.values_when.as_deref()),
        cardinality: Cardinality::One,
        noun: "assignee",
        hint: false,
        env: Some(PRINCIPAL_ENV),
        example: assignee.example.as_ref().map(|text| format!("{text:?}")),
    });
    out.push(Descriptor {
        name: Cow::Borrowed("tags"),
        path: "[tasks.tags]".to_owned(),
        ty: Cow::Owned(Shape::list(Shape::atom(Atom::String))),
        validator: None,
        ty_declared: true,
        allowed: Cow::Borrowed(tasks.tags.allowed.as_slice()),
        must: RequirementRule::Fixed(false),
        required: &Requirement::No,
        default: None,
        when: when(Some(
            tasks
                .tags
                .values_when
                .as_deref()
                .unwrap_or(TAGS_VALUES_WHEN),
        )),
        cardinality: Cardinality::Many,
        noun: "tag",
        hint: true,
        env: None,
        example: None,
    });
    out
}

/// One `[tasks.fields.<name>]` entry as a [`Descriptor`].
fn field_descriptor<'a>(
    name: &'a str,
    field: &'a crate::config::tasks::FieldConfig,
    when: &impl Fn(Option<&str>) -> Option<Filter>,
    validator: Option<&'a SchemaValidator>,
) -> Descriptor<'a> {
    let ty = field.ty.ty();
    let listed = ty.entry_type().unwrap_or(ty).constraints().enum_literals();
    Descriptor {
        name: Cow::Borrowed(name),
        path: format!("[tasks.fields.{name}]"),
        ty: Cow::Borrowed(ty),
        validator,
        ty_declared: field.ty.is_declared(),
        allowed: Cow::Owned(
            listed
                .iter()
                .filter_map(|value| canonical_text(ty, value))
                .collect(),
        ),
        must: RequirementRule::compile(&field.required),
        required: &field.required,
        default: field.default.clone(),
        when: when(field.values_when.as_deref()),
        cardinality: if matches!(ty, Shape::List(..)) {
            Cardinality::Multiple
        } else {
            Cardinality::One
        },
        noun: &field.noun,
        hint: !listed.is_empty(),
        env: None,
        example: field
            .example
            .as_ref()
            .map(|example| example_source(ty, example)),
    }
}

/// The type as a message names it: `a number`, `an int`, `a list of strings`,
/// `a record`. One phrasing for the type refusal and for an `enum` entry the
/// type cannot read.
#[must_use]
pub(crate) fn named(ty: &Shape) -> String {
    match ty {
        Shape::Atom(atoms, _) => atoms.named(),
        Shape::List(inner, _) => inner.atoms().and_then(Atoms::single).map_or_else(
            || format!("a list of {}", inner.describe()),
            |atom| format!("a list of {}s", atom.as_str()),
        ),
        Shape::Record(..) => "a record".to_owned(),
    }
}

impl Descriptor<'_> {
    /// Whether the allowed values apply to `task`.
    #[must_use]
    pub fn holds(&self, task: &Task, config: &Config) -> bool {
        self.when
            .as_ref()
            .is_none_or(|filter| filter.matches(task, config).unwrap_or(true))
    }

    /// Whether `value` is one of the allowed values. Always, when the field
    /// declares none.
    #[must_use]
    pub fn allows(&self, value: &str) -> bool {
        self.allowed.is_empty() || self.allowed.iter().any(|allowed| allowed == value)
    }

    /// The messages for one held value. The type check comes first and states
    /// the type the field declares. The allowed values come next, compared
    /// canonically so a number, a bool and a date meet their own literals. In a
    /// list they cover an empty list, a repeated entry and an entry outside it.
    #[must_use]
    pub fn breaches(&self, task: &Task, value: &HVal) -> Vec<Problem> {
        if value.is_null() {
            return Vec::new();
        }
        if !self.ty.accepts(value) {
            return vec![self.type_refusal(value)];
        }
        let mut out = self.allowed_breaches(task, value);
        if out.is_empty()
            && let Some(problem) = self.constraint_refusal(task, value)
        {
            out.push(problem);
        }
        out
    }

    /// The messages the allowed values alone decide: an entry outside the set,
    /// an empty list, a repeated entry. Empty when the field declares none.
    ///
    /// It compares canonically, so `"2026-1-1"` and `"2026-01-01"` are one
    /// date, and `3` and `3.0` are one number.
    fn allowed_breaches(&self, task: &Task, value: &HVal) -> Vec<Problem> {
        if self.allowed.is_empty() {
            return Vec::new();
        }
        match value {
            HVal::Array(items) => self.list_breaches(items, task),
            scalar => self.scalar_breaches(task, scalar),
        }
    }

    /// The refusal of a value the shape accepts and the schema's constraints do
    /// not, or `None` when the value meets them.
    ///
    /// The shape check runs first and stays: JSON Schema leaves a record open,
    /// and this project closes it, so the validator alone would let an
    /// undeclared key through. A config built in memory carries no compiled
    /// validator, and the allowed values then answer alone. A float with no
    /// JSON spelling, such as `nan`, has no constraints to meet either.
    ///
    /// The allowed set owns `enum` wherever it answers, and the validator skips
    /// that refusal: it compares the JSON spelling, and would refuse a value the
    /// canonical comparison accepts. A `const` arrives as the one-element `enum`
    /// it means, and one keyword covers both.
    fn constraint_refusal(&self, task: &Task, value: &HVal) -> Option<Problem> {
        let validator = self.validator?;
        let json = serde_json::to_value(value).ok()?;
        let refusal = validator.refusal(&json, |refusal| self.allowed_answers(refusal))?;
        Some(self.render_refusal(task, value, &refusal))
    }

    /// Whether the allowed set answers for the value `refusal` names. A scalar
    /// answers for the value itself, and a list for one entry, which is where
    /// `items.enum` sits. An `enum` beside `items` constrains the whole array,
    /// and the validator alone reads it.
    fn allowed_answers(&self, refusal: &Refusal) -> bool {
        if self.allowed.is_empty() || refusal.keyword != "enum" {
            return false;
        }
        match self.ty.as_ref() {
            Shape::List(..) => !refusal.pointer.is_empty(),
            _ => refusal.pointer.is_empty(),
        }
    }

    /// The refusal the validator gives, in `mt`'s voice. An `enum` miss quotes
    /// the value, a `type` miss states the type the field declares, and every
    /// other keyword quotes the schema.
    fn render_refusal(&self, task: &Task, value: &HVal, refusal: &Refusal) -> Problem {
        match refusal.keyword.as_str() {
            "enum" => self.offending(value, &refusal.pointer).map_or_else(
                || self.constraint_problem(value),
                |text| self.refusal(task, &text),
            ),
            "type" => self.type_refusal(value),
            _ => self.constraint_problem(value),
        }
    }

    /// The text of the value at `pointer`, rendered by the shape that holds it,
    /// or `None` when the shape has no text for it, as a record's own `enum`.
    fn offending(&self, value: &HVal, pointer: &str) -> Option<String> {
        let mut shape = self.ty.as_ref();
        let mut node = value;
        for segment in pointer.split('/').filter(|segment| !segment.is_empty()) {
            node = node
                .get(segment)
                .or_else(|| node.as_array()?.get(segment.parse::<usize>().ok()?))?;
            shape = shape.field(segment).or_else(|| shape.entry_type())?;
        }
        rendered(shape, node)
    }

    /// The refusal of a value outside the constraints its `type` spells, with
    /// the key that declares them. Only a `[tasks.fields]` descriptor has one.
    fn constraint_problem(&self, value: &HVal) -> Problem {
        Problem::new(format!(
            "{} is outside `type = {}`",
            value.to_typst(),
            self.ty.describe()
        ))
        .hint(format!("{} declares it", self.path))
    }

    /// The refusal of one scalar outside the allowed values, if it is outside
    /// them. The type check already passed, and the value renders.
    fn scalar_breaches(&self, task: &Task, value: &HVal) -> Vec<Problem> {
        match rendered(&self.ty, value) {
            Some(text) if !self.allows(&text) => vec![self.refusal(task, &text)],
            _ => Vec::new(),
        }
    }

    /// The refusal of a value the field's type does not accept, with where the
    /// type comes from. `assignee` and `tags` have no `type` key to name.
    fn type_refusal(&self, value: &HVal) -> Problem {
        let problem = Problem::new(format!("takes {}, got {}", self.wanted(), value.to_typst()));
        if self.path.starts_with("[tasks.fields.") {
            problem.hint(self.type_hint())
        } else {
            problem
        }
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

    /// The type as a message names it: `a number`, `an int`, `a list of
    /// strings`.
    fn wanted(&self) -> String {
        named(&self.ty)
    }

    fn refusal(&self, task: &Task, text: &str) -> Problem {
        let derived =
            if self.cardinality == Cardinality::Many && !task.tags.iter().any(|tag| tag == text) {
                " derived from folder"
            } else {
                ""
            };
        let problem = Problem::new(format!("`{text}`{derived} is not an allowed {}", self.noun));
        if self.hint {
            problem.with(Unknown::among(
                text,
                self.allowed.iter().map(String::as_str),
            ))
        } else {
            problem
        }
    }

    /// The messages for one held list. Every entry compares canonically, so
    /// `(3, 3.0)` on a `number` list is one entry twice. A `["number"]` list
    /// reports its own type rather than a list of strings.
    fn list_breaches(&self, items: &[HVal], task: &Task) -> Vec<Problem> {
        if items.is_empty() {
            return match self.cardinality {
                Cardinality::Many => Vec::new(),
                _ => vec!["an empty list names no allowed value".into()],
            };
        }
        let mut out = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for text in items.iter().filter_map(|item| rendered(&self.ty, item)) {
            if !self.allows(&text) {
                out.push(self.refusal(task, &text));
            } else if self.cardinality != Cardinality::Many && seen.contains(&text) {
                out.push(format!("`{text}` is listed twice").into());
            } else {
                seen.push(text);
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "field_descriptor_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "field_descriptor_corpus_tests.rs"]
mod corpus_tests;

#[cfg(test)]
#[path = "field_descriptor_validator_tests.rs"]
mod validator_tests;
