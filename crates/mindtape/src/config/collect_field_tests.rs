//! `Config::validate`'s check on a Typst collector's `field`: a record leaf
//! reads the same dotted name a filter, a sort and a column carry, so its root
//! must appear in `[tasks.fields]`. Split out of `collect_tests.rs` for the
//! file-size gate.

#![allow(clippy::unwrap_used)]

use crate::config::parse_config;

/// A `field` naming a record leaf reads the same dotted name a filter, a sort
/// and a column carry, and its root must appear in `[tasks.fields]`. The
/// refusal points at that root, the table the reader has to write.
#[test]
fn a_typst_collector_field_under_an_undeclared_root_is_refused() {
    let problem = parse_config(
        r#"
[[tasks.collectors]]
name = "impact"
query = { typst = "lib.typ", function = "field", field = "x-priority.impact" }
returns = "integer"
"#,
    )
    .unwrap()
    .validate()
    .unwrap_err();
    assert_eq!(
        problem.text,
        "tasks.collectors[0].query.field: undeclared x-field: x-priority.impact; \
         declare it in [tasks.fields.x-priority]"
    );
}

/// The same leaf under a declared root passes, and so does a canonical field,
/// which `[tasks.fields]` never declares.
#[test]
fn a_typst_collector_field_under_a_declared_root_passes() {
    let config = parse_config(
        r#"
[tasks.fields.x-priority]
type = { type = "object", properties = { impact = "integer" } }

[[tasks.collectors]]
name = "impact"
query = { typst = "lib.typ", function = "field", field = "x-priority.impact" }
returns = "integer"

[[tasks.collectors]]
name = "title"
query = { typst = "lib.typ", function = "field", field = "title" }
returns = "string"
"#,
    )
    .unwrap();
    assert!(config.validate().is_ok(), "{:?}", config.validate());
}
