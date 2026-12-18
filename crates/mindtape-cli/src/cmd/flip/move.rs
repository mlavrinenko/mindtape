//! `mt flip`'s `dir` action: move a landed task's file into a folder.
//!
//! A flip can run a command but cannot move a file. `after = [{ dir =
//! ".archive" }]` is the hook that does it. The folder is
//! project-root-relative, the file keeps its name, and `mt` creates the folder
//! when it is missing.
//!
//! A move is two rewrites, not one. Every inbound edge follows the file to its
//! new relative path, spelled from each referrer's own folder
//! ([`crate::cmd::rewrite::Retarget::Path`]). The moved task's own outbound
//! edges are relative to the folder it leaves, and the move repoints those too.
//! Without that, `mt check` reports a dangling edge the move itself created.
//!
//! A destination outside every task root takes the task off the board: the
//! loader only reads files under a root, and nothing resolves the file there.
//! Its inbound edges then become the SWHID git can recover the file by, minted
//! before the move. `mt` strips them when git cannot recover it. That is
//! `mt rm`'s target ([`crate::cmd::rewrite::Retarget::Tombstones`]) with a
//! one-entry map.
//!
//! The whole plan goes through [`crate::pre_write`] before anything moves. A
//! refused move then leaves every file where it was. A destination file that
//! already exists is a refusal, and a task already in the destination is a
//! no-op.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use mindtape::config::add_hooks::{DirTemplate, date_macro_value};
use mindtape::link::scan::link_target_scan;
use mindtape::{Task, today_ymd};
use typst_cleanup::{Rewrite, Swhid};

use crate::cmd::flip::batch::LandedTask;
use crate::cmd::mv::{batch, move_file};
use crate::cmd::rewrite::{Retarget, inbound_rewrites, refuse_unsafe_targets};
use crate::diag::{Diag, Hint, Kind, Result};
use crate::pre_write;
use crate::util::Project;
use crate::{git, util};

/// One `dir` action's move: the task it moves, the world as it stands, and the
/// config path the action sits at.
pub(crate) struct Move<'a> {
    /// The project the move runs in.
    pub(crate) project: &'a Project,
    /// The landed task to move.
    pub(crate) task: &'a LandedTask,
    /// Every task as it stands, with the moves this batch already made.
    /// The pre-flip load is stale the moment the first `dir` lands, and the
    /// inbound walk reads each referrer at the path this holds.
    pub(crate) world: &'a [Task],
    /// The folder template the action declares.
    pub(crate) template: &'a str,
    /// The action's dotted config path, which a failed expansion reports.
    pub(crate) label: &'a str,
}

/// Move the landed task into the folder the template names, and repoint every
/// edge that names it.
///
/// Returns the file's new project-relative path, or `None` when the task is
/// already in the destination.
///
/// # Errors
/// A template that does not expand, or a destination file that already exists.
/// A referring file that fails to read or splice, a rewrite the project would
/// refuse, or a failed move or write.
pub(crate) fn run(mv: &Move<'_>) -> Result<Option<PathBuf>> {
    let project = mv.project;
    let dir = expand(mv.template, mv.label)?;
    let from_rel = mv.task.file.clone();
    let to_rel = Path::new(&dir).join(file_name(&from_rel));
    if to_rel == from_rel {
        return Ok(None);
    }
    let from = project.root.join(&from_rel);
    let to = project.root.join(&to_rel);
    refuse_taken(&to_rel, &to)?;

    let source =
        std::fs::read_to_string(&from).map_err(|err| Diag::cannot_read(&from_rel, &err))?;
    let moved = repoint_outbound(&source, &from_rel, &to_rel, mv.world)?;
    let rewrites = inbound(mv, &to_rel, &from, &to)?;
    verify(mv, &to, &moved, &rewrites)?;

    let folder = project.root.join(&dir);
    std::fs::create_dir_all(&folder).map_err(|err| Diag::cannot_create(&folder, &err))?;
    move_file(&project.root, &from, &to)?;
    util::write_task(&project.config, &to, moved)?;
    for rewrite in &rewrites {
        util::write_task(&project.config, &rewrite.abs, rewrite.contents.clone())?;
    }
    report(&from_rel, &to_rel, &rewrites);
    Ok(Some(to_rel))
}

/// The folder `template` names, expanded over today's date. Config load already
/// checked the template, so a failure here is a date macro that expanded to
/// something a path component cannot hold.
///
/// # Errors
/// Returns a message that reports the macro which failed.
fn expand(template: &str, label: &str) -> Result<String> {
    let parsed = DirTemplate::parse(template).map_err(|message| {
        Diag::verbatim(
            Kind::Failed,
            format!("{label}: can't read the dir: {message}"),
        )
    })?;
    parsed
        .expand(|name| date_macro_value(name, today_ymd()))
        .map_err(|message| {
            Diag::verbatim(
                Kind::Failed,
                format!("{label}: can't choose the task directory: {message}"),
            )
        })
}

/// The file name `file` ends with, as text. A task file always has one, and the
/// fallback keeps a malformed path from panicking.
fn file_name(file: &Path) -> String {
    file.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Refuse a destination another file already holds. A refusal leaves the tree
/// exactly as it was.
///
/// # Errors
/// Names the file already at the destination.
fn refuse_taken(to_rel: &Path, to: &Path) -> Result<()> {
    if !to.exists() {
        return Ok(());
    }
    Err(Diag::refused("destination file already exists")
        .value(mindtape::display_path(to_rel))
        .hint(Hint::new(
            "move the file there yourself, or point the hook at another folder",
        )))
}

/// Every inbound edge to `task`, repointed at `to_rel` when the destination
/// stays on the board, and at a SWHID or nowhere when it leaves.
///
/// # Errors
/// A referring file that fails to read or splice.
fn inbound(mv: &Move<'_>, to_rel: &Path, from: &Path, to: &Path) -> Result<Vec<Rewrite>> {
    let moved: HashSet<String> = std::iter::once(mv.task.id.clone()).collect();
    let root = &mv.project.root;
    if mv.project.holds(to) {
        return inbound_rewrites(mv.world, &moved, root, Retarget::Path(to_rel));
    }
    let tombstones = tombstones(&mv.task.id, from, root);
    inbound_rewrites(mv.world, &moved, root, Retarget::Tombstones(&tombstones))
}

/// A one-entry map from the task's id to the SWHID git can recover its file by,
/// or `None` when git cannot. Minted before the move, because the id describes
/// the bytes at the path the file leaves.
fn tombstones(id: &str, from: &Path, root: &Path) -> HashMap<String, Option<Swhid>> {
    let mut map = HashMap::new();
    map.insert(id.to_owned(), mint(from, root));
    map
}

/// The SWHID for `from`, or `None` when git cannot recover it. Every failure is
/// a strip: the question is only whether the file is in git history, and a
/// repository that cannot answer it has not put the file there.
///
/// A file the flip itself just wrote is dirty against `HEAD`, so a revision id
/// would describe the bytes before the flip. The content id describes the bytes
/// that leave the board, and the commit that lands the move puts them in the
/// object database. An untracked file has neither, and strips.
fn mint(from: &Path, root: &Path) -> Option<Swhid> {
    let git_root = mindtape::canonical(&git::toplevel(root).ok()?).ok()?;
    let from = mindtape::canonical(from).ok()?;
    let rel = mindtape::slash_path(from.strip_prefix(&git_root).ok()?);
    match swhid_mint::git::mint_rev_path(&git_root, &rel) {
        Ok(swhid) => Some(swhid),
        Err(swhid_mint::git::Error::Dirty(_)) => {
            swhid_mint::git::mint_content(&git_root, &rel).ok()
        }
        Err(_) => None,
    }
}

/// `source` with every outbound edge repointed from `from`'s folder to `to`'s.
/// `mt check` resolves an edge to a loaded task, and that edge is the one a
/// move can dangle. A `link()` to anything else, a URL included, stays as the
/// author wrote it.
///
/// # Errors
/// An ambiguous or computed edge target that resolves to a loaded task, or a
/// spliced source `typst_edit` refuses to reassemble.
fn repoint_outbound(source: &str, from: &Path, to: &Path, world: &[Task]) -> Result<String> {
    let edits = outbound_edits(source, from, to, world)?;
    if edits.is_empty() {
        return Ok(source.to_owned());
    }
    crate::cmd::rewrite::splice(source, edits, from)
}

/// The edits [`repoint_outbound`] applies: one per target literal that resolves
/// to a loaded task file, rewritten as the path `to`'s folder needs.
fn outbound_edits(
    source: &str,
    from: &Path,
    to: &Path,
    world: &[Task],
) -> Result<Vec<typst_edit::Edit>> {
    let to_dir = to.parent().unwrap_or(Path::new(""));
    // The set as the source spells it. Every edge is written relative to the
    // folder the task leaves, so a target resolves against `from`, not `to`.
    let files: HashSet<&Path> = world.iter().map(|task| task.file.as_path()).collect();
    let authority = world
        .iter()
        .find(|task| task.file == from)
        .map(|task| task.links.as_slice())
        .unwrap_or_default();
    let scan = link_target_scan(source, Some(authority));
    refuse_unsafe_targets(&scan, from, |raw| {
        loaded_target(from, raw, &files).is_some()
    })?;
    Ok(scan
        .spans
        .into_iter()
        .filter_map(|span| {
            let resolved = loaded_target(from, &span.raw, &files)?;
            // A link the task writes to itself follows the file too.
            let target = if resolved == from {
                to
            } else {
                resolved.as_path()
            };
            let raw = mindtape::slash_path(&mindtape::relative_target(to_dir, target));
            Some(typst_edit::Edit::new(span.range, format!("\"{raw}\"")))
        })
        .collect())
}

/// `raw` resolved against `from`, when that path is a loaded task file.
fn loaded_target(from: &Path, raw: &str, files: &HashSet<&Path>) -> Option<PathBuf> {
    let resolved = mindtape::resolve_link_path(from, raw)?;
    files.contains(resolved.as_path()).then_some(resolved)
}

/// Ask the project whether the whole move may land: the task at its new path,
/// and every retargeted referrer, as one batch. A referrer's new edge only
/// resolves *given* the moved file. The two go through together.
///
/// The batch is one question, not two.
///
/// The world leaves the task out at its old path. The check replaces a task at
/// a candidate's path, and the move keeps the stem. The old copy would
/// otherwise read as a duplicate id beside the new one.
///
/// # Errors
/// Names each problem and refuses the batch. A refusal leaves every file
/// untouched.
fn verify(mv: &Move<'_>, to: &Path, source: &str, rewrites: &[Rewrite]) -> Result<()> {
    let world: Vec<Task> = mv
        .world
        .iter()
        .filter(|other| other.id != mv.task.id)
        .cloned()
        .collect();
    pre_write::ensure_in(mv.project, &world, &batch(to, source, rewrites))
}

/// Print what the move did: the file's two paths, and how many edges followed
/// it.
fn report(from: &Path, to: &Path, rewrites: &[Rewrite]) {
    println!(
        "moved {} -> {}",
        mindtape::display_path(from),
        mindtape::display_path(to)
    );
    crate::cmd::mv::report_rewrites("rewrote", rewrites, false);
}

#[cfg(test)]
#[path = "move_tests.rs"]
mod tests;
