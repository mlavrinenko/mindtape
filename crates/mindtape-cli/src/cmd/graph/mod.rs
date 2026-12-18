//! `mt graph` emits the task dependency graph as DOT or Mermaid.
//!
//! A read-only projection of the same typed source `mt ls` and `mt check`
//! read. The filter scopes which tasks become nodes, [`mindtape::edges`]
//! resolves their `links:` into the induced edge set (no re-implemented link
//! resolution), and [`crate::cmd::graph::render`] serialises it. Readiness
//! styles nodes ready/blocked/terminal.
//!
//! The command splits off edges of a kind that points outside the backlog
//! (`[[tasks.links.kinds]] validate` other than `local-task-path`) before
//! rendering. They never join the traversed task graph, even when a target
//! string happens to spell a loaded task's stem. They render as their own leaf
//! nodes instead. See [`crate::cmd::graph::render::ExternalTarget`].
//!
//! # Files
//!
//! - `render.rs`: DOT and Mermaid rendering.
//! - `json.rs`: the nodes and edges as JSON.

mod json;
pub(crate) mod render;

use crate::diag::Result;
use mindtape::link::kind_targets_tasks;
use mindtape::{Config, Filter, Readiness, Task, edges, select};

use crate::cmd::graph::render::{ExternalTarget, GraphFormat, render_dot, render_mermaid};
use crate::util;

/// Arguments for `graph`.
#[derive(Debug, clap::Args)]
pub struct GraphArgs {
    /// Which tasks to draw, as a filter expression.
    ///
    /// Without it, mt draws every task. Links to tasks the filter leaves out
    /// aren't drawn.
    pub filter: Option<String>,

    /// Output format.
    #[arg(long, value_enum, default_value_t)]
    pub format: GraphFormat,

    /// Print the nodes and typed edges as JSON, instead of drawing them.
    #[arg(long, conflicts_with = "format")]
    pub json: bool,

    /// Leave out closed tasks, such as done or cancelled ones.
    #[arg(long)]
    pub no_terminal: bool,
}

/// Run the `graph` command.
///
/// # Errors
/// Returns an error if the project does not open or the filter is invalid.
pub fn run(args: &GraphArgs) -> Result<()> {
    run_with(args, util::open_warned()?)
}

pub(crate) fn run_with(args: &GraphArgs, project: util::Project) -> Result<()> {
    println!("{}", build(args, project)?);
    Ok(())
}

/// Scope, style, and serialise the graph into its output string.
///
/// The command computes readiness over the *full* loaded set before the filter
/// narrows it. A terminal dependency hidden by the filter still counts as
/// satisfied (a leaf under `not terminal` reads ready, not blocked). The filter
/// then selects the node set, `--no-terminal` optionally prunes settled tasks,
/// and [`edges`] induces the edges among whatever nodes remain.
///
/// # Errors
/// Returns an error if the filter expression is invalid.
fn build(args: &GraphArgs, project: util::Project) -> Result<String> {
    let config = &project.config;
    let readiness = Readiness::compute(&project.outcome.tasks, config);
    let typed = |err| crate::diag::filter(err, args.filter.as_deref());
    let filter = match args.filter.as_deref() {
        Some(expr) => Some(Filter::parse(expr).map_err(typed)?),
        None => None,
    };
    let mut tasks =
        select(project.outcome.tasks, filter.as_ref(), config, &readiness).map_err(typed)?;
    if args.no_terminal {
        let terminal = config.tasks.status.terminal();
        tasks.retain(|task| !task.is_terminal(&terminal));
    }
    mindtape::default_order_with(&mut tasks, config, &readiness);
    let mut graph_edges = edges(&tasks);
    graph_edges.retain(|edge| kind_targets_tasks(edge.kind, &config.tasks.links));
    let external = external_targets(&tasks, config);
    if args.json {
        let document = json::render_json(&tasks, &graph_edges, &external, &readiness);
        return Ok(serde_json::to_string_pretty(&document)?);
    }
    let links = &config.tasks.links;
    Ok(match args.format {
        GraphFormat::Dot => render_dot(&tasks, &graph_edges, &external, &readiness, links),
        GraphFormat::Mermaid => render_mermaid(&tasks, &graph_edges, &external, &readiness, links),
    })
}

/// Every `links:` edge in `tasks` whose kind points outside the backlog, in
/// authored order per task. The command never resolves these against the task
/// set, and carries the target through verbatim for the renderer to show as a
/// leaf.
fn external_targets<'a>(tasks: &'a [Task], config: &Config) -> Vec<ExternalTarget<'a>> {
    let mut out = Vec::new();
    for task in tasks {
        for link in &task.links {
            if !kind_targets_tasks(&link.kind, &config.tasks.links) {
                out.push(ExternalTarget {
                    from: task,
                    kind: &link.kind,
                    target: &link.task,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
