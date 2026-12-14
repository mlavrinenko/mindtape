//! The load-time checks on a saved filter expression. [`expr_problem`] and
//! [`expr_problem_in_set`] say what makes one unusable. [`undeclared_extra`]
//! names an `x-` slot no field declares, and [`unknown_path`] a dotted path a
//! declared type does not carry. Split out of `filter/mod.rs` for the
//! file-size gate.

use std::collections::BTreeSet;

use super::{Filter, FilterError, Readiness};
use crate::config::Config;
use crate::model::Task;
use crate::model::fields;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// What makes one saved filter expression unusable, if anything. A syntax
/// error, or a structural problem a dry-run against `probe` surfaces: an
/// unknown field, an unknown view, an unknown dictionary, an invalid regex.
///
/// The load-time half of every config section that stores an expression
/// (`required`, `[[tasks.limits]]`, `[[tasks.rules]]`). Each of those calls it
/// once per expression from [`crate::config::Config::validate`] and prefixes
/// the answer with its own dotted TOML path. A malformed expression is then one
/// config error at load rather than a surprise per artifact, or, for a rule,
/// one violation per artifact.
///
/// The dry run never reads git. A `changed()` call has its states and globs
/// checked and counts zero, so loading a config outside a repository is not an
/// error, and loading one inside it costs no `git status`.
///
/// One error is not this function's to report: an undeclared `derived.<name>`
/// belongs to [`unknown_derived`], which carries the file, the line and the
/// nearest declared name. See [`dry_problem`].
#[must_use]
pub(crate) fn expr_problem(source: &str, probe: &Task, config: &Config) -> Option<Problem> {
    match Filter::parse(source) {
        Err(err) => Some(problem_of(&err)),
        Ok(filter) => filter
            .eval(probe, config, &Readiness::empty(), true)
            .err()
            .and_then(|err| dry_problem(&err, config)),
    }
}

/// [`problem_of`] for a dry run, which drops the one error another check owns:
/// an [`super::FilterError::UnknownField`] naming an undeclared
/// `derived.<name>`. [`unknown_derived`] reports that name with the file, the
/// line and the nearest declared one, so the dry run's copy would be a second,
/// worse report of the same mistake. Every other error still surfaces.
fn dry_problem(err: &super::FilterError, config: &Config) -> Option<Problem> {
    match err {
        super::FilterError::UnknownField(name)
            if fields::is_derived(name) && fields::derived_type(config, name).is_none() =>
        {
            None
        }
        // [`undeclared_extra`] reports the name with its declaration, so the
        // dry run's copy would be a second, worse report of the same mistake.
        super::FilterError::UndeclaredXField { .. } => None,
        _ => Some(problem_of(err)),
    }
}

/// `err` as a problem, carrying the dictionary candidates an unknown `in_dict`
/// could have meant.
pub(crate) fn problem_of(err: &super::FilterError) -> Problem {
    let problem = Problem::new(err.to_string());
    match err {
        super::FilterError::UnknownDict { unknown, .. }
        | super::FilterError::UnknownStatus { unknown, .. }
        | super::FilterError::UnknownPathSet { unknown, .. } => problem.with(unknown.clone()),
        super::FilterError::UnknownProperty {
            property, known, ..
        } => problem.with(Unknown::among(property, known.iter().map(String::as_str))),
        super::FilterError::NoDictionary { root, .. } => problem.hint(format!(
            "add `enum = [\"@dicts.<name>\"]` to [tasks.fields.{root}]"
        )),
        super::FilterError::UnknownField(name) if name == "role" => problem.hint(super::ROLE_HINT),
        super::FilterError::UnknownField(name) => match super::removed_field_hint(name) {
            Some(hint) => problem.hint(hint),
            None => problem,
        },
        super::FilterError::UnknownPath { root, declared, .. } => {
            problem.hint(super::declared_type_hint(root, declared))
        }
        _ => problem,
    }
}

/// The first `x-` name `source` reads that `[tasks.fields]` does not declare,
/// as a load-time problem with the nearest declared slot. A dotted path
/// compares its root. `x-goals.product.effect` fails while `[tasks.fields]`
/// lacks `x-goals`. Empty for an expression that does not parse, since another
/// check reports the syntax error.
///
/// [`expr_problem`]'s dry run already refuses an undeclared name in a
/// comparison, but `has(x-team)` and `len(x-team)` read a field without
/// comparing it. This scan covers the same stored filters
/// [`crate::config::warnings::filters`] lists. Every position then fails load.
#[must_use]
pub(crate) fn undeclared_extra(source: &str, config: &Config) -> Option<Problem> {
    let declared: Vec<String> = config
        .tasks
        .fields
        .keys()
        .filter(|name| fields::is_extra(name))
        .cloned()
        .collect();
    let name = first_refused(source, |name| {
        !fields::is_extra(name) || config.tasks.declares(name)
    })?;
    let root = fields::root_of(&name);
    Some(
        Problem::new(format!(
            "undeclared x-field: {name}; declare it in [tasks.fields.{root}]"
        ))
        .with(Unknown::among(root, declared.iter().map(String::as_str))),
    )
}

/// The first `x-<ns>` path a filter reads that `[tasks.fields]` declares a type
/// for but does not carry, as a load-time problem. A record path or a property
/// of a dictionary the field's `enum` references carries a dotted name. Empty
/// for an expression that does not parse, since another check reports the
/// syntax error.
///
/// `has(x-goals.nope)` and `len(x-goals.nope)` read a field without comparing
/// it, so the dry run alone would not reach every saved filter. This scan
/// covers the same stored filters [`undeclared_extra`] reads.
#[must_use]
pub(crate) fn unknown_extra_path(source: &str, config: &Config) -> Option<Problem> {
    let name = first_refused(source, |name| {
        !fields::is_extra(name)
            || (config.tasks.declares(name)
                && (fields::carries_path(config, name)
                    || crate::model::dict_field::is_property(config, name)))
    })?;
    if let Some(refusal) = crate::model::dict_field::refusal(config, &name) {
        return Some(problem_of(&super::FilterError::from_refusal(refusal)));
    }
    Some(problem_of(&unknown_path(&name, config)?))
}

/// The refusal for a dotted `x-<ns>` path the type `[tasks.fields]` declares
/// for its root does not carry, as the filter error a stored filter and a
/// command-line filter both report. `None` when the type carries the path, when
/// the name reads a dictionary property, or when the config doesn't declare a
/// type for the root, which [`undeclared_extra`] reports instead.
pub(crate) fn unknown_path(name: &str, config: &Config) -> Option<FilterError> {
    if fields::carries_path(config, name) || crate::model::dict_field::is_property(config, name) {
        return None;
    }
    let ty = fields::extra_type(config, name)?;
    Some(FilterError::UnknownPath {
        name: name.to_owned(),
        root: fields::root_of(name).to_owned(),
        declared: ty.describe(),
    })
}

/// Refuse the first name `[tasks.fields]` does not declare, or whose declared
/// type lacks its dotted path. [`Filter::check_declared`] calls it, so a
/// command-line filter and a stored one refuse the same names.
pub(crate) fn check_declared(names: &BTreeSet<String>, config: &Config) -> Result<(), FilterError> {
    for name in names {
        let root = fields::root_of(name).to_owned();
        if fields::is_extra(&root) && !config.tasks.declares(&root) {
            return Err(FilterError::UndeclaredXField {
                name: name.clone(),
                root,
            });
        }
        if let Some(unit) = name.strip_prefix("estimate.")
            && !config.tasks.estimate.units.is_empty()
            && !config
                .tasks
                .estimate
                .units
                .iter()
                .any(|known| known == unit)
        {
            return Err(FilterError::UnknownField(name.clone()));
        }
        if let Some(refusal) = crate::model::dict_field::refusal(config, name) {
            return Err(FilterError::from_refusal(refusal));
        }
        if let Some(err) = unknown_path(name, config) {
            return Err(err);
        }
    }
    Ok(())
}

/// [`expr_problem`] for an expression evaluated over the loaded set (a
/// `[[tasks.rules]]` entry, an `[[on.flip]]` hook), so `count(...)` passes the
/// dry run: the probe is its own one-task set. The run is dry, so loading
/// never reads git for `changed()` or `touches()`.
#[must_use]
pub(crate) fn expr_problem_in_set(source: &str, probe: &Task, config: &Config) -> Option<Problem> {
    let set = Readiness::compute(std::slice::from_ref(probe), config);
    match Filter::parse(source) {
        Err(err) => Some(problem_of(&err)),
        Ok(filter) => filter
            .eval(probe, config, &set, true)
            .err()
            .and_then(|err| dry_problem(&err, config)),
    }
}

/// [`expr_problem_in_set`] for an `[[on.add]]` `when`: the dry run binds the
/// probe as its own pre-hook draft, so `old("field")` resolves instead of
/// refusing as add-only outside a hook.
#[must_use]
pub(crate) fn expr_problem_add(source: &str, probe: &Task, config: &Config) -> Option<Problem> {
    let set = Readiness::compute(std::slice::from_ref(probe), config);
    match Filter::parse(source) {
        Err(err) => Some(problem_of(&err)),
        Ok(filter) => filter
            .eval_with_old(super::Eval {
                task: probe,
                old: Some(probe),
                config,
                readiness: &set,
                dry: true,
            })
            .err()
            .map(|err| problem_of(&err)),
    }
}

/// The first name `source` reads that `keep` rejects, in name order, because
/// [`Filter::names`] returns a set. `None` for an expression that does not
/// parse, since another check reports the syntax error.
fn first_refused(source: &str, keep: impl Fn(&str) -> bool) -> Option<String> {
    Filter::parse(source)
        .ok()?
        .names()
        .into_iter()
        .find(|name| !keep(name))
}

/// The first `derived.<name>` a filter reads that the collectors don't declare,
/// as a load-time problem. Empty for an expression that does not parse, since
/// another check reports the syntax error.
///
/// `has(derived.x, value)` and `len(derived.x)` read a field without
/// comparing it, so the dry run alone would not reach every saved filter. This
/// scan covers body rules, views, `[[ls.rules]]` and `[rm]` too.
#[must_use]
pub(crate) fn unknown_derived(source: &str, config: &Config) -> Option<Problem> {
    let name = first_refused(source, |name| {
        !fields::is_derived(name) || fields::derived_type(config, name).is_some()
    })?;
    let known: Vec<String> = config
        .tasks
        .collectors
        .iter()
        .map(|spec| format!("derived.{}", spec.name))
        .collect();
    Some(
        Problem::new(format!("unknown derived field: {name}"))
            .with(Unknown::among(&name, known.iter().map(String::as_str))),
    )
}
