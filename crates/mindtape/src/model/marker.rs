//! Marker-field projection: the typed reads [`crate::model::Task::from_marker`]
//! performs over a harvested `mindtape.task` marker.
//!
//! Every read here is total. A value that does not match the Typst shape the
//! field projects into becomes a [`ShapeError`] on the task instead of an
//! absent value. [`crate::validate()`] then fails `check` on any of them
//! regardless of project config. That covers the half of the authoring surface
//! the prelude cannot police: everything that reaches the marker intact is the
//! Rust layer's to validate. Reading such a value as "unset" is the one answer
//! that tells the author nothing.
//!
//! # Naming a position
//!
//! A report's [`field`](ShapeError::field) is the path an author can count to
//! in their own source, extending the field name the way
//! [`crate::link::parse_links`] does for `links[1][0]`:
//!
//! | what | path |
//! | --- | --- |
//! | the field itself | `tags` |
//! | an array element | `tags[1]` |
//! | a dict entry | `estimate.days` |
//! | a nested one | `priority.inputs.impact`, `status.date` |
//!
//! # What `none` means
//!
//! A `none` dict entry reads as an unset key, never a report. The prelude's
//! helpers pass their own defaults through, so `ice(impact: 8)` arrives with
//! `confidence: none` and `ease: none` in `inputs`, and an omitted field is
//! `none` by the same route. The reader reports a `none` array element like any
//! other wrong-typed one. An array has no unset slot, so a `none` in it is a
//! value the author wrote.

use std::collections::BTreeMap;

use typst_harvest::HVal;

use crate::model::Status;

/// A core field, or an element inside one, whose marker value did not match its
/// expected Typst shape (a string where `tags:` expects an array, a number
/// where `tags[1]` expects a string). [`crate::model::Task::from_marker`]
/// detects it, the only place that still sees the raw, un-degraded value,
/// instead of silently coercing it away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeError {
    /// Field path: the field name, plus the offending position inside it when
    /// the mismatch is an element (`tags[1]`, `estimate.days`).
    pub field: String,
    /// Human-readable cause, naming the expected shape and the value it found.
    pub message: String,
}

/// What a numeric field (`priority`) accepts.
/// What the `status:` field accepts.
const STATUS_EXPECTED: &str = "a status like `wip(2026, 6, 14)`";

/// A present, non-`none` marker field. `none` reads as absent, which keeps an
/// omitted field and an explicitly-defaulted one indistinguishable. The
/// prelude's parameter defaults emit that for every unset slot.
pub(crate) fn field<'a>(fields: Option<&'a HVal>, key: &str) -> Option<&'a HVal> {
    fields
        .and_then(|dict| dict.get(key))
        .filter(|value| !value.is_null())
}

/// A scalar string field (`title`, the date slots), reported against its own
/// name when it holds anything else.
pub(crate) fn field_str(
    fields: Option<&HVal>,
    key: &str,
    errors: &mut Vec<ShapeError>,
) -> Option<String> {
    as_string(field(fields, key), key, errors)
}

/// An optional string entry of a marker sub-dict, reported as `<path>.<key>`.
pub(crate) fn dict_str(
    dict: &BTreeMap<String, HVal>,
    path: &str,
    key: &str,
    errors: &mut Vec<ShapeError>,
) -> Option<String> {
    as_string(dict.get(key), &format!("{path}.{key}"), errors)
}

/// A required string entry of a marker sub-dict. Absent and `none` report as
/// `found none` rather than read as unset. A prelude helper builds the
/// sub-dicts this serves and always writes the key, so a missing one is a
/// malformed marker, not an omitted option.
pub(crate) fn dict_str_required(
    dict: &BTreeMap<String, HVal>,
    path: &str,
    key: &str,
    errors: &mut Vec<ShapeError>,
) -> Option<String> {
    let path = format!("{path}.{key}");
    let Some(value) = dict.get(key).filter(|value| !value.is_null()) else {
        errors.push(shape_message(&path, "expected a string, found none"));
        return None;
    };
    as_string(Some(value), &path, errors)
}

/// `value` as a string, reporting against `path` when it is present holding
/// another type. Absent or `none` yields `None` with no report, and whether
/// that is legal is the caller's question, not this one's.
fn as_string(value: Option<&HVal>, path: &str, errors: &mut Vec<ShapeError>) -> Option<String> {
    let value = value.filter(|value| !value.is_null())?;
    let Some(text) = value.as_str() else {
        errors.push(shape_error(path, "a string", value));
        return None;
    };
    Some(text.to_owned())
}

/// Project the `status:` field: the prelude's `(name, date, note)` dict. A
/// value that is not a dict at all, or a dict carrying no `name`, loses the
/// whole status, which reports against `status`. A wrong-typed part of an
/// otherwise readable status reports against that part.
pub(crate) fn parse_status(value: Option<&HVal>, errors: &mut Vec<ShapeError>) -> Option<Status> {
    let value = value?;
    let Some(dict) = value.as_dict() else {
        errors.push(shape_error("status", STATUS_EXPECTED, value));
        return None;
    };
    if dict.get("name").is_none_or(HVal::is_null) {
        errors.push(shape_message(
            "status",
            &format!("expected {STATUS_EXPECTED}, found a status with no `name`"),
        ));
        return None;
    }
    let name = dict_str(dict, "status", "name", errors)?;
    Some(Status {
        name,
        date: dict_str(dict, "status", "date", errors),
        note: dict_str(dict, "status", "note", errors),
    })
}

/// Project an array of strings (`tags`). A non-string entry reports as
/// `<field>[<index>]` rather than dropped. A mistyped tag then specifies its
/// own position instead of reading as one tag fewer.
pub(crate) fn parse_str_array(
    value: Option<&HVal>,
    field_name: &str,
    errors: &mut Vec<ShapeError>,
) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        errors.push(shape_error(field_name, "an array", value));
        return Vec::new();
    };
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(text) = item.as_str() {
            out.push(text.to_owned());
        } else {
            errors.push(shape_error(
                &format!("{field_name}[{index}]"),
                "a string",
                item,
            ));
        }
    }
    out
}

/// Build a [`ShapeError`] naming `field_name`, the expected shape, and the
/// Typst kind of what was actually found.
pub(crate) fn shape_error(field_name: &str, expected: &str, value: &HVal) -> ShapeError {
    ShapeError {
        field: field_name.to_owned(),
        message: format!("expected {expected}, found {}", hval_kind(value)),
    }
}

/// Build a [`ShapeError`] with a hand-written cause. These are the reports
/// whose "found" half is not a Typst kind: a weekday name that is not one, or a
/// dict missing a key the shape requires.
pub(crate) fn shape_message(field_name: &str, message: &str) -> ShapeError {
    ShapeError {
        field: field_name.to_owned(),
        message: message.to_owned(),
    }
}

fn hval_kind(value: &HVal) -> &'static str {
    match value {
        HVal::Null => "none",
        HVal::Bool(_) => "a boolean",
        HVal::Int(_) | HVal::Float(_) => "a number",
        HVal::Str(_) => "a string",
        HVal::Date(_) => "a date",
        HVal::Array(_) => "an array",
        HVal::Dict(_) => "a dict",
    }
}

#[cfg(test)]
#[path = "marker_tests.rs"]
mod tests;
