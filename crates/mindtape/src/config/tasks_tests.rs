#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use std::collections::BTreeMap;

use super::{FieldConfig, TasksConfig, expand_dict_refs, validate_emit_imports};
use crate::config::TagsConfig;
use crate::config::dicts::{DictSpec, Dicts, compile_dicts_rootless};
use crate::config::field_literal::FieldLiteral;
use crate::config::value_type::{Atom, Shape};
use serde_json::Value;

/// Compile a `Dicts` from `(name, values)` pairs, inline `values` only, which
/// takes no project root.
fn dicts(spec: &[(&str, &[&str])]) -> Dicts {
    let map: BTreeMap<String, DictSpec> = spec
        .iter()
        .map(|(name, values)| {
            let spec = DictSpec {
                values: values.iter().map(|v| (*v).to_owned()).collect(),
                ..DictSpec::default()
            };
            ((*name).to_owned(), spec)
        })
        .collect();
    compile_dicts_rootless(&map).expect("inline-only dicts always compile")
}

/// A `TasksConfig` whose only non-default setting is `emit_imports`.
fn emit_tasks(entries: &[&str]) -> TasksConfig {
    TasksConfig {
        emit_imports: entries.iter().copied().map(str::to_owned).collect(),
        ..TasksConfig::default()
    }
}

/// A root-absolute `.typ` module the project holds passes.
#[test]
fn a_present_root_absolute_module_passes() {
    let dir = crate::test_support::tempdir();
    crate::test_support::write_file(dir.path(), "truth/prelude/2/lib.typ", "");
    let tasks = emit_tasks(&["/truth/prelude/2/lib.typ"]);
    assert_eq!(validate_emit_imports(&tasks, dir.path()), Ok(()));
}

/// A relative path, a `..` segment, a non-`.typ` file and a missing module are
/// each refused, each naming the key.
#[test]
fn a_bad_emit_import_is_refused() {
    let dir = crate::test_support::tempdir();
    crate::test_support::write_file(dir.path(), "notes.md", "");
    for (entry, expected) in [
        ("truth/prelude/2/lib.typ", "root-absolute"),
        ("/", "an entry is empty"),
        ("/truth/../lib.typ", "`..`"),
        ("/notes.md", "`.typ`"),
        ("/truth/prelude/2/lib.typ", "does not exist"),
    ] {
        let err = validate_emit_imports(&emit_tasks(&[entry]), dir.path()).unwrap_err();
        assert!(err.contains(expected), "{entry}: {err}");
        assert!(err.contains("tasks.emit-imports"), "{entry}: {err}");
    }
}

/// A `//` entry leaves an absolute remainder after the one stripped slash. The
/// entry points outside the project, and validation refuses it. The same path
/// with one leading `/` specifies a module under the root, and passes.
#[test]
fn a_double_slash_path_is_refused_and_a_single_slash_one_passes() {
    let dir = crate::test_support::tempdir();
    crate::test_support::write_file(dir.path(), "truth/prelude/2/lib.typ", "");
    let err = validate_emit_imports(&emit_tasks(&["//tmp/x.typ"]), dir.path()).unwrap_err();
    assert!(err.contains("resolves outside the project root"), "{err}");
    assert!(err.contains("tasks.emit-imports"), "{err}");

    let accepted = emit_tasks(&["/truth/prelude/2/lib.typ"]);
    assert_eq!(validate_emit_imports(&accepted, dir.path()), Ok(()));
}

/// No `@` entry anywhere leaves both lists exactly as declared.
#[test]
fn a_list_with_no_at_refs_is_untouched() {
    let mut tasks = TasksConfig {
        tags: TagsConfig {
            allowed: vec!["swept".to_owned(), "size".to_owned()],
            ..TagsConfig::default()
        },
        ..TasksConfig::default()
    };
    expand_dict_refs(&mut tasks, &dicts(&[])).unwrap();
    assert_eq!(tasks.tags.allowed, ["swept", "size"]);
}

/// A `TasksConfig` whose only setting is one field of `ty`.
fn one_field(name: &str, ty: crate::config::DeclaredType) -> TasksConfig {
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(
        name.to_owned(),
        FieldConfig {
            ty,
            ..FieldConfig::default()
        },
    );
    tasks
}

/// The `enum` `name` carries after `expand_dict_refs` reads `entry` against a
/// dictionary of `entries`.
fn expanded(
    name: &str,
    ty: Shape,
    entry: &str,
    dict_name: &str,
    entries: &[&str],
) -> Vec<FieldLiteral> {
    let mut tasks = one_field(name, enum_type(ty, &[entry]));
    expand_dict_refs(&mut tasks, &dicts(&[(dict_name, entries)])).unwrap();
    enum_of(&tasks, name)
}

/// `[tasks.tags] allowed`'s expansion applies equally to a
/// `[tasks.fields.<name>] type`'s `enum`.
#[test]
fn a_dict_ref_in_a_field_s_enum_expands() {
    assert_eq!(
        expanded(
            "x-kind",
            Shape::atom(Atom::String),
            "@dicts.kinds",
            "kinds",
            &["bug", "chore"]
        ),
        [
            FieldLiteral::Str("bug".into()),
            FieldLiteral::Str("chore".into())
        ]
    );
}

/// A list field's `enum` sits inside `items`, and a `@dicts.<name>` entry there
/// expands the same way. The refusal quotes the key the project wrote.
#[test]
fn a_dict_ref_inside_items_expands() {
    let machines = Shape::list(Shape::atom(Atom::String));
    assert_eq!(
        expanded(
            "x-machine",
            machines.clone(),
            "@dicts.machines",
            "machines",
            &["web-1", "db-1"]
        ),
        [
            FieldLiteral::Str("db-1".into()),
            FieldLiteral::Str("web-1".into())
        ]
    );
    let mut unknown = one_field("x-machine", enum_type(machines, &["@dicts.ghost"]));
    let err = expand_dict_refs(&mut unknown, &dicts(&[])).unwrap_err();
    assert!(
        err.contains("tasks.fields.x-machine.type.items.enum: unknown dict: 'ghost'"),
        "{err}"
    );
}

/// An unknown ref in `tags.allowed` and one in a field's `enum` are
/// both reported, joined into the one returned message.
#[test]
fn unknown_refs_in_both_lists_are_joined_into_one_error() {
    let mut tasks = one_field(
        "x-kind",
        enum_type(Shape::atom(Atom::String), &["@dicts.phantom"]),
    );
    tasks.tags = TagsConfig {
        allowed: vec!["@dicts.ghost".to_owned()],
        ..TagsConfig::default()
    };
    let err = expand_dict_refs(&mut tasks, &dicts(&[])).unwrap_err();
    assert!(
        err.contains("tasks.tags.allowed: unknown dict: 'ghost'"),
        "{err}"
    );
    assert!(
        err.contains("tasks.fields.x-kind.type.enum: unknown dict: 'phantom'"),
        "{err}"
    );
}

/// An `enum` entry is the literal the field's type spells. A number, a float
/// and a bool each parse as themselves, and text stays text.
#[test]
fn a_values_entry_parses_as_the_literal_it_is_written_as() {
    let config = crate::config::parse_config(
        "[tasks.fields.x-points]\ntype = { type = \"number\", enum = [1, 2.5, \"3\"] }\n\n\
         [tasks.fields.x-shipped]\ntype = { type = \"boolean\", enum = [true, false] }\n",
    )
    .unwrap();
    assert_eq!(
        enum_of(&config.tasks, "x-points"),
        [
            FieldLiteral::Int(1),
            FieldLiteral::Float(2.5),
            FieldLiteral::Str("3".into())
        ]
    );
    assert_eq!(
        enum_of(&config.tasks, "x-shipped"),
        [FieldLiteral::Bool(true), FieldLiteral::Bool(false)]
    );
}

/// `default` and `examples` take the same literals. A `number` field's example
/// parses as a number, and a list field's examples as a list of them.
#[test]
fn a_default_and_an_example_parse_as_literals() {
    let config = crate::config::parse_config(
        "[tasks.fields.x-points]\ntype = \"number\"\ndefault = 3\nexamples = [1.5]\n\n\
         [tasks.fields.x-scores]\ntype = { type = \"array\", items = \"number\" }\nexamples = [1, 2]\n",
    )
    .unwrap();
    let points = &config.tasks.fields["x-points"];
    assert_eq!(points.default, Some(FieldLiteral::Int(3)));
    assert_eq!(points.examples, [FieldLiteral::Float(1.5)]);
    assert_eq!(
        config.tasks.fields["x-scores"].examples,
        [FieldLiteral::Int(1), FieldLiteral::Int(2)]
    );
}

/// A `TasksConfig` whose only setting is one `x-points` field of `enum`.
fn points(values: &[FieldLiteral]) -> TasksConfig {
    let mut ty = Shape::atom(Atom::Number);
    let entries: Vec<Value> = values.iter().map(super::literal_value).collect();
    ty.constraints_mut().insert("enum", Value::Array(entries));
    let mut tasks = TasksConfig::default();
    tasks.fields.insert(
        "x-points".to_owned(),
        FieldConfig {
            ty: ty.into(),
            ..FieldConfig::default()
        },
    );
    tasks
}

/// `ty` carrying `values` as its `enum`, on the shape that holds one entry: the
/// element type of a list, and the scalar otherwise.
fn enum_type(ty: Shape, values: &[&str]) -> crate::config::DeclaredType {
    let entries: Vec<Value> = values
        .iter()
        .map(|value| Value::String((*value).to_owned()))
        .collect();
    let mut ty = ty;
    ty.entry_constraints_mut()
        .insert("enum", Value::Array(entries));
    ty.into()
}

/// The `enum` a field's `type` carries, as the literals it spells.
fn enum_of(tasks: &TasksConfig, name: &str) -> Vec<FieldLiteral> {
    let ty = tasks.fields[name].ty.ty();
    ty.entry_type().unwrap_or(ty).constraints().enum_literals()
}

/// The dedup key is the canonical text, so `enum = [1, "1"]` on a `number`
/// field keeps one entry rather than two that both render `1`.
#[test]
fn a_values_list_dedups_by_canonical_text() {
    let mut tasks = points(&[
        FieldLiteral::Int(1),
        FieldLiteral::Str("1".to_owned()),
        FieldLiteral::Float(1.0),
        FieldLiteral::Int(2),
    ]);
    expand_dict_refs(&mut tasks, &dicts(&[])).unwrap();
    assert_eq!(
        enum_of(&tasks, "x-points"),
        [FieldLiteral::Int(1), FieldLiteral::Int(2)]
    );
}

/// A `@dicts.<name>` entry on a non-string field expands to string entries, which the
/// type then reads. An entry that does not parse keeps its place, and the load
/// check reports it rather than the expansion hiding it.
#[test]
fn a_dict_ref_on_a_number_field_expands_to_readable_entries() {
    let mut tasks = points(&[FieldLiteral::Str("@dicts.scores".to_owned())]);
    expand_dict_refs(&mut tasks, &dicts(&[("scores", &["1", "2", "three"])])).unwrap();
    assert_eq!(
        enum_of(&tasks, "x-points"),
        [
            FieldLiteral::Str("1".to_owned()),
            FieldLiteral::Str("2".to_owned()),
            FieldLiteral::Str("three".to_owned())
        ]
    );
}

/// `[tasks.recur] due-field` names the date field the `"due"` anchor reads, so
/// a config that names none fails the load rather than every task that recurs.
#[test]
fn an_empty_recur_due_field_fails_the_config() {
    let config = crate::config::parse_config("[tasks.recur]\ndue-field = \"\"\n").unwrap();
    let text = config.validate().unwrap_err().text;
    assert!(text.contains("tasks.recur.due-field"), "{text}");
}

/// The default names `x-due`, so a config that leaves the key out loads.
#[test]
fn the_default_recur_due_field_loads() {
    let config = crate::config::parse_config("").unwrap();
    assert_eq!(config.tasks.recur.due_field, "x-due");
    assert!(config.validate().is_ok(), "{:?}", config.validate());
}
