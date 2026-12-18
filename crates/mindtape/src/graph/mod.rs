//! Transitive dependency ordering over the task graph: topological sort with
//! cycle detection.
//!
//! Nodes are tasks keyed by [`Task::file`]. Edges are the configured blocking
//! link kinds (the default pack flags `depends-on`) that resolve to a loaded
//! task. This is the graph substrate that the one-hop
//! readiness query ([`crate::graph::ready`]) and the transitive [`toposort`]
//! both build on. Both resolve edges through the shared [`DepIndex`], and they
//! differ only in what they ask of it. Readiness checks a single hop against the
//! terminal set, and toposort walks the whole graph. A blocking target
//! outside the loaded set (dangling, or escaping the root) is not an edge. It
//! cannot join a cycle and does not constrain the order.
//!
//! # Files
//!
//! - `children.rs`: a task's children, the tasks whose hierarchy-role edge names it.
//! - `dep_rank.rs`: graph-derived per-task ranks, `topo`, `blocks` and `children_done`.
//! - `ready.rs`: dependency readiness, a one-hop status-only classification.

pub mod children;
pub(crate) mod dep_rank;
pub mod ready;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use crate::link::{LinksConfig, blocking_kinds};
use crate::model::{Task, resolve_link_path};

/// Index of a task set by file path, resolving raw blocking links to the
/// loaded task they name. The shared substrate of the task graph: readiness and
/// topological ordering walk edges through it rather than each re-deriving link
/// resolution.
pub(crate) struct DepIndex<'a> {
    by_path: HashMap<&'a Path, &'a Task>,
}

impl<'a> DepIndex<'a> {
    /// Index `tasks` by their file path.
    pub(crate) fn build(tasks: &'a [Task]) -> Self {
        Self {
            by_path: tasks
                .iter()
                .map(|task| (task.file.as_path(), task))
                .collect(),
        }
    }

    /// The loaded task that `target` (a raw link written on `from`) resolves to.
    /// `None` when the link escapes the project root or points outside the
    /// loaded set.
    pub(crate) fn resolve(&self, from: &Task, target: &str) -> Option<&'a Task> {
        resolve_link_path(&from.file, target)
            .and_then(|path| self.by_path.get(path.as_path()).copied())
    }
}

/// The loaded task, if any, that `from`'s `kind` edge resolves to (forward
/// direction), such as a recurrence-role edge's predecessor.
#[must_use]
pub fn resolve_edge<'a>(tasks: &'a [Task], from: &Task, kind: &str) -> Option<&'a Task> {
    let index = DepIndex::build(tasks);
    from.link_targets(kind)
        .find_map(|target| index.resolve(from, target))
}

/// The loaded task, if any, whose `kind` edge resolves to `target`, the reverse
/// direction of [`resolve_edge`]. `mt recur`'s double-spawn guard uses this. A
/// spawned successor's recurrence-role edge points at its predecessor. The guard
/// then finds the predecessor's successor by searching for the referrer.
#[must_use]
pub fn find_referrer<'a>(tasks: &'a [Task], target: &Task, kind: &str) -> Option<&'a Task> {
    let index = DepIndex::build(tasks);
    tasks.iter().find(|candidate| {
        candidate.link_targets(kind).any(|link_target| {
            index
                .resolve(candidate, link_target)
                .is_some_and(|resolved| resolved.file == target.file)
        })
    })
}

/// A resolved typed edge between two loaded tasks: the source, the target it
/// resolves to, and the edge's kind and note. Built by [`edges`].
#[derive(Debug, Clone, Copy)]
pub struct Edge<'a> {
    /// The linking task (edge tail).
    pub from: &'a Task,
    /// The task the link resolves to (edge head).
    pub to: &'a Task,
    /// The edge kind, such as a default kind or a project-declared one.
    pub kind: &'a str,
    /// The edge's free-form note, if any.
    pub note: Option<&'a str>,
}

/// Every `links:` edge in `tasks` that resolves to another loaded task, in
/// authored order per source. A target outside the set (dangling, escaping the
/// set, or filtered out) is not an edge. That is the same resolution
/// [`toposort`] and [`crate::graph::ready`] use. A graph view then never
/// re-implements link resolution. Pass a filtered slice to project the induced
/// subgraph: edges to tasks outside it vanish.
#[must_use]
pub fn edges<'a>(tasks: &'a [Task]) -> Vec<Edge<'a>> {
    let index = DepIndex::build(tasks);
    let mut out = Vec::new();
    for task in tasks {
        for link in &task.links {
            if let Some(to) = index.resolve(task, &link.task) {
                out.push(Edge {
                    from: task,
                    to,
                    kind: &link.kind,
                    note: link.note.as_deref(),
                });
            }
        }
    }
    out
}

/// A dependency cycle, holding the tasks on a loop by id, in the order the walk
/// entered them. The loop closes from the last member back to the first.
/// [`Display`](fmt::Display) renders it as `a → b → c → a`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// Ids of the tasks forming the loop, in traversal order.
    pub members: Vec<String>,
}

impl fmt::Display for Cycle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut members = self.members.iter();
        let Some(first) = members.next() else {
            return Ok(());
        };
        write!(f, "{first}")?;
        for member in members {
            write!(f, " \u{2192} {member}")?;
        }
        write!(f, " \u{2192} {first}")
    }
}

/// Topologically order `tasks` so each appears after every task it depends on.
///
/// In-set edges of the default blocking kinds ([`blocking_kinds`] over
/// [`LinksConfig::default`], which the `mindtape:links` pack sets to
/// `depends-on`) define the edges, and the sort ignores a target outside the
/// loaded set (see [`DepIndex::resolve`]). The order is
/// deterministic: independent tasks keep their input order, which the loader
/// sorts by id.
///
/// # Errors
/// Returns a [`Cycle`] when the dependency graph contains a loop.
pub fn toposort(tasks: &[Task]) -> Result<Vec<&Task>, Cycle> {
    toposort_with(tasks, &LinksConfig::default())
}

/// [`toposort`] over the blocking kinds `links` configures.
pub(crate) fn toposort_with<'a>(
    tasks: &'a [Task],
    links: &LinksConfig,
) -> Result<Vec<&'a Task>, Cycle> {
    let kinds = blocking_kinds(links);
    toposort_kinds(tasks, &kinds)
}

/// Topologically order `tasks` over edges of one `kind` only, such as an
/// acyclic kind's cycle check. Otherwise identical to [`toposort`].
///
/// # Errors
/// Returns a [`Cycle`] when that kind's edges contain a loop.
pub fn toposort_kind<'a>(tasks: &'a [Task], kind: &str) -> Result<Vec<&'a Task>, Cycle> {
    toposort_kinds(tasks, &[kind])
}

/// Topologically order `tasks` over edges of every kind in `kinds`.
fn toposort_kinds<'a>(tasks: &'a [Task], kinds: &[&str]) -> Result<Vec<&'a Task>, Cycle> {
    let index = DepIndex::build(tasks);
    let mut walk = Walk::new(tasks.len());
    for task in tasks {
        if !walk.seen(task) {
            walk.visit(task, &index, kinds)?;
        }
    }
    Ok(walk.order)
}

/// Per-node depth-first state: a node on the current path (a cycle if re-entered) or one
/// fully emitted into the order.
enum Mark {
    OnPath,
    Done,
}

/// Depth-first post-order walk accumulating the topological `order` and the
/// active `path` reconstructs a cycle.
struct Walk<'a> {
    mark: HashMap<&'a Path, Mark>,
    path: Vec<&'a Task>,
    order: Vec<&'a Task>,
}

impl<'a> Walk<'a> {
    fn new(len: usize) -> Self {
        Self {
            mark: HashMap::with_capacity(len),
            path: Vec::new(),
            order: Vec::with_capacity(len),
        }
    }

    fn seen(&self, task: &Task) -> bool {
        self.mark.contains_key(task.file.as_path())
    }

    /// Visit `task`, recursing into its resolved edges of every kind in
    /// `kinds` first so it lands in `order` after them all. Errors with the
    /// loop when an edge target is already on the active path.
    fn visit(&mut self, task: &'a Task, index: &DepIndex<'a>, kinds: &[&str]) -> Result<(), Cycle> {
        self.mark.insert(task.file.as_path(), Mark::OnPath);
        self.path.push(task);
        for kind in kinds {
            for target in task.link_targets(kind) {
                let Some(dep) = index.resolve(task, target) else {
                    continue;
                };
                match self.mark.get(dep.file.as_path()) {
                    Some(Mark::Done) => {}
                    Some(Mark::OnPath) => return Err(self.cycle_to(dep)),
                    None => self.visit(dep, index, kinds)?,
                }
            }
        }
        self.path.pop();
        self.mark.insert(task.file.as_path(), Mark::Done);
        self.order.push(task);
        Ok(())
    }

    /// Reconstruct the cycle from the active path: the segment from the
    /// re-entered node `dep` to the current tip.
    fn cycle_to(&self, dep: &Task) -> Cycle {
        let start = self
            .path
            .iter()
            .position(|task| task.file == dep.file)
            .unwrap_or(0);
        Cycle {
            members: self
                .path
                .iter()
                .skip(start)
                .map(|task| task.id.clone())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;
