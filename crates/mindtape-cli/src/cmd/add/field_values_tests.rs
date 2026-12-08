//! Unit tests for the non-slot field split. The write itself belongs to
//! `tests/it/add_fields_e2e.rs`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mindtape::model::writable::{self, Writable};
use mindtape::{Config, FieldOp, RawValue};

use super::{leaves, names, touched, upsert};
use crate::cmd::add::support_tests::{specs_of, x_config};
use crate::cmd::add::values::Collected;

/// The specs of a template with one `title` slot, and the config declaring
/// every `x-` field the tests write.
fn title_slot() -> (Vec<mindtape::SlotSpec>, Config) {
    (specs_of(r#"#f(title: slot("title"))"#), x_config())
}

fn collected(ops: &[(&str, FieldOp)]) -> Collected {
    Collected {
        ops: ops
            .iter()
            .map(|(name, op)| ((*name).to_owned(), op.clone()))
            .collect(),
    }
}

#[test]
fn a_field_with_no_slot_is_touched_in_operation_order() {
    let specs = specs_of(r#"#f(title: slot("title"))"#);
    let values = collected(&[
        ("tags", FieldOp::Append("b".to_owned())),
        (
            "start",
            FieldOp::Set(RawValue::Str("2026-01-01".to_owned())),
        ),
        ("tags", FieldOp::Set(RawValue::List(vec!["a".to_owned()]))),
    ]);
    let fields = touched(&values, &specs, &Config::default());
    assert_eq!(names(&fields), ["tags", "start"]);
    assert_eq!(fields[0].1.len(), 2);
    assert!(matches!(fields[0].1[0], FieldOp::Append(_)));
    assert_eq!(fields[1].1.len(), 1);
}

#[test]
fn a_field_the_template_exposes_as_a_slot_is_not_touched() {
    let specs = specs_of(r#"#f(tags: slot("tags", kind: "list"))"#);
    let values = collected(&[("tags", FieldOp::Append("a".to_owned()))]);
    assert!(touched(&values, &specs, &Config::default()).is_empty());
}

/// A declared `x-` field the template has no slot for reaches the writer, and a
/// record field does not: no single literal spells one.
#[test]
fn a_declared_field_with_no_slot_is_touched() {
    let (specs, config) = title_slot();
    let values = collected(&[
        ("x-machine", FieldOp::Set(RawValue::Str("alpha".to_owned()))),
        ("x-owners", FieldOp::Append("max".to_owned())),
        ("x-goals", FieldOp::Set(RawValue::Str("3".to_owned()))),
    ]);
    let fields = touched(&values, &specs, &config);
    assert_eq!(names(&fields), ["x-machine", "x-owners"]);
}

/// A declared `x-` field the template exposes as a slot belongs to the slot.
/// The writer leaves it alone.
#[test]
fn a_declared_field_the_template_exposes_as_a_slot_is_not_touched() {
    let specs = specs_of(r#"#f(x-machine: slot("x-machine"))"#);
    let values = collected(&[("x-machine", FieldOp::Set(RawValue::Str("alpha".to_owned())))]);
    assert!(touched(&values, &specs, &x_config()).is_empty());
}

/// Two operations on one dotted path land in one entry, in caller order. The
/// last one wins.
#[test]
fn two_operations_on_one_leaf_share_an_entry() {
    let (specs, config) = title_slot();
    let values = collected(&[
        (
            "x-goals.impact",
            FieldOp::Set(RawValue::Str("1".to_owned())),
        ),
        (
            "x-goals.impact",
            FieldOp::Set(RawValue::Str("2".to_owned())),
        ),
    ]);
    let found = leaves(&values, &specs, &config);
    assert_eq!(names(&found), ["x-goals"]);
    assert_eq!(found[0].1.len(), 2);
}

/// A leaf entry with no operation leaves the source alone. `upsert` never
/// splices an empty literal into the file.
#[test]
fn upsert_skips_a_leaf_with_no_operation() {
    let source = mindtape::typst_task!(r#"(title: "Do thing")"#);
    let task = mindtape::Task::default();
    let config = x_config();
    let field = writable::get_in("x-goals.impact", &config).unwrap();
    assert_eq!(
        upsert(source, &[], &[(field, Vec::new())], &task, &config).unwrap(),
        source
    );
}

#[test]
fn upsert_skips_a_field_the_task_does_not_hold() {
    let source = mindtape::typst_task!(r#"(title: "Do thing")"#);
    let task = mindtape::Task::default();
    assert_eq!(
        upsert(
            source,
            &[Writable::Core(writable::get("start").unwrap())],
            &[],
            &task,
            &Config::default()
        )
        .unwrap(),
        source
    );
}
