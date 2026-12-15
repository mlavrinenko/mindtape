//! The load-time checks on a saved filter expression. [`checked_filter`]
//! compiles one source once against its config and calls it over a probe task.
//! [`expr_problem`] and [`expr_problem_in_set`] say what makes it unusable.
//! Split out of `filter/mod.rs` for the file-size gate.

use std::collections::BTreeSet;

use super::probe::{add_estimate_literals, add_estimate_units};
use super::{Filter, FilterError, Readiness};
use crate::config::Config;
use crate::model::Task;
use crate::model::fields;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// What one stored filter runs against: its surface's probe task, whether it
/// reads a set, and the add hook's pre-hook draft when one exists.
#[derive(Clone, Copy)]
pub(crate) struct Probe<'a> {
    pub(crate) task: &'a Task,
    pub(crate) set: bool,
    pub(crate) old: Option<&'a Task>,
}

/// Compile `source` once against `config`, check the names its binding list
/// cannot answer, and call it once over `probe`. The compile reports a typo or
/// a syntax error in the author's own text. The call catches a wrong type and
/// the language's own value refusals.
///
/// # Errors
/// The first problem, with key-less text the caller prefixes with its dotted
/// TOML path.
pub(crate) fn checked_filter(
    source: &str,
    probe: Probe<'_>,
    config: &Config,
) -> Result<Filter, Problem> {
    let filter = Filter::parse(source).map_err(|err| problem_of(&err))?;
    check_filter(&filter, probe, config)?;
    Ok(filter)
}

/// [`checked_filter`] over an already parsed filter, so a caller that needs
/// the filter's static facts does not parse it twice.
pub(crate) fn check_filter(
    filter: &Filter,
    probe: Probe<'_>,
    config: &Config,
) -> Result<(), Problem> {
    if let Err(err) = filter.compile_raw(config) {
        return Err(load_problem(err, config, filter.source()));
    }
    let mut task = probe.task.clone();
    add_estimate_units(&mut task, filter.names().iter().map(String::as_str));
    if let Some(source) = filter.source() {
        add_estimate_literals(&mut task, source);
    }
    let old_task = probe.old.map(|old| {
        let mut old = old.clone();
        add_estimate_units(&mut old, filter.names().iter().map(String::as_str));
        if let Some(source) = filter.source() {
            add_estimate_literals(&mut old, source);
        }
        old
    });
    let readiness = if probe.set {
        Readiness::compute(std::slice::from_ref(&task), config)
    } else {
        Readiness::empty()
    };
    let ctx = crate::filter::Ctx {
        task: &task,
        config,
        readiness: &readiness,
        depth: 0,
        dry: true,
        exists: None,
        old: old_task.as_ref(),
        legacy: false,
    };
    match crate::filter::record::answer_ctx(filter, &ctx) {
        Ok(_) => Ok(()),
        Err(err) => Err(load_problem(err, config, filter.source())),
    }
}

/// What makes one saved filter expression unusable, if anything. A syntax
/// error, an unknown name, a wrong type, or a value refusal the one call over
/// `probe` surfaces.
///
/// The load-time half of every config section that stores an expression
/// (`required`, `[[tasks.limits]]`, `[[tasks.rules]]`). Each of those calls it
/// once per expression from [`crate::config::Config::validate`] and prefixes
/// the answer with its own dotted TOML path.
///
/// The call never reads git. A `changed()` call has its states and globs
/// checked and counts zero, so loading a config outside a repository is not an
/// error, and loading one inside it costs no `git status`.
#[must_use]
pub(crate) fn expr_problem(source: &str, probe: &Task, config: &Config) -> Option<Problem> {
    checked_filter(
        source,
        Probe {
            task: probe,
            set: false,
            old: None,
        },
        config,
    )
    .err()
}

/// `err` as the problem a load reports. A Typst diagnostic carries its key-less
/// message with the author's line and column. The unknown-name hint comes from
/// the same binding list the compile used. A refusal without a solver position
/// gets one from the author's source when the name is visible there.
fn load_problem(err: FilterError, config: &Config, source: Option<&str>) -> Problem {
    match err {
        FilterError::Expr(err) => expr_load_problem(&err, config),
        FilterError::UndeclaredXField { name, root } => {
            let problem = undeclared_extra_problem(&name, &root, config);
            placed(problem, source, &name).or_place(source, &root)
        }
        FilterError::UnknownField(name)
            if fields::is_derived(&name) && fields::derived_type(config, &name).is_none() =>
        {
            let problem = derived_problem(&name, config);
            placed(problem, source, &name)
        }
        FilterError::UnknownField(ref name)
        | FilterError::UnknownProperty { ref name, .. }
        | FilterError::NoDictionary { ref name, .. }
        | FilterError::UnknownPath { ref name, .. } => {
            let problem = problem_of(&err);
            placed(problem, source, name)
        }
        FilterError::UnknownStatus { ref value, .. } => {
            let problem = problem_of(&err);
            let quoted = format!("\"{value}\"");
            placed(problem, source, &quoted).or_place(source, value)
        }
        other => problem_of(&other),
    }
}

/// Append the author's position of `needle` to `problem`'s text.
fn placed(mut problem: Problem, source: Option<&str>, needle: &str) -> Problem {
    if let Some((line, column)) = source.and_then(|source| position_of(source, needle)) {
        problem
            .text
            .push_str(&format!(" (line {line}, column {column})"));
    }
    problem
}

trait ProblemPosition {
    fn or_place(self, source: Option<&str>, needle: &str) -> Self;
}

impl ProblemPosition for Problem {
    fn or_place(self, source: Option<&str>, needle: &str) -> Self {
        if self.text.contains(" (line ") {
            self
        } else {
            placed(self, source, needle)
        }
    }
}

/// The line and column of the first `needle` in `source`.
fn position_of(source: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    let offset = source.find(needle)?;
    crate::expr::line_column(source, offset)
}

/// A Typst diagnostic as a load problem: `<message> (line L, column C)`.
fn expr_load_problem(err: &crate::expr::ExprError, config: &Config) -> Problem {
    let placed = format!("{} (line {}, column {})", err.message, err.line, err.column);
    if let Some(name) = super::unknown_variable(&err.message) {
        if name.starts_with("x-") && !config.tasks.declares(name) {
            let root = fields::root_of(name).to_owned();
            let text = format!(
                "undeclared x-field: {name}; declare it in [tasks.fields.{root}] (line {}, column {})",
                err.line, err.column
            );
            return Problem::new(text).with(declared_extra_unknown(&root, config));
        }
        if name == "role" {
            return Problem::new(placed).hint(super::ROLE_HINT);
        }
        if let Some(hint) = super::removed_field_hint(name) {
            return Problem::new(placed).hint(hint);
        }
        let names = super::vocabulary::expression_names(config);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let unknown = Unknown::near(name, &refs);
        if unknown.nearest.is_some() {
            return Problem::new(placed).with(unknown);
        }
    }
    let problem = Problem::new(placed);
    match &err.hint {
        Some(hint) => problem.hint(hint.clone()),
        None => problem,
    }
}

/// The nearest undeclared `x-` root a name could have meant, and every declared
/// `x-` field to choose from.
fn declared_extra_unknown(root: &str, config: &Config) -> Unknown {
    let declared: Vec<String> = config
        .tasks
        .fields
        .keys()
        .filter(|name| fields::is_extra(name))
        .cloned()
        .collect();
    Unknown::among(root, declared.iter().map(String::as_str))
}

/// The refusal of an undeclared `x-` name, with the nearest declared slot.
fn undeclared_extra_problem(name: &str, root: &str, config: &Config) -> Problem {
    Problem::new(format!(
        "undeclared x-field: {name}; declare it in [tasks.fields.{root}]"
    ))
    .with(declared_extra_unknown(root, config))
}

/// The refusal of a `derived.<name>` no collector declares.
fn derived_problem(name: &str, config: &Config) -> Problem {
    let known: Vec<String> = config
        .tasks
        .collectors
        .iter()
        .map(|spec| format!("derived.{}", spec.name))
        .collect();
    Problem::new(format!("unknown derived field: {name}"))
        .with(Unknown::among(name, known.iter().map(String::as_str)))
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

/// The first `x-<ns>` path a filter reads that `[tasks.fields]` declares a type
/// for but does not carry, as a load-time problem. Kept for the dictionary
/// property tests. The load path itself compiles each expression.
#[cfg(test)]
#[must_use]
pub(crate) fn unknown_extra_path(source: &str, config: &Config) -> Option<Problem> {
    let name = Filter::parse(source)
        .ok()?
        .names()
        .into_iter()
        .find(|name| {
            !(!fields::is_extra(name)
                || (config.tasks.declares(name)
                    && (fields::carries_path(config, name)
                        || crate::model::dict_field::is_property(config, name))))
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
/// type for the root, which [`check_declared`] reports instead.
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
        if fields::is_derived(name) && fields::derived_type(config, name).is_none() {
            return Err(FilterError::UnknownField(name.clone()));
        }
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
    checked_filter(
        source,
        Probe {
            task: probe,
            set: true,
            old: None,
        },
        config,
    )
    .err()
}

/// [`expr_problem_in_set`] for an `[[on.add]]` `when`: the call binds the probe
/// as its own pre-hook draft, so `old("field")` resolves instead of refusing
/// as add-only outside a hook.
#[must_use]
pub(crate) fn expr_problem_add(source: &str, probe: &Task, config: &Config) -> Option<Problem> {
    checked_filter(
        source,
        Probe {
            task: probe,
            set: true,
            old: Some(probe),
        },
        config,
    )
    .err()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostic(message: &str, hint: Option<&str>) -> crate::expr::ExprError {
        crate::expr::ExprError {
            message: message.to_owned(),
            hint: hint.map(str::to_owned),
            line: 1,
            column: 1,
        }
    }

    #[test]
    fn placement_helpers_cover_empty_needles_placed_problems_and_hints() {
        assert_eq!(position_of("abc", ""), None);
        let already = placed(Problem::new("x"), Some("title"), "title");
        assert_eq!(
            already.clone().or_place(Some("title"), "title").text,
            already.text
        );
        let unplaced = Problem::new("x").or_place(Some("title then"), "title");
        assert!(unplaced.text.contains("(line 1, column 1)"));
        let config = Config::default();
        let x = expr_load_problem(&diagnostic("unknown variable: x-machnie", None), &config);
        assert!(x.text.contains("undeclared x-field"), "{}", x.text);
        let role = expr_load_problem(&diagnostic("unknown variable: role", None), &config);
        assert_eq!(role.hint.as_deref(), Some(super::super::ROLE_HINT));
        let removed = expr_load_problem(&diagnostic("unknown variable: assignee", None), &config);
        assert!(
            removed
                .hint
                .as_deref()
                .is_some_and(|h| h.contains("x-assignee"))
        );
        let hinted = expr_load_problem(&diagnostic("boom", Some("try this")), &config);
        assert_eq!(hinted.hint.as_deref(), Some("try this"));
        let path = load_problem(
            FilterError::UnknownPath {
                name: "x-due.nope".to_owned(),
                root: "x-due".to_owned(),
                declared: "date".to_owned(),
            },
            &config,
            Some("x-due.nope == none"),
        );
        assert!(path.text.contains("x-due.nope"), "{}", path.text);
    }
}
