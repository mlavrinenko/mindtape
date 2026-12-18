//! The values a collection field reads: one record per `links:` edge, and the
//! tag list as text.

#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::filter::field_value;
use crate::link::{Link, LinkKind, TargetValidator};
use crate::model::Task;
use crate::model::collection::{self, LinkResolver};
use crate::model::fields::FieldValue;
use crate::test_support::{bare_task, dep_edge, link_edge, noted_edge};

/// A task holding `links`.
fn task_with(links: Vec<crate::link::Link>) -> crate::model::Task {
    let mut task = crate::test_support::bare_task("edge-holder");
    task.links = links;
    task
}

/// A task at `file` holding `links`.
fn task_at(id: &str, file: &str, links: Vec<Link>) -> Task {
    let mut task = bare_task(id);
    task.file = file.into();
    task.links = links;
    task
}

/// Every edge record of `task`, resolved against `tasks`.
fn records(task: &Task, tasks: &[Task], config: &Config) -> Vec<Vec<(String, FieldValue)>> {
    let resolver = LinkResolver::new(tasks);
    let field = collection::collection("links").unwrap();
    let FieldValue::List(items) = field.value(task, config, Some(&resolver)) else {
        panic!("links reads as a list");
    };
    items
        .into_iter()
        .map(|item| match item {
            FieldValue::Record(fields) => fields,
            other => panic!("an edge reads as a record, got {other:?}"),
        })
        .collect()
}

/// One field of an edge record.
fn field<'a>(fields: &'a [(String, FieldValue)], name: &str) -> &'a FieldValue {
    fields
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
        .unwrap()
}

fn path(fields: &[(String, FieldValue)]) -> &FieldValue {
    field(fields, "path")
}

/// The default config extended with `kinds`.
fn kinds_config(kinds: Vec<LinkKind>) -> Config {
    let mut config = Config::default();
    config.tasks.links.kinds.extend(kinds);
    config
}

#[test]
fn links_read_as_a_record_per_edge() {
    let task = task_with(vec![noted_edge("other.typ", "related", "context")]);
    assert_eq!(
        field_value(&task, "links", &Config::default()).unwrap(),
        FieldValue::List(vec![FieldValue::Record(vec![
            ("task".to_owned(), FieldValue::Str("other.typ".to_owned())),
            ("kind".to_owned(), FieldValue::Str("related".to_owned())),
            ("note".to_owned(), FieldValue::Str("context".to_owned())),
            ("path".to_owned(), FieldValue::Missing),
        ])])
    );
}

#[test]
fn an_edge_without_a_note_reads_missing() {
    let task = task_with(vec![dep_edge("dep.typ")]);
    let FieldValue::List(items) = field_value(&task, "links", &Config::default()).unwrap() else {
        panic!("links reads as a list");
    };
    let Some(FieldValue::Record(fields)) = items.first() else {
        panic!("an edge reads as a record");
    };
    let note = fields.iter().find(|(name, _)| name == "note");
    assert_eq!(note.map(|(_, value)| value), Some(&FieldValue::Missing));
}

#[test]
fn links_resolve_a_cross_month_target_and_keep_the_authored_text() {
    let target = task_at("target", "tasks/2026-11/target.typ", Vec::new());
    let source = task_at(
        "source",
        "tasks/2026-12/source.typ",
        vec![dep_edge("../2026-11/target.typ")],
    );
    let edges = records(&source, &[source.clone(), target], &Config::default());
    let edge = edges.first().unwrap();
    assert_eq!(
        field(edge, "task"),
        &FieldValue::Str("../2026-11/target.typ".to_owned())
    );
    assert_eq!(
        path(edge),
        &FieldValue::Str("tasks/2026-11/target.typ".to_owned())
    );
}

#[test]
fn a_moved_target_resolves_at_its_new_month_and_the_old_path_reads_missing() {
    let target = task_at("target", "tasks/2026-10/target.typ", Vec::new());
    let source = task_at(
        "source",
        "tasks/2026-12/source.typ",
        vec![
            dep_edge("../2026-11/target.typ"),
            dep_edge("../2026-10/target.typ"),
        ],
    );
    let edges = records(&source, &[source.clone(), target], &Config::default());
    assert_eq!(path(edges.first().unwrap()), &FieldValue::Missing);
    assert_eq!(
        path(edges.get(1).unwrap()),
        &FieldValue::Str("tasks/2026-10/target.typ".to_owned())
    );
}

#[test]
fn a_missing_target_reads_no_path() {
    let source = task_at(
        "source",
        "tasks/2026-12/source.typ",
        vec![dep_edge("missing.typ")],
    );
    let edges = records(&source, std::slice::from_ref(&source), &Config::default());
    assert_eq!(path(edges.first().unwrap()), &FieldValue::Missing);
}

#[test]
fn an_external_target_reads_no_path_even_when_it_names_a_loaded_task() {
    let config = kinds_config(vec![LinkKind {
        name: "external".to_owned(),
        validate: TargetValidator::Url,
        ..LinkKind::default()
    }]);
    let target = task_at("target", "tasks/2026-11/target.typ", Vec::new());
    let source = task_at(
        "source",
        "tasks/2026-12/source.typ",
        vec![link_edge("../2026-11/target.typ", "external")],
    );
    let edges = records(&source, &[source.clone(), target], &config);
    assert_eq!(path(edges.first().unwrap()), &FieldValue::Missing);
}

#[test]
fn tags_read_as_a_list_of_text() {
    let mut task = task_with(Vec::new());
    task.tags = vec!["backend".to_owned()];
    task.derived_tags = vec!["folder".to_owned()];
    assert_eq!(
        field_value(&task, "tags", &Config::default()).unwrap(),
        FieldValue::List(vec![
            FieldValue::Str("backend".to_owned()),
            FieldValue::Str("folder".to_owned()),
        ])
    );
}
