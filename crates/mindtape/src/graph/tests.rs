#![allow(clippy::unwrap_used)]

use super::{Cycle, edges, find_referrer, resolve_edge, toposort, toposort_kind, toposort_with};
use crate::link::{LinkKind, LinksConfig};
use crate::model::Task;
use crate::test_support::{bare_task, link_edge, linked_task};

fn task(id: &str, deps: &[&str]) -> Task {
    task_kind(id, "depends-on", deps)
}

fn task_kind(id: &str, kind: &str, deps: &[&str]) -> Task {
    linked_task(
        id,
        deps.iter()
            .map(|dep| link_edge(&format!("{dep}.typ"), kind))
            .collect(),
    )
}

/// Position of `id` in the toposorted order.
fn pos(order: &[&Task], id: &str) -> usize {
    order
        .iter()
        .position(|t| t.id == id)
        .expect("task in order")
}

/// Assert `before` sorts before `after` in `order`.
fn assert_before(order: &[&Task], before: &str, after: &str) {
    assert!(
        pos(order, before) < pos(order, after),
        "{before} must sort before {after}"
    );
}

/// Assert `order` holds exactly the task ids `expected`, in order.
fn assert_order(order: &[&Task], expected: &[&str]) {
    let ids: Vec<&str> = order.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, expected);
}

/// Assert `cycle` names every id in `members`.
fn assert_cycle_holds(cycle: &Cycle, members: &[&str]) {
    for member in members {
        assert!(
            cycle.members.contains(&(*member).to_owned()),
            "{member} missing from {}",
            cycle.members.join(", ")
        );
    }
}

#[test]
fn empty_graph_sorts_to_empty() {
    assert!(toposort(&[]).unwrap().is_empty());
}

#[test]
fn independent_tasks_keep_input_order() {
    let tasks = [task("a", &[]), task("b", &[]), task("c", &[])];
    assert_order(&toposort(&tasks).unwrap(), &["a", "b", "c"]);
}

#[test]
fn dependency_precedes_dependent() {
    // a -> b -> c, so the order must be c, b, a.
    let tasks = [task("a", &["b"]), task("b", &["c"]), task("c", &[])];
    let order = toposort(&tasks).unwrap();
    assert_before(&order, "c", "b");
    assert_before(&order, "b", "a");
}

#[test]
fn diamond_joins_after_both_branches() {
    // a depends on b and c; b and c both depend on d.
    let tasks = [
        task("a", &["b", "c"]),
        task("b", &["d"]),
        task("c", &["d"]),
        task("d", &[]),
    ];
    let order = toposort(&tasks).unwrap();
    assert!(pos(&order, "d") < pos(&order, "b"));
    assert!(pos(&order, "d") < pos(&order, "c"));
    assert!(pos(&order, "b") < pos(&order, "a"));
    assert!(pos(&order, "c") < pos(&order, "a"));
}

#[test]
fn dangling_dependency_is_not_an_edge() {
    // Target names no loaded task: ignored, no cycle, task still ordered.
    let tasks = [task("a", &["missing"])];
    let order = toposort(&tasks).unwrap();
    assert_eq!(order.len(), 1);
}

#[test]
fn detects_two_node_cycle() {
    let tasks = [task("a", &["b"]), task("b", &["a"])];
    let cycle = toposort(&tasks).unwrap_err();
    assert_cycle_holds(&cycle, &["a", "b"]);
}

#[test]
fn detects_self_cycle() {
    let cycle = toposort(&[task("a", &["a"])]).unwrap_err();
    assert_eq!(cycle.members, ["a"]);
}

#[test]
fn detects_longer_cycle() {
    let tasks = [task("a", &["b"]), task("b", &["c"]), task("c", &["a"])];
    let cycle = toposort(&tasks).unwrap_err();
    assert_eq!(cycle.members.len(), 3);
}

#[test]
fn cycle_display_closes_loop() {
    let cycle = Cycle {
        members: vec!["a".to_owned(), "b".to_owned()],
    };
    assert_eq!(cycle.to_string(), "a \u{2192} b \u{2192} a");
}

#[test]
fn toposort_kind_walks_only_the_named_kind() {
    // `a` has both a `depends-on` and a `parent` edge to `b`; toposort_kind
    // over "parent" must ignore the depends-on edge entirely.
    let a = linked_task(
        "a",
        vec![
            link_edge("b.typ", "depends-on"),
            link_edge("b.typ", "parent"),
        ],
    );
    let b = bare_task("b");
    let tasks = [a, b];
    let order = toposort_kind(&tasks, "parent").unwrap();
    assert_eq!(order.len(), 2);
    assert!(pos(&order, "b") < pos(&order, "a"));
}

#[test]
fn toposort_kind_detects_parent_cycle_independent_of_depends_on() {
    // a -> b -> a via `parent`, while `depends-on` is acyclic (a -> b only):
    // the parent cycle must surface even though depends-on does not.
    let a = linked_task(
        "a",
        vec![
            link_edge("b.typ", "depends-on"),
            link_edge("b.typ", "parent"),
        ],
    );
    let b = linked_task("b", vec![link_edge("a.typ", "parent")]);

    assert!(toposort_kind(&[a.clone(), b.clone()], "depends-on").is_ok());
    let cycle = toposort_kind(&[a, b], "parent").unwrap_err();
    assert_cycle_holds(&cycle, &["a", "b"]);
}

#[test]
fn resolve_edge_finds_the_forward_target() {
    let tasks = [
        task_kind("spawn-2", "recurred-from", &["spawn-1"]),
        bare_task("spawn-1"),
    ];
    let resolved = resolve_edge(&tasks, &tasks[0], "recurred-from").unwrap();
    assert_eq!(resolved.id, "spawn-1");
}

#[test]
fn resolve_edge_none_when_no_edge_of_kind() {
    let tasks = [bare_task("a"), bare_task("b")];
    assert!(resolve_edge(&tasks, &tasks[0], "recurred-from").is_none());
}

#[test]
fn find_referrer_finds_the_successor() {
    let tasks = [
        bare_task("original"),
        task_kind("spawn-1", "recurred-from", &["original"]),
    ];
    let successor = find_referrer(&tasks, &tasks[0], "recurred-from").unwrap();
    assert_eq!(successor.id, "spawn-1");
}

#[test]
fn find_referrer_none_without_a_successor() {
    let tasks = [bare_task("original")];
    assert!(find_referrer(&tasks, &tasks[0], "recurred-from").is_none());
}

#[test]
fn edges_resolves_every_kind_in_authored_order() {
    let a = linked_task(
        "a",
        vec![
            link_edge("b.typ", "depends-on"),
            link_edge("c.typ", "parent"),
        ],
    );
    let tasks = [a, bare_task("b"), bare_task("c")];
    let edges = edges(&tasks);
    let seen: Vec<(&str, &str, &str)> = edges
        .iter()
        .map(|e| (e.from.id.as_str(), e.to.id.as_str(), e.kind))
        .collect();
    assert_eq!(seen, [("a", "b", "depends-on"), ("a", "c", "parent")]);
}

/// A links config holding exactly one custom `blocking` kind named `name`.
fn blocking_only(name: &str) -> LinksConfig {
    LinksConfig {
        kinds: vec![LinkKind {
            name: name.to_owned(),
            blocking: true,
            ..LinkKind::default()
        }],
    }
}

#[test]
fn toposort_with_follows_a_renamed_blocking_kind() {
    let tasks = [
        task_kind("a", "needs", &["b"]),
        task_kind("b", "needs", &["c"]),
        task_kind("c", "needs", &[]),
    ];
    let order = toposort_with(&tasks, &blocking_only("needs")).unwrap();
    assert_before(&order, "c", "b");
    assert_before(&order, "b", "a");
}

#[test]
fn toposort_with_detects_a_cycle_in_a_renamed_blocking_kind() {
    let tasks = [
        task_kind("a", "needs", &["b"]),
        task_kind("b", "needs", &["a"]),
    ];
    let cycle = toposort_with(&tasks, &blocking_only("needs")).unwrap_err();
    assert_cycle_holds(&cycle, &["a", "b"]);
}

#[test]
fn toposort_with_no_kinds_ignores_depends_on_edges() {
    let tasks = [task("a", &["b"]), task("b", &["a"])];
    let order = toposort_with(&tasks, &LinksConfig { kinds: Vec::new() }).unwrap();
    assert_order(&order, &["a", "b"]);
}

#[test]
fn toposort_with_honours_a_turned_off_depends_on_override() {
    // A same-named kind without `blocking` replaces the default rule.
    let links = LinksConfig {
        kinds: vec![LinkKind {
            name: "depends-on".to_owned(),
            ..LinkKind::default()
        }],
    };
    let tasks = [task("a", &["b"]), task("b", &["a"])];
    let order = toposort_with(&tasks, &links).unwrap();
    assert_order(&order, &["a", "b"]);
}

#[test]
fn edges_drops_targets_outside_the_set() {
    // `b` is not in the passed slice, so a's edge to it is not induced.
    let a = linked_task("a", vec![link_edge("b.typ", "depends-on")]);
    let tasks = [a];
    assert!(edges(&tasks).is_empty());
}
