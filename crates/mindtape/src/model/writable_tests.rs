//! Unit tests for the writable-field vocabulary: the core table, the lookups
//! over it, and the `x-` fields a project declares.
#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::config::value_type::{ValueAtom, ValueType};
use crate::test_support::declared_fields_config;

use super::{
    ELSEWHERE, ExtraField, ListSource, Shape, WRITABLE, Writable, WritableError, elsewhere, get,
    get_in, is_list, names, names_in,
};

#[test]
fn the_table_is_the_emitters_field_order() {
    assert_eq!(
        names().collect::<Vec<_>>(),
        [
            "title",
            "priority",
            "difficulty",
            "kind",
            "assignee",
            "waits-on",
            "tags",
            "due",
            "start",
        ]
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
        ty: ValueType::Atom(ValueAtom::Number),
    });
    assert_eq!(extra.name(), "x-goals");
}

/// A core field's shape is its table entry's. A declared field's comes from
/// its type, and a record or a dotted path has none.
#[test]
fn a_writable_shape_comes_from_the_table_or_the_declared_type() {
    let config = declared_fields_config();
    assert!(matches!(
        Writable::Core(get("tags").unwrap()).shape(&config),
        Some(Shape::List(ListSource::Core(_)))
    ));
    for (name, atom) in [
        ("x-owners", ValueAtom::String),
        ("x-scores", ValueAtom::Number),
    ] {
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
    assert!(
        get_in("x-goals.impact", &config)
            .unwrap()
            .shape(&config)
            .is_none()
    );
}

/// A list of anything but a scalar has no shape, because no single literal
/// spells one item. A `path` field has none either: the load refuses the type,
/// and a hand-built field still cannot render one.
#[test]
fn a_list_of_a_non_scalar_and_a_path_have_no_shape() {
    let config = Config::default();
    for ty in [
        ValueType::List(Box::new(ValueType::List(Box::new(ValueType::Atom(
            ValueAtom::String,
        ))))),
        ValueType::List(Box::new(ValueType::Record(
            std::collections::BTreeMap::new(),
        ))),
        ValueType::Atom(ValueAtom::Path),
    ] {
        let field = ExtraField {
            path: "x-machine".to_owned(),
            ty,
        };
        assert!(field.shape(&config).is_none(), "{field:?}");
    }
}

/// A scalar type is its own atom, and a list or a record has none, so a list
/// of either spells no single item.
#[test]
fn a_scalar_type_is_its_own_atom() {
    assert_eq!(
        super::scalar_atom(&ValueType::Atom(ValueAtom::Date)),
        Some(ValueAtom::Date)
    );
    assert_eq!(
        super::scalar_atom(&ValueType::List(Box::new(ValueType::Atom(
            ValueAtom::Number
        )))),
        None
    );
    assert_eq!(
        super::scalar_atom(&ValueType::Record(std::collections::BTreeMap::new())),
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
    assert_eq!(field.ty, ValueType::Atom(ValueAtom::String));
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
        ty: ValueType::Atom(ValueAtom::Bool),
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
