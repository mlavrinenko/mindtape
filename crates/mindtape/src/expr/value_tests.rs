//! The record a query reads a task as, the set of them, and the prelude that
//! binds each field to its bare name.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst::foundations::{Array, Datetime, Value};
use typst_harvest::HVal;

use crate::config::{Config, parse_config};
use crate::expr::value::record_keys;
use crate::expr::value::resolved;
use crate::expr::{Compiled, bindings, task_value, tasks_value};
use crate::model::Status;
use crate::model::Task;
use crate::model::fields::FieldValue;
use crate::test_support::{bare_task, link_edge, noted_edge};

/// The prose `subject` carries, which a query searches as text.
const BODY: &str = "== Summary\n\nA record a query can read.\n";

/// A config declaring four `x-<ns>` fields (text, date, date-time and integer)
/// and one collector.
fn config() -> Config {
    parse_config(
        r#"
[[tasks.status]]
value = "proposed"

[[tasks.status]]
value = "wip"

[[tasks.status]]
value = "done"
terminal = true

[tasks.fields.x-kind]
type = "string"

[tasks.fields.x-due]
type = "date"

[tasks.fields.x-review]
type = { type = "string", format = "date-time" }

[tasks.fields.x-effort]
type = "integer"

[[tasks.collectors]]
name = "priority"
query = { section = "Changes", pattern = "x" }
returns = "integer"
"#,
    )
    .unwrap()
}

/// A Typst text value.
fn text(value: &str) -> Value {
    Value::Str(value.into())
}

/// The `links` array a task record holds.
fn link_array(record: &Value) -> Array {
    let links = at(record, "links");
    match links {
        Value::Array(items) => items,
        _ => panic!("links is not an array"),
    }
}

/// A task carrying a date, a dict, a list, an edge, a declared `x-` field and a
/// derived value.
fn subject() -> Task {
    let mut task = bare_task("ship");
    task.file = "truth/tasks/2026-12/ship.typ".into();
    task.title = "Ship the record".to_owned();
    task.status = Some(Status {
        name: "wip".to_owned(),
        date: Some("2026-12-11".to_owned()),
        note: Some("started".to_owned()),
    });
    task.estimate = BTreeMap::from([("days".to_owned(), 2.5)]);
    task.links = vec![noted_edge("publish", "depends-on", "blocks the release")];
    task.tags = vec!["mt".to_owned(), "stateless".to_owned()];
    task.start = Some("2026-12-01".to_owned());
    task.modified = Some("2026-12-10T09:30:00".to_owned());
    task.depth = 1;
    task.topo = 2;
    task.blocks = 3;
    task.children = 2;
    task.children_done = 1;
    task.extras = BTreeMap::from([
        ("x-kind".to_owned(), HVal::Str("feat".to_owned())),
        ("x-due".to_owned(), HVal::Str("2026-12-20".to_owned())),
        (
            "x-review".to_owned(),
            HVal::Str("2026-12-09T14:30:00".to_owned()),
        ),
        ("x-effort".to_owned(), HVal::Int(3)),
    ]);
    task.derived = BTreeMap::from([("priority".to_owned(), HVal::Int(7))]);
    task.body = BODY.to_owned();
    task
}

/// A second task, for the set a query reads as `tasks`.
fn other() -> Task {
    Task {
        id: "wait".to_owned(),
        file: "truth/tasks/2026-12/wait.typ".into(),
        title: "Wait for the swap".to_owned(),
        ..Task::default()
    }
}

/// The value `key` holds in the record `record`.
fn at(record: &Value, key: &str) -> Value {
    let Value::Dict(dict) = record else {
        panic!("{record:?} is not a record");
    };
    dict.get(key).unwrap().clone()
}

/// Assert that `record` holds each `(key, value)` pair.
fn holds(record: &Value, pairs: &[(&str, Value)]) {
    for (key, value) in pairs {
        assert_eq!(at(record, key), value.clone(), "{key}");
    }
}

/// The `datetime` `(year, month, day)` names.
fn date(year: i32, month: u8, day: u8) -> Value {
    Value::Datetime(Datetime::from_ymd(year, month, day).unwrap())
}

/// The array of the given text.
fn text_list(items: &[&str]) -> Value {
    Value::Array(items.iter().map(|item| text(item)).collect::<Array>())
}

#[test]
fn a_task_reads_its_text_dates_and_numbers() {
    let config = config();
    let record = task_value(&subject(), &config);
    holds(
        &record,
        &[
            ("title", text("Ship the record")),
            ("id", text("ship")),
            ("path", text("truth/tasks/2026-12/ship.typ")),
            ("dir", text("truth/tasks/2026-12")),
            // A date is the real `datetime`, never the text the file writes.
            ("start", date(2026, 12, 1)),
            // `modified` is a timestamp on the task; a `date` field keeps the
            // time its text carries, so an instant comparison still measures it.
            (
                "modified",
                Value::Datetime(Datetime::from_ymd_hms(2026, 12, 10, 9, 30, 0).unwrap()),
            ),
            // An absent optional is `none`, not an empty text.
            ("reviewed", Value::None),
            // A number is a float, the shape a comparison reads it as.
            ("depth", Value::Float(1.0)),
            ("progress", Value::Float(0.5)),
        ],
    );
}

#[test]
fn a_status_reads_as_a_dict_of_its_own_parts() {
    let config = config();
    let record = task_value(&subject(), &config);
    holds(
        &at(&record, "status"),
        &[
            ("name", text("wip")),
            ("date", date(2026, 12, 11)),
            ("note", text("started")),
            // The legend position, which `status.index` reads in a filter.
            ("index", Value::Float(1.0)),
        ],
    );
}

#[test]
fn a_dict_a_list_and_an_edge_read_as_their_own_shapes() {
    let config = config();
    let record = task_value(&subject(), &config);
    // `estimate` is the dict of units keyed by unit name.
    holds(&at(&record, "estimate"), &[("days", Value::Float(2.5))]);
    // A list is an array.
    assert_eq!(at(&record, "tags"), text_list(&["mt", "stateless"]));

    // An edge is a dict of the target as written, its kind, its note, and the
    // derived path (`none` when no loaded set resolved it).
    let edges = link_array(&record);
    assert_eq!(edges.len(), 1);
    holds(
        &edges.first(None).unwrap(),
        &[
            ("task", text("publish")),
            ("kind", text("depends-on")),
            ("note", text("blocks the release")),
            ("path", Value::None),
        ],
    );
}

#[test]
fn the_prose_fields_read_as_the_text_a_search_reads() {
    let config = config();
    let record = task_value(&subject(), &config);
    holds(
        &record,
        &[
            // `body` is the prose after the marker, and `note` every link note.
            ("body", text(BODY)),
            ("note", text("blocks the release")),
        ],
    );
}

#[test]
fn a_declared_x_field_and_a_derived_value_read_as_they_are() {
    let config = config();
    let record = task_value(&subject(), &config);
    // A declared `x-` field: text as text, a `date` as its day, and a
    // `date-time` as the whole timestamp.
    holds(
        &record,
        &[
            ("x-kind", text("feat")),
            ("x-due", date(2026, 12, 20)),
            (
                "x-review",
                Value::Datetime(Datetime::from_ymd_hms(2026, 12, 9, 14, 30, 0).unwrap()),
            ),
            ("x-effort", Value::Int(3)),
        ],
    );
    // A derived value keeps the shape its collector returned.
    assert_eq!(at(&at(&record, "derived"), "priority"), Value::Int(7));
}

#[test]
fn the_record_carries_exactly_the_keys_a_field_names() {
    let config = config();
    let record = task_value(&subject(), &config);
    let Value::Dict(dict) = &record else {
        panic!("{record:?} is not a record");
    };
    let keys: Vec<&str> = dict.iter().map(|(key, _value)| key.as_str()).collect();
    assert_eq!(keys, record_keys(&config));
}

#[test]
fn a_bare_task_reads_every_optional_as_none() {
    let config = config();
    let record = task_value(&other(), &config);
    holds(
        &record,
        &[
            ("status", Value::None),
            ("start", Value::None),
            ("progress", Value::None),
            ("x-kind", Value::None),
            ("x-due", Value::None),
            ("x-review", Value::None),
            ("x-effort", Value::None),
            ("body", text("")),
            ("note", text("")),
            ("tags", Value::Array(Array::new())),
            ("links", Value::Array(Array::new())),
        ],
    );
    assert_eq!(at(&at(&record, "derived"), "priority"), Value::None);
}

#[test]
fn the_loaded_set_is_one_record_per_task() {
    let config = config();
    let Value::Array(records) = tasks_value(&[subject(), other()], &config) else {
        panic!("the set is not an array");
    };
    assert_eq!(records.len(), 2);
    let first = records.first(None).unwrap();
    assert_eq!(at(&first, "id"), text("ship"));
}

#[test]
fn tasks_resolve_each_edge_path_against_the_loaded_set() {
    let config = config();
    let mut source = bare_task("source");
    source.file = "truth/tasks/2026-12/source.typ".into();
    source.links = vec![
        link_edge("../2026-11/approved.typ", "depends-on"),
        link_edge("missing.typ", "depends-on"),
    ];
    let mut target = bare_task("approved");
    target.file = "truth/tasks/2026-11/approved.typ".into();
    let tasks = [source, target];
    let Value::Array(records) = tasks_value(&tasks, &config) else {
        panic!("the set is not an array");
    };
    let source = records.first(None).unwrap();
    let edges = link_array(&source);
    assert_eq!(edges.len(), 2);
    holds(
        &edges.first(None).unwrap(),
        &[
            ("task", text("../2026-11/approved.typ")),
            ("path", text("truth/tasks/2026-11/approved.typ")),
        ],
    );
    let missing = edges.iter().nth(1).unwrap();
    holds(missing, &[("path", Value::None)]);
}

#[test]
fn the_prelude_binds_every_field_by_its_bare_name() {
    let lines = bindings(&config());
    assert!(lines.contains("let status = task.at(\"status\", default: none)\n"));
    assert!(lines.contains("let title = task.at(\"title\", default: none)\n"));
    assert!(lines.contains("let links = task.at(\"links\", default: none)\n"));
    // A declared `x-` field binds too: Typst allows a `-` inside a name.
    assert!(lines.contains("let x-kind = task.at(\"x-kind\", default: none)\n"));
    assert!(lines.contains("let priority = derived.at(\"priority\", default: none)\n"));
}

#[test]
fn a_boolean_reads_as_a_bool() {
    assert_eq!(resolved(FieldValue::Bool(true), None), Value::Bool(true));
}

#[test]
fn a_name_typst_cannot_bind_gets_no_line() {
    let config = parse_config(
        "[[tasks.collectors]]\nname = \"in\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = \"integer\"\n",
    )
    .unwrap();
    let lines = bindings(&config);
    // `in` is a keyword, so the field keeps its `derived.at` spelling.
    assert!(!lines.contains("let in = "));
    assert!(lines.contains("let status = task.at(\"status\", default: none)\n"));
}

#[test]
fn a_query_reads_a_bare_name_the_record_and_the_set() {
    let config = config();
    let task = subject();
    let tasks = vec![task.clone(), other()];
    let mut query = Compiled::with_prelude(
        "let lifecycle = status.name\n\
         let titled = task.title\n\
         let counted = tasks.len()\n\
         if lifecycle == \"wip\" and titled == \"Ship the record\" and counted == 2 { \"all three\" } else { \"no\" }",
        &["task", "tasks"],
        &bindings(&config),
    )
    .unwrap();
    let answer = query
        .call(&[task_value(&task, &config), tasks_value(&tasks, &config)])
        .unwrap();
    assert_eq!(answer, text("all three"));
}

#[test]
fn a_date_slot_reads_its_text_as_the_declared_shape() {
    let day = Datetime::from_ymd(2026, 12, 9).unwrap();
    let cases = [
        (
            "2026-12-09",
            Some(crate::config::Atom::DateTime),
            text("2026-12-09"),
        ),
        (
            "2026-12-09",
            Some(crate::config::Atom::Date),
            Value::Datetime(day),
        ),
        ("soon", Some(crate::config::Atom::Date), text("soon")),
    ];
    for (text, atom, want) in cases {
        assert_eq!(super::text_value(text, atom), want, "{text}");
    }
}
