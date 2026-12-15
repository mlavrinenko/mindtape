//! The loaded task set a filter's `tasks` array ranges over.
//!
//! The set is the whole loaded backlog, never a listing's narrowed rows.
//! [`crate::graph::ready::Readiness::compute`] fixes the set before any filter
//! runs, and carries a [`LoadedSet`] alongside its dependency classification.
//!
//! Where no set exists ([`crate::graph::ready::Readiness::empty`]: `required`,
//! a gate, or a single-file eval), a query that reads `tasks` fails. An empty
//! answer could pass a cap it never measured.

use std::sync::Arc;

use crate::model::Task;

/// The loaded set a set-wide query ranges over. Cloning shares the snapshot,
/// so a clone of the owning [`crate::graph::ready::Readiness`] never rebuilds
/// the array.
#[derive(Debug, Clone, Default)]
pub(crate) struct LoadedSet {
    /// `None` when there is no set context at all, as distinct from an empty
    /// loaded set.
    tasks: Option<Arc<[Task]>>,
}

impl LoadedSet {
    /// A snapshot of `tasks` to count over.
    pub(crate) fn new(tasks: &[Task]) -> Self {
        Self {
            tasks: Some(tasks.into()),
        }
    }

    /// The loaded tasks. `None` with no set context.
    pub(crate) fn tasks(&self) -> Option<&[Task]> {
        self.tasks.as_deref()
    }

    /// The loaded tasks as the shared snapshot, for a caller that caches a
    /// value derived from it. Clones share the same allocation.
    pub(crate) fn shared(&self) -> Option<Arc<[Task]>> {
        self.tasks.clone()
    }
}

#[cfg(test)]
#[path = "aggregate_tests.rs"]
mod tests;
