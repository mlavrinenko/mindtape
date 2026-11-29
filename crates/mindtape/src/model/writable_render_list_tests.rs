//! The declared-list half of the literal side: what one write to a `type = [...]`
//! field renders, and what a task already holds there read back. This module
//! sits apart from `model/writable_render_tests.rs`, which was near the linecop
//! cap, along the scalar-versus-list seam. The shared `task_with`, `rendered`,
//! `refused` and `set` helpers stay in the parent test module, and
//! `super::tests` reaches them.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::ValueAtom;
use crate::model::writable::{ExtraField, FieldOp, Writable, WritableError};
use crate::template::RawValue;
use crate::test_support::{bare_task, list_of};

use super::render_op_in;
use super::tests::{refused, rendered, set, task_with};

/// A `["number"]` list renders each item bare, so the value that lands is the
/// value the type allows. `+=` reads the numbers the task already holds and
/// appends one more.
#[test]
fn a_number_list_renders_each_item_bare() {
    let task = task_with(&[(
        "x-scores",
        HVal::Array(vec![HVal::Int(3), HVal::Float(4.0)]),
    )]);
    for (op, expected) in [
        (set("4"), Some("(4,)")),
        (FieldOp::Append("5".to_owned()), Some("(3, 4, 5)")),
        (FieldOp::Append("3".to_owned()), None),
        (
            FieldOp::Set(RawValue::List(vec!["1".to_owned(), "2.5".to_owned()])),
            Some("(1, 2.5)"),
        ),
    ] {
        assert_eq!(
            rendered("x-scores", &op, &task).as_deref(),
            expected,
            "{op:?}"
        );
    }
    assert!(matches!(
        refused("x-scores", &set("high"), &task),
        WritableError::NotANumber { .. }
    ));
}

/// A hand-edited array may hold a null, a nested array or a dict. A write reads
/// back the scalar items, and each one renders as a literal.
#[test]
fn a_list_skips_an_item_no_literal_spells() {
    let task = task_with(&[(
        "x-scores",
        HVal::Array(vec![
            HVal::Int(3),
            HVal::Null,
            HVal::Array(Vec::new()),
            HVal::Dict(std::collections::BTreeMap::new()),
        ]),
    )]);
    assert_eq!(
        rendered("x-scores", &FieldOp::Append("4".to_owned()), &task).as_deref(),
        Some("(3, 4)")
    );
}

/// A list of dates and a list of booleans render their own literal. A list of
/// paths renders text, which a hand-built field can still carry.
#[test]
fn a_date_a_bool_and_a_path_list_render_their_own_literal() {
    let task = bare_task("subject");
    let config = Config::default();
    for (atom, value, expected) in [
        (ValueAtom::Date, "2026-07-01", "(on(2026, 7, 1),)"),
        (ValueAtom::Bool, "true", "(true,)"),
        (ValueAtom::Path, "src/main.rs", "(\"src/main.rs\",)"),
    ] {
        let field = Writable::Extra(ExtraField {
            path: "x-machine".to_owned(),
            ty: list_of(atom),
        });
        assert_eq!(
            render_op_in(&field, &set(value), &task, &config).unwrap(),
            Some(expected.to_owned()),
            "{value}"
        );
    }
}

/// A held bool and a held date read back as the text their own variant spells,
/// so `+=` appends to what the task already holds.
#[test]
fn a_held_bool_and_a_held_date_read_back_as_text() {
    let config = Config::default();
    for (atom, held, item, expected) in [
        (ValueAtom::Bool, HVal::Bool(true), "false", "(true, false)"),
        (
            ValueAtom::Date,
            HVal::Date("2026-07-01".to_owned()),
            "2026-07-02",
            "(on(2026, 7, 1), on(2026, 7, 2))",
        ),
    ] {
        let field = Writable::Extra(ExtraField {
            path: "x-machine".to_owned(),
            ty: list_of(atom),
        });
        let task = task_with(&[("x-machine", HVal::Array(vec![held]))]);
        assert_eq!(
            render_op_in(&field, &FieldOp::Append(item.to_owned()), &task, &config).unwrap(),
            Some(expected.to_owned()),
            "{atom:?}"
        );
    }
}

/// `+=` appends to a declared list field and refuses a declared scalar one,
/// the same as `tags`.
#[test]
fn an_append_reaches_a_declared_list_and_refuses_a_declared_scalar() {
    let task = task_with(&[("x-owners", HVal::Array(vec![HVal::Str("ada".to_owned())]))]);
    assert_eq!(
        rendered("x-owners", &FieldOp::Append("max".to_owned()), &task),
        Some("(\"ada\", \"max\")".to_owned())
    );
    assert_eq!(
        rendered("x-owners", &FieldOp::Append("ada".to_owned()), &task),
        None
    );
    assert!(matches!(
        refused("x-machine", &FieldOp::Append("alpha".to_owned()), &task),
        WritableError::AppendToScalar { .. }
    ));
}
