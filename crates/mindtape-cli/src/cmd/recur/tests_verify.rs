//! Evaluated recurrence edits: a rule-checked file can still be the wrong occurrence.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use mindtape::test_support::PRELUDE;
use mindtape::{Task, load_project};

use super::tests_advance::recur_args;
use super::{anchor_date, build_advance_chain, do_in_place, do_spawn, write_advance_chain};
use crate::diag::{self, Kind, Result};
use crate::test_util::make_project_with_lib;
use crate::util::Project;

const CONFIG: &str = "[[tasks.status]]\nvalue = \"wip\"\n\
                      [[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
                      [tasks.fields.x-deadline]\ntype = \"date\"\n\
                      [tasks.recur]\ndue-field = \"x-deadline\"\n";
const SOURCE: &str = mindtape::typst_task!(
    r#"(
  title: "Chore",
  status: done(2026, 6, 1)[Finished],
  tags: ("maintenance",),
  reviewed: on(2026, 5, 28),
  x-deadline: on(2099, 6, 15),
  start: on(2099, 6, 10),
  links: edge("related", "other.typ")[same _room_] + edge("recurred-from", "old.typ"),
  recur: every(weeks: 1, anchor: "due", count: 3),
)

== Summary

Body.
"#
);
const NEIGHBOR: &str = mindtape::typst_task!(r#"(title: "Neighbor", status: done(2026, 6, 1))"#);

fn fixture(source: &str) -> (tempfile::TempDir, Project, Task) {
    let (dir, project) = make_project_with_lib(
        PRELUDE,
        &[
            ("chore.typ", source),
            ("old.typ", NEIGHBOR),
            ("other.typ", NEIGHBOR),
        ],
        CONFIG,
    );
    let task = project
        .outcome
        .tasks
        .iter()
        .find(|task| task.id == "chore")
        .unwrap()
        .clone();
    (dir, project, task)
}

fn assert_mismatch(result: Result<()>, field: &str) {
    let err = result.unwrap_err();
    assert_eq!(err.kind(), Kind::Refused);
    assert!(
        diag::plain(&err).contains(&format!("unexpected value for: '{field}'")),
        "{err}"
    );
}

fn assert_unchanged(path: &Path, source: &str) {
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}

fn assert_refused_in_place(source: &str, skip: bool, field: &str) {
    let (_dir, project, task) = fixture(source);
    let abs = project.root.join(&task.file);
    let recur = task.recur.as_ref().unwrap();
    let result = do_in_place(&project, &task, &abs, recur, &recur_args(skip, false));
    assert_mismatch(result, field);
    assert_unchanged(&abs, source);
}

#[test]
fn spawn_advances_the_active_count_and_preserves_unrelated_fields() {
    let source = SOURCE.replace("#show:", "#let unused = every(days: 1, count: 99)\n#show:");
    let (_dir, project, task) = fixture(&source);
    let abs = project.root.join(&task.file);
    do_spawn(
        &project,
        &task,
        &abs,
        task.recur.as_ref().unwrap(),
        &recur_args(false, false),
    )
    .unwrap();

    let outcome = load_project(&project.root, &project.config);
    let spawned = outcome
        .tasks
        .iter()
        .find(|task| task.id == "chore-2099-06-22")
        .unwrap();
    assert_eq!(spawned.recur.as_ref().unwrap().count, Some(2));
    assert_eq!(
        anchor_date(spawned, &project.config)
            .unwrap()
            .unwrap()
            .to_string(),
        "2099-06-22"
    );
    assert_eq!(spawned.start.as_deref(), Some("2099-06-17"));
    let status = spawned.status.as_ref().unwrap();
    assert_eq!(status.name, "wip");
    assert_eq!(status.note, None);
    assert_eq!(spawned.tags, task.tags);
    assert_eq!(spawned.reviewed, task.reviewed);
    assert_eq!(spawned.body, task.body);
    assert_eq!(spawned.links.first(), task.links.first());
    assert_eq!(spawned.links.len(), 2);
    let predecessor = spawned.links.last().unwrap();
    assert_eq!(predecessor.kind, "recurred-from");
    assert_eq!(predecessor.task, "chore.typ");
    let written = fs::read_to_string(project.root.join(&spawned.file)).unwrap();
    assert!(written.contains("let unused = every(days: 1, count: 99)"));
    assert_unchanged(&abs, &source);
}

#[test]
fn skip_refuses_when_the_helper_ignores_the_count_edit() {
    let source = SOURCE.replace("#show:", "#let period = every\n\
        #let every(weeks: 1, anchor: none, count: none) = period(weeks: weeks, anchor: anchor, count: 3)\n\
        #show:");
    assert_refused_in_place(&source, true, "recur");
}

#[test]
fn skip_refuses_when_the_configured_due_field_evaluates_to_a_different_date() {
    let source = SOURCE.replace(
        "#show:",
        "#let date = on\n\
         #let on(y, m, d) = date(y, m, if y == 2099 and d == 22 { 23 } else { d })\n\
         #show:",
    );
    assert_refused_in_place(&source, true, "x-deadline");
}

#[test]
fn mutate_refuses_when_the_status_constructor_keeps_the_old_status() {
    let source = SOURCE.replace(
        "#show:",
        "#let wip(y, m, d) = done(2026, 6, 1)[Finished]\n#show:",
    );
    assert_refused_in_place(&source, false, "status");
}

#[test]
fn spawn_refuses_when_replacing_a_predecessor_would_drop_a_sibling_edge() {
    let source = SOURCE
        .replace("#show:", "#let recurred-from(target) = edge(\"recurred-from\", target) + edge(\"related\", \"other.typ\")[same _room_]\n#show:")
        .replace(r#"edge("related", "other.typ")[same _room_] + edge("recurred-from", "old.typ")"#,
                 r#"recurred-from("old.typ")"#);
    let (_dir, project, task) = fixture(&source);
    let abs = project.root.join(&task.file);
    assert_eq!(task.links.len(), 2);
    let result = do_spawn(
        &project,
        &task,
        &abs,
        task.recur.as_ref().unwrap(),
        &recur_args(false, false),
    );
    assert_mismatch(result, "links");
    assert!(!project.root.join("tasks/chore-2099-06-22.typ").exists());
    assert_unchanged(&abs, &source);
}

#[test]
fn advance_writes_nothing_when_the_second_candidate_has_the_wrong_predecessor() {
    let (_dir, project, task) = fixture(SOURCE);
    let abs = project.root.join(&task.file);
    let mut entries =
        build_advance_chain(&project, &task, &abs, task.recur.as_ref().unwrap(), 2).unwrap();
    let [_, second] = entries.as_mut_slice() else {
        panic!("expected a two-hop plan")
    };
    assert!(second.rewrite.source.contains("chore-2099-06-22.typ"));
    second.rewrite.source = second
        .rewrite
        .source
        .replace("chore-2099-06-22.typ", "chore.typ");

    assert_mismatch(write_advance_chain(&project, &entries, false), "links");
    assert!(entries.iter().all(|entry| !entry.file.exists()));
    assert_unchanged(&abs, SOURCE);
}
