//! Unit tests for the writable-field vocabulary: the core table, the lookups
//! over it, and the `x-` fields a project declares.
#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::config::value_type::{Atom, Shape as ValueShape};
use crate::test_support::declared_fields_config;

use super::{
    ELSEWHERE, ExtraField, ListSource, Shape, WRITABLE, Writable, WritableError, elsewhere, get,
    get_in, is_list, names, names_in, removed,
};

#[test]
fn the_table_is_the_emitters_field_order() {
    assert_eq!(
        names().collect::<Vec<_>>(),
        ["title", "waits-on", "tags", "due", "start",]
    );
}

#[test]
fn only_the_two_array_fields_are_lists() {
    assert!(is_list("tags"));
    assert!(is_list("waits-on"));
    assert!(!is_list("title"));
    assert!(!is_list("due"));
    assert!(!is_list("nope"));
}

#[test]
fn dir_is_refused_with_the_add_or_rename_hint() {
    assert!(get("dir").is_none());
    let hint = elsewhere("dir").unwrap();
    assert!(hint.contains("--dir"));
    assert!(hint.contains("mt mv only renames"));
}

#[test]
fn the_table_has_no_duplicate_names() {
    let mut seen: Vec<&str> = names().collect();
    let total = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), total);
    assert_eq!(seen.len(), WRITABLE.len());
}

/// Every core field names itself, and a declared `x-` field names the
/// `task.with(…)` argument its path's root spells.
#[test]
fn a_writable_names_the_argument_a_write_replaces() {
    assert_eq!(Writable::Core(get("title").unwrap()).name(), "title");
    let extra = Writable::Extra(ExtraField {
        path: "x-goals.impact".to_owned(),
        ty: ValueShape::atom(Atom::Number),
    });
    assert_eq!(extra.name(), "x-goals");
}

/// A core field's shape is its table entry's. A declared field's comes from
/// its type, and a record has none. A dotted path takes the shape its leaf
/// declares.
#[test]
fn a_writable_shape_comes_from_the_table_or_the_declared_type() {
    let config = declared_fields_config();
    assert!(matches!(
        Writable::Core(get("tags").unwrap()).shape(&config),
        Some(Shape::List(ListSource::Core(_)))
    ));
    for (name, atom) in [("x-owners", Atom::String), ("x-scores", Atom::Number)] {
        assert!(
            matches!(
                get_in(name, &config).unwrap().shape(&config),
                Some(Shape::List(ListSource::Extra(inner))) if inner == atom
            ),
            "{name}"
        );
    }
    assert!(matches!(
        get_in("x-shipped", &config).unwrap().shape(&config),
        Some(Shape::Bool)
    ));
    assert!(get_in("x-goals", &config).unwrap().shape(&config).is_none());
    assert!(matches!(
        get_in("x-goals.impact", &config).unwrap().shape(&config),
        Some(Shape::Num)
    ));
}

/// A list of anything but a scalar has no shape, because no single literal
/// spells one item. A `path` field has none either: the load refuses the type,
/// and a hand-built field still cannot render one.
#[test]
fn a_list_of_a_non_scalar_and_a_path_have_no_shape() {
    let config = Config::default();
    for ty in [
        ValueShape::list(ValueShape::list(ValueShape::atom(Atom::String))),
        ValueShape::list(ValueShape::record(std::collections::BTreeMap::new())),
        ValueShape::atom(Atom::Path),
    ] {
        let field = ExtraField {
            path: "x-machine".to_owned(),
            ty,
        };
        assert!(field.shape(&config).is_none(), "{field:?}");
    }
}

/// A dotted path whose leaf is a list earns the list refusal: `=` would
/// replace the whole list the author laid out.
#[test]
fn a_dotted_path_to_a_list_earns_the_list_refusal() {
    let mut config = Config::default();
    config.tasks.fields.insert(
        "x-goals".to_owned(),
        crate::config::FieldConfig {
            ty: ValueShape::record(std::collections::BTreeMap::from([(
                "tags".to_owned(),
                ValueShape::list(ValueShape::atom(Atom::String)),
            )]))
            .into(),
            ..crate::config::FieldConfig::default()
        },
    );
    let field = get_in("x-goals.tags", &config).unwrap();
    assert!(matches!(
        field.shape_or_refuse(&config),
        Err(WritableError::ListLeaf { field }) if field == "x-goals.tags"
    ));
}

/// A hand-built path whose leaf the carried type does not carry earns the
/// record refusal, the same as a whole record.
#[test]
fn a_hand_built_path_the_type_lacks_earns_the_record_refusal() {
    let field = ExtraField {
        path: "x-goals.nope".to_owned(),
        ty: ValueShape::record(std::collections::BTreeMap::from([(
            "impact".to_owned(),
            ValueShape::atom(Atom::Number),
        )])),
    };
    assert!(matches!(
        field.shape_or_refuse(&Config::default()),
        Err(WritableError::Record { field }) if field == "x-goals.nope"
    ));
}

/// The shape `mt set` renders for a field whose `type` is `ty`.
fn shape_of_field(ty: ValueShape) -> Option<Shape> {
    let mut config = Config::default();
    config.tasks.fields.insert(
        "x-goals".to_owned(),
        crate::config::FieldConfig {
            ty: ty.into(),
            ..crate::config::FieldConfig::default()
        },
    );
    get_in("x-goals", &config).unwrap().shape(&config)
}

/// A union renders the first branch that has a shape, so `mt set` writes the
/// scalar branch rather than calling the field a record. A union of a record
/// alone has no shape, and a write still refuses it.
#[test]
fn a_union_renders_the_first_branch_that_has_a_shape() {
    use crate::config::value_type::UnionKind;
    let record = || {
        ValueShape::record(std::collections::BTreeMap::from([(
            "reason".to_owned(),
            ValueShape::atom(Atom::String),
        )]))
    };
    let scalar_first = ValueShape::union(
        vec![ValueShape::atom(Atom::String), record()],
        UnionKind::OneOf,
    );
    assert!(matches!(shape_of_field(scalar_first), Some(Shape::Text)));
    let record_first = ValueShape::union(
        vec![record(), ValueShape::atom(Atom::Int)],
        UnionKind::AnyOf,
    );
    assert!(matches!(shape_of_field(record_first), Some(Shape::Num)));
    let record_only = ValueShape::union(vec![record()], UnionKind::OneOf);
    assert!(shape_of_field(record_only).is_none());
}

/// A scalar type is its own atom, and a list or a record has none, so a list
/// of either spells no single item.
#[test]
fn a_scalar_type_is_its_own_atom() {
    assert_eq!(
        super::scalar_atom(&ValueShape::atom(Atom::Date)),
        Some(Atom::Date)
    );
    assert_eq!(
        super::scalar_atom(&ValueShape::list(ValueShape::atom(Atom::Number))),
        None
    );
    assert_eq!(
        super::scalar_atom(&ValueShape::record(std::collections::BTreeMap::new())),
        None
    );
}

/// A declared `x-` name resolves to the path and the type its config spells,
/// and a dotted path resolves through its root.
#[test]
fn a_declared_name_resolves_to_its_path_and_type() {
    let config = declared_fields_config();
    let Some(Writable::Extra(field)) = get_in("x-machine", &config) else {
        panic!("x-machine is declared");
    };
    assert_eq!(field.path, "x-machine");
    assert_eq!(field.ty, ValueShape::atom(Atom::String));
    assert!(field.is_leaf());

    let Some(Writable::Extra(field)) = get_in("x-goals.impact", &config) else {
        panic!("x-goals is declared");
    };
    assert_eq!(field.path, "x-goals.impact");
    assert!(!field.is_leaf());
}

/// A core name wins over a declaration, an undeclared `x-` name resolves to
/// nothing, and so does a name that is neither.
#[test]
fn only_a_declared_x_name_resolves() {
    let config = declared_fields_config();
    assert!(matches!(get_in("title", &config), Some(Writable::Core(_))));
    assert!(get_in("x-undeclared", &config).is_none());
    assert!(get_in("x-undeclared.leaf", &config).is_none());
    assert!(get_in("titel", &config).is_none());
    assert!(get_in("dir", &config).is_none());
}

/// A dotted path must point at a key the declared type carries. A misspelled
/// leaf reads as an unknown field rather than as a record.
#[test]
fn a_dotted_path_must_name_a_key_the_type_carries() {
    let config = declared_fields_config();
    assert!(get_in("x-goals.impact", &config).is_some());
    assert!(get_in("x-goals.imapct", &config).is_none());
    assert!(get_in("x-goals.impact.deeper", &config).is_none());
}

/// The names a refusal and the completer list: the core ones, then each
/// declared `x-` field a write can render. A record is absent, because a write
/// cannot render one.
#[test]
fn the_names_add_each_declared_field_a_write_can_render() {
    let config = declared_fields_config();
    let listed: Vec<&str> = names_in(&config).collect();
    let core: Vec<&str> = names().collect();
    assert_eq!(listed.get(..core.len()), Some(core.as_slice()));
    assert_eq!(
        listed.get(core.len()..),
        Some(
            [
                "x-count",
                "x-due",
                "x-machine",
                "x-owners",
                "x-points",
                "x-scores",
                "x-shipped",
            ]
            .as_slice()
        )
    );
    assert!(!listed.contains(&"x-goals"));
}

/// A config that declares nothing lists the core fields alone, which is what
/// `mt set --help` outside a project shows.
#[test]
fn a_config_with_no_fields_lists_the_core_names_alone() {
    let config = Config::default();
    assert_eq!(
        names_in(&config).collect::<Vec<_>>(),
        names().collect::<Vec<_>>()
    );
}

/// The carried type still renders the literal, so a field the config does not
/// declare keeps the type `get_in` resolved.
#[test]
fn a_field_the_config_does_not_declare_keeps_its_type() {
    let config = Config::default();
    let field = ExtraField {
        path: "x-machine".to_owned(),
        ty: ValueShape::atom(Atom::Bool),
    };
    assert!(matches!(field.shape(&config), Some(Shape::Bool)));
}

/// Each refusal carries the field it is about, so a caller can quote it back.
#[test]
fn every_refusal_carries_the_field_name() {
    for error in [
        WritableError::AppendToScalar {
            field: "title".to_owned(),
        },
        WritableError::NotANumber {
            field: "priority".to_owned(),
            value: "high".to_owned(),
        },
        WritableError::NotADate {
            field: "due".to_owned(),
            value: "soon".to_owned(),
        },
        WritableError::NotABool {
            field: "x-shipped".to_owned(),
            value: "yes".to_owned(),
        },
        WritableError::ManyValues {
            field: "title".to_owned(),
        },
        WritableError::WrongShape {
            field: "title".to_owned(),
        },
        WritableError::Record {
            field: "x-goals".to_owned(),
        },
    ] {
        assert!(!error.to_string().is_empty());
    }
}

/// A record field and a record leaf each carry the path the token named, so a
/// caller can quote it back.
#[test]
fn a_hand_edit_refusal_carries_the_path() {
    for error in [
        WritableError::Record {
            field: "x-goals".to_owned(),
        },
        WritableError::Leaf {
            field: "x-goals.impact".to_owned(),
        },
    ] {
        assert!(!error.to_string().is_empty());
    }
}

/// The table a refusal reads is the one the writer refuses by name, so a name
/// cannot be both writable and owned elsewhere.
#[test]
fn no_elsewhere_name_is_writable() {
    for (name, _) in ELSEWHERE {
        assert!(get(name).is_none(), "{name}");
    }
}

/// A core field the cut removed points at the record that replaces it. A name
/// that never was core has no replacement to point at.
#[test]
fn a_removed_core_field_names_its_record() {
    assert_eq!(
        removed("priority"),
        Some("use x-priority.impact=<n> (and its siblings) instead; derived.priority scores it")
    );
    assert_eq!(removed("title"), None);
}
