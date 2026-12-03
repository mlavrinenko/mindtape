//! Resolving one `extends` entry to its validated pack tables. A path resolves
//! against the extending layer's directory: to a file, to a directory pack
//! holding `pack.toml` ([`resolve_dir_pack`]), or to a chunk folder, which
//! holds one pack per `*.toml` file ([`resolve_chunk_dir`]). Any other entry
//! resolves as `<source>:<pack>` against the embedded registry or, through
//! [`crate::config::pack_cache`], a declared source's cached tree. The shape
//! check then refuses the keys a pack may not declare.
//! [`crate::config::packs`] folds what this returns.

use std::path::{Path, PathBuf};

use crate::config::ConfigError;
use crate::config::pack_cache::{VerifiedTrees, resolve_cached};
use crate::config::pack_registry::{EMBEDDED_SOURCE, PACK_FILE, PackOrigin};
use crate::config::pack_sources::PackSources;
use crate::config::packs_toml::get_path;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// What a `<source>:<pack>` entry of one layer resolves against.
pub(super) struct PackScope<'a> {
    /// The packs of the [`EMBEDDED_SOURCE`] source.
    pub(super) registry: &'a [(&'a str, &'a str)],
    /// The project's declared sources and lock.
    pub(super) sources: &'a PackSources,
    /// Whether the layer is the project's own, the one layer that may use a
    /// declared source.
    pub(super) project: bool,
    /// The directory that caches the declared sources, or `None` when the
    /// project hasn't installed a source.
    pub(super) cache: Option<&'a Path>,
    /// The cached trees this config load has already hashed.
    pub(super) verified: &'a VerifiedTrees,
}

/// Hold one resolved pack: its provenance and validated table.
pub(super) struct ResolvedPack {
    pub(super) origin: PackOrigin,
    pub(super) table: toml::Table,
    /// The pack's source text, for the line of each rule's header.
    pub(super) text: String,
}

/// What one `extends` entry resolves to: its packs, and the folder when it is
/// a chunk folder.
pub(super) struct ResolvedEntry {
    /// The entry's packs, in fold order: one for a file, a `pack.toml` folder
    /// or a named pack, and one per `*.toml` file for a chunk folder.
    pub(super) packs: Vec<ResolvedPack>,
    /// The folder a chunk entry names, which is a directory without
    /// `pack.toml` that holds at least one `*.toml` file. `None` for every
    /// other entry.
    pub(super) chunk_dir: Option<PathBuf>,
}

/// A path entry has a path separator somewhere in it. Any other entry is a
/// `<source>:<pack>` name, so `"tasks.toml"` with no separator is an unknown
/// pack, never a missing file.
fn is_path_entry(entry: &str) -> bool {
    entry.chars().any(std::path::is_separator)
}

/// Resolve one `extends` entry to its pack tables, validating their shape.
pub(super) fn resolve_pack(
    entry: &str,
    base_dir: &Path,
    scope: &PackScope<'_>,
) -> Result<ResolvedEntry, ConfigError> {
    if is_path_entry(entry) {
        let path = canonical(&base_dir.join(entry));
        if path.is_dir() {
            let dir = path.components().collect::<PathBuf>();
            refuse_ambiguous(&dir)?;
            return resolve_dir(&dir);
        }
        let (table, text) = read_pack_file(&path, None)?;
        Ok(ResolvedEntry {
            packs: vec![ResolvedPack {
                origin: PackOrigin::Path(path),
                table,
                text,
            }],
            chunk_dir: None,
        })
    } else {
        if let Some((source, pack)) = entry.split_once(':')
            && source != EMBEDDED_SOURCE
            && scope.project
            && scope.sources.declares(source)
        {
            return resolve_cached(entry, source, pack, scope).map(single);
        }
        let text = embedded_text(entry, scope)?;
        let table: toml::Table = toml::from_str(text).map_err(|error| ConfigError::ParseIn {
            origin: format!("pack {entry}"),
            error,
        })?;
        validate_pack_shape(&table, entry)?;
        Ok(single(ResolvedPack {
            origin: PackOrigin::Embedded(entry.to_owned()),
            table,
            text: text.to_owned(),
        }))
    }
}

/// One pack as the whole entry, never a chunk folder.
fn single(pack: ResolvedPack) -> ResolvedEntry {
    ResolvedEntry {
        packs: vec![pack],
        chunk_dir: None,
    }
}

/// Resolve the directory at `dir`: its `pack.toml` when it holds one, else
/// one pack per `*.toml` chunk.
fn resolve_dir(dir: &Path) -> Result<ResolvedEntry, ConfigError> {
    if dir.join(PACK_FILE).is_file() {
        return resolve_dir_pack(dir).map(single);
    }
    resolve_chunk_dir(dir)
}

/// Resolve the chunk folder at `dir`: one [`PackOrigin::Path`] pack per
/// `*.toml` file directly in it, sorted bytewise by file name and
/// case-sensitive, so `A.toml` comes before `a.toml`. An empty folder errors
/// rather than passing silently.
fn resolve_chunk_dir(dir: &Path) -> Result<ResolvedEntry, ConfigError> {
    let empty = || {
        ConfigError::invalid(format!(
            "extends: pack directory holds no packs: {}",
            crate::config::quote(&crate::display_path(dir))
        ))
    };
    let entries = std::fs::read_dir(dir).map_err(|error| {
        ConfigError::invalid(format!(
            "extends: cannot read pack directory: {}: {error}",
            crate::config::quote(&crate::display_path(dir))
        ))
    })?;
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension() == Some(std::ffi::OsStr::new("toml")))
        .collect();
    files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    if files.is_empty() {
        return Err(empty());
    }
    let packs = files
        .into_iter()
        .map(|file| {
            let (table, text) = read_pack_file(&file, None)?;
            Ok(ResolvedPack {
                origin: PackOrigin::Path(file),
                table,
                text,
            })
        })
        .collect::<Result<_, ConfigError>>()?;
    Ok(ResolvedEntry {
        packs,
        chunk_dir: Some(dir.to_path_buf()),
    })
}

/// `path` absolute and free of `..` and symlinks, so two entries naming one
/// file name one pack, or `path` itself when the resolution fails, such as a
/// missing file.
fn canonical(path: &Path) -> PathBuf {
    crate::canonical(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Resolve the directory pack at `dir`: its `pack.toml`, validated like any
/// pack. The origin records the directory, so the fold can find its
/// `templates/`. A pack cached from a remote source resolves the same way.
///
/// # Errors
/// Returns [`ConfigError`] when `dir` doesn't hold a readable `pack.toml`, it
/// doesn't parse, or it declares a key a pack may not.
pub(super) fn resolve_dir_pack(dir: &Path) -> Result<ResolvedPack, ConfigError> {
    let (table, text) = read_pack_file(&dir.join(PACK_FILE), None)?;
    Ok(ResolvedPack {
        origin: PackOrigin::Dir(dir.to_path_buf()),
        table,
        text,
    })
}

/// Refuse a directory `dir` that sits beside a `<dir>.toml`: the entry could
/// mean either, so `mt` names both and picks neither.
pub(super) fn refuse_ambiguous(dir: &Path) -> Result<(), ConfigError> {
    let mut sibling = dir.as_os_str().to_owned();
    sibling.push(".toml");
    let sibling = PathBuf::from(sibling);
    if sibling.is_file() {
        return Err(ConfigError::invalid(format!(
            "extends: ambiguous pack: {} is a directory beside {}",
            crate::config::quote(&crate::display_path(dir)),
            crate::config::quote(&crate::display_path(&sibling))
        ))
        .with_hint("name the file with its .toml extension, or rename one of them"));
    }
    Ok(())
}

/// Read and validate the pack file at `path`, which errors name by `label`
/// when given, else by the path.
pub(super) fn read_pack_file(
    path: &Path,
    label: Option<&str>,
) -> Result<(toml::Table, String), ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        ConfigError::invalid(format!(
            "extends: pack not found: {}",
            crate::config::quote(&crate::display_path(path))
        ))
    })?;
    let table: toml::Table = toml::from_str(&text).map_err(|error| ConfigError::ParseIn {
        origin: crate::display_path(path),
        error,
    })?;
    let shown = crate::display_path(path);
    validate_pack_shape(&table, label.unwrap_or(&shown))?;
    Ok((table, text))
}

/// The text of the pack a `<source>:<pack>` entry names among the packs of
/// the [`EMBEDDED_SOURCE`] source.
fn embedded_text<'r>(entry: &str, scope: &PackScope<'r>) -> Result<&'r str, ConfigError> {
    let registry = scope.registry;
    let Some((source, pack)) = entry.split_once(':') else {
        return Err(unknown_pack_error(entry, registry));
    };
    if source != EMBEDDED_SOURCE {
        return Err(source_error(source, scope));
    }
    registry
        .iter()
        .find(|(name, _)| *name == pack)
        .map(|(_, text)| *text)
        .ok_or_else(|| unknown_pack_error(entry, registry))
}

/// Why `source`, not [`EMBEDDED_SOURCE`], resolves no pack here: the project
/// doesn't declare such a source, or this layer isn't the project's, the only
/// one
/// that may use one.
fn source_error(source: &str, scope: &PackScope<'_>) -> ConfigError {
    let quoted = crate::config::quote(source);
    if !scope.sources.declares(source) {
        let declared = scope.sources.sources.keys().filter(|_| scope.project);
        let known = std::iter::once(EMBEDDED_SOURCE).chain(declared.map(String::as_str));
        return ConfigError::invalid(
            Problem::new(format!("extends: unknown pack source: {quoted}"))
                .with(Unknown::among(source, known)),
        );
    }
    ConfigError::invalid(format!(
        "extends: only the project config may use pack source: {quoted}"
    ))
    .with_hint("move the entry into the project's .mindtape/config.toml")
}

/// A declared `source` whose tree isn't in the cache.
pub(super) fn not_installed(source: &str) -> ConfigError {
    ConfigError::invalid(format!(
        "extends: pack source not installed: {}",
        crate::config::quote(source)
    ))
    .with_hint("run `mt packs install` to fetch the locked sources")
}

fn unknown_pack_error(entry: &str, registry: &[(&str, &str)]) -> ConfigError {
    let names: Vec<String> = registry
        .iter()
        .map(|(name, _)| format!("{EMBEDDED_SOURCE}:{name}"))
        .collect();
    ConfigError::invalid(
        Problem::new(format!(
            "extends: unknown pack: {}",
            crate::config::quote(entry)
        ))
        .with(Unknown::among(entry, names.iter().map(String::as_str))),
    )
}

/// The keys a pack may not declare, as TOML paths. `extends` and `disable`
/// would make a second level of packs, and `pack-sources` a second place to
/// declare a source. `project.code` is the project's own name, and
/// `tasks.roots`, `templates.dirs` and `[typst]` name the project's own tree.
/// Every other key deep-merges like any config layer's.
const PACK_DENIED_KEYS: [&[&str]; 7] = [
    &["extends"],
    &["disable"],
    &["pack-sources"],
    &["project", "code"],
    &["tasks", "roots"],
    &["templates", "dirs"],
    &["typst"],
];

/// Refuse a pack declaring any of [`PACK_DENIED_KEYS`], naming the pack and
/// the dotted key.
fn validate_pack_shape(table: &toml::Table, pack_label: &str) -> Result<(), ConfigError> {
    match PACK_DENIED_KEYS
        .iter()
        .find(|path| get_path(table, path).is_some())
    {
        Some(path) => Err(ConfigError::invalid(format!(
            "extends: pack {} may not declare: {}",
            crate::config::quote(pack_label),
            crate::config::quote(&path.join("."))
        ))),
        None => Ok(()),
    }
}
