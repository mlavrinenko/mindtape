//! The plan's report and confirm helpers: the deletions, the rewrites, and the
//! commit hint every applied report ends with. They live here, split out of
//! `cmd/rm/mod.rs` to stay under the file-size gate.

use std::path::Path;

use mindtape::count;
use typst_cleanup::Plan;

use crate::git;

/// The lines of the delete prompt: how many tasks go and how many files'
/// links change, then each deleted file.
pub(super) fn prompt_lines(plan: &Plan) -> Vec<String> {
    let rewrites = if plan.rewrites.is_empty() {
        String::new()
    } else {
        format!(
            " and rewrite links in {}",
            count(plan.rewrites.len(), "file")
        )
    };
    let mut lines = vec![format!(
        "rm will delete {}{rewrites}:",
        count(plan.deletions.len(), "task")
    )];
    lines.extend(
        plan.deletions
            .iter()
            .map(|deletion| format!("  - {}", mindtape::display_path(&deletion.rel))),
    );
    lines
}

/// List each deletion in `plan` as an indented bullet on stdout.
fn print_deletions(plan: &Plan) {
    for deletion in &plan.deletions {
        println!("  - {}", mindtape::display_path(&deletion.rel));
    }
}

/// Total inbound links rewritten across `plan`'s rewrites.
pub(super) fn rewrite_link_count(plan: &Plan) -> usize {
    plan.rewrites.iter().map(|r| r.links).sum()
}

/// Print what the plan would do (used by `--dry-run`).
pub(super) fn report_plan(plan: &Plan) {
    println!("would delete {}:", count(plan.deletions.len(), "task"));
    print_deletions(plan);
    if !plan.rewrites.is_empty() {
        println!(
            "would rewrite {} in {}:",
            count(rewrite_link_count(plan), "link"),
            count(plan.rewrites.len(), "file")
        );
        for rewrite in &plan.rewrites {
            println!("  - {}", mindtape::display_path(&rewrite.rel));
        }
    }
}

/// Print what the plan just did, and remind the user to review and commit. The
/// hint appears only when `root` sits inside a git repository. Otherwise the
/// run has nothing to commit and no tool to name.
pub(super) fn report_applied(plan: &Plan, root: &Path) {
    println!("deleted {}:", count(plan.deletions.len(), "task"));
    print_deletions(plan);
    if !plan.rewrites.is_empty() {
        println!(
            "rewrote {} in {}",
            count(rewrite_link_count(plan), "link"),
            count(plan.rewrites.len(), "file")
        );
    }
    print_commit_hint(root);
}

/// Print the post-apply commit hint, but only when `root` sits inside a git
/// work tree. `mt rm` and `mt mv` both end their success report here, so a run
/// outside a repository never points the user at a tool they deliberately do
/// not have. Reuses [`git::toplevel`], the same discovery the mint already
/// runs, instead of a second probe.
pub(crate) fn print_commit_hint(root: &Path) {
    if git::toplevel(root).is_ok() {
        println!("review the changes and commit when satisfied");
    }
}
