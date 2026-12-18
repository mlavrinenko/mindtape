//! Shared task fixtures for unit tests.
//!
//! Exposed behind the `test-support` feature so dependent crates (the CLI) can
//! reuse these builders in their own unit tests. Within this crate they are
//! available to `#[cfg(test)]` code directly.
//!
//! Built for the `test-support` feature alone (no `cfg(test)`), so the
//! crate-root `cfg_attr(test, ...)` exemption from `disallowed-methods`
//! (`clippy.toml`) does not reach it. It is test fixture code all the same, so
//! it carries its own module-wide allow.
//!
//! Files: `process.rs` re-runs a test in a child process, `fs.rs` builds temp
//! projects and git seeds. The task and edge builders live here.
#![allow(clippy::disallowed_methods)]

mod fs;
mod process;

#[cfg(unix)]
pub use fs::symlink_repo;
pub use fs::{
    LIB_ENTRY, PRELUDE, commit_files, git, git_as_tester, git_init, git_stdout, git_tempdir,
    home_and_project, nested_reference_dir, project_with_file, reference_cycle_dir, tempdir,
    tempdir_with_config, tempdir_with_dirs, tempdir_with_files, write_ancestor_defaults,
    write_bare_project, write_file, write_lib_package, write_package, write_package_version,
    write_project_config,
};
pub use process::{
    assert_child_ok, current_test_name, rerun_isolated, rerun_isolated_stderr,
    rerun_isolated_stdout, rerun_isolated_with, run_self_test,
};

use std::collections::BTreeMap;

/// The `(when, value, color)` of each `display` rule, in order, for a test that
/// compares a pack's bands.
#[must_use]
pub fn display_bands(rules: &[DisplayRule]) -> Vec<(&str, &str, Option<&str>)> {
    rules
        .iter()
        .map(|rule| {
            (
                rule.when.as_deref().unwrap_or_default(),
                rule.value.as_deref().unwrap_or_default(),
                rule.color.as_deref(),
            )
        })
        .collect()
}

/// A config declaring one `x-` field of each shape a write can render, a
/// string list and a number list among them, plus a record and a dotted-path
/// target. The names sort in the order a refusal and the completer list them.
#[must_use]
pub fn declared_fields_config() -> Config {
    let mut config = Config::default();
    for (name, ty) in [
        ("x-machine", Shape::atom(Atom::String)),
        ("x-owners", Shape::list(Shape::atom(Atom::String))),
        ("x-scores", Shape::list(Shape::atom(Atom::Number))),
        ("x-points", Shape::atom(Atom::Number)),
        ("x-count", Shape::atom(Atom::Int)),
        ("x-shipped", Shape::atom(Atom::Bool)),
        ("x-due", Shape::atom(Atom::Date)),
        (
            "x-goals",
            Shape::record(BTreeMap::from([(
                "impact".to_owned(),
                Shape::atom(Atom::Number),
            )])),
        ),
    ] {
        config.tasks.fields.insert(
            name.to_owned(),
            crate::config::FieldConfig {
                ty: ty.into(),
                ..crate::config::FieldConfig::default()
            },
        );
    }
    config
}

/// A list type of one atom, as `type = { type = "array", items = "number" }` spells it.
#[must_use]
pub fn list_of(atom: Atom) -> Shape {
    Shape::list(Shape::atom(atom))
}

/// `pairs` keyed by name, the map a record value and a record literal share.
#[must_use]
pub fn keyed<T: Clone>(pairs: &[(&str, T)]) -> std::collections::BTreeMap<String, T> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect()
}

/// A record value of `pairs`, as a task holds one.
#[must_use]
pub fn dict(pairs: &[(&str, HVal)]) -> HVal {
    HVal::Dict(keyed(pairs))
}

/// A list value of `items`, as a task holds one.
#[must_use]
pub fn list(items: &[HVal]) -> HVal {
    HVal::Array(items.to_vec())
}

/// A string value.
#[must_use]
pub fn text(value: &str) -> HVal {
    HVal::Str(value.to_owned())
}

/// A scalar type of two atoms, as `type = ["string", "integer"]` spells it.
#[must_use]
pub fn union_of(first: Atom, second: Atom) -> Shape {
    Shape::Atom(
        Atoms::new(vec![first, second], false),
        Constraints::default(),
    )
}

/// A `[tasks.fields.<name>]` entry whose only setting is its type.
#[must_use]
pub fn typed_field(ty: Shape) -> FieldConfig {
    FieldConfig {
        ty: ty.into(),
        ..FieldConfig::default()
    }
}

/// [`typed_field`] with an `enum` of strings inside its `type`, on the shape
/// that holds one entry.
#[must_use]
pub fn valued_field(ty: Shape, values: &[&str]) -> FieldConfig {
    let entries: Vec<serde_json::Value> = values
        .iter()
        .map(|value| serde_json::Value::String((*value).to_owned()))
        .collect();
    let mut ty = ty;
    ty.entry_constraints_mut()
        .insert("enum", serde_json::Value::Array(entries));
    typed_field(ty)
}

/// [`typed_field`] with a `default` of `text`.
#[must_use]
pub fn defaulted_field(ty: Shape, text: &str) -> FieldConfig {
    FieldConfig {
        default: Some(FieldLiteral::Str(text.to_owned())),
        ..typed_field(ty)
    }
}

/// [`typed_field`] with an `examples` entry of `text`.
#[must_use]
pub fn exampled_field(ty: Shape, text: &str) -> FieldConfig {
    FieldConfig {
        examples: vec![FieldLiteral::Str(text.to_owned())],
        ..typed_field(ty)
    }
}

/// The core writable field `name` names, for a test that renders or applies
/// one.
///
/// # Panics
/// Panics on a name the table does not hold, a test fixture bug.
#[must_use]
pub fn writable_field(name: &str) -> &'static crate::model::writable::WritableField {
    crate::model::writable::get(name).expect("a core writable field")
}

/// The writable field a name in [`declared_fields_config`] declares.
///
/// # Panics
/// Panics on a name that config does not declare, a test fixture bug.
#[must_use]
pub fn declared_field(name: &str) -> crate::model::writable::Writable {
    crate::model::writable::get_in(name, &declared_fields_config()).expect("a declared field")
}

/// Assert that `value` is a JSON object whose first key is `$schema`, naming
/// the `<name>/1.schema.json` schema.
///
/// # Panics
/// Panics when `value` is not such an object or carries no `$schema` string, a
/// test fixture bug.
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
pub fn assert_schema(value: &serde_json::Value, name: &str) {
    assert_schema_at(value, name, 1);
}

/// [`assert_schema`] for an output whose shape version is past its first.
///
/// # Panics
/// Panics when `value` is not such an object or carries no `$schema` string, a
/// test fixture bug.
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
pub fn assert_schema_at(value: &serde_json::Value, name: &str, version: u32) {
    assert_eq!(value.as_object().unwrap().keys().next().unwrap(), "$schema");
    let url = value["$schema"].as_str().unwrap();
    let suffix = format!("/{name}/{version}.schema.json");
    assert!(url.ends_with(&suffix), "{url}");
}

/// Typst source opening with the `@local/mindtape` import line, then
/// `$part`s, string literals. It expands to one literal, so a `const` can hold
/// it, and a test states the package version only here.
#[macro_export]
macro_rules! typst_import {
    ($($part:literal),+) => {
        concat!("#import \"@local/mindtape:0.10.0\": *\n", $($part),+)
    };
}

/// A task file's source: [`typst_import!`], a blank line, then
/// `#show: task.with` applied to `$args`, the literal that opens with `(`.
#[macro_export]
macro_rules! typst_task {
    ($args:literal) => {
        $crate::typst_import!("\n#show: task.with", $args)
    };
}
use crate::config::Config;
use crate::config::DisplayRule;
use crate::config::field_literal::FieldLiteral;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::{Atom, Atoms, Constraints, Shape};
use crate::link::Link;
use crate::model::{BodyMarker, Status, Task};
use crate::template::LinkValue;
use typst_harvest::HVal;

/// A body marker carrying `label` and `value`, the fixture for a test that
/// reads a task's markers. `label` is `None` for an unlabelled marker.
#[must_use]
pub fn body_marker(label: Option<&str>, value: HVal) -> BodyMarker {
    BodyMarker {
        label: label.map(str::to_owned),
        value,
    }
}

/// A task with the given id and every other field at its empty/`None` default.
///
/// `file` is `tasks/<id>.typ` and `title` mirrors the id. Tests override only
/// the fields they exercise.
#[must_use]
pub fn bare_task(id: &str) -> Task {
    Task {
        id: id.to_owned(),
        file: format!("tasks/{id}.typ").into(),
        title: id.to_owned(),
        status: None,
        estimate: BTreeMap::new(),
        estimate_counts: BTreeMap::new(),
        links: Vec::new(),
        waits_on: Vec::new(),
        answers: BTreeMap::new(),
        tags: Vec::new(),
        derived_tags: Vec::new(),
        depth: 0,
        topo: 0,
        blocks: 0,
        children: 0,
        children_done: 0,
        start: None,
        reviewed: None,
        modified: None,
        recur: None,
        extras: BTreeMap::new(),
        derived: BTreeMap::new(),
        collector_problems: Vec::new(),
        shape_errors: Vec::new(),
        body: String::new(),
        markers: Vec::new(),
        spans: crate::model::task_spans::TaskCallSpans::default(),
    }
}

/// The config an unconfigured project gets: the embedded floor and nothing
/// over it.
///
/// [`Config::default`] is not that. It bypasses `defaults.toml` entirely, so
/// it carries no `[ls.columns]` entries and no column that renders. A test
/// asserting on what `mt ls` shows wants the floor. A test pinning one key in
/// isolation still wants `Config::default()`.
///
/// # Panics
/// Panics only if the compiled-in floor stops parsing, which every other
/// `parse_config` caller would fail on first.
#[must_use]
#[allow(clippy::expect_used)]
pub fn floor_config() -> Config {
    crate::parse_config("").expect("the embedded floor must parse")
}

/// A `links:` edge of `kind` to `target`, with no note, the common shape test
/// fixtures need for readiness/cycle/resolution scenarios.
/// A [`bare_task`] carrying `links`.
#[must_use]
pub fn linked_task(id: &str, links: Vec<Link>) -> Task {
    Task {
        links,
        ..bare_task(id)
    }
}

/// Set the `x-kind` a task carries, a project-declared field in
/// [`Task::extras`] beside every other `x-<ns>` slot.
pub fn set_kind(task: &mut Task, kind: Option<&str>) {
    match kind {
        Some(kind) => {
            task.extras.insert(
                "x-kind".to_owned(),
                typst_harvest::HVal::Str(kind.to_owned()),
            );
        }
        None => {
            task.extras.remove("x-kind");
        }
    }
}

/// The `x-kind` a task carries, or `None`.
#[must_use]
pub fn task_kind(task: &Task) -> Option<&str> {
    match task.extras.get("x-kind") {
        Some(typst_harvest::HVal::Str(text)) => Some(text),
        _ => None,
    }
}

#[must_use]
pub fn link_edge(target: &str, kind: &str) -> Link {
    Link {
        task: target.to_owned(),
        kind: kind.to_owned(),
        note: None,
    }
}

/// A `depends-on` edge to `target`, the most common edge kind in fixtures.
#[must_use]
pub fn dep_edge(target: &str) -> Link {
    link_edge(target, "depends-on")
}

/// A `links:` edge of `kind` to `target` carrying `note`, as the `related`
/// escape hatch requires.
#[must_use]
pub fn noted_edge(target: &str, kind: &str, note: &str) -> Link {
    Link {
        note: Some(note.to_owned()),
        ..link_edge(target, kind)
    }
}

/// A `links` slot value entry for `task` of `kind` with optional `note`.
#[must_use]
pub fn link_value(task: &str, kind: &str, note: Option<&str>) -> LinkValue {
    LinkValue {
        task: task.to_owned(),
        kind: kind.to_owned(),
        note: note.map(str::to_owned),
    }
}

/// Parse `toml` and assert the config validates, the fixture shape a test
/// needs when it expects the config to pass.
///
/// # Panics
/// Panics if `toml` does not parse or the parsed config fails validation, a
/// test-fixture bug.
#[allow(clippy::unwrap_used)]
pub fn assert_valid(toml: &str) {
    let config = crate::parse_config(toml).unwrap();
    assert!(config.validate().is_ok());
}

/// A canonical `mindtape.task` Typst metadata source: one `wip` task with a
/// title. Loader and CLI command tests write this to disk.
pub const TASK_SRC: &str = "#metadata((
  marker: \"mindtape.task\",
  fields: (
    title: \"Task X\",
    status: (name: \"wip\", date: datetime(year: 2026, month: 6, day: 1), note: none),
  ),
  extras: (:),
))
";

/// A pack carrying the `x-priority` record and the `priority` formula
/// collector that scores it, the shape `ship-the-ice-pack` gives
/// `mindtape:ice`. One `extends` line adopts the score, with no Typst module.
pub const FORMULA_PACK: &str = "\
[tasks.fields.x-priority]
type = { type = \"object\", properties = { impact = \"integer\", confidence = \"number\", ease = \"integer\" } }

[[tasks.collectors]]
name = \"priority\"
when = \"not terminal\"
query = { formula = \"round(impact * confidence * ease * 0.09)\", field = \"x-priority\" }
returns = { type = \"integer\", minimum = 0, maximum = 9 }
";

/// The config a project builds from `pack` at `path` and its `extends` entry.
///
/// # Panics
/// Panics if the config fails to load, a test-fixture bug.
#[must_use]
#[allow(clippy::unwrap_used)]
pub fn pack_config(path: &str, pack: &str) -> Config {
    let tmp = tempdir();
    let project = tmp.path().join("project");
    write_file(&project, path, pack);
    write_file(
        &project,
        ".mindtape/config.toml",
        format!("extends = [\"./{path}\"]\n"),
    );
    crate::load_config_layered_from(&project, Some(tmp.path()), None)
        .unwrap()
        .0
}

/// The minimal legend any dependency-graph fixture needs. It holds an open
/// `wip` and a terminal `done`, with `extra` appended for a project that also
/// declares, say, a custom blocking link kind. Shared by `graph/ready_tests.rs`
/// and `graph/dep_rank_tests.rs`, the one-hop and transitive readers of the
/// same edges. A test must exercise them against the same project shape to keep
/// the two comparable.
///
/// # Panics
/// Panics if `extra` does not parse. This is a test-only helper, so a malformed
/// fixture is a test bug rather than a case to recover from.
#[must_use]
#[allow(clippy::unwrap_used)]
pub fn dep_config(extra: &str) -> Config {
    crate::config::parse_config(&format!(
        "[[tasks.status]]\nvalue = \"wip\"\n\
         [[tasks.status]]\nvalue = \"done\"\nterminal = true\n{extra}"
    ))
    .unwrap()
}

/// Each violation as `(task_id, field, message)`, what a check test asserts.
#[must_use]
pub fn violation_triples(violations: &[crate::validate::Violation]) -> Vec<(&str, &str, &str)> {
    violations
        .iter()
        .map(|v| (v.task_id.as_str(), v.field.as_str(), v.message.as_str()))
        .collect()
}

/// A task with `status` stamped and one `depends-on` edge per entry in `deps`
/// (each a raw target as authored, such as `"other.typ"`), the fixture shape
/// the readiness and graph-rank tests use.
#[must_use]
pub fn dep_task(id: &str, status: &str, deps: &[&str]) -> Task {
    let mut task = bare_task(id);
    task.status = Some(Status {
        name: status.to_owned(),
        date: None,
        note: None,
    });
    task.links = deps.iter().map(|dep| dep_edge(dep)).collect();
    task
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The helper's contract: `@local/mindtape` resolves from the written
    /// directory, and the prelude lands verbatim. The test asserts the manifest
    /// through the fields a Typst package resolver actually reads, not
    /// byte-for-byte. A test helper's exact formatting is not a behaviour worth
    /// pinning.
    #[test]
    fn write_lib_package_writes_a_resolvable_package() {
        let dir = tempdir();
        let prelude = "#let task(body, ..meta) = body\n";
        write_lib_package(dir.path(), prelude);

        let manifest = std::fs::read_to_string(dir.path().join("lib").join("typst.toml"))
            .expect("typst.toml must be readable");
        for field in [
            "name = \"mindtape\"",
            "entrypoint = \"prelude.typ\"",
            "[package]",
        ] {
            assert!(manifest.contains(field), "manifest must declare {field}");
        }

        let written = std::fs::read_to_string(dir.path().join("lib").join("prelude.typ"))
            .expect("prelude.typ must be readable");
        assert_eq!(written, prelude, "the prelude must land verbatim");
    }
}
