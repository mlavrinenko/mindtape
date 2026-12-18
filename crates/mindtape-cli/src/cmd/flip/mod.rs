//! `mt flip <status> <task>...`: stamp a new status onto tasks.
//!
//! Mutates each task's `status:` to `<status>` dated today, the same shape
//! `add` stamps the initial status (shortcut `name(y, m, d)` for a prelude name,
//! generic `status("name", y, m, d)` otherwise, both via
//! [`mindtape::emit::status_value`]). The status must be a configured legend value.
//!
//! Every legend value also doubles as a top-level shortcut verb dispatched here:
//! `mt done a7k x3m` == `mt flip done a7k x3m` (see [`run_external`]).
//! Built-in subcommands win on a name clash, and a shadowing legend value draws
//! a warning. `mt flip --list` prints the available shortcut verbs.
//!
//! Batch semantics mirror `rm`. The command resolves every target before it
//! writes any file, then applies the valid edits and reports any resolution or
//! post-edit validation problem without rolling the rest back.
//!
//! A landed batch closes with one post-write revalidation over a single reload
//! ([`crate::cmd::flip::batch`]).
//!
//! `flip` is also the one command that runs the project's `[[on.flip]]` actions
//! ([`crate::cmd::flip::hooks`]). They run per target, after the transition and
//! note-requirement guards and before the write, so a refusing gate leaves that
//! task's file untouched. A hook's command may run `mt flip` too, and `mt flip`
//! refuses a nested flip of a task into a status it is already taking
//! ([`crate::cmd::flip::chain`]), so hooks can't loop.
//!
//! A hook's `after` actions run once per landed task, for every hook whose
//! `when` matched it. They cannot refuse the flip. The write already happened.
//! A failing command warns. That is the phase a project refreshes what its own
//! write staled in. The batch revalidates after them. The check then sees the
//! files where `after` left them.
//!
//! One `after` action moves a file rather than running something: `dir` moves
//! the task into a project-root-relative folder and repoints every edge that
//! names it (`r#move`). It runs in declaration order with the rest, so a `run`
//! after it sees the new path.
//!
//! # Files
//!
//! - `batch.rs`: the post-write revalidation of a landed batch, and the
//!   batch's error report.
//! - `chain.rs`: the flips in progress above this `mt`, which a nested flip
//!   may not repeat.
//! - `guards.rs`: the transition and note guards cleared before a write.
//! - `hooks.rs`: the `[[on.flip]]` action runner.
//! - `hooks_cmd.rs`: executing a `run` action's command.
//! - `move.rs`: the `dir` action's move plan.
//! - `verbs.rs`: the shortcut-verb errors, shadow warning and `--list`.
//! - `tests*.rs`, `*_tests.rs`: unit tests.

pub(crate) mod batch;
pub(crate) mod chain;
pub(crate) mod hooks;
pub(crate) mod hooks_cmd;
mod r#move;
mod verbs;
use verbs::{list_verbs, unknown_command, unknown_status, warn_shadowed_verbs};

use std::io::IsTerminal;
use std::path::Path;

use clap::{Args, CommandFactory, FromArgMatches, Parser};
use mindtape::config::Legend;
use mindtape::{status_value, today_ymd};
use typst_edit::apply;

use crate::cmd::flip::batch::{Landed, after_batch_diags, finish, note_hint};
use crate::cmd::flip::hooks::{Hooks, Transition, note_with_overrides};
use crate::diag::{Diag, Hint, Note, Result};
use crate::render::link::HyperlinksArg;
use crate::task_edit::{task_with, upsert_named_arg};
use crate::util::{self, Project};

/// Arguments for `mt flip`.
#[derive(Args)]
pub struct FlipArgs {
    /// The new status, one of those your project defines.
    #[arg(required_unless_present = "list")]
    pub status: Option<String>,

    /// The tasks to change, each by stem, hash or path.
    pub tasks: Vec<String>,

    /// A note on the new status.
    ///
    /// Without it, mt clears the old status's note.
    #[arg(short = 'm', long = "note", value_name = "NOTE")]
    pub note: Option<String>,

    /// List your project's statuses, each usable as a command, and exit.
    #[arg(long)]
    pub list: bool,

    /// Allow a status change your project's rules or checks would refuse.
    ///
    /// It allows a change your project's rules forbid, and one a failing
    /// `[[on.flip]]` check would block. The status note records a skipped
    /// check.
    #[arg(long)]
    pub force: bool,

    /// Don't print what `[[on.flip]]` hooks show.
    ///
    /// A failing check still prints.

    #[arg(short = 'q', long)]
    pub quiet: bool,

    #[command(flatten)]
    pub hyperlinks: HyperlinksArg,
}

// Parser wrapper for the shortcut-verb path: the raw external argv
// (`<status> <task>...`, plus any `-m`) re-parsed into [`FlipArgs`]. Not a doc
// comment, because clap would print it as the verb's help.
#[derive(Parser)]
#[command(no_binary_name = true)]
struct Shortcut {
    #[command(flatten)]
    args: FlipArgs,
}

/// Run the canonical `flip` subcommand.
///
/// # Errors
/// Returns an error if the project fails to open, the status is not a legend
/// value, or any target fails to resolve or validate after the edit.
pub fn run(args: &FlipArgs) -> Result<()> {
    run_as(&util::open_warned()?, args, Via::Flip)
}

/// How the user spelled the command, so a hint can repeat it.
#[derive(Clone, Copy)]
pub(crate) enum Via {
    /// `mt flip <status> …`
    Flip,
    /// `mt <status> …`
    Shortcut,
}

/// Dispatch a per-status shortcut verb: `external` is the raw `[verb, args…]`
/// captured by the `external_subcommand` fallback, where `verb` is the status.
///
/// # Errors
/// Returns an error if `verb` is not a configured legend value (an unknown
/// command) or the underlying flip fails. Args that do not parse exit through
/// clap with its usage error.
pub fn run_external(external: &[String]) -> Result<()> {
    let mut project = util::open_warned()?;
    let verb = external
        .first()
        .ok_or_else(|| Diag::usage("empty shortcut invocation"))?
        .as_str();
    let legend = &project.config.tasks.status;
    if !legend.contains(verb) {
        return Err(unknown_command(verb, legend));
    }
    // clap prints a help request to stdout and exits 0, a usage error to
    // stderr and exits 2, as `mt flip` does.
    let matches = shortcut_command(verb)
        .try_get_matches_from(external)
        .unwrap_or_else(|err| err.exit());
    let parsed = Shortcut::from_arg_matches(&matches)?;
    // `main` couldn't see this flag, since clap never parsed the line, so the
    // project opened with the config's choice alone.
    if parsed.args.hyperlinks.hyperlinks.is_some() {
        project.hyperlinks =
            util::hyperlinks_with(parsed.args.hyperlinks.hyperlinks, &project.config);
    }
    run_as(&project, &parsed.args, Via::Shortcut)
}

/// The parser for `mt <verb> …`, presented as that verb: named `mt <verb>`,
/// described in its own words, with the status positional (the verb itself,
/// already given) left out of the usage.
pub(crate) fn shortcut_command(verb: &str) -> clap::Command {
    Shortcut::command()
        .name(verb.to_owned())
        .bin_name(format!("mt {verb}"))
        .about(format!(
            "Set tasks' status to `{verb}`. Same as `mt flip {verb} <task>...`"
        ))
        .mut_arg("status", |arg| arg.hide(true).index(1))
        .mut_arg("tasks", |arg| arg.index(2))
}

/// Flip `args.status` onto every resolved task in `project`.
#[cfg(test)]
pub(crate) fn run_with(project: &Project, args: &FlipArgs) -> Result<()> {
    run_as(project, args, Via::Flip)
}

fn run_as(project: &Project, args: &FlipArgs, via: Via) -> Result<()> {
    warn_shadowed_verbs(&project.config);

    if args.list {
        list_verbs(&project.config);
        return Ok(());
    }

    let status = args
        .status
        .as_deref()
        .ok_or_else(|| Diag::usage("status is required"))?;
    if args.tasks.is_empty() {
        return Err(Diag::usage("no tasks given")
            .hint(Hint::new("name at least one task after the status")));
    }
    let legend = &project.config.tasks.status;
    if !legend.is_empty() && !legend.contains(status) {
        return Err(unknown_status(status, legend));
    }

    // Resolve every target before mutating, so each reference reads the project
    // the caller listed.
    let refs = util::Refs::new(project)?;
    let mut resolved = Vec::new();
    let mut problems: Vec<Diag> = Vec::new();
    for spec in &args.tasks {
        match refs.task(spec) {
            Ok(found) => resolved.push((found.task.clone(), found.path)),
            Err(err) => problems.push(note_hint(err.into(), spec, args, via)),
        }
    }

    let batch = Batch {
        project,
        args,
        status,
        hooks: &Hooks::new(
            project,
            hooks_enabled(args.quiet, std::io::stdout().is_terminal()),
        ),
        ymd: today_ymd(),
    };
    // The project as this batch's own writes have already left it. Each
    // accepted flip is folded back in, so the next target is checked against a
    // project that carries the earlier ones — a flip that unblocks a later
    // target must not have that target refused for a violation it has already
    // cured.
    let mut world = project.outcome.tasks.clone();
    let mut landed = Landed::default();
    let mut flipped = 0;
    for (task, abs) in &resolved {
        match flip_target(&batch, &mut world, task, abs) {
            Ok(matched) => {
                landed.record(task, matched);
                flipped += 1;
            }
            Err(problem) => problems.push(name_target(problem, &task.id, args.tasks.len())),
        }
    }

    if !landed.is_empty() {
        // `after` runs once per landed task, so the revalidation below reads
        // the files where `after` left them.
        batch
            .hooks
            .after(&mut landed, status, &mut std::io::stdout())?;
        after_batch_diags(&project.root, &landed, &mut problems)?;
    }
    finish(problems, flipped, args.tasks.len())
}

/// `problem` with the task it is about named by its stem, when the batch holds
/// more than one target.
fn name_target(problem: Diag, stem: &str, targets: usize) -> Diag {
    if targets > 1 {
        problem.note(Note::new("task").name(stem))
    } else {
        problem
    }
}

/// The pre-write guards, split out to keep this file under its line budget.
/// See [`check_transition`].
mod guards;
use guards::{check_children, check_note_required, check_transition, check_unblocked};

/// The parts of a `flip` run that every target in the batch shares.
struct Batch<'a> {
    project: &'a Project,
    args: &'a FlipArgs,
    /// The status the flip stamps.
    status: &'a str,
    /// The project's `[[on.flip]]` runner.
    hooks: &'a Hooks<'a>,
    /// Today, resolved once so a batch cannot straddle midnight.
    ymd: (i32, u8, u8),
}

/// Guard, hook and write one target. `Ok(matched)` when the flip landed, naming
/// the positions of the hooks whose `when` matched so their `after` actions run
/// once for this task. `Err(diag)` says why it did not. The batch reports it and
/// moves on, and a refused target leaves its own file untouched without rolling
/// back the rest.
///
/// Order matters. `mt flip` refuses a flip already in progress above this `mt`
/// first, `--force` or not, since its hooks would start this one again. The
/// transition graph and the note requirement are cheap, local checks, so they
/// run before any configured command does.
fn flip_target(
    batch: &Batch<'_>,
    world: &mut Vec<mindtape::Task>,
    task: &mindtape::Task,
    abs: &Path,
) -> std::result::Result<Vec<usize>, Diag> {
    let (args, status) = (batch.args, batch.status);
    batch.hooks.chain().admit(abs, &task.id, status)?;
    let legend = &batch.project.config.tasks.status;
    if !args.force {
        check_transition(legend, task.status.as_ref(), status)?;
        let blockers =
            mindtape::blockers_of(world, &asked(task, batch.project), &batch.project.config);
        check_unblocked(legend, status, &blockers)?;
        check_children(world, task, status, &batch.project.config)?;
    }
    check_note_required(legend, status, args.note.as_deref())?;
    let outcome = batch.hooks.run(
        &Transition {
            task,
            path: abs,
            target: status,
            force: args.force,
        },
        &mut std::io::stdout(),
    )?;
    if let Some(refusal) = outcome.refusal {
        return Err(refusal);
    }
    let note = note_with_overrides(args.note.as_deref(), &outcome.forced);
    let restamp = task.status.as_ref().is_some_and(|s| s.name == status);
    flip_one(batch, world, abs, note.as_deref())?;
    report_flip(task, status, restamp);
    notice_recur(task, status, legend, &batch.project.config.tasks.recur);
    Ok(outcome.matched)
}

/// `task` with every `waits-on` entry answered. The loader covers open tasks
/// only, so a flip out of a terminal status asks here before its guard reads
/// the answers.
fn asked(task: &mindtape::Task, project: &Project) -> mindtape::Task {
    let mut task = task.clone();
    mindtape::waits::ask(&mut task, &project.config, &project.root);
    task
}

/// Rewrite the task at `abs`: stamp the batch's status dated its `ymd` (with
/// optional `note`), check the result at that same path, and write it only if
/// it passes. The re-stamp determination (did the task already carry the
/// status) is the caller's, computed before the write.
///
/// A refused flip is not written, and so is not restored either: the file
/// still holds exactly what its author put there. `after_batch`'s revalidation
/// stays as the net for what a landed flip does to other tasks. This check
/// covers only the task being rewritten.
fn flip_one(
    batch: &Batch<'_>,
    world: &mut Vec<mindtape::Task>,
    abs: &Path,
    note: Option<&str>,
) -> Result<()> {
    let project = batch.project;
    let source = std::fs::read_to_string(abs).map_err(|err| Diag::cannot_read(abs, &err))?;
    let updated =
        status_edit(&source, batch.status, batch.ymd, note).map_err(|err| err.at_file(abs))?;
    let task = crate::pre_write::verify_one(project, world, abs, &updated)?
        .filter(|task| {
            task.status.as_ref().is_some_and(|s| {
                s.name == batch.status
                    && s.date.as_deref().and_then(mindtape::parse_ymd) == Some(batch.ymd)
            })
        })
        .ok_or_else(|| {
            Diag::refused("the edit did not produce the requested status and date")
                .at_file(abs)
                .hint(Hint::new(
                    "check the status helper or edit the file by hand",
                ))
        })?;
    util::write_task(&project.config, abs, updated)?;
    crate::pre_write::absorb(world, task);
    Ok(())
}

/// Rewrite the `status:` argument of the sole `task.with(…)` in `source` to
/// `status` dated `ymd` with an optional note. Pure: no I/O.
pub(crate) fn status_edit(
    source: &str,
    status: &str,
    ymd: (i32, u8, u8),
    note: Option<&str>,
) -> Result<String> {
    let call = task_with(source)?;
    let value = status_value(status, ymd, note);
    let edit = upsert_named_arg(source, &call, "status", &value)?;
    Ok(apply(source, vec![edit])?)
}

/// Print a one-line transition summary for one task.
fn report_flip(task: &mindtape::Task, status: &str, restamp: bool) {
    if restamp {
        util::report_change("re-stamped", task, &format!("{status} (today)"));
    } else {
        let from = task.status.as_ref().map_or("(unset)", |s| s.name.as_str());
        util::report_change("flipped", task, &format!("{from} → {status}"));
    }
}

/// After a successful flip to a terminal status, notice a recurring task
/// rather than staying silent. `mt done` stays a pure close: it never strips
/// `recur` or advances anything (see
/// `truth/tasks/2026-07/command-semantics-cqrs.typ`). A `spawn` series still has
/// a next occurrence to materialize, so point at `mt recur`. A `mutate` series
/// has no further file to advance, so note that this closes it.
fn notice_recur(
    task: &mindtape::Task,
    status: &str,
    legend: &Legend,
    recur_config: &mindtape::recur::RecurConfig,
) {
    let Some(recur) = &task.recur else { return };
    if !legend.terminal().iter().any(|t| t == status) {
        return;
    }
    match mindtape::recur::dates::effective_materialize(recur, recur_config) {
        "mutate" => println!(
            "{} is recurring (mutate), so closing it ends the series",
            task.id
        ),
        _ => println!(
            "{} is recurring. Run `mt recur {}` to advance it",
            task.id, task.id
        ),
    }
}

/// Whether the post-write hooks should run, given a non-quiet run attached to a
/// terminal. Split out so both operands are stageable without a pty.
fn hooks_enabled(quiet: bool, stdout_tty: bool) -> bool {
    !quiet && stdout_tty
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_output;

#[cfg(test)]
mod tests_revalidate;

#[cfg(test)]
mod tests_unblocked;

#[cfg(test)]
mod tests_children;

#[cfg(test)]
mod tests_verbs;

#[cfg(test)]
mod tests_note_required;
