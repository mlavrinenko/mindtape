//! `[templates]` config: where `mt add` finds task templates.

use super::add_hooks::BUILTIN_TEMPLATE;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Where `mt add` finds task templates.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct TemplatesConfig {
    /// Directories, relative to the project root, holding `*.typ` task templates.
    pub dirs: Vec<String>,
    /// Template stem `mt add` uses when the caller gives none.
    pub default: String,
    /// How `mt check` reports a breach of the built-in template, which `mt add`
    /// uses only when no directory supplies a template. A project's own
    /// templates always report errors.
    pub fallback_severity: FallbackSeverity,
    /// Whether `mt check` also files each template with its defaults, not only
    /// with its examples. Off by default: a template may leave a goal at
    /// `neutral` so `mt add` refuses a task that helps no goal until the caller
    /// answers one.
    pub check_defaults: bool,
}

/// How severely `mt check` reports a breach of the built-in template.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum FallbackSeverity {
    /// Print the breach, and `mt check` still succeeds. The default.
    #[default]
    Warning,
    /// Print the breach and fail `mt check`.
    Error,
}

// Left opinionated rather than collapsed to empty, for the same reason as
// `TasksConfig::default`'s `roots`: widely relied on by direct `Config::default()`
// test fixtures (e.g. template resolution/listing tests), and its value already
// agrees with the embedded floor (`defaults.toml`).
impl Default for TemplatesConfig {
    fn default() -> Self {
        Self {
            dirs: vec![".mindtape/templates".to_owned()],
            default: String::new(),
            fallback_severity: FallbackSeverity::Warning,
            check_defaults: false,
        }
    }
}

impl TemplatesConfig {
    /// First directory wins. Only the embedded starter has no source path.
    #[must_use]
    pub fn files(&self, root: &Path) -> BTreeMap<String, Option<PathBuf>> {
        let mut files = BTreeMap::new();
        for dir in self.normalized_dirs() {
            let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("typ")
                    && path.is_file()
                    && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
                {
                    files.entry(stem.to_owned()).or_insert(Some(path));
                }
            }
        }
        if files.is_empty() {
            files.insert(BUILTIN_TEMPLATE.to_owned(), None);
        }
        files
    }

    /// The template directories as normalized [`PathBuf`]s, each still
    /// relative to the project root unless it is absolute. The method drops `.`
    /// components and resolves interior `..` lexically.
    #[must_use]
    pub fn normalized_dirs(&self) -> Vec<PathBuf> {
        (self.dirs.iter())
            .map(|dir| crate::config::roots::normalize_path(Path::new(dir)))
            .collect()
    }
}
