//! `add` support: value sources, template resolution, describe/list output.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use mindtape::{Config, LinkValue, RawValue, SlotSpec};
use serde::Serialize;

use crate::cmd::add::yaml_values;
use crate::cmd::add::yaml_values::LinkFields;
use crate::cmd::schema::DESCRIBE;
use crate::diag::{Diag, Hint};
use crate::render::envelope::Envelope;

pub(crate) use super::values_ops::written;
use super::values_ops::written_list;
pub use super::values_ops::{Collected, collect_values, reject_unknown_keys};

type Result<T> = std::result::Result<T, Diag>;

/// Built-in default task template, used when no `task.typ` turns up under the
/// configured template dirs.
pub const BUILTIN_TASK: &str = include_str!("templates/task.typ");

/// How `describe` renders a template's slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescribeFormat {
    /// One human-readable line per slot.
    Text,
    /// A `$schema` envelope whose `slots` hold a slot object each.
    Json,
}

impl DescribeFormat {
    /// Parse the `--describe[=FORMAT]` value.
    ///
    /// # Errors
    /// Returns an error for an unknown format.
    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            other => Err(Diag::usage("unknown describe format")
                .value(other)
                .hint(Hint::new("use text or json"))),
        }
    }
}

/// Read a template by stem from the configured dirs, falling back to the
/// built-in `task` template.
///
/// # Errors
/// Returns an error when a named template is absent and is not the built-in.
pub fn resolve_template(config: &Config, root: &Path, name: &str) -> Result<String> {
    if let Some(path) = template_path(config, root, name) {
        return std::fs::read_to_string(&path).map_err(|err| Diag::cannot_read(&path, &err));
    }
    if name == mindtape::config::add_hooks::BUILTIN_TEMPLATE {
        return Ok(BUILTIN_TASK.to_owned());
    }
    Err(unknown_template(config, root, name))
}

/// The refusal for a missing template: the nearest template when one is close,
/// else where to list them.
fn unknown_template(config: &Config, root: &Path, name: &str) -> Diag {
    let names = list_templates(config, root);
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    crate::diag::unknown_name(
        "unknown template",
        name,
        &known,
        &["templates"],
        "to see the templates",
    )
}

/// The file template `name` resolves to: the first configured dir holding
/// `<name>.typ`. `None` when no dir does, which for `task` means the built-in.
#[must_use]
pub fn template_path(config: &Config, root: &Path, name: &str) -> Option<std::path::PathBuf> {
    (config.templates.dirs.iter())
        .map(|dir| root.join(dir).join(format!("{name}.typ")))
        .find(|path| path.is_file())
}

/// Available template stems: every `*.typ` under the configured dirs plus the
/// built-in `task`, deduplicated and sorted. `mt templates` lists them,
/// and the function delegates to the library list the `[[on.add]]` validator
/// reads, so the two cannot drift.
#[must_use]
pub fn list_templates(config: &Config, root: &Path) -> Vec<String> {
    mindtape::config::add_hooks::template_names(config, root)
}

pub(super) fn read_source(source: &str) -> Result<String> {
    if source == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| Diag::failed("can't read values from stdin").io(&err))?;
        return Ok(text);
    }
    std::fs::read_to_string(source)
        .map_err(|err| Diag::failed("can't read values").value(source).io(&err))
}

/// Parse one `-f/--values` source into a key -> (value or explicit unset)
/// patch. Dispatch is per source: `.yaml`/`.yml` and `.json` extensions pick
/// their parser outright. Stdin (`-`) and any other extension sniff the content
/// instead, since neither carries a filename extension to trust.
pub(super) fn parse_source(source: &str, text: &str) -> Result<BTreeMap<String, Option<RawValue>>> {
    if source == "-" {
        return parse_sniffed_source(source, text);
    }
    match Path::new(source).extension().and_then(|ext| ext.to_str()) {
        Some("yaml" | "yml") => parse_yaml_source(source, text),
        Some("json") => parse_json_source(source, text),
        _ => parse_sniffed_source(source, text),
    }
}

/// Sniff JSON or YAML from the content. A leading `{`/`[` goes to JSON first,
/// retrying YAML only if that fails (a YAML flow-mapping edge case). Anything
/// else goes straight to YAML. When both attempts fail, the JSON parse error
/// wins. The leading brace or bracket was a strong signal of intent, and
/// re-reading the same malformed bytes as YAML produces the more confusing of
/// the two errors.
fn parse_sniffed_source(source: &str, text: &str) -> Result<BTreeMap<String, Option<RawValue>>> {
    if !looks_like_json(text) {
        return parse_yaml_source(source, text);
    }
    match parse_json_source(source, text) {
        Ok(map) => Ok(map),
        Err(json_err) => parse_yaml_source(source, text).map_err(|_| json_err),
    }
}

fn looks_like_json(text: &str) -> bool {
    matches!(text.trim_start().as_bytes().first(), Some(b'{' | b'['))
}

fn parse_json_source(source: &str, text: &str) -> Result<BTreeMap<String, Option<RawValue>>> {
    let parsed: serde_json::Value = serde_json::from_str(text)
        .map_err(|err| Diag::failed("can't parse JSON").value(source).cause(&err))?;
    let object = parsed
        .as_object()
        .ok_or_else(|| Diag::usage("values must be a JSON object").value(source))?;
    let mut out = BTreeMap::new();
    for (key, value) in object {
        out.insert(key.clone(), json_to_raw(key, value)?);
    }
    Ok(out)
}

fn parse_yaml_source(source: &str, text: &str) -> Result<BTreeMap<String, Option<RawValue>>> {
    yaml_values::parse_mapping(text, Some(source))
}

/// Read a task title from raw stdin text: the first non-blank line, trimmed.
/// A title is single-line, so trailing lines don't matter. Returns `None` when
/// every line is blank.
#[must_use]
pub fn stdin_title(raw: &str) -> Option<String> {
    raw.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToOwned::to_owned)
}

/// The environment variable that fills slot `name`: `MINDTAPE_ADD_` plus the
/// upper-cased name with `-` turned into `_` (so `depends-on` reads
/// `MINDTAPE_ADD_DEPENDS_ON`).
#[must_use]
pub fn env_var_name(slot: &str) -> String {
    format!("MINDTAPE_ADD_{}", slot.to_uppercase().replace('-', "_"))
}

/// Fill each slot left unset by `--set`/`-f` from its environment variable
/// through `lookup`: the declared `env` name when the slot declares one, else
/// the implicit `MINDTAPE_ADD_*` variable. Values are strings (coerced to the
/// slot kind by `fill`, like `--set`). The layer skips a blank value and
/// ignores unknown env keys, which keeps the mapping unambiguous.
pub fn layer_env(
    values: &mut BTreeMap<String, RawValue>,
    specs: &[SlotSpec],
    lookup: impl Fn(&str) -> Option<String>,
) {
    for spec in specs {
        if values.contains_key(&spec.name) {
            continue;
        }
        let key = match &spec.env {
            Some(var) => var.clone(),
            None => env_var_name(&spec.name),
        };
        if let Some(value) = lookup(&key)
            && !value.trim().is_empty()
        {
            values.insert(spec.name.clone(), RawValue::Str(value));
        }
    }
}

fn json_to_raw(key: &str, value: &serde_json::Value) -> Result<Option<RawValue>> {
    let raw = match value {
        serde_json::Value::Null => return Ok(None),
        serde_json::Value::String(text) => RawValue::Str(text.clone()),
        serde_json::Value::Bool(flag) => RawValue::Bool(*flag),
        serde_json::Value::Number(num) => num.as_i64().map_or_else(
            || RawValue::Float(num.as_f64().unwrap_or_default()),
            RawValue::Int,
        ),
        serde_json::Value::Array(items) if items.iter().any(serde_json::Value::is_object) => {
            if !items.iter().all(serde_json::Value::is_object) {
                return Err(Diag::usage("list items must be strings or link mappings").value(key));
            }
            let links: Result<Vec<LinkValue>> =
                items.iter().map(|item| json_link(key, item)).collect();
            RawValue::Links(links?)
        }
        serde_json::Value::Array(items) => {
            let mut list = Vec::with_capacity(items.len());
            for item in items {
                let text = item
                    .as_str()
                    .ok_or_else(|| Diag::usage("list items must be strings").value(key))?;
                list.push(text.to_owned());
            }
            RawValue::List(list)
        }
        serde_json::Value::Object(_) => {
            return Err(Diag::usage("nested objects are unsupported").value(key));
        }
    };
    Ok(Some(raw))
}

fn json_link(key: &str, value: &serde_json::Value) -> Result<LinkValue> {
    let object = value
        .as_object()
        .ok_or_else(|| Diag::usage("list items must be strings or link mappings").value(key))?;
    let mut fields = LinkFields::default();
    for (name, value) in object {
        let text = match value {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) => Some(text.clone()),
            _ => {
                return Err(Diag::usage("a link field must be a string")
                    .value(name)
                    .context("in slot", key));
            }
        };
        fields.set(key, name, text)?;
    }
    fields.finish(key)
}

/// Render a template's slots for `--describe`.
///
/// # Errors
/// Returns an error only when JSON serialization fails.
#[cfg(test)]
pub fn describe(specs: &[SlotSpec], format: DescribeFormat) -> Result<String> {
    describe_with(&[], specs, format)
}

/// The slot description plus the project's `[[on.add]]` hooks, which `mt add`
/// applies to the filed task after the fill.
pub fn describe_for(config: &Config, specs: &[SlotSpec], format: DescribeFormat) -> Result<String> {
    let hooks: Vec<&mindtape::config::add_hooks::AddHook> = config.on.add.iter().collect();
    describe_with(&hooks, specs, format)
}

fn describe_with(
    hooks: &[&mindtape::config::add_hooks::AddHook],
    specs: &[SlotSpec],
    format: DescribeFormat,
) -> Result<String> {
    match format {
        DescribeFormat::Text => Ok(describe_text(specs, hooks)),
        DescribeFormat::Json => describe_json(specs, hooks),
    }
}

fn describe_text(specs: &[SlotSpec], hooks: &[&mindtape::config::add_hooks::AddHook]) -> String {
    let mut lines = Vec::new();
    if !hooks.is_empty() && !specs.is_empty() {
        lines.push("slots".to_owned());
    }
    for spec in specs {
        let need = if spec.required && spec.default.is_none() {
            "required"
        } else {
            "optional"
        };
        let mut line = format!("{}  {}  {need}", spec.name, spec.kind.as_str());
        if let Some(choices) = &spec.choices {
            line.push_str(&format!("  one of: {}", written(choices)));
        }
        if let Some(env) = &spec.env {
            line.push_str(&format!("  env: {env}"));
        }
        if let Some(default) = &spec.default {
            line.push_str(&format!("  = {default}"));
        }
        if let Some(prompt) = &spec.prompt {
            line.push_str(&format!("  # {prompt}"));
        }
        if let Some(example) = example_of(spec) {
            line.push_str(&format!(
                "\n    e.g. {}",
                example.replace('\n', "\n         ")
            ));
        }
        lines.push(line);
    }
    if !hooks.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push("hooks".to_owned());
    }
    for hook in hooks {
        let name = hook.name.as_deref().unwrap_or("-");
        let when = if hook.when.is_empty() {
            "-"
        } else {
            hook.when.as_str()
        };
        let actions: Vec<String> = hook.actions.iter().map(action_summary).collect();
        lines.push(format!("{name}  {when}  {}", actions.join(", ")));
    }
    lines.join("\n")
}

/// One hook value as TOML spells it in the config.
fn add_value(value: &mindtape::config::add_hooks::AddValue) -> String {
    use mindtape::config::add_hooks::AddValue;
    match value {
        AddValue::Text(text) => format!("{text:?}"),
        AddValue::Int(number) => number.to_string(),
        AddValue::Float(number) => mindtape::format_num(*number),
        AddValue::Bool(flag) => flag.to_string(),
        AddValue::List(items) => format!("{items:?}"),
    }
}

/// One hook action as the one-line description `mt add --describe` prints.
pub(crate) fn action_summary(action: &mindtape::config::add_hooks::AddAction) -> String {
    use mindtape::config::add_hooks::DirValue;
    let mut parts = Vec::new();
    if !action.set.is_empty() {
        let fields: Vec<String> = action
            .set
            .iter()
            .map(|(name, value)| format!("{name} = {}", add_value(value)))
            .collect();
        parts.push(format!("set {{ {} }}", fields.join(", ")));
    }
    if !action.append.is_empty() {
        let fields: Vec<String> = action
            .append
            .iter()
            .map(|(name, items)| format!("{name} = {items:?}"))
            .collect();
        parts.push(format!("append {{ {} }}", fields.join(", ")));
    }
    if let Some(derive) = &action.derive {
        parts.push(derive_summary(derive));
    }
    if let Some(dir) = &action.dir {
        parts.push(match dir {
            DirValue::Path(text) => format!("dir = {text:?}"),
            DirValue::Derived { derive } => format!("dir via {}:{}", derive.typst, derive.function),
        });
    }
    parts.join(", ")
}

/// One `derive` action as `--describe` prints it, naming the function.
fn derive_summary(derive: &mindtape::config::add_hooks::DeriveAction) -> String {
    let field = derive.field.as_deref().unwrap_or("-");
    format!("derive {field} via {}:{}", derive.typst, derive.function)
}

/// A slot's example as a caller would type it: a string's or raw block's
/// text, else the literal's source. `--describe` and the editor scaffold both
/// read it here, so the two show one example.
pub(crate) fn example_of(spec: &SlotSpec) -> Option<&str> {
    spec.example_string.as_deref().or(spec.example.as_deref())
}

/// The object `mt add --describe=json` prints: the template's slots, each with its kind, default and choices, and the project's `[[on.add]]` hooks.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct DescribePayload {
    /// The template's slots, in declaration order.
    pub slots: Vec<SlotJson>,
    /// The project's `[[on.add]]` hooks, in merged order.
    pub hooks: Vec<HookJson>,
}

/// One `[[on.add]]` hook as `--describe=json` prints it.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct HookJson {
    /// The hook's name, or `null` when unnamed.
    pub name: Option<String>,
    /// Its `when`, or the empty string when it fires every add.
    pub when: String,
    /// Each action, in the one-line form the text output uses.
    pub actions: Vec<String>,
}

impl HookJson {
    fn new(hook: &mindtape::config::add_hooks::AddHook) -> Self {
        Self {
            name: hook.name.clone(),
            when: hook.when.clone(),
            actions: hook.actions.iter().map(action_summary).collect(),
        }
    }
}

/// One template slot.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct SlotJson {
    /// The slot's name.
    pub name: String,
    /// Its value kind, such as `string` or `choice`.
    pub kind: String,
    /// Whether the caller must supply a value when the default is absent.
    pub required: bool,
    /// The default expression's source, or `null`.
    pub default: Option<String>,
    /// A sample value, or `null`.
    pub example: Option<String>,
    /// The prompt the editor and `--describe` show, or `null`.
    pub prompt: Option<String>,
    /// The environment variable the slot reads, or `null`.
    pub env: Option<String>,
    /// The values a `choice` slot accepts, each as the template wrote it, or
    /// `null`.
    pub choices: Option<Vec<String>>,
}

impl SlotJson {
    /// One slot as its JSON shape.
    fn new(spec: &SlotSpec) -> Self {
        Self {
            name: spec.name.clone(),
            kind: spec.kind.as_str().to_owned(),
            required: spec.required && spec.default.is_none(),
            default: spec.default.clone(),
            example: example_of(spec).map(ToOwned::to_owned),
            prompt: spec.prompt.clone(),
            env: spec.env.clone(),
            choices: spec.choices.as_deref().map(written_list),
        }
    }
}

fn describe_json(
    specs: &[SlotSpec],
    hooks: &[&mindtape::config::add_hooks::AddHook],
) -> Result<String> {
    let payload = DescribePayload {
        slots: specs.iter().map(SlotJson::new).collect(),
        hooks: hooks.iter().map(|hook| HookJson::new(hook)).collect(),
    };
    serde_json::to_string_pretty(&Envelope::new(DESCRIBE, payload))
        .map_err(|err| Diag::failed("can't serialize the slot description").cause(&err))
}

/// Slugify `text` into a filename stem: `mindtape::slug_from_title`'s rule,
/// shared with `mt import` so both mint identical stems from an identical
/// title.
#[must_use]
pub fn slug(text: &str) -> String {
    mindtape::slug_from_title(text)
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "values_tests_ops.rs"]
mod tests_ops;

#[cfg(test)]
#[path = "values_tests_env.rs"]
mod tests_env;

#[cfg(test)]
#[path = "values_tests_templates.rs"]
mod tests_templates;
