//! `[tasks.comments]`: policy over review comments left in a task's Typst
//! source.
//!
//! An agent files a task, a human leaves `// no, use X instead` inline, and the
//! agent must reframe the task and remove the note. Without a gate the comment
//! silently becomes part of the artifact. It survives into git, and the next
//! reader cannot tell a live objection from a settled one.
//!
//! Detection runs on the parse plane ([`typst_cst::parse_comments`]), so a
//! `//` inside a string literal or a raw block never counts as a comment. See
//! that crate's own tests, which pin both. [`check_comments`] scans a task's whole
//! source file, not only the body: an annotation dropped inside
//! `task.with(...)` is the same problem.
//!
//! A template is the other side of the same policy. It documents itself for the
//! maintainer reading `.mindtape/templates/`, and `mt check` does not scan it
//! for comments. [`strip`] is what keeps the note out of the task `mt add`
//! files from it, so the template's comment never becomes the task's.

use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use typst_cst::{Comment, CommentKind, parse_comments};

use crate::config::Config;
use crate::model::Task;
use crate::validate::severity::Severity;
use crate::validate::{Location, Violation};

/// Policy for review comments anywhere in a task's source file.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct CommentsConfig {
    /// Whether a comment stays unconstrained, gets reported, or fails `mt check`.
    pub policy: CommentsPolicy,
    /// Regex that permits a deliberate comment form even under `warn` or
    /// `forbid`. It matches the comment's stripped, trimmed inner text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_pattern: Option<String>,
}

/// How `mt check` treats a comment found in a task's source.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum CommentsPolicy {
    /// Comments stay unconstrained. The default.
    #[default]
    Allow,
    /// `mt check` reports a comment but still succeeds.
    Warn,
    /// `mt check` reports a comment and fails.
    Forbid,
}

impl CommentsPolicy {
    /// The severity a found comment carries at this policy: `forbid` is an
    /// error, everything else a warning.
    #[must_use]
    pub const fn severity(self) -> Severity {
        if self.blocks() {
            Severity::Error
        } else {
            Severity::Warn
        }
    }

    /// Whether a found comment, at this policy, fails `mt check`.
    #[must_use]
    pub const fn blocks(self) -> bool {
        matches!(self, Self::Forbid)
    }
}

/// The scan could not read a task's source file while looking for comments.
#[derive(Debug, Error)]
#[error("read {path}: {source}")]
pub struct CommentsError {
    /// The file that failed to read.
    pub path: PathBuf,
    #[source]
    source: std::io::Error,
}

/// Scan every task's whole raw Typst source for comments under
/// `[tasks.comments]`.
///
/// `policy = "allow"` (the default) skips scanning entirely. `"warn"` and
/// `"forbid"` both report every comment whose text does not match
/// `allow-pattern`. [`CommentsPolicy::blocks`] is what tells the caller whether
/// to treat the returned violations as failing `mt check`.
///
/// # Errors
/// Returns [`CommentsError`] if the scan cannot read a task's source file.
pub fn check_comments(
    tasks: &[Task],
    config: &Config,
    root: &Path,
) -> Result<Vec<Violation>, CommentsError> {
    let settings = &config.tasks.comments;
    if matches!(settings.policy, CommentsPolicy::Allow) {
        return Ok(Vec::new());
    }
    let allow = allow_regex(settings);
    let mut out = Vec::new();
    for task in tasks {
        let abs = root.join(&task.file);
        let source = std::fs::read_to_string(&abs).map_err(|source| CommentsError {
            path: abs.clone(),
            source,
        })?;
        out.extend(task_violations(
            task,
            &source,
            allow.as_ref(),
            settings.policy.severity(),
        ));
    }
    Ok(out)
}

/// Drop every comment `settings` would fail in the filed task, and leave every
/// other byte alone.
///
/// `allow` and `warn` drop none: neither fails a comment, and a template's note
/// reaches the task as written. `forbid` drops every comment `allow-pattern`
/// does not exempt. `mt add` runs this over a template's source. The template
/// keeps the comment that documents it, and the task it files carries none.
#[must_use]
pub fn strip(source: &str, settings: &CommentsConfig) -> String {
    if !settings.policy.blocks() {
        return source.to_owned();
    }
    let allow = allow_regex(settings);
    let edits: Vec<typst_edit::Edit> = parse_comments(source)
        .into_iter()
        .filter(|comment| !exempt(allow.as_ref(), comment))
        .map(|comment| typst_edit::Edit::new(comment.range, ""))
        .collect();
    // Every range comes from the parser over this same source, so the splice
    // cannot fail. A source it somehow refuses stays whole rather than losing
    // bytes.
    typst_edit::apply(source, edits).unwrap_or_else(|_| source.to_owned())
}

/// The compiled `allow-pattern`, or `None` when the config sets none. Config
/// load refuses a pattern that does not compile, so a hand-built config is the
/// only way to reach the `None` a bad pattern yields.
fn allow_regex(settings: &CommentsConfig) -> Option<Regex> {
    settings
        .allow_pattern
        .as_deref()
        .and_then(|pattern| Regex::new(pattern).ok())
}

/// Whether `allow` exempts `comment` from the policy.
fn exempt(allow: Option<&Regex>, comment: &Comment) -> bool {
    allow.is_some_and(|re| re.is_match(&comment.text))
}

/// Violations for one task's already-read source: every comment not exempted
/// by `allow`.
fn task_violations(
    task: &Task,
    source: &str,
    allow: Option<&Regex>,
    severity: Severity,
) -> Vec<Violation> {
    parse_comments(source)
        .into_iter()
        .filter(|comment| !exempt(allow, comment))
        .map(|comment| to_violation(task, &comment, severity))
        .collect()
}

/// One comment as a [`Violation`]: file and line via [`Location`], the
/// comment's own text in the message, so the offending note is visible in the
/// report rather than requiring a hunt.
fn to_violation(task: &Task, comment: &Comment, severity: Severity) -> Violation {
    let mut breach = crate::validate::violation(
        task,
        "comments",
        format!("{} comment: \"{}\"", shape(&comment.kind), comment.text),
    );
    breach.location = Location::at(task.file.clone(), comment.line);
    breach.severity = severity;
    breach
}

/// The diagnostic label for a comment's shape.
fn shape(kind: &CommentKind) -> &'static str {
    match kind {
        CommentKind::Line => "line",
        CommentKind::Block => "block",
    }
}

/// Config-level problem with `[tasks.comments] allow-pattern`, if it fails to
/// compile as a regex. Folded into [`Config::validate`] so a malformed pattern
/// fails at load, not silently at the far end of `mt check`.
pub(crate) fn validate_comments(config: &Config) -> Vec<String> {
    let Some(pattern) = config.tasks.comments.allow_pattern.as_deref() else {
        return Vec::new();
    };
    Regex::new(pattern).err().map_or_else(Vec::new, |err| {
        vec![format!(
            "tasks.comments.allow-pattern: invalid regex `{pattern}`: {err}"
        )]
    })
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
