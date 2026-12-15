//! The commit a `[[commits.rules]]` rule reads: its message, the files it
//! changes, and the tasks its trailers name.
//!
//! Three steps, each separable from where its input came from:
//!
//! - [`parse_message`] reads a message's text (a hook's message file today, a
//!   past commit's `%B` for a commit range) into its subject and the values of
//!   the configured trailer.
//! - [`staged_files`] reads the index with git. The paths a past commit
//!   changed come in the same [`ChangedFiles`] shape
//!   ([`crate::commit::range`]).
//! - [`CommitRecord::build`] joins the two against the loaded tasks. A trailer
//!   value splits on commas and whitespace into refs. A ref that references a
//!   task becomes a stem. One matching `[commits] external-refs` stays
//!   external and opaque. A path to a task, or a value that references no task
//!   and matches no external pattern, becomes a [`RefProblem`] instead. The
//!   check refuses it whatever rules a project declares, since a trailer that
//!   references nothing is never what its author meant.
//!
//! The parser here reads trailers rather than calling `git interpret-trailers`,
//! so the parse is a pure function a test can pin. The last paragraph of the
//! message is the trailer block when every line in it is `Key: value` or an
//! indented continuation. That is the rule git's own parser applies to a block
//! with no non-trailer lines. The parser drops comment lines and everything
//! below a `git commit -v` scissors line first. Keys match case-insensitively,
//! as git's do.
//!
//! # Files
//!
//! - `amend.rs`: which commit a `commit-msg` hook's index becomes the child
//!   of, and whether that commit is a merge.
//! - `expr.rs`: the expression language of a `scope = "commit"` rule.
//! - `range.rs`: a range of past commits, read the way a `commit-msg` hook reads one.
//! - `record.rs`: the record a `scope = "commit"` rule reads and its ref helpers.
//! - `refs.rs`: which tasks shaped a file, from the trailers of its commits.
//! - `task_expr.rs`: the task half of a `scope = "task"` rule's expression.
//! - `tasks.rs`: the project as `HEAD`, the index and the working tree see it.
//! - `tip.rs`: the `scope = "tip"` rules of a range, run over its newest commit's tasks.
//! - `packages.rs`: a commit state's pinned package files and their fingerprint.
//! - `state_cache.rs`: file outcomes, reuse identities and their helpers.
//! - `state_loader.rs`: the evaluation cache shared across a range and the hook.
//! - `tree.rs`: a commit state's git tree, its task files and config.
//! - `tree_io.rs`: git listings, blob reads and path arithmetic.

pub(crate) mod amend;
pub use amend::writing_a_merge;
pub mod expr;
pub(crate) mod packages;
pub mod range;
mod record;
pub mod refs;
pub(crate) mod scan;
pub(crate) mod state_cache;
pub(crate) mod state_loader;
pub mod task_expr;
pub mod tasks;
pub mod tip;
mod trailer;
pub(crate) mod tree;
pub(crate) mod tree_io;

pub(crate) use trailer::{
    external_matchers, is_path_form, matches_external, split_refs, value_stem,
};

pub use record::CommitRecord;
pub(crate) use record::{is_task_change, is_task_file, task_stem};

use record::{ref_problem, ref_problem_at};

use std::path::Path;
use std::process::{Command, Output};

use thiserror::Error;

use crate::config::Config;
use crate::task_source::TaskSource;

/// Why the check could not read a commit.
#[derive(Debug, Error)]
pub enum CommitMsgError {
    /// The project root is not inside a git working tree, so there is no
    /// index to read the commit's files from.
    #[error("not a git repository: {0}")]
    NotGit(String),
    /// git ran but failed.
    #[error("git {command}: {stderr}")]
    Git {
        /// The git subcommand that failed.
        command: String,
        /// What git printed on stderr.
        stderr: String,
    },
    /// git failed to start at all.
    #[error("could not run git: {0}")]
    Spawn(#[from] std::io::Error),
}

/// One value of the configured trailer, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrailerValue {
    /// The value after `Key:`, trimmed.
    pub value: String,
    /// Its 1-based line in the message text.
    pub line: usize,
}

/// A commit message, read: its subject and the configured trailer's values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitMessage {
    /// The first non-blank, non-comment line. Empty for an empty message.
    pub subject: String,
    /// Every value of the configured trailer, in message order.
    pub trailers: Vec<TrailerValue>,
    /// Every trailer line of the block, whatever its key, as `Key: value`.
    pub trailer_lines: Vec<String>,
}

/// Read `text` as a commit message whose task trailer is `key`.
#[must_use]
pub fn parse_message(text: &str, key: &str) -> CommitMessage {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .take_while(|line| !is_scissors(line))
        .enumerate()
        .filter(|(_, line)| !line.starts_with('#'))
        .map(|(index, line)| (index + 1, line))
        .collect();
    let subject = lines
        .iter()
        .map(|(_, line)| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned();
    CommitMessage {
        subject,
        trailers: trailer_values(&lines, key),
        trailer_lines: trailer_lines(&lines),
    }
}

/// `# ------------------------ >8 ------------------------`, below which
/// `git commit -v` appends the diff.
fn is_scissors(line: &str) -> bool {
    line.starts_with('#') && line.contains(">8")
}

/// The trailer block, which is the last paragraph when it is not the subject's
/// own and every line in it is a trailer or a continuation. Empty otherwise.
fn trailer_block<'a>(lines: &'a [(usize, &'a str)]) -> Vec<&'a (usize, &'a str)> {
    let content: Vec<&(usize, &str)> = {
        let end = lines
            .iter()
            .rposition(|(_, line)| !line.trim().is_empty())
            .map_or(0, |last| last + 1);
        lines.iter().take(end).collect()
    };
    let start = content
        .iter()
        .rposition(|(_, line)| line.trim().is_empty())
        .map_or(content.len(), |blank| blank + 1);
    let block = content.get(start..).unwrap_or_default();
    // No blank line before the last paragraph: it is the subject's own.
    if start == content.len() || !block.iter().all(|(_, line)| is_trailer_line(line)) {
        return Vec::new();
    }
    block.to_vec()
}

/// The values of `key` in the trailer block.
fn trailer_values(lines: &[(usize, &str)], key: &str) -> Vec<TrailerValue> {
    trailer_block(lines)
        .iter()
        .filter_map(|(number, line)| {
            let (name, value) = line.split_once(':')?;
            name.trim().eq_ignore_ascii_case(key).then(|| TrailerValue {
                value: value.trim().to_owned(),
                line: *number,
            })
        })
        .collect()
}

/// Every `Key: value` line of the trailer block, continuations left out.
fn trailer_lines(lines: &[(usize, &str)]) -> Vec<String> {
    trailer_block(lines)
        .iter()
        .filter(|(_, line)| !line.starts_with(char::is_whitespace))
        .map(|(_, line)| line.trim().to_owned())
        .collect()
}

/// `Key: value` with a token key (letters, digits, `-`), or an indented
/// continuation of the trailer above.
fn is_trailer_line(line: &str) -> bool {
    if line.starts_with(char::is_whitespace) {
        return true;
    }
    line.split_once(':').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// The paths a commit changes, as git reports them: relative to the
/// repository's top level, plus where the project root sits within it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedFiles {
    /// Every changed path, repository-relative, `/`-separated. A rename is
    /// its two sides: the old path deleted and the new one added.
    pub paths: Vec<String>,
    /// Every changed path that is a symlink on the side the commit holds, or
    /// on the side it deletes from. Such a path is not a task file.
    pub symlinks: Vec<String>,
    /// The old path of every rename among `paths`, the sides a count of
    /// changed files leaves out. A rename then counts once.
    pub renamed_from: Vec<String>,
    /// The project root's path within the repository (`git rev-parse
    /// --show-prefix`): empty at the top level, else ending in `/`.
    pub root_prefix: String,
}

/// The files staged in the index of the repository holding `root`: what the
/// commit a `commit-msg` hook guards is about to record.
///
/// While `git commit --amend` makes the commit, the check judges "staged"
/// against `HEAD^`, the parent the amended commit will have.
///
/// Read-only (`--no-optional-locks`), and it inherits `GIT_INDEX_FILE`, so
/// under `git commit -a` or `git commit <paths>` it reads the temporary index
/// the commit is actually built from.
///
/// # Errors
/// [`CommitMsgError::NotGit`] when `root` is not inside a git working tree.
/// [`CommitMsgError::Git`] / [`CommitMsgError::Spawn`] when git fails.
pub fn staged_files(root: &Path) -> Result<ChangedFiles, CommitMsgError> {
    let root_prefix = git(root, &["rev-parse", "--show-prefix"]).map_err(|err| match err {
        CommitMsgError::Git { .. } => CommitMsgError::NotGit(crate::display_path(root)),
        other => other,
    })?;
    let revs = index_revs(root)?;
    let revs: Vec<&str> = revs.iter().map(String::as_str).collect();
    let (paths, symlinks) = changed_paths(root, &revs)?;
    Ok(ChangedFiles {
        paths,
        symlinks,
        renamed_from: renamed_sources(root, &revs)?,
        root_prefix: root_prefix.trim().to_owned(),
    })
}

/// The `git diff` arguments naming the index against what the commit follows:
/// plain `--cached` (`HEAD`, which a repository with no commit yet lacks), or
/// `--cached <parent>` while amending ([`crate::commit::amend`]).
pub(crate) fn index_revs(root: &Path) -> Result<Vec<String>, CommitMsgError> {
    let base = crate::commit::amend::base_rev(root)?;
    Ok(if base == "HEAD" {
        vec!["--cached".to_owned()]
    } else {
        vec!["--cached".to_owned(), base]
    })
}

/// The repository-relative paths `git diff <revs>` changes, and the subset
/// that is a symlink on either relevant side. Renames split into their two
/// sides, top-level-relative whatever the root's prefix is, so `files` reads
/// the same from any project inside the repository.
pub(crate) fn changed_paths(
    root: &Path,
    revs: &[&str],
) -> Result<(Vec<String>, Vec<String>), CommitMsgError> {
    let mut args = vec!["diff", "--raw", "--no-renames", "--no-relative", "-z"];
    args.extend_from_slice(revs);
    args.extend_from_slice(&["--", ":/"]);
    let out = git(root, &args)?;
    let mut paths = Vec::new();
    let mut symlinks = Vec::new();
    let mut fields = out.split('\0').filter(|field| !field.is_empty());
    while let Some(header) = fields.next() {
        let Some(path) = fields.next() else {
            break;
        };
        let Some(meta) = header.strip_prefix(':') else {
            continue;
        };
        let mut parts = meta.split_ascii_whitespace();
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else {
            continue;
        };
        if new == "120000" || (new == "000000" && old == "120000") {
            symlinks.push(path.to_owned());
        }
        paths.push(path.to_owned());
    }
    Ok((paths, symlinks))
}

/// The old path of every rename `git diff -M <revs>` detects, top-level
/// relative like [`changed_paths`]. The new side is already in that list.
pub(crate) fn renamed_sources(root: &Path, revs: &[&str]) -> Result<Vec<String>, CommitMsgError> {
    let mut args = vec![
        "diff",
        "-M",
        "--diff-filter=R",
        "--name-status",
        "--no-relative",
        "-z",
    ];
    args.extend_from_slice(revs);
    args.extend_from_slice(&["--", ":/"]);
    let out = git(root, &args)?;
    // Records are `R<score> NUL old NUL new NUL`.
    let mut fields = out.split('\0').filter(|field| !field.is_empty());
    let mut sources = Vec::new();
    while let Some(status) = fields.next() {
        let old = fields.next();
        let new = fields.next();
        if let (true, Some(old), Some(_)) = (status.starts_with('R'), old, new) {
            sources.push(old.to_owned());
        }
    }
    Ok(sources)
}

/// Run one read-only git command in `root`.
fn run_git(root: &Path, args: &[&str]) -> Result<Output, CommitMsgError> {
    Ok(Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()?)
}

/// Why one git command failed.
fn git_error(args: &[&str], output: &Output) -> CommitMsgError {
    CommitMsgError::Git {
        command: args.first().copied().unwrap_or_default().to_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
    }
}

/// Run one read-only git command in `root`. `None` when git exits 1, its
/// answer for a `--verify` that found nothing.
pub(crate) fn git_optional(root: &Path, args: &[&str]) -> Result<Option<String>, CommitMsgError> {
    let output = run_git(root, args)?;
    if output.status.success() {
        return Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()));
    }
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    Err(git_error(args, &output))
}

/// Run one read-only git command in `root` and return its stdout.
pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, CommitMsgError> {
    let output = run_git(root, args)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(git_error(args, &output))
    }
}

/// A trailer value that matches no task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefProblem {
    /// The value as written.
    pub value: TrailerValue,
    /// What to write instead.
    pub message: String,
    /// The nearest task, when the value names none.
    pub unknown: Option<crate::suggest::Unknown>,
}

/// The refs a message carries, which are stems for the tasks it references,
/// values as written for external refs, and one problem per value that needs
/// rewriting.
#[derive(Default)]
struct RefLists {
    refs: Vec<String>,
    tasks: Vec<String>,
    problems: Vec<RefProblem>,
}

/// Resolve every trailer value against `stems` and the task-source policy
/// `source`. A path-form value that references no task contributes no stem. A
/// bare value behaves as it always did.
fn classify_refs(
    message: &CommitMessage,
    stems: &[String],
    changed: &ChangedFiles,
    config: &Config,
    source: &TaskSource,
) -> RefLists {
    let matchers = external_matchers(&config.commits.external_refs);
    let mut lists = RefLists::default();
    for trailer in &message.trailers {
        for token in split_refs(&trailer.value) {
            let stem = value_stem(&token);
            let path = is_path_form(&token);
            let names_task = stems.contains(&stem)
                && (!path
                    || is_task_change(&token, &changed.root_prefix, source, &changed.symlinks));
            if names_task {
                if let Some(found) = ref_problem(&token, &stem, stems, &config.commits.trailer) {
                    lists
                        .problems
                        .push(ref_problem_at(token, trailer.line, found));
                }
                lists.refs.push(stem.clone());
                lists.tasks.push(stem);
            } else if matches_external(&token, &matchers) {
                lists.refs.push(token);
            } else {
                if let Some(found) = ref_problem(&token, &stem, stems, &config.commits.trailer) {
                    lists
                        .problems
                        .push(ref_problem_at(token, trailer.line, found));
                }
                if !path {
                    lists.refs.push(stem.clone());
                    lists.tasks.push(stem);
                }
            }
        }
    }
    lists
}

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_state.rs"]
mod tests_state;
