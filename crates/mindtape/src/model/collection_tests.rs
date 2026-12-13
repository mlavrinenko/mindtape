//! The values a collection field reads: one record per `links:` edge, and the
//! tag list as text.

#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::filter::field_value;
use crate::model::fields::FieldValue;
use crate::test_support::{dep_edge, noted_edge};

/// A task holding `links`.
fn task_with(links: Vec<crate::link::Link>) -> crate::model::Task {
    let mut task = crate::test_support::bare_task("edge-holder");
    task.links = links;
    task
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
