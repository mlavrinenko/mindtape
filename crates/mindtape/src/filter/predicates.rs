//! Presence and membership, extension-slot values, staleness, changed-path
//! count, commit-state existence and substring-search arms of the filter
//! language's function dispatch
//! (`has`/`miss`/`contains`/`stale`/`changed`/`exists`), split out of
//! `filter/mod.rs` (file-size gate). Each function here is pure over `Task`
//! (plus `Config` where a field needs one to resolve, such as a framework
//! priority). `exists` alone reads the `Ctx`, for the commit state it carries.
//! The dispatcher itself (`filter::function`) stays put and calls into these.

use std::collections::BTreeSet;

use evalexpr::{DefaultNumericTypes, Node, Operator};
use typst_harvest::HVal;

use crate::config::Config;
use crate::filter::compare::compare;
use crate::filter::expr::{call_args, extract_identifier, extract_literal, identifier_of};
use crate::filter::{Ctx, FilterError, field_value};
use crate::git::state::{PathFilter, PathSetError, StateSet};
use crate::model::Task;
use crate::model::fields::{self as fields, FieldValue};
use crate::num_text::format_num;

pub(crate) fn present(task: &Task, name: &str, config: &Config) -> Result<bool, FilterError> {
    match name {
        "tags" => Ok(!task.tags.is_empty() || !task.derived_tags.is_empty()),
        "estimate" => Ok(!task.estimate.is_empty()),
        slot if fields::is_extra(slot) => {
            crate::filter::declared_extra(slot, config)?;
            Ok(crate::model::dict_field::present(task, slot, config)
                .unwrap_or_else(|| fields::walk(task, slot).is_some()))
        }
        other => Ok(!matches!(
            field_value(task, other, config)?,
            FieldValue::Missing
        )),
    }
}

/// `has(field)` / `has(field, value)`. One argument tests presence
/// ([`present`]), and a second tests membership ([`holds`]).
pub(crate) fn has_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    config: &Config,
) -> Result<bool, FilterError> {
    let name = |node| extract_identifier(node).map_err(FilterError::Invalid);
    match call_args(children).as_slice() {
        [field] => present(task, &name(field)?, config),
        [field, value] => {
            let value = extract_literal(value).map_err(FilterError::Invalid)?;
            holds(task, &name(field)?, &value, config)
        }
        _ => Err(FilterError::call(
            "has() takes a field and an optional value",
            "has(x-machine, \"alpha\")",
        )),
    }
}

/// Whether field `name` holds `value`: a list holds it as an element, a scalar
/// equals it, a dict-valued field (`estimate`, an `x-<ns>` slot) has it as a
/// key. A missing field doesn't hold it.
fn holds(task: &Task, name: &str, value: &str, config: &Config) -> Result<bool, FilterError> {
    if fields::is_extra(name) {
        crate::filter::declared_extra(name, config)?;
    }
    if fields::is_derived(name) {
        if fields::derived_type(config, name).is_none() {
            return Err(FilterError::UnknownField(name.to_owned()));
        }
        return Ok(match fields::derived_hval(task, name) {
            Some(HVal::Dict(entries)) => entries.contains_key(value),
            Some(HVal::Array(_)) => match field_value(task, name, config)? {
                FieldValue::List(items) => items
                    .iter()
                    .any(|item| compare(&Operator::Eq, item, value, None)),
                _ => false,
            },
            Some(_) => compare(
                &Operator::Eq,
                &field_value(task, name, config)?,
                value,
                fields::atom_of(config, name),
            ),
            None => false,
        });
    }
    match fields::held(task, name) {
        Some(HVal::Dict(entries)) => return Ok(entries.contains_key(value)),
        Some(list @ HVal::Array(_)) => {
            let ty = fields::extra_type(config, name);
            if let Some(FieldValue::List(items)) = fields::from_extra(&list, ty) {
                return Ok(items
                    .iter()
                    .any(|item| compare(&Operator::Eq, item, value, None)));
            }
        }
        _ => {}
    }
    Ok(match field_value(task, name, config)? {
        FieldValue::List(items) => items
            .iter()
            .any(|item| compare(&Operator::Eq, item, value, None)),
        scalar => compare(&Operator::Eq, &scalar, value, fields::atom_of(config, name)),
    })
}

/// `x-<ns>`: an extension slot's value through [`crate::model::fields::extra`],
/// read by the type `[tasks.fields]` declares and walking a dotted record path,
/// declared or not. An unset slot is [`FieldValue::Missing`]. A dict has no
/// value to compare, so reading one is an error that points at `has()`.
pub(crate) fn extra_value(
    task: &Task,
    name: &str,
    config: &Config,
) -> Result<FieldValue, FilterError> {
    let value = crate::model::dict_field::value(task, name, config)
        .unwrap_or_else(|| fields::extra(task, name, fields::extra_type(config, name)));
    if matches!(value, FieldValue::Record) {
        return Err(FilterError::Invalid(format!(
            "'{name}' holds a dict; test it with has(), as in has({name}, \"key\")"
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

/// `changed("<states>", "<glob>"…)`: how many distinct paths git reports
/// changed in `states` that the globs admit. `dry` validates the arguments and
/// counts zero without reading git, for the config-load dry run.
pub(crate) fn changed_count(
    children: &[Node<DefaultNumericTypes>],
    config: &Config,
    dry: bool,
) -> Result<f64, FilterError> {
    let args = call_args(children);
    let Some((states_node, glob_nodes)) = args.split_first() else {
        return Err(FilterError::call(
            "changed() needs the git states to read",
            "changed(\"staged+worktree\", \"src/**\")",
        ));
    };
    let invalid = |err: String| FilterError::Invalid(format!("changed(): {err}"));
    let states =
        StateSet::parse(&extract_literal(states_node).map_err(invalid)?).map_err(invalid)?;
    let globs = glob_nodes
        .iter()
        .map(|node| extract_literal(node).map_err(invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let admitted = PathFilter::resolve(&globs, config.compiled_dicts())
        .map_err(|err| path_set_error(err, "changed():"))?;
    if dry {
        return Ok(0.0);
    }
    let git_status = config.git.status().map_err(|reason| FilterError::Git {
        call: "changed",
        reason,
    })?;
    // Status already lists a rename once, at its destination.
    Ok(admitted.count(git_status.paths(states), &[]) as f64)
}

/// `touches("<path>")`: whether a commit that changed the repository-relative
/// `path` names the task in its trailer ([`crate::commit::refs`]). The dry run
/// checks the argument and returns false without reading git.
pub(crate) fn touches(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<bool, FilterError> {
    let args = call_args(children);
    let [path] = args.as_slice() else {
        return Err(FilterError::call(
            "touches() takes one path",
            "touches(\"src/lib.rs\")",
        ));
    };
    let path =
        extract_literal(path).map_err(|err| FilterError::Invalid(format!("touches() {err}")))?;
    if ctx.dry {
        return Ok(false);
    }
    let touched = ctx
        .config
        .git
        .touching(&path, ctx.config, ctx.readiness.set().tasks())
        .map_err(|reason| FilterError::Git {
            call: "touches",
            reason,
        })?;
    Ok(touched.stems.contains(&crate::commit::task_stem(ctx.task)))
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

pub(crate) fn is_stale(task: &Task, days: u64) -> bool {
    let threshold = crate::date::days_ago_iso(days);
    if let Some(rev) = &task.reviewed {
        rev.as_str() < threshold.as_str()
    } else if let Some(ref_date) = task.status.as_ref().and_then(|s| s.date.as_deref()) {
        ref_date < threshold.as_str()
    } else {
        true
    }
}

fn contains_ci(value: &FieldValue, needle: &str) -> bool {
    let haystack = match value {
        FieldValue::Str(text) => text.clone(),
        FieldValue::Num(num) => format_num(*num),
        FieldValue::Missing | FieldValue::List(_) | FieldValue::Record => return false,
    };
    fold_case(&haystack).contains(&fold_case(needle))
}

/// The case fold every case-insensitive text predicate shares, so `contains()`
/// and `starts_with()` can never disagree on which spellings match.
pub(crate) fn fold_case(text: &str) -> String {
    text.to_lowercase()
}

/// Built-in default `contains()` haystack for a call with no field argument,
/// absent a `[ls] contains-fields` key: the prose surface. Tags have
/// `has_tag()` and every scalar field has a comparison operator, so neither
/// belongs in an implicit text sweep. Deliberately narrow: a default applied
/// uniformly across every project inherits the strictest constraint of
/// anything that could land in it. Widening this for everyone is the wrong
/// move. A project opts in via `[ls] contains-fields` instead (see
/// [`default_contains_fields`]).
const DEFAULT_CONTAINS_FIELDS: [&str; 3] = ["title", "id", fields::BODY_FIELD];

/// The default `contains()` haystack: the project's `[ls] contains-fields`
/// when set, else [`DEFAULT_CONTAINS_FIELDS`] unchanged. Config load already
/// validated a configured list against [`crate::model::fields::is_contains_field`]
/// (`crate::config::ls::deserialize_contains_fields`), so every name here
/// passes that check.
fn default_contains_fields(config: &Config) -> Vec<String> {
    if config.ls.contains_fields.is_empty() {
        DEFAULT_CONTAINS_FIELDS
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    } else {
        config.ls.contains_fields.clone()
    }
}

/// `contains(needle)` / `contains(needle, field, ...)`: case-insensitive
/// substring, needle first. Zero or more bare field identifiers follow. A call
/// that names none searches [`DEFAULT_CONTAINS_FIELDS`].
///
/// The code resolves and validates every name in full before it matches any
/// name against the needle. It `collect`s into a `Result<Vec<_>, _>`,
/// short-circuiting only on the first invalid one. An `||` fold straight over
/// resolved values would short-circuit on the first hit, letting a bogus name
/// past an already-matching one through unvalidated.
pub(crate) fn contains_call(
    children: &[Node<DefaultNumericTypes>],
    task: &Task,
    config: &Config,
) -> Result<bool, FilterError> {
    let args = call_args(children);
    let Some((needle_node, field_nodes)) = args.split_first() else {
        return Err(FilterError::call(
            "contains() needs the text to look for",
            "contains(\"login\", title)",
        ));
    };
    let needle = extract_literal(needle_node).map_err(FilterError::Invalid)?;

    let names: Vec<String> = if field_nodes.is_empty() {
        default_contains_fields(config)
    } else {
        field_nodes
            .iter()
            .map(|node| extract_identifier(node).map_err(FilterError::Invalid))
            .collect::<Result<Vec<_>, _>>()?
    };
    let values = names
        .iter()
        .map(|name| contains_value(task, name, config))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(values.iter().any(|value| contains_ci(value, &needle)))
}

/// Resolve `name`'s haystack on `task`, for `contains()` and `starts_with()`:
/// a text-only field through [`text_only_value`], anything else through
/// [`field_value`]. Errors outside
/// [`crate::model::fields::is_contains_field`]'s vocabulary.
pub(crate) fn contains_value(
    task: &Task,
    name: &str,
    config: &Config,
) -> Result<FieldValue, FilterError> {
    if !fields::is_contains_field(name) {
        return Err(FilterError::UnknownField(name.to_owned()));
    }
    match text_only_value(task, name) {
        Some(text) => Ok(FieldValue::Str(text)),
        None => field_value(task, name, config),
    }
}

/// The text of a text-only field, which `contains()` and `matches()` both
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

/// `len(field)`: how many items a list field holds. A missing field counts
/// zero, so a gated collector and an empty section read alike.
pub(crate) fn len_value(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<f64, FilterError> {
    let name = one_field(children, "len")?;
    if name == "tags" {
        return Ok(ctx.task.all_tags().len() as f64);
    }
    match field_value(ctx.task, &name, ctx.config)? {
        FieldValue::List(items) => Ok(items.len() as f64),
        FieldValue::Missing => Ok(0.0),
        _ => Err(FilterError::call(
            "len() reads a list field",
            "len(derived.changes) <= 5",
        )),
    }
}

/// `count_paths(field, ...sets)`: how many distinct, normalized paths a
/// `[path]` derived field holds inside the path sets. A missing field counts
/// zero.
pub(crate) fn count_paths_value(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<f64, FilterError> {
    let args = call_args(children);
    let Some((field, sets)) = args.split_first() else {
        return Err(FilterError::call(
            "count_paths() needs a path field",
            "count_paths(derived.changes, \"@source\")",
        ));
    };
    let name = extract_identifier(field)
        .map_err(|err| FilterError::Invalid(format!("count_paths(): {err}")))?;
    let ty = fields::derived_type(ctx.config, &name)
        .ok_or_else(|| FilterError::UnknownField(name.clone()))?;
    if !ty.is_path_list() {
        return Err(FilterError::call(
            "count_paths() reads a [path] field",
            "count_paths(derived.changes, \"@source\")",
        ));
    }
    let globs = sets
        .iter()
        .map(|node| extract_literal(node))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| FilterError::Invalid(format!("count_paths(): {err}")))?;
    let admitted = PathFilter::resolve(&globs, ctx.config.compiled_dicts())
        .map_err(|err| path_set_error(err, "count_paths():"))?;
    if ctx.dry {
        return Ok(0.0);
    }
    let Some(value) = fields::derived_hval(ctx.task, &name) else {
        return Ok(0.0);
    };
    let HVal::Array(items) = value else {
        return Ok(0.0);
    };
    let paths: BTreeSet<String> = items
        .iter()
        .filter_map(HVal::as_str)
        .map(normalize_path)
        .collect();
    Ok(admitted.count(paths.iter().map(String::as_str), &[]) as f64)
}

/// Refuse a comparison against a list or record derived field: only a scalar
/// compares. `has()`, `len()` and `count_paths()` still read the collection.
pub(crate) fn refuse_derived_collection(
    node: &Node<DefaultNumericTypes>,
    config: &Config,
) -> Result<(), FilterError> {
    let Some(name) = identifier_of(node) else {
        return Ok(());
    };
    if !fields::is_derived(&name) {
        return Ok(());
    }
    let Some(ty) = fields::derived_type(config, &name) else {
        return Ok(());
    };
    if ty.is_scalar() {
        return Ok(());
    }
    Err(FilterError::Invalid(format!(
        "`{name}` is {}; use len(), count_paths(), or has() instead of comparing it",
        ty.describe()
    )))
}

/// The one field identifier a function takes.
fn one_field(
    children: &[Node<DefaultNumericTypes>],
    function: &str,
) -> Result<String, FilterError> {
    let args = call_args(children);
    let [field] = args.as_slice() else {
        return Err(FilterError::Invalid(format!(
            "{function}() needs one field"
        )));
    };
    extract_identifier(field).map_err(FilterError::Invalid)
}

/// A path as the path sets read it: `\` becomes `/`, `.` components drop,
/// `..` folds lexically, and repeated separators collapse.
fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let path = path.trim().replace('\\', "/");
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}
