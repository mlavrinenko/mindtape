//! The `links` list reads as an array of edge records. A test checks one kind
//! with `.any(l => l.kind == ...)` and counts with `.len()`.
#![allow(clippy::unwrap_used)]

use super::edge;
use crate::config::Config;
use crate::filter::Filter;
use crate::filter::tests::sample;
use crate::graph::ready::Readiness;
use crate::link::{LinkKind, TargetValidator};
use crate::model::Task;
use crate::test_support::{bare_task, dep_edge, link_edge, linked_task};

fn hit(expr: &str, task: &Task) -> bool {
    Filter::parse(expr)
        .unwrap()
        .matches(task, &Config::default())
        .unwrap()
}

/// The default config plus an `external` kind validated as a URL.
fn external_config() -> Config {
    let mut config = Config::default();
    config.tasks.links.kinds.push(LinkKind {
        name: "external".to_owned(),
        validate: TargetValidator::Url,
        ..LinkKind::default()
    });
    config
}

#[test]
fn links_any_checks_the_edge_kind() {
    let task = linked_task("a", vec![edge("b.typ", "depends-on")]);
    assert!(hit(r#"links.any(l => l.kind == "depends-on")"#, &task));
    assert!(!hit(r#"links.any(l => l.kind == "related")"#, &task));
}

#[test]
fn links_path_reads_the_resolved_local_target_and_none_for_missing_or_external() {
    let config = external_config();
    let mut source = bare_task("source");
    source.file = "tasks/2026-12/source.typ".into();
    source.links = vec![
        dep_edge("../2026-11/target.typ"),
        dep_edge("missing.typ"),
        link_edge("../2026-11/target.typ", "external"),
    ];
    let mut target = bare_task("target");
    target.file = "tasks/2026-11/target.typ".into();
    let tasks = [source.clone(), target];
    let readiness = Readiness::compute(&tasks, &config);
    let hit = |expr: &str| {
        Filter::parse(expr)
            .unwrap()
            .matches_with(&source, &config, &readiness)
            .unwrap()
    };
    assert!(hit(
        r#"links.any(l => l.kind == "depends-on" and l.path == "tasks/2026-11/target.typ")"#
    ));
    assert!(hit(
        r#"links.any(l => l.kind == "depends-on" and l.task == "../2026-11/target.typ" and l.path != none)"#
    ));
    assert!(hit(
        r#"links.any(l => l.task == "missing.typ" and l.path == none)"#
    ));
    assert!(hit(
        r#"links.any(l => l.kind == "external" and l.path == none)"#
    ));
    assert!(hit(
        r"links.any(l => l.path != none and tasks.any(t => t.path == l.path))"
    ));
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
