//! `mt rm` deletes tasks and rewrites inbound links into SWHID tombstones,
//! atomically. It is a thin consumer of the consumer-blind [`typst_cleanup`]
//! crate, which owns the shared skeleton (tombstone minting, atomic link
//! rewriting). This module supplies the project [`Policy`] ([`TaskLinks`]).
//! That policy covers which references a survivor holds ([`TaskLinks::scan`]
//! through the link scanner's `links:` edge calls, not just `link()`), file-stem
//! link identity, the tombstone label, and the task-worded presentation.
//! [`removal`] also adds evaluated `Task.links` so a computed or custom-wrapped
//! edge reaches the rewrite walk, which can refuse it.
//!
//! Selection: `target` is variadic, zero or more entries, each a task reference
//! (stem, path, or stem hash), a folder under a task root or a filter
//! expression. A reference resolves a single task regardless of its status. A
//! folder retires every task inside it, as naming each would. A filter retires
//! every match. The union across every entry, deduplicated by id, retires in
//! one pass: one confirmation prompt, one tombstone/rewrite pass. With no
//! targets at all, the configured `[rm] default_filter` applies (built-in
//! `terminal`: sweep every terminal-status task).
//!
//! One behavior, decided per file. A task git can recover leaves a `swh:1:rev`
//! SWHID behind, and the walk repoints every inbound edge to it onto that id. A
//! task git cannot recover (untracked, carrying uncommitted changes, or outside
//! the repository) gets a strip instead: the walk removes each inbound edge
//! whole. Either way the file then goes. [`tombstones`] makes that call once per
//! referenced task, and [`crate::cmd::rewrite::Retarget::Tombstones`] splices
//! the whole batch in one walk, so a survivor that references both kinds gets
//! one rewritten source.
//!
//! A dirty file strips rather than mints: its SWHID would describe the `HEAD`
//! bytes, not the bytes this run deletes, so the tombstone would recover the
//! wrong file.
//!
//! Atomic by construction: the run computes every mint and every rewrite in
//! memory, and every byte waits there until [`apply`] runs on a complete plan.
//! `rm` does not commit: the user reviews the diff and commits.
//!
//! `[[on.rm]]` runs before any of that: [`Hooks`] walks the tasks this run
//! removes and runs each matching hook's `before` actions. A gate then refuses
//! the removal while every file is still there. Its `after` actions run once the
//! files have left the tree, once per task the hook's `when` matched, and
//! cannot refuse anything. `[rm] default-filter` stays the command's own config,
//! not a hook.
//!
//! `rm` gates git on need, not presence. [`run`] scans the survivors for
//! inbound references before touching the repository. A task nothing references
//! deletes directly ([`typst_cleanup::delete_plan`]), with no toplevel
//! discovery, no tombstone and no mint. Only when a survivor does reference a
//! removed task does [`tombstones`] look for a repository at all. The applied
//! report still does one cheap, reused discovery
//! ([`print_commit_hint`]) to decide whether the commit hint is worth printing.
//! It is pointless outside a repository, since there is nothing to commit and no
//! tool to name.
//!
//! # Files
//!
//! - `hooks.rs`: the `[[on.rm]]` action runner.
//! - `report.rs`: the plan's report and confirm helpers.
//! - `select.rs`: resolves the `target` argument into task ids.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::diag::Result;
use clap::Args;
use mindtape::link::kind_targets_tasks;
use mindtape::link::scan::{TargetSpan, link_target_scan};
use mindtape::{
    Candidate, Readiness, Task, harvest_candidate, is_history_pointer, normalize_link,
    resolve_link_path,
};
use typst_cleanup::{Artifact, Policy, Swhid, Target};
// Re-exported so `rm`'s presentation and tests refer to one plan type.
pub use typst_cleanup::{Plan, apply};

mod hooks;
use hooks::Hooks;

mod select;
use select::select_targets;

mod report;
pub(crate) use report::print_commit_hint;
use report::{prompt_lines, report_applied, report_plan};

use crate::cmd::rewrite::{Retarget, inbound_rewrites};
use crate::diag::{Diag, Hint, Kind};
use crate::util::Project;
use crate::{git, pre_write, util};

/// Arguments for `mt rm`.
#[derive(Args)]
pub struct RmArgs {
    /// What to delete: tasks, folders, or a filter such as `done`.
    ///
    /// Each is a task (stem, hash or path), a folder under a task root (every
    /// task inside it, however deep) or a filter such as `done`. Without any,
    /// `mt rm` deletes what `[rm] default-filter` picks, which is every closed
    /// task unless you change it.
    pub targets: Vec<String>,
    /// Don't ask for confirmation.
    ///
    /// Without a terminal on stdin `mt rm` can't ask, so it refuses unless you
    /// pass this.

    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Show the deletions and rewrites without changing anything.
    #[arg(long)]
    pub dry_run: bool,
}

/// The removal policy. A survivor's rewritable references are its `link()` calls
/// and `links:` edge strings ([`Self::scan`]). Each reference gives a task by
/// file stem ([`Self::identity`]), unless already a SWHID history pointer. The
/// tombstone is the bare quoted SWHID.
struct TaskLinks;

impl Policy for TaskLinks {
    fn scan(&self, source: &str) -> Vec<Target> {
        let scan = link_target_scan(source, None);
        scan.spans
            .into_iter()
            .chain(scan.ambiguous)
            .map(target)
            .collect()
    }

    fn identity(&self, raw: &str) -> Option<String> {
        if is_history_pointer(raw) {
            None
        } else {
            Some(normalize_link(raw))
        }
    }

    /// The label a tombstone carries. `referrers` never asks for one, and the
    /// walk renders its own from the minted id, so this exists because the
    /// trait requires it.
    fn tombstone(&self, _retired: &Artifact, swhid: &Swhid) -> String {
        format!("\"{}\"", swhid.render())
    }
}

/// Run the `rm` command.
///
/// Applies the plan in place (deletes the selected task files, rewrites inbound
/// links) but does not commit: the user reviews the diff and commits. A task
/// nothing references deletes directly, with no git at all: no toplevel
/// discovery, no tombstone, no mint. When a survivor does reference a removed
/// task, [`tombstones`] decides per file whether git can recover it.
///
/// # Errors
/// Refuse an unknown target, an invalid filter or a declined prompt.
/// Also refuse if a survivor fails to load or its edit changes the wrong fields.
pub fn run(args: &RmArgs) -> Result<()> {
    let project = util::open_warned()?;

    // Readiness over the full set, before any narrowing, so `ready`/`blocked`/
    // `terminal` predicates resolve the same as `list`.
    let readiness = Readiness::compute(&project.outcome.tasks, &project.config);
    let eligible = select_targets(&project, &args.targets, &readiness)?;

    if eligible.is_empty() {
        println!("nothing to remove");
        return Ok(());
    }

    let root = canonical(&project.root)?;
    let show = std::io::stdout().is_terminal();
    let hooks = Hooks::new(&project, &eligible, &readiness, show);

    let plan = removal(&project.outcome.tasks, &eligible, &root)?;
    verify_rewrites(&project, &plan)?;
    finalize(&plan, args, &root, &hooks)
}

/// Check the exact bytes `apply` will write. Strips and tombstones both remove
/// an edge from the evaluated task graph, but no other authored value should change.
fn verify_rewrites(project: &Project, plan: &Plan) -> Result<()> {
    if plan.rewrites.is_empty() {
        return Ok(());
    }
    let removed: HashSet<&Path> = plan
        .deletions
        .iter()
        .map(|item| item.rel.as_path())
        .collect();
    for rewrite in &plan.rewrites {
        let original = project
            .outcome
            .tasks
            .iter()
            .find(|task| task.file == rewrite.rel)
            .ok_or_else(|| Diag::failed("can't find the task to rewrite").at_file(&rewrite.rel))?;
        let mut expected = original.clone();
        expected.links.retain(|link| {
            !kind_targets_tasks(&link.kind, &project.config.tasks.links)
                || !resolve_link_path(&original.file, &link.task)
                    .is_some_and(|path| removed.contains(path.as_path()))
        });
        let candidate = Candidate {
            rel: &rewrite.rel,
            source: &rewrite.contents,
        };
        let actual =
            harvest_candidate(&project.root, &project.config, candidate).map_err(|err| {
                util::load_diag(Kind::Refused, &err).hint(Hint::new("edit the link by hand"))
            })?;
        pre_write::verify_edit(&expected, Some(actual))?;
    }
    Ok(())
}

/// The plan for `tasks` under `root`. A task nothing references skips the
/// tombstone, so no git at all: the plain delete applies. Only when a survivor
/// points at an eligible task is the repository consulted.
///
/// # Errors
/// A survivor that fails to read or splice.
fn removal(tasks: &[Task], eligible: &HashSet<String>, root: &Path) -> Result<Plan> {
    let (retire, survivors) = artifacts(tasks, eligible, root);
    let mut referrers = typst_cleanup::referrers(&retire, &survivors, &TaskLinks)?;
    add_evaluated_referrers(tasks, eligible, &mut referrers);
    if referrers.is_empty() {
        return Ok(typst_cleanup::delete_plan(&retire));
    }
    plan(tasks, eligible, &retire, &referrers, root)
}

/// Convert a scanned span into a cleanup [`Target`].
fn target(span: TargetSpan) -> Target {
    Target {
        raw: span.raw,
        range: span.range,
    }
}

/// Add the references the evaluated task model knows about, including computed
/// target expressions and custom wrappers the source scan cannot locate. They
/// make the preflight consult git and then reach the rewrite walk, which can
/// refuse a target it cannot rewrite instead of deleting silently.
fn add_evaluated_referrers(
    tasks: &[Task],
    eligible: &HashSet<String>,
    referrers: &mut BTreeMap<PathBuf, BTreeSet<String>>,
) {
    for task in tasks.iter().filter(|task| !eligible.contains(&task.id)) {
        let ids: BTreeSet<String> = task
            .links
            .iter()
            .map(|link| normalize_link(&link.task))
            .filter(|id| eligible.contains(id))
            .collect();
        if !ids.is_empty() {
            referrers.entry(task.file.clone()).or_default().extend(ids);
        }
    }
}

/// The plan deletes every eligible file and splices every inbound edge pointing
/// at one. [`tombstones`] decides per task whether the edge becomes a SWHID or
/// goes.
///
/// # Errors
/// A survivor that fails to read or splice.
fn plan(
    tasks: &[Task],
    eligible: &HashSet<String>,
    retire: &[Artifact],
    referrers: &BTreeMap<PathBuf, BTreeSet<String>>,
    root: &Path,
) -> Result<Plan> {
    let tombstones = tombstones(retire, referrers, root)?;
    Ok(Plan {
        deletions: typst_cleanup::delete_plan(retire).deletions,
        rewrites: inbound_rewrites(tasks, eligible, root, Retarget::Tombstones(&tombstones))?,
    })
}

/// A SWHID for every referenced task git can recover, and `None` for one it
/// cannot. `None` is the strip: git has never seen the file, the file carries
/// uncommitted changes, or it lies outside the repository, so no id would
/// recover the bytes this run deletes.
///
/// Only the tasks a survivor references get a mint. An unreferenced task skips
/// the tombstone, and a repository walk per file is not free.
///
/// # Errors
/// A tasks root the run cannot resolve.
fn tombstones(
    retire: &[Artifact],
    referrers: &BTreeMap<PathBuf, BTreeSet<String>>,
    root: &Path,
) -> Result<HashMap<String, Option<Swhid>>> {
    let referenced: BTreeSet<&str> = referrers.values().flatten().map(String::as_str).collect();
    let git_root = match git::toplevel(root) {
        Ok(dir) => Some(canonical(&dir)?),
        Err(_) => None,
    };
    let mut minted: HashMap<String, Option<Swhid>> = HashMap::new();
    for artifact in retire
        .iter()
        .filter(|artifact| referenced.contains(artifact.id.as_str()))
    {
        minted.insert(artifact.id.clone(), mint(artifact, git_root.as_deref()));
    }
    Ok(minted)
}

/// The SWHID for one artifact, or `None` when git cannot recover it. Every
/// failure is a strip: the question is only whether the file is in git history,
/// and a repository that cannot answer it has not put the file there.
fn mint(artifact: &Artifact, git_root: Option<&Path>) -> Option<Swhid> {
    let git_root = git_root?;
    let rel = artifact.abs.strip_prefix(git_root).ok()?;
    swhid_mint::git::mint_rev_path(git_root, &mindtape::slash_path(rel)).ok()
}

/// Refuse to ask when nobody can answer: with stdin not a terminal the prompt
/// would reach nobody, and `--yes` is the way to confirm without one.
///
/// Takes the terminal answer rather than reading it. A test then reaches both
/// arms whatever the suite's stdin is.
fn ensure_can_ask(stdin_is_terminal: bool) -> Result<()> {
    if stdin_is_terminal {
        return Ok(());
    }
    Err(
        Diag::refused("can't ask for confirmation without a terminal")
            .hint(Hint::new("pass --yes to remove without asking")),
    )
}

/// Ask the person at the terminal whether to go on with `plan`.
///
/// # Errors
/// Refuses without a terminal to ask on, and reports `aborted by user` when the
/// answer is no.
fn ask_to_proceed(plan: &Plan) -> Result<()> {
    ask_with(plan, std::io::stdin().is_terminal(), crate::diag::confirm)
}

/// [`ask_to_proceed`] with the terminal answer and the question given. A test
/// then reaches the prompt whatever the suite's stdin is.
fn ask_with(
    plan: &Plan,
    stdin_is_terminal: bool,
    confirm: impl FnOnce(&[String]) -> Result<bool>,
) -> Result<()> {
    ensure_can_ask(stdin_is_terminal)?;
    ensure_confirmed(confirm(&prompt_lines(plan))?)
}

/// `Ok` for a yes. A no is the user stopping the run.
fn ensure_confirmed(answered_yes: bool) -> Result<()> {
    if answered_yes {
        return Ok(());
    }
    Err(Diag::failed("aborted by user"))
}

/// The tail shared by every removal: the dry-run report, the `[[on.rm]]`
/// `before` actions, confirmation, the atomic apply, the `after` actions and the
/// summary. Skips every write on `--dry-run`, which doesn't run a hook either: a
/// dry run doesn't change anything, and a gate command may. `root` gates the
/// applied report's commit hint, which prints only inside a git repository.
///
/// # Errors
/// A gate that refuses stops the removal before anything reaches disk. Without
/// a terminal and without `--yes` it refuses. A declined prompt aborts with
/// `aborted by user`. The apply propagates its write failures.
fn finalize(plan: &Plan, args: &RmArgs, root: &Path, hooks: &Hooks<'_>) -> Result<()> {
    if args.dry_run {
        report_plan(plan);
        println!("dry run: nothing written");
        return Ok(());
    }

    let matched = hooks.run(&mut std::io::stdout())?;
    if !args.yes {
        ask_to_proceed(plan)?;
    }

    apply(plan)?;
    hooks.after(&matched, &mut std::io::stdout())?;
    report_applied(plan, root);
    Ok(())
}

/// The `eligible` tasks (to retire) and the rest (the survivors to scan), as
/// typst-cleanup's [`Artifact`]s under `root`. Every removal path starts here:
/// [`typst_cleanup::referrers`] and [`typst_cleanup::delete_plan`] both take
/// this split.
fn artifacts(
    tasks: &[Task],
    eligible: &HashSet<String>,
    root: &Path,
) -> (Vec<Artifact>, Vec<Artifact>) {
    tasks
        .iter()
        .map(|task| Artifact {
            abs: root.join(&task.file),
            rel: task.file.clone(),
            id: task.id.clone(),
        })
        .partition(|artifact| eligible.contains(&artifact.id))
}

/// `path` made absolute and symlink-free.
fn canonical(path: &Path) -> Result<PathBuf, Diag> {
    mindtape::canonical(path).map_err(|err| {
        Diag::failed("can't resolve path")
            .value(mindtape::display_path(path))
            .io(&err)
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_select;
