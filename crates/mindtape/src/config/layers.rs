//! Multi-file config layer discovery and merge: the assembly around
//! [`crate::config::parse_config`]'s embedded-floor-plus-one-string core.
//!
//! Precedence, lowest to highest:
//! 1. The compiled-in embedded floor (`config/mod.rs`'s `EMBEDDED_DEFAULTS`).
//! 2. XDG global defaults: `<config home>/mindtape/defaults.toml`, with the
//!    config home resolved by [`crate::loader::app_dirs::config_home`].
//! 3. Every `.mindtape/defaults.toml` found walking up from the project root,
//!    farthest ancestor first. The nearest one wins.
//! 4. The project's own `<root>/.mindtape/config.toml`.
//!
//! I/O (locating and reading files, [`discover_layers`]) stays separate from the
//! fold. [`crate::config::packs::merge_layers_with_packs`] takes the discovered
//! [`Layer`]s and does the rest, so the merge order is testable without touching
//! a filesystem (see that module's own tests). Every field wholesale-replaces a
//! later layer's over an earlier one's. The exception is `[[tasks.rules]]`, its
//! two body-rule siblings and `[[commits.rules]]`, which append across layers
//! (and across a layer's own `extends` packs) instead. That exception belongs
//! entirely to that module, not to this one.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::collect::CollectorOrigins;
use crate::config::locate::{Provenance, Sources};
use crate::config::pack_registry::RuleOriginEntry;
use crate::config::packs::merge_layers_with_packs;
use crate::config::{Config, ConfigError, EMBEDDED_DEFAULTS, config_path};
use crate::framework::merge_builtin_frameworks;

/// One config text layer plus where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// Where this layer's text came from (or [`LayerSource::Embedded`]).
    pub source: LayerSource,
    /// Raw TOML text, not yet parsed.
    pub text: String,
}

/// Provenance for one merged-in config layer. Backs `mt config show --origin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerSource {
    /// The compiled-in default floor.
    Embedded,
    /// `<config home>/mindtape/defaults.toml`.
    Xdg(PathBuf),
    /// One ancestor's `.mindtape/defaults.toml`, found walking up from root.
    Dir(PathBuf),
    /// The project's own `.mindtape/config.toml`.
    Project(PathBuf),
}

/// Locate every config layer that applies to `root`, in precedence order
/// (lowest first). Reads the real global config dir
/// ([`crate::loader::app_dirs::config_home`]). See [`load_config_layered`] for
/// the entry point that also supplies the real home directory.
///
/// `home` bounds the ancestor walk-up, which never ascends past it. Pass
/// `dirs::home_dir()` in production, an injected path in tests.
#[must_use]
pub fn discover_layers(root: &Path, home: Option<&Path>) -> Vec<Layer> {
    discover_layers_with_xdg(
        root,
        home,
        crate::loader::app_dirs::config_home().as_deref(),
    )
}

/// [`discover_layers`] with the XDG global config dir injected, so tests can
/// point it at a tempdir instead of depending on the real environment.
pub(crate) fn discover_layers_with_xdg(
    root: &Path,
    home: Option<&Path>,
    xdg_config_dir: Option<&Path>,
) -> Vec<Layer> {
    discover_layers_with_project(root, home, xdg_config_dir, project_layer(root))
}

/// [`discover_layers_with_xdg`] with the project layer supplied by the
/// caller, so a commit state can put its own `.mindtape/config.toml` above the
/// same embedded, XDG and ancestor-default layers a working-tree load uses.
fn discover_layers_with_project(
    root: &Path,
    home: Option<&Path>,
    xdg_config_dir: Option<&Path>,
    project: Option<Layer>,
) -> Vec<Layer> {
    let mut layers = vec![Layer {
        source: LayerSource::Embedded,
        text: EMBEDDED_DEFAULTS.to_owned(),
    }];
    layers.extend(xdg_layer(xdg_config_dir));
    layers.extend(dir_layers(root, home));
    layers.extend(project);
    layers
}

/// The XDG global defaults layer, if the config home resolved and
/// `mindtape/defaults.toml` exists under it.
fn xdg_layer(xdg_config_dir: Option<&Path>) -> Option<Layer> {
    let path = xdg_config_dir?.join("mindtape").join("defaults.toml");
    let text = std::fs::read_to_string(&path).ok()?;
    Some(Layer {
        source: LayerSource::Xdg(path),
        text,
    })
}

/// The project's own `.mindtape/config.toml`, if it exists.
fn project_layer(root: &Path) -> Option<Layer> {
    let path = config_path(root);
    let text = std::fs::read_to_string(&path).ok()?;
    Some(Layer {
        source: LayerSource::Project(path),
        text,
    })
}

/// Every ancestor `.mindtape/defaults.toml` from `root` up to (and including)
/// `home`, or the filesystem root when `root` is not under `home`. Returned
/// farthest-ancestor first. The nearest then overlays last and wins. The walk
/// canonicalizes paths before comparison and de-duplication, so a symlinked home
/// (or a symlink loop in the ancestry) does not double-count a layer.
fn dir_layers(root: &Path, home: Option<&Path>) -> Vec<Layer> {
    let canonical_home = home.and_then(|h| crate::canonical(h).ok());
    let mut dir = crate::canonical(root).unwrap_or_else(|_| root.to_path_buf());
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    loop {
        if !seen.insert(dir.clone()) {
            break;
        }
        let candidate = dir.join(".mindtape").join("defaults.toml");
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            found.push(Layer {
                source: LayerSource::Dir(candidate),
                text,
            });
        }
        if canonical_home.as_deref() == Some(dir.as_path()) {
            break;
        }
        match dir.parent() {
            Some(parent) => dir = parent.to_path_buf(),
            None => break,
        }
    }
    found.reverse();
    found
}

/// [`crate::config::packs::merge_layers_with_packs`], which deep-merges every
/// layer and folds in each one's own `extends` packs and `disable` names as it
/// goes. The result then gains the built-in priority frameworks: the merged
/// document, plus every rule's provenance, shared by [`build_config`] and
/// [`merged_config_table`].
///
/// # Errors
/// Returns [`ConfigError`] if any layer or pack fails to parse, an `extends`
/// pack does not resolve, or a `disable` name is not a known rule. The error
/// already carries its file.
pub(crate) fn merge_doc(
    layers: &[Layer],
    root: &Path,
    pack_cache: Option<&Path>,
) -> Result<MergedDoc, ConfigError> {
    let mut merged = merge_layers_with_packs(layers, root, pack_cache)
        .map_err(|err| name_file(err, &Sources::of_layers(layers, root), root))?;
    merge_builtin_frameworks(&mut merged.table);
    Ok(MergedDoc {
        table: merged.table,
        rule_origins: merged.rule_origins,
        collector_origins: merged.collector_origins,
        sources: merged.sources,
    })
}

/// [`merge_doc`]'s result.
pub(crate) struct MergedDoc {
    pub(crate) table: toml::Table,
    pub(crate) rule_origins: Vec<RuleOriginEntry>,
    pub(crate) collector_origins: Vec<RuleOriginEntry>,
    pub(crate) sources: Sources,
}

/// [`merge_doc`], then deserialize and run semantic validation: the shared tail
/// with [`crate::config::parse_config`], plus the checks that need the project
/// root.
///
/// The load compiles `[dicts.<name>]` here and keeps it on the config. A `path`
/// entry resolves against `root`, so this is the first point that can read one.
/// Compiling at load makes a broken dictionary one config error instead of one
/// per task. The result lands in [`Config::compiled_dicts`] rather than going
/// away. The filter language's `in_dict()` runs wherever a filter runs: a view, a
/// limit, a `required` rule, a `[[tasks.rules]]` assertion, an `[[on.flip]]`
/// gate. Each of those call sites lacks a project root to re-read the section
/// with.
///
/// It compiles before [`Config::validate`], not after. That pass dry-runs every
/// saved filter expression against a probe task. An expression reaching a project
/// dictionary, such as `in_dict("verbs", word(title, 1))`, the canonical rule,
/// then checks against a config whose only dictionaries are the built-ins. The
/// cache is still empty at that point. It fails at load naming a dict the project
/// plainly declares. The order is safe:
/// [`crate::config::compile_dicts`] runs `validate_dicts` itself, so a broken
/// `[dicts]` section is still refused, by the first pass that can see it.
///
/// [`crate::config::tasks::expand_dict_refs`] runs right after, for the same
/// reason. A `@dicts.<name>` reference in `[tasks.tags] allowed` or
/// `[tasks.fields.<name>] type`'s `enum` needs the compiled dictionaries to
/// resolve against. It also needs to have resolved before `validate` ever sees
/// a bare `@name` instead of the set it names. `validate` does not itself read
/// either list, but every command downstream of a successful load does.
///
/// An error comes back naming the layer, ancestor `defaults.toml` or pack that
/// holds its key.
fn build_config(
    layers: &[Layer],
    root: &Path,
    pack_cache: Option<&Path>,
) -> Result<(Config, Vec<RuleOriginEntry>), ConfigError> {
    let MergedDoc {
        table,
        rule_origins,
        collector_origins,
        sources,
    } = merge_doc(layers, root, pack_cache)?;
    let sources = Provenance::new(sources);
    build_typed(
        table,
        (rule_origins, collector_origins),
        layers,
        root,
        &sources,
    )
    .map_err(|err| name_file(err, &sources, root))
}

/// The typed half of [`build_config`], its errors not yet placed.
pub(crate) fn build_typed(
    doc: toml::Table,
    origins: (Vec<RuleOriginEntry>, Vec<RuleOriginEntry>),
    layers: &[Layer],
    root: &Path,
    sources: &Provenance,
) -> Result<(Config, Vec<RuleOriginEntry>), ConfigError> {
    let (rule_origins, collector_origins) = origins;
    let mut config: Config = toml::Value::Table(doc)
        .try_into()
        .map_err(|merged| sources.blame(merged))?;
    config.provenance = sources.clone();
    // Root-aware, because a `$ref` in a field's `type` resolves against the
    // directory of the file that declared the field, and a deserializer never
    // sees one. Runs before `expand_dict_refs`, so an `@dicts.<name>` entry the
    // referenced file writes expands like one the config writes. The project's
    // `[tasks.schema] additional-properties` applies here too, because a
    // deserializer never sees that either.
    let provenance = config.provenance.clone();
    let additional_properties = config.tasks.schema.additional_properties;
    crate::config::value_type::resolve_field_types(
        &mut config.tasks.fields,
        |name| field_base(&provenance, root, name),
        additional_properties,
    )
    .map_err(ConfigError::invalid)?;
    crate::config::pack_files::stamp_check_roots(&mut config.tasks.rules, &rule_origins);
    crate::config::pack_files::stamp_collector_roots(
        &mut config.tasks.collectors,
        &collector_origins,
    );
    config.dict_cache = crate::config::compile_dicts(&config.dicts, root)
        .map_err(ConfigError::invalid)?
        .into();
    crate::config::tasks::expand_dict_refs(&mut config.tasks, config.dict_cache.dicts())
        .map_err(ConfigError::invalid)?;
    // Stamped before `validate` reads it (transitively, through a
    // `[[tasks.rules]] check` entry's `CompiledCheck`) and before the
    // root-aware `validate_load` below, which takes `root` directly rather
    // than reading it back off `config` — the two would otherwise have to
    // agree on an ordering that only exists to satisfy this line.
    config.rules_root.set(root);
    config.rule_sites = crate::rules::sites::RuleSites::from_origins(&rule_origins, root);
    config.collector_origins = CollectorOrigins(collector_origins);
    config.user_commands = crate::allow::UserCommands::from_layers(layers);
    config.git.set_root(root);
    // Root-aware, because a `$ref` in a field's `type` resolves against the
    // directory of the file that declared the field, and `Config::validate`
    // never receives a root. Built before `validate`, because the literal check
    // reads the compiled validator: a `default` or an `examples` entry meets
    // the same rules a task's value does.
    let field_validators =
        crate::config::schema_validator::FieldValidators::build(&config.tasks.fields, |name| {
            field_base(&config.provenance, root, name)
        })
        .map_err(ConfigError::invalid)?;
    config.field_validators = field_validators;
    config.validate().map_err(ConfigError::invalid)?;
    // Root-aware, because an `emit-imports` path resolves against the project
    // root and `Config::validate` never receives one.
    crate::config::tasks::validate_emit_imports(&config.tasks, root)
        .map_err(ConfigError::invalid)?;
    // Root-aware, so it cannot run inside `Config::validate` itself (which
    // stays callable rootless, e.g. from `mt init`'s wizard and from the many
    // unit tests that build a `Config` from a bare TOML string): a
    // `[[tasks.rules]] check` entry's Typst module and function are only
    // reachable once a project root is in hand, exactly the reason
    // `compile_dicts` above already runs here rather than in `parse_config`.
    // Runs over `config.tasks.rules` after packs and every layer have merged
    // in, so a `check` rule a pack or an ancestor's `.mindtape/defaults.toml`
    // contributed is validated here too, against the same `root` as any
    // other — `rules_root` carries no provenance, only the one project root
    // `build_config` was ever called with.
    crate::rules::typst::validate_load(&config, root).map_err(ConfigError::invalid)?;
    crate::rules::typst::validate_collector_load(&config, root).map_err(ConfigError::invalid)?;
    // Root-aware for the same reason: an add hook's `when` names a template
    // stem and its `dir` is a project-root-relative template, and both
    // resolve against `root`.
    crate::config::add_hooks::validate_add_hooks(&config, root).map_err(ConfigError::invalid)?;
    Ok((config, rule_origins))
}

/// The directory a `$ref` in `name`'s `type` resolves against: the one holding
/// the config file that declared the field, else the project's own
/// `.mindtape/`.
fn field_base(provenance: &Provenance, root: &Path, name: &str) -> PathBuf {
    provenance
        .dir_of(&format!("tasks.fields.{name}.type"))
        .unwrap_or_else(|| root.join(".mindtape"))
}

/// Assemble the merged TOML document for `root`, with every discovered layer (and
/// each one's `extends` packs) folded together and the built-in priority
/// frameworks spliced in. The result stays untyped, with no [`Config`]
/// deserialization and no semantic validation. Backs `mt config show`, where the
/// emitted document
/// re-parses through [`crate::config::parse_config`] to an equal [`Config`].
/// A field whose `type` writes a `$ref` re-parses only from the directory that
/// reference resolves against.
///
/// # Errors
/// As [`merge_doc`].
pub fn merged_config_table(root: &Path) -> Result<toml::Table, ConfigError> {
    let layers = discover_layers(root, dirs::home_dir().as_deref());
    let pack_cache = crate::config::pack_sources::cache_root();
    merge_doc(&layers, root, pack_cache.as_deref()).map(|merged| merged.table)
}

/// `err` with the file it is about: a TOML error of the project's own config
/// names that file, and a semantic failure gets the line of its key.
pub(crate) fn name_file(err: ConfigError, sources: &Sources, root: &Path) -> ConfigError {
    match err {
        ConfigError::Parse(error) if error.span().is_some() => ConfigError::ParseIn {
            origin: crate::display_path(crate::relative_to(&config_path(root), root)),
            error,
        },
        ConfigError::Invalid { problems, places } => {
            let places = problems
                .iter()
                .enumerate()
                .map(|(index, problem)| {
                    places
                        .get(index)
                        .cloned()
                        .flatten()
                        .or_else(|| sources.place_of(&problem.text))
                })
                .collect();
            ConfigError::Invalid { problems, places }
        }
        other => other,
    }
}

/// The config `root` would load if its own `.mindtape/config.toml` held
/// `project_text` instead of the file on disk.
///
/// The embedded floor, XDG defaults and ancestor `.mindtape/defaults.toml` layers
/// are the same ones [`load_config_layered`] discovers, and the project layer is
/// `project_text`. A commit state then keeps the roots, pins and packs a
/// working-tree load would have read. Files a layer references (packs, dictionary
/// paths) still come from the working tree. A past tree's own copies are not
/// virtualized.
///
/// # Errors
/// As [`load_config_layered`].
pub(crate) fn load_config_with_project(
    root: &Path,
    project_text: &str,
) -> Result<Config, ConfigError> {
    load_config_with_project_in(
        root,
        project_text,
        dirs::home_dir().as_deref(),
        crate::loader::app_dirs::config_home().as_deref(),
        crate::config::pack_sources::cache_root().as_deref(),
    )
}

/// [`load_config_with_project`] with every environment-derived directory
/// injected, for tests that must not read the running machine.
pub(crate) fn load_config_with_project_in(
    root: &Path,
    project_text: &str,
    home: Option<&Path>,
    xdg_config_dir: Option<&Path>,
    pack_cache: Option<&Path>,
) -> Result<Config, ConfigError> {
    let project = Layer {
        source: LayerSource::Project(config_path(root)),
        text: project_text.to_owned(),
    };
    let layers = discover_layers_with_project(root, home, xdg_config_dir, Some(project));
    build_config(&layers, root, pack_cache).map(|(config, _)| config)
}

/// Assemble the full layered config for `root`: discover every layer, merge
/// them (resolving each one's `extends` packs and applying `disable`), and
/// build the typed [`Config`]. Returns the layer provenance and every rule's
/// own, for `mt config show --origin`. A declared pack source resolves from
/// [`crate::config::pack_sources::cache_root`].
///
/// # Errors
/// Returns [`ConfigError`] if any layer or pack fails to parse, an `extends`
/// pack does not resolve, or a `disable` name is not a known rule. It also fails
/// when the merged document does not deserialize or semantic validation fails.
pub fn load_config_layered(
    root: &Path,
) -> Result<(Config, Vec<LayerSource>, Vec<RuleOriginEntry>), ConfigError> {
    load_config_layered_in(
        root,
        dirs::home_dir().as_deref(),
        crate::loader::app_dirs::config_home().as_deref(),
        crate::config::pack_sources::cache_root().as_deref(),
    )
}

/// [`load_config_layered`] with both environment-derived directories injected:
/// `home` bounds the ancestor walk, `xdg_config_dir` locates the global
/// `mindtape/defaults.toml` layer. Pass `None` for either to drop it. The call
/// leaves the pack cache empty. A pack from a declared source then fails to
/// resolve.
///
/// The entry point for a caller that must not read the running machine. That
/// covers embedders wiring their own config discovery, and any test asserting on
/// a full merge. Through [`load_config_layered`] such a test would instead assert
/// on whether the developer keeps a global `defaults.toml`.
///
/// # Errors
/// As [`load_config_layered`].
pub fn load_config_layered_from(
    root: &Path,
    home: Option<&Path>,
    xdg_config_dir: Option<&Path>,
) -> Result<(Config, Vec<LayerSource>, Vec<RuleOriginEntry>), ConfigError> {
    load_config_layered_in(root, home, xdg_config_dir, None)
}

/// [`load_config_layered_from`] with the pack cache injected too:
/// `pack_cache` is the directory each declared source's tree sits in, as
/// `<sha256>/`, or `None` when the pack cache is absent.
///
/// # Errors
/// As [`load_config_layered`].
pub fn load_config_layered_in(
    root: &Path,
    home: Option<&Path>,
    xdg_config_dir: Option<&Path>,
    pack_cache: Option<&Path>,
) -> Result<(Config, Vec<LayerSource>, Vec<RuleOriginEntry>), ConfigError> {
    let layers = discover_layers_with_xdg(root, home, xdg_config_dir);
    let sources = layers.iter().map(|layer| layer.source.clone()).collect();
    let (config, rule_origins) = build_config(&layers, root, pack_cache)?;
    // Working-tree loads only: a commit state's config (`load_config_with_project`)
    // and `mt config show`'s raw merged table (`merged_config_table`) call
    // `build_config`/`merge_doc` directly, so a historical state and the raw
    // view keep reading what the tree declares.
    crate::config::roots::validate_task_sources(&config, root)
        .map_err(|err| name_file(err, &config.provenance, root))?;
    Ok((config, sources, rule_origins))
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layers_tests_emit.rs"]
mod tests_emit;

#[cfg(test)]
#[path = "layers_tests_source.rs"]
mod tests_source;
