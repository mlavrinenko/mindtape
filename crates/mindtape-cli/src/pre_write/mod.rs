//! The pre-write validation seam checks what a command is about to write before
//! it writes it, and refuses a write that would fail.
//!
//! `mt add` opened this seam for one file
//! (`truth/tasks/2026-09/mt-add-writes-an-invalid-task-before-it-validates-one.typ`).
//! This module is the shape the other writers need, and the reason they could
//! not simply call [`mindtape::check_candidate`] one file at a time:
//!
//! - a batch is one question, not N. `mt link --apply` merges an adjacency
//!   map, `mt import` lands records that cross-link, and `mt recur --advance`
//!   chains occurrences that name their predecessor. Each member of those
//!   batches is only valid *given* the others, so they go to
//!   [`mindtape::check_candidates`] together.
//! - what lands is not what the caller rendered. Every write funnels through
//!   [`crate::util::write_task`], which canonicalizes. Checking the source
//!   before that pass would validate text no file ever holds. [`check`]
//!   canonicalizes first, with the same [`crate::util::canonical_source`] the
//!   write uses, and the bytes checked are the bytes written.
//! - what `mt check` would refuse, this seam refuses too. [`check`] compiles
//!   the project's header and content body rules
//!   ([`mindtape::body::gate`], [`mindtape::body::content_gate`]) once per
//!   batch. It runs them over each candidate beside [`mindtape::validate()`],
//!   so a task `mt check` would reject never lands in the first place.
//!
//! What this seam deliberately does not do is restore. A rewrite that fails
//! its check is simply not written: the file on disk is still the one the user
//! authored, untouched, and there is nothing to put back. Restoring would mean
//! a *second* write, which can fail on its own (a permission, a full disk, a
//! concurrent edit). That write would leave the file in a third state neither
//! the tool nor the user can name. Not writing cannot fail.
//!
//! # Files
//!
//! - `settle.rs` prints a batch's verdicts and builds the refusal.

use std::collections::BTreeSet;
use std::path::Path;

use mindtape::{
    BodyRules, Candidate, Location, Task, Violation, compile_content_rules, compile_rules,
};

use crate::diag::{Diag, Kind, Result};
use crate::util::Project;

mod settle;
use settle::refuse_rejected;
pub(crate) use settle::settle;

/// One write a command is about to make.
#[derive(Clone, Copy)]
pub struct Pending<'a> {
    /// Absolute path the source would land at.
    pub file: &'a Path,
    /// The source as the command rendered it, before canonicalization.
    pub source: &'a str,
}

/// A source that did not evaluate: the compiler's words and where it said they
/// apply.
#[derive(Debug)]
pub struct LoadFailure {
    /// The compiler's own message, Typst's own words for an eval error.
    pub message: String,
    /// The line at fault, as a breach places one: in the file on disk, or in
    /// the new task when there is no file yet. `None` when the failure
    /// has no place at all.
    pub location: Option<Location>,
}

impl LoadFailure {
    /// `<location>: did not load: <message>`, with `fallback` naming the source
    /// when the failure has no place.
    pub(crate) fn diag(&self, fallback: &str) -> Diag {
        let diag = Diag::verbatim(Kind::Refused, format!("did not load: {}", self.message));
        match &self.location {
            Some(location) => diag.at_location(location),
            None => diag.at_file(Path::new(fallback)),
        }
    }
}

/// One reason `mt` refuses a write. It carries the line a breach prints, plus
/// the check's own words that a configured message replaced, which `mt check`
/// prints on a `note:` line under it. Derefs to the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// `location: field: message`, or `did not load: …`.
    pub line: String,
    /// The breach's [`Violation::detail`].
    pub detail: Option<String>,
}

impl std::ops::Deref for Problem {
    type Target = str;

    fn deref(&self) -> &str {
        &self.line
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.line)
    }
}

impl From<String> for Problem {
    fn from(line: String) -> Self {
        Self { line, detail: None }
    }
}

impl From<&str> for Problem {
    fn from(line: &str) -> Self {
        line.to_owned().into()
    }
}

/// What the project says about one pending write.
#[derive(Debug)]
pub struct Verdict {
    /// Why the source did not evaluate, when it did not. A source that never
    /// loaded has no fields to have got wrong, so this is not a
    /// [`Violation`].
    pub load_failure: Option<LoadFailure>,
    /// Every breach of the candidate, each carrying its own severity. Only a
    /// fatal one refuses the write. `mt` reports a warning and the file lands.
    pub violations: Vec<Violation>,
    /// The breaches the write raises on a task it does not write, the same for
    /// every entry of a batch ([`mindtape::Checked::elsewhere`]). Each refuses
    /// the write as one of `violations` does.
    pub elsewhere: Vec<Violation>,
    /// The task the source would load as, when it evaluated at all. A batch
    /// that writes one file at a time folds it back into its working set, so
    /// `mt` checks the next write against a project already carrying this one.
    pub task: Option<Task>,
    /// `false` when the destination lies outside the project root, where there
    /// is no project-relative path to evaluate a candidate at. The check never
    /// ran, and an empty verdict then says nothing about the source.
    pub checked: bool,
}

impl Verdict {
    /// Whether the write may land: it passed, or there was nothing to check it
    /// against.
    pub(crate) fn accepted(&self) -> bool {
        self.load_failure.is_none() && !self.breaches().any(Violation::is_fatal)
    }

    /// Every breach of the write: the entry's own, then those it raises
    /// elsewhere.
    fn breaches(&self) -> impl Iterator<Item = &Violation> {
        self.violations.iter().chain(&self.elsewhere)
    }

    /// The task fields the fatal breaches read together
    /// ([`Violation::reads`]), or `None` when one may be about any field.
    pub(crate) fn reads(&self) -> Option<BTreeSet<String>> {
        let mut fields = BTreeSet::new();
        for violation in self.breaches().filter(|violation| violation.is_fatal()) {
            fields.extend(violation.reads.clone()?);
        }
        Some(fields)
    }

    /// What refuses the write, one line each: the load failure, or every fatal
    /// breach as `file:line: field: message`.
    ///
    /// The load failure says `did not load` in front of the compiler's own
    /// words. A task that did not evaluate has no fields to have got wrong. A
    /// bare Typst error among `field: message` lines reads as if it were one.
    /// [`Verdict::task`] being `None` on a checked entry is the machine-readable
    /// half of the same distinction.
    pub(crate) fn problems(&self) -> Vec<Problem> {
        if let Some(failure) = &self.load_failure {
            return vec![
                match &failure.location {
                    Some(at) => format!("{at}: did not load: {}", failure.message),
                    None => format!("did not load: {}", failure.message),
                }
                .into(),
            ];
        }
        self.breaches()
            .filter(|violation| violation.is_fatal())
            .map(|violation| Problem {
                line: crate::render::breach::at(violation),
                detail: violation.detail.clone(),
            })
            .collect()
    }
}

/// Check every entry of `pending` as one batch, as if `mt` had already written
/// them, against `world`, the project's tasks as the caller believes them to
/// stand.
///
/// Pass `&project.outcome.tasks` for a batch computed in one go. Pass a set the
/// caller has been folding accepted writes into when the batch lands file by
/// file (`mt flip`, whose per-target `[[on.flip]]` hooks run between writes).
///
/// Compiles `project.config`'s header (`[[tasks.body.headers.rules]]`) and
/// content (`[[tasks.body.content.rules]]`) body rules once for the whole
/// batch. It checks every candidate against them beside
/// [`mindtape::validate()`], the same two gates `mt check` runs, so a task
/// `mt check` would reject is never written.
///
/// # Errors
/// Returns an error if those body rules do not compile, the same compile step
/// `mt check` runs. That error arrives before the check evaluates any
/// candidate.
pub fn check(project: &Project, world: &[Task], pending: &[Pending<'_>]) -> Result<Vec<Verdict>> {
    with_body_rules(&project.config, |body_rules| {
        Ok(check_with(project, world, pending, body_rules, false))
    })
}

/// [`check`] for `mt add`, where a retired name fails at any status.
///
/// # Errors
/// As [`check`].
pub fn check_add(
    project: &Project,
    world: &[Task],
    pending: &[Pending<'_>],
) -> Result<Vec<Verdict>> {
    with_body_rules(&project.config, |body_rules| {
        Ok(check_with(project, world, pending, body_rules, true))
    })
}

/// Compile `config`'s header and content body rules and hand them to `run`.
///
/// # Errors
/// Returns an error if either set does not compile, or whatever `run` returns.
pub(crate) fn with_body_rules<T>(
    config: &mindtape::Config,
    run: impl FnOnce(BodyRules<'_>) -> Result<T>,
) -> Result<T> {
    let headers = compile_rules(&config.tasks.body.headers.rules)
        .map_err(|err| Diag::failed("invalid tasks.body.headers.rules in config").cause(&err))?;
    let content = compile_content_rules(&config.tasks.body.content)
        .map_err(|err| Diag::failed("invalid tasks.body.content.rules in config").cause(&err))?;
    run(BodyRules {
        headers: &headers,
        content: &content,
    })
}

fn check_with(
    project: &Project,
    world: &[Task],
    pending: &[Pending<'_>],
    body_rules: BodyRules<'_>,
    strict: bool,
) -> Vec<Verdict> {
    // Canonicalized here rather than at each call site: `write_task` runs the
    // same pass on the way to disk, and typstyle is idempotent, so these are
    // the bytes the file will hold.
    let sources: Vec<String> = pending
        .iter()
        .map(|entry| crate::util::canonical_source(&project.config, entry.source.to_owned()))
        .collect();

    let mut candidates = Vec::with_capacity(pending.len());
    let mut rels = Vec::with_capacity(pending.len());
    let mut outside = false;
    for entry in pending {
        if let Ok(rel) = entry.file.strip_prefix(&project.root) {
            rels.push(rel.to_path_buf());
        } else {
            outside = true;
            rels.push(mindtape::relative_to(entry.file, &project.root));
        }
    }
    for (rel, source) in rels.iter().zip(&sources) {
        candidates.push(Candidate { rel, source });
    }

    // The full check evaluates a candidate at its project-relative path, and a
    // destination outside the root has none. The field policy still runs there:
    // no undeclared `x-` name may land even where the rest of the check cannot.
    if outside {
        return rels
            .iter()
            .zip(&sources)
            .map(|(rel, source)| outside_verdict(project, rel, source, strict))
            .collect();
    }

    let answers = if strict {
        mindtape::check_candidates_add(
            &project.root,
            &project.config,
            world,
            &candidates,
            body_rules,
        )
    } else {
        mindtape::check_candidates(
            &project.root,
            &project.config,
            world,
            &candidates,
            body_rules,
        )
    };
    answers
        .into_iter()
        .zip(pending.iter().zip(&sources))
        .map(|(answer, (entry, source))| {
            let mut found = verdict(answer);
            place_on_disk(&mut found, entry.file, &project.root, source);
            found
        })
        .collect()
}

/// Move each breach of the candidate onto the file as it stands on disk.
///
/// The check ran over the rewritten source, so its lines are the candidate's:
/// an inserted field shifts every line under it. A reader opens the file that
/// is there. `mt` places each breach of the candidate's own file where the
/// authored file's [`mindtape::TaskCallSpans`] say its field, or its text, or
/// its call sits. A file that is not on disk yet (`mt add`) has no lines to
/// open. Its breaches then say they are in a new task.
fn place_on_disk(verdict: &mut Verdict, file: &Path, root: &Path, candidate: &str) {
    let Ok(rel) = file.strip_prefix(root) else {
        return;
    };
    let authored = std::fs::read_to_string(file).ok();
    let spans = authored.as_deref().map(mindtape::TaskCallSpans::parse);
    if let Some(failure) = &mut verdict.load_failure {
        failure.location = failure.location.as_ref().map(|at| {
            let line = at.line();
            match (&authored, &spans) {
                (Some(authored), Some(spans)) => {
                    let placed = spans.relocate(authored, candidate, "", line);
                    Location::at(rel, placed.unwrap_or(line))
                }
                _ => Location::Filled {
                    line,
                    template: None,
                },
            }
        });
    }
    for violation in &mut verdict.violations {
        if violation.location.file() != Some(rel) {
            continue;
        }
        let line = violation.location.line();
        violation.location = match (&authored, &spans) {
            (Some(authored), Some(spans)) => {
                let placed = spans.relocate(authored, candidate, &violation.field, line);
                Location::at(rel, placed.unwrap_or(line))
            }
            _ => Location::Filled {
                line,
                template: None,
            },
        };
    }
}

/// Check `pending` as one batch and refuse the whole of it if any entry fails.
/// A refused batch leaves the disk untouched.
///
/// All-or-nothing is the right shape for a batch whose members derive from one
/// another. `mt recur --advance`'s chain is the example: each occurrence's
/// source is the previous one rewritten, and a rejected entry condemns every
/// entry after it too.
///
/// # Errors
/// Returns the last problem, after printing the others. The disk keeps its old
/// contents when it does.
pub fn ensure(project: &Project, pending: &[Pending<'_>]) -> Result<()> {
    let verdicts = check(project, &project.outcome.tasks, pending)?;
    refuse_rejected(pending, &verdicts)
}

/// [`ensure`] one file's new `source` at its own path, then write it. A
/// refused source leaves the file exactly as it was, with nothing to restore.
///
/// # Errors
/// Returns the refusal, or an error when the file write fails.
pub fn write_checked(project: &Project, file: &Path, source: String) -> Result<()> {
    ensure(
        project,
        &[Pending {
            file,
            source: &source,
        }],
    )?;
    crate::util::write_task(&project.config, file, source)
}

/// Check one pending write against `world` and refuse it, without writing, if
/// it fails. On acceptance, returns the task the source will load as, for the
/// caller to [`absorb`] into `world` before checking the next one.
///
/// `None` means the destination lies outside the project root and the check
/// never ran. There is then no task to fold in either.
///
/// # Errors
/// Returns the last problem, after printing the others. The disk keeps its old
/// contents when it does.
pub fn verify_one(
    project: &Project,
    world: &[Task],
    file: &Path,
    source: &str,
) -> Result<Option<Task>> {
    let pending = [Pending { file, source }];
    let mut verdicts = check(project, world, &pending)?;
    refuse_rejected(&pending, &verdicts)?;
    // One verdict per pending write, and exactly one was asked about.
    Ok(verdicts.pop().and_then(|verdict| verdict.task))
}

/// Fold the task of an accepted write back into `world`, replacing whatever
/// task stood at the same path. The batch's next entry is then checked against
/// a project that already carries this one.
pub fn absorb(world: &mut Vec<Task>, task: Task) {
    world.retain(|existing| existing.file != task.file);
    world.push(task);
}

/// Turn one candidate's answer into a verdict: a load failure is the single
/// problem, a violation renders the way `mt check` and `mt import` already
/// spell one.
///
/// The load failure says `did not load` in front of the compiler's own words.
/// The two kinds of problem are not the same kind of mistake. A task that did
/// not evaluate has no fields to have got wrong. A bare Typst error in a list
/// of `field: message` lines reads as if it were one. [`Verdict::task`] being
/// `None` on a checked entry is the machine-readable half of the same
/// distinction.
fn verdict(result: Result<mindtape::Checked, mindtape::LoadError>) -> Verdict {
    match result {
        Err(error) => Verdict {
            load_failure: Some(LoadFailure {
                location: error.line.map(|line| Location::Filled {
                    line,
                    template: None,
                }),
                message: error.message,
            }),
            violations: Vec::new(),
            elsewhere: Vec::new(),
            task: None,
            checked: true,
        },
        Ok(checked) => Verdict {
            load_failure: None,
            violations: checked.violations,
            elsewhere: checked.elsewhere,
            task: Some(checked.task),
            checked: true,
        },
    }
}

/// The verdict for a candidate whose destination lies outside the project
/// root, where the full check has no project-relative path to evaluate it at.
/// The field policy still runs, with the add path's stricter retired rule
/// when `strict` says `mt add` asked. Every other check is left to `mt add`'s
/// write-then-verify fallback, and an outside import lands unvalidated once
/// its fields pass.
fn outside_verdict(project: &Project, rel: &Path, source: &str, strict: bool) -> Verdict {
    let candidate = Candidate { rel, source };
    let refusal = if strict {
        mindtape::field_candidate(&project.root, &project.config, candidate)
    } else {
        mindtape::policy_candidate(&project.root, &project.config, candidate)
    };
    refusal.map_or_else(unchecked, |error| verdict(Err(error)))
}

/// The verdict for a candidate an outside destination leaves unchecked.
///
/// `mt` validates the candidates as a set, and a set missing its outside
/// members is a different question from the one the caller asked. `mt add`'s
/// fallback, write and then verify what landed, is what covers a single such
/// file. A batch writer warns about the destination instead
/// ([`crate::cmd::add::warn_if_outside_roots`]) and lands it unvalidated once
/// [`outside_verdict`]'s field policy passes.
fn unchecked() -> Verdict {
    Verdict {
        load_failure: None,
        violations: Vec::new(),
        elsewhere: Vec::new(),
        task: None,
        checked: false,
    }
}

#[cfg(test)]
mod tests;
