//! Derived fields: the value a `[[tasks.collectors]]` entry computes, read as
//! `derived.<name>`.
//!
//! A collector declares its field's name, a `when` filter and the `returns`
//! type of the value it produces. The project computes that value rather than
//! authoring it, so the declared type is the only thing that says how to read
//! it. A filter compares it, a `--sort` spec orders it, and an `mt ls` column
//! renders it. The reads live here rather than in [`crate::model::fields`], so
//! that module keeps the registry of authored fields and this one keeps the
//! computed tier beside the `x-<ns>` reader it mirrors.
//!
//! A dotted name walks a record the collector returns, exactly as
//! [`crate::model::fields::extra`] walks a declared record. The root is
//! `derived.<collector>`, so the path after the collector's name is what
//! [`derived_type_in`] and [`derived_hval`] descend.

use typst_harvest::HVal;

use crate::config::{CollectorSpec, Config, Shape};
use crate::model::Task;
use crate::model::fields::{FieldValue, from_extra, from_hval, split_path};

/// Whether `name` names a derived field: `derived.<collector>` or a record
/// path inside one.
#[must_use]
pub fn is_derived(name: &str) -> bool {
    name.starts_with("derived.")
}

/// The declared type of `name`, when it is a derived field. `None` for an
/// undeclared collector or an undeclared record field, so a filter that
/// references one fails load.
#[must_use]
pub fn derived_type<'a>(config: &'a Config, name: &str) -> Option<&'a Shape> {
    derived_type_in(&config.tasks.collectors, name)
}

/// [`derived_type`] over the collectors alone, for a caller that doesn't hold
/// a whole config (sort validation).
#[must_use]
pub fn derived_type_in<'a>(collectors: &'a [CollectorSpec], name: &str) -> Option<&'a Shape> {
    let rest = name.strip_prefix("derived.")?;
    let (collector, sub) = split_path(rest);
    let spec = collectors.iter().find(|spec| spec.name == collector)?;
    let mut ty = &spec.returns;
    if let Some(sub) = sub {
        for field in sub.split('.') {
            ty = ty.field(field)?;
        }
    }
    Some(ty)
}

/// The raw value of a derived field on `task`, or `None` when the collector's
/// filter excludes the task, the config lacks the collector, or the record path
/// misses.
#[must_use]
pub fn derived_hval<'a>(task: &'a Task, name: &str) -> Option<&'a HVal> {
    let rest = name.strip_prefix("derived.")?;
    let (collector, sub) = split_path(rest);
    let mut value = task.derived.get(collector)?;
    if let Some(sub) = sub {
        for field in sub.split('.') {
            value = value.get(field)?;
        }
    }
    Some(value)
}

/// A derived field as a [`FieldValue`]: a scalar, a list, a record, or
/// missing.
#[must_use]
pub fn derived(task: &Task, name: &str, config: &Config) -> Option<FieldValue> {
    derived_type(config, name)?;
    Some(derived_hval(task, name).map_or(FieldValue::Missing, from_hval))
}

/// A derived field's value on `task`, read by the collector's `returns` type
/// when `ty` is `Some`, the way [`crate::model::fields::extra`] reads a
/// declared `x-<ns>` field.
///
/// [`FieldValue::Missing`] when the collector's filter excludes the task, the
/// config lacks the collector, or the record path misses. [`FieldValue::Record`]
/// for a record value, which has no comparable value and no cell.
#[must_use]
pub fn derived_extra(task: &Task, name: &str, ty: Option<&Shape>) -> FieldValue {
    derived_hval(task, name).map_or(FieldValue::Missing, |value| {
        from_extra(value, ty).unwrap_or(FieldValue::Record(Vec::new()))
    })
}

#[cfg(test)]
#[path = "derived_tests.rs"]
mod tests;
