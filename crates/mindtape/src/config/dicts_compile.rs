//! Compiling `[dicts.<name>]`: reading each source, merging includes by
//! value, checking the shape, and normalizing the case.
//!
//! [`compile_dicts`] is the whole validation seam for the section. It runs
//! [`validate_dicts`] first, reads every `path`, merges each dictionary's
//! includes into its own items, and refuses any dictionary that resolves empty
//! or whose items disagree on a property. `dicts.rs` holds the types it builds.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;

use super::dicts::{
    BUILTIN_SOURCES, Dict, DictCase, DictItem, DictSource, DictSpec, DictValue, Dicts,
    builtin_dict_names, validate_dicts,
};
use super::dicts_parse::{SourceItem, parse_text, read_items};
use crate::problem::Problem;

/// One dictionary's own items: `values`, plus `path`'s items when it has one
/// and there is a root to resolve it against. `path` may leave the root.
fn own_items(name: &str, spec: &DictSpec, root: Option<&Path>) -> Result<Vec<SourceItem>, String> {
    let mut items: Vec<SourceItem> = spec
        .values
        .iter()
        .map(|value| SourceItem {
            value: value.clone(),
            properties: BTreeMap::new(),
        })
        .collect();
    if let (Some(relative), Some(root)) = (&spec.path, root) {
        let full = root.join(relative);
        let text = std::fs::read_to_string(&full).map_err(|err| {
            format!(
                "dicts.{name}.path: can't read: {}: {err}",
                super::quote(&crate::display_path(&full))
            )
        })?;
        items.extend(read_items(name, &full, &text)?);
    }
    Ok(items)
}

/// Merge `name`'s own items with every dictionary it includes, transitively,
/// keyed by value under `case`. An item the including dictionary declares
/// keeps its own properties and gains each included property it does not set.
/// The first source to set a property wins, and a later one fills the
/// properties it does not. Safe to recurse: [`compile_dicts`] proves the
/// graph acyclic first.
fn resolve(
    name: &str,
    own: &BTreeMap<String, Vec<SourceItem>>,
    includes: &BTreeMap<String, Vec<String>>,
    case: DictCase,
) -> BTreeMap<String, DictItem> {
    let mut items: BTreeMap<String, DictItem> = BTreeMap::new();
    for item in own.get(name).into_iter().flatten() {
        merge_item(&mut items, fold(&item.value, case), item.properties.clone());
    }
    for target in includes.get(name).into_iter().flatten() {
        for (value, included) in resolve(target, own, includes, case) {
            merge_item(&mut items, value, included.properties);
        }
    }
    items
}

/// Insert `value` with `properties`, or fill the properties an item already
/// under that value does not set. A later source never overwrites one an
/// earlier source declared.
fn merge_item(
    items: &mut BTreeMap<String, DictItem>,
    value: String,
    properties: impl IntoIterator<Item = (String, DictValue)>,
) {
    match items.entry(value) {
        Entry::Occupied(mut occupied) => {
            for (property, property_value) in properties {
                occupied
                    .get_mut()
                    .properties
                    .entry(property)
                    .or_insert(property_value);
            }
        }
        Entry::Vacant(vacant) => drop(vacant.insert(DictItem {
            properties: properties.into_iter().collect(),
        })),
    }
}

/// A value as `case` stores it: lowercased under `fold`, unchanged under
/// `exact`.
fn fold(value: &str, case: DictCase) -> String {
    match case {
        DictCase::Exact => value.to_owned(),
        DictCase::Fold => value.to_ascii_lowercase(),
    }
}

/// Report every property whose type or presence differs from another item's.
/// The first item that sets a property, in value order, supplies the type the
/// message calls expected. Its own value sits beside that type in the message.
fn shape_problems(name: &str, items: &BTreeMap<String, DictItem>) -> Vec<Problem> {
    let mut first: BTreeMap<&str, (&str, &DictValue)> = BTreeMap::new();
    let mut problems = Vec::new();
    for (value, item) in items {
        for (property, property_value) in &item.properties {
            if let Some((owner, seen)) = first.get(property.as_str())
                && seen.type_name() != property_value.type_name()
            {
                problems.push(Problem::new(format!(
                    "dicts.{name}: item {}: property {}: {}, but {} has {}",
                    super::quote(value),
                    super::quote(property),
                    property_value.type_name(),
                    super::quote(owner),
                    seen.type_name()
                )));
            }
            first
                .entry(property.as_str())
                .or_insert((value, property_value));
        }
    }
    for (property, (owner, seen)) in &first {
        for (value, item) in items {
            if !item.properties.contains_key(*property) {
                problems.push(Problem::new(format!(
                    "dicts.{name}: item {}: property {}: missing, but {} has {}",
                    super::quote(value),
                    super::quote(property),
                    super::quote(owner),
                    seen.type_name()
                )));
            }
        }
    }
    problems
}

/// Compile every `[dicts.<name>]` section against `root`, plus the built-ins.
///
/// This is the whole validation seam for the section. It runs
/// [`validate_dicts`], reads each `path`, and resolves the `include` graph. It
/// refuses a dictionary whose items disagree on a property, and one that ends
/// up with no items. The loader calls it once at config load. A broken
/// dictionary is then one config error rather than one per task.
///
/// # Errors
/// Returns every problem found, joined with `; `: a reserved name, an unknown
/// or cyclic `include`, an unreadable or malformed `path`, a shape mismatch, a
/// dict with no source, or one that resolves empty.
pub fn compile_dicts(dicts: &BTreeMap<String, DictSpec>, root: &Path) -> Result<Dicts, Problem> {
    compile_dicts_in(dicts, Some(root))
}

/// [`compile_dicts`] with no project root: a `path` source doesn't contribute,
/// because there is nothing to resolve it against. Every other check still
/// runs.
///
/// This is what [`crate::config::parse_config`] hydrates its [`DictCache`]
/// with. It receives a string and never learns where the project lives, so a
/// `Config` built from text alone still answers dictionary membership for its inline and
/// `include`-sourced dictionaries. Config load re-compiles against the real
/// root ([`crate::config::layers`]) and that result wins.
///
/// # Errors
/// As [`compile_dicts`], minus the unreadable-`path` case. A dict sourced from a
/// `path` alone resolves to no items here and fails on that instead.
///
/// [`DictCache`]: crate::config::DictCache
pub(crate) fn compile_dicts_rootless(dicts: &BTreeMap<String, DictSpec>) -> Result<Dicts, Problem> {
    compile_dicts_in(dicts, None)
}

/// The shared body of [`compile_dicts`] and [`compile_dicts_rootless`].
fn compile_dicts_in(
    dicts: &BTreeMap<String, DictSpec>,
    root: Option<&Path>,
) -> Result<Dicts, Problem> {
    let problems = validate_dicts(dicts);
    if !problems.is_empty() {
        return Err(Problem::join(problems));
    }
    let mut own: BTreeMap<String, Vec<SourceItem>> = BUILTIN_SOURCES
        .iter()
        .map(|(name, text)| ((*name).to_owned(), parse_text(text)))
        .collect();
    let mut includes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut problems = Vec::new();
    for (name, spec) in dicts {
        match own_items(name, spec, root) {
            Ok(items) => drop(own.insert(name.clone(), items)),
            Err(message) => problems.push(Problem::new(message)),
        }
        includes.insert(name.clone(), spec.include.clone());
    }
    if !problems.is_empty() {
        return Err(Problem::join(problems));
    }
    let mut compiled = BTreeMap::new();
    for (name, case) in compile_order(dicts) {
        let items = resolve(&name, &own, &includes, case);
        if items.is_empty() {
            problems.push(Problem::new(format!("dicts.{name}: no entries")));
            continue;
        }
        problems.extend(shape_problems(&name, &items));
        let source = match includes.get(&name) {
            Some(names) if !names.is_empty() => DictSource::Include(names.clone()),
            _ => DictSource::Inline,
        };
        compiled.insert(name, Dict::new(items, case, source));
    }
    if problems.is_empty() {
        Ok(Dicts(compiled))
    } else {
        Err(Problem::join(problems))
    }
}

/// Every dictionary to compile and the case policy it compiles under: the
/// built-ins (always `fold`, since their data files are lowercase) followed by
/// the project's own.
fn compile_order(dicts: &BTreeMap<String, DictSpec>) -> Vec<(String, DictCase)> {
    builtin_dict_names()
        .into_iter()
        .map(|name| (name.to_owned(), DictCase::Fold))
        .chain(dicts.iter().map(|(name, spec)| (name.clone(), spec.case)))
        .collect()
}
