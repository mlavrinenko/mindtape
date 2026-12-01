//! A field's `type` is a JSON Schema, and `mt check` refuses a value its
//! constraints reject: `minimum`, `enum`, and a record's `required`.
//!
//! The shape check runs first and the compiled validator second. A value of the
//! wrong shape still reads as the type refusal it always did. A value a
//! constraint rejects draws a refusal quoting the schema and the key declaring
//! it. A refusal that points at a leaf spells out the path to the leaf, and an
//! `enum` offers the nearest value the validator allows.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// A project declaring one constrained field of each kind.
fn config() -> String {
    let fields = [
        ("x-points", "{ type = \"integer\", minimum = 1 }"),
        ("x-grade", "{ type = \"string\", enum = [\"a\", \"b\"] }"),
        (
            "x-metrics",
            "{ type = \"object\", properties = { effect = \"string\" }, required = [\"effect\"] }",
        ),
        (
            "x-goals",
            "{ type = \"object\", properties = { k = \"string\" }, enum = [{ k = \"v\" }] }",
        ),
        (
            "x-machines",
            "{ type = \"array\", items = { type = \"string\", enum = [\"web-1\", \"db-1\"] } }",
        ),
        (
            "x-plan",
            "{ type = \"object\", additionalProperties = { type = \"object\", properties = { \
             effect = { type = \"string\", enum = [\"helps\", \"hinders\", \"neutral\"] }, \
             reason = \"string\" } } }",
        ),
        (
            "x-scores",
            "{ type = \"object\", additionalProperties = { type = \"integer\", minimum = 1 } }",
        ),
    ];
    let mut out = String::from("[tasks]\nroots = [\"tasks\"]\n\n");
    for (name, schema) in fields {
        out.push_str(&format!("[tasks.fields.{name}]\ntype = {schema}\n\n"));
    }
    out
}

/// A task holding `extras` as its `x-` fields.
fn task(extras: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.5.0\": *\n\n#show: task.with(\n  \
         title: \"T\",\n  status: proposed(2026, 1, 1),\n  {extras},\n)\n"
    )
}

/// `mt check` on a project whose one task holds `extras`: whether it passed and
/// what it printed.
fn check(extras: &str) -> (bool, String) {
    let dir = support::scaffold_config(&config(), &[("subject.typ", &task(extras))]);
    let out = support::run(dir.path(), &["check"]);
    support::text_of(&out)
}

/// `mt check` on a task holding `extras` must fail and print `needle`. Returns
/// everything the run printed, for a case that asserts on more of it.
fn refused(extras: &str, needle: &str) -> String {
    let (ok, text) = check(extras);
    assert!(!ok, "{text}");
    assert!(text.contains(needle), "{needle} missing from {text}");
    text
}

/// A value below the `minimum` draws a refusal that quotes the schema and the
/// key declaring it.
#[test]
fn a_value_below_the_minimum_is_refused() {
    let text = refused(
        "x-points: 0",
        "x-points: 0 is outside `type = { type = \"integer\", minimum = 1 }`",
    );
    assert!(
        text.contains("[tasks.fields.x-points] declares it"),
        "{text}"
    );
}

/// A value outside the `enum` draws a refusal that lists the nearest entry.
#[test]
fn a_value_outside_the_enum_is_refused() {
    let text = refused("x-grade: \"c\"", "x-grade: `c` is not an allowed value");
    assert!(text.contains("use one of: a, b"), "{text}");
}

/// A dict that omits a `required` name draws a refusal.
#[test]
fn a_record_missing_a_required_name_is_refused() {
    refused(
        "x-metrics: (impact: 3)",
        "x-metrics: takes a record, got (\"impact\": 3)",
    );
}

/// A record's `enum` refuses a value outside it. A record has no text to quote.
/// The refusal quotes the schema the way every other constraint does.
#[test]
fn a_record_outside_its_enum_is_refused() {
    let text = refused(
        "x-goals: (k: \"not-v\")",
        "x-goals: (\"k\": \"not-v\") is outside `type = { type = \"object\", properties = { k = \
         \"string\" }, enum = [{ k = \"v\" }] }`",
    );
    assert!(
        text.contains("[tasks.fields.x-goals] declares it"),
        "{text}"
    );
}

/// A list entry outside the `enum` inside `items` names the entry, not the
/// list, and offers the nearest one.
#[test]
fn a_list_entry_outside_the_enum_inside_items_names_the_entry() {
    let text = refused(
        "x-machines: (\"web-1\", \"web-2\")",
        "x-machines: `web-2` is not an allowed value",
    );
    assert!(text.contains("use one of:"), "{text}");
}

/// A leaf two records deep outside its `enum` spells out the path to the leaf.
/// The nearest value comes from the list the validator gives, not from the
/// field's own set, which is empty.
#[test]
fn a_leaf_outside_its_enum_names_the_path_and_the_nearest_value() {
    let text = refused(
        "x-plan: (product: (effect: \"hlps\", reason: \"typo\"))",
        "x-plan.product.effect: `hlps` is not an allowed value",
    );
    assert!(text.contains("did you mean helps?"), "{text}");
}

/// A leaf outside a constraint spells out the path to the leaf, and quotes the
/// leaf's own schema rather than the record around it.
#[test]
fn a_leaf_outside_a_constraint_names_the_path() {
    refused(
        "x-scores: (product: 0)",
        "x-scores.product: 0 is outside `type = { type = \"integer\", minimum = 1 }`",
    );
}

/// A value inside every constraint passes, so the check is not a blanket
/// refusal.
#[test]
fn a_value_inside_every_constraint_passes() {
    let (ok, text) = check(
        "x-points: 1, x-grade: \"a\", x-metrics: (effect: \"helps\"), x-goals: (k: \"v\"), \
         x-machines: (\"web-1\", \"db-1\"), x-plan: (product: (effect: \"helps\", reason: \"r\")), \
         x-scores: (product: 3)",
    );
    assert!(ok, "{text}");
}

/// A value of the wrong shape still reads as the type refusal, not as a
/// constraint one.
#[test]
fn a_value_of_the_wrong_shape_keeps_the_type_refusal() {
    let text = refused(
        "x-points: \"one\"",
        "x-points: takes an integer, got \"one\"",
    );
    assert!(!text.contains("is outside"), "{text}");
}
