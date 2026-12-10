//! `[rm]` config: which tasks a bare `mt rm` removes.
//!
//! `rm` deletes a task file outright, and it has one behavior: a task git can
//! recover leaves a SWHID behind for its inbound edges, and one it cannot
//! leaves none. The only policy left here is the filter a bare `mt rm` sweeps.

use serde::{Deserialize, Serialize};

/// Defaults for the `rm` task-removal command.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct RmConfig {
    /// Filter selecting which tasks a bare `mt rm` (no target given) retires.
    /// Defaults to `"terminal"`, sweeping every task in a terminal status.
    /// An explicit ref or filter argument on the command line overrides it.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_filter: Option<String>,
}
