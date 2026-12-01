//! Non-slot writable fields for `mt add`: `--set due=…` on a template with no
//! `due` slot inserts the field rather than refusing it.
//!
//! `mt add` fills a slot by rewriting the `slot(…)` call it occupies. A field
//! with no slot has no call to rewrite, and an append needs the list the
//! template already holds. So `mt add` evaluates the draft task first (see
//! [`super::draft`]) and applies the ordered operations to it through the
//! library writer. `mt add` then upserts each touched field into
//! `task.with(…)` as its rendered literal.
//!
//! A dotted path into a record is the exception. The draft task carries no leaf
//! for it, so [`leaves`] renders the leaf's literal from its declared type and
//! [`upsert`] writes that one value span. A record the template lacks becomes a
//! new argument, and a key the dict lacks appends at the end of the literal.
//!
//! The field list is the project's own: the nine core fields, then every `x-`
//! field `[tasks.fields]` declares with a shape a single literal spells. A
//! record field and a list inside one are absent from it, and
//! [`super::values::reject_unknown_keys`] refuses them before this module runs.

use mindtape::model::writable::{self, FieldOp, Writable};
use mindtape::{Config, SlotSpec, Task};

use super::values::Collected;
use crate::diag::{Diag, Result};
use crate::task_edit::{rewrite_leaf_in, task_with, upsert_named_arg};

/// Every writable field the template does not expose as a slot, with its
/// operations in caller order.
pub(super) fn touched(
    collected: &Collected,
    specs: &[SlotSpec],
    config: &Config,
) -> Vec<(Writable, Vec<FieldOp>)> {
    writable::names_in(config)
        .filter_map(|name| writable::get_in(name, config))
        .filter_map(|field| {
            if specs.iter().any(|spec| spec.name == field.name()) {
                return None;
            }
            let ops: Vec<FieldOp> = collected
                .ops
                .iter()
                .filter(|(name, _)| name == field.name())
                .map(|(_, op)| op.clone())
                .collect();
            (!ops.is_empty()).then_some((field, ops))
        })
        .collect()
}

/// Every dotted path the caller set, with its operations in caller order. A
/// path the template exposes as a slot belongs to the slot, and a whole field
/// belongs to [`touched`].
pub(super) fn leaves(
    collected: &Collected,
    specs: &[SlotSpec],
    config: &Config,
) -> Vec<(Writable, Vec<FieldOp>)> {
    let mut out: Vec<(Writable, Vec<FieldOp>)> = Vec::new();
    let paths = collected.ops.iter().filter_map(|(name, op)| {
        if specs.iter().any(|spec| spec.name == *name) {
            return None;
        }
        let field = writable::get_in(name, config).filter(|field| !field.is_leaf())?;
        Some((field, op))
    });
    for (field, op) in paths {
        match out.iter_mut().find(|(held, _)| held.path() == field.path()) {
            Some((_, ops)) => ops.push(op.clone()),
            None => out.push((field, vec![op.clone()])),
        }
    }
    out
}

/// The field names in `fields`, for the final upsert and the report. A leaf
/// resolves to the `task.with(…)` argument its root spells.
pub(super) fn names(fields: &[(Writable, Vec<FieldOp>)]) -> Vec<&str> {
    fields.iter().map(|(field, _)| field.name()).collect()
}

/// Write every touched field's current value into `source`, then every leaf the
/// caller set.
///
/// # Errors
/// A source with no `task.with(…)`, a leaf whose value the writer refuses, or a
/// rewrite that fails.
pub(super) fn upsert(
    source: &str,
    fields: &[Writable],
    leaves: &[(Writable, Vec<FieldOp>)],
    task: &Task,
    config: &Config,
) -> Result<String> {
    if fields.is_empty() && leaves.is_empty() {
        return Ok(source.to_owned());
    }
    let call = task_with(source)?;
    let mut edits = Vec::new();
    for field in fields {
        let Some(value) = writable::current_literal_in(field, task, config) else {
            continue;
        };
        edits.push(upsert_named_arg(source, &call, field.name(), &value)?);
    }
    let mut out = typst_edit::apply(source, edits)
        .map_err(|err| Diag::failed("can't write the field values").cause(&err))?;
    for (field, ops) in leaves {
        if let Some(value) = leaf_literal(field, ops, task, config)? {
            out = rewrite_leaf_in(&out, field.path(), &value)?;
        }
    }
    Ok(out)
}

/// The literal the last operation on one leaf renders. `check_shape` refuses
/// `+=` on a leaf, so every operation here is a `=`, and the last one wins.
///
/// # Errors
/// A value the writer refuses for the leaf's declared type.
fn leaf_literal(
    field: &Writable,
    ops: &[FieldOp],
    task: &Task,
    config: &Config,
) -> Result<Option<String>> {
    let mut rendered = None;
    for op in ops {
        rendered = writable::render_op_in(field, op, task, config).map_err(Diag::from)?;
    }
    Ok(rendered)
}

#[cfg(test)]
#[path = "field_values_tests.rs"]
mod tests;
