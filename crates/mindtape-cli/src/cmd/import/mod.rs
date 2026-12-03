//! `mt import` reads canonical task-JSON (a file arg or stdin `-`) and writes
//! native `.typ` tasks. It maps each record onto this project's config policy
//! (`mindtape::map_canonical`), emits it with the project's `[tasks]
//! emit-imports` list (`mindtape::emit_task_with`), lands the whole batch,
//! validates it as a set, and reports. It is "`mt add` without a template, from
//! a full record", and it reuses `mt add`'s destination resolution (`--dir`)
//! and dedupe.
//!
//! One bad record does not refuse the batch. The rest still land, and the
//! per-record report says which did. The run exits 1 once it has printed the
//! report, if it skipped any record. It never lands the bad one first: it
//! validates the whole batch before it writes a byte, so it never creates a
//! rejected record. That discipline lives in [`mod@write`], and input parsing
//! lives in [`input`].
//!
//! No `--from`/`--via` source selector: sources are jq adapters, upstream of
//! the pipe (`truth/tasks/2026-07/import-tasks-from-other-trackers.typ`).
//!
//! # Files
//!
//! - `input.rs` reads and parses the canonical task-JSON input.
//! - `place.rs` decides where each record lands and which stems the batch
//!   already claims.
//! - `write.rs` lands or previews the emitted batch.

mod input;
mod place;
mod write;

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use crate::diag::Result;
use clap::Args;
use mindtape::model::canonical::CanonicalStatus;
use mindtape::{CanonicalTask, Config, EntryKind, MapOptions, map_canonical};

use crate::cmd::install::hint::{names_prelude_package, prelude_diag};
use crate::diag::{Diag, Hint, Kind};
use crate::util::{self, Project};
use place::Placement;
use write::{StagedTask, TaskOutcome};

/// Arguments for `mt import`.
#[derive(Debug, Args)]
pub struct ImportArgs {
    /// The JSON file to import, or `-` for stdin.
    ///
    /// `mt ls --json` writes this format.
    #[arg(value_name = "FILE", default_value = "-")]
    pub input: String,

    /// The directory to write every task in.
    ///
    /// A relative path resolves from the project root, and `mt import` takes
    /// an absolute one as-is. Without it, each task goes where its `file` field
    /// says, or to the first root.
    #[arg(long, value_name = "DIR")]
    pub dir: Option<String>,

    /// Removed. Use `--dir`.
    #[arg(long, hide = true, value_name = "DIR")]
    pub into: Option<String>,

    /// Removed. Use `--dir`.
    #[arg(long = "to", hide = true, value_name = "SUBDIR")]
    pub to: Option<String>,

    /// Show what `mt import` would write, without writing anything.
    #[arg(long)]
    pub dry_run: bool,

    /// The status, dated today, for a task that has none.
    #[arg(long, value_name = "NAME")]
    pub status: Option<String>,

    /// Rename a status on the way in, as `OLD=NEW`.
    ///
    /// Repeat it for each status.

    #[arg(long = "map", value_name = "OLD=NEW")]
    pub map: Vec<String>,

    /// Drop tags your project doesn't allow, instead of reporting an error.
    ///
    /// Without it, mt keeps those tags and reports an error.

    #[arg(long)]
    pub drop_unmapped: bool,
}

/// Run `mt import`.
///
/// # Errors
/// Returns an error if the project fails to open, the input fails to read, or
/// `--map` holds a bad entry.
pub fn run(args: &ImportArgs) -> Result<()> {
    crate::cmd::add::refuse_legacy(args.into.as_ref(), args.to.as_ref())?;
    run_with(&util::open()?, args)
}

fn run_with(project: &Project, args: &ImportArgs) -> Result<()> {
    let raw = input::read_source(&args.input)?;
    let outcomes = import_records(project, args, &raw)?;
    report(&outcomes, args.dry_run);
    fail_on_skips(&outcomes, args.dry_run)
}

/// Return an error that carries the skip count when any record failed. A
/// script can then tell a partial import from a whole one. By then the passing
/// records are already on disk.
fn fail_on_skips(outcomes: &[TaskOutcome], dry_run: bool) -> Result<()> {
    let skipped = outcomes.iter().filter(|outcome| !outcome.filed).count();
    if skipped == 0 {
        return Ok(());
    }
    let mut problems = outcomes.iter().flat_map(|outcome| &outcome.problems);
    if let Some(message) = problems.find(|message| names_prelude_package(message)) {
        crate::diag::emit(&prelude_diag(Kind::Failed, message));
    }
    Err(Diag::batch(
        if dry_run { "would file" } else { "filed" },
        outcomes.len() - skipped,
        outcomes.len(),
    ))
}

/// Run the core pipeline: parse `raw` canonical JSON, map/stem/emit each
/// record, then land (or, under `--dry-run`, preview) the batch. [`run_with`]
/// calls this after it reads the input, so tests can drive the pipeline
/// without stdin/file plumbing.
///
/// # Errors
/// Returns an error if `raw` fails to parse, a `--map` entry holds a bad value,
/// or `mt import` cannot create or write the destination.
fn import_records(project: &Project, args: &ImportArgs, raw: &str) -> Result<Vec<TaskOutcome>> {
    let config = &project.config;
    let records = input::parse_records(&args.input, raw)?;
    let mut placement = Placement::new(project, args);
    let opts = map_options(args)?;

    let mut staged = Vec::with_capacity(records.len());
    let mut early = Vec::new();

    for (idx, mut record) in records.into_iter().enumerate() {
        let label = record_label(&record, idx);
        default_status(&mut record, args.status.as_deref());
        let mapped = map_canonical(&record, config, &opts);
        let dest = placement.dest_for(&record);
        match stem_for(&record.id, &mapped.task.title, config, placement.taken()) {
            Ok(stem) => {
                let mut task = mapped.task;
                task.id.clone_from(&stem);
                let source = mindtape::emit_task_with(&task, &config.tasks.emit_imports);
                staged.push(StagedTask {
                    label,
                    dest,
                    stem,
                    source,
                    report: mapped.report,
                });
            }
            Err(err) => early.push(TaskOutcome {
                label,
                stem: String::new(),
                filed: false,
                problems: vec![err.to_string().into()],
                report: mapped.report,
            }),
        }
    }

    let mut outcomes = if args.dry_run {
        write::preview(project, staged)?
    } else {
        write::land(project, staged)?
    };
    outcomes.extend(early);
    Ok(outcomes)
}

/// Build [`MapOptions`] from `--map`/`--drop-unmapped`.
fn map_options(args: &ImportArgs) -> Result<MapOptions> {
    let mut status_map = BTreeMap::new();
    for entry in &args.map {
        let Some((old, new)) = entry
            .split_once('=')
            .filter(|(old, new)| !old.is_empty() && !new.is_empty())
        else {
            return Err(Diag::usage("--map expects OLD=NEW")
                .value(entry)
                .hint(Hint::example("--map todo=proposed")));
        };
        status_map.insert(old.to_owned(), new.to_owned());
    }
    Ok(MapOptions {
        status_map,
        drop_unmapped_tags: args.drop_unmapped,
    })
}

/// Build the human label for a report line: the authored `id`, else the title,
/// else a positional fallback (`idx` is 0-based).
fn record_label(record: &CanonicalTask, idx: usize) -> String {
    if !record.id.is_empty() {
        record.id.clone()
    } else if !record.title.is_empty() {
        record.title.clone()
    } else {
        format!("record #{}", idx + 1)
    }
}

/// Stamp `status` (dated today) onto a record missing one, when `--status`
/// supplies a default. This runs before [`map_canonical`]. The value then flows
/// through the same `--map`/legend checks as an authored status. Without
/// `--status`, `map_canonical` applies its own default (the legend's initial
/// value).
fn default_status(record: &mut CanonicalTask, status: Option<&str>) {
    if record.status.is_some() {
        return;
    }
    let Some(name) = status else { return };
    record.status = Some(CanonicalStatus {
        name: name.to_owned(),
        date: Some(mindtape::today_iso()),
        note: None,
    });
}

/// Pick the destination stem for a record. The stem is the record's `id` when
/// that is a usable file stem: an export carries it, and links between records
/// reference it. Otherwise the stem is the deterministic candidate from `title`
/// ([`mindtape::stem_for_title`], what a jq adapter's id-less record gets).
/// Either candidate goes through disambiguation against `existing` (every
/// loaded task's stem, the destination files and every stem already claimed
/// within this batch). `existing` gains the chosen stem. Later records in the
/// same batch then never collide with it. The collision policy is a `-2`,
/// `-3`, ... suffix, the existing behaviour of
/// [`mindtape::model::naming::disambiguate`].
///
/// # Errors
/// Returns an error when there is no usable `id` and `title` slugifies to
/// nothing, the configured `[tasks.naming] stem` template holds a bad value, or
/// disambiguation exhausts its numeric-suffix ceiling.
fn stem_for(
    id: &str,
    title: &str,
    config: &Config,
    existing: &mut HashSet<String>,
) -> Result<String> {
    let candidate = if usable_stem(id) {
        id.to_owned()
    } else {
        if mindtape::slug_from_title(title).is_empty() {
            return Err(Diag::failed("can't name the task file from an empty title"));
        }
        mindtape::stem_for_title(title, config, mindtape::today_ymd())
            .map_err(|err| Diag::verbatim(Kind::Failed, err.to_string()))?
    };
    let stem = mindtape::model::naming::disambiguate(&candidate, |c| existing.contains(c))
        .map_err(|err| Diag::verbatim(Kind::Failed, err.to_string()))?;
    existing.insert(stem.clone());
    Ok(stem)
}

/// Whether `id` can be a bare file stem: non-empty, no path separator, no dot.
fn usable_stem(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\', '.'])
}

/// Print "N filed, M skipped" to stderr, plus a line per record with its label,
/// outcome, mapping report entries (mapped/defaulted/dropped/violated) and any
/// load/validate problem. A filed record also reports the `x-<ns>` extras it
/// carried, since a skipped record writes none of them. This mirrors `mt add`'s
/// warnings-to-stderr convention. Under `--dry-run` the wording is `would file`
/// and the report ends with `dry run: nothing written`, as `mt mv` does.
fn report(outcomes: &[TaskOutcome], dry_run: bool) {
    crate::diag::emit_text(&render_report(outcomes, dry_run));
}

fn render_report(outcomes: &[TaskOutcome], dry_run: bool) -> String {
    let filed = outcomes.iter().filter(|outcome| outcome.filed).count();
    let verb = if dry_run { "would file" } else { "filed" };
    let mut out = format!("{filed} {verb}, {} skipped\n", outcomes.len() - filed);
    for outcome in outcomes {
        render_task(&mut out, outcome, verb);
    }
    if dry_run {
        out.push_str("dry run: nothing written\n");
    }
    out
}

fn render_task(out: &mut String, outcome: &TaskOutcome, filed_verb: &str) {
    let verb = if outcome.filed { filed_verb } else { "skipped" };
    let renamed = if outcome.filed && outcome.stem != outcome.label {
        format!(" as {}", outcome.stem)
    } else {
        String::new()
    };
    let _ = writeln!(out, "  {}: {verb}{renamed}", outcome.label);
    for entry in &outcome.report.entries {
        let _ = writeln!(
            out,
            "    [{}] {}: {}",
            entry_kind_label(entry.kind),
            entry.field,
            entry.message
        );
    }
    if outcome.filed && !outcome.report.carried_extras.is_empty() {
        let _ = writeln!(
            out,
            "    extras carried: {}",
            outcome.report.carried_extras.join(", ")
        );
    }
    for problem in &outcome.problems {
        let _ = writeln!(out, "    - {problem}");
        if let Some(detail) = &problem.detail {
            let _ = writeln!(out, "      note: {detail}");
        }
    }
}

fn entry_kind_label(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Mapped => "mapped",
        EntryKind::Defaulted => "defaulted",
        EntryKind::Dropped => "dropped",
        EntryKind::Violated => "violated",
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_helpers;
