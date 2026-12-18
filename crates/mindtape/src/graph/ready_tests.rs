#![allow(clippy::unwrap_used)]

use super::{Readiness, ReadyState};
use crate::config::Config;
use crate::link::{Link, LinkKind, LinksConfig};
use crate::model::{Status, Task};
use crate::test_support::{bare_task, dep_config, dep_task as task, link_edge};

fn config() -> Config {
    dep_config("")
}

/// The readiness state of the task named `id` under `config`.
fn state_of(tasks: &[Task], config: &Config, id: &str) -> ReadyState {
    let ready = Readiness::compute(tasks, config);
    let task = tasks.iter().find(|task| task.id == id).unwrap();
    ready.state(task)
}

/// The default config with one custom blocking kind named `name`.
fn with_blocking_kind(name: &str) -> Config {
    let mut cfg = config();
    cfg.tasks.links.kinds = vec![LinkKind {
        name: name.to_owned(),
        blocking: true,
        ..LinkKind::default()
    }];
    cfg
}

/// A `wip` task `a` carrying `links`.
fn wip_task_with_links(links: Vec<Link>) -> Task {
    let mut a = bare_task("a");
    a.status = Some(Status {
        name: "wip".to_owned(),
        date: None,
        note: None,
    });
    a.links = links;
    a
}

#[test]
fn no_deps_is_ready() {
    let tasks = [task("a", "wip", &[])];
    let ready = Readiness::compute(&tasks, &config());
    assert_eq!(ready.state(&tasks[0]), ReadyState::Ready);
    assert!(ready.is_ready(&tasks[0]));
}

#[test]
fn all_terminal_deps_is_ready() {
    let tasks = [task("dep", "done", &[]), task("a", "wip", &["dep.typ"])];
    assert_eq!(state_of(&tasks, &config(), "a"), ReadyState::Ready);
}

#[test]
fn partial_terminal_deps_is_blocked() {
    let tasks = [
        task("done-dep", "done", &[]),
        task("open-dep", "wip", &[]),
        task("a", "wip", &["done-dep.typ", "open-dep.typ"]),
    ];
    let ready = Readiness::compute(&tasks, &config());
    assert_eq!(ready.state(&tasks[2]), ReadyState::Blocked);
    assert!(ready.is_blocked(&tasks[2]));
}

#[test]
fn terminal_self_is_settled() {
    let tasks = [task("a", "done", &[])];
    let ready = Readiness::compute(&tasks, &config());
    assert_eq!(ready.state(&tasks[0]), ReadyState::Settled);
    assert!(!ready.is_ready(&tasks[0]));
    assert!(!ready.is_blocked(&tasks[0]));
}

#[test]
fn dangling_dep_is_blocked() {
    // Names no loaded task: cannot confirm terminal, so conservatively blocked.
    let tasks = [task("a", "wip", &["missing.typ"])];
    assert_eq!(state_of(&tasks, &config(), "a"), ReadyState::Blocked);
}

#[test]
fn empty_readiness_settles_everything() {
    let tasks = [task("a", "wip", &[])];
    let ready = Readiness::empty();
    assert_eq!(ready.state(&tasks[0]), ReadyState::Settled);
}

#[test]
fn related_edges_never_gate_readiness() {
    // `related` is not flagged blocking, unlike `depends-on`: an unresolved
    // `related` target must not block a task that has no open dependency.
    let tasks = [wip_task_with_links(vec![link_edge(
        "missing.typ",
        "related",
    )])];
    assert_eq!(state_of(&tasks, &config(), "a"), ReadyState::Ready);
}

#[test]
fn empty_kinds_gate_nothing() {
    let mut cfg = config();
    cfg.tasks.links = LinksConfig { kinds: Vec::new() };
    let tasks = [
        task("dep", "wip", &[]),
        task("a", "wip", &["dep.typ", "missing.typ"]),
    ];
    let ready = Readiness::compute(&tasks, &cfg);
    assert_eq!(ready.state(&tasks[1]), ReadyState::Ready);
    assert!(ready.blockers(&tasks[1]).is_empty());
}

#[test]
fn turning_off_depends_on_blocking_removes_the_gate() {
    let mut cfg = config();
    cfg.tasks.links.kinds = vec![LinkKind {
        name: "depends-on".to_owned(),
        ..LinkKind::default()
    }];
    let tasks = [task("dep", "wip", &[]), task("a", "wip", &["dep.typ"])];
    let ready = Readiness::compute(&tasks, &cfg);
    assert_eq!(ready.state(&tasks[1]), ReadyState::Ready);
}

#[test]
fn renamed_blocking_kind_gates_readiness_and_names_the_kind() {
    let cfg = with_blocking_kind("needs");
    let mut a = task("a", "wip", &[]);
    a.links = vec![link_edge("dep.typ", "needs")];
    let tasks = [task("dep", "wip", &[]), a];
    let ready = Readiness::compute(&tasks, &cfg);
    assert_eq!(ready.state(&tasks[1]), ReadyState::Blocked);
    let blockers: Vec<&str> = ready
        .blockers(&tasks[1])
        .iter()
        .map(|b| b.kind.as_str())
        .collect();
    assert_eq!(blockers, ["needs"]);
}

#[test]
fn custom_blocking_kind_gates_readiness() {
    // A project can opt a custom kind into gating readiness via
    // `[[tasks.links.kinds]] blocking = true`; a task with an unresolved
    // custom-kind edge is blocked, just like an unresolved `depends-on`.
    let cfg = with_blocking_kind("needs");

    let tasks = [wip_task_with_links(vec![link_edge("missing.typ", "needs")])];
    assert_eq!(state_of(&tasks, &cfg, "a"), ReadyState::Blocked);
}

#[test]
fn blockers_name_each_unfinished_target_with_its_status() {
    let tasks = [
        task("done-dep", "done", &[]),
        task("open-dep", "wip", &[]),
        task("a", "wip", &["done-dep.typ", "open-dep.typ", "missing.typ"]),
    ];
    let ready = Readiness::compute(&tasks, &config());
    let blockers: Vec<(&str, Option<&str>, &str)> = ready
        .blockers(&tasks[2])
        .iter()
        .map(|b| (b.stem.as_str(), b.status.as_deref(), b.kind.as_str()))
        .collect();
    assert_eq!(
        blockers,
        [
            ("open-dep", Some("wip"), "depends-on"),
            ("missing", None, "depends-on"),
        ]
    );
}

#[test]
fn a_ready_or_settled_task_has_no_blockers() {
    let tasks = [task("dep", "done", &[]), task("a", "wip", &["dep.typ"])];
    let ready = Readiness::compute(&tasks, &config());
    assert!(ready.blockers(&tasks[0]).is_empty());
    assert!(ready.blockers(&tasks[1]).is_empty());
}
