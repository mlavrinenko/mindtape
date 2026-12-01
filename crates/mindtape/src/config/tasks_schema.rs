//! `[tasks.schema]`: how `mt` reads a record type that doesn't write
//! `additionalProperties`.
//!
//! A field's `type` that writes `additionalProperties` carries its own answer.
//! This section answers for the records that don't, and `false` closes them.

use serde::{Deserialize, Serialize};

/// How `mt` reads a record type that doesn't write `additionalProperties`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct SchemaConfig {
    /// Whether a record type that doesn't write `additionalProperties` accepts
    /// a key it doesn't declare. `false` unless the project opens it.
    pub additional_properties: bool,
}
