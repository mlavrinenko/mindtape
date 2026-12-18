#![allow(clippy::unwrap_used, clippy::indexing_slicing, unsafe_code)]

use mindtape::test_support::tempdir_with_files;
use mindtape::test_support::write_file;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use mindtape::link::Link;
use mindtape::test_support::bare_task;
use mindtape::{Status, Task};
use swhid_mint::test_support::repo_with;

use super::report::rewrite_link_count;
use super::{Plan, apply, removal};
use crate::git;
use typst_cleanup::{Rewrite, is_clean};

/// [`typst_cleanup::referrers`] over `tasks` with `rm`'s policy.
pub(super) fn referrers(
    tasks: &[Task],
    eligible: &HashSet<String>,
    root: &Path,
) -> crate::diag::Result<BTreeMap<PathBuf, BTreeSet<String>>> {
    let (retire, survivors) = super::artifacts(tasks, eligible, root);
    Ok(typst_cleanup::referrers(
        &retire,
        &survivors,
        &super::TaskLinks,
    )?)
}

/// Every id some survivor references: the union of [`referrers`].
fn inbound_references(
    tasks: &[Task],
    eligible: &HashSet<String>,
    root: &Path,
) -> crate::diag::Result<HashSet<String>> {
    Ok(referrers(tasks, eligible, root)?
        .into_values()
        .flatten()
        .collect())
}

/// Build an eligible id set from string slices.
pub(super) fn ids(values: &[&str]) -> HashSet<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

pub(super) fn task(id: &str, file: &str, status: Option<&str>) -> Task {
    let mut t = bare_task(id);
    t.file = PathBuf::from(file);
    t.status = status.map(|name| Status {
        name: name.to_owned(),
        date: None,
        note: None,
    });
    t
}

/// One evaluated edge to `target` for synthetic tasks.
fn edge(target: &str) -> Link {
    Link {
        task: target.to_owned(),
        kind: "related".to_owned(),
        note: None,
    }
}

/// The recurring `gone` (carrying `gone_status`) + `live` task pair, with
/// `live` holding evaluated edges to `targets`.
fn gone_and_live_with_links(gone_status: &str, targets: &[&str]) -> Vec<Task> {
    let mut live = task("live", "live.typ", None);
    live.links = targets.iter().map(|target| edge(target)).collect();
    vec![task("gone", "gone.typ", Some(gone_status)), live]
}

/// The `gone`/`live` pair where `live` depends on `gone`.
fn gone_and_live(gone_status: &str) -> Vec<Task> {
    gone_and_live_with_links(gone_status, &["gone.typ"])
}

/// The plan `mt rm` builds for the `gone`/`live` pair over `files`, committed
/// clean in a fresh repository.
fn plan_over(files: &[(&str, &str)], gone_status: &str) -> (tempfile::TempDir, Plan) {
    plan_over_links(files, gone_status, &["gone.typ"])
}

/// [`plan_over`] with explicit evaluated links for `live`.
fn plan_over_links(
    files: &[(&str, &str)],
    gone_status: &str,
    live_targets: &[&str],
) -> (tempfile::TempDir, Plan) {
    let (dir, root) = repo_with(files);
    let tasks = gone_and_live_with_links(gone_status, live_targets);
    let plan = removal(&tasks, &ids(&["gone"]), &root).unwrap();
    (dir, plan)
}

/// A survivor whose `links:` field carries `edges` (a raw helper-call
/// expression), wrapped in the task marker shape `mt rm` scans.
fn survivor(edges: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.10.0\": *\n\n\
#show: task.with(\n  title: \"Live\",\n  links: {edges},\n)\n\n== Summary\n\nBody.\n"
    )
}

/// The `depends-on` survivor used across the base cases: one inbound edge to
/// `gone`, authored as a helper call over a plain stem string (never
/// `link(...)`). That is the shape the crate's `link()`-only scanner cannot
/// see.
fn depends_survivor() -> String {
    survivor("depends-on(\"gone.typ\")")
}

/// `plan` deletes `gone.typ` and nothing else.
fn assert_deletes_gone(plan: &Plan) {
    assert_eq!(plan.deletions.len(), 1);
    assert_eq!(plan.deletions[0].rel, PathBuf::from("gone.typ"));
}

/// Assert `rewrite` retargeted exactly `links` inbound edge(s) onto `gone`'s
/// SWHID tombstone, and that no un-rewritten reference to `gone.typ` remains.
fn assert_tombstoned(rewrite: &typst_cleanup::Rewrite, links: usize) {
    assert_eq!(rewrite.links, links);
    assert!(rewrite.contents.contains("swh:1:rev:"));
    assert!(rewrite.contents.contains("path=gone.typ"));
    assert!(!rewrite.contents.contains("\"gone.typ\""));
}

/// Assert `text` contains every `needle`.
fn assert_mentions(text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
}

#[test]
fn a_tracked_task_mints_a_swhid_and_repoints_its_inbound_edge() {
    let (_dir, plan) = plan_over(
        &[
            ("gone.typ", "gone body\n"),
            ("live.typ", &depends_survivor()),
        ],
        "done",
    );

    assert_deletes_gone(&plan);
    assert_eq!(plan.rewrites.len(), 1);
    assert_tombstoned(&plan.rewrites[0], 1);
}

#[test]
fn an_untracked_task_strips_its_inbound_edge() {
    // `gone.typ` is on disk but no commit touches it, so no SWHID would recover
    // it: the edge goes whole instead.
    let (_dir, root) = repo_with(&[("seed.txt", "seed\n")]);
    write_file(&root, "gone.typ", "gone body\n");
    write_file(&root, "live.typ", depends_survivor());
    let tasks = gone_and_live("done");

    let plan = removal(&tasks, &ids(&["gone"]), &root).unwrap();

    assert_eq!(plan.deletions.len(), 1);
    assert_eq!(plan.rewrites.len(), 1);
    let rewrite = &plan.rewrites[0];
    assert_eq!(rewrite.links, 1);
    assert!(!rewrite.contents.contains("swh:1:rev:"), "minted anyway");
    assert!(!rewrite.contents.contains("gone.typ"), "edge survived");
    assert!(!rewrite.contents.contains("links:"), "dangling key");
}

#[test]
fn a_dirty_task_strips_because_its_swhid_would_name_the_head_bytes() {
    // The file is in history, but its working bytes differ from `HEAD`'s. A
    // SWHID minted here would recover the committed file, not the one being
    // deleted, so the edge strips.
    let (_dir, root) = repo_with(&[("gone.typ", "gone\n"), ("live.typ", &depends_survivor())]);
    write_file(&root, "gone.typ", "changed\n");
    let tasks = gone_and_live("done");

    let plan = removal(&tasks, &ids(&["gone"]), &root).unwrap();

    assert_eq!(plan.rewrites.len(), 1);
    assert!(!plan.rewrites[0].contents.contains("swh:1:rev:"));
    assert!(!plan.rewrites[0].contents.contains("gone.typ"));
}

#[test]
fn a_batch_mixing_a_tracked_and_an_untracked_task_does_both_in_one_pass() {
    // One survivor names both: the tracked task keeps its edge as a SWHID and
    // the untracked one loses it, in one rewritten source.
    let (_dir, root) = repo_with(&[("kept.typ", "kept\n"), ("seed.txt", "seed\n")]);
    write_file(&root, "gone.typ", "gone\n");
    write_file(
        &root,
        "live.typ",
        survivor("depends-on(\"kept.typ\") + depends-on(\"gone.typ\")"),
    );
    let mut live = task("live", "live.typ", None);
    live.links = vec![edge("kept.typ"), edge("gone.typ")];
    let tasks = vec![
        task("kept", "kept.typ", Some("done")),
        task("gone", "gone.typ", Some("done")),
        live,
    ];

    let plan = removal(&tasks, &ids(&["kept", "gone"]), &root).unwrap();

    assert_eq!(plan.deletions.len(), 2);
    assert_eq!(plan.rewrites.len(), 1, "one write per survivor");
    let rewrite = &plan.rewrites[0];
    assert_eq!(rewrite.links, 2);
    assert!(rewrite.contents.contains("path=kept.typ"), "no tombstone");
    assert!(!rewrite.contents.contains("gone.typ"), "edge survived");
    assert!(!rewrite.contents.contains('+'), "dangling operator");
}

#[test]
fn a_task_nothing_references_deletes_with_no_git_at_all() {
    // No repository anywhere: the plain delete applies, with no mint and no
    // rewrite.
    let dir = tempdir_with_files(&[("gone.typ", "gone\n"), ("live.typ", "no links here\n")]);
    let tasks = vec![
        task("gone", "gone.typ", Some("done")),
        task("live", "live.typ", None),
    ];

    let plan = removal(&tasks, &ids(&["gone"]), dir.path()).unwrap();

    assert_eq!(plan.deletions.len(), 1);
    assert!(plan.rewrites.is_empty());
}

#[test]
fn plan_rewrites_related_and_custom_kind_edges() {
    // A survivor with three inbound edges to `gone` — `depends-on`, the
    // note-bearing `related` escape hatch, and a custom kind via `edge(...)` —
    // has every one retargeted, and the `edge` kind string is left untouched.
    let (_dir, plan) = plan_over_links(
        &[
            ("gone.typ", "gone\n"),
            (
                "live.typ",
                &survivor(
                    "depends-on(\"gone.typ\") + related(\"gone.typ\")[why] + edge(\"blocks\", \"gone.typ\")",
                ),
            ),
        ],
        "done",
        &["gone.typ", "gone.typ", "gone.typ"],
    );

    assert_eq!(plan.rewrites.len(), 1);
    let rewrite = &plan.rewrites[0];
    assert_tombstoned(rewrite, 3);
    // The note and the custom kind name survive the retarget verbatim.
    assert!(rewrite.contents.contains("[why]"));
    assert!(rewrite.contents.contains("edge(\"blocks\", "));
}

#[test]
fn plan_rewrites_a_custom_wrapper_edge() {
    let (_dir, plan) = plan_over(
        &[
            ("gone.typ", "gone\n"),
            ("live.typ", &survivor("my-helper(\"gone.typ\")[why]")),
        ],
        "done",
    );

    assert_eq!(plan.rewrites.len(), 1);
    assert_tombstoned(&plan.rewrites[0], 1);
    assert!(plan.rewrites[0].contents.contains("[why]"));
}

/// The source scan cannot see a computed edge. Evaluated `Task.links` brings
/// it into the plan, where the rewrite refuses it instead of deleting the task
/// and leaving a dangling edge behind.
#[test]
fn removal_refuses_a_computed_edge_from_evaluated_links() {
    let dir = tempdir_with_files(&[
        ("gone.typ", "gone\n"),
        ("live.typ", &survivor("custom(target)")),
    ]);
    let mut live = task("live", "live.typ", None);
    live.links = vec![edge("gone.typ")];
    let tasks = vec![task("gone", "gone.typ", Some("done")), live];

    let err = removal(&tasks, &ids(&["gone"]), dir.path()).unwrap_err();
    let text = crate::diag::plain(&err);
    assert_mentions(&text, &["computed link target", "gone.typ"]);
}

#[test]
fn apply_writes_and_deletes_without_committing() {
    let (_dir, root) = repo_with(&[("gone.typ", "gone\n"), ("live.typ", &depends_survivor())]);
    let tasks = gone_and_live("done");
    let plan = removal(&tasks, &ids(&["gone"]), &root).unwrap();
    apply(&plan).unwrap();

    assert!(!root.join("gone.typ").exists());
    let live = std::fs::read_to_string(root.join("live.typ")).unwrap();
    assert!(live.contains("swh:1:rev:"));
    // rm must not commit: the tree is left dirty for the user to review.
    assert!(!is_clean(&root).unwrap());
}

#[test]
fn empty_plan_when_nothing_eligible() {
    let (_dir, root) = repo_with(&[("live.typ", &depends_survivor())]);
    let tasks = vec![task("live", "live.typ", Some("wip"))];
    let plan = removal(&tasks, &HashSet::new(), &root).unwrap();
    assert_eq!(plan, Plan::default());
}

#[test]
fn explicit_id_retires_non_terminal_task() {
    // A non-terminal task named in the eligible set is still retired — `rm`
    // bypasses the terminal gate when a target is given.
    let (_dir, plan) = plan_over(
        &[("gone.typ", "gone\n"), ("live.typ", &depends_survivor())],
        "wip",
    );
    assert_deletes_gone(&plan);
}

// --- unreferenced removal: no git at all ---

#[test]
fn inbound_references_finds_survivor_edges() {
    // The parse-plane scan sees the `links:` helper edges, not just `link()`.
    let dir = tempdir_with_files(&[("live.typ", &depends_survivor())]);
    let root = dir.path();
    let tasks = gone_and_live("done");

    let referenced = inbound_references(&tasks, &ids(&["gone"]), root).unwrap();

    assert_eq!(referenced, ids(&["gone"]));
}

#[test]
fn inbound_references_empty_when_nothing_points_at_eligible() {
    let dir = tempdir_with_files(&[("live.typ", "no links here\n")]);
    let root = dir.path();
    let tasks = gone_and_live("done");

    let referenced = inbound_references(&tasks, &ids(&["gone"]), root).unwrap();

    assert!(referenced.is_empty());
}

// The behaviour of `is_clean` (dirty tracked file, untracked file) is owned and
// tested by `typst-cleanup`; the CLI's reliance on it is covered by
// `apply_writes_and_deletes_without_committing` asserting the post-apply tree is
// left dirty.

#[test]
fn toplevel_finds_work_tree_from_subdir() {
    let (_dir, root) = repo_with(&[("a.typ", "a\n")]);
    let sub = root.join("nested");
    std::fs::create_dir_all(&sub).unwrap();
    assert_eq!(
        mindtape::canonical(&git::toplevel(&sub).unwrap()).unwrap(),
        // `repo_with` resolves its root with std, which keeps `\\?\` on Windows.
        mindtape::canonical(&root).unwrap()
    );
}

#[test]
fn an_unrelated_dirty_file_does_not_stop_the_mint() {
    // Only the removed task's own bytes decide mint-or-strip. A dirty file
    // elsewhere in the tree is not the task's business, so the edge still
    // repoints onto a SWHID.
    let (_dir, root) = repo_with(&[
        ("gone.typ", "gone\n"),
        ("live.typ", &depends_survivor()),
        ("notes.txt", "draft\n"),
    ]);
    write_file(&root, "notes.txt", "changed draft\n");

    let plan = removal(&gone_and_live("done"), &ids(&["gone"]), &root).unwrap();

    assert_tombstoned(&plan.rewrites[0], 1);
}

#[test]
fn a_no_answer_aborts_and_a_yes_goes_on() {
    assert!(super::ensure_confirmed(true).is_ok());
    assert_eq!(
        crate::diag::plain(&super::ensure_confirmed(false).unwrap_err()),
        "error: aborted by user\n"
    );
}

#[test]
fn rm_without_a_terminal_refuses_and_names_yes() {
    assert!(super::ensure_can_ask(true).is_ok());
    assert_eq!(
        crate::diag::plain(&super::ensure_can_ask(false).unwrap_err()),
        "error: can't ask for confirmation without a terminal\n\
         hint: pass --yes to remove without asking\n"
    );
}

#[test]
fn the_delete_prompt_lists_the_files_and_the_links_it_rewrites() {
    let plan = Plan {
        deletions: vec![typst_cleanup::Deletion {
            abs: PathBuf::from("/r/gone.typ"),
            rel: PathBuf::from("gone.typ"),
        }],
        rewrites: vec![Rewrite {
            rel: PathBuf::from("live.typ"),
            links: 1,
            contents: String::new(),
            abs: PathBuf::from("/r/live.typ"),
        }],
    };
    assert_eq!(
        super::report::prompt_lines(&plan),
        [
            "rm will delete 1 task and rewrite links in 1 file:",
            "  - gone.typ"
        ]
    );
}

#[test]
fn rewrite_link_count_sums_all_rewrites() {
    // Catches survivors: `-> usize` replaced with `0` or `1`.
    let plan = Plan {
        rewrites: vec![
            Rewrite {
                rel: PathBuf::from("a.typ"),
                links: 3,
                contents: String::new(),
                abs: PathBuf::from("/a.typ"),
            },
            Rewrite {
                rel: PathBuf::from("b.typ"),
                links: 5,
                contents: String::new(),
                abs: PathBuf::from("/b.typ"),
            },
        ],
        deletions: vec![],
    };
    assert_eq!(rewrite_link_count(&plan), 8);
}

#[path = "ask_tests.rs"]
mod ask_tests;

#[path = "cli_tests.rs"]
mod cli_tests;

#[path = "referrers_tests.rs"]
mod referrers_tests;
