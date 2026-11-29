//! Unit tests for the write side: a value reflected in a [`Task`] before a
//! caller renders it.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{ValueAtom, ValueType};
use crate::model::numeric::NumValue;
use crate::model::writable::{ExtraField, FieldOp, Writable, WritableField};
use crate::template::RawValue;
use crate::test_support::{bare_task, declared_field, declared_fields_config, writable_field};

use super::{apply_op, apply_op_in};

/// A `Set` of one scalar on a core field.
fn set(name: &str, value: &str) -> (&'static WritableField, FieldOp) {
    (
        writable_field(name),
        FieldOp::Set(RawValue::Str(value.to_owned())),
    )
}

/// A `Set` of a whole array on a core field.
fn set_list(name: &str, items: &[&str]) -> (&'static WritableField, FieldOp) {
    let items = items.iter().map(|item| (*item).to_owned()).collect();
    (writable_field(name), FieldOp::Set(RawValue::List(items)))
}

#[test]
fn apply_sets_and_appends_the_task_fields() {
    let mut task = bare_task("subject");

    for (field, op) in [
        set("title", "Renamed"),
        set("kind", "feat"),
        set("assignee", "ada"),
        set("priority", "8"),
        set("difficulty", "2.5"),
        set("due", "2026-12-01"),
        set("start", "2026-11-01"),
        set_list("tags", &["backend"]),
        set_list("waits-on", &["ci:abc"]),
        (writable_field("tags"), FieldOp::Append("auth".to_owned())),
        (writable_field("tags"), FieldOp::Append("auth".to_owned())),
        (
            writable_field("waits-on"),
            FieldOp::Append("ci:def".to_owned()),
        ),
    ] {
        apply_op(&mut task, field, &op).unwrap();
    }

    assert_eq!(task.title, "Renamed");
    assert_eq!(task.kind.as_deref(), Some("feat"));
    assert_eq!(task.assignee.as_deref(), Some("ada"));
    assert_eq!(task.priority, Some(NumValue::Num(8.0)));
    assert_eq!(task.difficulty, Some(NumValue::Num(2.5)));
    assert_eq!(task.due.as_deref(), Some("2026-12-01"));
    assert_eq!(task.start.as_deref(), Some("2026-11-01"));
    assert_eq!(task.tags, ["backend", "auth"]);
    assert_eq!(task.waits_on, ["ci:abc", "ci:def"]);
}

/// `apply_op_in` writes a core field through the same coercion as `apply_op`.
#[test]
fn apply_op_in_writes_a_core_field() {
    let mut task = bare_task("subject");
    apply_op_in(
        &mut task,
        &Writable::Core(writable_field("title")),
        &FieldOp::Set(RawValue::Str("Renamed".to_owned())),
        &Config::default(),
    )
    .unwrap();
    assert_eq!(task.title, "Renamed");
}

/// A value the field's shape cannot spell never reaches the task.
#[test]
fn apply_refuses_a_bad_date_and_a_label_on_a_numeric_field() {
    let mut task = bare_task("subject");
    for (name, value) in [("due", "soon"), ("priority", "high")] {
        assert!(
            apply_op(
                &mut task,
                writable_field(name),
                &FieldOp::Set(RawValue::Str(value.to_owned())),
            )
            .is_err(),
            "{name}={value}"
        );
    }
}

/// A writable field table entry the writer has no task slot for is a shape
/// error, not a silent no-op.
#[test]
fn a_field_the_writer_does_not_know_is_a_shape_error() {
    const UNKNOWN: crate::model::writable::WritableField = crate::model::writable::WritableField {
        name: "nope",
        shape: crate::model::writable::Shape::Text,
    };
    let mut task = bare_task("subject");
    assert!(matches!(
        super::set(&mut task, &UNKNOWN, &RawValue::Str("x".to_owned())),
        Err(crate::model::writable::WritableError::WrongShape { .. })
    ));
}

/// `append_to_task` refuses a `+=` on a scalar by name.
#[test]
fn appending_to_a_scalar_is_named() {
    let mut task = bare_task("subject");
    assert!(matches!(
        super::append_to_task(&mut task, writable_field("title"), "x"),
        Err(crate::model::writable::WritableError::AppendToScalar { field }) if field == "title"
    ));
}

/// A declared field lands in `task.extras` as the `HVal` its type holds, so a
/// task `mt add` renders carries the value its own type accepts.
#[test]
fn a_declared_field_lands_as_the_hval_its_type_holds() {
    let mut task = bare_task("subject");
    let config = declared_fields_config();
    for (name, value, held) in [
        ("x-machine", "alpha", HVal::Str("alpha".to_owned())),
        ("x-points", "2.5", HVal::Float(2.5)),
        ("x-count", "3", HVal::Int(3)),
        ("x-shipped", "true", HVal::Bool(true)),
        ("x-due", "2026-07-01", HVal::Date("2026-07-01".to_owned())),
    ] {
        apply_op_in(
            &mut task,
            &declared_field(name),
            &FieldOp::Set(RawValue::Str(value.to_owned())),
            &config,
        )
        .unwrap();
        assert_eq!(task.extras.get(name), Some(&held), "{name}");
    }
}

/// A declared list field takes a whole array, and `+=` appends one item
/// without repeating one it already holds.
#[test]
fn a_declared_list_takes_an_array_and_appends_without_repeating() {
    let mut task = bare_task("subject");
    let config = declared_fields_config();
    apply_op_in(
        &mut task,
        &declared_field("x-owners"),
        &FieldOp::Set(RawValue::List(vec!["ada".to_owned()])),
        &config,
    )
    .unwrap();
    for item in ["max", "max"] {
        apply_op_in(
            &mut task,
            &declared_field("x-owners"),
            &FieldOp::Append(item.to_owned()),
            &config,
        )
        .unwrap();
    }
    assert_eq!(
        task.extras.get("x-owners"),
        Some(&HVal::Array(vec![
            HVal::Str("ada".to_owned()),
            HVal::Str("max".to_owned()),
        ]))
    );
}

/// A declared field refuses what its type cannot hold, and a record field and
/// a dotted path earn the hand-edit refusal.
#[test]
fn a_declared_field_refuses_what_it_cannot_hold() {
    let mut task = bare_task("subject");
    let config = declared_fields_config();
    for (name, value) in [
        ("x-points", "high"),
        ("x-count", "2.5"),
        ("x-due", "soon"),
        ("x-shipped", "yes"),
    ] {
        assert!(
            apply_op_in(
                &mut task,
                &declared_field(name),
                &FieldOp::Set(RawValue::Str(value.to_owned())),
                &config,
            )
            .is_err(),
            "{name}"
        );
    }
    assert!(matches!(
        apply_op_in(
            &mut task,
            &declared_field("x-machine"),
            &FieldOp::Append("alpha".to_owned()),
            &config,
        ),
        Err(crate::model::writable::WritableError::AppendToScalar { .. })
    ));
    for name in ["x-goals", "x-goals.impact"] {
        assert!(
            matches!(
                apply_op_in(
                    &mut task,
                    &declared_field(name),
                    &FieldOp::Set(RawValue::Str("3".to_owned())),
                    &config,
                ),
                Err(crate::model::writable::WritableError::Record { .. })
            ),
            "{name}"
        );
    }
}

/// A `Writable::Extra` built by hand against a config that does not declare it
/// still writes, by the type it carries.
#[test]
fn a_hand_built_extra_writes_by_its_carried_type() {
    let mut task = bare_task("subject");
    let field = Writable::Extra(ExtraField {
        path: "x-machine".to_owned(),
        ty: ValueType::Atom(ValueAtom::Bool),
    });
    apply_op_in(
        &mut task,
        &field,
        &FieldOp::Set(RawValue::Str("false".to_owned())),
        &Config::default(),
    )
    .unwrap();
    assert_eq!(task.extras.get("x-machine"), Some(&HVal::Bool(false)));
}
