//! The packs compiled into the binary and the types that say where a rule
//! came from: [`EMBEDDED_PACKS`] under the one source known without a
//! declaration, [`EMBEDDED_SOURCE`], and the origin types `mt config show
//! --origin` prints. [`pack_tags`] reads the tags those packs test for.
//! [`crate::config::pack_resolve`] looks a `<source>:<pack>` entry up here.
//! [`crate::config::packs`] folds what it returns.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::config::layers::LayerSource;
use crate::filter::Filter;

/// The source of the packs compiled into the binary. An `extends` entry
/// `mindtape:<pack>` references one. It is the one source known without a
/// declaration.
pub(crate) const EMBEDDED_SOURCE: &str = "mindtape";

/// The file that holds a directory pack's table.
pub(crate) const PACK_FILE: &str = "pack.toml";

/// Packs compiled into the binary, `(pack, TOML text)`, each under
/// [`EMBEDDED_SOURCE`]. A new pack is a `crates/mindtape/src/packs/<pack>.toml`
/// file plus a one-line entry here.
pub(crate) const EMBEDDED_PACKS: &[(&str, &str)] = &[
    ("tasks", include_str!("../packs/tasks.toml")),
    ("wip-caps", include_str!("../packs/wip-caps.toml")),
    ("budget", include_str!("../packs/budget.toml")),
    ("tweaks", include_str!("../packs/tweaks.toml")),
    ("dates", include_str!("../packs/dates.toml")),
    ("commits", include_str!("../packs/commits.toml")),
    ("dogfood", include_str!("../packs/dogfood.toml")),
    ("flow", include_str!("../packs/flow.toml")),
    ("ice", include_str!("../packs/ice.toml")),
    ("rice", include_str!("../packs/rice.toml")),
    ("wsjf", include_str!("../packs/wsjf.toml")),
    ("eisenhower", include_str!("../packs/eisenhower.toml")),
    ("moscow", include_str!("../packs/moscow.toml")),
    ("links", include_str!("../packs/links.toml")),
];

/// One tag a built-in pack reads from `tags`, and the pack that reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackTag {
    /// The tag's spelling.
    pub tag: String,
    /// The pack's `<source>:<pack>` name.
    pub pack: String,
}

/// Every tag a built-in pack's `when` or `assert` reads from `tags`, with the
/// pack that reads it, sorted by tag then pack.
///
/// The walk parses each expression with the filter parser. A tag a pack
/// spells any other way, or one a project's own pack reads, is not a fact
/// here. `/require-a-task-shape/` renders the names, and
/// `www/utils/pack-tag-notes.typ` the meanings.
#[must_use]
pub fn pack_tags() -> Vec<PackTag> {
    let mut found: BTreeSet<(String, String)> = BTreeSet::new();
    for &(pack, text) in EMBEDDED_PACKS {
        collect_pack_tags_in(pack, text, &mut found);
    }
    found
        .into_iter()
        .map(|(tag, pack)| PackTag { tag, pack })
        .collect()
}

/// Add every tag `text`'s `when` or `assert` strings read from `tags` to
/// `found`, under `mindtape:<pack>`. A pack that doesn't parse stops here,
/// because the config load refuses it before any rule runs.
fn collect_pack_tags_in(pack: &str, text: &str, found: &mut BTreeSet<(String, String)>) {
    let Ok(table) = text.parse::<toml::Table>() else {
        return;
    };
    let name = format!("{EMBEDDED_SOURCE}:{pack}");
    collect_pack_tags(&toml::Value::Table(table), &name, found);
}

/// Add every tag `value`'s `when` or `assert` strings read from `tags` to
/// `found`, under `pack`.
fn collect_pack_tags(value: &toml::Value, pack: &str, found: &mut BTreeSet<(String, String)>) {
    match value {
        toml::Value::Table(table) => {
            for (key, child) in table {
                if matches!(key.as_str(), "when" | "assert")
                    && let Some(expr) = child.as_str()
                    && let Ok(filter) = Filter::parse(expr)
                {
                    for tag in filter.tag_reads() {
                        found.insert((tag, pack.to_owned()));
                    }
                }
                collect_pack_tags(child, pack, found);
            }
        }
        toml::Value::Array(items) => {
            for item in items {
                collect_pack_tags(item, pack, found);
            }
        }
        _ => {}
    }
}

/// Where one resolved pack came from, for `mt config show --origin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackOrigin {
    /// A `mindtape:<pack>` entry resolved against [`EMBEDDED_PACKS`], held as
    /// the whole `<source>:<pack>` name.
    Embedded(String),
    /// A path pack that references a TOML file, resolved to an absolute path
    /// (or the path as given, when the base could not become absolute).
    Path(PathBuf),
    /// A directory pack, held as the directory: its `pack.toml` is the pack,
    /// and its `templates/` joins `templates.dirs`.
    Dir(PathBuf),
    /// A `<source>:<pack>` entry resolved against a declared source's tree in
    /// the cache: `<pack>.toml` at the tree's top, or `<pack>/pack.toml`.
    Cached {
        /// The whole `<source>:<pack>` name.
        name: String,
        /// The source's tree, `<cache>/<sha256>/`, which every file the pack
        /// names stays inside.
        tree: PathBuf,
        /// The pack's directory, when it is a directory pack.
        dir: Option<PathBuf>,
    },
}

impl PackOrigin {
    /// The name an error reports for the pack: its `<source>:<pack>` name, or
    /// its resolved path.
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Embedded(name) | Self::Cached { name, .. } => name.clone(),
            Self::Path(path) | Self::Dir(path) => crate::display_path(path),
        }
    }

    /// The directory the pack's own files resolve from: a directory pack's
    /// directory, or the one holding a pack file. A built-in pack has none.
    pub(crate) fn root(&self) -> Option<&Path> {
        match self {
            Self::Dir(dir) => Some(dir),
            Self::Path(file) => file.parent(),
            Self::Cached { tree, dir, .. } => Some(dir.as_deref().unwrap_or(tree)),
            Self::Embedded(_) => None,
        }
    }

    /// The pack's directory, when it is a directory pack.
    pub(crate) fn dir(&self) -> Option<&Path> {
        match self {
            Self::Dir(dir) => Some(dir),
            Self::Cached { dir, .. } => dir.as_deref(),
            Self::Embedded(_) | Self::Path(_) => None,
        }
    }

    /// The directory every file the pack names must stay inside: a cached
    /// pack's source tree, which came from the network. A local pack may
    /// reference any file, as the project itself may.
    pub(crate) fn bound(&self) -> Option<&Path> {
        match self {
            Self::Cached { tree, .. } => Some(tree),
            Self::Embedded(_) | Self::Path(_) | Self::Dir(_) => None,
        }
    }
}

/// Where one entry in a merged rule array came from: a layer file directly,
/// or a pack that layer's `extends` pulled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleOrigin {
    /// Declared directly in this config layer.
    Layer(LayerSource),
    /// Pulled in through `extends`.
    Pack(PackOrigin),
}

impl fmt::Display for RuleOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pack(pack) => formatter.write_str(&pack.label()),
            Self::Layer(LayerSource::Embedded) => formatter.write_str("built-in"),
            Self::Layer(
                LayerSource::Xdg(path) | LayerSource::Dir(path) | LayerSource::Project(path),
            ) => formatter.write_str(&crate::display_path(path)),
        }
    }
}

/// One rule's provenance in a merged array: its report-style label
/// (`tasks.rules.<name>` or `tasks.rules[<index>]`, matching
/// [`crate::rules::RuleSpec::label`]'s own convention) and where it
/// came from. Backs `mt config show --origin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleOriginEntry {
    /// Such as `tasks.rules.start-title-with-verb` or `tasks.body.headers.rules[2]`.
    pub label: String,
    /// The pack or layer this entry's current content came from.
    pub origin: RuleOrigin,
    /// The one-based line of the entry's `[[…]]` table header in that source,
    /// or `None` when the source writes the array inline.
    pub line: Option<usize>,
}

#[cfg(test)]
#[path = "pack_registry_tests.rs"]
mod tests;
