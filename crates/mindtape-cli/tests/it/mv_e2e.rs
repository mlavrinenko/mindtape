//! End-to-end battery for `mt mv`: renaming a task's file stem, which is its
//! identity, and retargeting every inbound `links:` edge onto the new one.
//!
//! This lives here rather than as an inline `#[path]` unit test, so it runs the
//! compiled `mt` binary end-to-end. It exercises the real prelude edge helpers
//! (`edge("depends-on", ...)`, `edge("related", ...)`, `edge("blocks", ...)`) and a git repo, where the move goes
//! through `git mv`, then proves `mt check` stays green. That is the whole
//! point: a rename that missed an inbound edge leaves a dangling one.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::write_file;
use std::path::Path;

use crate::support;

/// A tasks root plus the default edge kinds and the custom `blocks` kind the
/// referrer's `edge("blocks", …)` needs to resolve.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [[tasks.links.kinds]]\nname = \"depends-on\"\nblocking = true\nacyclic = true\n\n\
    [[tasks.links.kinds]]\nname = \"related\"\nnote = \"required\"\n\n\
    [[tasks.links.kinds]]\nname = \"blocks\"\n";

/// The task the rename targets.
const SUBJECT: &str = mindtape::typst_task!(
    "(\n  \
title: \"Subject\",\n  \
status: wip(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

/// The stem `mv` must refuse to land on.
const TAKEN: &str = mindtape::typst_task!(
    "(\n  \
title: \"Taken\",\n  \
status: wip(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

/// Three inbound edges to `old`, one per shape the retarget must reach: a plain
/// a `depends-on` edge, a note-bearing `related` edge, and a custom kind.
const REFERRER: &str = mindtape::typst_task!(
    "(\n  \
title: \"Referrer\",\n  \
status: wip(2026, 6, 1),\n  \
links: edge(\"depends-on\", \"old.typ\") + edge(\"related\", \"old.typ\")[why] + edge(\"blocks\", \"old.typ\"),\n\
)\n\n== Summary\n\nBody.\n"
);

/// An inbound edge from a sub-folder, authored as a relative path. Only the
/// last component identifies the task, so the `../` prefix must survive the
/// rewrite.
const NESTED: &str = mindtape::typst_task!(
    "(\n  \
title: \"Nested\",\n  \
status: wip(2026, 6, 1),\n  \
links: edge(\"depends-on\", \"../old.typ\"),\n\
)\n\n== Summary\n\nBody.\n"
);

fn mt(dir: &Path) -> assert_cmd::Command {
    support::mt(dir)
}

/// The project every arm starts from: the subject, its three referrers (one of
/// them in a sub-folder), and a task already holding the `taken` stem.
fn scaffold() -> tempfile::TempDir {
    let dir = support::scaffold_config(
        CONFIG,
        &[
            ("old.typ", SUBJECT),
            ("taken.typ", TAKEN),
            ("referrer.typ", REFERRER),
        ],
    );
    std::fs::create_dir_all(dir.path().join("tasks/sub")).unwrap();
    write_file(dir.path(), "tasks/sub/nested.typ", NESTED);
    dir
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

#[test]
fn mv_renames_the_file_and_retargets_every_inbound_edge() {
    let dir = scaffold();
    support::git_commit_all(dir.path());

    mt(dir.path())
        .args(["mv", "old", "new"])
        .assert()
        .success()
        .stdout(predicates::str::contains(support::shown(
            "tasks/new.typ",
            &[
                "tasks/sub/nested.typ",
                "tasks/referrer.typ",
                "tasks/taken.typ",
                "tasks/new.typ",
                "tasks/old.typ",
            ],
        )))
        .stdout(predicates::str::contains("4 links in 2 files"));

    assert!(!dir.path().join("tasks/old.typ").exists());
    assert!(dir.path().join("tasks/new.typ").exists());

    let referrer = read(dir.path(), "tasks/referrer.typ");
    assert!(
        !referrer.contains("\"old.typ\""),
        "an edge still names the old stem:\n{referrer}"
    );
    assert_eq!(
        referrer.matches("\"new.typ\"").count(),
        3,
        "every edge must be retargeted:\n{referrer}"
    );
    // The splice touches the target literal and nothing else.
    assert!(referrer.contains("[why]"), "note dropped:\n{referrer}");
    assert!(
        referrer.contains("edge(\"blocks\", "),
        "kind dropped:\n{referrer}"
    );

    // Only the last path component names the task; the `../` prefix stays.
    let nested = read(dir.path(), "tasks/sub/nested.typ");
    assert!(
        nested.contains("\"../new.typ\""),
        "relative prefix lost:\n{nested}"
    );

    // The dangling-edge regression: no inbound edge points at a missing task.
    support::check_ok(dir.path());
}

#[test]
fn mv_checks_the_one_task_left_after_the_rename() {
    let config = format!(
        "{CONFIG}\n[[tasks.rules]]\nname = \"one-task\"\nassert = 'tasks.len() == 1'\nseverity = \"error\"\n"
    );
    let source = SUBJECT.replace("\"Subject\"", "read(\"../title.txt\")");
    let dir = support::scaffold_config(&config, &[("old.typ", &source)]);
    write_file(dir.path(), "title.txt", "Subject");
    support::check_ok(dir.path());

    support::run_ok(dir.path(), &["mv", "old", "new"]);

    assert!(!dir.path().join("tasks/old.typ").exists());
    support::check_ok(dir.path());
    assert_eq!(read(dir.path(), "tasks/new.typ"), source);
}

#[test]
fn mv_refuses_when_retargeting_a_helper_changes_its_note() {
    let referrer = mindtape::typst_import!(
        r#"#let noted(target) = edge("related", target, if target == "old.typ" { [before] } else { [after] })
#show: task.with(title: "Referrer", status: wip(2026, 6, 1), links: noted("old.typ"))
"#
    );
    refused_rename(
        &[("old.typ", SUBJECT), ("referrer.typ", referrer)],
        "unexpected value for: 'links'",
    );
}

#[test]
fn mv_refuses_to_leave_a_self_link_pointing_at_the_old_path() {
    let source = mindtape::typst_task!(
        r#"(title: "Subject", status: wip(2026, 6, 1), links: edge("related", "old.typ")[self])
"#
    );
    refused_rename(&[("old.typ", source)], "links to itself");
}

fn refused_rename(files: &[(&str, &str)], reason: &str) {
    let dir = support::scaffold_config(CONFIG, files);
    let root = dir.path();
    support::check_ok(root);
    support::assert_fails(root, &["mv", "old", "new"])
        .stderr(predicates::str::contains(reason.to_owned()));
    assert!(!root.join("tasks/new.typ").exists());
    for (name, source) in files {
        assert_eq!(read(root, &format!("tasks/{name}")), *source);
    }
}

#[test]
fn mv_stages_the_rename_through_git_when_the_tree_is_a_repository() {
    let dir = scaffold();
    support::git_commit_all(dir.path());

    support::run_ok(dir.path(), &["mv", "old", "new"]);

    let staged = std::process::Command::new("git")
        .current_dir(dir.path())
        .args(["diff", "--cached", "--name-status", "-M"])
        .output()
        .unwrap();
    let staged = String::from_utf8_lossy(&staged.stdout).into_owned();
    assert!(
        staged.contains("tasks/new.typ") && staged.contains("tasks/old.typ"),
        "the rename was not staged:\n{staged}"
    );
}

#[test]
fn mv_falls_back_to_a_plain_rename_without_a_repository() {
    // No `git init`: the move is an ordinary filesystem rename and the inbound
    // rewrite is unchanged — the same no-repository fallback `mt rm` makes when
    // it strips an edge.
    let dir = scaffold();

    support::run_ok(dir.path(), &["mv", "old", "new"]);

    assert!(dir.path().join("tasks/new.typ").exists());
    assert!(!dir.path().join("tasks/old.typ").exists());
    assert!(read(dir.path(), "tasks/referrer.typ").contains("\"new.typ\""));
    support::check_ok(dir.path());
}

#[test]
fn mv_refuses_a_taken_stem_before_moving_anything() {
    let dir = scaffold();

    mt(dir.path())
        .args(["mv", "old", "taken"])
        .assert()
        .failure()
        .stderr(predicates::str::diff(support::shown(
            "error: stem is taken: 'taken'\n\
             hint: pick another stem\n\
             note: held by: tasks/taken.typ\n",
            &[
                "tasks/sub/nested.typ",
                "tasks/referrer.typ",
                "tasks/taken.typ",
                "tasks/new.typ",
                "tasks/old.typ",
            ],
        )));

    assert!(dir.path().join("tasks/old.typ").exists());
    assert!(read(dir.path(), "tasks/referrer.typ").contains("\"old.typ\""));
}

#[test]
fn mv_dry_run_prints_the_plan_and_leaves_the_tree_untouched() {
    let dir = scaffold();
    let before = read(dir.path(), "tasks/referrer.typ");

    mt(dir.path())
        .args(["mv", "old", "new", "--dry-run"])
        .assert()
        .success()
        .stdout(predicates::str::contains(support::shown(
            "tasks/referrer.typ",
            &[
                "tasks/sub/nested.typ",
                "tasks/referrer.typ",
                "tasks/taken.typ",
                "tasks/new.typ",
                "tasks/old.typ",
            ],
        )))
        .stdout(predicates::str::contains("dry run: nothing written"));

    assert!(dir.path().join("tasks/old.typ").exists());
    assert!(!dir.path().join("tasks/new.typ").exists());
    assert_eq!(read(dir.path(), "tasks/referrer.typ"), before);
}

#[test]
fn mv_refuses_a_stem_carrying_a_path_separator() {
    // Moving a task between folders changes its derived tags and is a decision
    // of its own; `mv` renames in place and says so rather than guessing.
    let dir = scaffold();

    support::assert_fails(dir.path(), &["mv", "old", "sub/new"]);

    assert!(dir.path().join("tasks/old.typ").exists());
}
