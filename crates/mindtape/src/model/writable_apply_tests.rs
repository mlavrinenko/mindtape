//! Unit tests for the write side: a value reflected in a [`Task`] before a
//! caller renders it.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{Atom, Atoms, Shape};
use crate::model::Task;
use crate::model::writable::{ExtraField, FieldOp, Writable, WritableError, WritableField};
use crate::template::RawValue;
use crate::test_support::{
    bare_task, declared_field, declared_fields_config, list_of, writable_field,
};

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

/// A `Set` of one text value on a declared field.
fn assign(text: &str) -> FieldOp {
    FieldOp::Set(RawValue::Str(text.to_owned()))
}

/// Set a declared list field to `items`, unwrapping the result.
fn set_list_in(task: &mut Task, name: &str, items: &[&str], config: &Config) {
    let items = items.iter().map(|item| (*item).to_owned()).collect();
    applied(task, name, &FieldOp::Set(RawValue::List(items)), config);
}

/// Apply one write to a declared field, unwrapping the result.
fn applied(task: &mut Task, name: &str, op: &FieldOp, config: &Config) {
    apply_op_in(task, &declared_field(name), op, config).unwrap();
}

/// The refusal one write to a declared field earns.
fn refused(task: &mut Task, name: &str, op: &FieldOp, config: &Config) -> WritableError {
    apply_op_in(task, &declared_field(name), op, config).unwrap_err()
}

/// A `Writable::Extra` built by hand, against a config that does not declare
/// it.
fn hand_built(ty: Shape) -> Writable {
    Writable::Extra(ExtraField {
        path: "x-machine".to_owned(),
        ty,
    })
}

/// A list of a list, which no single literal spells.
fn list_of_list() -> Shape {
    Shape::list(list_of(Atom::String))
}

/// A `Writable::Extra` for `x-reviewed`, declared as a date-time.
fn timestamped() -> Writable {
    Writable::Extra(ExtraField {
        path: "x-reviewed".to_owned(),
        ty: Shape::atom(Atom::DateTime),
    })
}

#[test]
fn apply_sets_and_appends_the_task_fields() {
    let mut task = bare_task("subject");

    for (field, op) in [
        set("title", "Renamed"),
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
    assert!(
        apply_op(
            &mut task,
            writable_field("start"),
            &FieldOp::Set(RawValue::Str("next tuesday".to_owned())),
        )
        .is_err(),
        "start=next tuesday"
    );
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
    set_list_in(&mut task, "x-owners", &["ada"], &config);
    for item in ["max", "max"] {
        applied(
            &mut task,
            "x-owners",
            &FieldOp::Append(item.to_owned()),
            &config,
        );
    }
    assert_eq!(
        task.extras.get("x-owners"),
        Some(&HVal::Array(vec![
            HVal::Str("ada".to_owned()),
            HVal::Str("max".to_owned()),
        ]))
    );
}

/// A `date-time` field holds the quoted timestamp, and refuses a bare date.
#[test]
fn a_date_time_field_holds_a_timestamp_and_refuses_a_date() {
    let mut task = bare_task("subject");
    let config = Config::default();
    apply_op_in(
        &mut task,
        &timestamped(),
        &assign("2026-12-09T08:00:00"),
        &config,
    )
    .unwrap();
    assert_eq!(
        task.extras.get("x-reviewed"),
        Some(&HVal::Str("2026-12-09T08:00:00".to_owned()))
    );
    let err = apply_op_in(&mut task, &timestamped(), &assign("2026-12-09"), &config).unwrap_err();
    assert!(matches!(err, WritableError::NotADateTime { .. }), "{err:?}");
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
            apply_op_in(&mut task, &declared_field(name), &assign(value), &config).is_err(),
            "{name}"
        );
    }
    for (name, op, message) in [
        (
            "x-machine",
            FieldOp::Append("alpha".to_owned()),
            "+= appends to a list field",
        ),
        ("x-goals", assign("3"), "a record field is a hand edit"),
        (
            "x-goals.impact",
            assign("3"),
            "a record leaf is a hand edit",
        ),
    ] {
        assert_eq!(
            refused(&mut task, name, &op, &config).to_string(),
            message,
            "{name}"
        );
    }
}

/// A `["number"]` list lands as numbers, so a task `mt add` renders carries
/// the values its own type accepts. `+=` reads the numbers already there.
#[test]
fn a_number_list_lands_as_numbers() {
    let mut task = bare_task("subject");
    let config = declared_fields_config();
    set_list_in(&mut task, "x-scores", &["3", "4.5"], &config);
    assert_eq!(
        task.extras.get("x-scores"),
        Some(&HVal::Array(vec![HVal::Float(3.0), HVal::Float(4.5)]))
    );
    applied(
        &mut task,
        "x-scores",
        &FieldOp::Append("5".to_owned()),
        &config,
    );
    assert_eq!(
        task.extras.get("x-scores"),
        Some(&HVal::Array(vec![
            HVal::Float(3.0),
            HVal::Float(4.5),
            HVal::Float(5.0),
        ]))
    );
    assert!(matches!(
        refused(&mut task, "x-scores", &assign("high"), &config),
        WritableError::NotANumber { .. }
    ));
}

/// A list of a list has no element atom. A write refuses it rather than filing
/// a string where the type declares an array.
#[test]
fn a_list_of_a_list_is_refused() {
    let mut task = bare_task("subject");
    let field = hand_built(list_of_list());
    assert!(matches!(
        apply_op_in(&mut task, &field, &assign("a"), &Config::default()),
        Err(WritableError::Record { .. })
    ));
}

/// The load refuses a `path` field, and a hand-built one still cannot hold a
/// value: the writer has no path reader.
#[test]
fn a_hand_built_path_field_is_refused() {
    let mut task = bare_task("subject");
    let field = hand_built(Shape::atom(Atom::Path));
    assert!(matches!(
        apply_op_in(
            &mut task,
            &field,
            &assign("src/main.rs"),
            &Config::default()
        ),
        Err(WritableError::WrongShape { .. })
    ));
}

/// A `Writable::Extra` built by hand against a config that does not declare it
/// still writes, by the type it carries.
#[test]
fn a_hand_built_extra_writes_by_its_carried_type() {
    let mut task = bare_task("subject");
    let field = hand_built(Shape::atom(Atom::Bool));
    apply_op_in(&mut task, &field, &assign("false"), &Config::default()).unwrap();
    assert_eq!(task.extras.get("x-machine"), Some(&HVal::Bool(false)));
}

/// A union of atoms has no single element atom. A write refuses it.
#[test]
fn a_union_atom_is_refused() {
    let mut task = bare_task("subject");
    let field = hand_built(Shape::Atom(
        Atoms::new(vec![Atom::String, Atom::Int], false),
        Default::default(),
    ));
    assert!(matches!(
        apply_op_in(&mut task, &field, &assign("a"), &Config::default()),
        Err(WritableError::Record { .. })
    ));
}
