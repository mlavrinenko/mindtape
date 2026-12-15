//! `mt ls`: query tasks under the configured roots.
//!
//! # Files
//!
//! - `rules.rs`: `[[ls.rules]]` cascade resolution for a bare `mt ls`.
//! - `rules_applied.rs`: `Applied`, which source won each facet.
//! - `set.rs`: `mt @set ls`, one listing over every project of a set.
//! - `interactive/`: the `--interactive` terminal picker.

pub(crate) mod interactive;
pub(crate) mod rules;
pub(crate) mod rules_applied;
pub(crate) mod set;

use crate::diag::Result;
use std::path::PathBuf;

use anstyle::{Effects, Style};

use crate::diag::{Diag, Hint, Kind};
use mindtape::sort::{default_order_with, sort_by_specs};
use mindtape::{ConditionEnv, Config, Filter, Readiness, StemHashes, Task, select};

use self::rules::Applied;
use crate::diag::quote as shell_quote;
use crate::render::RenderCtx;
use crate::render::color::{Painter, is_color_active};
use crate::render::link::HyperlinksArg;
use crate::render::output::{JsonContext, OutputFormat, Truncation, render};
use crate::util;

/// Arguments for `ls`.
#[derive(Debug, clap::Args)]
pub struct LsArgs {
    /// Which tasks to list: a filter expression, or `@view` for a saved view.
    ///
    /// Without it, you get your project's default listing. `''` lists every
    /// task.
    pub filter: Option<String>,

    #[command(flatten)]
    pub flags: LsFlags,
}

/// Output-shaping flags shared verbatim between `ls` and `find`
/// (`crate::cmd::find`, sugar that builds a filter): everything but the filter
/// itself. Flattened into both so a flag can never exist on one and not the
/// other. `crate::model::fields` exists to end that drift, after `filter/mod.rs`
/// and `sort.rs` disagreed about which fields exist (see
/// `truth/tasks/2026-08/mt-find-as-sugar-over-contains.typ`).
#[derive(Debug, Clone, clap::Args)]
pub struct LsFlags {
    /// Output format.
    #[arg(long, value_enum, default_value_t)]
    pub format: OutputFormat,

    /// Same as `--format json`.
    #[arg(long)]
    pub json: bool,

    /// Show at most N tasks, after filtering and sorting.
    ///
    /// A table says how many it left out.
    #[arg(short = 'n', long)]
    pub limit: Option<usize>,

    /// Skip the first N rows after sorting.
    ///
    /// For page two of `-n 20`, use `--skip 20`. When `--limit` cuts the table
    /// off, its footer shows the `--skip` for the next page.
    #[arg(long)]
    pub skip: Option<usize>,

    /// Sort by a field, such as `--sort start:asc`.
    ///
    /// Repeat it to break ties, or pass `@view` to sort as that view does.
    #[arg(long)]
    pub sort: Vec<String>,

    /// The columns to show, comma-separated, or `@view` for a view's columns.
    #[arg(long, value_name = "COLS")]
    pub columns: Option<String>,

    /// Pick a task from the table and open it in your editor.
    ///
    /// Type a task's hash to highlight it, and press Enter to open it. Needs a
    /// terminal.

    #[arg(short = 'i', long, conflicts_with = "json")]
    pub interactive: bool,

    #[command(flatten)]
    pub hyperlinks: HyperlinksArg,
}

/// Run the `ls` command.
///
/// # Errors
/// Returns an error if the project fails to open or the filter/sort is invalid.
pub fn run(args: &LsArgs) -> Result<()> {
    if let Some(held) = crate::project_set::held_set() {
        return set::run(args, held);
    }
    run_with(args, util::open_warned()?)
}

pub(crate) fn run_with(args: &LsArgs, project: util::Project) -> Result<()> {
    if args.flags.interactive {
        return crate::cmd::ls::interactive::run(args, project);
    }
    let listing = resolve_and_select(args, project)?;

    let format = effective_format(args);
    let retired = listing.config.retired_refs();
    let envelope = JsonContext {
        applied: &listing.applied,
        truncated: listing.truncated,
        retired: &retired,
    };
    let body = render(&listing.tasks, format, listing.render_ctx(), Some(envelope))?;
    print_body(&body);
    if matches!(format, OutputFormat::Table) {
        print_footer(args, &listing);
    }
    Ok(())
}

/// Print a rendered listing: a body owns its final terminator or never does.
///
/// A body that ends in `\n` prints as is, as does one that ends in NUL. `csv`
/// ends every record with `\n`. Every `path0` path carries its own NUL, since a
/// newline would land inside the final `xargs -0` argument. Any other body gets
/// one newline. An empty body stays empty, so an empty `path` listing counts 0
/// in `wc -l` and a `while read` loop never runs.
fn print_body(body: &str) {
    if body.is_empty() {
        return;
    }
    print!("{body}");
    if !body.ends_with(['\n', '\0']) {
        println!();
    }
}

/// The format this run renders in: `--json` is shorthand for `--format json`
/// and wins, otherwise `--format` (which has its own default).
fn effective_format(args: &LsArgs) -> OutputFormat {
    if args.flags.json {
        OutputFormat::Json
    } else {
        args.flags.format
    }
}

/// The effective format's config-facing name, backing `format` in a
/// condition. Read off clap's own value enum rather than a second `match`, so
/// a new `--format` variant cannot arrive with a name the condition language
/// disagrees about.
fn format_name(args: &LsArgs) -> String {
    clap::ValueEnum::to_possible_value(&effective_format(args))
        .map_or_else(String::new, |value| value.get_name().to_owned())
}

/// The dim lines under a rendered table. They say where the listing came from,
/// how many of the project's tasks it shows, and how many task files failed to
/// load. When `--limit` hid rows, they also say how many more matched and give
/// the command that fetches the next page. Table only: every other format is a
/// record stream a reader parses, so a trailing prose line there is corruption,
/// not information.
fn print_footer(args: &LsArgs, listing: &Listing) {
    let painter = Painter::new(is_color_active());
    let dim = Style::new().effects(Effects::DIMMED);
    let next_page = listing.truncated.map(|cut| {
        let next = next_command_hint(args, crate::selector::hint().as_deref(), cut.next_skip());
        format!("{} · next page: {next}", cut.footer())
    });
    let footer = rules::footer(
        &listing.applied,
        listing.tasks.len(),
        listing.project_total,
        listing.broken,
        terminal_width(),
    );
    let empty = (args.flags.skip.unwrap_or(0) == 0 && listing.truncated.is_none())
        .then(|| rules_applied::empty_hint(listing.tasks.len(), listing.project_total))
        .flatten();
    let lines = std::iter::once(footer).chain(empty).chain(next_page);
    // The table body ends in its own newline, so this blank line is the
    // footer's separator, not a leftover of the body's print.
    println!();
    for line in lines {
        println!("{}", painter.paint(&line, dim));
    }
}

/// The width the footer wraps at, or `None` when stdout is not a terminal.
fn terminal_width() -> Option<usize> {
    terminal_size::terminal_size().map(|(width, _)| usize::from(width.0))
}

/// The command that fetches the next page after a truncated listing. It holds
/// this run's own filter and flags, after the `selector` that chose its project
/// if any (`@name` or `-w <path>`), with `--skip` set to `next_skip`. That value
/// is this page's `--skip` advanced past what it showed, never restated from an
/// existing `--skip` on the command line, which `next_skip` already accounts
/// for. The command comes from the parsed [`LsArgs`] rather than raw `argv`, so
/// it is exact regardless of shell aliasing, flag order, or how `@name`/`-w`
/// selected the worktree. It stays correct whether this run itself carried
/// `--skip`.
fn next_command_hint(args: &LsArgs, selector: Option<&str>, next_skip: usize) -> String {
    let mut parts = vec!["mt".to_owned()];
    parts.extend(selector.map(str::to_owned));
    parts.push("ls".to_owned());
    if let Some(filter) = &args.filter {
        parts.push(shell_quote(filter));
    }
    if args.flags.json {
        parts.push("--json".to_owned());
    } else if !matches!(args.flags.format, OutputFormat::Table) {
        parts.push("--format".to_owned());
        parts.push(format_name(args));
    }
    // `--limit` is always `Some` here: `Truncation` only fires when it was.
    if let Some(limit) = args.flags.limit {
        parts.push("-n".to_owned());
        parts.push(limit.to_string());
    }
    for sort in &args.flags.sort {
        parts.push("--sort".to_owned());
        parts.push(shell_quote(sort));
    }
    if let Some(columns) = &args.flags.columns {
        parts.push("--columns".to_owned());
        parts.push(shell_quote(columns));
    }
    parts.push("--skip".to_owned());
    parts.push(next_skip.to_string());
    parts.join(" ")
}

/// The resolved listing one `mt ls` run prints. It holds the selected tasks and
/// the readiness and attribution the selection ran under. It also holds the
/// config the render reads (view columns folded in) and the environment a
/// column's conditional visibility evaluates against. The stem hashes of every
/// loaded task come along too, with what `--limit` cut (`None` when the listing
/// is complete). The last two fields count the tasks the project holds before
/// any filter and the task files that failed to load.
pub(crate) struct Listing {
    pub tasks: Vec<Task>,
    pub readiness: Readiness,
    pub applied: Applied,
    pub config: Config,
    pub env: ConditionEnv,
    pub hashes: StemHashes,
    pub root: PathBuf,
    pub hyperlinks: bool,
    pub truncated: Option<Truncation>,
    pub project_total: usize,
    pub broken: usize,
}

impl Listing {
    /// What a renderer reads, borrowed from this listing so the
    /// one-shot render and the interactive loop cannot resolve columns
    /// against different facts.
    pub(crate) fn render_ctx(&self) -> RenderCtx<'_> {
        RenderCtx {
            config: &self.config,
            readiness: &self.readiness,
            env: &self.env,
            hashes: &self.hashes,
            root: &self.root,
            hyperlinks: self.hyperlinks,
            project: None,
        }
    }
}

/// Resolve the effective bundle ([`crate::cmd::ls::rules::resolve`]), apply it,
/// select and sort the tasks, and truncate. Consumes `project.outcome.tasks`.
/// The code computes readiness over the full set, before the filter narrows it,
/// so a terminal dependency hidden by the effective filter still counts as
/// satisfied. The filter, the sort, and the rendered column all share it.
///
/// `--skip` drops rows next, and then `--limit` cuts what remains. Both run
/// after the sort, so together they compose with `--sort` and a view's own sort
/// chain rather than racing them. The code takes the match count before either
/// applies, which is what makes the reported `total` the number a bigger
/// `--limit` (or a `--skip` of `0`) would show. `shown` and `next_skip` come
/// off what actually printed, so paging past the end reports a complete listing
/// rather than a next page with nothing on it. Both the one-shot render and the
/// interactive loop build on this. Their lists match exactly. The stem hashes
/// cover every loaded task, not only the rows kept.
///
/// # Errors
/// Returns an error if the resolved filter or sort spec is invalid.
pub(crate) fn resolve_and_select(args: &LsArgs, project: util::Project) -> Result<Listing> {
    let env = rules::build_env(&project, &format_name(args));
    let (bundle, applied) = rules::resolve(&project, args, &env)?;
    let mut config = project.config.clone();
    if !bundle.columns.is_empty() {
        config.ls.columns_order = bundle.columns.clone();
    }
    let readiness = Readiness::compute(&project.outcome.tasks, &project.config);
    let project_total = project.outcome.tasks.len();
    let broken = project.outcome.errors.len();
    let (root, hyperlinks) = (project.root.clone(), project.hyperlinks);
    let hashes = util::stem_hashes(&project.outcome.tasks, &project.config);
    // The command line's filter is a usage error when it fails; a view's or
    // a rule's stays as the config reports it.
    let typed = |err| match &args.filter {
        Some(_) => crate::diag::filter(err, Some(&bundle.filter)),
        None => Diag::from(err),
    };
    let filter = Filter::parse(&bundle.filter).map_err(typed)?;
    let tasks = select(
        project.outcome.tasks,
        Some(&filter),
        &project.config,
        &readiness,
    );
    let mut tasks = tasks.map_err(typed)?;
    sort_tasks(&mut tasks, &bundle.sort, &project.config, &readiness)?;
    let total = tasks.len();
    let skip = args.flags.skip.unwrap_or(0);
    if skip > 0 {
        tasks.drain(..skip.min(tasks.len()));
    }
    let truncated = Truncation::new(args.flags.limit, skip, total);
    if let Some(limit) = args.flags.limit {
        tasks.truncate(limit);
    }
    Ok(Listing {
        tasks,
        readiness,
        applied,
        config,
        // The same environment `[[ls.rules]]` just resolved against, carried
        // through to the render so a condition means one thing per run
        // whether it picked the bundle or a column's visibility.
        env,
        hashes,
        root,
        hyperlinks,
        truncated,
        project_total,
        broken,
    })
}

/// Print the tasks matching `spec` (a filter expression or `@view`) as a table,
/// under `title`. A bare `@view` also picks up that view's sort. The flip and
/// rm hooks' `list` actions both use it.
///
/// # Errors
/// Returns an error when the filter does not parse or evaluate, or the table
/// does not render.
pub(crate) fn print_matching(
    project: &util::Project,
    readiness: &Readiness,
    spec: &str,
    title: Option<&str>,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let config = &project.config;
    let mut tasks = select(
        project.outcome.tasks.clone(),
        Some(&Filter::parse(spec)?),
        config,
        readiness,
    )?;
    sort_tasks(&mut tasks, &view_sort(project, spec), config, readiness)?;
    if let Some(title) = title {
        writeln!(out, "{title}")?;
    }
    if tasks.is_empty() {
        writeln!(out, "  (no matching tasks)")?;
        return Ok(());
    }
    let hashes = crate::util::stem_hashes(&project.outcome.tasks, config);
    let env = rules::build_env(project, "table");
    let ctx = RenderCtx {
        config,
        readiness,
        env: &env,
        hashes: &hashes,
        root: &project.root,
        hyperlinks: project.hyperlinks,
        project: None,
    };
    writeln!(out, "{}", render(&tasks, OutputFormat::Table, ctx, None)?)?;
    Ok(())
}

/// The sort chain a `list` spec inherits. A bare `@view` reference brings its
/// view's sort, and anything else takes the default order.
pub(crate) fn view_sort(project: &util::Project, spec: &str) -> Vec<String> {
    spec.strip_prefix('@')
        .and_then(|name| project.config.views.get(name))
        .map(|view| view.sort.clone())
        .unwrap_or_default()
}

/// Apply `specs` (empty means the built-in default order). The `ls` render path
/// and the flip hooks' listings both use it.
pub(crate) fn sort_tasks(
    tasks: &mut [Task],
    specs: &[String],
    config: &Config,
    readiness: &Readiness,
) -> Result<()> {
    if specs.is_empty() {
        // default_order_with honours config.ls.default_sort when set, then
        // falls back to the built-in chain.
        default_order_with(tasks, config, readiness);
        return Ok(());
    }
    for spec in specs {
        check_sort_spec(spec, config)?;
    }
    sort_by_specs(tasks, specs, config, readiness).map_err(|msg| Diag::verbatim(Kind::Usage, msg))
}

/// `spec` (`field`, `field:asc` or `field:desc`) as a usage error that reports
/// the part that is wrong, with the nearest field for a misspelled one.
fn check_sort_spec(spec: &str, config: &Config) -> std::result::Result<(), Diag> {
    let (field, direction) = spec
        .split_once(':')
        .map_or((spec, None), |(field, direction)| (field, Some(direction)));
    if let Some(problem) = mindtape::sort::no_order(field) {
        return Err(Diag::verbatim(Kind::Usage, problem));
    }
    if !mindtape::sort::is_sort_field_with(field, config) {
        let hint = mindtape::sort::removed_sort_replacement(field, config)
            .map(|replacement| format!("use {replacement} instead"))
            .or_else(|| mindtape::sort::sort_leaf_hint(field, config))
            .or_else(|| mindtape::sort::declared_type_hint(field, config));
        if let Some(hint) = hint {
            return Err(Diag::usage("unknown sort field")
                .value(field)
                .hint(Hint::library(&hint)));
        }
        if let Some(hint) = mindtape::sort::undeclared_root_hint(field, config) {
            return Err(Diag::usage("undeclared x-field")
                .value(field)
                .hint(Hint::library(&hint)));
        }
        let diag = Diag::usage("unknown sort field").value(field);
        let known = mindtape::sort::sort_fields_with(&config.tasks.collectors);
        let known: Vec<&str> = known.iter().map(String::as_str).collect();
        return Err(diag.did_you_mean_or(
            field,
            &known,
            Hint::new("sort by a task field such as derived.priority or due"),
        ));
    }
    match direction {
        None | Some("asc" | "desc") => Ok(()),
        Some(other) => Err(Diag::usage("unknown sort direction")
            .value(other)
            .hint(Hint::new("use asc or desc"))),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_derived.rs"]
mod tests_derived;
