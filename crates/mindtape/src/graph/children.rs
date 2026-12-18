//! A task's children are the tasks whose hierarchy-role edge points at it (the
//! default `parent` kind).
//!
//! One definition of the edge feeds three readers, so they never disagree about
//! who a parent's children are. The readers are the derived `children`/`progress`
//! fields ([`crate::graph::dep_rank::annotate`]), the `mt flip` refusal to close
//! a parent over unfinished children, and the `mt check` warning about one
//! already closed. "Unfinished" is non-terminal, the same line
//! [`crate::graph::ready`] draws for a blocker. A cancelled child counts as
//! finished, since nothing remains to wait for.
//!
//! A hierarchy-role target outside the loaded set is not an edge, and a child
//! listing the same parent twice counts once. A project whose link kinds
//! don't bind a hierarchy role never counts or guards children.

use std::collections::HashMap;
use std::path::Path;

use crate::config::Config;
use crate::graph::DepIndex;
use crate::graph::ready::{Blocker, list_targets};
use crate::link::{LinkRole, LinksConfig};
use crate::model::Task;
use crate::validate::Violation;
use crate::validate::severity::Severity;

/// The configured kind holding the hierarchy role, when there is one. Only a
/// kind targeting local tasks can hold it, as config validation also requires.
fn hierarchy_kind(links: &LinksConfig) -> Option<&str> {
    links
        .kinds
        .iter()
        .find(|kind| kind.role == Some(LinkRole::Hierarchy) && kind.validate.targets_tasks())
        .map(|kind| kind.name.as_str())
}

/// Every loaded parent's children, keyed by the parent's [`Task::file`], each
/// list in `tasks` order and free of duplicates.
pub(crate) fn children_by_parent<'a>(
    tasks: &'a [Task],
    links: &LinksConfig,
) -> HashMap<&'a Path, Vec<&'a Task>> {
    let mut out: HashMap<&'a Path, Vec<&'a Task>> = HashMap::new();
    let Some(kind) = hierarchy_kind(links) else {
        return out;
    };
    let index = DepIndex::build(tasks);
    for task in tasks {
        for target in task.link_targets(kind) {
            let Some(parent) = index.resolve(task, target) else {
                continue;
            };
            let children = out.entry(parent.file.as_path()).or_default();
            if !children.iter().any(|seen| seen.file == task.file) {
                children.push(task);
            }
        }
    }
    out
}

/// `children` as the unfinished ones, named the way a blocker is, with the
/// hierarchy kind as `kind`, in the order given.
pub(crate) fn unfinished(children: &[&Task], terminal: &[String], kind: &str) -> Vec<Blocker> {
    children
        .iter()
        .filter(|child| !child.is_terminal(terminal))
        .map(|child| Blocker {
            stem: child.id.clone(),
            status: child.status.as_ref().map(|status| status.name.clone()),
            kind: kind.to_owned(),
        })
        .collect()
}

/// A parent's non-terminal children within `tasks`, what a flip closing it
/// would leave behind. Empty when no kind holds the hierarchy role.
#[must_use]
pub fn unfinished_children(tasks: &[Task], parent: &Task, config: &Config) -> Vec<Blocker> {
    let links = &config.tasks.links;
    let Some(kind) = hierarchy_kind(links) else {
        return Vec::new();
    };
    let terminal = config.tasks.status.terminal();
    children_by_parent(tasks, links)
        .get(parent.file.as_path())
        .map_or_else(Vec::new, |children| unfinished(children, &terminal, kind))
}

/// The reason a move into `status` fails while `children` stay unfinished:
/// `` `done` requires finished children; unfinished: a (wip) ``, shared by the
/// `mt flip` refusal and the `mt check` warning.
#[must_use]
pub fn children_violation(status: &str, children: &[Blocker]) -> String {
    format!(
        "`{status}` requires finished children; unfinished: {}",
        list_targets(children)
    )
}

/// Warn about a parent sitting in a status that requires finished children
/// ([`crate::config::Legend::requires_finished_children`]) while one stays
/// unfinished. A warning, like the blocked one beside it: `mt flip --force`
/// lands exactly this state on purpose, and reopening a child puts its closed
/// parent here without either file changing.
pub(crate) fn check(tasks: &[Task], config: &Config, out: &mut Vec<Violation>) {
    let links = &config.tasks.links;
    let Some(kind) = hierarchy_kind(links) else {
        return;
    };
    let legend = &config.tasks.status;
    let by_parent = children_by_parent(tasks, links);
    let terminal = legend.terminal();
    for task in tasks {
        let Some(status) = task.status.as_ref() else {
            continue;
        };
        if !legend.requires_finished_children(&status.name) {
            continue;
        }
        let Some(children) = by_parent.get(task.file.as_path()) else {
            continue;
        };
        let open = unfinished(children, &terminal, kind);
        if !open.is_empty() {
            let mut breach =
                crate::validate::violation(task, "status", children_violation(&status.name, &open));
            breach.severity = Severity::Warn;
            out.push(breach);
        }
    }
}

#[cfg(test)]
#[path = "children_tests.rs"]
mod tests;
