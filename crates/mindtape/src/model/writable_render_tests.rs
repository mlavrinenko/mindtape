//! Unit tests for the literal side: what one write renders to, and what a task
//! already carries read back.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::config::value_type::{ValueAtom, ValueType};
use crate::model::Task;
use crate::model::numeric::NumValue;
use crate::model::writable::{ExtraField, FieldOp, Shape, Writable, WritableError, WritableField};
use crate::template::RawValue;
use crate::test_support::{
    bare_task, declared_field, declared_fields_config, list_of, writable_field,
};

use super::{
    current_literal, current_literal_in, current_raw, current_raw_in, render_op, render_op_in,
};

/// A task carrying `entries` in its `x-` slots.
fn task_with(entries: &[(&str, HVal)]) -> Task {
    let mut task = bare_task("subject");
    for (name, value) in entries {
        task.extras.insert((*name).to_owned(), value.clone());
    }
    task
}

/// The literal one write to a declared field renders.
fn rendered(name: &str, op: &FieldOp, task: &Task) -> Option<String> {
    render_op_in(&declared_field(name), op, task, &declared_fields_config()).unwrap()
}

/// The refusal one write to a declared field earns.
fn refused(name: &str, op: &FieldOp, task: &Task) -> WritableError {
    render_op_in(&declared_field(name), op, task, &declared_fields_config()).unwrap_err()
}

/// The raw value a declared field reads back.
fn raw(name: &str, task: &Task) -> Option<RawValue> {
    current_raw_in(&declared_field(name), task, &declared_fields_config())
}

/// The literal a declared field reads back.
fn literal(name: &str, task: &Task) -> Option<String> {
    current_literal_in(&declared_field(name), task, &declared_fields_config())
}

/// A `Set` of one text value.
fn set(text: &str) -> FieldOp {
    FieldOp::Set(RawValue::Str(text.to_owned()))
}

#[test]
fn a_text_field_renders_a_quoted_escaped_literal() {
    let task = bare_task("subject");
    assert_eq!(
        render_op(writable_field("title"), &set("say \"hi\""), &task).unwrap(),
        Some("\"say \\\"hi\\\"\"".to_owned())
    );
}

/// A number renders bare and a date renders an `on(y, m, d)` call, and each
/// refuses a value its shape cannot spell.
#[test]
fn a_number_and_a_date_render_their_own_literal() {
    let task = bare_task("subject");
    for (name, value, expected) in [
        ("priority", "8", "8"),
        ("difficulty", "2.5", "2.5"),
        ("due", "2026-07-01", "on(2026, 7, 1)"),
        ("start", "2026-07-02", "on(2026, 7, 2)"),
    ] {
        assert_eq!(
            render_op(writable_field(name), &set(value), &task).unwrap(),
            Some(expected.to_owned()),
            "{name}"
        );
    }
    for (name, value) in [
        ("priority", "high"),
        ("priority", "inf"),
        ("due", "next tuesday"),
    ] {
        assert!(
            render_op(writable_field(name), &set(value), &task).is_err(),
            "{name}={value}"
        );
    }
}

#[test]
fn a_set_on_a_list_is_one_item_and_an_append_keeps_the_rest() {
    let mut task = bare_task("subject");
    task.tags = vec!["backend".to_owned()];
    let tags = writable_field("tags");

    assert_eq!(
        render_op(tags, &set("docs"), &task).unwrap(),
        Some("(\"docs\",)".to_owned())
    );
    assert_eq!(
        render_op(tags, &FieldOp::Append("auth".to_owned()), &task).unwrap(),
        Some("(\"backend\", \"auth\")".to_owned())
    );
    assert_eq!(
        render_op(tags, &FieldOp::Append("backend".to_owned()), &task).unwrap(),
        None
    );
}

#[test]
fn a_whole_array_replaces_a_list_field() {
    let task = bare_task("subject");
    let op = FieldOp::Set(RawValue::List(vec!["a".to_owned(), "b".to_owned()]));
    assert_eq!(
        render_op(writable_field("tags"), &op, &task).unwrap(),
        Some("(\"a\", \"b\")".to_owned())
    );
}

#[test]
fn an_append_to_a_scalar_names_the_field() {
    let task = bare_task("subject");
    let err = render_op(
        writable_field("priority"),
        &FieldOp::Append("8".to_owned()),
        &task,
    )
    .unwrap_err();
    assert!(err.to_string().contains("list"));
    assert!(matches!(
        err,
        WritableError::AppendToScalar { field } if field == "priority"
    ));
}

/// A `WritableField` the table does not hold reads as nothing, so a caller
/// that reaches one leaves the slot alone rather than writing a guess.
#[test]
fn a_field_the_table_does_not_hold_reads_as_nothing() {
    const UNKNOWN: WritableField = WritableField {
        name: "nope",
        shape: Shape::Text,
    };
    let task = bare_task("subject");
    assert_eq!(current_raw(&UNKNOWN, &task), None);
    assert_eq!(current_literal(&UNKNOWN, &task), None);
}

/// A declared field renders the literal its type spells: a string quoted, a
/// number bare, a date as `on(y, m, d)`, a bool bare, a list as an array.
#[test]
fn a_declared_field_renders_the_literal_its_type_spells() {
    let task = bare_task("subject");
    for (name, value, expected) in [
        ("x-machine", "alpha", "\"alpha\""),
        ("x-points", "3", "3"),
        ("x-due", "2026-07-01", "on(2026, 7, 1)"),
        ("x-shipped", "true", "true"),
        ("x-owners", "max", "(\"max\",)"),
    ] {
        assert_eq!(
            rendered(name, &set(value), &task),
            Some(expected.to_owned()),
            "{name}"
        );
    }
}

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

/// A record field earns the record refusal and a dotted path the leaf one,
/// until a dict-key span edit lands.
#[test]
fn a_record_field_and_a_dotted_path_are_refused() {
    let task = bare_task("subject");
    assert!(matches!(
        refused("x-goals", &set("3"), &task),
        WritableError::Record { field } if field == "x-goals"
    ));
    assert!(matches!(
        refused("x-goals.impact", &set("3"), &task),
        WritableError::Leaf { field } if field == "x-goals.impact"
    ));
}

/// A declared field refuses a value its type cannot spell, naming the field.
#[test]
fn a_declared_field_refuses_a_value_its_type_cannot_spell() {
    let task = bare_task("subject");
    for (name, value) in [
        ("x-points", "high"),
        ("x-due", "next tuesday"),
        ("x-shipped", "yes"),
    ] {
        assert!(
            matches!(
                refused(name, &set(value), &task),
                WritableError::NotANumber { .. }
                    | WritableError::NotADate { .. }
                    | WritableError::NotABool { .. }
            ),
            "{name}"
        );
    }
}

#[test]
fn current_raw_and_current_literal_read_what_the_task_holds() {
    let mut task = bare_task("subject");
    task.kind = Some("feat".to_owned());
    task.due = Some("2026-03-04".to_owned());
    task.priority = Some(NumValue::Label("high".to_owned()));
    task.tags = vec!["a".to_owned(), "b".to_owned()];

    for (name, expected) in [
        ("kind", Some(RawValue::Str("feat".to_owned()))),
        ("due", Some(RawValue::Str("2026-03-04".to_owned()))),
        ("priority", Some(RawValue::Str("high".to_owned()))),
        (
            "tags",
            Some(RawValue::List(vec!["a".to_owned(), "b".to_owned()])),
        ),
        ("assignee", None),
    ] {
        assert_eq!(current_raw(writable_field(name), &task), expected, "{name}");
    }

    for (name, expected) in [
        ("kind", Some("\"feat\"")),
        ("due", Some("on(2026, 3, 4)")),
        ("priority", Some("\"high\"")),
        ("tags", Some("(\"a\", \"b\")")),
        ("assignee", None),
    ] {
        assert_eq!(
            current_literal(writable_field(name), &task).as_deref(),
            expected,
            "{name}"
        );
    }

    // A number reads as its text form for a slot's kind coercion, `3` rather
    // than a float an `int` slot refuses.
    task.priority = Some(NumValue::Num(3.0));
    assert_eq!(
        current_raw(writable_field("priority"), &task),
        Some(RawValue::Str("3".to_owned()))
    );
}

/// `current_raw_in` and `current_literal_in` read a core field through the
/// same rules as the plain readers.
#[test]
fn current_raw_in_and_current_literal_in_read_a_core_field() {
    let mut task = bare_task("subject");
    task.due = Some("2026-03-04".to_owned());
    let field = Writable::Core(writable_field("due"));
    assert_eq!(
        current_raw_in(&field, &task, &Config::default()),
        Some(RawValue::Str("2026-03-04".to_owned()))
    );
    assert_eq!(
        current_literal_in(&field, &task, &Config::default()).as_deref(),
        Some("on(2026, 3, 4)")
    );
}

/// A declared field reads back as the value the task holds, by its type: a
/// date as `on(y, m, d)`, a list as its array, a bool bare.
#[test]
fn a_declared_field_reads_back_by_its_type() {
    let task = task_with(&[
        ("x-machine", HVal::Str("alpha".to_owned())),
        ("x-due", HVal::Date("2026-07-01".to_owned())),
        ("x-shipped", HVal::Bool(true)),
        ("x-owners", HVal::Array(vec![HVal::Str("ada".to_owned())])),
    ]);

    for (name, expected) in [
        ("x-machine", Some(RawValue::Str("alpha".to_owned()))),
        ("x-shipped", Some(RawValue::Bool(true))),
        ("x-owners", Some(RawValue::List(vec!["ada".to_owned()]))),
    ] {
        assert_eq!(raw(name, &task), expected, "{name}");
    }
    for (name, expected) in [
        ("x-due", Some("on(2026, 7, 1)")),
        ("x-machine", Some("\"alpha\"")),
        ("x-owners", Some("(\"ada\",)")),
    ] {
        assert_eq!(literal(name, &task).as_deref(), expected, "{name}");
    }
}

/// An absent declared field reads as nothing, and so does a dict, which no slot
/// takes. A record field's literal is the dict the file spells, and a record
/// leaf reads as nothing until a dict-key span edit lands.
#[test]
fn an_absent_or_unrenderable_declared_field_reads_as_nothing() {
    let absent = bare_task("subject");
    assert_eq!(raw("x-machine", &absent), None);
    assert_eq!(literal("x-machine", &absent), None);

    let dict = task_with(&[("x-goals", HVal::Dict(std::collections::BTreeMap::new()))]);
    assert_eq!(raw("x-goals", &dict), None);
    assert_eq!(literal("x-goals", &dict).as_deref(), Some("(:)"));
    assert_eq!(raw("x-goals.impact", &dict), None);
    assert_eq!(literal("x-goals.impact", &dict), None);

    let null = task_with(&[("x-machine", HVal::Null)]);
    assert_eq!(raw("x-machine", &null), None);
}

/// A declared list field reads as its array even when the task holds a scalar
/// there, the contract a core list keeps.
#[test]
fn a_declared_list_reads_as_an_array_whatever_the_task_holds() {
    let task = task_with(&[("x-owners", HVal::Str("ada".to_owned()))]);
    assert_eq!(raw("x-owners", &task), Some(RawValue::List(Vec::new())));
}

/// A declared field's value renders as the task file already spells it when
/// the type is not a date, so a number round-trips.
#[test]
fn a_declared_field_renders_its_held_value_verbatim() {
    let task = task_with(&[("x-points", HVal::Float(2.5))]);
    assert_eq!(literal("x-points", &task).as_deref(), Some("2.5"));
}

/// A date the type cannot read stays quoted. A message then still shows what
/// the project wrote.
#[test]
fn an_unreadable_date_keeps_its_quotes() {
    let task = task_with(&[("x-due", HVal::Str("soon".to_owned()))]);
    assert_eq!(literal("x-due", &task).as_deref(), Some("\"soon\""));
}

/// A `Writable::Extra` built by hand against a config that does not declare it
/// still renders, by the type it carries.
#[test]
fn a_hand_built_extra_renders_by_its_carried_type() {
    let task = bare_task("subject");
    let field = Writable::Extra(ExtraField {
        path: "x-machine".to_owned(),
        ty: ValueType::Atom(ValueAtom::Bool),
    });
    assert_eq!(
        render_op_in(&field, &set("false"), &task, &Config::default()).unwrap(),
        Some("false".to_owned())
    );
}

/// Every shape a scalar field accepts, and the two a scalar refuses.
#[test]
fn scalar_text_renders_each_value_and_refuses_arrays() {
    let title = "title";
    assert_eq!(super::scalar_text(title, &RawValue::Int(3)).unwrap(), "3");
    assert_eq!(
        super::scalar_text(title, &RawValue::Float(2.5)).unwrap(),
        "2.5"
    );
    assert_eq!(
        super::scalar_text(title, &RawValue::Bool(true)).unwrap(),
        "true"
    );
    assert!(matches!(
        super::scalar_text(title, &RawValue::List(Vec::new())),
        Err(WritableError::ManyValues { .. })
    ));
    assert!(matches!(
        super::scalar_text(title, &RawValue::Links(Vec::new())),
        Err(WritableError::WrongShape { .. })
    ));
}

/// A list field accepts a whole array or one scalar, never a link list.
#[test]
fn list_items_accepts_arrays_and_scalars_but_refuses_links() {
    let tags = "tags";
    assert_eq!(
        super::list_items(tags, &RawValue::List(vec!["a".to_owned()])).unwrap(),
        ["a"]
    );
    assert_eq!(
        super::list_items(tags, &RawValue::Str("a".to_owned())).unwrap(),
        ["a"]
    );
    assert!(matches!(
        super::list_items(tags, &RawValue::Links(Vec::new())),
        Err(WritableError::WrongShape { .. })
    ));
}

/// A framework number renders as its label in both the raw and the Typst form,
/// because the score needs config to resolve.
#[test]
fn a_framework_number_renders_as_its_label() {
    let framework = NumValue::Framework {
        name: "ice".to_owned(),
        inputs: std::collections::BTreeMap::new(),
    };
    assert_eq!(super::num_raw(&framework), RawValue::Str("ice".to_owned()));
    assert_eq!(super::num_literal(&framework), "\"ice\"");
}
