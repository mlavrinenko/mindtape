//! `[tasks]` config: the section struct itself, plus the small field types it
//! owns directly and that never grew big enough to earn their own module.
//! Those are priority (numeric field + scoring framework selection), task id
//! format, ad-hoc field constraints, and body-shape config.
//!
//! Field types that already outgrew this file live in their own sibling
//! instead, and this file only references them. They are roots/derive-tags
//! (`config/roots.rs`), the status legend (`config/status.rs`), estimate
//! (`config/estimate.rs`), naming
//! (`crate::model::naming`), links (`crate::link`), and recur (`crate::recur`).
//! The rest are rules (`rules/mod.rs`), comments (`config/comments.rs`), the
//! tag allow-list (`config/tags.rs`), and the retired-field list
//! (`config/retired.rs`). The literal a field's `enum`, `default` and
//! `examples` write lives in `config/field_literal.rs`, and the `@dicts.<name>`
//! expansion the field enum and the tag list share lives in
//! `config/tasks_dict_refs.rs`.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::body::content::ContentConfig;
use crate::body::headers::HeadersConfig;
use crate::config::collect::CollectorSpec;
use crate::config::estimate::EstimateConfig;
use crate::config::field_literal::FieldLiteral;
use crate::config::priority::PriorityConfig;
use crate::config::required::Requirement;
use crate::config::retired::RetiredConfig;
use crate::config::roots::{DeriveConfig, RootSpec};
use crate::config::serialize_labels;
use crate::config::status::Legend;
use crate::config::tags::TagsConfig;
use crate::config::value_type::DeclaredType;

/// Where tasks live and how the config constrains them.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct TasksConfig {
    /// Directories (relative to the project root) holding one task per file.
    pub roots: Vec<RootSpec>,
    /// Project-wide folder-derived-tag policy.
    pub derive_tags: DeriveConfig,
    /// Typst modules every writer imports into a task file it rebuilds, each a
    /// root-absolute path to a `.typ` module. `mt import` writes
    /// `#import "<path>": *` for each entry, before the prelude import and the
    /// body, so a project wildcard cannot shadow a core helper. A project with
    /// no entry gets the file writers always wrote.
    pub emit_imports: Vec<String>,
    /// Status legend: legal values in lifecycle order, plus per-value display
    /// (glyph, color, label) and the `terminal` flag.
    pub status: Legend,
    /// The priority scale, its bands, and an optional scoring framework that
    /// computes priority from inputs.
    pub priority: PriorityConfig,
    /// Allowed values, default and requirement for `kind` and for each
    /// `x-<ns>` extension field, keyed by field name. Any other key fails
    /// config load.
    pub fields: BTreeMap<String, FieldConfig>,
    /// Field names the project retired. A terminal task may still write one.
    /// The loader drops that value, and an open task that writes one fails.
    pub retired: RetiredConfig,
    /// How `mt` reads a record type that doesn't write `additionalProperties`.
    pub schema: crate::config::tasks_schema::SchemaConfig,
    /// Allowed estimate units, and whether a task must carry an estimate.
    pub estimate: EstimateConfig,
    /// Tag allow-list, checked on open tasks only.
    pub tags: TagsConfig,
    /// Rules over a task body's headings and section content.
    pub body: TaskBodyConfig,
    /// Task id format.
    pub id: IdConfig,
    /// The filename stem template `mt add` and `mt recur` use, and what
    /// `mt add` does when another task already holds the stem (`dedup`).
    pub naming: crate::model::naming::NamingConfig,
    /// Custom link kinds that `links:` edges may use, beside the built-in ones.
    pub links: crate::link::LinksConfig,
    /// Whether the config enables recurring tasks, and the units, anchors and
    /// limits `mt recur` accepts.
    pub recur: crate::recur::RecurConfig,
    /// Assertions every selected task must satisfy. `mt check` enforces them,
    /// and so does every write command before it writes.
    pub rules: Vec<crate::rules::RuleSpec>,
    /// Derived fields, each a query run over every task and read as
    /// `derived.<name>`. A collector a pack or a lower layer declared merges
    /// by name, as a rule does.
    pub collectors: Vec<CollectorSpec>,
    /// Commands a `waits-on` entry names: each answers by exit code whether a
    /// task still waits on something outside the repo.
    pub waits: Vec<crate::waits::Checker>,
    /// Review-comment policy over a task's whole source file (`mt check`).
    pub comments: crate::config::comments::CommentsConfig,
}

// `roots` intentionally stays the opinionated `["tasks"]` rather than collapsing
// to empty: `Config::default()` is called directly (bypassing `parse_config`)
// by a wide swath of test fixtures across the workspace that assume a "tasks"
// root exists. Its value already agrees with the embedded floor
// (`defaults.toml`), so the duplication is harmless — `parse_config` never
// observes this impl (the floor always supplies `roots` first).
impl Default for TasksConfig {
    fn default() -> Self {
        Self {
            roots: vec![RootSpec::Short("tasks".to_owned())],
            derive_tags: DeriveConfig::default(),
            emit_imports: Vec::new(),
            status: Legend::default(),
            priority: PriorityConfig::default(),
            fields: BTreeMap::new(),
            retired: RetiredConfig::default(),
            schema: crate::config::tasks_schema::SchemaConfig::default(),
            estimate: EstimateConfig::default(),
            tags: TagsConfig::default(),
            body: TaskBodyConfig::default(),
            id: IdConfig::default(),
            naming: crate::model::naming::NamingConfig::default(),
            links: crate::link::LinksConfig::default(),
            recur: crate::recur::RecurConfig::default(),
            rules: Vec::new(),
            collectors: Vec::new(),
            waits: Vec::new(),
            comments: crate::config::comments::CommentsConfig::default(),
        }
    }
}

/// Format constraint on a task's identity.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct IdConfig {
    /// Format an explicit `id:` must have. The default, `string`, accepts any
    /// non-empty string.
    pub format: IdFormat,
}

/// Format requirement for a task `id:` field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IdFormat {
    /// Any non-empty string (the default).
    #[default]
    String,
    /// A UUID v4 (random).
    UuidV4,
    /// A UUID v7 (time-ordered).
    UuidV7,
}

impl IdFormat {
    /// Generate a fresh id in this format, or `None` when identity is the file
    /// stem (the `String` format carries no generator).
    #[must_use]
    pub fn generate(self) -> Option<String> {
        match self {
            Self::String => None,
            Self::UuidV4 => Some(uuid::Uuid::new_v4().to_string()),
            Self::UuidV7 => Some(uuid::Uuid::now_v7().to_string()),
        }
    }
}

impl<'de> Deserialize<'de> for IdFormat {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        match text.as_str() {
            "string" => Ok(Self::String),
            "uuid-v4" => Ok(Self::UuidV4),
            "uuid-v7" => Ok(Self::UuidV7),
            other => Err(serde::de::Error::custom(format!(
                "invalid id format: {}; use string, uuid-v4 or uuid-v7",
                crate::config::quote(other)
            ))),
        }
    }
}

serialize_labels!(IdFormat {
    Self::String => "string",
    Self::UuidV4 => "uuid-v4",
    Self::UuidV7 => "uuid-v7",
});

/// Allowed values, type, default and requirement for `kind` or one `x-<ns>`
/// extension field.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct FieldConfig {
    /// What the field holds, in the same JSON Schema a collector's `returns`
    /// spells. `"string"` unless the project declares otherwise, and
    /// `{ type = "array", items = "string" }` for a list.
    #[serde(rename = "type")]
    pub ty: DeclaredType,
    /// The word a refusal uses for one of the field's `enum` values, as in
    /// "`alpa` is not an allowed machine". `value` unless the project names it.
    pub noun: String,
    /// Value `mt add` fills in when the field is mandatory and neither the
    /// template nor the caller sets it. `mt check` never applies it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<FieldLiteral>,
    /// Whether a task must carry the field.
    #[schemars(extend("x-expression" = "filter"))]
    pub required: Requirement,
    /// A filter that selects the tasks held to the field's `enum`. Every other
    /// task keeps whatever it carries. Absent holds every task.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values_when: Option<String>,
    /// The key that declared a list before `type = { type = "array", items = "string" }` did. Read only
    /// so `validate_field_names` can refuse it with a hint, never serialized
    /// and never in the schema.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub multiple: Option<bool>,
    /// The key that held the allowed values before `type`'s `enum` did. Read
    /// only so `validate_field_names` can refuse it with a hint, never
    /// serialized and never in the schema.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub values: Option<Vec<FieldLiteral>>,
    /// The values `mt check` files a spliced slot for this field with, rendered
    /// by `type`. The first one fills the slot. A required field with no
    /// `examples` and no `default` leaves that slot unfillable, so `mt check`
    /// names this table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<FieldLiteral>,
    /// The rules that show the field's value in the table, first match wins.
    /// A rule replaces the cell text and may color it. The raw value still
    /// backs a filter, a sort, `--json` and CSV.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub display: Vec<crate::config::display::DisplayRule>,
    /// The environment variable a required field's `mt add` slot reads when
    /// the caller doesn't set a value. An optional field has no slot, so the
    /// key has no effect there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// The key that held the example before `examples` did. Read only so
    /// `validate_field_names` can refuse it with a hint, never serialized and
    /// never in the schema.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub example: Option<toml::Value>,
}

impl Default for FieldConfig {
    fn default() -> Self {
        Self {
            ty: DeclaredType::default(),
            noun: "value".to_owned(),
            default: None,
            required: Requirement::default(),
            values_when: None,
            multiple: None,
            values: None,
            examples: Vec::new(),
            display: Vec::new(),
            env: None,
            example: None,
        }
    }
}

pub(crate) use super::tasks_dict_refs::expand_dict_refs;
#[cfg(test)]
pub(crate) use super::tasks_dict_refs::literal_value;

impl TasksConfig {
    /// The dictionaries a declared field's `enum` references, in order. Empty
    /// when `[tasks.fields]` doesn't declare the field or its `enum` doesn't
    /// reference a dictionary. A filter reads a dotted name under such a field
    /// as one of the item's properties.
    #[must_use]
    pub fn field_dicts(&self, name: &str) -> Vec<&str> {
        self.fields
            .get(crate::model::fields::root_of(name))
            .map(|field| field.ty.ty().dicts())
            .unwrap_or_default()
    }
}

/// The key every `emit-imports` refusal mentions.
const EMIT_IMPORTS_KEY: &str = "tasks.emit-imports";

/// Check every `[tasks] emit-imports` entry against `root`. A writer emits each
/// one as `#import "<path>": *`, and the list holds root-absolute `.typ`
/// modules that the project has. Emitted from `build_typed`, because a rootless
/// [`crate::config::Config::validate`] cannot resolve a path against the
/// project.
///
/// # Errors
/// The first problem found, prefixed with the key it belongs to.
pub(crate) fn validate_emit_imports(tasks: &TasksConfig, root: &Path) -> Result<(), String> {
    for import in &tasks.emit_imports {
        if let Some(problem) = emit_import_problem(import, root) {
            return Err(format!("{EMIT_IMPORTS_KEY}: {problem}"));
        }
    }
    Ok(())
}

/// The first problem with one `import`, or `None` when the entry specifies a
/// module under `root`.
///
/// The emitter writes the entry verbatim as `#import "<path>": *`, and Typst
/// resolves that path from the project root. Every component after the one
/// leading `/` must be a plain name. A `//` entry leaves an absolute
/// remainder, and `root.join` then resolves it outside the project. A `..`
/// segment climbs out. A `.` segment names the same file, so it passes. The
/// existence check joins exactly the names the emitted path holds.
fn emit_import_problem(import: &str, root: &Path) -> Option<String> {
    let Some(relative) = import.strip_prefix('/') else {
        return Some(format!(
            "`{import}` must start with `/`, a root-absolute path"
        ));
    };
    if relative.is_empty() {
        return Some("an entry is empty; name a `.typ` module".to_owned());
    }
    for component in Path::new(relative).components() {
        match component {
            // `Path::components` already drops a `.` segment, so the join below
            // reads the same names the emitted path resolves to.
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir => {
                return Some(format!("`{import}` climbs out of the root with `..`"));
            }
            Component::Prefix(_) | Component::RootDir => {
                return Some(format!(
                    "`{import}` resolves outside the project root; name it with one leading `/`"
                ));
            }
        }
    }
    if !relative.ends_with(".typ") {
        return Some(format!("`{import}` is not a `.typ` file"));
    }
    (!root.join(relative).is_file()).then(|| {
        format!(
            "`{import}` does not exist under the project root; write the module or drop the entry"
        )
    })
}

/// Constraints on the shape of a task body.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct TaskBodyConfig {
    /// Section-heading gating rules.
    pub headers: HeadersConfig,
    /// Section-content gating rules.
    pub content: ContentConfig,
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
