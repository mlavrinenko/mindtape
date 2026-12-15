//! Load-time type checks on a display rule's `when` expression.
#![allow(clippy::unwrap_used)]

use crate::config::parse_config;

fn error(when: &str) -> String {
    let quoted = when.replace('"', "\\\"");
    let config = parse_config(&format!(
        "[tasks.fields.x-difficulty]\ntype = {{ type = \"integer\" }}\n\
         display = [{{ when = \"{quoted}\", value = \"x\" }}]\n"
    ))
    .unwrap();
    config.validate().unwrap_err().to_string()
}

#[test]
fn a_wrong_type_comparison_is_a_config_error() {
    let text = error("value < \"m\"");
    assert!(
        text.contains("tasks.fields.x-difficulty.display[0].when"),
        "{text}"
    );
    assert!(text.contains("cannot compare"), "{text}");
}

#[test]
fn a_non_boolean_when_is_a_config_error() {
    assert!(error("value").contains("must answer a bool"));
}

#[test]
fn representative_covers_scalar_and_record_shapes() {
    let config = parse_config(
        "[tasks.fields.x-b]\ntype = \"boolean\"\n\
         [tasks.fields.x-s]\ntype = \"string\"\n\
         [tasks.fields.x-l]\ntype = { type = \"array\", items = \"string\" }\n\
         [tasks.fields.x-o]\ntype = { type = \"object\", properties = { key = \"string\" } }\n",
    )
    .unwrap();
    let shape = |name: &str| config.tasks.fields.get(name).unwrap().ty.ty();
    assert!(matches!(
        super::representative(shape("x-b")),
        (crate::model::fields::FieldValue::Bool(true), _)
    ));
    assert!(matches!(
        super::representative(shape("x-s")),
        (crate::model::fields::FieldValue::Str(_), _)
    ));
    assert!(matches!(
        super::representative(shape("x-l")),
        (crate::model::fields::FieldValue::List(_), _)
    ));
    assert!(matches!(
        super::representative(shape("x-o")),
        (crate::model::fields::FieldValue::Missing, _)
    ));
}
