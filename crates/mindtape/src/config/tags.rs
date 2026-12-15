//! `[tasks.tags]`: the optional tag allow-list.

use serde::{Deserialize, Serialize};

/// Optional tag allow-list.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct TagsConfig {
    /// Allowed tag names. Empty accepts any tag. The loader derives folder tags
    /// again on every load, and a moved file then gets its new folder's tags.
    /// An entry `@dicts.<name>` stands for every entry of `[dicts.<name>]`.
    // `expand_dict_refs` expands the `@dicts.<name>` entries at config load.
    pub allowed: Vec<String>,
    /// A filter that selects the tasks held to `allowed`. Absent means
    /// `not terminal`, and a closed task then keeps a tag dropped from the list.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values_when: Option<String>,
}
