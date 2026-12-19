//! A writable field's value written into a [`Task`], so a caller can render
//! the task it is about to write.
//!
//! `mt add` applies values to its draft and `mt set` applies them to the task
//! it expects the edited file to evaluate to. Both use the same coercion as
//! `writable_render.rs`.

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{Atom, Shape};
use crate::model::Task;
use crate::model::writable::{
    ExtraField, FieldOp, Writable, WritableError, WritableField, scalar_atom, shape_of,
};
use crate::template::RawValue;

use super::writable_render::{
    bool_literal, date_parts, datetime_literal, extra_items, list_items, number, scalar_text,
};

/// Mutate `task`'s core field from `op`, coercing the value exactly as
/// [`render_op`] does. `mt add` calls it after it evaluates the draft task, so
/// a field the template omits can take its authored value.
///
/// # Errors
/// `apply_op` refuses what [`render_op`] refuses. That covers an append to a
/// scalar field, a non-number for a numeric one, a non-date for a date one, or
/// a value shape the field cannot hold.
///
/// [`render_op`]: super::writable_render::render_op
pub fn apply_op(task: &mut Task, field: &WritableField, op: &FieldOp) -> Result<(), WritableError> {
    match op {
        FieldOp::Set(value) => set(task, field, value),
        FieldOp::Append(item) => append_to_task(task, field, item),
    }
}

/// [`apply_op`] for either kind of field: a core one, or a declared `x-` one
/// written into `task.extras` as the type its config declares. A dotted path
/// sets one leaf, keeping the other values in its record.
///
/// # Errors
/// As [`apply_op`], plus whole records, lists inside records, and paths
/// through non-record values.
pub fn apply_op_in(
    task: &mut Task,
    field: &Writable,
    op: &FieldOp,
    config: &Config,
) -> Result<(), WritableError> {
    match field {
        Writable::Core(core) => apply_op(task, core, op),
        Writable::Extra(extra) => apply_extra(task, extra, op, config),
    }
}

/// One write to a declared `x-` field, held in `task.extras` as the type its
/// config declares.
fn apply_extra(
    task: &mut Task,
    extra: &ExtraField,
    op: &FieldOp,
    config: &Config,
) -> Result<(), WritableError> {
    if !extra.is_leaf() {
        extra.shape_or_refuse(config)?;
    }
    let name = extra.path.as_str();
    let ty = extra
        .leaf_ty(config)
        .and_then(declared)
        .ok_or_else(|| WritableError::Record {
            field: name.to_owned(),
        })?;
    match (ty, op) {
        (Declared::List(atom), FieldOp::Append(item)) => {
            let mut items = extra_items(extra, task);
            if !items.iter().any(|held| held == item) {
                items.push(item.clone());
            }
            task.extras
                .insert(name.to_owned(), held_array(name, atom, items)?);
            Ok(())
        }
        (Declared::List(atom), FieldOp::Set(value)) => {
            let items = list_items(name, value)?;
            task.extras
                .insert(name.to_owned(), held_array(name, atom, items)?);
            Ok(())
        }
        (_, FieldOp::Append(_)) => Err(WritableError::AppendToScalar {
            field: name.to_owned(),
        }),
        (Declared::Scalar(atom), FieldOp::Set(value)) => {
            let text = scalar_text(name, value)?;
            let held = extra_hval(name, atom, &text)?;
            set_extra_value(task, name, held)
        }
    }
}

/// Set a leaf without replacing the containing dictionaries or their siblings.
fn set_extra_value(task: &mut Task, path: &str, value: HVal) -> Result<(), WritableError> {
    let mut keys = path.split('.').peekable();
    let mut entries = &mut task.extras;
    while let Some(key) = keys.next() {
        if keys.peek().is_none() {
            entries.insert(key.to_owned(), value);
            break;
        }
        let entry = entries
            .entry(key.to_owned())
            .or_insert_with(|| HVal::Dict(Default::default()));
        let HVal::Dict(nested) = entry else {
            return Err(WritableError::Leaf {
                field: path.to_owned(),
            });
        };
        entries = nested;
    }
    Ok(())
}

/// What a writable extra field or record leaf holds.
enum Declared {
    /// One scalar, held as this atom.
    Scalar(Atom),
    /// A list of one type, held as this element atom.
    List(Atom),
}

/// The kind of value a declared field holds, using the same union branch as
/// the renderer.
fn declared(ty: &Shape) -> Option<Declared> {
    match ty.resolved() {
        Shape::Atom(atoms, _) => atoms.single().map(Declared::Scalar),
        Shape::List(inner, _) => scalar_atom(inner).map(Declared::List),
        Shape::Union(branches, ..) => branches
            .iter()
            .find(|branch| shape_of(branch).is_some())
            .and_then(declared),
        _ => None,
    }
}

/// One list field's items as the `HVal::Array` a task holds, each read as the
/// element atom the config declares.
fn held_array(field: &str, atom: Atom, items: Vec<String>) -> Result<HVal, WritableError> {
    // The renderer quotes path items just like strings, but does not write scalar paths.
    let atom = if atom == Atom::Path {
        Atom::String
    } else {
        atom
    };
    let items = items
        .into_iter()
        .map(|item| extra_hval(field, atom, &item))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(HVal::Array(items))
}

/// One scalar as the [`HVal`] the declared atom holds, so a task `mt add` is
/// about to render carries the value its own type accepts.
fn extra_hval(field: &str, atom: Atom, text: &str) -> Result<HVal, WritableError> {
    match atom {
        Atom::String => Ok(HVal::Str(text.to_owned())),
        Atom::Int => Ok(HVal::Int(whole(field, text)?)),
        Atom::Number => Ok(HVal::Float(number(field, text)?)),
        Atom::Date => date_value(field, text).map(HVal::Date),
        Atom::DateTime => {
            datetime_literal(field, text)?;
            Ok(HVal::Str(text.to_owned()))
        }
        Atom::Bool => {
            bool_literal(field, text)?;
            Ok(HVal::Bool(text == "true"))
        }
        Atom::Path => Err(WritableError::WrongShape {
            field: field.to_owned(),
        }),
    }
}

/// A whole number, refusing a fraction the `int` type cannot hold.
fn whole(field: &str, text: &str) -> Result<i64, WritableError> {
    crate::num_text::format_num(number(field, text)?)
        .parse()
        .map_err(|_| WritableError::NotANumber {
            field: field.to_owned(),
            value: text.to_owned(),
        })
}

/// Set one core field from a [`RawValue`].
fn set(task: &mut Task, field: &WritableField, value: &RawValue) -> Result<(), WritableError> {
    match field.name {
        "waits-on" => task.waits_on = list_items(field.name, value)?,
        "tags" => task.tags = list_items(field.name, value)?,
        _ => return set_scalar(task, field, value),
    }
    Ok(())
}

/// Set one core scalar field from a [`RawValue`].
fn set_scalar(
    task: &mut Task,
    field: &WritableField,
    value: &RawValue,
) -> Result<(), WritableError> {
    let text = scalar_text(field.name, value)?;
    match field.name {
        "title" => task.title = text,
        "start" => task.start = Some(date_value(field.name, &text)?),
        _ => {
            return Err(WritableError::WrongShape {
                field: field.name.to_owned(),
            });
        }
    }
    Ok(())
}

/// The padded date text the harvest returns.
fn date_value(field: &str, text: &str) -> Result<String, WritableError> {
    let (year, month, day) = date_parts(field, text)?;
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

/// Append one item to a core list field, doing nothing when the field holds
/// it.
fn append_to_task(task: &mut Task, field: &WritableField, item: &str) -> Result<(), WritableError> {
    let items = match field.name {
        "waits-on" => &mut task.waits_on,
        "tags" => &mut task.tags,
        _ => {
            return Err(WritableError::AppendToScalar {
                field: field.name.to_owned(),
            });
        }
    };
    if !items.iter().any(|held| held == item) {
        items.push(item.to_owned());
    }
    Ok(())
}

#[cfg(test)]
#[path = "writable_apply_tests.rs"]
mod tests;
