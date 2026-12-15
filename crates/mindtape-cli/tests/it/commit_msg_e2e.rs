//! End-to-end tests for `mt check --commit-msg <file>`
//! (`truth/tasks/2026-09/check-commit-messages-against-commit-rules.typ`): the
//! `[[commits.rules]]` a `commit-msg` hook runs over the message the user is
//! writing and the index it is about to commit.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::support;

use mindtape::test_support::write_file;

use support::{
    check_commit_msg, check_commit_msg_with, commit_repo, git, git_commit_all, native,
    project_with_tasks, scaffold_project,
};

/// The rule the task carries as its worked example: every commit carrying work
/// references the task it works on.
const WORK_NAMES_A_TASK: &str = "[commits]\ntrailer = \"Refs\"\n\n\
     [[commits.rules]]\n\
     name = \"name-task-in-refs-trailer\"\n\
     scope = \"commit\"\n\
     when = 'not tasks-only'\n\
     assert = 'refs.len() > 0'\n\
     message = \"name the task this commit works on\"\n\
     severity = \"error\"\n";

/// Stage one new file at `rel`.
fn stage(dir: &Path, rel: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "work\n").unwrap();
    git(dir, &["add", rel]);
}

#[test]
fn a_work_commit_naming_its_task_by_stem_passes() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    stage(dir.path(), "src/lib.rs");
    let (ok, text) = check_commit_msg(dir.path(), "feat: parse\n\nRefs: parser\n");
    assert!(ok, "a stem naming a live task must pass: {text}");
}

#[test]
fn a_work_commit_with_no_trailer_breaks_the_rule() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    stage(dir.path(), "src/lib.rs");
    let text = support::commit_msg_refusal(dir.path(), "feat: parse\n\nNo trailer here.\n");
    assert!(
        text.contains("commits.rules.name-task-in-refs-trailer"),
        "the breach names its rule: {text}"
    );
    assert!(
        text.contains("name the task this commit works on"),
        "the breach carries the rule's message: {text}"
    );
}

#[test]
fn a_path_shaped_trailer_is_refused_naming_the_stem() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    stage(dir.path(), "src/lib.rs");
    let text = support::commit_msg_refusal(dir.path(), "feat: parse\n\nRefs: tasks/parser.typ\n");
    assert!(
        text.contains("Refs: parser"),
        "the refusal names the stem to write: {text}"
    );
}

#[test]
fn a_trailer_naming_no_task_is_refused() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    stage(dir.path(), "src/lib.rs");
    let text = support::commit_msg_refusal(dir.path(), "feat: parse\n\nRefs: parsr\n");
    assert!(
        text.contains("parsr") && text.contains("names no task"),
        "the refusal names the value: {text}"
    );
}

#[test]
fn a_bad_trailer_is_refused_even_with_no_rule_declared() {
    let dir = commit_repo("");
    stage(dir.path(), "src/lib.rs");
    support::commit_msg_refusal(dir.path(), "feat: parse\n\nRefs: parsr\n");
}

#[test]
fn a_when_that_does_not_match_passes() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    stage(dir.path(), "tasks/lexer.typ");
    let (ok, text) = check_commit_msg(dir.path(), "task: file the lexer\n");
    assert!(
        ok,
        "a tasks-only commit is outside the rule's `when`: {text}"
    );
}

#[test]
fn a_rule_reads_the_subject_and_the_staged_files() {
    let rules = "[[commits.rules]]\n\
         name = \"docs-subject\"\n\
         when = 'files.any(f => f.contains(regex(\"^docs/\")))'\n\
         assert = 'subject.contains(regex(\"^docs\"))'\n\
         severity = \"error\"\n";
    let dir = commit_repo(rules);
    stage(dir.path(), "docs/guide.md");
    support::commit_msg_refusal(dir.path(), "feat: guide\n");
    let (ok, text) = check_commit_msg(dir.path(), "docs: guide\n");
    assert!(ok, "a docs subject satisfies it: {text}");
}

#[test]
fn a_rule_counts_the_staged_files_a_glob_list_admits() {
    let rules = "[[commits.rules]]\n\
         name = \"one-source-file\"\n\
         assert = 'count_paths(files, \"!docs/**\") <= 1'\n\
         severity = \"error\"\n";
    let dir = commit_repo(rules);
    stage(dir.path(), "src/a.rs");
    stage(dir.path(), "docs/guide.md");
    let (ok, text) = check_commit_msg(dir.path(), "feat: a\n");
    assert!(ok, "one source file and a doc pass: {text}");
    stage(dir.path(), "src/b.rs");
    support::commit_msg_refusal(dir.path(), "feat: a\n");
}

#[test]
fn a_rename_counts_as_one_file_in_count() {
    let rules = "[dicts.source]\n\
         case = \"exact\"\n\
         values = [\"src/**\"]\n\n\
         [[commits.rules]]\n\
         name = \"one-source-file\"\n\
         assert = 'count_paths(files, \"@source\") <= 1'\n\
         severity = \"error\"\n";
    let dir = commit_repo(rules);
    stage(dir.path(), "src/old.rs");
    git(
        dir.path(),
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "seed"],
    );
    git(dir.path(), &["mv", "src/old.rs", "src/new.rs"]);
    let (ok, text) = check_commit_msg(dir.path(), "refactor: rename\n");
    assert!(ok, "a pure rename is one file: {text}");
    stage(dir.path(), "src/extra.rs");
    support::commit_msg_refusal(dir.path(), "refactor: rename\n");
}

#[test]
fn a_task_field_in_a_commit_rule_is_refused_at_load() {
    let rules = "[[commits.rules]]\n\
         name = \"bad\"\n\
         assert = 'status.name == \"wip\"'\n";
    let dir = commit_repo(rules);
    let text = support::commit_msg_refusal(dir.path(), "feat: x\n");
    assert!(text.contains("commits.rules[0].assert"), "got: {text}");
}

#[test]
fn outside_a_git_repository_the_check_fails_naming_why() {
    let dir = project_with_tasks(&[("parser.typ", "Write the parser")]);
    let text = support::commit_msg_refusal(dir.path(), "feat: parse\n\nRefs: parser\n");
    assert!(text.contains("not a git repository"), "got: {text}");
}

/// A repository stopped in a `--no-ff` merge of `side`, with the
/// `name-task-in-refs-trailer` rule in force and a product file on each branch.
fn merge_in_progress() -> tempfile::TempDir {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    let path = dir.path();
    git(path, &["checkout", "-q", "-b", "side"]);
    stage(path, "src/side.rs");
    git(
        path,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "feat: side\n\nRefs: parser",
        ],
    );
    git(path, &["checkout", "-q", "-"]);
    stage(path, "src/main.rs");
    git(
        path,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "feat: main\n\nRefs: parser",
        ],
    );
    git(
        path,
        &[
            "-c",
            "commit.gpgsign=false",
            "merge",
            "-q",
            "--no-ff",
            "--no-commit",
            "side",
        ],
    );
    dir
}

/// The message git wrote for the merge `dir` is in.
fn merge_message(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".git/MERGE_MSG")).unwrap()
}

#[test]
fn a_merge_commit_is_skipped_by_default() {
    let dir = merge_in_progress();
    let (ok, text) = check_commit_msg(dir.path(), &merge_message(dir.path()));
    assert!(ok, "a merge joins commits checked on their own: {text}");
    assert!(
        text.contains("ok: merge commit, commit rules skipped"),
        "{text}"
    );
}

#[test]
fn check_merges_checks_a_merge_message() {
    let dir = merge_in_progress();
    let (ok, text) =
        check_commit_msg_with(dir.path(), &merge_message(dir.path()), &["--check-merges"]);
    assert!(!ok, "the opt-in must judge the merge: {text}");
    assert!(
        text.contains("commits.rules.name-task-in-refs-trailer"),
        "{text}"
    );
}

/// A commit repo whose config extends the built-in `mindtape:tasks` pack.
fn pack_repo() -> tempfile::TempDir {
    let dir = commit_repo("");
    let config = dir.path().join(".mindtape/config.toml");
    let base = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("extends = [\"mindtape:tasks\"]\n{base}")).unwrap();
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "extend the pack"]);
    dir
}

#[test]
fn the_pack_passes_a_fixup_subject_without_trailers() {
    let dir = pack_repo();
    stage(dir.path(), "src/lib.rs");
    for prefix in ["fixup!", "squash!", "amend!"] {
        let message = format!("{prefix} feat(cli): list dictionaries\n");
        let (ok, text) = check_commit_msg(dir.path(), &message);
        assert!(ok, "a `{prefix}` commit needs no `Refs:`: {text}");
    }
}

#[test]
fn the_pack_still_refuses_a_plain_commit_without_refs() {
    let dir = pack_repo();
    stage(dir.path(), "src/lib.rs");
    let text = support::commit_msg_refusal(dir.path(), "feat: fixup! is not a prefix here\n");
    assert!(text.contains("name-task-in-refs-trailer"), "{text}");
}

/// A trailer whose values may reference a task or an external ref, with a rule
/// that needs at least one of either.
const EXTERNAL_REFS: &str = "[commits]\ntrailer = \"Refs\"\n\
     external-refs = [\"^r#[0-9]+$\"]\n\n\
     [[commits.rules]]\n\
     name = \"name-task-in-refs-trailer\"\n\
     scope = \"commit\"\n\
     when = 'not tasks-only'\n\
     assert = 'refs.len() > 0'\n\
     message = \"name the task this commit works on\"\n\
     severity = \"error\"\n";

#[test]
fn a_trailer_names_a_task_an_external_ref_or_both() {
    let dir = commit_repo(EXTERNAL_REFS);
    stage(dir.path(), "src/lib.rs");
    for message in [
        "feat: parse\n\nRefs: parser\n",
        "feat: parse\n\nRefs: r#45782\n",
        "feat: parse\n\nRefs: parser r#45782\n",
        "feat: parse\n\nRefs: parser, r#45782\n",
        "feat: parse\n\nRefs: parser\nRefs: r#45782\n",
    ] {
        let (ok, text) = check_commit_msg(dir.path(), message);
        assert!(ok, "{message:?} must pass: {text}");
    }
    let text = support::commit_msg_refusal(dir.path(), "feat: parse\n\nRefs: parsr\n");
    assert!(
        text.contains("parsr") && text.contains("names no task"),
        "a value matching no external pattern is still refused: {text}"
    );
}

/// A commit rule with no task-scope rule: the hook still reads the state the
/// commit carries.
const NO_TASK_RULES: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
     [commits]\ntrailer = \"Refs\"\n\n\
     [[commits.rules]]\n\
     name = \"name-task-in-refs-trailer\"\n\
     scope = \"commit\"\n\
     when = 'not tasks-only'\n\
     assert = 'refs.len() > 0'\n\
     message = \"name the task this commit works on\"\n\
     severity = \"error\"\n";

/// A real task source titled `title`.
fn task(title: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #show: task.with(title: \"{title}\", status: wip(2026, 6, 1))\n"
    )
}

/// Without a task-scope rule the hook would skip the states and build the
/// record from the working tree. The index's task and config must win instead.
#[test]
fn a_commit_with_no_task_rule_reads_the_staged_tasks_and_config() {
    let dir = scaffold_project(NO_TASK_RULES);
    write_file(dir.path(), "tasks/parser.typ", task("Write the parser"));
    git_commit_all(dir.path());
    let working = std::fs::read_to_string(dir.path().join(".mindtape/config.toml")).unwrap();

    // The index admits an external ref and holds a task the working tree lacks.
    let staged = working.replace(
        "trailer = \"Refs\"\n",
        "trailer = \"Refs\"\nexternal-refs = [\"^EXT-[0-9]+$\"]\n",
    );
    write_file(dir.path(), ".mindtape/config.toml", &staged);
    write_file(dir.path(), "tasks/fresh.typ", task("Fresh"));
    stage(dir.path(), "src/lib.rs");
    git(dir.path(), &["add", "-A"]);
    write_file(dir.path(), ".mindtape/config.toml", &working);
    std::fs::remove_file(dir.path().join("tasks/fresh.typ")).unwrap();

    let (ok, text) = check_commit_msg(dir.path(), "feat: x\n\nRefs: parser fresh EXT-7\n");
    assert!(
        ok,
        "the index's task and config must classify the commit: {text}"
    );
}

/// A staged config that cannot load keeps its error and the working config
/// still classifies the commit, as before.
#[test]
fn a_broken_staged_config_falls_back_to_the_working_config_and_warns() {
    let dir = commit_repo(WORK_NAMES_A_TASK);
    let working = std::fs::read_to_string(dir.path().join(".mindtape/config.toml")).unwrap();
    write_file(dir.path(), ".mindtape/config.toml", "[typst");
    git(dir.path(), &["add", ".mindtape/config.toml"]);
    write_file(dir.path(), ".mindtape/config.toml", &working);
    stage(dir.path(), "src/lib.rs");

    let (ok, text) = check_commit_msg(dir.path(), "feat: parse\n\nRefs: parser\n");
    assert!(ok, "the working config still classifies the commit: {text}");
    let config = native(".mindtape/config.toml");
    assert!(
        text.contains(&format!("{config} as staged:")),
        "the broken state config is reported: {text}"
    );
    assert!(
        text.contains("the working tree's config is used for this state"),
        "the warning names the fallback: {text}"
    );
}
