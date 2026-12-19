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
    ensure_in(project, &project.outcome.tasks, pending)
}

/// [`ensure`] against `world`, the project's tasks as the caller believes them
/// to stand.
///
/// A move that keeps the task's stem passes a world without the task at its old
/// path. The check replaces a task at a candidate's path, so the old copy would
/// otherwise read as a duplicate id beside the candidate at the new one.
///
/// # Errors
/// Returns the last problem, after printing the others. The disk keeps its old
/// contents when it does.
pub fn ensure_in(project: &Project, world: &[Task], pending: &[Pending<'_>]) -> Result<()> {
    verify_batch(project, world, pending).map(drop)
}

/// [`ensure`] one file's new `source` at its own path, then write it. A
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
