//! `mt config show --resolved` checks the merged config's keys against the
//! schema `mt schema` writes.
//!
//! [`load_config_checked`] merges the layers, and [`refuse_unknown`] walks the
//! merged document against the JSON Schema generated from
//! [`crate::config::Config`]. An unknown key fails before the typed build. The
//! schema is [`crate::config::schema::config_schema`], the same one
//! [`crate::config_schema_json`] stamps for `mt schema`, so a new config key
//! reaches this check with no second list.
//!
//! The walk follows `$ref`, `properties`, `additionalProperties`, `items` and
//! the `oneOf` / `anyOf` / `allOf` branches that can hold a table or an array.
//! It refuses a key only when every branch refuses it, so a key that one shape
//! of an untagged enum accepts stays legal.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::config::ConfigError;
use crate::config::layers::{Layer, build_typed, discover_layers_with_xdg, merge_doc, name_file};
use crate::config::locate::Provenance;
use crate::config::schema::config_schema;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// `root`'s config for `mt config show --resolved`: the same layers
/// [`crate::load_config_layered`] reads, with every key checked against the
/// schema `mt schema` writes before the typed build.
///
/// # Errors
/// As [`crate::load_config_layered`], and an unknown key outside the config
/// schema's properties. The error reports the file, the line and the key, and
/// hints the nearest known key.
pub fn load_config_checked(root: &Path) -> Result<crate::config::Config, ConfigError> {
    let layers = discover_layers_with_xdg(
        root,
        dirs::home_dir().as_deref(),
        crate::loader::app_dirs::config_home().as_deref(),
    );
    let config = build_checked(&layers, root)?;
    crate::config::roots::validate_task_sources(&config, root)
        .map_err(|err| name_file(err, &config.provenance, root))?;
    Ok(config)
}

/// [`load_config_checked`]'s build: merge the layers, refuse a key the schema
/// carries no property for, then deserialize the typed config.
fn build_checked(layers: &[Layer], root: &Path) -> Result<crate::config::Config, ConfigError> {
    let merged = merge_doc(
        layers,
        root,
        crate::config::pack_sources::cache_root().as_deref(),
    )?;
    let sources = Provenance::new(merged.sources);
    refuse_unknown(&merged.table, &sources)?;
    let (config, _rule_origins) = build_typed(
        merged.table,
        (merged.rule_origins, merged.collector_origins),
        layers,
        root,
        &sources,
    )
    .map_err(|err| name_file(err, &sources, root))?;
    Ok(config)
}

/// One key a merged config writes that the config schema carries no property
/// for.
pub(crate) struct UnknownKey {
    /// The dotted TOML path, with `[<i>]` for an entry of an array of tables.
    path: String,
    /// The refusal, led by ``unknown key: `<path>` ``.
    problem: Problem,
}

/// Refuse every key in `doc` outside the config schema's properties. Each
/// problem takes the place of its own key in the layer or pack that declared
/// it.
///
/// # Errors
/// Returns [`ConfigError::Invalid`] naming each unknown key. A key with a close
/// known property gets a did-you-mean hint, and a top-level key with no close
/// match gets the `[dicts.<name>]` spelling.
pub(crate) fn refuse_unknown(doc: &toml::Table, sources: &Provenance) -> Result<(), ConfigError> {
    let unknown = unknown_keys(doc);
    if unknown.is_empty() {
        return Ok(());
    }
    let places = unknown
        .iter()
        .map(|key| sources.place_of_key(&key.path))
        .collect();
    Err(ConfigError::Invalid {
        problems: unknown.into_iter().map(|key| key.problem).collect(),
        places,
    })
}

/// Every key in `doc` outside the config schema's properties, in the merged
/// table's key order.
pub(crate) fn unknown_keys(doc: &toml::Table) -> Vec<UnknownKey> {
    let root = config_schema().as_value();
    let mut unknown = Vec::new();
    let shape = Shape::of(root, root, Kind::Table, &mut Vec::new());
    walk_table(doc, &shape, "", &mut unknown);
    add_dictionary_hints(root, &mut unknown);
    unknown
}

/// The kind of value the walk reads a schema branch for. The walk reads a
/// table and an array, and skips every scalar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A TOML table, which the schema calls an object.
    Table,
    /// A TOML array.
    Array,
}

/// What one schema node accepts of an instance of one [`Kind`].
#[derive(Default)]
struct Shape<'a> {
    /// The properties the node accepts, with each one's schema.
    props: BTreeMap<&'a str, Vec<&'a Value>>,
    /// The schemas that check a key outside `props`.
    extra: Vec<&'a Value>,
    /// The schemas that check an array entry.
    items: Vec<&'a Value>,
    /// Whether a key outside `props` may appear.
    open: bool,
    /// Whether the schema rejects a key outside its own `properties`.
    closed: bool,
    /// Whether some schema the walk read can describe this instance.
    applicable: bool,
}

impl<'a> Shape<'a> {
    /// The shape of `node` for an instance of `kind`. `root` holds the
    /// `$defs` a `$ref` names, and `seen` ends a reference cycle.
    fn of(root: &'a Value, node: &'a Value, kind: Kind, seen: &mut Vec<&'a str>) -> Self {
        let Some(map) = node.as_object() else {
            return Self::default();
        };
        if !applies(map, kind) {
            return Self::default();
        }
        let mut shape = Self::default();
        shape.read(root, map, kind, seen);
        shape
    }

    /// Read `map` into `self`: its reference, properties, extra schema, items
    /// and the branches that apply to `kind`.
    fn read(
        &mut self,
        root: &'a Value,
        map: &'a serde_json::Map<String, Value>,
        kind: Kind,
        seen: &mut Vec<&'a str>,
    ) {
        let reference = map.get("$ref").and_then(Value::as_str);
        if let Some(name) = reference.and_then(def_name)
            && !seen.contains(&name)
            && let Some(def) = root.get("$defs").and_then(|defs| defs.get(name))
        {
            seen.push(name);
            self.merge(Self::of(root, def, kind, seen));
            seen.pop();
        }
        self.read_properties(map);
        self.read_extra(map);
        self.read_items(map);
        let branches = self.read_branches(root, map, kind, seen);
        if reference.is_none() && !branches && !map.contains_key("additionalProperties") {
            self.open = true;
        }
    }

    /// Take each name in `properties`, with the schema its value meets.
    fn read_properties(&mut self, map: &'a serde_json::Map<String, Value>) {
        let props = map.get("properties").and_then(Value::as_object);
        for (name, schema) in props.into_iter().flatten() {
            self.props.entry(name.as_str()).or_default().push(schema);
        }
    }

    /// Read the node's own `additionalProperties`. A schema there admits and
    /// checks a key outside `properties`, `true` admits any key, and `false`
    /// forbids them.
    fn read_extra(&mut self, map: &'a serde_json::Map<String, Value>) {
        match map.get("additionalProperties") {
            Some(Value::Bool(true)) => self.open = true,
            Some(Value::Bool(false)) => self.closed = true,
            Some(schema @ Value::Object(_)) => self.extra.push(schema),
            _ => {}
        }
    }

    /// Take the schema of each array entry.
    fn read_items(&mut self, map: &'a serde_json::Map<String, Value>) {
        match map.get("items") {
            Some(item @ Value::Object(_)) => self.items.push(item),
            Some(Value::Array(items)) => self.items.extend(items.iter()),
            _ => {}
        }
    }

    /// Merge the shape of every branch under a `oneOf`, `anyOf` or `allOf`.
    /// When the node itself sets `additionalProperties: false`, that keyword
    /// governs its keys and this check skips the branches. The return says
    /// whether the node lists any branch.
    fn read_branches(
        &mut self,
        root: &'a Value,
        map: &'a serde_json::Map<String, Value>,
        kind: Kind,
        seen: &mut Vec<&'a str>,
    ) -> bool {
        let own_closed = matches!(map.get("additionalProperties"), Some(Value::Bool(false)));
        let mut found = false;
        for keyword in ["oneOf", "anyOf", "allOf"] {
            let branches = map.get(keyword).and_then(Value::as_array);
            for branch in branches.into_iter().flatten() {
                found = true;
                if !own_closed {
                    self.merge(Self::of(root, branch, kind, seen));
                }
            }
        }
        found
    }

    /// Take `other` into `self`: its names, schemas and flags.
    fn merge(&mut self, other: Self) {
        for (name, schemas) in other.props {
            self.props.entry(name).or_default().extend(schemas);
        }
        self.extra.extend(other.extra);
        self.items.extend(other.items);
        self.open |= other.open;
        self.closed |= other.closed;
        self.applicable |= other.applicable;
    }

    /// The shape of the value under `schemas`, for an instance of `kind`.
    fn from(schemas: &[&'a Value], kind: Kind) -> Self {
        let root = config_schema().as_value();
        let mut shape = Self::default();
        for schema in schemas {
            if schema.as_object().is_some_and(|map| applies(map, kind)) {
                shape.applicable = true;
                shape.merge(Self::of(root, schema, kind, &mut Vec::new()));
            }
        }
        shape
    }

    /// The schemas that check `name`'s value, or `None` when the key is
    /// unknown.
    fn allowed(&self, name: &str) -> Option<&[&'a Value]> {
        if let Some(schemas) = self.props.get(name) {
            return Some(schemas);
        }
        if self.closed {
            return None;
        }
        if self.open {
            return Some(&[]);
        }
        (!self.extra.is_empty()).then_some(self.extra.as_slice())
    }
}

/// Whether `map` describes an instance of `kind`.
fn applies(map: &serde_json::Map<String, Value>, kind: Kind) -> bool {
    let wanted = match kind {
        Kind::Table => "object",
        Kind::Array => "array",
    };
    if let Some(types) = map.get("type") {
        return types_allow(types, wanted);
    }
    if let Some(values) = map.get("enum").and_then(Value::as_array) {
        return values.iter().any(|value| matches_kind(value, kind));
    }
    if let Some(value) = map.get("const") {
        return matches_kind(value, kind);
    }
    true
}

/// Whether a `type` keyword names `wanted`, alone or as one entry of a list.
fn types_allow(types: &Value, wanted: &str) -> bool {
    match types {
        Value::String(text) => text == wanted,
        Value::Array(items) => items.iter().any(|item| item.as_str() == Some(wanted)),
        _ => true,
    }
}

/// Whether `value` is an instance of `kind`.
fn matches_kind(value: &Value, kind: Kind) -> bool {
    match kind {
        Kind::Table => value.is_object(),
        Kind::Array => value.is_array(),
    }
}

/// The name in `#/$defs/<name>`.
fn def_name(reference: &str) -> Option<&str> {
    reference.strip_prefix("#/$defs/")
}

/// Walk a table against its shape and refuse each key the shape does not
/// carry.
fn walk_table(table: &toml::Table, shape: &Shape, parent: &str, out: &mut Vec<UnknownKey>) {
    for (name, value) in table {
        let path = join_path(parent, name);
        match shape.allowed(name) {
            Some(schemas) => walk_value(value, schemas, &path, out),
            None => out.push(unknown(name, &path, shape)),
        }
    }
}

/// `parent` and `name` as one dotted TOML path.
fn join_path(parent: &str, name: &str) -> String {
    let dot = if parent.is_empty() { "" } else { "." };
    format!("{parent}{dot}{name}")
}

/// Walk a table or an array against the schemas that describe it.
fn walk_value(value: &toml::Value, schemas: &[&Value], path: &str, out: &mut Vec<UnknownKey>) {
    let kind = match value {
        toml::Value::Table(_) => Kind::Table,
        toml::Value::Array(_) => Kind::Array,
        _ => return,
    };
    let shape = Shape::from(schemas, kind);
    if !shape.applicable {
        return;
    }
    match value {
        toml::Value::Table(table) => walk_table(table, &shape, path, out),
        toml::Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                if item.is_table() || item.is_array() {
                    walk_value(item, &shape.items, &format!("{path}[{index}]"), out);
                }
            }
        }
        _ => {}
    }
}

/// The refusal of `name` at `path`, with the nearest known name when one is
/// close.
fn unknown(name: &str, path: &str, shape: &Shape) -> UnknownKey {
    let known: Vec<&str> = shape.props.keys().copied().collect();
    let problem = Problem::new(format!("unknown key: `{path}`")).with(Unknown::near(name, &known));
    UnknownKey {
        path: path.to_owned(),
        problem,
    }
}

/// Give a top-level key with no near match the dictionary spelling, since a
/// project's own vocabulary belongs under `[dicts]`.
fn add_dictionary_hints(root: &Value, unknown: &mut [UnknownKey]) {
    let has_dicts = root
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|props| props.contains_key("dicts"));
    if !has_dicts {
        return;
    }
    for key in unknown {
        let nested = key.path.contains('.') || key.path.contains('[');
        if nested || key.problem.unknown.is_some() {
            continue;
        }
        key.problem.hint = Some(format!(
            "the config schema has no `{}`; declare a dictionary as `[dicts.{}]`",
            key.path, key.path
        ));
    }
}

#[cfg(test)]
#[path = "resolved_tests.rs"]
mod tests;
