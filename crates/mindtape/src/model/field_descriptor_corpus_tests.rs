//! The corpus [`the_check_agrees_with_the_validator_over_a_corpus`] reads: one
//! `(schema, value)` pair per keyword a field's `type` may spell, at every
//! level, with a value inside it and one outside it.
//!
//! [`the_corpus_covers_every_keyword_the_subset_allows`] keeps it honest. A
//! keyword that joins the subset without a case here fails, so the agreement
//! gate cannot go blind to a keyword nobody wrote a pair for.
//!
//! [`the_check_agrees_with_the_validator_over_a_corpus`]: super::validator_tests::the_check_agrees_with_the_validator_over_a_corpus

use std::collections::BTreeSet;

use serde_json::{Value, json};
use typst_harvest::HVal;

use crate::config::schema_subset::ALLOWED;
use crate::test_support::{dict, list, text};

/// What JSON Schema says about one `(schema, value)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// JSON Schema accepts the value.
    Accepts,
    /// JSON Schema refuses the value.
    Refuses,
}

/// One `(schema, value)` pair and what JSON Schema says about it.
pub(super) struct Case {
    /// The `type` a config writes.
    pub(super) schema: Value,
    /// The value a task holds.
    pub(super) value: HVal,
    /// What JSON Schema says.
    pub(super) verdict: Verdict,
}

/// The verdict a case JSON Schema accepts reads.
fn accepts() -> Verdict {
    Verdict::Accepts
}

/// The verdict a case JSON Schema refuses reads.
fn refuses() -> Verdict {
    Verdict::Refuses
}

/// One corpus entry.
fn case(schema: Value, value: HVal, verdict: Verdict) -> Case {
    Case {
        schema,
        value,
        verdict,
    }
}

/// A record of one `string` name, the shape the record cases share.
fn record_of_k() -> Value {
    json!({"type": "object", "properties": {"k": "string"}})
}

/// A record of one `string` name, which takes any other name as an `integer`.
/// The standard's own reading of a record, before `mt` closes it.
fn open_record() -> Value {
    json!({
        "type": "object",
        "properties": {"k": "string"},
        "additionalProperties": "integer",
    })
}

/// Every atom, a union, and the nullable spelling, each with a value of its own
/// and one of another atom.
fn atom_cases() -> Vec<Case> {
    vec![
        case(json!("string"), text("x"), accepts()),
        case(json!("string"), HVal::Int(1), refuses()),
        case(json!("integer"), HVal::Int(1), accepts()),
        case(json!("integer"), HVal::Float(1.5), refuses()),
        case(json!("number"), HVal::Float(1.5), accepts()),
        case(json!("number"), HVal::Int(1), accepts()),
        case(json!("boolean"), HVal::Bool(true), accepts()),
        case(json!("boolean"), text("true"), refuses()),
        case(
            json!({"type": ["string", "integer"]}),
            HVal::Int(1),
            accepts(),
        ),
        case(
            json!({"type": ["string", "integer"]}),
            HVal::Bool(true),
            refuses(),
        ),
        case(json!({"type": ["string", "null"]}), text("x"), accepts()),
        case(json!({"type": ["string", "null"]}), HVal::Int(1), refuses()),
    ]
}

/// A list, an empty one, and a list of lists.
fn list_cases() -> Vec<Case> {
    let strings = json!({"type": "array", "items": "string"});
    let rows = json!({"type": "array", "items": {"type": "array", "items": "integer"}});
    vec![
        case(strings.clone(), list(&[text("a"), text("b")]), accepts()),
        case(strings.clone(), list(&[text("a"), HVal::Int(1)]), refuses()),
        case(strings, list(&[]), accepts()),
        case(
            rows.clone(),
            list(&[list(&[HVal::Int(1)]), list(&[HVal::Int(2)])]),
            accepts(),
        ),
        case(
            rows,
            list(&[list(&[HVal::Int(1)]), list(&[text("2")])]),
            refuses(),
        ),
    ]
}

/// A record, its `required` names and its `additionalProperties`.
fn record_cases() -> Vec<Case> {
    let required = json!({"type": "object", "properties": {"k": "string"}, "required": ["k"]});
    let closed = json!({
        "type": "object",
        "properties": {"k": "string"},
        "additionalProperties": false,
    });
    vec![
        case(record_of_k(), dict(&[("k", text("v"))]), accepts()),
        case(record_of_k(), dict(&[("k", HVal::Int(1))]), refuses()),
        case(required.clone(), dict(&[]), refuses()),
        case(required, dict(&[("k", text("v"))]), accepts()),
        case(closed, dict(&[("k", text("v"))]), accepts()),
        case(
            open_record(),
            dict(&[("k", text("v")), ("n", HVal::Int(1))]),
            accepts(),
        ),
        case(
            open_record(),
            dict(&[("k", text("v")), ("n", text("x"))]),
            refuses(),
        ),
    ]
}

/// `enum` on a scalar, and on a union of two atoms.
fn scalar_enum_cases() -> Vec<Case> {
    let letters = json!({"type": "string", "enum": ["a", "b"]});
    let numbers = json!({"type": "integer", "enum": [1, 2]});
    let flags = json!({"type": "boolean", "enum": [true]});
    let mixed = json!({"type": ["string", "integer"], "enum": ["a", 1]});
    let nullable = json!({"type": ["string", "null"], "enum": ["a"]});
    vec![
        case(letters.clone(), text("a"), accepts()),
        case(letters, text("c"), refuses()),
        case(numbers.clone(), HVal::Int(2), accepts()),
        case(numbers, HVal::Int(3), refuses()),
        case(flags, HVal::Bool(false), refuses()),
        case(mixed.clone(), text("a"), accepts()),
        case(mixed, HVal::Int(2), refuses()),
        case(nullable.clone(), text("a"), accepts()),
        case(nullable, text("b"), refuses()),
    ]
}

/// `enum` beside `items`, which constrains the whole array, and `enum` inside
/// `items`, which constrains each entry. A list may carry both, and the two
/// answer for different values. `pinned` is the pair that proves it: the entry
/// is inside `items.enum`, and the array is outside the list's own `enum`.
fn list_enum_cases() -> Vec<Case> {
    let whole = json!({"type": "array", "items": "string", "enum": ["web-1", "web-2"]});
    let arrays = json!({"type": "array", "items": "string", "enum": [["web-1"], ["web-2"]]});
    let both = json!({
        "type": "array",
        "items": {"type": "string", "enum": ["a"]},
        "enum": [["a"], ["b"]],
    });
    let pinned = json!({
        "type": "array",
        "items": {"type": "string", "enum": ["a"]},
        "enum": [["b"]],
    });
    vec![
        case(
            whole.clone(),
            list(&[text("web-1"), text("web-2")]),
            refuses(),
        ),
        case(whole, list(&[]), refuses()),
        case(arrays.clone(), list(&[text("web-1")]), accepts()),
        case(arrays, list(&[text("web-3")]), refuses()),
        case(both.clone(), list(&[text("a")]), accepts()),
        case(both, list(&[text("b")]), refuses()),
        case(pinned, list(&[text("a")]), refuses()),
    ]
}

/// `enum` inside `items` of a list inside a list, and of a list inside a
/// record.
fn nested_enum_cases() -> Vec<Case> {
    let rows = json!({
        "type": "array",
        "items": {"type": "array", "items": {"type": "string", "enum": ["a"]}},
    });
    let record = json!({
        "type": "object",
        "properties": {"k": {"type": "array", "items": {"type": "string", "enum": ["a"]}}},
    });
    vec![
        case(rows.clone(), list(&[list(&[text("a")])]), accepts()),
        case(
            rows,
            list(&[list(&[text("a")]), list(&[text("b")])]),
            refuses(),
        ),
        case(
            record.clone(),
            dict(&[("k", list(&[text("a")]))]),
            accepts(),
        ),
        case(record, dict(&[("k", list(&[text("b")]))]), refuses()),
    ]
}

/// `enum` on a record, and on a record's property.
fn record_enum_cases() -> Vec<Case> {
    let whole = json!({
        "type": "object",
        "properties": {"k": "string"},
        "enum": [{"k": "v"}],
    });
    let leaf = json!({"type": "object", "properties": {"k": {"type": "string", "enum": ["v"]}}});
    vec![
        case(whole.clone(), dict(&[("k", text("v"))]), accepts()),
        case(whole, dict(&[("k", text("not-v"))]), refuses()),
        case(leaf.clone(), dict(&[("k", text("v"))]), accepts()),
        case(leaf, dict(&[("k", text("w"))]), refuses()),
    ]
}

/// `const` on a scalar, a list and a record. The subset reads it as the
/// one-element `enum` it means, so the whole value must equal the literal.
fn const_cases() -> Vec<Case> {
    let pinned = json!({"type": "string", "const": "a"});
    let one = json!({"type": "array", "items": "string", "const": ["a"]});
    let record = json!({
        "type": "object",
        "properties": {"k": "string"},
        "const": {"k": "v"},
    });
    vec![
        case(pinned.clone(), text("a"), accepts()),
        case(pinned, text("b"), refuses()),
        case(one.clone(), list(&[text("a")]), accepts()),
        case(one, list(&[text("b")]), refuses()),
        case(record.clone(), dict(&[("k", text("v"))]), accepts()),
        case(record, dict(&[("k", text("w"))]), refuses()),
    ]
}

/// The constraints a scalar carries.
fn scalar_constraint_cases() -> Vec<Case> {
    let minimum = json!({"type": "integer", "minimum": 1});
    let maximum = json!({"type": "integer", "maximum": 2});
    let above = json!({"type": "integer", "exclusiveMinimum": 1});
    let below = json!({"type": "integer", "exclusiveMaximum": 2});
    let multiple = json!({"type": "integer", "multipleOf": 2});
    let shortest = json!({"type": "string", "minLength": 2});
    let longest = json!({"type": "string", "maxLength": 2});
    let pattern = json!({"type": "string", "pattern": "^a"});
    vec![
        case(minimum.clone(), HVal::Int(0), refuses()),
        case(minimum, HVal::Int(1), accepts()),
        case(maximum.clone(), HVal::Int(3), refuses()),
        case(maximum, HVal::Int(2), accepts()),
        case(above.clone(), HVal::Int(1), refuses()),
        case(above, HVal::Int(2), accepts()),
        case(below.clone(), HVal::Int(2), refuses()),
        case(below, HVal::Int(1), accepts()),
        case(multiple.clone(), HVal::Int(3), refuses()),
        case(multiple, HVal::Int(4), accepts()),
        case(shortest.clone(), text("a"), refuses()),
        case(shortest, text("ab"), accepts()),
        case(longest.clone(), text("abc"), refuses()),
        case(longest, text("ab"), accepts()),
        case(pattern.clone(), text("abc"), accepts()),
        case(pattern, text("bcd"), refuses()),
    ]
}

/// The constraints a list carries, and one inside a record.
fn list_constraint_cases() -> Vec<Case> {
    let shortest = json!({"type": "array", "items": "string", "minItems": 1});
    let longest = json!({"type": "array", "items": "string", "maxItems": 1});
    let unique = json!({"type": "array", "items": "string", "uniqueItems": true});
    let nested = json!({
        "type": "object",
        "properties": {"k": {"type": "array", "items": "string", "minItems": 1}},
    });
    vec![
        case(shortest.clone(), list(&[]), refuses()),
        case(shortest, list(&[text("a")]), accepts()),
        case(longest.clone(), list(&[text("a"), text("b")]), refuses()),
        case(longest, list(&[text("a")]), accepts()),
        case(unique.clone(), list(&[text("a"), text("a")]), refuses()),
        case(unique, list(&[text("a"), text("b")]), accepts()),
        case(nested, dict(&[("k", list(&[]))]), refuses()),
    ]
}

/// The constraints a record carries, and a record inside a list.
fn record_constraint_cases() -> Vec<Case> {
    let fewest = json!({"type": "object", "additionalProperties": "integer", "minProperties": 1});
    let most = json!({"type": "object", "additionalProperties": "integer", "maxProperties": 1});
    let names = json!({
        "type": "object",
        "additionalProperties": "integer",
        "propertyNames": {"pattern": "^k"},
    });
    let dependent = json!({
        "type": "object",
        "properties": {"k": "string", "n": "string"},
        "dependentRequired": {"k": ["n"]},
    });
    let required = json!({
        "type": "array",
        "items": {"type": "object", "properties": {"k": "string"}, "required": ["k"]},
    });
    vec![
        case(fewest.clone(), dict(&[]), refuses()),
        case(fewest, dict(&[("k", HVal::Int(1))]), accepts()),
        case(
            most.clone(),
            dict(&[("k", HVal::Int(1)), ("n", HVal::Int(2))]),
            refuses(),
        ),
        case(most, dict(&[("k", HVal::Int(1))]), accepts()),
        case(names.clone(), dict(&[("n", HVal::Int(1))]), refuses()),
        case(names, dict(&[("k", HVal::Int(1))]), accepts()),
        case(dependent.clone(), dict(&[("k", text("v"))]), refuses()),
        case(
            dependent,
            dict(&[("k", text("v")), ("n", text("x"))]),
            accepts(),
        ),
        case(required.clone(), list(&[dict(&[])]), refuses()),
        case(required, list(&[dict(&[("k", text("v"))])]), accepts()),
    ]
}

/// `oneOf` and `anyOf` over a scalar and a record: a leaf is `neutral` bare, or
/// a record with a reason.
fn union_cases() -> Vec<Case> {
    let one = json!({
        "oneOf": [
            {"const": "neutral"},
            {"type": "object", "properties": {"reason": "string"}, "required": ["reason"]},
        ]
    });
    let any = json!({
        "anyOf": [
            {"type": "string", "enum": ["neutral"]},
            {"type": "object", "properties": {"reason": "string"}, "required": ["reason"]},
        ]
    });
    let reason = dict(&[("reason", text("helps"))]);
    vec![
        case(one.clone(), text("neutral"), accepts()),
        case(one.clone(), reason.clone(), accepts()),
        case(one, text("anything"), refuses()),
        case(any.clone(), text("neutral"), accepts()),
        case(any.clone(), reason, accepts()),
        case(any, text("anything"), refuses()),
    ]
}

/// Every keyword a field's `type` may spell, at every level, with a value inside
/// it and one outside it. `enum` beside `items` and `enum` on a record are the
/// two readings this gate exists for.
pub(super) fn corpus() -> Vec<Case> {
    [
        atom_cases(),
        list_cases(),
        record_cases(),
        scalar_enum_cases(),
        list_enum_cases(),
        nested_enum_cases(),
        record_enum_cases(),
        const_cases(),
        union_cases(),
        scalar_constraint_cases(),
        list_constraint_cases(),
        record_constraint_cases(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The keywords the corpus leaves out, and why. A keyword that joins the subset
/// without a case here fails [`the_corpus_covers_every_keyword_the_subset_allows`].
const UNEXERCISED: [(&str, &str); 9] = [
    (
        "format",
        "a `path` or `date` atom reads a spelling the standard does not",
    ),
    (
        "$ref",
        "a reference reads a file, and the corpus holds schemas alone",
    ),
    ("description", "an annotation, which no read looks at"),
    ("title", "an annotation, which no read looks at"),
    ("default", "an annotation, which no read looks at"),
    ("examples", "an annotation, which no read looks at"),
    ("deprecated", "an annotation, which no read looks at"),
    ("$schema", "an annotation, which no read looks at"),
    ("$comment", "an annotation, which no read looks at"),
];

/// Every keyword `schema` spells, at any depth, into `out`. A `properties`
/// table's names are field names, not keywords, and the walk reads only its
/// values.
fn keywords(schema: &Value, out: &mut BTreeSet<String>) {
    let Value::Object(entries) = schema else {
        return;
    };
    for (keyword, value) in entries {
        out.insert(keyword.clone());
        match keyword.as_str() {
            "properties" => {
                if let Value::Object(properties) = value {
                    for child in properties.values() {
                        keywords(child, out);
                    }
                }
            }
            "items" | "additionalProperties" | "propertyNames" => keywords(value, out),
            "oneOf" | "anyOf" => {
                if let Value::Array(branches) = value {
                    for branch in branches {
                        keywords(branch, out);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every keyword the corpus's schemas spell.
fn corpus_keywords() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for case in corpus() {
        keywords(&case.schema, &mut out);
    }
    out
}

/// Every keyword the subset allows has a case, so a keyword that joins the
/// subset cannot go unread by the gate. [`UNEXERCISED`] names the exceptions,
/// and each says why.
#[test]
fn the_corpus_covers_every_keyword_the_subset_allows() {
    let covered = corpus_keywords();
    let missing: Vec<&str> = ALLOWED
        .iter()
        .copied()
        .filter(|keyword| !UNEXERCISED.iter().any(|(name, _)| name == keyword))
        .filter(|keyword| !covered.contains(*keyword))
        .collect();
    assert!(missing.is_empty(), "the corpus spells no {missing:?}");
    for (keyword, _) in UNEXERCISED {
        assert!(ALLOWED.contains(&keyword), "`{keyword}` left the subset");
    }
}
