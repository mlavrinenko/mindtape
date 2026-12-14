//! The `links` list reads as an array of edge records. A test checks one kind
//! with `.any(l => l.kind == ...)` and counts with `.len()`. The old walk's
//! refusals over an edge list stay in `links_old_tests.rs` until
//! `delete-evalexpr`.
#![allow(clippy::unwrap_used)]

use super::edge;
use crate::config::Config;
use crate::filter::Filter;
use crate::filter::tests::sample;
use crate::model::Task;
use crate::test_support::linked_task;

fn hit(expr: &str, task: &Task) -> bool {
    Filter::parse(expr)
        .unwrap()
        .matches(task, &Config::default())
        .unwrap()
}

#[test]
fn links_any_checks_the_edge_kind() {
    let task = linked_task("a", vec![edge("b.typ", "depends-on")]);
    assert!(hit(r#"links.any(l => l.kind == "depends-on")"#, &task));
    assert!(!hit(r#"links.any(l => l.kind == "related")"#, &task));
}

#[test]
fn links_len_counts_edges_and_an_empty_list_reads_zero() {
    let task = linked_task(
        "a",
        vec![edge("b.typ", "depends-on"), edge("c.typ", "related")],
    );
    assert!(hit("links.len() == 2", &task));
    let bare = sample();
    assert!(hit("links.len() == 1", &bare));
    let empty = linked_task("a", Vec::new());
    assert!(hit("links.len() == 0", &empty));
    assert!(!hit(r#"links.any(l => l.kind == "depends-on")"#, &empty));
}
