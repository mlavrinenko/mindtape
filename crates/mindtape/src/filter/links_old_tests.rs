//! The old walk's refusals over a `links` edge list, kept until
//! `delete-evalexpr`. The native Typst spelling in `links_tests.rs` reads the
//! list as records, so `.any(...)` and `.len()` answer where the old text calls
//! refused.

use super::{edge, has_kind};
use crate::config::Config;
use crate::filter::Filter;
use crate::filter::tests::sample;
use crate::test_support::linked_task;

/// The message `expr` fails with on the sample task.
fn rejects(expr: &str) -> String {
    Filter::parse(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err()
        .to_string()
}

#[test]
fn has_kind_checks_presence() {
    let task = linked_task("a", vec![edge("b.typ", "depends-on")]);
    assert!(has_kind(&task, "depends-on"));
    assert!(!has_kind(&task, "related"));
}

/// `has(field, value)` cannot read a record list: no text equals an edge, so it
/// refuses rather than answering false for every edge, and the hint points at
/// the call that does answer.
#[test]
fn has_with_a_value_refuses_an_edge_record() {
    let err = rejects("has(links, \"related\")");
    assert!(err.contains("a list of edge records"), "{err}");
    assert!(err.contains("has_link(\"depends-on\")"), "{err}");
}

/// Every text call and every comparison refuses an edge list too. A quiet
/// answer would read as "no edge matches", which is a claim about edges the
/// call never made.
#[test]
fn a_text_call_and_a_comparison_refuse_an_edge_list() {
    for expr in [
        "matches(links, \"^dep\")",
        "in_dict(\"mindtape-verbs\", word(links, 1))",
        "links == \"depends-on\"",
        "links != \"depends-on\"",
    ] {
        let err = rejects(expr);
        assert!(err.contains("a list of edge records"), "{expr}: {err}");
    }
}
