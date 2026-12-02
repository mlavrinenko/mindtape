//! `[tasks]` config: the section struct itself, plus the small field types it
//! owns directly and that never grew big enough to earn their own module.
//! Those are priority (numeric field + scoring framework selection), task id
//! format, ad-hoc field constraints, the tag allow-list, and body-shape config.
//!
//! Field types that already outgrew this file live in their own sibling
//! instead, and this file only references them. They are roots/derive-tags
//! (`config/roots.rs`), the status legend (`config/status.rs`), assignee
//! (`config/assignee.rs`), estimate (`config/estimate.rs`), naming
//! (`crate::model::naming`), links (`crate::link`), recur (`crate::recur`),
//! rules (`rules/mod.rs`), comments (`config/comments.rs`), and the literal a
//! field's `enum`, `default` and `examples` write (`config/field_literal.rs`).

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::body::content::ContentConfig;
use crate::body::headers::HeadersConfig;
use crate::config::collect::CollectorSpec;
use crate::config::dicts::Dicts;
use crate::config::estimate::EstimateConfig;
use crate::config::field_literal::FieldLiteral;
use crate::config::field_names::enum_key;
use crate::config::priority::PriorityConfig;
use crate::config::required::Requirement;
use crate::config::roots::{DeriveConfig, RootSpec};
use crate::config::serialize_labels;
use crate::config::status::Legend;
use crate::config::value_type::{DeclaredType, Shape};
use crate::model::field_descriptor::canonical_text;
use crate::model::numeric::NumericField;
use crate::problem::Problem;
use crate::suggest::Unknown;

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
    /// The difficulty scale and its labeled anchors or bands.
    pub difficulty: NumericField,
    /// Allowed values, default and requirement for `kind` and for each
    /// `x-<ns>` extension field, keyed by field name. Any other key fails
    /// config load.
    pub fields: BTreeMap<String, FieldConfig>,
    /// Field names the project retired. A terminal task may still write one,
    /// and the loader drops its value; an open task that writes one fails.
    pub retired: RetiredConfig,
    /// How `mt` reads a record type that doesn't write `additionalProperties`.
    pub schema: crate::config::tasks_schema::SchemaConfig,
    /// Which actors `assignee:` may name, and whether a task must carry one.
    pub assignee: crate::config::assignee::AssigneeConfig,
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
            difficulty: NumericField::default(),
            fields: BTreeMap::new(),
            retired: RetiredConfig::default(),
            schema: crate::config::tasks_schema::SchemaConfig::default(),
            assignee: crate::config::assignee::AssigneeConfig::default(),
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
            example: None,
        }
    }
}

/// Field names a project retired: an allow-list for terminal tasks.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct RetiredConfig {
    /// Names a terminal task may still write. A core field, and a name
    /// `[tasks.fields]` declares, cannot be retired.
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

/// Optional tag allow-list.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct TagsConfig {
    /// Allowed tag names. Empty accepts any tag. The loader derives folder tags
    /// again on every load, and a moved file then gets its new folder's tags.
    /// An entry `@<dict>` stands for every entry of `[dicts.<dict>]`.
    // `expand_dict_refs` expands the `@<dict>` entries at config load.
    pub allowed: Vec<String>,
    /// A filter that selects the tasks held to `allowed`. Absent means
    /// `!terminal`, and a closed task then keeps a tag dropped from the list.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values_when: Option<String>,
}

/// Expand every `@<dict>` reference in `[tasks.tags] allowed` and each
/// `[tasks.fields.<name>] type`'s `enum` against `dicts`, in place. Run once, at
/// config load (`crate::config::layers::build_config`), after `[dicts]`
/// itself has compiled, never per task. Every downstream reader (validation,
/// `mt add` slot completion, the generated schema) then sees a plain,
/// already-resolved list, and each one works from that list alone.
///
/// A `@`-prefixed entry always names a dictionary, the same sigil `mt ls`
/// reads as a view reference. A literal tag or field value that itself starts
/// with `@` fails the load when it does not resolve, exactly like a misspelled
/// dict name (see [`expand_list`]). A list may mix literal entries
/// and `@<dict>` references freely. The result is their union in declaration
/// order, deduplicated (first occurrence wins). A referenced dictionary
/// contributes its own entries in the dictionary's own (alphabetical) order,
/// since [`Dicts`] carries no declaration order of its own to preserve.
///
/// # Errors
/// One message per unknown dictionary name referenced, each carrying a
/// nearest-match suggestion, joined one per line.
pub(crate) fn expand_dict_refs(tasks: &mut TasksConfig, dicts: &Dicts) -> Result<(), Problem> {
    let mut problems = Vec::new();
    if let Err(msg) = expand_list(&mut tasks.tags.allowed, None, dicts, "tasks.tags.allowed") {
        problems.push(msg);
    }
    for (name, field) in &mut tasks.fields {
        let ty = field.ty.ty().clone();
        let label = format!("tasks.fields.{name}.{}", enum_key(&ty));
        let mut values = ty.entry_type().unwrap_or(&ty).constraints().enum_literals();
        if values.is_empty() {
            continue;
        }
        if let Err(msg) = expand_list(&mut values, Some(&ty), dicts, &label) {
            problems.push(msg);
            continue;
        }
        let entries: Vec<Value> = values.iter().map(literal_value).collect();
        field
            .ty
            .ty_mut()
            .entry_constraints_mut()
            .insert("enum", Value::Array(entries));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Problem::join(problems))
    }
}

/// One entry of an `enum`/`allowed` list, as [`expand_list`] reads it. The two
/// lists differ only in what an entry is: a tag is text, and a field's value is
/// the literal its `type` spells.
trait ListEntry: Clone {
    /// The dictionary an `@<dict>` entry references, or `None` for a literal.
    fn dict_name(&self) -> Option<&str>;

    /// The text two entries deduplicate by, or `None` when the entry cannot be
    /// one of the list's values and so keeps its place.
    fn key(&self, ty: Option<&Shape>) -> Option<String>;

    /// The entry a dictionary's `value` becomes.
    fn from_dict(value: &str) -> Self;
}

impl ListEntry for String {
    fn dict_name(&self) -> Option<&str> {
        self.strip_prefix('@')
    }

    fn key(&self, _ty: Option<&Shape>) -> Option<String> {
        Some(self.clone())
    }

    fn from_dict(value: &str) -> Self {
        value.to_owned()
    }
}

impl ListEntry for FieldLiteral {
    fn dict_name(&self) -> Option<&str> {
        self.dict_ref()
    }

    fn key(&self, ty: Option<&Shape>) -> Option<String> {
        canonical_text(ty?, self)
    }

    fn from_dict(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

/// Expand one `enum`/`allowed` list in place against `dicts`. A `@<dict>`
/// entry becomes that dictionary's entries, a literal entry stays as-is, and
/// the result keeps the first occurrence of each value.
/// `label` names the list in an error message (`tasks.tags.allowed`,
/// `tasks.fields.x-kind.type.enum`), and `ty` is the field's type, which an
/// `enum` entry reads and a tag list ignores.
fn expand_list<T: ListEntry>(
    list: &mut Vec<T>,
    ty: Option<&Shape>,
    dicts: &Dicts,
    label: &str,
) -> Result<(), Problem> {
    let mut out = Vec::with_capacity(list.len());
    let mut seen: HashSet<String> = HashSet::new();
    let mut problems = Vec::new();
    for entry in list.iter() {
        let Some(name) = entry.dict_name() else {
            if entry.key(ty).is_none_or(|key| seen.insert(key)) {
                out.push(entry.clone());
            }
            continue;
        };
        let Some(dict) = dicts.get(name) else {
            problems.push(unknown_dict(label, name, dicts));
            continue;
        };
        for value in dict.entries() {
            let entry = T::from_dict(value);
            if entry.key(ty).is_none_or(|key| seen.insert(key)) {
                out.push(entry);
            }
        }
    }
    if problems.is_empty() {
        *list = out;
        Ok(())
    } else {
        Err(Problem::join(problems))
    }
}

/// One literal as the `enum` entry that spells it, the inverse of
/// [`Constraints::enum_literals`](crate::config::value_type::Constraints::enum_literals).
pub(crate) fn literal_value(literal: &FieldLiteral) -> Value {
    match literal {
        FieldLiteral::Str(text) => Value::String(text.clone()),
        FieldLiteral::Int(num) => Value::from(*num),
        FieldLiteral::Float(num) => Value::from(*num),
        FieldLiteral::Bool(flag) => Value::Bool(*flag),
    }
}

/// The problem an unknown `@<dict>` name draws, with the nearest known name.
fn unknown_dict(label: &str, name: &str, dicts: &Dicts) -> Problem {
    let known: Vec<String> = dicts.names().map(ToOwned::to_owned).collect();
    Problem::new(format!(
        "{label}: unknown dict: {}",
        crate::config::quote(name)
    ))
    .with(Unknown::among(name, known.iter().map(String::as_str)))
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
