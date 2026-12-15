//! The pure helpers of add-hook execution: derive field conversion, `dir`
//! expansion and the error wordings, without evaluating a Typst file.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;

use mindtape::config::add_hooks::DeriveAction;
use mindtape::model::writable::{self, Shape, Writable};
use mindtape::{Config, Task};
use typst_harvest::HVal;

use crate::diag::Kind;

use super::{
    Derivation, Outcome, Run, expand, field, field_derive, field_error, field_value, fires,
    macro_value,
};

/// The writable field `name` names in a project that doesn't declare any `x-`
/// field.
fn core(name: &str) -> Writable {
    Writable::Core(writable::get(name).unwrap())
}

/// The text the `task` template's `{name}` macro reads from `task`.
fn macro_text(name: &str, task: &Task, config: &Config) -> Option<String> {
    macro_value(name, "task", task, config)
}

fn run<'a>(config: &'a Config, explicit: &'a BTreeSet<String>) -> Run<'a> {
    Run {
        root: Path::new("."),
        template: "task",
        explicit_set: explicit,
        explicit_dir: false,
        config,
        label: "fixes",
    }
}

#[test]
fn a_derive_without_a_field_is_refused_and_an_explicit_set_wins() {
    for (field, explicit, refused) in [
        (None, BTreeSet::new(), true),
        (
            Some("title".to_owned()),
            BTreeSet::from(["title".to_owned()]),
            false,
        ),
    ] {
        let config = Config::default();
        let run = run(&config, &explicit);
        let mut task = Task::default();
        let mut outcome = Outcome::default();
        let derive = DeriveAction {
            typst: "add.typ".to_owned(),
            function: "classify".to_owned(),
            field,
        };
        let result = field_derive(&derive, &run, &mut task, &mut outcome);
        if refused {
            let err = result.unwrap_err();
            assert!(crate::diag::plain(&err).contains("a derive action needs a field"));
        } else {
            result.unwrap();
        }
        assert!(outcome.touched.is_empty());
        assert!(task.extras.is_empty());
    }
}

#[test]
fn a_derived_value_must_fit_its_field() {
    let config = Config::default();
    let list = core("tags");
    assert_eq!(
        field_value(
            &list,
            &HVal::Array(vec![HVal::Str("a".to_owned())]),
            &config
        ),
        Some(mindtape::RawValue::List(vec!["a".to_owned()]))
    );
    assert!(matches!(list.shape(&config), Some(Shape::List(..))));
    assert_eq!(field_value(&list, &HVal::Int(1), &config), None);

    let assignee = core("title");
    for (value, expected) in [
        (
            HVal::Str("bug".to_owned()),
            Some(mindtape::RawValue::Str("bug".to_owned())),
        ),
        (
            HVal::Date("2026-01-01".to_owned()),
            Some(mindtape::RawValue::Str("2026-01-01".to_owned())),
        ),
        (HVal::Int(1), Some(mindtape::RawValue::Int(1))),
        (HVal::Float(1.5), Some(mindtape::RawValue::Float(1.5))),
        (HVal::Bool(true), Some(mindtape::RawValue::Bool(true))),
        (HVal::Null, None),
    ] {
        assert_eq!(field_value(&assignee, &value, &config), expected);
    }
}

/// A `dir` macro reads the template name and a scalar field's text. A declared
/// `x-` field counts, and a list or an undeclared name does not.
#[test]
fn dir_macros_read_the_template_and_scalars() {
    let config = mindtape::config::parse_config(
        "[tasks.fields.x-machine]\ntype = \"string\"\n\n\
         [tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n",
    )
    .unwrap();
    let task = Task {
        tags: vec!["backend".to_owned()],
        extras: [
            ("x-kind".to_owned(), HVal::Str("bug".to_owned())),
            ("x-machine".to_owned(), HVal::Str("alpha".to_owned())),
        ]
        .into_iter()
        .collect(),
        ..Task::default()
    };
    for (name, want) in [
        ("template", Some("task")),
        ("x-kind", None),
        ("x-machine", Some("alpha")),
        ("priority", None),
        ("tags", None),
        ("x-owners", None),
        ("x-nope", None),
        ("nope", None),
    ] {
        assert_eq!(macro_text(name, &task, &config).as_deref(), want, "{name}");
    }
}

/// A date macro reads the process's pinned or system date, never the draft.
#[test]
fn a_dir_date_macro_reads_the_process_date() {
    let config = Config::default();
    let task = Task::default();
    let (year, month, day) = mindtape::today_ymd();
    for (name, want) in [
        ("date", format!("{year:04}-{month:02}-{day:02}")),
        ("date:YYYY-MM", format!("{year:04}-{month:02}")),
        ("yy", format!("{:02}", year % 100)),
        ("dd", format!("{day:02}")),
    ] {
        assert_eq!(
            macro_value(name, "task", &task, &config),
            Some(want),
            "{name}"
        );
    }
}

#[test]
fn an_unclosed_dir_macro_is_refused() {
    let config = Config::default();
    let task = Task::default();
    let err = expand("tasks/{kind", "task", &task, "fixes", &config).unwrap_err();
    assert!(crate::diag::plain(&err).contains("fixes"), "{err}");
}

#[test]
fn an_unknown_field_is_refused_by_name() {
    let err = field("nope", "fixes", &Config::default()).unwrap_err();
    assert!(crate::diag::plain(&err).contains("nope"), "{err}");
}

/// A declared `x-` field is a field an action may name, and a record field is
/// not: no single literal spells one.
#[test]
fn an_action_names_a_declared_x_field() {
    let config = mindtape::config::parse_config(
        "[tasks.fields.x-machine]\ntype = \"string\"\n\n\
         [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" } }\n",
    )
    .unwrap();
    assert_eq!(
        field("x-machine", "fixes", &config).unwrap().name(),
        "x-machine"
    );
    assert_eq!(
        field("x-goals", "fixes", &config).unwrap().name(),
        "x-goals"
    );
}

#[test]
fn the_error_wordings_name_the_field_and_hook() {
    let call = Derivation::of("add.typ", "classify");
    crate::diag::assert_plain(
        &call.type_error("tags", "fixes"),
        "error: on.add fixes: a derive returned a value the field cannot hold: \
         'tags' via 'add.typ:classify'\n",
    );

    let write = field_error(
        writable::WritableError::NotANumber {
            field: "priority".to_owned(),
            value: "high".to_owned(),
        },
        "fixes",
    );
    crate::diag::assert_plain(
        &write,
        "error: on.add fixes: a number is expected: 'high' for field 'priority'\n",
    );
    assert_eq!(write.kind(), Kind::Failed);

    crate::diag::assert_plain(
        &call.fail("boom", "fixes"),
        "error: on.add fixes: add.typ:classify: boom\n",
    );
}

#[test]
fn a_malformed_when_is_refused_by_the_hook_label() {
    for (when, label, needle) in [
        ("template", "fixes", "fixes"),
        ("kind ==", "broken", "expected expression"),
    ] {
        let config = Config::default();
        let explicit = BTreeSet::new();
        let mut run = run(&config, &explicit);
        run.label = label;
        let task = Task::default();
        let hook = mindtape::config::add_hooks::AddHook {
            name: Some(label.to_owned()),
            when: when.to_owned(),
            before: Vec::new(),
            after: Vec::new(),
        };
        let err = fires(&hook, &task, &task, &run).unwrap_err();
        let text = crate::diag::plain(&err);
        assert!(
            text.starts_with(&format!("error: on.add {label}: ")),
            "{text}"
        );
        assert!(text.contains(needle), "{text}");
        assert_eq!(err.kind(), Kind::Failed);
    }
}

#[test]
fn a_derived_write_error_names_the_hook_and_the_call() {
    let call = Derivation::of("add.typ", "classify");
    let diag = call.field_error(
        writable::WritableError::ManyValues {
            field: "tags".to_owned(),
        },
        "fixes",
    );
    crate::diag::assert_plain(
        &diag,
        "error: on.add fixes: one value is expected: 'tags'\n\
         note: derived by: 'add.typ:classify'\n",
    );
    assert_eq!(diag.kind(), Kind::Failed);
}

/// A hook action that sets a removed core field points at its declared `x-`
/// replacement.
#[test]
fn an_unknown_hook_field_points_at_its_declared_replacement() {
    let config = mindtape::parse_config("[tasks.fields.x-assignee]\ntype = \"string\"\n").unwrap();
    let err = field("assignee", "fixes", &config).unwrap_err();
    let text = crate::diag::plain(&err);
    assert!(text.contains("use x-assignee instead"), "{text}");
}
