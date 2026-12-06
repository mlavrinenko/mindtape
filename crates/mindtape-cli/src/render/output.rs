//! Rendering tasks as a table, JSON, or CSV.

use std::path::Path;

use crate::diag::{Diag, Result};
use mindtape::config::Config;
use mindtape::model::numeric::{NumValue, format_num};
use mindtape::{CanonicalTask, Readiness, ReadyState, Task};
use serde::Serialize;
use serde_json::Value;

use crate::cmd::schema::{LS, SET_LS};
use crate::render::RenderCtx;
use crate::render::columns::{ColumnId, joined_rows};
use crate::render::envelope::Envelope;
use crate::render::extra;
pub(crate) use crate::render::payload::JsonContext;
use crate::render::payload::{AppliedJson, TruncatedJson, canonical_tasks, ls_payload};

/// Output format for `list` and `eval`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    /// An aligned table.
    #[default]
    Table,
    /// A JSON object with the tasks and how mt picked them.
    Json,
    /// Comma-separated values with a header row.
    Csv,
    /// One task file path per line, to hand to another program, as in
    /// `rg TODO $(mt ls ready --format path)`.
    #[value(name = "path")]
    Path,
    /// Paths as for `path`, each ending in a NUL byte, for `xargs -0` and paths
    /// with spaces.
    #[value(name = "path0")]
    Path0,
}

/// What `--limit` cut from a listing: the rows the caller saw against the rows
/// the filter actually matched. The code constructs it only when the limit bit,
/// so `shown < total` holds by construction and a consumer never re-derives
/// whether the listing hid anything. Absent *is* "this listing is complete"
/// (`truth/tasks/2026-08/ls-limit-flag.typ`). `skip` is the `--skip` this run
/// applied before `-n` (`0` when the flag was absent), carried along so
/// [`Self::next_skip`] can advance it rather than restate it
/// (`truth/tasks/2026-09/add-skip-and-a-next-command-hint-to-ls-paging.typ`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Truncation {
    pub shown: usize,
    pub total: usize,
    pub skip: usize,
}

impl Truncation {
    /// The truncation `--limit`/`--skip` produced: `total` matched tasks,
    /// `skip` dropped before the cut, `limit` shown after it. It is `None` when
    /// the caller omits `--limit`, because `--skip` alone shows every remaining
    /// row and never truncates on its own. It is also `None` when this page
    /// reaches the end of the match set (`skip + shown >= total`). A listing
    /// that fits under its own cap is not truncated, and saying so would train
    /// the reader to skip the line that means something.
    #[must_use]
    pub fn new(limit: Option<usize>, skip: usize, total: usize) -> Option<Self> {
        let limit = limit?;
        let shown = limit.min(total.saturating_sub(skip));
        (skip + shown < total).then_some(Self { shown, total, skip })
    }

    /// The `--skip` value that continues from here: this page's `--skip`
    /// advanced past the rows it actually showed, not past `total`. A caller
    /// that runs it next sees the next page, not a gap or a repeat.
    #[must_use]
    pub fn next_skip(&self) -> usize {
        self.skip + self.shown
    }

    /// How many matched rows this page left out after it: `37 more not shown`.
    /// Plain, with no next-page command, which needs the parsed `LsArgs` this
    /// type does not carry. `crate::cmd::ls::print_footer` adds it for the one
    /// caller that has them, and the interactive picker shows it as is.
    #[must_use]
    pub fn footer(self) -> String {
        let hidden = self.total.saturating_sub(self.skip + self.shown);
        format!("{hidden} more not shown")
    }
}

fn status_name(task: &Task) -> String {
    task.status
        .as_ref()
        .map_or_else(String::new, |status| status.name.clone())
}

/// Render `tasks` in the chosen `format`. `ctx` carries the config, the
/// readiness driving the table's dependency column, and the environment a
/// column's conditional visibility evaluates against. Only `JSON` reads
/// `envelope` at all. When it is `Some`, `JSON` wraps the task array in the
/// [`Envelope`] whose `$schema` names the `ls` schema, carrying `tasks`,
/// `applied`, `truncated` and `retired`
/// (`truth/tasks/2026-07/conditional-ls-rules.typ`,
/// `truth/tasks/2026-11/generate-a-schema-for-every-json-output.typ`,
/// `truth/tasks/2026-08/ls-limit-flag.typ`). `None`, a caller with no rule or
/// view context, keeps the bare array.
///
/// `Table`, `CSV`, `Path` and `Path0` ignore `envelope`. The caller
/// (`crate::cmd::ls`) prints the table's attribution and truncation lines under
/// it. The three machine formats are record streams with nowhere to put a
/// document-level fact: no header, no colour, no hyperlinks, no envelope. A
/// `csv` reader and `xargs -0` get records and nothing else
/// (`truth/tasks/2026-08/emit-a-plain-path-list-from-ls.typ`).
///
/// # Errors
/// Returns an error if JSON or CSV serialization fails, or if a column's
/// `rules` condition fails to evaluate (`table` and `csv` only, because the
/// record formats resolve no columns).
pub fn render(
    tasks: &[Task],
    format: OutputFormat,
    ctx: RenderCtx<'_>,
    envelope: Option<JsonContext<'_>>,
) -> Result<String> {
    match format {
        OutputFormat::Table => crate::render::table::render(tasks, ctx),
        OutputFormat::Json => render_json(tasks, ctx.config, ctx.readiness, envelope),
        OutputFormat::Csv => render_csv(tasks, ctx),
        OutputFormat::Path => Ok(render_path(tasks, ctx.root)),
        OutputFormat::Path0 => Ok(render_path0(tasks, ctx.root)),
    }
}

/// One project's part of a set's listing: its name, and its rows with what
/// renders them, or the error that kept it from listing.
#[derive(Debug, Clone, Copy)]
pub struct SetGroup<'a> {
    pub project: &'a str,
    pub listed: std::result::Result<Listed<'a>, &'a Diag>,
}

/// The rows of one listed project, what renders them, and their envelope.
#[derive(Debug, Clone, Copy)]
pub struct Listed<'a> {
    pub tasks: &'a [Task],
    pub ctx: RenderCtx<'a>,
    pub envelope: JsonContext<'a>,
}

/// Render a set's listing in the chosen `format`, the projects in order. The
/// table and CSV join every listed project's rows under one header, with the
/// `PROJECT` column first. JSON is an array of one `mt ls --json` object per
/// project, each with its `project` and its `error` (`null` when it listed).
/// The path formats run on through every project.
///
/// # Errors
/// As [`render`].
pub fn render_set(groups: &[SetGroup<'_>], format: OutputFormat) -> Result<String> {
    let listed: Vec<(&[Task], RenderCtx<'_>)> = groups
        .iter()
        .filter_map(|group| group.listed.ok())
        .map(|listed| (listed.tasks, listed.ctx))
        .collect();
    match format {
        OutputFormat::Table => crate::render::table::render_groups(&listed),
        OutputFormat::Json => render_set_json(groups),
        OutputFormat::Csv => render_csv_groups(&listed),
        OutputFormat::Path => Ok(listed
            .iter()
            .map(|(tasks, ctx)| render_path(tasks, ctx.root))
            .filter(|body| !body.is_empty())
            .collect::<Vec<_>>()
            .join("\n")),
        OutputFormat::Path0 => Ok(listed
            .iter()
            .map(|(tasks, ctx)| render_path0(tasks, ctx.root))
            .collect()),
    }
}

/// The object `mt @set ls --json` prints: one listing per project.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct SetLsPayload {
    /// One listing per project, in set order.
    pub projects: Vec<ProjectListingJson>,
}

/// One project's part of a set's JSON listing: the `mt ls --json` document
/// plus the project's name and the error that kept it from listing.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ProjectListingJson {
    /// The project's name.
    pub project: String,
    /// The selected task records, empty when the project failed.
    pub tasks: Vec<CanonicalTask>,
    /// Which rule and view won each facet, or `null` when it failed.
    pub applied: Option<AppliedJson>,
    /// What `--limit` cut, or `null`.
    pub truncated: Option<TruncatedJson>,
    /// The stems a `touches()` call met with no matching task.
    pub retired: Vec<String>,
    /// Why the project did not list, or `null` when it did.
    pub error: Option<String>,
}

/// `mt @set ls --json`: one envelope per project, as [`render_set`] says.
fn render_set_json(groups: &[SetGroup<'_>]) -> Result<String> {
    let payload = SetLsPayload {
        projects: groups.iter().map(project_listing).collect(),
    };
    Ok(serde_json::to_string_pretty(&Envelope::new(
        SET_LS, payload,
    ))?)
}

/// One group as its share of a set's JSON document.
fn project_listing(group: &SetGroup<'_>) -> ProjectListingJson {
    let project = group.project.to_owned();
    match group.listed {
        Ok(listed) => {
            let listing = ls_payload(
                listed.tasks,
                listed.ctx.config,
                listed.ctx.readiness,
                listed.envelope,
            );
            ProjectListingJson {
                project,
                tasks: listing.tasks,
                applied: Some(listing.applied),
                truncated: listing.truncated,
                retired: listing.retired,
                error: None,
            }
        }
        Err(diag) => ProjectListingJson {
            project,
            tasks: Vec::new(),
            applied: None,
            truncated: None,
            retired: Vec::new(),
            error: Some(diag.to_string()),
        },
    }
}

/// `path` format: one task path per line, joined (not trailing). The caller
/// prints this through `println!`, which supplies the final newline the same
/// way every other format already relies on it.
fn render_path(tasks: &[Task], root: &Path) -> String {
    tasks
        .iter()
        .map(|task| crate::render::file_path::cell_text(root, &task.file))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `path0` format: each task path is its own NUL-ended record, including the
/// last. Unlike [`render_path`], the caller must print this verbatim (`print!`,
/// not `println!`), since a stray trailing newline after the final NUL would
/// land inside the last `xargs -0` argument.
fn render_path0(tasks: &[Task], root: &Path) -> String {
    tasks
        .iter()
        .map(|task| {
            format!(
                "{}\0",
                crate::render::file_path::cell_text(root, &task.file)
            )
        })
        .collect()
}

fn render_json(
    tasks: &[Task],
    config: &Config,
    readiness: &Readiness,
    envelope: Option<JsonContext<'_>>,
) -> Result<String> {
    match envelope {
        Some(context) => {
            let payload = ls_payload(tasks, config, readiness, context);
            Ok(serde_json::to_string_pretty(&Envelope::new(LS, payload))?)
        }
        None => Ok(serde_json::to_string_pretty(&json_value(
            tasks, config, readiness, None,
        ))?),
    }
}

/// [`render_json`]'s document, before the caller prints it.
fn json_value(
    tasks: &[Task],
    config: &Config,
    readiness: &Readiness,
    envelope: Option<JsonContext<'_>>,
) -> Value {
    match envelope {
        Some(context) => serde_json::to_value(Envelope::new(
            LS,
            ls_payload(tasks, config, readiness, context),
        ))
        .unwrap_or(Value::Null),
        None => Value::Array(
            canonical_tasks(tasks, config, readiness)
                .into_iter()
                .map(|canonical| serde_json::to_value(canonical).unwrap_or(Value::Null))
                .collect(),
        ),
    }
}

/// Render CSV over the same resolved column set and order the table renderer
/// uses ([`crate::render::columns::resolve_order`]: `[ls] columns-order` plus
/// each column's `when` against [`mindtape::LS_COLUMNS`]). `--format csv` and
/// the default table then never disagree on which columns appear or in what
/// sequence.
///
/// Column *mapping decision*: CSV column values are the plain/raw field, such
/// as the status legend's raw name or the numeric priority score. The table
/// instead shows coloured, labelled cell text. That matches CSV's prior
/// behaviour and stays friendly to non-interactive consumers. Two columns
/// diverge from the table on purpose, and for one reason. Where the table shows
/// something only the render that produced it can resolve, CSV emits the stable
/// value a program can keep.
///
/// - `slug#`: a stem hash lengthens when a new stem comes to share its
///   prefix, so CSV emits the task's stable `id` under an `id` header instead.
/// - `file`: the table's cell is relative to the process's working directory
///   ([`crate::render::file_path::cell_text`]), so one task reads
///   `tasks/a.typ` from the root and `../tasks/a.typ` from `tasks/`. CSV
///   emits `task.file`, the project-root-relative path, byte-identical to
///   `--format json`'s `file` key and to what the `path` filter field
///   compares. The two machine formats then never disagree by cwd
///   (`truth/tasks/2026-09/csv-and-json-disagree-about-what-the-file-field-means.typ`).
///   Rendering that path from where the reader stands is `--format path`'s
///   whole job, and the table's.
///
/// Fields with no [`mindtape::LS_COLUMNS`] entry (`kind`, `estimate`, `tags`
/// and derived tags) have no column to drive from. They are not represented
/// here, same as the table. A declared `x-` field does have one, and emits
/// under its key rather than the table's short header, because the key is
/// stable and unambiguous. `--format json` is the escape hatch: it always
/// emits every field.
fn render_csv(tasks: &[Task], ctx: RenderCtx<'_>) -> Result<String> {
    render_csv_groups(&[(tasks, ctx)])
}

/// [`render_csv`] over more than one listing under one header: the columns any
/// of them shows ([`joined_rows`]), each row's cells built by its own listing.
fn render_csv_groups(groups: &[(&[Task], RenderCtx<'_>)]) -> Result<String> {
    let (rows, columns) = joined_rows(groups)?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(columns.iter().map(csv_header))?;
    for ((_, ctx), rows) in groups.iter().zip(&rows) {
        for (_, task) in rows {
            let row: Vec<String> = columns.iter().map(|id| csv_value(id, task, *ctx)).collect();
            writer.write_record(row)?;
        }
    }
    let bytes = writer.into_inner()?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// CSV header text for a resolved column: its [`ColumnId::key`], except for
/// `StemHash`. There `id` describes the CSV cell's content (the task's stable
/// id), where the table's `slug#` holds a hash that can lengthen.
///
/// A declared column keeps its key, dotted path and all, rather than the
/// table's short header or its `label`. The key is stable and unambiguous, and
/// the short header is for a reader.
fn csv_header(id: &ColumnId) -> &str {
    match id {
        ColumnId::StemHash => "id",
        other => other.key(),
    }
}

/// CSV cell text for a resolved column: the plain/raw field value (see the
/// mapping decision on [`render_csv`]), not the table's styled [`CellSpec`].
///
/// [`CellSpec`]: crate::render::field::CellSpec
fn csv_value(id: &ColumnId, task: &Task, ctx: RenderCtx<'_>) -> String {
    let (config, readiness) = (ctx.config, ctx.readiness);
    match id {
        ColumnId::Project => ctx.project.unwrap_or_default().to_owned(),
        ColumnId::StemHash => task.id.clone(),
        ColumnId::Status => status_name(task),
        ColumnId::Ready => ready_text(readiness.state(task)).to_owned(),
        ColumnId::Priority => priority_display(task.priority.as_ref(), config),
        ColumnId::Due => task.due.clone().unwrap_or_default(),
        ColumnId::Title => task.title.clone(),
        ColumnId::Why => mindtape::waits_on(readiness.blockers(task)),
        ColumnId::Children => task.children.to_string(),
        ColumnId::Progress => task.progress().map(|p| p.to_string()).unwrap_or_default(),
        ColumnId::File => task.file_key(),
        ColumnId::Extra(name) => extra::raw(task, name, config),
        ColumnId::Derived(name) => extra::derived_raw(task, name, config),
    }
}

/// Plain readiness text for a CSV cell: settled tasks render blank, matching
/// the table's `ready` column significance (hidden unless something blocks).
fn ready_text(state: ReadyState) -> &'static str {
    match state {
        ReadyState::Ready => "ready",
        ReadyState::Blocked => "blocked",
        ReadyState::Settled => "",
    }
}

/// Project one task to a JSON object via the canonical schema
/// ([`CanonicalTask`]), the single shape shared with `mt import`. `config`
/// resolves a framework priority's read-side score.
pub fn task_to_json(task: &Task, config: &Config) -> Value {
    let canonical = CanonicalTask::from_task(task, config);
    serde_json::to_value(canonical).unwrap_or(Value::Null)
}

/// The plain display string for a priority value. A framework value resolves to
/// its numeric score, and anything else uses the numeric-field display (empty
/// when absent).
fn priority_display(value: Option<&NumValue>, config: &Config) -> String {
    match value {
        Some(framework @ NumValue::Framework { .. }) => config
            .tasks
            .priority
            .resolve(framework)
            .map(format_num)
            .unwrap_or_default(),
        other => other.map(NumValue::as_display).unwrap_or_default(),
    }
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "output_tests_envelope.rs"]
mod tests_envelope;
