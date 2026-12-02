//! `[tasks.retired]` and the declared-`x-` rule on the add path.
//!
//! The add path checks a template before it fills, so a named retired or
//! undeclared `x-` field fails even under `--describe` or `--no-verify`. The
//! add path checks the rendered task again, so a dictionary spread or a helper
//! cannot hide the name from a run that skips verification.

use std::path::Path;

use mindtape::Config;

use crate::diag::{Diag, Hint, Kind, Result};
use crate::task_edit::task_with;

/// Refuse a template whose `task.with(…)` call writes a retired field or an
/// `x-` name `[tasks.fields]` does not declare, by name.
///
/// # Errors
/// A usage error about the first offending argument.
pub(super) fn refuse_template(source: &str, config: &Config) -> Result<()> {
    let Ok(call) = task_with(source) else {
        return Ok(());
    };
    for arg in &call.args {
        let Some(name) = arg.name.as_deref() else {
            continue;
        };
        if config
            .tasks
            .retired
            .fields
            .iter()
            .any(|field| field == name)
        {
            return Err(Diag::usage("the template writes a retired field")
                .value(name.to_owned())
                .hint(Hint::new(
                    "write its x- spelling, or drop it from the template",
                )));
        }
        if name.starts_with("x-") && !config.tasks.fields.contains_key(name) {
            return Err(Diag::usage("the template writes an undeclared x-field")
                .value(name.to_owned())
                .hint(Hint::library(&format!(
                    "declare [tasks.fields.{name}] or drop it from the template"
                ))));
        }
    }
    Ok(())
}

/// Refuse a rendered task the field-policy door catches, even when the run
/// skips verification. An eval failure with another cause is not this check's
/// question, so `--no-verify` keeps its other semantics.
///
/// # Errors
/// The loader's declared or retirement refusal, with its field and hint.
pub(super) fn refuse_rendered(
    root: &Path,
    config: &Config,
    rel: &Path,
    source: &str,
) -> Result<()> {
    let candidate = mindtape::Candidate { rel, source };
    match mindtape::field_candidate(root, config, candidate) {
        Some(error) => Err(crate::util::load_diag(Kind::Failed, &error)),
        None => Ok(()),
    }
}
