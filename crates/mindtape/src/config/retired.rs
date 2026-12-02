//! `[tasks.retired]`: retired field names for a project.
//!
//! A terminal task may still write one, and the loader drops its value. An
//! open task that writes one fails. The list rejects a core field and a name
//! `[tasks.fields]` declares.

use serde::{Deserialize, Serialize};

/// Field names a project retired: an allow-list for terminal tasks.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct RetiredConfig {
    /// Names a terminal task may still write. The list rejects a core field
    /// and a name `[tasks.fields]` declares.
    pub fields: Vec<String>,
}

impl RetiredConfig {
    /// The JSON array the prelude reads from its `mindtape-retired` `sys.inputs`
    /// entry.
    #[must_use]
    pub fn sys_input(&self) -> String {
        serde_json::to_string(&self.fields).unwrap_or_else(|_| "[]".to_owned())
    }
}
