//! A field's `type` is a JSON Schema, and `mt check` refuses a value its
//! constraints reject: `minimum`, `enum`, and a record's `required`.
//!
//! The shape check runs first and the compiled validator second. A value of the
//! wrong shape still reads as the type refusal it always did. A value a
//! constraint rejects draws a refusal quoting the schema and the key declaring
//! it.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;

/// A project declaring one constrained field of each kind.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
     [tasks.fields.x-points]\ntype = { type = \"integer\", minimum = 1 }\n\n\
     [tasks.fields.x-grade]\ntype = { type = \"string\", enum = [\"a\", \"b\"] }\n\n\
     [tasks.fields.x-metrics]\n\
     type = { type = \"object\", properties = { effect = \"string\" }, required = [\"effect\"] }\n\n\
     [tasks.fields.x-goals]\n\
     type = { type = \"object\", properties = { k = \"string\" }, enum = [{ k = \"v\" }] }\n\n\
     [tasks.fields.x-machines]\n\
     type = { type = \"array\", items = { type = \"string\", enum = [\"web-1\", \"db-1\"] } }\n";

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
    let dir = support::scaffold_config(CONFIG, &[("subject.typ", &task(extras))]);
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

/// A value inside every constraint passes, so the check is not a blanket
/// refusal.
#[test]
fn a_value_inside_every_constraint_passes() {
    let (ok, text) = check(
        "x-points: 1, x-grade: \"a\", x-metrics: (effect: \"helps\"), x-goals: (k: \"v\"), \
         x-machines: (\"web-1\", \"db-1\")",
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
