//! `.mindtape/config.toml` loading and the configurable task schema.
//!
//! The config is a white-list. `Mindtape` constrains only the keys this file and
//! the embedded floor (`defaults.toml`) declare, plus a built-in default for the
//! status legend, priority scale, `roots`, `[templates]` and
//! `[rm]`/`[ls]`. Omit one to inherit the floor. Set it empty (`status = []`) to
//! unconstrain it. Every other section stays unconstrained when omitted.
//!
//! # Files
//!
//! - `active_add.rs`/`active_rules.rs`: hooks and rules with the origin each came from.
//! - `add.rs`: `[add]`. `add_hooks*.rs`: `[[on.add]]` defaults, tests and destinations.
//! - `collect.rs`: `[[tasks.collectors]]`, the derived-field queries.
//! - `collect_formula.rs`: the `formula` query and its load-time parse check.
//! - `comments.rs`: `[tasks.comments]`, policy over review comments.
//! - `commits.rs`: `[commits]` and `[[commits.rules]]`.
//! - `defaults.toml`: the embedded floor every config layers over.
//! - `dicts.rs`, `dict_ref.rs`: `[dicts.<name>]`, named sets of items with properties, and the `@dicts.<name>` reference an `enum` or allowed list writes.
//! - `dicts_compile.rs`/`dicts_parse.rs`: reading, merging and shape-checking the section.
//! - `display.rs`: `[tasks.fields.<name>] display`, the rules that label and color a declared field's cell.
//! - `error.rs`: `ConfigError`, what a layer that fails to load reports.
//! - `estimate.rs`: `[tasks.estimate]` unit allow-list.
//! - `expression_keys.rs`: every expression key, read from the config schema.
//! - `field_literal.rs`: one `enum`, `default` or `examples` entry, before the type reads it.
//! - `field_names.rs`: the load-time checks of every `[tasks.fields.<name>]` key.
//! - `format.rs`, `go.rs`: `[format]`, whether `mt` reformats what it writes, and `[go]`, the editor `mt go` opens.
//! - `hooks/`: `[[on.flip]]` and `[[on.rm]]`, actions bound to a write.
//! - `layers.rs`, `resolved.rs`: multi-file config layer discovery and merge, and the resolved view's key check.
//! - `links_validate.rs`: per-kind link-target validators.
//! - `ls.rs`: `[ls]` rendering defaults.
//! - `ls_columns.rs`: `[ls.columns.<name>]` and the column-name vocabulary.
//! - `locate.rs`, `merge.rs`: the file line of a dotted config key, and the shared TOML deep merge.
//! - `name_cycle.rs`: cycle detection over a name-reference graph.
//! - `origins.rs`: the pack or layer behind each key and pack parameter.
//! - `pack_cache.rs`: a declared source's pack, resolved in its verified cached tree.
//! - `pack_dirs.rs`: a directory pack's `templates/`, appended to `templates.dirs`.
//! - `pack_files.rs`: a pack's check files and dictionary paths, resolved from its directory.
//! - `pack_fold.rs`: one layer's packs, folded into the sub-layer below it.
//! - `pack_registry.rs`: the packs compiled into the binary, the tags they read and the origin types.
//! - `pack_resolve.rs`: resolving one `extends` entry to a validated pack table.
//! - `pack_sources/`: `[pack-sources]` and `.mindtape/packs.lock`.
//! - `packs.rs`: `extends` and `disable`, merging packs into each layer.
//! - `packs_toml.rs`: nested-path reads and writes over a raw `toml::Table`.
//! - `params.rs`: `[params]` and `param()`, a pack's parameters and their rewrite.
//! - `priority.rs`: `[tasks.priority]`, the priority scale and its frameworks.
//! - `required.rs`, `retired.rs`: whether a core field must carry a value, and the names a project retired.
//! - `rm.rs`: `[rm]` and `[retire]`, removal and retirement policy.
//! - `roots.rs`: task root specs and the folder-derived-tag policy.
//! - `schema.rs`, `semantic.rs`: the JSON Schema derived from the config structs, and `Config::validate`, the checks beyond TOML shape.
//! - `status.rs`, `tags.rs`, `tasks.rs`, `tasks_dict_refs.rs`: the status legend, the tag allow-list, the `[tasks]` section struct, and expanding `@dicts.<name>` in its lists.
//! - `templates.rs`: `[templates]`, where `mt add` finds task templates.
//! - `typst.rs`: `[typst]` and its project-local packages.
//! - `value_type.rs`: the type expression a field's `type` or a collector's `returns` spells.
//! - `views.rs`: `[views]`, named query bundles.
//! - `warnings.rs`: load-time warnings about a config that loads but looks wrong.

pub mod active_add;
pub mod active_rules;
pub(crate) mod add;
pub mod add_hooks;
pub(crate) mod add_hooks_dir;
pub(crate) mod add_hooks_when;
pub mod collect;
pub(crate) mod collect_formula;
pub mod comments;
pub mod commits;
mod dict_ref;
pub(crate) mod dicts;
mod dicts_compile;
mod dicts_parse;
pub mod display;
pub mod error;
pub(crate) mod estimate;
pub(crate) mod expression_keys;
pub(crate) mod field_literal;
pub(crate) mod field_names;
pub(crate) mod format;
pub(crate) mod go;
pub mod hooks;
pub(crate) mod layers;
pub(crate) mod links_validate;
mod locate;
pub(crate) mod ls;
pub(crate) mod ls_columns;
pub(crate) mod merge;
pub(crate) mod name_cycle;
mod origins;
pub(crate) mod pack_cache;
pub(crate) mod pack_dirs;
pub(crate) mod pack_files;
pub(crate) mod pack_fold;
pub(crate) mod pack_registry;
pub(crate) mod pack_resolve;
pub mod pack_sources;
pub(crate) mod packs;
pub use packs::rule_array_paths;
pub(crate) mod packs_toml;
pub(crate) mod params;
pub(crate) mod priority;
pub(crate) mod required;
pub(crate) mod resolved;
pub(crate) mod retired;
pub(crate) mod rm;
pub(crate) mod roots;
pub(crate) mod schema;
pub(crate) mod schema_subset;
pub(crate) mod schema_validator;
mod semantic;
pub(crate) mod status;
pub(crate) mod tags;
pub(crate) mod tasks;
mod tasks_dict_refs;
pub(crate) mod tasks_schema;
pub(crate) mod templates;
pub(crate) mod typst;
pub(crate) mod value_type;
pub(crate) mod views;
pub(crate) mod warnings;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::merge::deep_merge_tables;
use crate::framework::merge_builtin_frameworks;

pub use crate::body::content::{
    ContentAssert, ContentConfig, ContentRuleConfig, DensitySpec, DensityUnit,
};
pub use crate::body::headers::{HeaderAction, HeaderPathSegment, HeaderRuleConfig, HeadersConfig};
pub use crate::config::add::{AddConfig, InteractiveMode};
pub use crate::config::collect::{
    AstGrepFields, AstGrepQuery, Atom, CollectorQuery, CollectorSpec, DeclaredType, FormulaQuery,
    RegexQuery, SectionSpec, Shape, TypstQuery, returns_of,
};
pub use crate::config::dicts::{
    BUILTIN_PREFIX, Dict, DictCache, DictCase, DictItem, DictSource, DictSpec, DictValue, Dicts,
    builtin_dict_names, compile_dicts, validate_dicts,
};
pub use crate::config::display::DisplayRule;
pub use crate::config::field_literal::FieldLiteral;
pub use crate::config::format::FormatConfig;
pub use crate::config::go::GoConfig;
pub use crate::config::locate::ConfigPlace;
pub(crate) use crate::config::locate::quote;
pub use crate::config::ls::{
    Facet, HyperlinkChoice, ImportView, LS_COLUMNS, LsConfig, LsRule, ReadyConfig, is_column,
    parse_import_view, validate_ls_rules,
};
pub use crate::config::ls_columns::{
    ColumnConfig, builtin_whens, column_names, unknown_column, validate_ls_columns,
};
pub use crate::config::origins::{KeyOrigin, ParamOrigin};
pub use crate::config::params::{PackEntry, PackWith, ParamValue};
pub use crate::config::priority::PriorityConfig;
pub use crate::config::required::{RequiredRules, Requirement, RequirementRule};
pub use crate::config::rm::{RetireConfig, RmConfig, RmStrategy};
pub use crate::config::roots::{Collector, DeriveConfig, DeriveTags, RootConfig, RootSpec};
pub use crate::config::status::{Legend, LegendEntry};
pub use crate::config::tasks::{FieldConfig, IdConfig, IdFormat, TaskBodyConfig, TasksConfig};
pub use crate::config::tasks_schema::SchemaConfig;
pub use crate::config::templates::{FallbackSeverity, TemplatesConfig};
pub use crate::config::typst::{LocalPackage, TypstConfig};
pub use crate::config::views::{ViewSpec, validate_view_statuses, validate_views};
pub use crate::config::{retired::RetiredConfig, tags::TagsConfig};

/// The embedded config floor holds canonical default values for the sections
/// that carry an opinionated built-in default (status legend,
/// priority scale and classification, roots, templates, `rm`/`ls`
/// defaults). The loader deep-merges it as the base under the user's config
/// before typed deserialization, see [`parse_config`]. It mirrors
/// `BUILTIN_FRAMEWORKS` (`framework/mod.rs`). It is also the lowest layer in
/// [`crate::config::layers`]'s multi-file assembly.
pub(crate) const EMBEDDED_DEFAULTS: &str = include_str!("defaults.toml");

/// The embedded default floor's raw TOML text, verbatim. Backs
/// `mt config show --defaults`, so a user seeding an XDG or project override
/// sees the built-in baseline exactly as compiled in, not a re-serialised copy.
#[must_use]
pub fn embedded_defaults() -> &'static str {
    EMBEDDED_DEFAULTS
}

/// Top-level project configuration.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Project-level settings (code, etc.).
    pub project: ProjectConfig,
    /// Task discovery, status lifecycle, and field constraints.
    pub tasks: TasksConfig,
    /// `mt ls` defaults.
    pub ls: LsConfig,
    /// `rm` (task removal) defaults.
    pub rm: RmConfig,
    /// Settings for the gitless `rm` strategy's tombstone.
    pub retire: RetireConfig,
    /// `add` (task creation) template discovery.
    pub templates: TemplatesConfig,
    /// `add` settings for `mt add`: the editor fill and whether it verifies.
    pub add: AddConfig,
    /// `go` (open in editor) settings.
    pub go: GoConfig,
    /// Typst evaluation settings (local-package overrides).
    pub typst: TypstConfig,
    /// Whether `mt` reformats the Typst source it writes (`[format]`).
    pub format: FormatConfig,
    /// Named query bundles (`[views.<name>]`), referenced by `@name`.
    pub views: BTreeMap<String, ViewSpec>,
    /// Named string sets (`[dicts.<name>]`), which let a vocabulary two rules
    /// share stay one list rather than two that drift. Each unions `values`,
    /// `path` and `include` into one set, compiled and checked once at config
    /// load. The `mindtape-` prefix belongs to the built-in dictionaries.
    pub dicts: BTreeMap<String, DictSpec>,
    /// [`Config::dicts`] compiled: the resolved entry sets the filter
    /// language's `in_dict()` probes. Derived, never declared: it carries no
    /// TOML key and no schema property, and it is the one field
    /// [`PartialEq`] ignores (see [`DictCache`]). Read it through
    /// [`Config::compiled_dicts`].
    #[serde(skip)]
    pub(crate) dict_cache: DictCache,
    /// The compiled validator behind each `[tasks.fields.<name>] type`, keyed
    /// by field name. Derived at load, never declared: like
    /// [`Config::dict_cache`], it carries no TOML key, no schema property, and
    /// is never equal-compared. Read it through [`Config::field_validator`].
    #[serde(skip)]
    pub(crate) field_validators: crate::config::schema_validator::FieldValidators,
    /// The project root this config belongs to, resolved once by
    /// `crate::config::layers::build_config`. Derived, never declared: like
    /// [`Config::dict_cache`], it carries no TOML key, no schema property, and
    /// is never equal-compared. Read by a `[[tasks.rules]] check` entry
    /// ([`crate::rules::typst`]) instead of taking `root` as a parameter
    /// on every validation call site.
    #[serde(skip)]
    pub(crate) rules_root: crate::rules::RulesRoot,
    /// Where each `[[tasks.rules]]` entry sits, recorded by
    /// `crate::config::layers::build_config`. Derived, never declared, never
    /// equal-compared, see [`crate::rules::sites::RuleSites`].
    #[serde(skip)]
    pub(crate) rule_sites: crate::rules::sites::RuleSites,
    /// The text of every layer and pack the config merged, and the origin of
    /// each key and parameter, kept by `crate::config::layers::build_config`.
    /// Derived, never declared, never equal-compared, see
    /// [`crate::config::locate::Provenance`].
    #[serde(skip)]
    pub(crate) provenance: crate::config::locate::Provenance,
    /// Where each `[[tasks.collectors]]` entry sits. Derived, never declared,
    /// never equal-compared.
    #[serde(skip)]
    pub(crate) collector_origins: crate::config::collect::CollectorOrigins,
    /// The editor commands the user's own config layer sets, which `mt allow`
    /// does not ask about. Derived at load, never declared, never
    /// equal-compared, see [`crate::allow::UserCommands`].
    #[serde(skip)]
    pub(crate) user_commands: crate::allow::UserCommands,
    /// What git says changed under the project root, read the first time a
    /// filter's `changed()` asks and shared from then on. Derived, never
    /// declared, never equal-compared, see [`crate::git::state::GitCache`].
    #[serde(skip)]
    pub(crate) git: crate::git::state::GitCache,
    /// The commit trailer, its external refs, and the rules
    /// `mt check --commit-msg` checks a commit against.
    pub commits: crate::config::commits::CommitsConfig,
    /// Hooks keyed by event: `[[on.flip]]`, `[[on.add]]` and `[[on.rm]]`.
    pub on: crate::config::hooks::OnConfig,
    /// Packs this config builds on, in any config layer. An entry with a path
    /// separator is a TOML pack file, or a directory pack, a folder holding
    /// `pack.toml` and an optional `templates/`, relative to the file that
    /// declares it. A directory's `templates/` joins `templates.dirs`.
    /// Any other entry is `<source>:<pack>`, and `mindtape` is the one source
    /// known without a declaration: `mindtape:tasks` is a pack built into
    /// `mt`. A pack holds any config key but `extends`, `disable`,
    /// `pack-sources`, `project.code`, `tasks.roots`, `templates.dirs` and
    /// `[typst]`. Its
    /// keys merge just below this layer's own, table by table, and its rules
    /// come ahead of this layer's, where a rule with the same name replaces
    /// it. Two packs here that set one value differently are an error,
    /// unless this layer sets that key too. An entry `{ pack, with }` sets
    /// the pack's parameters, which its expressions read as
    /// `param("name")`.
    // `crate::config::packs` resolves and consumes `extends` before this struct
    // is built, so the field reads back as whichever layer declared it last.
    // No command reads it. Skipped by `mt config show --resolved`, which
    // prints what the config does rather than how its layers combine.
    #[serde(skip_serializing)]
    pub extends: Vec<PackEntry>,
    /// Rule names to drop once every pack and layer has added its rules. A
    /// name that matches no rule is a config error. The resolved view skips
    /// it, as it skips `extends`.
    #[serde(skip_serializing)]
    pub disable: Vec<String>,
    /// Git repositories the project takes packs from, each a
    /// `[pack-sources.<name>]` table of `git`, the repository, and `ref`, a
    /// tag, branch or commit. An `extends` entry `<name>:<pack>` names a pack
    /// in one. Only the project's own `.mindtape/config.toml` declares a
    /// source, and the embedded source already holds the name `mindtape`.
    /// `.mindtape/packs.lock` pins each source to a commit, and a config load
    /// refuses a source the lock doesn't pin from the `git` and `ref` here.
    // Skipped by the resolved view, for the reason `extends` gives.
    #[serde(rename = "pack-sources", skip_serializing)]
    pub pack_sources: BTreeMap<String, crate::config::pack_sources::PackSource>,
}
/// Project-level settings.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectConfig {
    /// Short project qualifier. Falls back to the root directory name when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Resolve the effective project code: configured `code` or the root dir name.
#[must_use]
pub fn effective_project_code(config: &Config, root: &std::path::Path) -> String {
    if let Some(code) = &config.project.code {
        return code.clone();
    }
    root.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub use crate::config::error::ConfigError;
pub use crate::config::estimate::EstimateConfig;

/// Write a config enum as the word its hand-written `Deserialize` reads. The
/// two directions then sit side by side, rather than one deriving a Rust name
/// the TOML never spells.
macro_rules! serialize_labels {
    ($ty:ty { $($variant:pat => $label:literal),+ $(,)? }) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(match self { $($variant => $label),+ })
            }
        }
    };
}
pub(crate) use serialize_labels;

impl Config {
    /// What loads fine but is likely a mistake: a stored filter that references
    /// an `x-` field `[tasks.fields]` does not declare, beside declared ones.
    /// One message per finding, prefixed by the dotted TOML path of the filter.
    #[must_use]
    pub fn warnings(&self) -> Vec<crate::problem::Problem> {
        crate::config::warnings::warnings(self)
    }

    /// The place of a warning from [`Config::warnings`]: the file and line of
    /// the key it is about, in the layer or pack that holds it. `None` when
    /// the message leads with no key, or no file declares it, as for a config
    /// built from one string.
    #[must_use]
    pub fn warning_place(&self, warning: &crate::problem::Problem) -> Option<ConfigPlace> {
        self.provenance.place_of(&warning.text)
    }

    /// A copy whose `changed()` reads an empty change set, without running
    /// git: a caller checking a source no one wrote yet holds it this way.
    #[must_use]
    pub fn with_empty_change_set(&self) -> Self {
        let mut config = self.clone();
        config
            .git
            .set_status(crate::git::state::GitStatus::default());
        config
    }

    /// Where each merged collector sits, in declaration order.
    #[must_use]
    pub fn collector_origins(&self) -> &[crate::config::pack_registry::RuleOriginEntry] {
        &self.collector_origins.0
    }

    /// The leaf keys some pack set, with the source whose value won.
    pub fn key_origins(&self) -> impl Iterator<Item = KeyOrigin> + '_ {
        self.provenance.key_origins()
    }

    /// Each pack parameter with its value, in the order layers named packs.
    pub fn param_origins(&self) -> impl Iterator<Item = &ParamOrigin> {
        self.provenance.param_origins().iter()
    }

    /// The compiled `[dicts.<name>]` sets plus the built-ins. The caller
    /// reports an absent name, never a silent miss.
    #[must_use]
    pub fn compiled_dicts(&self) -> &Dicts {
        self.dict_cache.dicts()
    }

    /// The compiled validator behind `name`'s `type`, or `None` when the config
    /// has no such field, or when it never loaded from disk.
    #[must_use]
    pub(crate) fn field_validator(
        &self,
        name: &str,
    ) -> Option<&crate::config::schema_validator::SchemaValidator> {
        self.field_validators.get(name)
    }

    /// The stems `touches()` met with no matching task, even renamed.
    #[must_use]
    pub fn retired_refs(&self) -> Vec<String> {
        self.git.retired_refs()
    }

    /// The view driving a bare `mt ls`: `[ls] default-view`, else
    /// `[views.default]`, else `None` (match-all).
    #[must_use]
    pub fn ls_default_view(&self) -> Option<&ViewSpec> {
        let name = self.ls.default_view.as_deref().unwrap_or("default");
        self.views.get(name)
    }
}

/// Parse a config from a TOML string.
///
/// The loader deep-merges the embedded floor ([`EMBEDDED_DEFAULTS`]) as the
/// base and the user's text as the overlay. Tables merge field-by-field, and a
/// user section wins wholesale over the floor's for arrays and scalars. An
/// explicit `status = []` unconstrains a floored section rather than getting
/// ignored. Built-in priority frameworks are then deep-merged into
/// `[tasks.priority.frameworks]`, so a user config can activate (and
/// selectively override) a built-in without redeclaring it. Order matters:
/// floor, then user, then frameworks.
///
/// `[dicts]` compiles here too, rootless
/// ([`crate::config::dicts::compile_dicts_rootless`]), so a config parsed from a
/// string alone still answers `in_dict()`. This function is shape-only, and
/// semantic checks belong to [`Config::validate`]. A section that fails to
/// compile leaves the built-in dictionaries alone rather than erroring. The
/// real message comes from `validate` or from config load, which re-compiles
/// against the project root.
///
/// A `$ref` in a field's `type` resolves against the current directory, since
/// this function reads text rather than a file. A config load passes the
/// directory of the file that declared the field instead. The project's
/// `[tasks.schema] additional-properties` applies here too, so a config parsed
/// from a string reads a record the way a load does.
///
/// # Errors
/// Returns [`ConfigError::Parse`] if the TOML is invalid (the user's text, or,
/// were it ever malformed, the embedded floor itself), and
/// [`ConfigError::Invalid`] for a `$ref` that does not resolve.
pub fn parse_config(text: &str) -> Result<Config, ConfigError> {
    let mut doc: toml::Table = toml::from_str(EMBEDDED_DEFAULTS)?;
    let overlay: toml::Table = toml::from_str(text)?;
    deep_merge_tables(&mut doc, overlay);
    merge_builtin_frameworks(&mut doc);
    let mut config: Config = toml::Value::Table(doc).try_into()?;
    let additional_properties = config.tasks.schema.additional_properties;
    crate::config::value_type::resolve_field_types(
        &mut config.tasks.fields,
        |_| PathBuf::new(),
        additional_properties,
    )
    .map_err(ConfigError::invalid)?;
    config.dict_cache = crate::config::dicts::compile_dicts_rootless(&config.dicts)
        .map(DictCache::from)
        .unwrap_or_default();
    Ok(config)
}

/// Load the effective config for `root`: the embedded floor, the XDG global
/// defaults, every ancestor `.mindtape/defaults.toml`, and the project's own
/// `.mindtape/config.toml`, deep-merged in that precedence order. This is the
/// `.0` of [`crate::config::layers::load_config_layered`], which also returns
/// each layer's provenance (for `mt config show --origin`). See that module for
/// the full assembly.
///
/// # Errors
/// Returns [`ConfigError`] if a layer exists but fails to read or parse, or the
/// merged config fails semantic validation.
pub fn load_config(root: &Path) -> Result<Config, ConfigError> {
    crate::config::layers::load_config_layered(root).map(|(config, _sources, _rule_origins)| config)
}

/// The conventional config path for a project root.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(".mindtape").join("config.toml")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_id;

#[cfg(test)]
mod tests_headers;
#[cfg(test)]
mod tests_ls;
