//! The literal-argument arms of `changed()`, `touches()` and `count_paths()`,
//! shared by the old walk (which reads them out of the tree) and a native query
//! (whose scan already read them). Split out of `predicates.rs` for the
//! file-size gate.

use std::collections::BTreeSet;

use typst_harvest::HVal;

use crate::config::Config;
use crate::filter::predicates::path_set_error;
use crate::filter::{Ctx, FilterError};
use crate::git::state::{PathFilter, StateSet};
use crate::model::fields;

/// `changed()` over its literal arguments. `dry` validates the arguments and
/// counts zero without reading git.
///
/// # Errors
/// A bad state, an unreadable path set, or git's own refusal.
pub(crate) fn changed_literal(
    states: &str,
    globs: &[String],
    config: &Config,
    dry: bool,
) -> Result<f64, FilterError> {
    let invalid = |err: String| FilterError::Invalid(format!("changed(): {err}"));
    let states = StateSet::parse(states).map_err(invalid)?;
    let admitted = PathFilter::resolve(globs, config.compiled_dicts())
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

/// `touches()` over its literal path. A dry run does not check anything and
/// answers false.
///
/// # Errors
/// Git's refusal to name the commit that touched `path`.
pub(crate) fn touches_path(path: &str, ctx: &Ctx) -> Result<bool, FilterError> {
    if ctx.dry {
        return Ok(false);
    }
    let touched = ctx
        .config
        .git
        .touching(path, ctx.config, ctx.readiness.set().tasks())
        .map_err(|reason| FilterError::Git {
            call: "touches",
            reason,
        })?;
    Ok(touched.stems.contains(&crate::commit::task_stem(ctx.task)))
}

/// `count_paths()` over a field name and literal path sets.
///
/// # Errors
/// A field the collectors do not declare, a field that is not a path list, an
/// unreadable path set.
pub(crate) fn count_paths_named(
    name: &str,
    globs: &[String],
    ctx: &Ctx,
) -> Result<f64, FilterError> {
    let ty = fields::derived_type(ctx.config, name)
        .ok_or_else(|| FilterError::UnknownField(name.to_owned()))?;
    if !ty.is_path_list() {
        return Err(FilterError::call(
            "count_paths() reads a [path] field",
            "count_paths(derived.changes, \"@source\")",
        ));
    }
    let admitted = PathFilter::resolve(globs, ctx.config.compiled_dicts())
        .map_err(|err| path_set_error(err, "count_paths():"))?;
    if ctx.dry {
        return Ok(0.0);
    }
    let Some(value) = fields::derived_hval(ctx.task, name) else {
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
