//! `mt add`: file a new task from a Typst slot template. It fills the slots,
//! validates, then writes (or prints under `--print`). A rejected add doesn't
//! write a file. `[add] verify-when` decides whether a run validates, and a
//! run that skips it files an incomplete task and says so.
//!
//! # Files
//!
//! - `dedup.rs`, `target.rs`, `output.rs`: `--dedup`, destination and stem,
//!   `--format`/`--json`.
//! - `values.rs`, `values_ops.rs`, `tokens.rs`, `field_values.rs`,
//!   `yaml_values.rs`, `templates/`: value sources, ordered `--set` operations,
//!   non-slot field writes, YAML.
//! - `draft.rs`, `hooks.rs`, `pipeline.rs`, `seed.rs`: the partially filled
//!   task, `[[on.add]]` execution, the render order and the values the editor
//!   starts from.
//! - `interactive.rs`, `scaffold.rs`, `hint.rs`, `notes.rs`, `title.rs`: the
//!   editor session and the scaffold it opens, refusal hint, fill note, title
//!   from words or stdin.
//! - `retired.rs`: the retired-field refusals for a template and a rendered task.

pub(crate) mod dedup;
mod draft;
mod hooks;
pub(crate) mod interactive;
pub(crate) mod output;
mod pipeline;
mod retired;
mod scaffold;
mod seed;
pub(crate) mod tokens;
pub(crate) mod values;
pub(crate) mod values_ops;
pub(crate) mod yaml_values;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{IsTerminal as _, Write as _};
use std::path::Path;

use crate::diag::Result;
use clap::Args;
use mindtape::{Config, FieldOp, RawValue, SlotKind, SlotSpec, discover_slots, escape_markup};

use self::output::Format;
use crate::cmd::add::dedup::DedupArg;
use crate::cmd::add::values::{DescribeFormat, describe_for, resolve_template};
use crate::diag::{Diag, Hint, Note};
use crate::task_edit::filing_status;
use crate::util;

mod hint;
use hint::Rescue;
mod field_values;
mod header;
pub(crate) use header::{inject_header, splice_config_slots};
mod notes;
mod target;
mod title;
use notes::report_injected;
pub(crate) use target::minted_stem;
pub(crate) use target::{
    dest_dir, refuse_assignee, refuse_difficulty, refuse_due, refuse_legacy, refuse_priority,
    warn_if_outside_roots,
};
use target::{output_stem, resolve_dir, resolve_outcome};

/// Arguments for `mt add`.
// A clap flag struct: each `--flag` is an independent boolean toggle.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default, Args)]
pub struct AddArgs {
    /// The task's title.
    ///
    /// mt joins the words with spaces.
    #[arg(value_name = "TITLE")]
    pub title: Vec<String>,

    /// The template to fill.
    ///
    /// Defaults to your project's default template. `mt templates`
    /// lists them.
    #[arg(long = "template", short = 't', value_name = "TEMPLATE")]
    pub template: Option<String>,

    /// Read slot values from a JSON or YAML file, or `-` for stdin.
    ///
    /// Repeat it to merge more than one file, and a later file wins on a shared
    /// key.
    #[arg(long = "values", short = 'f', value_name = "PATH")]
    pub values: Vec<String>,

    /// Set a slot or a field, as `key=value`, `key+=value` or `key@path`.
    ///
    /// `key+=value` adds to a list, and `key@path` reads the value from a
    /// file. These apply after `--values`, so a `key=value` wins on a shared
    /// key and a `key+=value` appends to the merged list.
    #[arg(long = "set", value_name = "KEY=VALUE")]
    pub set: Vec<String>,

    /// Slots or fields to set after `--`, written as for `--set`.
    ///
    /// One line looks like `mt add "Fix login" -- tags+=auth summary@notes.txt`.
    /// They apply after `--set`.
    #[arg(last = true, value_name = "KEY=VALUE")]
    pub tokens: Vec<String>,

    /// The directory to write the task in.
    ///
    /// A relative path resolves from the project root, and an absolute one
    /// stays as-is. Without it, an `[[on.add]]` hook may choose the directory,
    /// else mt writes to the first configured root.
    #[arg(long, value_name = "DIR")]
    pub dir: Option<String>,

    /// Removed. Use `--dir`.
    #[arg(long, hide = true, value_name = "DIR")]
    pub into: Option<String>,

    /// Removed. Use `--dir`.
    #[arg(long = "to", hide = true, value_name = "SUBDIR")]
    pub to: Option<String>,

    /// Removed. Use `--set x-priority.impact=<n>` and its siblings.
    #[arg(long, hide = true, value_name = "VALUE")]
    pub priority: Option<String>,

    /// Removed. Use `--set x-difficulty=<value>`.
    #[arg(long, hide = true, value_name = "VALUE")]
    pub difficulty: Option<String>,

    /// Removed. Use `--set x-assignee=<name>`.
    #[arg(long, hide = true, value_name = "NAME")]
    pub assignee: Option<String>,

    /// Removed. Use `--set x-due=<YYYY-MM-DD>`.
    #[arg(long, hide = true, value_name = "DATE")]
    pub due: Option<String>,

    /// The start date, as YYYY-MM-DD.
    #[arg(long, value_name = "DATE")]
    pub start: Option<String>,

    /// The file name, without `.typ`.
    ///
    /// Defaults to a slug of the title.
    #[arg(long, value_name = "STEM")]
    pub name: Option<String>,

    /// The status to file the task with.
    ///
    /// Defaults to the template's status, else your project's first status
    /// that doesn't close a task.
    #[arg(long, value_name = "NAME")]
    pub status: Option<String>,

    /// Fill the template's slots in your editor.
    ///
    /// Needs a terminal.

    #[arg(long)]
    pub edit: bool,

    /// Print the template's slots and the project's add hooks instead of
    /// filing a task.
    ///
    /// `--describe=json` prints the same list, hooks included, as JSON.
    #[arg(long, value_name = "FORMAT", num_args = 0..=1, require_equals = true, default_missing_value = "text")]
    pub describe: Option<String>,

    /// Print the filled task instead of writing it.
    #[arg(long)]
    pub print: bool,

    /// Check the new task against your project's rules.
    ///
    /// Whatever `[add] verify-when` says.
    #[arg(long, conflicts_with = "no_verify")]
    pub verify: bool,

    /// Don't check the new task against your project's rules.
    ///
    /// Whatever `[add] verify-when` says.
    #[arg(long = "no-verify")]
    pub no_verify: bool,

    /// Don't run the project's `[[on.add]]` hooks.
    #[arg(long = "no-hooks")]
    pub no_hooks: bool,

    /// What to do when a task with that file name exists.
    ///
    /// Without it, mt follows your project's `[tasks.naming]` settings.

    #[arg(long, value_enum, value_name = "MODE")]
    pub dedup: Option<DedupArg>,

    /// How to report what `mt add` did.
    #[arg(long, value_enum, default_value_t)]
    pub format: Format,

    /// Same as `--format json`.
    #[arg(long)]
    pub json: bool,
}

/// The format this run reports in: `--json` is shorthand for `--format json`
/// and wins, otherwise `--format` (which has its own default).
fn effective_format(args: &AddArgs) -> Format {
    if args.json { Format::Json } else { args.format }
}

/// The fields with an explicit `=` from the caller: an append does not count,
/// since a later hook may still set the field.
fn explicit_sets(ops: &[(String, FieldOp)]) -> BTreeSet<String> {
    ops.iter()
        .filter(|(_, op)| matches!(op, FieldOp::Set(_)))
        .map(|(name, _)| name.clone())
        .collect()
}

/// `mt add --describe`: the template's slots and the project's add hooks.
fn print_describe(
    args: &AddArgs,
    config: &Config,
    root: &Path,
    source: &str,
    format: &str,
) -> Result<()> {
    hint::refuse_title_beside_describe(&args.title, config, root)?;
    let specs = discover_slots(source);
    println!(
        "{}",
        describe_for(config, &specs, DescribeFormat::parse(format)?)?
    );
    Ok(())
}

/// The template source `mt add` renders: the file's own text, minus the
/// comments `[tasks.comments]` would fail in the filed task.
///
/// The strip runs before [`splice_config_slots`], so a comment a caller writes
/// in a slot value survives. The template keeps the comment that documents it
/// for the maintainer reading `.mindtape/templates/`. `mt check` does not scan
/// a template for comments, and the note never fails the gate either.
///
/// # Errors
/// Returns an error when the template is missing or unreadable, or when no
/// template dir holds it and it is not the built-in.
fn template_source(config: &Config, root: &Path, name: &str) -> Result<String> {
    let source = resolve_template(config, root, name)?;
    Ok(mindtape::strip(&source, &config.tasks.comments))
}

/// Run the `add` command.
///
/// # Errors
/// Returns an error if the template or values are invalid, a slot has no value,
/// the target identity collides, or the file write fails.
pub fn run(args: &AddArgs) -> Result<()> {
    refuse_legacy(args.into.as_ref(), args.to.as_ref())?;
    refuse_assignee(args.assignee.as_ref())?;
    refuse_difficulty(args.difficulty.as_ref())?;
    refuse_priority(args.priority.as_ref())?;
    refuse_due(args.due.as_ref())?;
    let project = util::open()?;
    let config = &project.config;

    let template_name = args
        .template
        .clone()
        .unwrap_or_else(|| config.templates.default.clone());
    let source = template_source(config, &project.root, &template_name)?;
    let status = filing_status(config, &source, args.status.as_deref());
    let (source, injected) = splice_config_slots(&source, config, status.as_deref())?;
    retired::refuse_template(&source, config)?;

    if let Some(format) = &args.describe {
        print_describe(args, config, &project.root, &source, format)?;
        return Ok(());
    }

    let check =
        |ready: &pipeline::Ready| pipeline::check_candidate(args, &project, &template_name, ready);
    let request = pipeline::Request {
        template: &template_name,
        source: &source,
        status: status.as_deref(),
        check: &check,
    };
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let ready = pipeline::collect_and_render(args, &project, &request, tty)?;
    report_injected(
        &ready.filled,
        &injected,
        &ready.explicit,
        &ready.env_keys,
        &ready.outcome.touched,
    );

    // Resolve the path the write would land at before the `--print` return:
    // it is the candidate the pre-write check validates, and a preview must
    // clear the same check, or a dry run stops being a preflight.
    let dest = resolve_dir(args, &project, ready.dir.as_deref())?;
    let stem = output_stem(args, &ready.values, config)?;
    let file = dest.join(format!("{stem}.typ"));
    let rel = mindtape::relative_to(&file, &project.root);
    if !ready.verify {
        retired::refuse_rendered(&project.root, config, &rel, &ready.filled)?;
    }

    let rescue = Rescue::new(&template_name, ready.interactive);
    let written = if args.print {
        print_preview(&project, &file, &ready, &rescue)
    } else {
        write_task(args, &project, (&stem, &dest, file), &ready, &rescue)
    };
    let context = hint::RefusalContext {
        config,
        root: &project.root,
        template: &template_name,
        sources: (&source, &ready.filled),
        explicit: &ready.explicit,
    };
    written.map_err(|err| context.decorate(err, rescue.parked.take()))
}

/// Resolve the dedup outcome, then [`commit`] the task.
fn write_task(
    args: &AddArgs,
    project: &util::Project,
    (stem, dest, file): (&str, &Path, std::path::PathBuf),
    ready: &pipeline::Ready,
    rescue: &Rescue,
) -> Result<()> {
    let outcome = resolve_outcome(args, project, stem, dest, file)?;
    let Some(outcome) = outcome else {
        // `--dedup skip` already reported the existing path; nothing to write.
        return Ok(());
    };
    commit(args, project, &outcome, ready, rescue)
}

/// Print the preview, but only after the same pre-write check a write runs.
/// A preview that exits 0 while the write it previews fails is how the sweep
/// landed a retired estimate unit: the dry run green, `--write` dead. A run
/// that skips verification opens both doors.
fn print_preview(
    project: &util::Project,
    file: &Path,
    ready: &pipeline::Ready,
    rescue: &Rescue,
) -> Result<()> {
    if ready.verify {
        pre_verify(project, file, &ready.filled, rescue)?;
    }
    print!("{}", ready.filled);
    Ok(())
}

/// Validate the rendered task, then write it, in that order. A rejected add
/// then doesn't create a file, and the failure is about the input rather than
/// about a file to repair. The write is the last irreversible step: everything
/// that can still say no has already said it.
///
/// The pre-write check needs a project-relative path to evaluate the candidate
/// at, which `mt add --dir /somewhere/else` does not have. That case alone
/// falls back to the old order, write then
/// [`crate::task_edit::verify_written`], and its error still carries [`kept`],
/// because there the file really is on disk.
fn commit(
    args: &AddArgs,
    project: &util::Project,
    outcome: &output::Outcome,
    ready: &pipeline::Ready,
    rescue: &Rescue,
) -> Result<()> {
    let file = outcome.path();
    let checked = !ready.verify || pre_verify(project, file, &ready.filled, rescue)?;

    let dest = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dest).map_err(|err| Diag::cannot_write(dest, &err))?;
    // `create_new`, not `write_atomic`: the dedup check above only proves no
    // file was here a moment ago, and a plain create-or-truncate write would
    // silently clobber one that appeared since. `create_new` fails instead.
    File::create_new(file)
        .and_then(|mut handle| handle.write_all(ready.filled.as_bytes()))
        .map_err(|err| Diag::cannot_write(file, &err))?;
    warn_if_outside_roots(project, dest);
    output::emit(
        outcome,
        &output::handle(project, outcome),
        effective_format(args),
    );
    hooks::after_write(project, ready, file)?;
    if !ready.verify {
        notes::report_unverified();
    }

    if !checked {
        crate::task_edit::verify_written(&project.root, file).map_err(|err| kept(err, file))?;
    }
    Ok(())
}

/// [`crate::task_edit::verify_candidate`], with one thing added: when the
/// values came from an interactive `--edit` buffer, a rejection parks the
/// rendered task in a scratch file and names it.
///
/// The buffer is minutes of typing that the editor's own temp file does not
/// hold, and refusing the write is exactly what makes it unrecoverable. So the
/// file stays out of the tasks root. Parking it outside every root keeps the
/// recovery without the cost: no later `mt` command ever loads it. A
/// `-f`/`--set` rejection parks nothing, and the values are still in the shell
/// history that produced them.
fn pre_verify(project: &util::Project, file: &Path, source: &str, rescue: &Rescue) -> Result<bool> {
    let result = crate::task_edit::verify_candidate(project, file, source, &rescue.template);
    if result.is_err() && rescue.interactive {
        rescue.parked.set(park(source));
    }
    result
}

/// Write `source` to a kept scratch file, returning its path. `None` when the
/// scratch file creation fails, because a failed rescue must not replace the
/// validation error that prompted it.
fn park(source: &str) -> Option<std::path::PathBuf> {
    let mut file = tempfile::Builder::new()
        .prefix("mindtape-rejected-")
        .suffix(".typ")
        .tempfile()
        .ok()?;
    file.write_all(source.as_bytes()).ok()?;
    file.keep().ok().map(|(_, path)| path)
}

/// Escape every fill value that lands in Typst markup, leaving the rest alone.
///
/// The function escapes only a `text` slot (see [`mindtape::SlotKind::Text`]).
/// Every other kind renders as a self-delimiting literal: a quoted string, a
/// number, a `("a",)` list, an `on(y, m, d)` call. There the escaping
/// backslashes would be data, not syntax, and would read back as themselves.
///
/// `raw` ([`mindtape::SlotKind::Raw`]) also splices its value verbatim into
/// markup, like `text`, but this escape pass deliberately leaves it out. The
/// choice belongs to the *template*, not the *caller*. A template is repo
/// content under version control, so `kind: "raw"` is the template author
/// asserting trust in whatever fills this slot. `--set`, `-f` and the
/// environment all count as markup, not as prose that merely contains markup
/// characters. The escape runs here, downstream of every value source.
/// `-f`/`--set`, the positional title, the `MINDTAPE_ADD_*` environment, and
/// the `--edit` buffer all converge on this map. That gives the trust decision
/// exactly one enforcement point.
///
/// The escaped copy feeds `mindtape::fill` only. The caller keeps the authored
/// values, so `mt add` mints the filename slug from the text the user actually
/// typed.
fn markup_safe(
    values: &BTreeMap<String, RawValue>,
    specs: &[SlotSpec],
) -> BTreeMap<String, RawValue> {
    let mut out = values.clone();
    for spec in specs.iter().filter(|spec| spec.kind == SlotKind::Text) {
        if let Some(RawValue::Str(text)) = out.get_mut(&spec.name) {
            *text = escape_markup(text);
        }
    }
    out
}

/// What a failed post-write verification says about the file already on disk.
///
/// Only [`commit`]'s fallback arm reaches this: a destination outside the
/// project root, where the candidate evaluation has to wait until after the
/// write. A rejected task is then a real file by the time the error surfaces.
/// The function keeps that file rather than removing it, because silently
/// deleting a file to tidy up an error message is the worse trade. But "wrote
/// X" followed by a bare error read as if `add` had cleaned up after itself. It
/// never did, and the message says so.
///
/// Under a root the order is the other way round ([`pre_verify`]) and no such
/// file exists, so this note is never printed there.
fn kept(err: Diag, file: &Path) -> Diag {
    let diag = err.note(
        Note::new("the task was kept on disk exactly as written")
            .value(mindtape::display_path(file)),
    );
    if diag.has_hint_room() {
        diag.hint(Hint::new("fix or delete it before the next command"))
    } else {
        diag
    }
}

#[cfg(test)]
mod support_tests;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod tests;
