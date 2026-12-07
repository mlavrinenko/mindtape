//! Synthetic `slot(...)` calls for config-required core fields.
//!
//! `mt add` files tasks from a template, but a project's config may require
//! core fields (priority, estimate) or declared fields
//! (`kind`, `x-<ns>`) the chosen template never declares. This module derives
//! the slot-bearing expressions those fields need, so a CLI can splice them
//! into `task.with(…)`. It surfaces them in the fill scaffold and the
//! `--describe` schema, and writes them into the final task. A slot the
//! template does declare for such a field inherits the field's config `enum`
//! as its choices ([`inherit_field_choices`]). Consumer-blind: pure over
//! [`Config`] and the template source, no I/O.

use std::collections::BTreeMap;

use typst_edit::{Call, Edit, EditError, apply, find_calls, find_method_calls};

use crate::config::value_type::{Atom, Record, Shape};
use crate::config::{Config, FieldLiteral, Requirement};
use crate::emit::format::typ_array;
use crate::framework::{Framework, Input, InputKind};
use crate::model::field_descriptor::{self as field_descriptor, Descriptor};
use crate::model::fields;
use crate::model::naming::TemplateFields;
use crate::model::numeric::{NumericField, ScaleKind, format_num};
use crate::model::writable_render::scalar_text;
use crate::template::RawValue;

/// The field values a stem template resolves, from the values `mt add`
/// collected. A declared field takes one text value. A list and a record take
/// none, and neither is a name a template may use.
#[must_use]
pub fn template_fields(config: &Config, values: &BTreeMap<String, RawValue>) -> TemplateFields {
    let declared = TemplateFields::declared_by(config);
    let collected = declared
        .declared
        .iter()
        .filter_map(|name| {
            let text = scalar_text(name, values.get(name)?).ok()?;
            Some((name.clone(), text))
        })
        .collect();
    TemplateFields {
        values: collected,
        declared: declared.declared,
    }
}

/// A core field the config requires, expressed as the source to set as a
/// `task.with(…)` argument when the chosen template omits that field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredSlot<'a> {
    /// The `task.with` argument name (`priority`, `kind`, …).
    pub field: String,
    /// The config path the requirement comes from, named in the fill note
    /// (`[tasks.fields.x-kind]`).
    pub config_path: String,
    /// The source to set as that argument's value: a bare `slot(...)` call, or,
    /// for a strict-framework priority, a `framework(...)` call wrapping one
    /// `slot(...)` per input. Either way slot discovery walks it, and every slot
    /// it holds receives a value before the task reaches the disk.
    pub call: String,
    /// The environment variable the slot reads, when it declares one, borrowed
    /// from the config that named it. A CLI uses it to name the origin of a
    /// value the caller did not supply.
    pub env: Option<&'a str>,
    /// The config default the slot falls back to, when it has one, in the
    /// source form the slot carries (`"feature"`). A CLI compares the filled
    /// value against it to tell a default fill from a hand-supplied one.
    pub default: Option<String>,
}

/// The required field slots a config demands at task-creation time, in a
/// stable order (`priority`, `estimate`, then each declared
/// field by name: `x-kind` and each other `x-<ns>` slot).
///
/// A field counts as required unless its requirement is `false`, or `status`,
/// the status the task lands at, settles it as not required (`"!terminal"` at
/// `done`). The code reads any other filter expression (`"x-kind == \"bug\""`) as
/// possibly required, since the task under scaffolding does not exist yet.
/// Better to surface the slot and let `mt check` settle it. Priority driven by
/// a strict framework (`framework` set, `allow-manual = false`) has no scalar
/// form. The code then splices the framework call itself with one leaf slot per
/// declared input.
#[must_use]
pub fn required_core_slots<'a>(config: &'a Config, status: Option<&str>) -> Vec<RequiredSlot<'a>> {
    let tasks = &config.tasks;
    let may_apply = |required: &Requirement| {
        status.map_or_else(
            || required.may_apply(),
            |status| required.may_apply_at(status, config),
        )
    };
    let mut out = Vec::new();
    if may_apply(&tasks.priority.field.required)
        && let Some(call) = priority_slot(config)
    {
        out.push(RequiredSlot {
            field: "priority".to_owned(),
            config_path: "[tasks.priority]".to_owned(),
            call,
            env: None,
            default: None,
        });
    }
    let described = field_descriptor::descriptors(config);
    if may_apply(&tasks.estimate.required) {
        out.push(RequiredSlot {
            field: "estimate".to_owned(),
            config_path: "[tasks.estimate]".to_owned(),
            call: estimate_slot(config),
            env: None,
            default: None,
        });
    }
    out.extend(
        described
            .iter()
            .filter(|field| fields::is_extra(&field.name) && may_apply(field.required))
            .map(field_slot),
    );
    out
}

fn priority_slot(config: &Config) -> Option<String> {
    let priority = &config.tasks.priority;
    if priority.framework.is_some() && !priority.allow_manual {
        // A strict framework has no scalar form, so splice the framework call
        // itself with one leaf slot per input. Config loading rejects an
        // unknown framework name, so both lookups succeed for a loaded project.
        let name = priority.framework.as_deref()?;
        return Some(framework_call(name, priority.active_framework()?));
    }
    Some(scale_slot("priority", &priority.field))
}

/// The `framework("name", input: slot(...), …)` call for a strict-framework
/// priority: the generic spelling every framework shares (the named helpers
/// like `ice(...)` are sugar over it), with one leaf slot per declared input.
/// The leaves omit every default, because a strict priority must be a conscious
/// fill. An unfilled leaf fails loudly at fill time instead of writing a task
/// with the wrong priority. Each carries an example inside its range, which only
/// `mt check` fills.
fn framework_call(name: &str, framework: &Framework) -> String {
    if framework.inputs.is_empty() {
        return format!(r#"framework("{name}")"#);
    }
    let leaves: String = framework
        .inputs
        .iter()
        .map(|(input, spec)| format!("{input}: {}, ", leaf_slot(name, input, spec)))
        .collect();
    format!(r#"framework("{name}", {leaves})"#)
}

/// One framework input as a fill slot: number → `float` (bounds in the
/// prompt), bool → `bool`, enum → `choice` over the declared values.
fn leaf_slot(framework: &str, input: &str, spec: &Input) -> String {
    let prompt = match (spec.kind, spec.min, spec.max) {
        (InputKind::Number, Some(lo), Some(hi)) => {
            format!(
                "{framework} {input} ({}..{})",
                format_num(lo),
                format_num(hi)
            )
        }
        _ => format!("{framework} {input}"),
    };
    match spec.kind {
        InputKind::Number => {
            let example = match (spec.min, spec.max) {
                (Some(lo), Some(hi)) => (lo + hi) / 2.0,
                (Some(bound), None) | (None, Some(bound)) => bound,
                (None, None) => 1.0,
            };
            format!(
                r#"slot("{input}", kind: "float", prompt: "{prompt}", example: {})"#,
                format_num(example)
            )
        }
        InputKind::Bool => {
            format!(r#"slot("{input}", kind: "bool", prompt: "{prompt}", example: false)"#)
        }
        InputKind::Enum => {
            let choices = choice_list(&Shape::atom(Atom::String), &spec.values);
            let example = spec.values.first().map_or("", String::as_str);
            format!(
                r#"slot("{input}", kind: "choice", choices: {choices}, prompt: "{prompt}", example: {example:?})"#
            )
        }
    }
}

/// The slot for a numeric scale: its kind and, when the config gives one,
/// its example.
fn scale_slot(name: &str, field: &NumericField) -> String {
    let example = field.example.map_or_else(String::new, |value| {
        format!(", example: {}", format_num(value))
    });
    format!(
        r#"slot("{name}", kind: "{}", prompt: "{name}"{example})"#,
        scale_kind_str(field.kind)
    )
}

/// `values` as a Typst array literal, each rendered as `ty` spells it, through
/// the one renderer that owns the singleton-comma rule.
fn choice_list(ty: &Shape, values: &[String]) -> String {
    let elems: Vec<String> = values
        .iter()
        .map(|value| choice_source(ty, value))
        .collect();
    typ_array(&elems)
}

/// `text` as the Typst source a choice spells. A `number`, an `int` and a
/// `bool` stay bare. The slot then reads each back as its own type. Text, a
/// `path` and a `date` quote, since a slot holds those as strings.
fn choice_source(ty: &Shape, text: &str) -> String {
    let bare = matches!(
        ty.entry_type(),
        Some(Shape::Atom(atoms, _)) if matches!(atoms.single(), Some(Atom::Int | Atom::Number | Atom::Bool))
    );
    if bare {
        text.to_owned()
    } else {
        format!("{text:?}")
    }
}

/// The DSL spelling of a numeric field's scale. It mirrors `ScaleKind`'s own
/// config spelling (`int`/`real`), so a slot's kind faithfully reports the
/// field's declared scale, not a generic template value kind.
fn scale_kind_str(kind: ScaleKind) -> &'static str {
    match kind {
        ScaleKind::Int => "int",
        ScaleKind::Real => "real",
    }
}

/// The slot kind a field's declared type fills as. A `number` takes `float`,
/// because a slot's `int` refuses a fractional caller value, and `int` for the
/// whole-number atom. A union takes its scalar branch's kind.
fn slot_kind(ty: &Shape) -> &'static str {
    match ty.resolved() {
        Shape::List(..) => "list",
        Shape::Union(..) => ty.entry_type().map_or("string", slot_kind),
        Shape::Atom(atoms, _) => match atoms.single() {
            Some(Atom::Int) => "int",
            Some(Atom::Number) => "float",
            Some(Atom::Bool) => "bool",
            Some(Atom::Date) => "date",
            Some(Atom::String | Atom::Path) | None => "string",
        },
        _ => "string",
    }
}

/// Whether a field's values take a choice slot: a scalar field, or a list of
/// strings. A choice renders the matched literal, so a `number`, `bool` or
/// `date` field keeps its own type. A list of numbers stays on the prompt form
/// until `multichoice` carries literals too.
fn takes_choice(ty: &Shape) -> bool {
    ty.is_scalar()
        || ty
            .entry_type()
            .is_some_and(|entry| entry.is_atom(Atom::String))
}

/// The slot for a required described field. A record field gets a record of
/// one leaf slot per declared property, named `<field>.<leaf>`, so `mt add` can
/// fill a record the template does not write. A field whose values take a
/// choice gets one over its allowed values, each rendered as the field's type
/// spells it. Any other field gets a slot of its own kind, with its allowed
/// values in the prompt. Either way the slot falls back to `default`, and its
/// example is the one the descriptor carries, rendered by the field's type. A
/// typed default reaches the file as its own literal, not as text.
fn field_slot<'a>(field: &Descriptor<'a>) -> RequiredSlot<'a> {
    if let Shape::Record(record, _) = field.ty.resolved() {
        return record_slot(field, record);
    }
    let name = field.name.as_ref();
    let kind = slot_kind(&field.ty);
    let default = field
        .default
        .as_ref()
        .map(|value| field_descriptor::literal_of(&field.ty, value));
    let fallback = default
        .as_ref()
        .map_or_else(String::new, |value| format!(", default: {value}"));
    let env = field
        .env
        .map_or_else(String::new, |env| format!(r#", env: "{env}""#));
    let example = field
        .example
        .as_ref()
        .map_or_else(String::new, |example| format!(", example: {example}"));
    let call = if field.allowed.is_empty() {
        format!(r#"slot("{name}", kind: "{kind}", prompt: "{name}"{fallback}{env}{example})"#)
    } else if takes_choice(&field.ty) {
        let choice = if field.cardinality.is_list() {
            "multichoice"
        } else {
            "choice"
        };
        let choices = choice_list(&field.ty, &field.allowed);
        format!(r#"slot("{name}", kind: "{choice}", choices: {choices}{fallback}{env}{example})"#)
    } else {
        let choices = field.allowed.join(", ");
        format!(
            r#"slot("{name}", kind: "{kind}", prompt: "{name} ({choices})"{fallback}{env}{example})"#
        )
    };
    RequiredSlot {
        field: name.to_owned(),
        config_path: field.path.clone(),
        call,
        env: field.env,
        default,
    }
}

/// A required record field splices as a record of one leaf slot per declared
/// property, named `<field>.<leaf>`. Each leaf takes its own kind and defaults
/// to the field's `default` value, else its `examples` entry. A template that
/// writes the record itself never reaches this. A leaf with no value stays
/// required, so `mt add` asks for it.
fn record_slot<'a>(field: &Descriptor<'a>, record: &Record) -> RequiredSlot<'a> {
    let name = field.name.as_ref();
    let declared = record_defaults(field, record);
    let leaves: Vec<String> = record
        .properties()
        .iter()
        .map(|(leaf, shape)| {
            let fallback = declared
                .get(leaf)
                .map_or_else(String::new, |value| format!(", default: {value}"));
            record_leaf_slot(name, leaf, shape, &fallback)
        })
        .collect();
    let default = (!declared.is_empty()).then(|| {
        let inner: Vec<String> = record
            .properties()
            .keys()
            .filter_map(|leaf| declared.get(leaf).map(|value| format!("{leaf}: {value}")))
            .collect();
        format!("({})", inner.join(", "))
    });
    RequiredSlot {
        field: name.to_owned(),
        config_path: field.path.clone(),
        call: format!("({})", leaves.join(", ")),
        env: field.env,
        default,
    }
}

/// One leaf of a record field as a fill slot: a `choice` over the leaf's own
/// `enum` when its type carries one, else a slot of its own kind. A list leaf
/// takes `multichoice`, as a list field does. Either way the slot falls back to
/// `fallback`, the leaf's value in the field's `default` or `examples` record.
fn record_leaf_slot(name: &str, leaf: &str, shape: &Shape, fallback: &str) -> String {
    let allowed: Vec<String> = field_descriptor::listed(shape)
        .iter()
        .filter_map(|value| field_descriptor::canonical_text(shape, value))
        .collect();
    if !allowed.is_empty() && takes_choice(shape) {
        let kind = if shape.is_list() {
            "multichoice"
        } else {
            "choice"
        };
        let choices = choice_list(shape, &allowed);
        return format!(
            r#"{leaf}: slot("{name}.{leaf}", kind: "{kind}", choices: {choices}{fallback})"#
        );
    }
    let kind = slot_kind(shape);
    format!(r#"{leaf}: slot("{name}.{leaf}", kind: "{kind}"{fallback})"#)
}

/// The leaf values a record field's synthesized slots default to, rendered as
/// the leaf's type spells them: the field's `default` record first, else its
/// first `examples` record. A leaf neither carries stays absent, so `mt add`
/// asks for it.
fn record_defaults(field: &Descriptor<'_>, record: &Record) -> BTreeMap<String, String> {
    let source = match &field.default {
        Some(FieldLiteral::Record(leaves)) => Some(leaves),
        _ => match &field.example_literal {
            Some(FieldLiteral::Record(leaves)) => Some(leaves),
            _ => None,
        },
    };
    let Some(leaves) = source else {
        return BTreeMap::new();
    };
    record
        .properties()
        .iter()
        .filter_map(|(leaf, shape)| {
            leaves
                .get(leaf)
                .map(|value| (leaf.clone(), field_descriptor::literal_of(shape, value)))
        })
        .collect()
}

fn estimate_slot(config: &Config) -> String {
    let estimate = &config.tasks.estimate;
    let hint = estimate.units.first().map_or("unit", String::as_str);
    let example = estimate.example.as_ref().map_or_else(String::new, |pairs| {
        let inner: Vec<String> = pairs
            .iter()
            .map(|(unit, quantity)| format!("{unit}: {}", format_num(*quantity)))
            .collect();
        format!(r#", example: "({})""#, inner.join(", "))
    });
    format!(r#"slot("estimate", kind: "text", prompt: "estimate dict, e.g. ({hint}: 1)"{example})"#)
}

/// `source` with each `slot(...)` that is the whole value of a `task.with`
/// named argument made a choice over that field's `[tasks.fields]` `enum`.
///
/// The field is the argument the slot sits in, never the slot's name, so
/// `kind: slot("type")` inherits `kind`'s values. A slot inherits only when it
/// omits `choices` and its kind is absent, the field's own slot kind, or
/// `choice`. Any other kind, and a slot nested inside a field's value, stays as
/// written. The choices live only in the template source the fill reads:
/// filling replaces the whole call, so none of them reach the filed task.
///
/// # Errors
/// Returns an [`EditError`] when the edits fail, which two disjoint slot calls
/// never cause.
pub fn inherit_field_choices(source: &str, config: &Config) -> Result<String, EditError> {
    let Some(call) = find_method_calls(source, "task", "with").into_iter().next() else {
        return Ok(source.to_owned());
    };
    let slots = find_calls(source, "slot");
    let described = field_descriptor::descriptors(config);
    let edits: Vec<Edit> = (call.args.iter())
        .filter_map(|arg| {
            let name = arg.name.as_deref()?;
            let field = described.iter().find(|field| field.name == name)?;
            let slot = slots.iter().find(|slot| slot.range == arg.value_range)?;
            choice_edits(slot, field)
        })
        .flatten()
        .collect();
    if edits.is_empty() {
        return Ok(source.to_owned());
    }
    apply(source, edits)
}

/// The edits that make `slot` a choice over the field's allowed values (a
/// multi-choice for a list field), or `None` when it keeps its own spec. A
/// field whose values take no choice keeps its own kind.
fn choice_edits(slot: &Call, field: &Descriptor) -> Option<Vec<Edit>> {
    if field.allowed.is_empty() || slot.named("choices").is_some() || !takes_choice(&field.ty) {
        return None;
    }
    let plain = slot_kind(&field.ty);
    let kind = if field.cardinality.is_list() {
        "multichoice"
    } else {
        "choice"
    };
    let after_name = slot.positional(0)?.value_range.end;
    let choices = format!(", choices: {}", choice_list(&field.ty, &field.allowed));
    match slot.named("kind").map(|arg| (arg, arg.value.as_str())) {
        None => Some(vec![Edit::new(
            after_name..after_name,
            format!(r#", kind: "{kind}"{choices}"#),
        )]),
        Some((arg, declared)) if declared == plain || declared == kind => Some(vec![
            Edit::new(after_name..after_name, choices),
            Edit::new(arg.value_range.clone(), format!("{kind:?}")),
        ]),
        Some(_) => None,
    }
}

#[cfg(test)]
#[path = "add_slots_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "add_slots_tests_fields.rs"]
mod tests_fields;

#[cfg(test)]
#[path = "add_slots_tests_inherit.rs"]
mod tests_inherit;

#[cfg(test)]
#[path = "add_slots_tests_naming.rs"]
mod tests_naming;
