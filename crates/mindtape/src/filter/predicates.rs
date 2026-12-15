//! Value helpers the filter query reads: extension-slot values, estimate
//! units, commit-state existence, the default `contains` haystack, text-only
//! field values and path-set error mapping. `exists` alone reads the [`Ctx`],
//! for the commit state it carries. Every other function here is pure over
//! `Task` and `Config`.

use crate::config::Config;
use crate::filter::{Ctx, FilterError};
use crate::git::state::PathSetError;
use crate::model::Task;
use crate::model::fields::{self as fields, FieldValue};

/// `x-<ns>`: an extension slot's value through [`crate::model::fields::extra`],
/// read by the type `[tasks.fields]` declares and walking a dotted record path,
/// declared or not. An unset slot is [`FieldValue::Missing`]. A dict has no
/// value to compare, so reading one is an error that points at `in`.
pub(crate) fn extra_value(
    task: &Task,
    name: &str,
    config: &Config,
) -> Result<FieldValue, FilterError> {
    let value = crate::model::dict_field::value(task, name, config)
        .unwrap_or_else(|| fields::extra(task, name, fields::extra_type(config, name)));
    if matches!(value, FieldValue::Record(_)) {
        return Err(FilterError::Invalid(format!(
            "'{name}' holds a dict; test a key with it, as in \"key\" in {name}"
        )));
    }
    Ok(value)
}

/// `estimate.<unit>`: one unit of the estimate dict, read as a number, for
/// any unit name, since mindtape knows none of them. `None` when `name` is not
/// an estimate unit at all. An absent unit is [`FieldValue::Missing`], like any
/// absent numeric field. A unit outside a declared `[tasks.estimate] units` is
/// an unknown field, so a saved expression that references one fails at load.
pub(crate) fn estimate_unit(
    task: &Task,
    name: &str,
    config: &Config,
) -> Option<Result<FieldValue, FilterError>> {
    let unit = name.strip_prefix("estimate.")?;
    let declared = &config.tasks.estimate.units;
    if !declared.is_empty() && !declared.iter().any(|known| known == unit) {
        return Some(Err(FilterError::UnknownField(name.to_owned())));
    }
    Some(Ok(task
        .estimate
        .get(unit)
        .map_or(FieldValue::Missing, |value| {
            FieldValue::Num(*value)
        })))
}

/// `exists`: whether the commit state the caller reads holds the task's file at
/// all. Only a task-scope commit rule's state wrappers give it a meaning. An
/// ordinary filter reads loaded tasks, which exist by construction, so it
/// refuses the predicate rather than answer a constant.
pub(crate) fn exists(ctx: &Ctx) -> Result<bool, FilterError> {
    ctx.exists.ok_or_else(|| {
        FilterError::call(
            "'exists' reads a commit state, and only a task-scope commit rule has one",
            "head(exists)",
        )
    })
}

/// Built-in default `contains` haystack for a call with no field argument,
/// absent a `[ls] contains-fields` key: the prose surface. Tags have `in tags`
/// and every scalar field has a comparison operator, so neither belongs in an
/// implicit text sweep. Deliberately narrow: a default applied
/// uniformly across every project inherits the strictest constraint of
/// anything that could land in it. Widening this for everyone is the wrong
/// move. A project opts in via `[ls] contains-fields` instead (see
/// [`default_contains_fields`]).
const DEFAULT_CONTAINS_FIELDS: [&str; 3] = ["title", "id", fields::BODY_FIELD];

/// The default substring-match haystack comes from the project's
/// `[ls] contains-fields` when set, else [`DEFAULT_CONTAINS_FIELDS`] unchanged.
/// Config load already
/// validated a configured list against [`crate::model::fields::is_contains_field`]
/// (`crate::config::ls::deserialize_contains_fields`), so every name here
/// passes that check.
pub fn default_contains_fields(config: &Config) -> Vec<String> {
    if config.ls.contains_fields.is_empty() {
        DEFAULT_CONTAINS_FIELDS
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    } else {
        config.ls.contains_fields.clone()
    }
}

/// The text of a text-only field, which `.contains()` and regex matching
/// read: `body` is [`Task::body`] (marker-free), `note` joins every
/// `links[].note` ([`joined_notes`]), and `tags` joins authored and derived
/// tags ([`Task::all_tags`]). `None` for any other name.
pub(crate) fn text_only_value(task: &Task, name: &str) -> Option<String> {
    match name {
        fields::BODY_FIELD => Some(task.body.clone()),
        fields::NOTE_FIELD => Some(joined_notes(task)),
        fields::TAGS_FIELD => Some(task.all_tags().join(" ")),
        _ => None,
    }
}

/// Every `links[].note` on `task`, space-joined so a needle cannot spuriously
/// span the boundary between two adjacent notes.
fn joined_notes(task: &Task) -> String {
    task.links
        .iter()
        .filter_map(|link| link.note.as_deref())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A path-set failure as the filter error of the call `prefix` names.
pub(crate) fn path_set_error(err: PathSetError, prefix: &str) -> FilterError {
    match err {
        PathSetError::Unknown { name, unknown } => FilterError::UnknownPathSet { name, unknown },
        PathSetError::Invalid(message) => FilterError::Invalid(format!("{prefix} {message}")),
    }
}

#[cfg(test)]
#[path = "predicates_changed_tests.rs"]
mod changed_tests;

#[cfg(test)]
#[path = "predicates_touches_tests.rs"]
mod touches_tests;

pub(crate) use super::predicates_literal::{changed_literal, count_paths_named, touches_path};
