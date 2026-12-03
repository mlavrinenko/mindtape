//! The add path's field-policy door refuses an undeclared extra or a retired
//! name at any status. It runs when `mt add --no-verify` skips the full
//! candidate check. A dictionary spread then cannot hide the name from that
//! run.

use std::path::Path;

use crate::config::Config;
use crate::loader::LoadError;
use crate::model::task_spans::TaskCallSpans;

use super::candidate::{Candidate, eval_marker};

/// The field-policy refusal for `candidate` on the add path: an undeclared
/// extra, or a retired name at any status. A candidate the prelude itself
/// refuses for an undeclared `x-` name returns that refusal, so a dictionary
/// spread cannot hide one from `mt add --no-verify`. Every other eval failure
/// reads as no refusal, and that run keeps its other semantics.
#[must_use]
pub fn field_candidate(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
) -> Option<LoadError> {
    let harvested = match eval_marker(root, config, candidate, None) {
        Ok(harvested) => harvested,
        Err(error) => return declaration_refusal(config, error),
    };
    let marker = harvested.task?;
    let spans = TaskCallSpans::parse(candidate.source);
    crate::loader::apply_declared(candidate.rel, &marker, &spans, config)
        .err()
        .or_else(|| crate::loader::add_retired_refusal(candidate.rel, &marker, &spans, config))
}

/// The field-policy refusal for a candidate the full check cannot evaluate at
/// its destination, such as a write outside the project root. The load rule
/// applies. An undeclared name fails, a retired name stays only on a terminal
/// task, and the loader drops its value. Every other eval failure reads as no
/// refusal.
#[must_use]
pub fn policy_candidate(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
) -> Option<LoadError> {
    let harvested = match eval_marker(root, config, candidate, None) {
        Ok(harvested) => harvested,
        Err(error) => return declaration_refusal(config, error),
    };
    let marker = harvested.task?;
    let spans = TaskCallSpans::parse(candidate.source);
    crate::loader::apply_field_policy(candidate.rel, &marker, &spans, config).err()
}

/// The prelude's own refusal for an undeclared `x-` name, worded as the
/// declaration it needs. Every other eval failure reads as no refusal.
fn declaration_refusal(config: &Config, mut error: LoadError) -> Option<LoadError> {
    if let Some(wording) = crate::loader::undeclared_x_message(config, &error.message) {
        error.message = wording;
    }
    error
        .message
        .starts_with("undeclared x-field: ")
        .then_some(error)
}
