//! A writable field's value as the Typst literal a task file holds, and the
//! value a task already carries read back.
//!
//! [`render_op`] renders one write to a core field and [`render_op_in`] to
//! either kind, so `mt set` and `mt add` cannot drift on an escaping rule or a
//! date's spelling. [`current_raw`] and [`current_literal`] read the other way:
//! a template slot takes the raw form, and the upsert that inserts a field
//! takes the literal.
//!
//! Both directions render one value through `atom_literal`. A field's literal
//! has one spelling whichever command writes it: a whole number reads `3`, a
//! date `on(y, m, d)`, and a list's items as its element type spells them.
//!
//! The coercion helpers here are `pub(super)` because `writable_apply.rs`
//! writes a value into a [`Task`] with the same rules. One spelling of a
//! number, a date or a boolean then serves both directions.

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{Atom, Atoms, Shape as ValueShape};
use crate::date::parse_ymd;
use crate::emit::format::{hval_to_typ, typ_array, typ_str};
use crate::model::Task;
use crate::model::numeric::{NumValue, format_num};
use crate::model::writable::{
    ExtraField, FieldOp, ListSource, Shape, Writable, WritableError, WritableField, scalar_atom,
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
    let items = match field.shape {
        Shape::List(ListSource::Core(current)) => current(task),
        _ => &[],
    };
    render_shape(field.name, field.shape, op, items)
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
    let shape = extra.shape_or_refuse(config)?;
    render_shape(extra.name(), shape, op, &extra_items(extra, task))
}

/// One write to a field of `shape`, rendered as the literal the task file
/// holds. `items` is the field's current list, which `+=` appends to.
///
/// Both kinds of field come through here. A shape's spelling then exists once,
/// and a core field and a declared one cannot drift.
fn render_shape(
    name: &str,
    shape: Shape,
    op: &FieldOp,
    items: &[String],
) -> Result<Option<String>, WritableError> {
    match (shape, op) {
        (Shape::List(source), FieldOp::Append(item)) => append(name, source, items, item),
        (Shape::List(source), FieldOp::Set(value)) => Ok(Some(array(name, source, value)?)),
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
    Some(match held(field, task)? {
        Held::Text(text) | Held::Date(text) => RawValue::Str(text.to_owned()),
        Held::Num(value) => num_raw(value),
        Held::Items(items) => RawValue::List(items.to_vec()),
    })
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
    Some(match held(field, task)? {
        Held::Text(text) => typ_str(text),
        Held::Date(text) => date_or_quoted(field.name, text),
        Held::Num(value) => num_literal(value),
        Held::Items(items) => strings_array(items),
    })
}

/// A core field's current value, as the kind of slot it fills.
enum Held<'a> {
    /// A text field's value.
    Text(&'a str),
    /// A date field's value, which a literal spells as an `on(y, m, d)` call.
    Date(&'a str),
    /// A numeric field's value.
    Num(&'a NumValue),
    /// A list field's items.
    Items(&'a [String]),
}

/// The value a core field holds, `None` when the task leaves a scalar unset
/// and for a name the table does not hold.
fn held<'a>(field: &WritableField, task: &'a Task) -> Option<Held<'a>> {
    match field.name {
        "title" => Some(Held::Text(&task.title)),
        "kind" => task.kind.as_deref().map(Held::Text),
        "assignee" => task.assignee.as_deref().map(Held::Text),
        "priority" => task.priority.as_ref().map(Held::Num),
        "difficulty" => task.difficulty.as_ref().map(Held::Num),
        "waits-on" => Some(Held::Items(&task.waits_on)),
        "tags" => Some(Held::Items(&task.tags)),
        "due" => task.due.as_deref().map(Held::Date),
        "start" => task.start.as_deref().map(Held::Date),
        _ => None,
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
    if matches!(extra.ty_in(config), ValueShape::List(..)) {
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
///
/// [`render_shape`] renders a write the same way: a list descends to its
/// element type, and every item goes through [`atom_literal`]. A whole number
/// reads `3`, a date `on(y, m, d)`, and a `["date"]` list holds dates rather
/// than strings. A value the type cannot read keeps the spelling the file
/// already has.
fn extra_literal(extra: &ExtraField, task: &Task, config: &Config) -> Option<String> {
    let value = extra_value(extra, task)?;
    let ty = extra.ty_in(config);
    Some(match value {
        HVal::Array(items) => held_array(extra.name(), ty, items),
        _ => held_scalar(extra.name(), ty, value),
    })
}

/// One held scalar as the literal the field's declared type spells, or as the
/// file already spells it when the type cannot read it.
fn held_scalar(field: &str, ty: &ValueShape, value: &HVal) -> String {
    match ty
        .entry_type()
        .and_then(ValueShape::atoms)
        .and_then(Atoms::single)
    {
        Some(atom) => held_literal(field, atom, value),
        None => hval_to_typ(value),
    }
}

/// One held value as the literal its atom spells, or as the file already
/// spells it when the atom cannot read it.
fn held_literal(field: &str, atom: Atom, value: &HVal) -> String {
    item_text(value).map_or_else(
        || hval_to_typ(value),
        |text| atom_literal(field, atom, &text).unwrap_or_else(|_| typ_str(&text)),
    )
}

/// A held array as a whole array literal, each item rendered as the element
/// type the field declares.
fn held_array(field: &str, ty: &ValueShape, items: &[HVal]) -> String {
    let atom = ty.entry_type().and_then(scalar_atom);
    let rendered: Vec<String> = items
        .iter()
        .map(|item| match atom {
            Some(atom) => held_literal(field, atom, item),
            None => hval_to_typ(item),
        })
        .collect();
    typ_array(&rendered)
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
/// unset or holds something else there. Each item reads as the text its own
/// [`HVal`] variant spells, so a `["number"]` list holding `(3, 4)` reads back
/// as `3` and `4`.
pub(super) fn extra_items(extra: &ExtraField, task: &Task) -> Vec<String> {
    match task.extras.get(extra.name()) {
        Some(HVal::Array(items)) => items.iter().filter_map(item_text).collect(),
        _ => Vec::new(),
    }
}

/// One held list item as the text a write reads it back as: a string's own
/// text, a number's canonical form, `true` or `false`, a date's `YYYY-MM-DD`.
/// `None` for a null, an array and a dict, which no list item holds.
fn item_text(value: &HVal) -> Option<String> {
    match value {
        HVal::Str(text) | HVal::Date(text) => Some(text.clone()),
        HVal::Int(number) => Some(number.to_string()),
        HVal::Float(number) => Some(format_num(*number)),
        HVal::Bool(flag) => Some(flag.to_string()),
        HVal::Null | HVal::Array(_) | HVal::Dict(_) => None,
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
fn array(field: &str, source: ListSource, value: &RawValue) -> Result<String, WritableError> {
    array_of(field, source, &list_items(field, value)?)
}

/// A list field's items as a whole array literal, each rendered as the element
/// type its source declares.
fn array_of(field: &str, source: ListSource, items: &[String]) -> Result<String, WritableError> {
    let Some(atom) = source.element() else {
        return Ok(strings_array(items));
    };
    let items = items
        .iter()
        .map(|item| atom_literal(field, atom, item))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(typ_array(&items))
}

/// A core list field's items as a whole array literal of quoted strings.
fn strings_array(items: &[String]) -> String {
    typ_array(&items.iter().map(|item| typ_str(item)).collect::<Vec<_>>())
}

/// One list item as the literal its element atom spells: a quoted string, a
/// bare number, a bool, or an `on(y, m, d)` date.
fn atom_literal(field: &str, atom: Atom, item: &str) -> Result<String, WritableError> {
    match atom {
        Atom::String | Atom::Path => Ok(typ_str(item)),
        Atom::Int | Atom::Number => Ok(format_num(number(field, item)?)),
        Atom::Date => date_literal(field, item),
        Atom::Bool => bool_literal(field, item),
    }
}

/// `+=`: the field's current items plus `item`, or `None` when it already
/// holds it. Deduping here rather than writing a repeated entry keeps the
/// command re-runnable: a script that appends a tag twice is not a script that
/// meant to tag it twice.
fn append(
    field: &str,
    source: ListSource,
    current: &[String],
    item: &str,
) -> Result<Option<String>, WritableError> {
    if current.iter().any(|held| held == item) {
        return Ok(None);
    }
    let mut items = current.to_vec();
    items.push(item.to_owned());
    array_of(field, source, &items).map(Some)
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

/// A date field's literal, or the quoted text when the task holds a date the
/// writer cannot read.
fn date_or_quoted(field: &str, text: &str) -> String {
    date_literal(field, text).unwrap_or_else(|_| typ_str(text))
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

#[cfg(test)]
#[path = "writable_render_list_tests.rs"]
mod tests_list;
