//! `mt recur --advance N`: pre-materialize N future spawns forward from a
//! task, without closing the current instance. Plan a chain in memory, then
//! check both the rules and the evaluated occurrences before writing any file.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::diag::Result;
use chrono::NaiveDate;
use mindtape::Task;
use mindtape::recur::Recur;
use mindtape::recur::dates::{self as recur_dates, effective_materialize};

use super::{
    Materialize, Occurrence, RecurArgs, Rewrite, StemDest, dates, guard_double_spawn, mint_stem,
    occurrence_index, parent_dir, plan_next, plan_step, recurrence_kind, shown,
};
use crate::cmd::write_guard::{self, Mode};
use crate::diag::{self, Diag, Hint, Kind, Note};
use crate::pre_write::{self, Pending};
use crate::util::{self, Project};

pub(super) fn do_advance(
    project: &Project,
    task: &Task,
    abs: &Path,
    recur: &Recur,
    args: &RecurArgs,
) -> Result<()> {
    let Some(count) = args.advance else {
        return Err(Diag::usage("--advance needs a count"));
    };
    check_advance_preconditions(project, task, recur, args, count)?;
    let spawned = build_advance_chain(project, task, abs, recur, count)?;
    write_advance_chain(project, &spawned, args.dry_run)
}

/// The checks `--advance` needs before touching anything: `spawn`-only,
/// bounded by `[tasks.recur] max-advance`, and the double-spawn guard.
pub(super) fn check_advance_preconditions(
    project: &Project,
    task: &Task,
    recur: &Recur,
    args: &RecurArgs,
    count: u32,
) -> Result<()> {
    let recur_config = &project.config.tasks.recur;
    let materialize = effective_materialize(recur, recur_config);
    if materialize != "spawn" {
        return Err(
            Diag::refused("--advance needs a task that spawns, but its materialize is")
                .value(materialize)
                .hint(Hint::new("run mt recur without --advance")),
        );
    }
    if count > recur_config.max_advance {
        return Err(Diag::refused("--advance is over [tasks.recur] max-advance")
            .value(count.to_string())
            .note(Note::new("max-advance").name(recur_config.max_advance.to_string())));
    }
    guard_double_spawn(project, task, args.force)
}

pub(super) struct Spawn {
    pub file: PathBuf,
    pub due: NaiveDate,
    pub rewrite: Rewrite,
}

/// Chain `count` future spawns forward from `task` in memory: each entry's
/// content already carries its own recurrence-role edge back to the previous
/// one.
/// The chain only builds the sources, and [`write_advance_chain`] decides
/// dry-run against write. The chain stops early (without erroring) once a stop
/// condition trips on a non-empty chain, since the earlier spawns are still a
/// valid partial batch.
///
/// The first hop is anchor-aware (`plan_next`) and every hop after it steps
/// off the previous occurrence's date instead (`plan_step`). See that function
/// for why an anchor cannot be re-asked mid-chain. The chain claims each minted
/// stem as it plans it. A later hop that lands on the same name then gets the
/// `-2`/`-3` suffix rather than the file the hop before it already spoke for.
/// A `{slug}`-only template, or a rule that repeats a date, is how that
/// collision happens.
pub(super) fn build_advance_chain(
    project: &Project,
    task: &Task,
    abs: &Path,
    recur: &Recur,
    count: u32,
) -> Result<Vec<Spawn>> {
    let recur_config = &project.config.tasks.recur;
    let kind = recurrence_kind(&project.config)?;
    let dir = parent_dir(abs)?;
    let (today, mut due_cursor, mut start_cursor) = dates(task, &project.config)?;
    let mut current = recur.clone();
    let mut index = occurrence_index(&project.outcome.tasks, task, kind);
    let source = std::fs::read_to_string(abs).map_err(|err| Diag::cannot_read(abs, &err))?;
    let mut claimed = HashSet::new();
    let mut spawned: Vec<Spawn> = Vec::new();

    for _ in 0..count {
        let planned = match spawned.last() {
            None => plan_next(&current, recur_config, today, due_cursor),
            Some(previous) => plan_step(&current, previous.due),
        };
        let next = match planned {
            Ok(next) => next,
            Err(err) if !spawned.is_empty() => {
                diag::emit(&Diag::verbatim(
                    Kind::Warning,
                    format!("stopping early: {err}"),
                ));
                break;
            }
            Err(err) => return Err(err),
        };
        let stem = mint_stem(
            project,
            task,
            next,
            index,
            &StemDest {
                dir,
                claimed: &claimed,
            },
        )?;
        claimed.insert(stem.clone());
        let file = dir.join(format!("{stem}.typ"));
        let occurrence = Occurrence::new(today, due_cursor, start_cursor, next, &current);
        let (predecessor, source) = spawned.last().map_or((task, source.as_str()), |previous| {
            (&previous.rewrite.expected, previous.rewrite.source.as_str())
        });
        let rewrite = Rewrite::build(
            source,
            predecessor,
            &project.config,
            &occurrence,
            Materialize::Spawn { stem: &stem, kind },
        )?;
        spawned.push(Spawn {
            file,
            due: next,
            rewrite,
        });
        start_cursor = occurrence.start;
        due_cursor = Some(next);
        current.count = occurrence.count;
        index += 1;
    }
    Ok(spawned)
}

/// Print a preview (dry-run), or check the whole chain and write it.
///
/// The destination guard runs over every member first, for a preview as much
/// as for a write. Each occurrence lands beside its predecessor, so one
/// invisible member refuses the batch before its folder exists.
///
/// The check is all-or-nothing, and the chain is why. Every occurrence's source
/// is the previous one rewritten, and each carries a recurrence-role edge back
/// to its predecessor. The members are only valid as a set. A lone occurrence
/// whose predecessor the guard refused points at a file that does not exist,
/// and one rejected entry condemns every entry after it. Refusing the batch
/// leaves the disk untouched, which is the only outcome with no half-chain to
/// unpick afterwards.
pub(super) fn write_advance_chain(
    project: &Project,
    spawned: &[Spawn],
    dry_run: bool,
) -> Result<()> {
    for Spawn { file, .. } in spawned {
        write_guard::check(project, file, Mode::Recur)?;
    }
    if dry_run {
        for Spawn { file, due, .. } in spawned {
            println!(
                "would spawn {} (due {})",
                shown(project, file),
                recur_dates::format_iso(*due)
            );
        }
        return Ok(());
    }

    let pending: Vec<Pending<'_>> = spawned
        .iter()
        .map(|entry| Pending {
            file: &entry.file,
            source: &entry.rewrite.source,
        })
        .collect();
    let mut evaluated =
        pre_write::verify_batch(project, &project.outcome.tasks, &pending)?.into_iter();
    for entry in spawned {
        pre_write::verify_edit(
            &entry.rewrite.expected,
            evaluated.next().and_then(|v| v.task),
        )?;
    }

    for Spawn { file, due, rewrite } in spawned {
        util::write_task(&project.config, file, rewrite.source.clone())?;
        println!(
            "spawned {} (due {})",
            shown(project, file),
            recur_dates::format_iso(*due)
        );
    }
    Ok(())
}
