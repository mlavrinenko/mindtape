//! One descriptor per described field: `[tasks.fields.<name>]`,
//! `[tasks.assignee]` and `[tasks.tags]` each declare allowed values, a
//! requirement and a `values-when` exemption, and validation, the `mt add`
//! slot splice and choice inheritance all read the [`Descriptor`] built here.
//! A task's value comes through [`crate::model::fields::held`].

use std::borrow::Cow;

use typst_harvest::HVal;

use crate::config::tasks::FieldExample;
use crate::config::value_type::{ValueAtom, ValueType};
use crate::config::{Config, Requirement, RequirementRule};
use crate::filter::Filter;
use crate::model::Task;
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
    pub ty: Cow<'a, ValueType>,
    /// Whether the config wrote the field's `type` key. `assignee` and `tags`
    /// have no such key, so they read as declared.
    pub ty_declared: bool,
    /// Allowed values. Empty accepts any value.
    pub allowed: &'a [String],
    /// The field's `required` rule, compiled.
    pub must: RequirementRule,
    /// The `required` rule as written.
    pub required: &'a Requirement,
    /// What `mt add` fills in for a required field nobody set, as the Typst
    /// literal `ty` spells.
    pub default: Option<String>,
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
fn literal(ty: &ValueType, text: &str) -> String {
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

/// The type as a config spells it, quoted: `"number"`, `["string"]`, or
/// `{ x = "number" }`.
fn spelled(ty: &ValueType) -> String {
    match ty {
        ValueType::Atom(atom) => format!("{:?}", atom.as_str()),
        ValueType::List(inner) => format!("[{}]", spelled(inner)),
        ValueType::Record(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|(name, ty)| format!("{name} = {}", spelled(ty)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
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
fn example_source(ty: &ValueType, example: &FieldExample) -> String {
    match example {
        FieldExample::One(text) => literal(ty, text),
        FieldExample::Many(items) => {
            let inner: String = items
                .iter()
                .map(|item| format!("{}, ", literal(ty, item)))
                .collect();
            format!("({inner})")
        }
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
        .map(|(name, field)| field_descriptor(name, field, &when))
        .collect();
    let assignee = &tasks.assignee;
    out.push(Descriptor {
        name: Cow::Borrowed("assignee"),
        path: "[tasks.assignee]".to_owned(),
        ty: Cow::Owned(ValueType::Atom(ValueAtom::String)),
        ty_declared: true,
        allowed: &assignee.allowed,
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
        ty: Cow::Owned(ValueType::List(Box::new(ValueType::Atom(
            ValueAtom::String,
        )))),
        ty_declared: true,
        allowed: &tasks.tags.allowed,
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
) -> Descriptor<'a> {
    Descriptor {
        name: Cow::Borrowed(name),
        path: format!("[tasks.fields.{name}]"),
        ty: Cow::Borrowed(field.ty.ty()),
        ty_declared: field.ty.is_declared(),
        allowed: &field.values,
        must: RequirementRule::compile(&field.required),
        required: &field.required,
        default: field
            .default
            .as_deref()
            .map(|text| literal(field.ty.ty(), text)),
        when: when(field.values_when.as_deref()),
        cardinality: if matches!(field.ty.ty(), ValueType::List(_)) {
            Cardinality::Multiple
        } else {
            Cardinality::One
        },
        noun: &field.noun,
        hint: !field.values.is_empty(),
        env: None,
        example: field
            .example
            .as_ref()
            .map(|example| example_source(field.ty.ty(), example)),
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

    /// The messages for one held value. The type check comes first and names
    /// the type the field declares. The allowed values come next, and in a list
    /// an empty list, a repeated entry or a non-string entry. A field without
    /// allowed values takes any value of its type.
    #[must_use]
    pub fn breaches(&self, task: &Task, value: &HVal) -> Vec<Problem> {
        if value.is_null() {
            return Vec::new();
        }
        if !self.ty.accepts(value) {
            return vec![self.type_refusal(value)];
        }
        let refused = |text: &str| self.refusal(task, text);
        match value {
            HVal::Array(items) => self.list_breaches(items, refused),
            HVal::Str(text) if !self.allows(text) => vec![refused(text)],
            _ => Vec::new(),
        }
    }

    /// The refusal of a value the field's type does not accept, with where the
    /// type comes from. Only a `[tasks.fields]` descriptor has a `type` key, so
    /// `assignee` and `tags` name the type alone.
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
            format!("{} declares `type = {}`", self.path, spelled(&self.ty))
        } else {
            format!(
                "{} declares no `type`, so it defaults to {}",
                self.path,
                spelled(&self.ty)
            )
        }
    }

    /// The type as a message names it: `a number`, `an int`, `a list of
    /// strings`.
    fn wanted(&self) -> String {
        match self.ty.as_ref() {
            ValueType::Atom(atom) => {
                let name = atom.as_str();
                let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                format!("{article} {name}")
            }
            ValueType::List(inner) => format!("a list of {}s", inner.describe()),
            ValueType::Record(_) => "a record".to_owned(),
        }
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

    fn list_breaches(&self, items: &[HVal], refused: impl Fn(&str) -> Problem) -> Vec<Problem> {
        const SHAPE: &str = "takes a list of strings";
        if self.allowed.is_empty() {
            return Vec::new();
        }
        if items.is_empty() {
            return match self.cardinality {
                Cardinality::Many => Vec::new(),
                _ => vec!["an empty list names no allowed value".into()],
            };
        }
        let mut out = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for item in items {
            match item {
                HVal::Str(text) if !self.allows(text) => out.push(refused(text)),
                HVal::Str(text)
                    if self.cardinality != Cardinality::Many && seen.contains(&text.as_str()) =>
                {
                    out.push(format!("`{text}` is listed twice").into());
                }
                HVal::Str(text) => seen.push(text),
                _ if !out.iter().any(|message| message == SHAPE) => out.push(SHAPE.into()),
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "field_descriptor_tests.rs"]
mod tests;
