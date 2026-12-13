#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use super::{derived_extra, derived_hval, derived_type, is_derived};
use crate::config::Config;
use crate::model::Task;
use crate::model::fields::FieldValue;
use crate::parse_config;

/// A config declaring one collector named `name` whose `returns` is the TOML
/// value `returns`.
fn config_with(name: &str, returns: &str) -> Config {
    parse_config(&format!(
        "[[tasks.collectors]]\nname = \"{name}\"\nquery = {{ section = \"Changes\", pattern = \"x\" }}\nreturns = {returns}\n"
    ))
    .unwrap()
}

/// A task carrying `value` as the collector `name`'s result.
fn task_with(name: &str, value: HVal) -> Task {
    let mut task = crate::test_support::bare_task("a");
    task.derived.insert(name.to_owned(), value);
    task
}

/// The value `name` reads on `task` under `config`.
fn read(config: &Config, task: &Task, name: &str) -> FieldValue {
    derived_extra(task, name, derived_type(config, name))
}

#[test]
fn a_derived_name_is_the_prefix_and_a_record_path() {
    assert!(is_derived("derived.score"));
    assert!(is_derived("derived.goals.effect"));
    assert!(!is_derived("score"));
    assert!(!is_derived("x-score"));
}

#[test]
fn the_declared_returns_type_resolves_a_record_path() {
    let config = config_with(
        "goals",
        "{ type = \"object\", properties = { effect = \"string\" } }",
    );
    assert_eq!(
        derived_type(&config, "derived.goals.effect").map(crate::config::Shape::describe),
        Some("\"string\"".to_owned())
    );
    assert_eq!(derived_type(&config, "derived.goals.nope"), None);
    assert_eq!(derived_type(&config, "derived.nope"), None);
}

#[test]
fn a_missing_collector_value_reads_missing() {
    let config = config_with("score", "\"number\"");
    let task = crate::test_support::bare_task("a");
    assert_eq!(derived_hval(&task, "derived.score"), None);
    assert_eq!(read(&config, &task, "derived.score"), FieldValue::Missing);
}

#[test]
fn a_number_reads_as_a_number() {
    let config = config_with("score", "\"number\"");
    let task = task_with("score", HVal::Int(6));
    assert_eq!(read(&config, &task, "derived.score"), FieldValue::Num(6.0));
}

/// A collector's `returns` type is what reads the value. A date reads as its
/// ISO text whether the collector wrote a date or the text of one.
#[test]
fn a_date_reads_as_its_iso_text() {
    let config = config_with("reviewed", "\"date\"");
    for value in [
        HVal::Date("2026-12-06".to_owned()),
        HVal::Str("2026-12-06".to_owned()),
    ] {
        let task = task_with("reviewed", value);
        assert_eq!(
            read(&config, &task, "derived.reviewed"),
            FieldValue::Str("2026-12-06".to_owned())
        );
    }
}

#[test]
fn a_list_reads_as_its_items() {
    let config = config_with("changes", "{ type = \"array\", items = \"path\" }");
    let task = task_with(
        "changes",
        HVal::Array(vec![
            HVal::Str("src/a.rs".to_owned()),
            HVal::Str("src/b.rs".to_owned()),
        ]),
    );
    assert_eq!(
        read(&config, &task, "derived.changes"),
        FieldValue::List(vec![
            FieldValue::Str("src/a.rs".to_owned()),
            FieldValue::Str("src/b.rs".to_owned()),
        ])
    );
}

#[test]
fn a_record_reads_as_a_record_and_its_leaf_reads_by_its_own_type() {
    let config = config_with(
        "goals",
        "{ type = \"object\", properties = { effect = \"string\" } }",
    );
    let task = task_with(
        "goals",
        HVal::Dict(std::collections::BTreeMap::from([(
            "effect".to_owned(),
            HVal::Str("readable".to_owned()),
        )])),
    );
    assert_eq!(
        read(&config, &task, "derived.goals"),
        FieldValue::Record(Vec::new())
    );
    assert_eq!(
        read(&config, &task, "derived.goals.effect"),
        FieldValue::Str("readable".to_owned())
    );
}
