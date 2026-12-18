//! Shared fixtures for CLI command tests.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use mindtape::test_support::tempdir;
use mindtape::{Config, load_project, parse_config};
use tempfile::TempDir;

use crate::cmd::link::edit::EdgeSpec;
use crate::util::Project;

/// [`make_project_in`] a fresh tempdir, which the caller keeps alive.
pub fn make_project(files: &[(&str, &str)], config: Config) -> (TempDir, Project) {
    let dir = tempdir();
    let project = make_project_in(dir.path(), files, config);
    (dir, project)
}

/// Create a project rooted at `dir` with `files` (`name`, `body`) written under
/// `tasks/`, then load it with `config`.
pub fn make_project_in(dir: &Path, files: &[(&str, &str)], config: Config) -> Project {
    std::fs::create_dir_all(dir.join(".mindtape")).unwrap();
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    for (name, body) in files {
        std::fs::write(dir.join("tasks").join(name), body).unwrap();
    }
    let outcome = load_project(dir, &config);
    Project {
        root: dir.to_path_buf(),
        config,
        outcome,
        hyperlinks: false,
    }
}

/// A config declaring the collectors a derived column reads: `score` a
/// number, `reviewed` a date, `changes` a list of paths. Each `when` is
/// `false`, which keeps the loader from computing anything. A test supplies the
/// values it wants on `task.derived`.
pub fn derived_config() -> Config {
    parse_config(
        "[[tasks.collectors]]\nname = \"score\"\nwhen = \"false\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = \"number\"\n\
         [[tasks.collectors]]\nname = \"reviewed\"\nwhen = \"false\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = \"date\"\n\
         [[tasks.collectors]]\nname = \"changes\"\nwhen = \"false\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = { type = \"array\", items = \"path\" }\n",
    )
    .unwrap()
}

/// [`make_project_with_lib_in`] a fresh tempdir, which the caller keeps alive.
pub fn make_project_with_lib(
    prelude: &str,
    files: &[(&str, &str)],
    config_text: &str,
) -> (TempDir, Project) {
    let dir = tempdir();
    let project = make_project_with_lib_in(dir.path(), prelude, files, config_text);
    (dir, project)
}

/// [`make_project_in`], but first writes an in-tree `@local/mindtape` package
/// override (`prelude`) and a `.mindtape/config.toml` from `config_text`, then
/// parses `config_text` to load `files`. Shared by command tests (`flip`,
/// `recur`, ...) that need a real Typst package resolvable on disk, as when a
/// test exercises a command that revalidates by reloading config from disk.
pub fn make_project_with_lib_in(
    dir: &Path,
    prelude: &str,
    files: &[(&str, &str)],
    config_text: &str,
) -> Project {
    mindtape::test_support::write_lib_package(dir, prelude);
    std::fs::create_dir_all(dir.join(".mindtape")).unwrap();
    let config_text = with_lib_entry(config_text);
    std::fs::write(dir.join(".mindtape/config.toml"), &config_text).unwrap();
    let config = parse_config(&config_text).unwrap();
    make_project_in(dir, files, config)
}

/// Load the project already at `dir` again under `config_text`, without
/// rewriting its task files: what a second command run sees after a first one
/// rewrote them. Pairs with [`make_project_with_lib_in`].
pub fn reload_with_lib(dir: &Path, config_text: &str) -> Project {
    let config = parse_config(&with_lib_entry(config_text)).unwrap();
    make_project_in(dir, &[], config)
}

/// `config_text` with the entry that resolves `@local/mindtape` from the
/// `lib/` that [`make_project_with_lib_in`] writes.
fn with_lib_entry(config_text: &str) -> String {
    format!("{config_text}{}", mindtape::test_support::LIB_ENTRY)
}

/// `text` with each of `paths` in it, written with `/`, in the separator that
/// `mt` shows people. An expected message references them.
pub fn native_in(text: &str, paths: &[&str]) -> String {
    paths.iter().fold(text.to_owned(), |text, path| {
        text.replace(path, &mindtape::display_path(path))
    })
}

/// Assert `text` holds `needle` exactly `expected` times.
pub fn assert_count(text: &str, needle: &str, expected: usize) {
    assert_eq!(text.matches(needle).count(), expected, "{text}");
}

/// One `links:` edge spec of `kind` to `target` with optional `note`.
pub fn edge_spec(kind: &str, target: &str, note: Option<&str>) -> EdgeSpec {
    EdgeSpec {
        kind: kind.to_owned(),
        target: target.to_owned(),
        note: note.map(ToOwned::to_owned),
    }
}

/// Assert on what a child process printed: `check` reads its stdout, and
/// `parent` runs the command in the parent process. `sentinel` names the
/// environment variable that marks the child.
pub fn with_child_stdout(sentinel: &str, parent: impl FnOnce(), check: impl FnOnce(&str)) {
    with_child(
        sentinel,
        parent,
        check,
        mindtape::test_support::rerun_isolated_stdout,
    );
}

/// The stderr half of [`with_child_stdout`].
pub fn with_child_stderr(sentinel: &str, parent: impl FnOnce(), check: impl FnOnce(&str)) {
    with_child(
        sentinel,
        parent,
        check,
        mindtape::test_support::rerun_isolated_stderr,
    );
}

/// [`with_child_stdout`] over the stream `rerun` reads.
fn with_child(
    sentinel: &str,
    parent: impl FnOnce(),
    check: impl FnOnce(&str),
    rerun: fn(&str) -> Option<String>,
) {
    if let Some(text) = rerun(sentinel) {
        check(&text);
        return;
    }
    parent();
}

/// A task source in the `#metadata` form: title `Task X`, status `wip`,
/// priority 8, and no body. It lets a fixture skip the Typst package.
pub const METADATA_TASK: &str = "#metadata((\n  marker: \"mindtape.task\",\n  fields: (\n    title: \"Task X\",\n    status: (name: \"wip\", date: datetime(year: 2026, month: 6, day: 1), note: none),\n    priority: 8,\n  ),\n  extras: (:),\n))\n";

/// [`METADATA_TASK`] with `body` after the marker.
pub fn metadata_task_with(body: &str) -> String {
    format!("{METADATA_TASK}{body}")
}

/// A task file in the `#metadata` form, which lets a fixture skip the Typst
/// package.
pub fn hook_task_src(title: &str, status: &str) -> String {
    format!(
        "#metadata((\n  marker: \"mindtape.task\",\n  fields: (\n    \
         title: \"{title}\",\n    \
         status: (name: \"{status}\", date: datetime(year: 2026, month: 6, day: 1), note: none),\n  \
         ),\n  extras: (:),\n))\n"
    )
}

/// Two tasks, `alpha` (wip) and `beta` (proposed), under `config_text`, for the
/// `[[on.flip]]` and `[[on.rm]]` runners' tests.
pub fn hook_project(dir: &Path, config_text: &str) -> Project {
    let config = parse_config(config_text).unwrap();
    let alpha = hook_task_src("Alpha", "wip");
    let beta = hook_task_src("Beta", "proposed");
    make_project_in(dir, &[("alpha.typ", &alpha), ("beta.typ", &beta)], config)
}
