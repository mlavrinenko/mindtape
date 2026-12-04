//! Reading one dictionary source file: `.txt` values or `.toml` records.
//!
//! [`read_items`] picks the format from the path's extension, parses the text,
//! and reports each refusal with the dictionary and the file. A `.txt` file
//! holds one value per line. A `.toml` file holds `[[items]]` tables: a
//! `value` string plus one key per property. A property is a string, a number,
//! a boolean, or a list of strings.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::dicts::DictValue;

/// One item as a source declares it, before `case` normalization.
#[derive(Debug, Clone)]
pub(super) struct SourceItem {
    /// The item's value, as written.
    pub(super) value: String,
    /// Its properties, sorted by name.
    pub(super) properties: BTreeMap<String, DictValue>,
}

/// Read the text `path` held into the items of `dicts.<name>.path`.
///
/// # Errors
/// Returns one message for a refusal. The message holds the dictionary, the
/// path and the record. The refusals are an extension other than `.txt` or
/// `.toml`, a TOML parse error, a missing or non-string `value`, and a
/// property outside the four allowed types.
pub(super) fn read_items(name: &str, path: &Path, text: &str) -> Result<Vec<SourceItem>, String> {
    match path.extension().and_then(std::ffi::OsStr::to_str) {
        Some("toml") => parse_toml(name, path, text),
        Some("txt") => Ok(parse_text(text)),
        _ => Err(format!(
            "dicts.{name}.path: expected a .txt or .toml file: {}",
            super::quote(&crate::display_path(path))
        )),
    }
}

/// Read one `.txt` file's text: values one per line, blank lines and `#`
/// comment lines skipped, each value trimmed.
pub(super) fn parse_text(text: &str) -> Vec<SourceItem> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|value| SourceItem {
            value: value.to_owned(),
            properties: BTreeMap::new(),
        })
        .collect()
}

/// The `[[items]]` records a `.toml` file holds.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct ItemFile {
    /// The file's records, in file order.
    items: Vec<toml::Table>,
}

/// Read one `.toml` file's text into records.
fn parse_toml(name: &str, path: &Path, text: &str) -> Result<Vec<SourceItem>, String> {
    let display = crate::display_path(path);
    let file: ItemFile = toml::from_str(text).map_err(|err| {
        format!(
            "dicts.{name}.path: can't parse: {}: {}",
            super::quote(&display),
            err.message()
        )
    })?;
    file.items
        .into_iter()
        .enumerate()
        .map(|(index, table)| record(name, &display, index + 1, table))
        .collect()
}

/// One `[[items]]` table: its `value` plus every other key as a property.
fn record(
    name: &str,
    display: &str,
    number: usize,
    mut table: toml::Table,
) -> Result<SourceItem, String> {
    let prefix = format!(
        "dicts.{name}.path: {}: item {number}",
        super::quote(display)
    );
    let raw = table
        .remove("value")
        .ok_or_else(|| format!("{prefix}: no value"))?;
    let value = raw
        .as_str()
        .ok_or_else(|| format!("{prefix}: value: takes a string, got {}", raw.type_str()))?
        .to_owned();
    let mut properties = BTreeMap::new();
    for (property, raw) in table {
        let parsed =
            property_value(&property, &raw).map_err(|message| format!("{prefix}: {message}"))?;
        properties.insert(property, parsed);
    }
    Ok(SourceItem { value, properties })
}

/// One property's `.toml` value as a [`DictValue`].
fn property_value(property: &str, raw: &toml::Value) -> Result<DictValue, String> {
    match raw {
        toml::Value::String(text) => Ok(DictValue::String(text.clone())),
        toml::Value::Integer(number) => Ok(DictValue::Number((*number).into())),
        toml::Value::Float(number) => serde_json::Number::from_f64(*number)
            .map(DictValue::Number)
            .ok_or_else(|| {
                format!(
                    "property {}: takes a finite number, got {number}",
                    super::quote(property)
                )
            }),
        toml::Value::Boolean(flag) => Ok(DictValue::Bool(*flag)),
        toml::Value::Array(values) => list(property, values),
        other => Err(format!(
            "property {}: takes a string, number, boolean or list of strings, got {}",
            super::quote(property),
            other.type_str()
        )),
    }
}

/// A property's array as a list of strings.
fn list(property: &str, values: &[toml::Value]) -> Result<DictValue, String> {
    let mut strings = Vec::with_capacity(values.len());
    for value in values {
        match value {
            toml::Value::String(text) => strings.push(text.clone()),
            other => {
                return Err(format!(
                    "property {}: takes a list of strings, got a list with {}",
                    super::quote(property),
                    other.type_str()
                ));
            }
        }
    }
    Ok(DictValue::List(strings))
}
