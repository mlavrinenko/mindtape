//! End-to-end test for `mt rm` retargeting `links:` edges onto SWHID tombstones.
//!
//! Lives here (not an inline `#[path]` unit test) so it exercises the real
//! prelude `edge(...)` calls, a real git repo, and
//! the compiled `mt` binary end-to-end. The repo matters because the tombstone
//! pins the retired file's last-touch commit. The suite then proves `mt check`
//! stays green once the survivor's inbound edges point at the tombstone. Mirrors
//! `recur_e2e.rs`.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use predicates::prelude::PredicateBooleanExt;

mod folder;
mod rules;
use crate::support;

use support::{git_commit_all, scaffold_config};

/// A tasks root plus the default edge kinds and a custom `blocks` edge kind,
/// so the survivor's `edge("blocks", …)` resolves and `mt check` accepts it.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [[tasks.links.kinds]]\nname = \"depends-on\"\nblocking = true\nacyclic = true\n\n\
    [[tasks.links.kinds]]\nname = \"related\"\nnote = \"required\"\n\n\
    [[tasks.links.kinds]]\nname = \"blocks\"\n";

const BATCH_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [[tasks.links.kinds]]\nname = \"depends-on\"\nblocking = true\nacyclic = true\n\n\
    [[tasks.links.kinds]]\nname = \"related\"\nnote = \"required\"\n\n\
    [[tasks.links.kinds]]\nname = \"blocks\"\n\n\
    [rm]\ndefault-filter = \"status != none and status.name == \\\"wip\\\"\"\n";

/// A terminal task, so `mt rm` sweeps it without a target override.
const GONE: &str = mindtape::typst_task!(
    "(\n  \
title: \"Gone\",\n  \
status: done(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

/// A non-terminal removed task: `mt rm` still rewrites its inbound edge, even
/// though the file itself is not terminal.
const REMOVED: &str = mindtape::typst_task!(
    "(\n  \
title: \"Gone\",\n  \
status: wip(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

/// The survivor holds three inbound edges to `gone`, one per kind the fix must
/// retarget: plain `depends-on`, the note-bearing `related` escape hatch, and a
/// custom kind via `edge(...)`. None uses `link(...)`.
const LIVE: &str = mindtape::typst_task!(
    "(\n  \
title: \"Live\",\n  \
status: wip(2026, 6, 1),\n  \
links: edge(\"depends-on\", \"gone.typ\") + edge(\"related\", \"gone.typ\")[why] + edge(\"blocks\", \"gone.typ\"),\n\
)\n\n== Summary\n\nBody.\n"
);

/// A survivor that never references `gone`: the unreferenced-removal case,
/// where deletion doesn't need a tombstone or git.
const UNRELATED: &str = mindtape::typst_task!(
    "(\n  \
title: \"Unrelated\",\n  \
status: wip(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

/// Two independently-removed tasks (`gone-a`, `gone-b`), each with its own
/// survivor, for the multi-target `mt rm` batch below.
const GONE_A: &str = mindtape::typst_task!(
    "(\n  \
title: \"Gone A\",\n  \
status: done(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

const GONE_B: &str = mindtape::typst_task!(
    "(\n  \
title: \"Gone B\",\n  \
status: done(2026, 6, 1),\n\
)\n\n== Summary\n\nBody.\n"
);

const LIVE_A: &str = mindtape::typst_task!(
    "(\n  \
title: \"Live A\",\n  \
status: wip(2026, 6, 1),\n  \
links: edge(\"depends-on\", \"gone-a.typ\"),\n\
)\n\n== Summary\n\nBody.\n"
);

const LIVE_B: &str = mindtape::typst_task!(
    "(\n  \
title: \"Live B\",\n  \
status: wip(2026, 6, 1),\n  \
links: edge(\"depends-on\", \"gone-b.typ\"),\n\
)\n\n== Summary\n\nBody.\n"
);

/// Scaffold the project files (config, in-tree lib, and the given task sources)
/// without initializing git.
fn scaffold_files(files: &[(&str, &str)]) -> tempfile::TempDir {
    scaffold_config(CONFIG, files)
}

/// The `gone`/`live` pair every `mt rm` test starts from.
fn gone_and_live() -> tempfile::TempDir {
    scaffold_files(&[("gone.typ", GONE), ("live.typ", LIVE)])
}

/// The `gone`/`unrelated` pair a test that keeps a bystander starts from.
fn gone_and_unrelated() -> tempfile::TempDir {
    scaffold_files(&[("gone.typ", GONE), ("unrelated.typ", UNRELATED)])
}

/// Scaffold a committed-clean git repo with the config, in-tree lib, and the
/// referencing task pair.
fn scaffold() -> tempfile::TempDir {
    let dir = gone_and_live();
    git_commit_all(dir.path());
    dir
}

fn mt(dir: &Path) -> assert_cmd::Command {
    support::mt(dir)
}

#[test]
fn rm_retargets_every_links_edge_and_check_stays_green() {
    let dir = scaffold();

    // Retire `gone`; `-y` skips the confirmation prompt.
    support::run_ok(dir.path(), &["rm", "-y", "gone"]);

    // The retired file is gone; the survivor's edges now point at the tombstone.
    assert!(!dir.path().join("tasks/gone.typ").exists());
    let live = std::fs::read_to_string(dir.path().join("tasks/live.typ")).unwrap();
    assert!(
        live.contains("swh:1:rev:"),
        "no tombstone in survivor:\n{live}"
    );
    assert!(
        !live.contains("\"gone.typ\""),
        "a raw edge target survived the retarget:\n{live}"
    );
    // The `related` note and the custom kind name are untouched by the splice.
    assert!(live.contains("[why]"), "note dropped:\n{live}");
    assert!(live.contains("edge(\"blocks\", "), "kind dropped:\n{live}");

    // The dangling-edge regression: with every inbound edge tombstoned, no
    // survivor edge resolves to a missing task, so validation stays green.
    support::check_ok(dir.path());
}

#[test]
fn rm_takes_two_refs_in_one_invocation_and_rewrites_each_inbound_link() {
    // TARGET is variadic: two refs in one call retire both, with one
    // confirmation prompt and one tombstone/rewrite pass covering the set —
    // not two separate `mt rm` invocations.
    let dir = scaffold_files(&[
        ("gone-a.typ", GONE_A),
        ("gone-b.typ", GONE_B),
        ("live-a.typ", LIVE_A),
        ("live-b.typ", LIVE_B),
    ]);
    git_commit_all(dir.path());

    mt(dir.path())
        .args(["rm", "-y", "gone-a", "gone-b"])
        .assert()
        .success()
        .stdout(predicates::str::contains("deleted 2 tasks"))
        .stdout(predicates::str::contains("rewrote 2 links in 2 files"));

    // Both retired files are gone.
    assert!(!dir.path().join("tasks/gone-a.typ").exists());
    assert!(!dir.path().join("tasks/gone-b.typ").exists());

    // Each survivor's own inbound edge was rewritten onto its own tombstone.
    let live_a = std::fs::read_to_string(dir.path().join("tasks/live-a.typ")).unwrap();
    assert!(
        live_a.contains("swh:1:rev:") && live_a.contains("path=tasks/gone-a.typ"),
        "live-a not tombstoned:\n{live_a}"
    );
    assert!(
        !live_a.contains("\"gone-a.typ\""),
        "raw edge survived:\n{live_a}"
    );
    let live_b = std::fs::read_to_string(dir.path().join("tasks/live-b.typ")).unwrap();
    assert!(
        live_b.contains("swh:1:rev:") && live_b.contains("path=tasks/gone-b.typ"),
        "live-b not tombstoned:\n{live_b}"
    );
    assert!(
        !live_b.contains("\"gone-b.typ\""),
        "raw edge survived:\n{live_b}"
    );

    support::check_ok(dir.path());
}

#[test]
fn rm_deletes_unreferenced_task_outside_git_repo() {
    // No repository anywhere: a task nothing references must be removable
    // anyway — no toplevel discovery, no tombstone, no committed-clean guard.
    let dir = gone_and_unrelated();

    // --dry-run reports the plan without git and writes nothing.
    support::run_ok(dir.path(), &["rm", "--dry-run", "-y", "gone"]);
    support::assert_exists(dir.path(), "tasks/gone.typ");

    // No git anywhere: the hint would point at a tool the user deliberately
    // does not have, so it must not print.
    mt(dir.path())
        .args(["rm", "-y", "gone"])
        .assert()
        .success()
        .stdout(predicates::str::contains("review the changes and commit").not());

    assert!(!dir.path().join("tasks/gone.typ").exists());
    // The survivor is untouched — no tombstone, no rewrite.
    let unrelated = std::fs::read_to_string(dir.path().join("tasks/unrelated.typ")).unwrap();
    assert!(!unrelated.contains("swh:1:rev:"), "survivor was rewritten");
    support::check_ok(dir.path());
}

#[test]
fn rm_deletes_unreferenced_task_inside_git_repo() {
    // The fast path also applies when git exists: nothing references `gone`,
    // so deletion still skips the repository entirely.
    let dir = gone_and_unrelated();
    git_commit_all(dir.path());

    // A git repository does exist here, so the commit hint belongs.
    mt(dir.path())
        .args(["rm", "-y", "gone"])
        .assert()
        .success()
        .stdout(predicates::str::contains("review the changes and commit"));

    assert!(!dir.path().join("tasks/gone.typ").exists());
    support::assert_exists(dir.path(), "tasks/unrelated.typ");
    support::check_ok(dir.path());
}

#[test]
fn rm_strips_inbound_edges_and_deletes_without_git() {
    // No repository anywhere: no SWHID can be minted, so every inbound edge to
    // `gone` goes whole and the file is deleted.
    let dir = gone_and_live();

    mt(dir.path())
        .args(["rm", "--dry-run", "-y", "gone"])
        .assert()
        .success()
        .stdout(predicates::str::contains("would delete 1 task:"))
        .stdout(predicates::str::contains(
            "would rewrite 3 links in 1 file:",
        ));
    support::assert_exists(dir.path(), "tasks/gone.typ");

    support::run_ok(dir.path(), &["rm", "-y", "gone"]);
    support::check_ok(dir.path());

    assert!(!dir.path().join("tasks/gone.typ").exists());
    let live = std::fs::read_to_string(dir.path().join("tasks/live.typ")).unwrap();
    assert!(!live.contains("gone.typ"), "edge survived:\n{live}");
    assert!(!live.contains("+"), "separator survived:\n{live}");
    assert!(!live.contains("swh:1:rev:"), "tombstone written:\n{live}");
}

fn assert_rewrite_refused(live: &str, error: &str) {
    let files = [
        ("gone.typ", GONE),
        ("live.typ", live),
        ("unrelated.typ", UNRELATED),
    ];
    let dir = scaffold_files(&files);
    let root = dir.path();
    support::check_ok(root);

    let stderr = support::refusal(root, &["rm", "-y", "gone"]);
    assert!(stderr.contains(error), "expected {error:?}: {stderr}");

    for (name, source) in files {
        let bytes = std::fs::read(root.join("tasks").join(name)).unwrap();
        assert_eq!(bytes, source.as_bytes(), "{name} changed");
    }
}

#[test]
fn rm_refuses_to_drop_an_unrelated_edge_emitted_by_the_same_helper() {
    let live = mindtape::typst_import!(
        "#let two(target) = edge(\"related\", target)[first] + edge(\"related\", \"unrelated.typ\")[second]\n",
        "#show: task.with(title: \"Live\", status: wip(2026, 6, 1), links: two(\"gone.typ\"))\n"
    );
    assert_rewrite_refused(live, "unexpected value for: 'links'");
}

#[test]
fn rm_refuses_a_survivor_rewrite_that_does_not_evaluate() {
    let live = mindtape::typst_import!(
        "#let label = link(\"gone.typ\")[label]\n",
        "#show: task.with(title: \"Live\", status: wip(2026, 6, 1))\n",
        "#label\n"
    );
    assert_rewrite_refused(live, "expected expression");
}

#[test]
fn rm_batch_removing_every_referrer_needs_no_rewrite() {
    // The only referrer of `gone` is `live`, and both are being removed — the
    // batch must not trim its own edges, so deletion is plain.
    let dir = scaffold_config(BATCH_CONFIG, &[("gone.typ", REMOVED), ("live.typ", LIVE)]);

    support::run_ok(dir.path(), &["rm", "-y"]);

    assert!(!dir.path().join("tasks/gone.typ").exists());
    assert!(!dir.path().join("tasks/live.typ").exists());
}

/// A project holding one terminal task and the `[[on.rm]]` hook `before` list,
/// firing on `when`.
fn scaffold_hook(when: &str, actions: &str) -> tempfile::TempDir {
    scaffold_config(
        &format!(
            "[tasks]\nroots = [\"tasks\"]\n\n[[on.rm]]\nwhen = '{when}'\nbefore = [{actions}]\n"
        ),
        &[("gone.typ", GONE)],
    )
}

/// A project holding one terminal task, a bystander, and the `[[on.rm]]` hook
/// `after` list, firing on `when`.
fn scaffold_after(when: &str, after: &str) -> tempfile::TempDir {
    scaffold_config(
        &format!("[tasks]\nroots = [\"tasks\"]\n\n[[on.rm]]\nwhen = '{when}'\nafter = [{after}]\n"),
        &[("gone.typ", GONE), ("unrelated.typ", UNRELATED)],
    )
}

/// `mt rm -y gone` in `dir`, asserting it fails with `error` and `hint`.
fn assert_refused(dir: &Path, error: &str, hint: &str) {
    mt(dir)
        .args(["rm", "-y", "gone"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(error))
        .stderr(predicates::str::contains(hint));
}

/// A run-less `[[on.rm]]` gate refuses the removal before the file goes. It
/// runs nothing, so it doesn't need `mt allow`.
#[test]
fn a_runless_on_rm_gate_refuses_before_the_file_goes() {
    let dir = scaffold_hook(
        "terminal",
        r#"{ gate = true, message = "clean the worktree first" }"#,
    );

    assert_refused(
        dir.path(),
        "error: gate refused\n",
        "hint: clean the worktree first\n",
    );

    support::assert_exists(dir.path(), "tasks/gone.typ");
}

/// A `when` that matches no removed task leaves the removal alone.
#[test]
fn an_on_rm_gate_whose_when_misses_does_not_refuse() {
    let dir = scaffold_hook(
        r#""chore" in tags"#,
        r#"{ gate = true, message = "clean the worktree first" }"#,
    );

    support::run_ok(dir.path(), &["rm", "-y", "gone"]);

    assert!(!dir.path().join("tasks/gone.typ").exists());
}

/// A failing `run` gate refuses the removal, and the file stays. The command
/// runs only once the user allows it.
#[test]
fn a_failing_on_rm_run_gate_refuses_before_the_file_goes() {
    let dir = scaffold_hook(
        "terminal",
        r#"{ run = "exit 1", gate = true, message = "clean the worktree first" }"#,
    );
    support::allow(dir.path());

    assert_refused(
        dir.path(),
        "error: gate failed: 'exit 1': exit 1\n",
        "hint: clean the worktree first\n",
    );

    support::assert_exists(dir.path(), "tasks/gone.typ");
}

/// A `run` without `gate` only warns when it fails, and the removal goes on.
#[test]
fn a_failing_on_rm_run_without_gate_only_warns() {
    let dir = scaffold_hook("terminal", r#"{ run = "exit 1" }"#);
    support::allow(dir.path());

    mt(dir.path())
        .args(["rm", "-y", "gone"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "warning: exit 1 (exit 1) — fix it, then run the command yourself; the removal is not blocked\n",
        ));

    assert!(!dir.path().join("tasks/gone.typ").exists());
}

/// An `after` command runs once the file has left the tree. The listing it
/// reads then omits the removed task.
#[test]
fn an_after_command_runs_once_the_file_is_gone() {
    let dir = scaffold_after("terminal", r#"{ run = "mt ls --json > after.json" }"#);
    support::allow(dir.path());

    support::mt_on_path(dir.path(), &["rm", "-y", "gone"])
        .assert()
        .success();

    assert!(!dir.path().join("tasks/gone.typ").exists());
    let after = std::fs::read_to_string(dir.path().join("after.json")).unwrap();
    assert!(
        after.contains("unrelated"),
        "the command must read the project after the delete: {after}"
    );
    assert!(
        !after.contains("gone"),
        "the removed task must be gone before the command reads it: {after}"
    );
}

/// A failing `after` command warns and the removal still succeeds: the file is
/// already gone, so nothing can refuse it.
#[test]
fn a_failing_after_command_warns_and_the_removal_succeeds() {
    let dir = scaffold_after(
        "terminal",
        r#"{ run = "exit 3", message = "refresh the arms" }"#,
    );
    support::allow(dir.path());

    mt(dir.path())
        .args(["rm", "-y", "gone"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "warning: exit 3 (exit 3) — refresh the arms\n",
        ));

    assert!(!dir.path().join("tasks/gone.typ").exists());
}
