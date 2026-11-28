//! A writable field's value as the Typst literal a task file holds, and the
//! value a task already carries read back.
//!
//! [`render_op`] renders one write to a core field and [`render_op_in`] to
//! either kind, so `mt set` and `mt add` cannot drift on an escaping rule or a
//! date's spelling. [`current_raw`] and [`current_literal`] read the other way:
//! a template slot takes the raw form, and a no-op check takes the literal.
//!
//! The coercion helpers here are `pub(super)` because `writable_apply.rs`
//! writes a value into a [`Task`] with the same rules. One spelling of a
//! number, a date or a boolean then serves both directions.

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{ValueAtom, ValueType};
use crate::date::parse_ymd;
use crate::emit::format::{hval_to_typ, typ_array, typ_str};
use crate::model::Task;
use crate::model::numeric::{NumValue, format_num};
use crate::model::writable::{
    ExtraField, FieldOp, ListSource, Shape, Writable, WritableError, WritableField,
};
use crate::template::RawValue;

/// The Typst literal to write, or `None` when the task already says it. A
/// re-run then leaves the file unchanged.
///
/// # Errors
/// A `+=` on a field that doesn't hold a list, or a value the field's shape
/// cannot make. The writer refuses both here, before it even reads a file. The
/// error then specifies the field rather than arriving as a Typst type error
/// later.
pub fn render_op(
    field: &WritableField,
    op: &FieldOp,
    task: &Task,
) -> Result<Option<String>, WritableError> {
    match (field.shape, op) {
        (Shape::List(ListSource::Core(current)), FieldOp::Append(item)) => {
            Ok(append(current(task), item))
        }
        (Shape::List(_), FieldOp::Set(value)) => Ok(Some(array(field.name, value)?)),
        // A `WritableField` from `WRITABLE` never carries `ListSource::Extra`,
        // so this arm is the scalar refusal alone.
        (_, FieldOp::Append(_)) => Err(WritableError::AppendToScalar {
            field: field.name.to_owned(),
        }),
        (Shape::Text, FieldOp::Set(value)) => Ok(Some(typ_str(&scalar_text(field.name, value)?))),
        (Shape::Num, FieldOp::Set(value)) => Ok(Some(format_num(number(
            field.name,
            &scalar_text(field.name, value)?,
        )?))),
        (Shape::Date, FieldOp::Set(value)) => Ok(Some(date_literal(
            field.name,
            &scalar_text(field.name, value)?,
        )?)),
        (Shape::Bool, FieldOp::Set(value)) => Ok(Some(bool_literal(
            field.name,
            &scalar_text(field.name, value)?,
        )?)),
    }
}

/// [`render_op`] for either kind of field: a core one, or a declared `x-` one
/// whose literal comes from the type its config declares.
///
/// # Errors
/// As [`render_op`], plus a record field and a dotted path, which no single
/// literal spells.
pub fn render_op_in(
    field: &Writable,
    op: &FieldOp,
    task: &Task,
    config: &Config,
) -> Result<Option<String>, WritableError> {
    match field {
        Writable::Core(core) => render_op(core, op, task),
        Writable::Extra(extra) => render_extra(extra, op, task, config),
    }
}

/// One write to a declared `x-` field, rendered by the type its config
/// declares.
fn render_extra(
    extra: &ExtraField,
    op: &FieldOp,
    task: &Task,
    config: &Config,
) -> Result<Option<String>, WritableError> {
    let name = extra.name();
    let shape = extra.shape_or_refuse(config)?;
    match (shape, op) {
        (Shape::List(_), FieldOp::Append(item)) => Ok(append(&extra_items(extra, task), item)),
        (Shape::List(_), FieldOp::Set(value)) => Ok(Some(array(name, value)?)),
        (_, FieldOp::Append(_)) => Err(WritableError::AppendToScalar {
            field: name.to_owned(),
        }),
        (Shape::Text, FieldOp::Set(value)) => Ok(Some(typ_str(&scalar_text(name, value)?))),
        (Shape::Num, FieldOp::Set(value)) => {
            Ok(Some(format_num(number(name, &scalar_text(name, value)?)?)))
        }
        (Shape::Date, FieldOp::Set(value)) => {
            Ok(Some(date_literal(name, &scalar_text(name, value)?)?))
        }
        (Shape::Bool, FieldOp::Set(value)) => {
            Ok(Some(bool_literal(name, &scalar_text(name, value)?)?))
        }
    }
}

/// The field's current value as a [`RawValue`], for feeding a template slot.
/// `None` when a scalar field is absent, and a list field always reads as its
/// (possibly empty) array.
#[must_use]
pub fn current_raw(field: &WritableField, task: &Task) -> Option<RawValue> {
    match field.shape {
        Shape::Text => text_field(field, task).map(|text| RawValue::Str(text.to_owned())),
        Shape::Num => num_field(field, task).map(num_raw),
        Shape::Date => date_field(field, task).map(|text| RawValue::Str(text.to_owned())),
        Shape::List(ListSource::Core(items)) => Some(RawValue::List(items(task).to_vec())),
        Shape::List(ListSource::Extra) | Shape::Bool => None,
    }
}

/// [`current_raw`] for either kind of field.
#[must_use]
pub fn current_raw_in(field: &Writable, task: &Task, config: &Config) -> Option<RawValue> {
    match field {
        Writable::Core(core) => current_raw(core, task),
        Writable::Extra(extra) => extra_raw(extra, task, config),
    }
}

/// The currently held value as a Typst literal: a quoted string, a bare
/// number, an `on(y, m, d)` date or an array. `None` when a scalar field is
/// absent, so a caller can leave an omitted field omitted.
#[must_use]
pub fn current_literal(field: &WritableField, task: &Task) -> Option<String> {
    match field.shape {
        Shape::Text => text_field(field, task).map(typ_str),
        Shape::Num => num_field(field, task).map(num_literal),
        Shape::Date => date_field(field, task)
            .map(|text| date_literal(field.name, text).unwrap_or_else(|_| typ_str(text))),
        Shape::List(ListSource::Core(items)) => Some(typ_array(
            &items(task)
                .iter()
                .map(|item| typ_str(item))
                .collect::<Vec<_>>(),
        )),
        Shape::List(ListSource::Extra) | Shape::Bool => None,
    }
}

/// [`current_literal`] for either kind of field.
#[must_use]
pub fn current_literal_in(field: &Writable, task: &Task, config: &Config) -> Option<String> {
    match field {
        Writable::Core(core) => current_literal(core, task),
        Writable::Extra(extra) => extra_literal(extra, task, config),
    }
}

/// A declared `x-` field's current value as a [`RawValue`]. `None` for an
/// absent field, a record leaf, a dict, and an array holding anything but
/// text.
///
/// A list field reads as its (possibly empty) array whatever the task holds
/// there, the contract [`current_raw`] keeps for a core list.
fn extra_raw(extra: &ExtraField, task: &Task, config: &Config) -> Option<RawValue> {
    let value = extra_value(extra, task)?;
    if matches!(extra.ty_in(config), ValueType::List(_)) {
        return Some(RawValue::List(extra_items(extra, task)));
    }
    scalar_raw(value)
}

/// One scalar `x-` slot's value as a [`RawValue`]: text and dates as text,
/// numbers as numbers, a boolean as `true` or `false`. `None` for `none`, a
/// dict and an array, which a scalar field cannot hold.
#[must_use]
pub fn scalar_raw(value: &HVal) -> Option<RawValue> {
    match value {
        HVal::Str(text) | HVal::Date(text) => Some(RawValue::Str(text.clone())),
        HVal::Int(number) => Some(RawValue::Int(*number)),
        HVal::Float(number) => Some(RawValue::Float(*number)),
        HVal::Bool(flag) => Some(RawValue::Bool(*flag)),
        HVal::Null | HVal::Array(_) | HVal::Dict(_) => None,
    }
}

/// A declared `x-` field's current value as a Typst literal, rendered by the
/// type its config declares.
fn extra_literal(extra: &ExtraField, task: &Task, config: &Config) -> Option<String> {
    let value = extra_value(extra, task)?;
    Some(match extra.ty_in(config) {
        ValueType::Atom(ValueAtom::Date) => value
            .as_str()
            .and_then(|text| date_literal(extra.name(), text).ok())
            .unwrap_or_else(|| hval_to_typ(value)),
        _ => hval_to_typ(value),
    })
}

/// The value a declared `x-` field holds, or `None` for a record leaf and for
/// a field the task leaves unset.
fn extra_value<'a>(extra: &ExtraField, task: &'a Task) -> Option<&'a HVal> {
    if !extra.is_leaf() {
        return None;
    }
    task.extras.get(extra.name())
}

/// A declared `x-` list field's current items, empty when the task leaves it
/// unset or holds something else there.
pub(super) fn extra_items(extra: &ExtraField, task: &Task) -> Vec<String> {
    match task.extras.get(extra.name()) {
        Some(HVal::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(ToOwned::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// One field's scalar value as text, refusing an array.
pub(super) fn scalar_text(field: &str, value: &RawValue) -> Result<String, WritableError> {
    match value {
        RawValue::Str(text) => Ok(text.clone()),
        RawValue::Int(number) => Ok(number.to_string()),
        RawValue::Float(number) => Ok(format_num(*number)),
        RawValue::Bool(flag) => Ok(flag.to_string()),
        RawValue::List(_) => Err(WritableError::ManyValues {
            field: field.to_owned(),
        }),
        RawValue::Links(_) => Err(WritableError::WrongShape {
            field: field.to_owned(),
        }),
    }
}

/// One field's value as list items: a whole array, or one scalar as one item.
pub(super) fn list_items(field: &str, value: &RawValue) -> Result<Vec<String>, WritableError> {
    match value {
        RawValue::List(items) => Ok(items.clone()),
        RawValue::Links(_) => Err(WritableError::WrongShape {
            field: field.to_owned(),
        }),
        scalar => Ok(vec![scalar_text(field, scalar)?]),
    }
}

/// A whole array literal from one `=` value.
fn array(field: &str, value: &RawValue) -> Result<String, WritableError> {
    let items = list_items(field, value)?;
    let items: Vec<String> = items.iter().map(|item| typ_str(item)).collect();
    Ok(typ_array(&items))
}

/// `+=`: the field's current items plus `item`, or `None` when it already
/// holds it. Deduping here rather than writing a repeated entry keeps the
/// command re-runnable: a script that appends a tag twice is not a script that
/// meant to tag it twice.
fn append(current: &[String], item: &str) -> Option<String> {
    if current.iter().any(|held| held == item) {
        return None;
    }
    let mut items: Vec<String> = current.iter().map(|held| typ_str(held)).collect();
    items.push(typ_str(item));
    Some(typ_array(&items))
}

/// A bare numeric literal, rendered the way the task emitter renders one.
pub(super) fn number(field: &str, text: &str) -> Result<f64, WritableError> {
    match NumValue::parse(text) {
        NumValue::Num(number) if number.is_finite() => Ok(number),
        _ => Err(WritableError::NotANumber {
            field: field.to_owned(),
            value: text.to_owned(),
        }),
    }
}

/// A date argument as the prelude's `on(y, m, d)` call.
pub(super) fn date_literal(field: &str, text: &str) -> Result<String, WritableError> {
    let (year, month, day) = parse_ymd(text).ok_or_else(|| WritableError::NotADate {
        field: field.to_owned(),
        value: text.to_owned(),
    })?;
    Ok(format!("on({year}, {month}, {day})"))
}

/// A boolean literal: `true` or `false`, the only two Typst spells.
pub(super) fn bool_literal(field: &str, text: &str) -> Result<String, WritableError> {
    match text {
        "true" | "false" => Ok(text.to_owned()),
        _ => Err(WritableError::NotABool {
            field: field.to_owned(),
            value: text.to_owned(),
        }),
    }
}

/// A text field's current value, `None` when absent.
fn text_field<'a>(field: &WritableField, task: &'a Task) -> Option<&'a str> {
    match field.name {
        "title" => Some(&task.title),
        "kind" => task.kind.as_deref(),
        "assignee" => task.assignee.as_deref(),
        _ => None,
    }
}

/// A numeric field's current value.
fn num_field<'a>(field: &WritableField, task: &'a Task) -> Option<&'a NumValue> {
    match field.name {
        "priority" => task.priority.as_ref(),
        "difficulty" => task.difficulty.as_ref(),
        _ => None,
    }
}

/// A date field's current value.
fn date_field<'a>(field: &WritableField, task: &'a Task) -> Option<&'a str> {
    match field.name {
        "due" => task.due.as_deref(),
        "start" => task.start.as_deref(),
        _ => None,
    }
}

/// A numeric field's current value as a [`RawValue`].
///
/// A number reads as its text form, not [`RawValue::Float`]. A template slot
/// may declare `kind: "int"`, whose coercion accepts a string or an integer
/// but not a float, and `3` and `3.0` are the same number to the writer.
fn num_raw(value: &NumValue) -> RawValue {
    match value {
        NumValue::Num(number) => RawValue::Str(format_num(*number)),
        NumValue::Label(label) => RawValue::Str(label.clone()),
        NumValue::Framework { name, .. } => RawValue::Str(name.clone()),
    }
}

/// A numeric field's current value as a Typst literal.
fn num_literal(value: &NumValue) -> String {
    match value {
        NumValue::Num(number) => format_num(*number),
        NumValue::Label(label) => typ_str(label),
        NumValue::Framework { name, .. } => typ_str(name),
    }
}

#[cfg(test)]
#[path = "writable_render_tests.rs"]
mod tests;
