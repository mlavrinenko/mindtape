//! A writable field's value written into a [`Task`], so a caller can render
//! the task it is about to write.
//!
//! `mt add` calls [`apply_op_in`] after it evaluates the draft task, so a field
//! the template omits can take its authored value. The coercion is
//! `writable_render.rs`'s, so the value a task holds and the value a file gets
//! cannot disagree.

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{Atom, Shape};
use crate::model::Task;
use crate::model::numeric::NumValue;
use crate::model::writable::{
    ExtraField, FieldOp, Writable, WritableError, WritableField, scalar_atom,
};
use crate::template::RawValue;

use super::writable_render::{
    bool_literal, date_literal, extra_items, list_items, number, scalar_text,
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
/// written into `task.extras` as the type its config declares.
///
/// # Errors
/// As [`apply_op`], plus a record field and a dotted path, which no single
/// literal spells.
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
    let name = extra.name();
    match (declared(extra, config)?, op) {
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
            task.extras.insert(name.to_owned(), held);
            Ok(())
        }
    }
}

/// What a declared field holds, past the record and dotted-path refusal.
enum Declared {
    /// One scalar, held as this atom.
    Scalar(Atom),
    /// A list of one type, held as this element atom.
    List(Atom),
}

/// The kind of value a declared field holds.
///
/// # Errors
/// [`WritableError::Leaf`] for a dotted path, and [`WritableError::Record`] for
/// a record field and for a list of anything but a scalar.
fn declared(extra: &ExtraField, config: &Config) -> Result<Declared, WritableError> {
    if !extra.is_leaf() {
        return Err(WritableError::Leaf {
            field: extra.path.clone(),
        });
    }
    match extra.ty_in(config) {
        Shape::Atom(atoms, _) => {
            atoms
                .single()
                .map(Declared::Scalar)
                .ok_or_else(|| WritableError::Record {
                    field: extra.path.clone(),
                })
        }
        Shape::List(inner, _) => {
            scalar_atom(inner)
                .map(Declared::List)
                .ok_or_else(|| WritableError::Record {
                    field: extra.path.clone(),
                })
        }
        Shape::Record(..) => Err(WritableError::Record {
            field: extra.path.clone(),
        }),
    }
}

/// One list field's items as the `HVal::Array` a task holds, each read as the
/// element atom the config declares.
fn held_array(field: &str, atom: Atom, items: Vec<String>) -> Result<HVal, WritableError> {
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
        Atom::Date => {
            date_literal(field, text)?;
            Ok(HVal::Date(text.to_owned()))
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
    crate::model::numeric::format_num(number(field, text)?)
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
        "kind" => task.kind = Some(text),
        "assignee" => task.assignee = Some(text),
        "priority" => task.priority = Some(num_value(field.name, &text)?),
        "difficulty" => task.difficulty = Some(num_value(field.name, &text)?),
        "due" => task.due = Some(date_value(field.name, &text)?),
        "start" => task.start = Some(date_value(field.name, &text)?),
        _ => {
            return Err(WritableError::WrongShape {
                field: field.name.to_owned(),
            });
        }
    }
    Ok(())
}

/// A date field's value from its text, refusing a date the writer cannot read.
fn date_value(field: &str, text: &str) -> Result<String, WritableError> {
    date_literal(field, text)?;
    Ok(text.to_owned())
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

/// A numeric field's value from its text, refusing a label the field cannot
/// hold.
fn num_value(field: &str, text: &str) -> Result<NumValue, WritableError> {
    number(field, text).map(NumValue::Num)
}

#[cfg(test)]
#[path = "writable_apply_tests.rs"]
mod tests;
