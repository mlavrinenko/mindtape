//! The representative task a stored filter is dry-run against at config load.
//!
//! A load-time check exercises every optional part of the task record once.
//! A valid expression then reads a value of the right type, while a wrong type
//! still reaches Typst and fails. The builder reads `config`, so declared
//! `x-<ns>` fields, collector outputs and estimate units carry representative
//! values instead of the empty defaults of `Task::default()`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use typst_harvest::HVal;

use crate::config::{Atom, Config, Shape};
use crate::link::Link;
use crate::model::{Status, Task};

/// A task carrying representative values for every field, declared extra,
/// collector result and estimate unit `config` knows about.
pub(crate) fn probe_task(config: &Config) -> Task {
    let status = probe_status(config);
    let mut estimate = BTreeMap::new();
    for unit in ["files", "hours"] {
        estimate.insert(unit.to_owned(), 1.0);
    }
    for unit in &config.tasks.estimate.units {
        estimate.insert(unit.clone(), 1.0);
    }
    let mut extras = BTreeMap::new();
    for (name, field) in &config.tasks.fields {
        if crate::model::fields::is_extra(name) {
            extras.insert(name.clone(), extra_probe_value(config, name, field.ty.ty()));
        }
    }
    let mut derived = BTreeMap::new();
    for spec in &config.tasks.collectors {
        derived.insert(spec.name.clone(), shape_value(&spec.returns, 0));
    }
    Task {
        id: "probe".to_owned(),
        file: PathBuf::from("tasks/probe.typ"),
        title: "Probe task".to_owned(),
        status: Some(status),
        estimate,
        links: vec![Link {
            task: "other.typ".to_owned(),
            kind: "depends-on".to_owned(),
            note: Some("probe note".to_owned()),
        }],
        tags: vec!["probe".to_owned()],
        derived_tags: vec!["probe-derived".to_owned()],
        depth: 1,
        topo: 2,
        blocks: 1,
        children: 2,
        children_done: 1,
        start: Some("2026-06-14".to_owned()),
        reviewed: Some("2026-06-14".to_owned()),
        modified: Some("2026-06-14T09:30:00".to_owned()),
        extras,
        derived,
        body: "Probe body text.".to_owned(),
        ..Task::default()
    }
}

/// Give `task` an estimate for every `estimate.<unit>` name the source reads,
/// so a project that accepts free unit labels loads for any valid unit.
pub(crate) fn add_estimate_units<'a>(task: &mut Task, names: impl IntoIterator<Item = &'a str>) {
    for name in names {
        if let Some(unit) = name.strip_prefix("estimate.")
            && !unit.is_empty()
            && !unit.contains(['.', '['])
        {
            task.estimate.entry(unit.to_owned()).or_insert(1.0);
        }
    }
}

/// Give `task` an estimate for literal `estimate.at("unit", ..)` lookups whose
/// unit does not appear as a direct dotted field in the scan.
pub(crate) fn add_estimate_literals(task: &mut Task, source: &str) {
    let mut rest = source;
    while let Some(start) = rest.find("estimate.at(\"") {
        let after = &rest[start + "estimate.at(\"".len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        let unit = &after[..end];
        if !unit.is_empty() && !unit.contains(['.', '[']) {
            task.estimate.entry(unit.to_owned()).or_insert(1.0);
        }
        rest = &after[end + 1..];
    }
}

fn probe_status(config: &Config) -> Status {
    let entries = &config.tasks.status.entries;
    let name = entries
        .iter()
        .find(|entry| !entry.terminal)
        .or_else(|| entries.first())
        .map_or_else(|| "wip".to_owned(), |entry| entry.value.clone());
    Status {
        name,
        date: Some("2026-06-14".to_owned()),
        note: Some("probe note".to_owned()),
    }
}

fn extra_probe_value(config: &Config, root: &str, shape: &Shape) -> HVal {
    if let Some(dict_item) = dictionary_probe(config, root, shape) {
        return if shape.is_list() {
            HVal::Array(vec![dict_item])
        } else {
            dict_item
        };
    }
    shape_value(shape, 0)
}

/// The first item of a dictionary a field's `enum` references, as the value a
/// property read under that field can resolve.
fn dictionary_probe(config: &Config, root: &str, shape: &Shape) -> Option<HVal> {
    if !shape.entry_type().is_some_and(Shape::is_scalar) {
        return None;
    }
    let dicts = config.tasks.field_dicts(root);
    let name = dicts.first()?;
    let dict = config.compiled_dicts().get(name)?;
    dict.entries()
        .next()
        .map(|entry| HVal::Str(entry.to_owned()))
}

fn shape_value(shape: &Shape, depth: usize) -> HVal {
    if depth > 12 {
        return HVal::Str("probe".to_owned());
    }
    match shape.resolved() {
        Shape::Atom(atoms, _) => atoms_value(atoms),
        Shape::List(items, _) => HVal::Array(vec![shape_value(items, depth + 1)]),
        Shape::Record(record, _) => {
            let mut map = BTreeMap::new();
            for (name, property) in record.properties() {
                map.insert(name.clone(), shape_value(property, depth + 1));
            }
            if map.is_empty()
                && let Some(additional) = record.additional()
            {
                map.insert("probe".to_owned(), shape_value(additional, depth + 1));
            }
            HVal::Dict(map)
        }
        Shape::Union(branches, ..) => branches
            .iter()
            .find(|branch| branch.is_scalar())
            .or_else(|| branches.first())
            .map_or(HVal::Null, |branch| shape_value(branch, depth + 1)),
        Shape::Ref(inner, _) => shape_value(inner, depth + 1),
    }
}

fn atoms_value(atoms: &crate::config::value_type::Atoms) -> HVal {
    if atoms.allows(Atom::String) || atoms.allows(Atom::Path) {
        HVal::Str("alpha".to_owned())
    } else if atoms.allows(Atom::Bool) {
        HVal::Bool(true)
    } else if atoms.allows(Atom::Int) {
        HVal::Int(1)
    } else if atoms.allows(Atom::Number) {
        HVal::Float(1.0)
    } else if atoms.allows(Atom::Date) {
        HVal::Date("2026-06-14".to_owned())
    } else if atoms.allows(Atom::DateTime) {
        HVal::Str("2026-06-14T09:30:00".to_owned())
    } else {
        HVal::Null
    }
}
