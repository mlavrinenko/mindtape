#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
//! `ask_with`: which lines the prompt shows, and what each answer does.

use std::cell::RefCell;

use super::super::ask_with;
use super::{ids, task};
use mindtape::test_support::tempdir_with_files;
use typst_cleanup::Plan;

/// A plan for one task, on disk under a temp root.
fn removal() -> (tempfile::TempDir, Plan) {
    let dir = tempdir_with_files(&[("gone.typ", "gone\n")]);
    let tasks = vec![task("gone", "gone.typ", Some("done"))];
    let plan = super::removal(&tasks, &ids(&["gone"]), dir.path()).unwrap();
    (dir, plan)
}

/// Run `ask_with` on a terminal, answering `answer`. Returns the result and the
/// lines the prompt showed.
fn ask(plan: &Plan, answer: bool) -> (crate::diag::Result<()>, Vec<String>) {
    let shown = RefCell::new(Vec::new());
    let result = ask_with(plan, true, |lines| {
        shown.borrow_mut().extend_from_slice(lines);
        Ok(answer)
    });
    (result, shown.into_inner())
}

#[test]
fn the_plan_shows_the_delete_prompt_and_a_yes_goes_on() {
    let (_dir, plan) = removal();
    let (result, shown) = ask(&plan, true);
    assert!(result.is_ok());
    assert_eq!(
        shown,
        ["rm will delete 1 task:", "  - gone.typ"].map(str::to_owned)
    );
}

#[test]
fn a_no_aborts_the_run() {
    let (_dir, plan) = removal();
    let (result, _) = ask(&plan, false);
    assert_eq!(
        crate::diag::plain(&result.unwrap_err()),
        "error: aborted by user\n"
    );
}

#[test]
fn without_a_terminal_nothing_is_asked() {
    let (_dir, plan) = removal();
    let asked = RefCell::new(false);
    let result = ask_with(&plan, false, |_| {
        *asked.borrow_mut() = true;
        Ok(true)
    });
    assert!(result.is_err());
    assert!(!asked.into_inner());
}
