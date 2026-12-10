//! Unit tests for the positive branches of the post-write revalidation. Each
//! one reloads a problem the landed batch owns.
//!
//! The batch's happy paths live in `cmd/flip/tests.rs` and `cmd/link/tests.rs`.
//! This file holds the two decisions `revalidate` can only make against a
//! project built for each. One is a landed file that failed to reload, and the
//! other is a landed task that violates a fatal rule. The tests build both
//! directly because `run_with` reaches neither. The pre-write check refuses
//! each before the file lands (`crate::pre_write`), leaving this net as the
//! backstop for a reload that disagrees with it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::HashSet;
use std::path::PathBuf;

use super::{Landed, LandedTask, revalidate};
use crate::test_util::make_project_with_lib;
use crate::util::Project;

use mindtape::test_support::PRELUDE;

const LEGEND: &str = "[[tasks.status]]\nvalue = \"wip\"\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\n";

/// A graph where `wip` → `done` only, with `blocked` declared but unreachable,
/// so a task authored `blocked` reloads with a fatal violation.
const UNREACHABLE_LEGEND: &str = "[[tasks.status]]\nvalue = \"wip\"\nto = [\"done\"]\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
     [[tasks.status]]\nvalue = \"blocked\"\n";

const BLOCKED: &str = mindtape::typst_task!(
    "(\n  title: \"Blocked\",\n  status: blocked(2026, 6, 1),\n)\n\n== Summary\n\nBody.\n"
);

/// A file that fails to evaluate. The reload reports it as a load error.
const BROKEN: &str = mindtape::typst_import!("#panic(\"broken\")\n");

fn project(files: &[(&str, &str)], config: &str) -> (tempfile::TempDir, Project) {
    make_project_with_lib(PRELUDE, files, config)
}

/// A batch that landed `ids` at `files`. Built directly rather than through
/// [`Landed::record`], which needs a loaded `Task`: a file that failed to
/// reload yields none.
fn landed(ids: &[&str], files: &[&str]) -> Landed {
    Landed {
        tasks: ids
            .iter()
            .zip(files)
            .map(|(id, file)| LandedTask {
                id: (*id).to_owned(),
                file: PathBuf::from(file),
                matched: Vec::new(),
            })
            .collect(),
        ids: ids
            .iter()
            .map(|id| (*id).to_owned())
            .collect::<HashSet<_>>(),
        files: files.iter().map(PathBuf::from).collect(),
    }
}

/// The problems `revalidate` reports for a batch that landed `ids` at
/// `landed_files`, in a project holding `files` under `config`.
fn revalidated(
    files: &[(&str, &str)],
    config: &str,
    ids: &[&str],
    landed_files: &[&str],
) -> Vec<crate::diag::Diag> {
    let (_dir, project) = project(files, config);
    let mut problems = Vec::new();
    revalidate(&project, &landed(ids, landed_files), &mut problems);
    problems
}

#[test]
fn a_landed_file_that_fails_to_reload_is_reported() {
    let problems = revalidated(
        &[("broken.typ", BROKEN)],
        LEGEND,
        &["broken"],
        &["tasks/broken.typ"],
    );

    assert_eq!(problems.len(), 1, "{problems:?}");
    let text = crate::diag::plain(&problems[0]);
    let place = format!("error: {}", mindtape::display_path("tasks/broken.typ"));
    assert!(text.starts_with(&place), "{text}");
    assert!(
        text.contains("note: it was written, and no longer loads"),
        "{text}"
    );
}

#[test]
fn a_landed_task_with_a_fatal_violation_is_reported() {
    let problems = revalidated(
        &[("blocked.typ", BLOCKED)],
        UNREACHABLE_LEGEND,
        &["blocked"],
        &[],
    );

    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        crate::diag::plain(&problems[0]).contains("blocked"),
        "{problems:?}"
    );
}

/// A `dir` action moves a landed file, and the revalidation has to look for it
/// where the move left it. `relocate` is what carries that across: the task's
/// path and the file set both follow, and the identity stays the stem.
#[test]
fn relocate_moves_a_landed_task_and_its_file() {
    let (_dir, project) = project(&[("broken.typ", BROKEN)], LEGEND);
    let mut problems = Vec::new();
    revalidate(
        &project,
        &landed(&["broken"], &["tasks/broken.typ"]),
        &mut problems,
    );
    assert_eq!(
        problems.len(),
        1,
        "the old path is the batch's: {problems:?}"
    );

    let mut batch = landed(&["broken"], &["tasks/broken.typ"]);
    batch.relocate(
        std::path::Path::new("tasks/broken.typ"),
        std::path::Path::new("tasks/.archive/broken.typ"),
    );
    assert_eq!(
        batch.tasks()[0].file,
        PathBuf::from("tasks/.archive/broken.typ")
    );
    assert_eq!(batch.tasks()[0].id, "broken");

    let mut problems = Vec::new();
    revalidate(&project, &batch, &mut problems);
    assert!(
        problems.is_empty(),
        "the move took the file out of the batch's set: {problems:?}"
    );
}

/// Whether the batch recorded anything decides whether the caller pays for the
/// reload at all: an empty batch is empty, and any recorded task makes it not.
#[test]
fn a_batch_that_recorded_nothing_is_empty() {
    assert!(Landed::default().is_empty());
    assert!(!landed(&["one"], &["tasks/one.typ"]).is_empty());
}
