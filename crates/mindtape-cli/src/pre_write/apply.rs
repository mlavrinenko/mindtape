//! The write half of the seam: check a batch, then write it, and fold an
//! accepted write back into the working set the next check reads.
//!
//! Split out of `mod.rs` for the file-size gate. Everything here answers the
//! same question `mt check` does, through [`super::check`], and refuses the
//! write rather than restoring it.

use std::path::Path;

use mindtape::Task;

use crate::diag::Result;
use crate::util::Project;

use super::settle::refuse_rejected;
use super::{Pending, Verdict, check, verify_edit};

/// Check the exact bytes of a move or removal, including the case where no
/// file needs rewriting. Keep the original set intact for breach comparison.
pub(crate) fn verify_change(
    project: &Project,
    world: &[Task],
    removed: &[&Path],
    pending: &[Pending<'_>],
) -> Result<Vec<Task>> {
    let candidates: Vec<_> = pending
        .iter()
        .map(|entry| mindtape::Candidate {
            rel: entry.file.strip_prefix(&project.root).unwrap_or(entry.file),
            source: entry.source,
        })
        .collect();
    let mut change = mindtape::Change::writes(&candidates);
    change.removed = removed;
    change.archived = candidates
        .iter()
        .filter(|entry| !project.holds(&project.root.join(entry.rel)))
        .map(|entry| entry.rel)
        .collect();
    let (answers, elsewhere) = super::with_body_rules(&project.config, |rules| {
        Ok(mindtape::check_change(
            &project.root,
            &project.config,
            world,
            &change,
            rules,
        ))
    })?;
    let verdicts: Vec<_> = answers.into_iter().map(super::verdict).collect();
    if verdicts.is_empty() {
        for breach in &elsewhere {
            let diag = crate::diag::Diag::from(breach);
            if breach.is_fatal() {
                return Err(diag);
            }
            crate::diag::emit(&diag);
        }
    }
    refuse_rejected(pending, &verdicts)?;
    Ok(verdicts
        .into_iter()
        .filter_map(|entry| entry.task)
        .collect())
}

/// Check one file's new `source` at its own path, then write it. A
/// refused source leaves the file exactly as it was, with nothing to restore.
///
/// # Errors
/// Returns the refusal, or an error when the file write fails.
pub fn write_checked(
    project: &Project,
    file: &Path,
    source: String,
    expected: &Task,
) -> Result<()> {
    let actual = verify_one(project, &project.outcome.tasks, file, &source)?;
    verify_edit(expected, actual)?;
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
    Ok(verify_batch(project, world, &pending)?
        .pop()
        .and_then(|v| v.task))
}

/// Return the evaluated candidates in plan order. Do not silently skip an
/// unchecked entry: that would shift every subsequent comparison by one.
pub fn verify_batch(
    project: &Project,
    world: &[Task],
    pending: &[Pending<'_>],
) -> Result<Vec<Verdict>> {
    let verdicts = check(project, world, pending)?;
    refuse_rejected(pending, &verdicts)?;
    Ok(verdicts)
}

/// Fold the task of an accepted write back into `world`, replacing whatever
/// task stood at the same path. The batch's next entry is then checked against
/// a project that already carries this one.
pub fn absorb(world: &mut Vec<Task>, task: Task) {
    world.retain(|existing| existing.file != task.file);
    world.push(task);
}
