//! Throwaway projects the e2e tests start from: a scaffolded config, task
//! files, templates and git repositories, re-exported by [`super`].
#![allow(clippy::unwrap_used, clippy::disallowed_methods, dead_code)]

use super::{PRELUDE, run_ok};
use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;
use std::path::{Path, PathBuf};

/// A template whose slots span both sides of the escaping decision. A `string`
/// title and an `int` `x-weight` render as literals and must stay verbatim,
/// while the `text` slots land in markup and need escaping. `why` sits inside a
/// link note, the one markup position the harvest reads back as a value. A test
/// can then assert what a filled `text` slot actually means rather than only
/// how it looks.
const SLOT_TEMPLATE: &str = mindtape::typst_task!(
    r#"(
  title: slot("title", prompt: "Task title", example: "Fix the login redirect"),
  x-weight: slot("weight", kind: "int", default: 5),
  links: edge("related", "anchor.typ")[#slot("why", kind: "text", example: "same session store")],
)

== Summary

#slot("summary", kind: "text", default: "- TODO")
"#
);

/// A throwaway project scaffolded with `source` as its default template
/// (`.mindtape/templates/task.typ`). It is the shared prologue
/// [`project_with_slot_template`] and [`project_with_raw_slot_template`] both
/// build on before adding their own fixtures. Every test about a template's
/// *shape* (a single-line `task.with(…)`, a template that cannot evaluate)
/// reaches for it directly.
pub fn project_with_template(source: &str) -> tempfile::TempDir {
    project_with_template_and_config("[tasks]\nroots = [\"tasks\"]\n", source)
}

/// [`project_with_template`], but with `config` written to
/// `.mindtape/config.toml` alongside the explicit template default, for a test
/// whose template must clear a rule the config declares (`[[tasks.body.headers.rules]]`,
/// `[[tasks.body.content.rules]]`).
pub fn project_with_template_and_config(config: &str, source: &str) -> tempfile::TempDir {
    let dir = tempdir();
    install_lib(dir.path());
    write_file(
        dir.path(),
        ".mindtape/config.toml",
        format!("{config}\n[templates]\ndefault = \"task\"\n"),
    );
    write_template(dir.path(), "task", source);
    dir
}

/// Write a project template without changing its configured default.
pub fn write_template(dir: &Path, name: &str, source: &str) {
    write_file(dir, format!(".mindtape/templates/{name}.typ"), source);
}

/// A throwaway project whose default template is [`SLOT_TEMPLATE`], with the
/// `anchor` task the template's `related` edge points at already filed.
pub fn project_with_slot_template() -> tempfile::TempDir {
    let dir = project_with_template_and_config(
        "[tasks]\nroots = [\"tasks\"]\n\n[tasks.fields.x-weight]\ntype = \"integer\"\n",
        SLOT_TEMPLATE,
    );
    write_file(
        dir.path(),
        "tasks/anchor.typ",
        mindtape::typst_task!("(title: \"anchor\", status: proposed(2026, 7, 22))\n"),
    );
    dir
}

/// A template with one `raw`-kind slot, the unescaped counterpart to
/// [`SLOT_TEMPLATE`]'s `text` slots. It proves the escaping decision is a
/// per-slot choice the template author makes, not a per-command one.
const TYPST_SLOT_TEMPLATE: &str = mindtape::typst_task!(
    r#"(
  title: slot("title", prompt: "Task title", example: "Fix the login redirect"),
)

== Summary

#slot("summary", kind: "raw", default: "- `TODO`")
"#
);

/// A throwaway project whose default template is [`TYPST_SLOT_TEMPLATE`].
pub fn project_with_raw_slot_template() -> tempfile::TempDir {
    project_with_template(TYPST_SLOT_TEMPLATE)
}

/// A scaffolded project for `preset`, with the Typst package installed.
pub fn init_preset(preset: &str) -> tempfile::TempDir {
    let dir = tempdir();
    install_lib(dir.path());
    run_ok(dir.path(), &["init", "--preset", preset]);
    dir
}

/// [`scaffold_project`] with one task file per `(name, source)` pair dropped
/// into `tasks/`.
pub fn scaffold_config(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = scaffold_project(config);
    for (name, contents) in files {
        std::fs::write(dir.path().join("tasks").join(name), contents).unwrap();
    }
    dir
}

/// `config` plus the `[tasks.fields.x-due]` declaration `mt recur` needs: the
/// date field `[tasks.recur] due-field` names by default. `mt recur` refuses a
/// project that leaves it out, before planning any date.
pub fn with_due_field(config: &str) -> String {
    format!("{config}[tasks.fields.x-due]\ntype = \"date\"\n")
}

/// Run `git` in `dir` and assert it succeeded.
pub fn git(dir: &Path, args: &[&str]) {
    mindtape::test_support::git(dir, args);
}

/// Write `path` under `dir` with its own name as the content, and stage it.
pub fn stage_file(dir: &Path, path: &str) {
    let file = dir.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("{path}\n")).unwrap();
    git(dir, &["add", path]);
}

/// Commit everything staged with `message`.
pub fn commit(dir: &Path, message: &str) {
    git(
        dir,
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", message],
    );
}

/// Turn `dir` into a committed-clean git repository: init, a local identity so
/// the commit does not depend on the developer's own, and one seed commit of
/// everything present. `commit.gpgsign=false` keeps a signing setup out of it.
pub fn git_commit_all(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@example.com"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["add", "-A"]);
    git(
        dir,
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "seed"],
    );
}

/// Install `@local/mindtape` where [`super::mt`]'s isolated data home puts the
/// package root, as `mt install` would, and an empty `tasks/` root under
/// `dir`, so the loader can actually evaluate a task filed there.
pub fn install_lib(dir: &Path) {
    let pkg = dir
        .join(super::DATA_HOME)
        .join("typst/packages/local/mindtape/0.7.0");
    mindtape::test_support::write_package(&pkg, PRELUDE);
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
}

/// The package root [`install_lib`] fills, as `typst --package-path` reads a
/// local `@local/mindtape`. A test that compiles a task outside `mt` resolves
/// the same installed package the loader does.
pub fn package_root(dir: &Path) -> PathBuf {
    dir.join(super::DATA_HOME).join("typst/packages")
}

/// A temp project that can evaluate `@local/mindtape` via the in-tree lib
/// override the loader honours. It carries the barebones `[tasks]
/// roots = ["tasks"]` config the `add` e2e batteries build on before overriding
/// it with a scenario-specific one.
pub fn scaffold() -> tempfile::TempDir {
    scaffold_project(TASKS_ROOT_CONFIG)
}

/// A throwaway project directory: `@local/mindtape` and an empty `tasks/`
/// root ([`install_lib`]), and `config` written to `.mindtape/config.toml`.
/// The shared prologue for every e2e test that needs a real project with a
/// config of its own.
///
/// The config also pins the package to an in-tree `lib/` with
/// [`mindtape::test_support::LIB_ENTRY`], so `mt` run from another directory,
/// as for a member of a set, still resolves it.
pub fn scaffold_project(config: &str) -> tempfile::TempDir {
    let dir = tempdir();
    install_lib(dir.path());
    mindtape::test_support::write_lib_package(dir.path(), PRELUDE);
    std::fs::create_dir_all(dir.path().join(".mindtape")).unwrap();
    let config = format!("{config}{}", mindtape::test_support::LIB_ENTRY);
    write_file(dir.path(), ".mindtape/config.toml", &config);
    dir
}

/// Write this repo's goal modules and both task-prelude generations under
/// `dir`'s `truth/` tree. A rule pointed at `check-goal-over` then reads the
/// real files, not a fixture.
fn copy_goal_files(dir: &Path) {
    let copy = |name: &str, source: &str| {
        write_file(dir, format!("truth/{name}"), source);
    };
    copy("lib.typ", include_str!("../../../../../truth/lib.typ"));
    copy(
        "practice.typ",
        include_str!("../../../../../truth/practice.typ"),
    );
    copy(
        "goal-dsl.typ",
        include_str!("../../../../../truth/goal-dsl.typ"),
    );
    copy("goals.typ", include_str!("../../../../../truth/goals.typ"));
    copy(
        "process-goals.typ",
        include_str!("../../../../../truth/process-goals.typ"),
    );
    copy(
        "goal-calls.typ",
        include_str!("../../../../../truth/goal-calls.typ"),
    );
    copy(
        "prelude/1/lib.typ",
        include_str!("../../../../../truth/prelude/1/lib.typ"),
    );
    copy(
        "prelude/2/lib.typ",
        include_str!("../../../../../truth/prelude/2/lib.typ"),
    );
}

/// A project scaffolded with `config`, carrying this repo's real goal modules
/// under `truth/`. The two e2e suites that exercise the goal DSL share it.
pub fn goal_project(config: &str) -> tempfile::TempDir {
    let dir = scaffold_project(config);
    copy_goal_files(dir.path());
    dir
}

/// `[tasks] roots = ["tasks"]`, the minimal config both [`project_with_tasks`]
/// and [`project_with_task`] scaffold onto via [`scaffold_project`].
const TASKS_ROOT_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n";

/// A minimal real task source through the actual prelude: `title` and `wip`
/// since 2026-06-01. It is the plumbing [`project_with_tasks`] shares across
/// every fixture that needs more than one distinguishable real task.
fn task_source(title: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n\n\
         #show: task.with(\n  title: \"{title}\",\n  status: wip(2026, 6, 1),\n)\n"
    )
}

/// A throwaway project: [`scaffold_project`] with [`TASKS_ROOT_CONFIG`], plus
/// one real task per `(file, title)` pair, written under `tasks/`. Unlike
/// [`project_with_task`]'s single raw-metadata fixture, this goes through the
/// actual prelude and supports more than one task, for a test that needs to tell
/// them apart (`mt find`/`mt ls --format path` fixtures).
pub fn project_with_tasks(tasks: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = scaffold_project(TASKS_ROOT_CONFIG);
    for (file, title) in tasks {
        std::fs::write(dir.path().join("tasks").join(file), task_source(title)).unwrap();
    }
    dir
}

/// A throwaway project: [`scaffold_project`] with [`TASKS_ROOT_CONFIG`] and one
/// `wip` task titled `title`, for tests that only need something to list.
pub fn project_with_task(title: &str) -> tempfile::TempDir {
    let dir = scaffold_project(TASKS_ROOT_CONFIG);
    write_file(
        dir.path(),
        "tasks/test.typ",
        format!(
            r#"#metadata((
  marker: "mindtape.task",
  fields: (
    title: "{title}",
    status: (name: "wip", date: datetime(year: 2026, month: 6, day: 1), note: none),
  ),
  extras: (:),
))
"#
        ),
    );
    dir
}

/// A scaffolded project with a pre-existing `tasks/dup.typ`, the shared
/// fixture every skipped or suffixed `mt add` outcome collides against.
pub fn scaffold_with_existing_dup() -> tempfile::TempDir {
    scaffold_with_dup(TASKS_ROOT_CONFIG)
}

/// [`scaffold_config`] under `config`, with `tasks/dup.typ` already taken.
pub fn scaffold_with_dup(config: &str) -> tempfile::TempDir {
    scaffold_config(config, &[("dup.typ", "original content")])
}

/// A committed-clean repository holding one `wip` task, `parser`, with `rules`
/// appended to its config. Every `mt check --commit-msg` test starts there.
pub fn commit_repo(rules: &str) -> tempfile::TempDir {
    let dir = project_with_tasks(&[("parser.typ", "Write the parser")]);
    let config = dir.path().join(".mindtape/config.toml");
    let base = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, format!("{base}\n{rules}")).unwrap();
    git_commit_all(dir.path());
    dir
}

/// Write `tasks/<stem>.typ` with its show rule reached through a `let` alias,
/// so no literal `task.with(…)` call exists for an edit to hold. Returns the
/// bytes written, for a test that checks the edit left the file alone.
pub fn write_aliased_task(dir: &Path, stem: &str) -> String {
    let body = "#import \"@local/mindtape:0.6.0\": *\n#let t = task\n\
                #show: t.with(\n  title: \"Wire OAuth\",\n  status: wip(2026, 6, 1),\n)\n";
    write_file(dir, format!("tasks/{stem}.typ"), body);
    body.to_owned()
}
