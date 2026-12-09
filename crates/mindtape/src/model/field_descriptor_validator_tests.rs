//! The compiled validator behind a field's `type`: the constraints `mt check`
//! enforces, and the shape check that still runs first.
//!
//! The fixtures are `field_descriptor_tests`'s. A case here reads the same
//! `x-machine` descriptor a case there does.
//!
//! [`the_check_agrees_with_the_validator_over_a_corpus`] is the gate. For every
//! schema and value a project can write, `mt check` must give the answer the
//! validator gives. A keyword `mt` reads its own way fails it, and
//! `field_descriptor_corpus_tests` keeps the corpus spelling every keyword the
//! subset allows.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};
use typst_harvest::HVal;

use super::Breach;
use super::corpus_tests::{Verdict, corpus};
use super::tests::{breaches, checked, config, machine, nowhere};
use crate::config::schema_validator::compile;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::Shape;
use crate::test_support::{dict, list, text};

/// The `x-machine` field whose `type` is `schema`, as a config reads it.
fn typed(schema: &serde_json::Value) -> FieldConfig {
    FieldConfig {
        ty: Shape::from_schema(schema)
            .expect("the schema is in the subset")
            .into(),
        ..FieldConfig::default()
    }
}

/// The one breach `value` draws at `x-machine`, or `None` when it draws none.
fn one_breach(schema: &Value, value: &HVal) -> Option<Breach> {
    let field = typed(schema);
    let mut drawn = breaches(&machine(&checked(config(field))), value);
    assert!(drawn.len() <= 1, "{schema} {value:?} drew {drawn:?}");
    drawn.pop()
}

/// A `minimum` the value falls below refuses it, and the refusal quotes the
/// schema and the key declaring it.
#[test]
fn a_value_below_the_minimum_is_refused() {
    let problem = one_breach(&json!({"type": "integer", "minimum": 1}), &HVal::Int(0))
        .expect("0 is below the minimum");
    assert_eq!(
        problem.problem.text,
        "0 is outside `type = { type = \"integer\", minimum = 1 }`"
    );
    assert_eq!(
        problem.problem.hint.as_deref(),
        Some("[tasks.fields.x-machine] declares it")
    );
}

/// A value the constraints accept draws nothing, so the check is not a blanket
/// refusal.
#[test]
fn a_value_inside_the_constraints_passes() {
    let field = typed(&json!({"type": "integer", "minimum": 1}));
    assert!(breaches(&machine(&checked(config(field))), &HVal::Int(1)).is_empty());
}

/// An `enum` refuses a value outside it. The allowed set answers rather than
/// the compiled validator, and its message lists the nearest entry.
#[test]
fn a_value_outside_the_enum_is_refused() {
    let problem = one_breach(&json!({"type": "string", "enum": ["a", "b"]}), &text("c"))
        .expect("`c` is outside the enum");
    assert_eq!(problem.problem.text, "`c` is not an allowed value");
}

/// A record's `required` name refuses a dict that omits it, and the shape check
/// reports it before the validator runs.
#[test]
fn a_record_missing_a_required_name_is_refused() {
    let schema = json!({
        "type": "object",
        "properties": {"effect": "string"},
        "required": ["effect"],
    });
    let problem =
        one_breach(&schema, &dict(&[("impact", HVal::Int(3))])).expect("the record omits `effect`");
    assert_eq!(problem.problem.text, "takes a record, got (\"impact\": 3)");
}

/// A `date-time` field holds a local timestamp, which the validator reads as
/// RFC 3339 and would refuse for its missing offset. The atom reads the
/// spelling, so the value passes and a bare date still fails.
#[test]
fn a_local_timestamp_passes_a_date_time_field() {
    let schema = json!({"type": "string", "format": "date-time"});
    let field = typed(&schema);
    let checked = checked(config(field));
    let machine = machine(&checked);
    assert!(breaches(&machine, &text("2026-12-09T08:00:00")).is_empty());
    assert!(!breaches(&machine, &text("2026-12-09")).is_empty());
}

/// A config built in memory carries no compiled validator, and the shape check
/// then runs alone rather than refusing every value.
#[test]
fn a_config_without_a_compiled_validator_checks_the_shape_alone() {
    let field = typed(&json!({"type": "integer", "minimum": 1}));
    assert!(breaches(&machine(&config(field)), &HVal::Int(0)).is_empty());
}

/// A union's record branch names the leaf it rejects. The `oneOf` keyword
/// reports at the value, and the branch error it carries names the leaf.
#[test]
fn a_union_names_the_leaf_its_record_branch_rejects() {
    let schema = json!({
        "oneOf": [
            {"const": "neutral"},
            {"type": "object", "properties": {"reason": {"type": "string", "enum": ["a", "b"]}}},
        ],
    });
    let problem = one_breach(&schema, &dict(&[("reason", text("c"))]))
        .expect("`c` is outside the leaf's enum");
    assert_eq!(
        (problem.problem.text.as_str(), problem.leaf.as_deref()),
        ("`c` is not an allowed value", Some("reason"))
    );
}

/// A record closes by default, so a value that is a record and carries a key
/// the record does not declare names that key rather than the value.
#[test]
fn a_record_names_the_key_it_does_not_declare() {
    let schema = json!({"type": "object", "properties": {"effect": "string"}});
    let problem = one_breach(
        &schema,
        &dict(&[("effect", text("helps")), ("extra", text("x"))]),
    )
    .expect("the record does not declare `extra`");
    assert_eq!(problem.problem.text, "a record does not declare this key");
    assert_eq!(problem.leaf.as_deref(), Some("extra"));
    assert_eq!(
        problem.problem.hint.as_deref(),
        Some(
            "[tasks.fields.x-machine] declares `type = { type = \"object\", properties = { \
             effect = \"string\" } }`"
        )
    );
}

/// A record's `enum` refuses a value outside it. A record has no text to quote,
/// and the refusal then quotes the schema the way every other constraint does.
#[test]
fn a_record_outside_its_enum_is_refused() {
    let schema = json!({
        "type": "object",
        "properties": {"k": "string"},
        "enum": [{"k": "v"}],
    });
    let problem = one_breach(&schema, &dict(&[("k", text("not-v"))]))
        .expect("the record is outside the enum");
    assert_eq!(
        problem.problem.text,
        "(\"k\": \"not-v\") is outside `type = { type = \"object\", properties = { k = \
         \"string\" }, enum = [{ k = \"v\" }] }`"
    );
}

/// A record's property outside its `enum` names the value the validator
/// refused, not the whole record.
#[test]
fn a_record_property_outside_its_enum_names_the_value() {
    let schema = json!({
        "type": "object",
        "properties": {"k": {"type": "string", "enum": ["v"]}},
    });
    let problem = one_breach(&schema, &dict(&[("k", text("w"))]))
        .expect("`w` is outside the property's enum");
    assert_eq!(problem.problem.text, "`w` is not an allowed value");
    assert_eq!(problem.leaf.as_deref(), Some("k"));
}

/// A leaf two records deep outside its `enum` spells out the path to the leaf.
/// The nearest value comes from the list the validator gives, not from the
/// field's own set, which is empty.
#[test]
fn a_leaf_outside_its_enum_names_the_path_and_the_nearest_value() {
    let schema = json!({
        "type": "object",
        "additionalProperties": {
            "type": "object",
            "additionalProperties": {
                "type": "object",
                "properties": {
                    "effect": {"type": "string", "enum": ["helps", "hinders", "neutral"]},
                    "reason": "string",
                },
            },
        },
    });
    let value = dict(&[(
        "product",
        dict(&[(
            "readable-tasks",
            dict(&[("effect", text("hlps")), ("reason", text("typo"))]),
        )]),
    )]);
    let problem = one_breach(&schema, &value).expect("`hlps` is outside the leaf's enum");
    assert_eq!(problem.problem.text, "`hlps` is not an allowed value");
    assert_eq!(
        problem.leaf.as_deref(),
        Some("product.readable-tasks.effect")
    );
    assert_eq!(
        problem.problem.unknown.unwrap().nearest.as_deref(),
        Some("helps")
    );
}

/// A record's own `enum` at a leaf has no text to quote. The refusal then
/// quotes the leaf's schema, and the path still points at the leaf.
#[test]
fn a_leaf_record_outside_its_enum_quotes_the_leaf() {
    let schema = json!({
        "type": "object",
        "additionalProperties": {
            "type": "object",
            "properties": {"k": "string"},
            "enum": [{"k": "v"}],
        },
    });
    let problem = one_breach(&schema, &dict(&[("a", dict(&[("k", text("w"))]))]))
        .expect("the leaf record is outside its enum");
    assert_eq!(
        problem.problem.text,
        "(\"k\": \"w\") is outside `type = { type = \"object\", properties = { k = \
         \"string\" }, enum = [{ k = \"v\" }] }`"
    );
    assert_eq!(problem.leaf.as_deref(), Some("a"));
}

/// A leaf outside a constraint quotes the leaf's own value and schema. The
/// message stays about the leaf rather than the record around it.
#[test]
fn a_leaf_outside_a_constraint_quotes_the_leaf() {
    let schema = json!({
        "type": "object",
        "additionalProperties": {"type": "integer", "minimum": 1},
    });
    let problem =
        one_breach(&schema, &dict(&[("a", HVal::Int(0))])).expect("0 is below the leaf's minimum");
    assert_eq!(
        problem.problem.text,
        "0 is outside `type = { type = \"integer\", minimum = 1 }`"
    );
    assert_eq!(problem.leaf.as_deref(), Some("a"));
}

/// A list entry outside a constraint carries its index. A message then points
/// at the entry rather than the list.
#[test]
fn a_list_entry_outside_a_constraint_names_its_index() {
    let schema = json!({"type": "array", "items": {"type": "integer", "minimum": 1}});
    let problem = one_breach(&schema, &list(&[HVal::Int(3), HVal::Int(0)]))
        .expect("0 is below the entry's minimum");
    assert_eq!(problem.leaf.as_deref(), Some("[1]"));
}

/// A refusal about the whole value carries no leaf. The message then states
/// the field's own type.
#[test]
fn a_refusal_about_the_whole_value_names_no_leaf() {
    let problem = one_breach(&json!({"type": "integer", "minimum": 1}), &HVal::Int(0))
        .expect("0 is below the minimum");
    assert!(problem.leaf.is_none(), "{:?}", problem.leaf);
}

/// A list entry outside the `enum` inside `items` quotes that entry. The
/// message points at the value rather than the list.
#[test]
fn a_list_entry_outside_the_enum_inside_items_names_the_entry() {
    let schema = json!({
        "type": "array",
        "items": {"type": "string", "enum": ["web-1", "db-1"]},
    });
    let problem = one_breach(&schema, &list(&[text("web-1"), text("web-2")]))
        .expect("`web-2` is outside the entry enum");
    assert_eq!(problem.problem.text, "`web-2` is not an allowed value");
    assert_eq!(
        problem.problem.unknown.unwrap().nearest.as_deref(),
        Some("web-1")
    );
}

/// A list inside a record quotes the entry the validator refused. The walk
/// follows the pointer through the record and the list.
#[test]
fn a_list_inside_a_record_names_the_entry() {
    let schema = json!({
        "type": "object",
        "properties": {"k": {"type": "array", "items": {"type": "string", "enum": ["a"]}}},
    });
    let problem = one_breach(&schema, &dict(&[("k", list(&[text("b")]))]))
        .expect("`b` is outside the entry enum");
    assert_eq!(problem.problem.text, "`b` is not an allowed value");
}

/// `enum` beside `items` constrains the whole array, and no array equals a
/// string. The refusal quotes the schema, because a list has no text to quote.
#[test]
fn a_list_outside_its_own_enum_quotes_the_schema() {
    let schema = json!({
        "type": "array",
        "items": "string",
        "enum": ["web-1", "web-2"],
    });
    let problem = one_breach(&schema, &list(&[text("web-1"), text("web-2")]))
        .expect("no array equals a string");
    assert_eq!(
        problem.problem.text,
        "(\"web-1\", \"web-2\") is outside `type = { type = \"array\", items = \"string\", enum = \
         [\"web-1\", \"web-2\"] }`"
    );
}

/// A union's own `enum` is narrower than its scalar branch's, and the union's
/// own set decides. Reading the branch alone would accept `alpa`.
#[test]
fn a_union_outside_its_own_enum_is_refused() {
    let schema = json!({
        "oneOf": [
            {"type": "string", "enum": ["alpha", "alpa"]},
            {"type": "object", "properties": {"reason": {"type": "string"}}},
        ],
        "enum": ["alpha"],
    });
    let problem =
        one_breach(&schema, &text("alpa")).expect("`alpa` is outside the union's own enum");
    assert_eq!(problem.problem.text, "`alpa` is not an allowed value");
    assert_eq!(
        problem.problem.unknown.unwrap().nearest.as_deref(),
        Some("alpha")
    );
}

/// A `$ref` to a list reads as a list, so its entry `enum` accepts the value
/// the same schema written inline accepts.
#[test]
fn a_ref_to_a_list_reads_as_a_list() {
    let inner = Shape::from_schema(&json!({
        "type": "array",
        "items": {"type": "string", "format": "date", "enum": ["2026-1-1"]},
    }))
    .expect("the schema is in the subset");
    let field = FieldConfig {
        ty: Shape::Ref(Box::new(inner), "schemas/list.json".to_owned()).into(),
        ..FieldConfig::default()
    };
    let drawn = breaches(
        &machine(&checked(config(field))),
        &list(&[text("2026-01-01")]),
    );
    assert!(drawn.is_empty(), "{drawn:?}");
}

/// `value` as the JSON the validator reads.
fn as_json(value: &HVal) -> Value {
    serde_json::to_value(value).expect("the value has a JSON spelling")
}

/// Whether no shape in `shape` carries a constraint, so [`Shape::accepts`]
/// alone answers for it.
fn unconstrained(shape: &Shape) -> bool {
    shape.constraints().is_empty()
        && match shape.resolved() {
            Shape::List(items, _) => unconstrained(items),
            Shape::Record(record, _) => {
                record.properties().values().all(unconstrained)
                    && record.additional().is_none_or(unconstrained)
            }
            Shape::Union(branches, ..) => branches.iter().all(unconstrained),
            _ => true,
        }
}

/// `mt check` must give the answer the validator gives, over every schema and
/// value the corpus holds. A keyword `mt` reads its own way fails here, which
/// is how this gate caught `enum` beside `items` and `enum` on a record.
///
/// The corpus leaves out the readings `mt` narrows on purpose. A closed record
/// refuses an undeclared name the standard leaves open. A `null` value reads as
/// unset. `mt` refuses a repeated list entry. A `date` atom reads the short form,
/// and an `enum` entry written as text for a number meets its own literal.
/// Those belong to the vocabulary `mt` adds, not to the standard.
#[test]
fn the_check_agrees_with_the_validator_over_a_corpus() {
    for case in corpus() {
        let shape = Shape::from_schema(&case.schema).expect("the schema is in the subset");
        let validator = compile(&shape.to_schema(), &nowhere()).expect("the schema compiles");
        let json = as_json(&case.value);
        let standard = validator.refusal(&json, |_| false).is_none();
        assert_eq!(
            standard,
            case.verdict == Verdict::Accepts,
            "the corpus's verdict is the standard's: {} {}",
            case.schema,
            case.value.to_typst()
        );
        let drawn = breaches(&machine(&checked(config(typed(&case.schema)))), &case.value);
        assert_eq!(
            drawn.is_empty(),
            standard,
            "`mt check` must agree with the validator: {} {} drew {drawn:?}",
            case.schema,
            case.value.to_typst()
        );
        if unconstrained(&shape) {
            assert_eq!(
                shape.accepts(&case.value),
                standard,
                "the shape check must agree with the validator: {} {}",
                case.schema,
                case.value.to_typst()
            );
        }
    }
}
