//! Reading a dictionary item's property through a declared `x-<ns>` field.
//!
//! A field whose `type.enum` references `@dicts.<name>` names a dictionary
//! item. A dotted filter name under that field reads one of the item's
//! properties: `x-assignee.roles` is the `roles` property of the item the
//! task's `x-assignee` names. A scalar property compares like a field, as in
//! `x-assignee.kind == "human"`. A list property takes `has()`, as in
//! `has(x-assignee.roles, "maintainer")`, and equality against a literal is
//! false.
//!
//! A list field reads the property of every item and joins the results, so
//! `has(x-reviewers.roles, "maintainer")` holds when any item holds the role.
//!
//! The loader checks a property name against the dictionary's shape, which
//! every item carries alike ([`Dict::property_names`]). A dotted name on a
//! field whose `enum` references no dictionary draws a hint to
//! `enum = ["@dicts.<name>"]`. A record path the declared type carries still
//! wins over a property read, so `x-goals.product.effect` keeps its meaning.

use typst_harvest::HVal;

use crate::config::{Atom, Config, Dict, DictValue};
use crate::model::Task;
use crate::model::fields::{self, FieldValue};

/// Why a dotted name under a declared `x-<ns>` field doesn't read a dictionary
/// property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The field's `enum` doesn't reference a dictionary.
    NoDictionary {
        /// The name as written.
        name: String,
        /// The declared `x-<ns>` slot the name starts with.
        root: String,
    },
    /// The field's dictionary carries no such property. `known` lists every
    /// property the dictionary's items hold.
    UnknownProperty {
        /// The name as written.
        name: String,
        /// The dictionary the field's `enum` references.
        dictionary: String,
        /// The property after the root slot.
        property: String,
        /// Every property the dictionary carries, sorted.
        known: Vec<String>,
    },
}

/// The dotted path `name` reads under its `x-<ns>` root, or `None` for a bare
/// name.
fn property(name: &str) -> Option<&str> {
    let root = fields::root_of(name);
    name.strip_prefix(root)?.strip_prefix('.')
}

/// The compiled dictionaries the declared field's `enum` references, in order.
fn field_dicts<'c>(config: &'c Config, name: &str) -> Vec<&'c Dict> {
    config
        .tasks
        .field_dicts(name)
        .into_iter()
        .filter_map(|dict| config.compiled_dicts().get(dict))
        .collect()
}

/// Every property the referenced dictionaries carry, sorted and deduplicated.
fn known_properties(dicts: &[&Dict]) -> Vec<String> {
    let mut known: Vec<String> = dicts
        .iter()
        .flat_map(|dict| dict.property_names())
        .map(str::to_owned)
        .collect();
    known.sort();
    known.dedup();
    known
}

/// Whether `name` reads a dictionary property the declared field carries.
pub(crate) fn is_property(config: &Config, name: &str) -> bool {
    refusal(config, name).is_none()
        && property(name).is_some()
        && !field_dicts(config, name).is_empty()
}

/// Why `name` cannot read a dictionary property, or `None` when it can. A
/// bare name, a carried record path and a path under a record read something
/// else and get `None`.
pub(crate) fn refusal(config: &Config, name: &str) -> Option<Refusal> {
    let property = property(name)?;
    let ty = fields::extra_type(config, name)?;
    // Only a string-valued scalar entry (or a list of them) can name a
    // dictionary item. A record leaf, a list of records, a list of lists and a
    // non-text scalar such as a date or number carry no property to read, and
    // keep the declared-type message instead.
    let scalar_entry = ty.entry_type().is_some_and(|entry| {
        !entry.is_list()
            && entry
                .atoms()
                .is_some_and(|atoms| atoms.allows(Atom::String) || atoms.allows(Atom::Path))
    });
    if fields::path_type(ty, name).is_some() || !scalar_entry {
        return None;
    }
    let dictionaries = config.tasks.field_dicts(name);
    if dictionaries.is_empty() {
        return Some(Refusal::NoDictionary {
            name: name.to_owned(),
            root: fields::root_of(name).to_owned(),
        });
    }
    let dicts = field_dicts(config, name);
    if dicts
        .iter()
        .any(|dict| dict.property_names().contains(&property))
    {
        return None;
    }
    let known = known_properties(&dicts);
    let dictionary = dictionaries
        .first()
        .map_or_else(String::new, |name| (*name).to_owned());
    Some(Refusal::UnknownProperty {
        name: name.to_owned(),
        dictionary,
        property: property.to_owned(),
        known,
    })
}

/// The property value `name` reads on `task`, or `None` when `name` is not a
/// dictionary property of a declared field. A missing item or property reads
/// [`FieldValue::Missing`].
pub(crate) fn value(task: &Task, name: &str, config: &Config) -> Option<FieldValue> {
    let property = property(name)?;
    let ty = fields::extra_type(config, name)?;
    if fields::path_type(ty, name).is_some() {
        return None;
    }
    let dicts = field_dicts(config, name);
    if dicts.is_empty() {
        return None;
    }
    let raw = task.extras.get(fields::root_of(name))?;
    Some(read(raw, property, &dicts, ty.is_list()))
}

/// Whether a dictionary property reads present on `task`, or `None` when the
/// name is not a property read.
pub(crate) fn present(task: &Task, name: &str, config: &Config) -> Option<bool> {
    value(task, name, config).map(|value| !matches!(value, FieldValue::Missing))
}

/// One field value read as `property`: a scalar item's property directly, or
/// every list item's property joined.
fn read(raw: &HVal, property: &str, dicts: &[&Dict], list: bool) -> FieldValue {
    match (raw, list) {
        (HVal::Array(items), true) => joined(items, property, dicts),
        (_, true) => FieldValue::Missing,
        (raw, false) => {
            item_property(raw, property, dicts).map_or(FieldValue::Missing, property_value)
        }
    }
}

/// The properties of every `items` entry, joined: a list property contributes
/// its entries, and a scalar one contributes itself.
fn joined(items: &[HVal], property: &str, dicts: &[&Dict]) -> FieldValue {
    let mut out = Vec::new();
    let mut held = false;
    for item in items {
        let Some(value) = item_property(item, property, dicts) else {
            continue;
        };
        held = true;
        match property_value(value) {
            FieldValue::List(values) => out.extend(values),
            scalar => out.push(scalar),
        }
    }
    if held {
        FieldValue::List(out)
    } else {
        FieldValue::Missing
    }
}

/// The `property` of the dictionary item `item` names, or `None` when the item
/// is not text or no referenced dictionary holds it.
fn item_property<'a>(item: &HVal, property: &str, dicts: &[&'a Dict]) -> Option<&'a DictValue> {
    let value = item.as_str()?;
    dicts
        .iter()
        .find_map(|dict| dict.properties(value).and_then(|props| props.get(property)))
}

/// One property value as a comparable field value. A boolean keeps its own
/// value, as an authored boolean field does.
fn property_value(value: &DictValue) -> FieldValue {
    match value {
        DictValue::String(text) => FieldValue::Str(text.clone()),
        DictValue::Number(number) => number.as_f64().map_or(FieldValue::Missing, FieldValue::Num),
        DictValue::Bool(flag) => FieldValue::Bool(*flag),
        DictValue::List(items) => FieldValue::List(
            items
                .iter()
                .cloned()
                .map(FieldValue::Str)
                .collect::<Vec<_>>(),
        ),
    }
}
