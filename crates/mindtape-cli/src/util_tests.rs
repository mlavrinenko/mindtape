#![allow(clippy::unwrap_used)]
use mindtape::test_support::write_file;
use mindtape::test_support::{tempdir, tempdir_with_dirs};
use std::path::{Path, PathBuf};

use mindtape::test_support::{TASK_SRC, bare_task};
use mindtape::{Config, LoadError, LoadOutcome, Task, load_project};

use super::{
    Project, config_warnings, held_back_warning, hyperlinks_flag, hyperlinks_with,
    init_hyperlinks_flag, init_worktree, load_problems, pick_override, resolve_hyperlinks,
    resolve_root_with, resolve_task, stem_hashes, unknown_view_error, warn_errors,
    worktree_override,
};
use crate::diag::Kind;
use crate::render::link::HyperlinkChoice;
use mindtape::model::task_spans::CallRegion;

#[test]
fn warn_errors_is_silent_when_no_errors() {
    warn_errors(&LoadOutcome::default());
}

#[test]
fn warn_errors_does_not_panic_with_errors() {
    let outcome = LoadOutcome {
        tasks: vec![],
        errors: vec![LoadError {
            file: "broken.typ".into(),
            message: "eval failed".to_owned(),
            ..LoadError::default()
        }],
        ..LoadOutcome::default()
    };
    warn_errors(&outcome);
}

// Minimal task for unit tests — no file on disk needed for pure logic tests.
fn stub_task(id: &str, title: &str) -> Task {
    let mut t = bare_task(id);
    t.title = title.to_owned();
    t
}

fn make_project_with_tasks(dir: &Path, task_ids: &[&str]) -> Project {
    std::fs::create_dir_all(dir.join(".mindtape")).unwrap();
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    for id in task_ids {
        std::fs::write(dir.join("tasks").join(format!("{id}.typ")), TASK_SRC).unwrap();
    }
    let config = Config::default();
    let outcome = load_project(dir, &config);
    Project {
        root: dir.to_path_buf(),
        config,
        outcome,
        hyperlinks: false,
    }
}

fn stub_project(tasks: Vec<Task>) -> Project {
    let outcome = LoadOutcome {
        tasks,
        errors: vec![],
        ..LoadOutcome::default()
    };
    Project {
        root: ".".into(),
        config: Config::default(),
        outcome,
        hyperlinks: false,
    }
}

#[test]
fn resolve_by_slug_succeeds() {
    let dir = tempdir();
    let project = make_project_with_tasks(dir.path(), &["alpha"]);
    let (task, _) = resolve_task(&project, "alpha").unwrap();
    assert_eq!(task.id, "alpha");
}

#[test]
fn resolve_by_stem_hash_succeeds() {
    let project = stub_project(vec![
        stub_task("alpha", "Alpha Task"),
        stub_task("beta", "Beta Task"),
    ]);
    let hash = stem_hashes(&project.outcome.tasks, &project.config)
        .hash_of("beta")
        .unwrap()
        .to_owned();

    let (resolved, _) = resolve_task(&project, &hash.to_uppercase()).unwrap();
    assert_eq!(resolved.id, "beta");
}

#[test]
fn an_unknown_reference_is_refused_with_a_suggestion() {
    let project = stub_project(vec![stub_task("alpha", "Alpha Task")]);

    let err = crate::diag::plain(&resolve_task(&project, "alpah").unwrap_err());
    assert_eq!(err, "error: no task: 'alpah'\nhint: did you mean alpha?\n");
}

#[test]
fn pick_override_flag_wins_over_env() {
    let picked = pick_override(Some("/flag/path".into()), Some("/env/path".into()));
    assert_eq!(picked, Some(std::path::PathBuf::from("/flag/path")));
}

#[test]
fn pick_override_falls_back_to_env() {
    let picked = pick_override(None, Some("/env/path".into()));
    assert_eq!(picked, Some(std::path::PathBuf::from("/env/path")));
}

#[test]
fn pick_override_empty_env_is_unset() {
    assert_eq!(pick_override(None, Some(String::new().into())), None);
    assert_eq!(pick_override(None, None), None);
}

#[test]
fn resolve_hyperlinks_flag_wins_over_config() {
    // The spec's crux: `never` beats a config opt-in.
    let choice = resolve_hyperlinks(
        Some(HyperlinkChoice::Never),
        mindtape::HyperlinkChoice::Always,
    );
    assert_eq!(choice, HyperlinkChoice::Never);
}

#[test]
fn resolve_hyperlinks_falls_back_to_config_when_flag_absent() {
    let choice = resolve_hyperlinks(None, mindtape::HyperlinkChoice::Always);
    assert_eq!(choice, HyperlinkChoice::Always);
}

#[test]
fn resolve_hyperlinks_defaults_to_never_when_both_absent() {
    let choice = resolve_hyperlinks(None, mindtape::HyperlinkChoice::Never);
    assert_eq!(choice, HyperlinkChoice::Never);
}

#[test]
fn hyperlinks_with_a_passed_flag_overrides_the_config() {
    let config = mindtape::parse_config("[ls]\nhyperlinks = \"never\"\n").unwrap();
    assert!(hyperlinks_with(Some(HyperlinkChoice::Always), &config));
    assert!(!hyperlinks_with(None, &config));
}

#[test]
fn resolve_root_override_targets_named_worktree() {
    let dir = tempdir_with_dirs(&[".mindtape"]);
    // cwd is elsewhere; the absolute override still selects the worktree.
    let cwd = tempdir();
    let root = resolve_root_with(cwd.path(), Some(dir.path())).unwrap();
    assert_eq!(root, mindtape::canonical(dir.path()).unwrap());
}

#[test]
fn resolve_root_override_relative_resolves_against_cwd() {
    let cwd = tempdir();
    std::fs::create_dir_all(cwd.path().join("wt").join(".mindtape")).unwrap();
    let root = resolve_root_with(cwd.path(), Some(Path::new("wt"))).unwrap();
    assert_eq!(root, mindtape::canonical(&cwd.path().join("wt")).unwrap());
}

#[test]
fn resolve_root_override_without_marker_errors() {
    let dir = tempdir();
    let err = resolve_root_with(dir.path(), Some(dir.path())).unwrap_err();
    let base = dir.path().display().to_string();
    crate::diag::assert_plain(
        &err,
        &format!(
            "error: no .mindtape/ directory in worktree: '{base}'\n\
             hint: run mt init there, or pass another path to -w\n"
        ),
    );
}

#[test]
fn resolve_root_no_override_walks_up() {
    let dir = tempdir_with_dirs(&[".mindtape"]);
    let child = dir.path().join("a").join("b");
    std::fs::create_dir_all(&child).unwrap();
    let root = resolve_root_with(&child, None).unwrap();
    assert_eq!(root, mindtape::canonical(dir.path()).unwrap());
}

/// A working directory reached through a symlink, or on Windows a short
/// `RUNNER~1` name, finds the project at its canonical path, the one `-w`
/// and the `file` column's working directory resolve to.
#[cfg(unix)]
#[test]
fn resolve_root_no_override_is_canonical_through_a_symlink() {
    let dir = tempdir();
    std::fs::create_dir_all(dir.path().join("real/.mindtape")).unwrap();
    std::fs::create_dir_all(dir.path().join("real/tasks")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
    let root = resolve_root_with(&dir.path().join("link/tasks"), None).unwrap();
    assert_eq!(root, mindtape::canonical(&dir.path().join("real")).unwrap());
}

fn stub_project_at(root: &Path) -> Project {
    Project {
        root: root.to_path_buf(),
        config: Config::default(),
        outcome: LoadOutcome::default(),
        hyperlinks: false,
    }
}

/// A root reached through a symlink is still the root a destination under the
/// link lands in.
#[cfg(unix)]
#[test]
fn a_symlinked_root_holds_a_destination_under_it() {
    let dir = tempdir();
    std::fs::create_dir_all(dir.path().join("real-tasks/fixes")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("real-tasks"), dir.path().join("tasks")).unwrap();
    let project = stub_project_at(dir.path());

    assert!(project.holds(&dir.path().join("tasks/fixes")));
    assert!(project.holds(&dir.path().join("tasks/fixes/new.typ")));
}

/// A destination symlink that leaves the root is outside it, though its
/// lexical path sits under the root.
#[cfg(unix)]
#[test]
fn a_symlinked_destination_outside_the_root_is_refused() {
    let dir = tempdir();
    let outside = tempdir();
    std::fs::create_dir_all(dir.path().join("tasks")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("tasks/away")).unwrap();
    let project = stub_project_at(dir.path());

    assert!(!project.holds(&dir.path().join("tasks/away")));
    assert!(!project.holds(&dir.path().join("tasks/away/new.typ")));
}

// Subprocess tests (process-global `OnceLock` isolation)
//
// `init_worktree` sets a process-global `WORKTREE` exactly once, and
// `warn_errors` writes to the process's stderr. Both are only observable
// from a fresh process, so each test below re-execs the test binary for a
// single test name (`test_util::run_self_test`); the parent checks the
// child's exit status and, where relevant, its captured stderr.

const CHILD: &str = "_MT_UTIL_CHILD";

#[test]
fn init_worktree_sets_override_once() {
    if mindtape::test_support::rerun_isolated(CHILD).is_some() {
        return;
    }
    assert_eq!(worktree_override(), None, "must be None before init");
    init_worktree(Some(PathBuf::from("/test/path")));
    assert_eq!(
        worktree_override(),
        Some(PathBuf::from("/test/path")),
        "must be set after init"
    );
}

#[test]
fn init_hyperlinks_flag_sets_override_once() {
    if mindtape::test_support::rerun_isolated(CHILD).is_some() {
        return;
    }
    assert_eq!(hyperlinks_flag(), None, "must be None before init");
    init_hyperlinks_flag(Some(HyperlinkChoice::Always));
    assert_eq!(
        hyperlinks_flag(),
        Some(HyperlinkChoice::Always),
        "must be set after init"
    );
}

#[test]
fn warn_errors_prints_to_stderr() {
    if let Some(stderr) = mindtape::test_support::rerun_isolated_stderr(CHILD) {
        assert!(
            stderr.contains("warning: broken.typ: eval failed"),
            "missing warning line: {stderr}"
        );
        return;
    }
    let outcome = LoadOutcome {
        tasks: vec![],
        errors: vec![LoadError {
            file: "broken.typ".into(),
            message: "eval failed".to_owned(),
            ..LoadError::default()
        }],
        ..LoadOutcome::default()
    };
    warn_errors(&outcome);
}

/// An `unknown variable: <name>` load error in `file`, at a point in `region`.
fn unknown_variable(file: &str, name: &str, region: CallRegion) -> LoadError {
    LoadError {
        file: file.into(),
        line: Some(5),
        column: Some(3),
        message: format!("unknown variable: {name}"),
        region: Box::new(region),
        ..LoadError::default()
    }
}

/// The status hint rides on the first error in a `status:` argument, and the
/// escaped-hash hint on the first one outside the call. An error elsewhere in
/// the call gets neither, nor uses either up.
#[test]
fn each_hint_rides_on_the_first_error_in_its_region() {
    let status = || CallRegion::Argument("status".to_owned());
    let errors = vec![
        unknown_variable("a.typ", "task", CallRegion::Call),
        unknown_variable("b.typ", "icee", CallRegion::Argument("priority".to_owned())),
        unknown_variable("c.typ", "finished", status()),
        unknown_variable("d.typ", "finshed", status()),
        unknown_variable("e.typ", "N", CallRegion::Outside),
        unknown_variable("f.typ", "M", CallRegion::Outside),
    ];
    let outcome = LoadOutcome {
        errors,
        ..LoadOutcome::default()
    };
    let text: String = load_problems(&outcome, Kind::Failed)
        .iter()
        .map(crate::diag::plain)
        .collect();
    assert_eq!(
        text,
        "error: a.typ:5:3: unknown variable: task\n\
         error: b.typ:5:3: unknown variable: icee\n\
         error: c.typ:5:3: unknown variable: finished\n\
         hint: run mt flip --list to see the statuses\n\
         error: d.typ:5:3: unknown variable: finshed\n\
         error: e.typ:5:3: unknown variable: N\n\
         hint: a literal # in a task body opens a Typst expression: \
         write \\# or put the prose in a code block\n\
         error: f.typ:5:3: unknown variable: M\n"
    );
}

#[test]
fn resolve_path_with_slash_is_path_not_slug() {
    let project = stub_project(vec![stub_task("alpha", "Alpha Task")]);
    // "a/b" contains / but not .typ → path resolution (real) vs slug (mutant ||→&&)
    let err = resolve_task(&project, "a/b").unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("resolve"),
        "path with / must be resolved as path, not slug: {msg}"
    );
}

// --- unknown_view_error: shared hint composition for every CLI view lookup
// (`truth/tasks/2026-09/suggest-a-nearest-match-on-an-unknown-view-name.typ`)

fn views(names: &[&str]) -> std::collections::BTreeMap<String, mindtape::ViewSpec> {
    names
        .iter()
        .map(|&name| (name.to_owned(), mindtape::ViewSpec::default()))
        .collect()
}

#[test]
fn unknown_view_error_near_miss_hints_the_nearest_view() {
    let known = views(&["backlog", "blocked"]);
    let msg = crate::diag::plain(&unknown_view_error("backlgo", &known));
    assert_eq!(
        msg,
        "error: unknown view: 'backlgo'\nhint: did you mean backlog?\n"
    );
}

#[test]
fn unknown_view_error_far_miss_says_where_to_list_views() {
    let known = views(&["backlog", "blocked"]);
    let msg = crate::diag::plain(&unknown_view_error("zzz", &known));
    assert_eq!(
        msg,
        "error: unknown view: 'zzz'\nhint: run mt config show --resolved to see the views\n"
    );
}

#[test]
fn a_config_warning_is_a_warning_at_the_config_file() {
    let config: Config = mindtape::parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n\
         [[tasks.rules]]\nname = \"r\"\nassert = 'x-machnie == \"alpha\"'\n",
    )
    .unwrap();
    let diags = config_warnings(Path::new("/p"), &config);
    assert!(!diags.is_empty(), "the fixture must earn a warning");
    let text = crate::diag::plain(diags.first().unwrap());
    assert!(
        text.starts_with(&format!(
            "warning: {}: tasks.rules[0]",
            mindtape::display_path(".mindtape/config.toml")
        )),
        "{text}"
    );
}

#[test]
fn resolve_absolute_path_eq_not_neq() {
    let dir = tempdir();
    let project = make_project_with_tasks(dir.path(), &["alpha"]);
    let abs = dir.path().join("tasks/alpha.typ");
    std::fs::write(&abs, mindtape::test_support::TASK_SRC).unwrap();
    let abs = mindtape::canonical(&abs).unwrap();
    let (task, path) = resolve_task(&project, abs.to_str().unwrap()).unwrap();
    assert_eq!(task.id, "alpha");
    assert_eq!(path, abs);
}

#[test]
fn no_held_back_command_means_no_warning() {
    assert!(held_back_warning(&[]).is_none());
}

#[test]
fn the_held_back_warning_lists_each_command_and_asks_for_mt_allow() {
    let commands = vec!["a {id}".to_owned(), "b".to_owned()];

    let msg = crate::diag::plain(&held_back_warning(&commands).unwrap());

    assert_eq!(
        msg,
        "warning: not running the commands your config declares until you allow them\n\
         hint: read them, then run mt allow\nnote: command: 'a {id}'\nnote: command: 'b'\n"
    );
}

/// A stem tasks in two folders share names neither: the refusal lists the path
/// of each, never the first one loaded.
#[test]
fn a_stem_two_folders_share_is_refused_naming_each_path() {
    let dir = tempdir_with_dirs(&[".mindtape"]);
    for folder in ["cli", "web"] {
        let path = dir.path().join("tasks").join(folder);
        std::fs::create_dir_all(&path).unwrap();
        write_file(&path, "gamma.typ", TASK_SRC);
    }
    let config = Config::default();
    let outcome = load_project(dir.path(), &config);
    let project = Project {
        root: dir.path().to_path_buf(),
        config,
        outcome,
        hyperlinks: false,
    };

    let msg = crate::diag::plain(&resolve_task(&project, "gamma").unwrap_err());

    assert!(
        msg.starts_with("error: stem names several tasks: 'gamma'\n"),
        "{msg}"
    );
    for folder in ["cli", "web"] {
        let file = Path::new("tasks").join(folder).join("gamma.typ");
        assert!(msg.contains(&file.display().to_string()), "{msg}");
    }
}

#[test]
fn a_config_warning_from_a_pack_is_placed_at_the_pack_file_and_line() {
    let dir = mindtape::test_support::tempdir_with_config("extends = [\"./team.toml\"]\n");
    std::fs::write(
        dir.path().join("team.toml"),
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n\n[[tasks.rules]]\nname = \"r\"\n\
         assert = 'x-machnie == \"alpha\"'\nseverity = \"warn\"\n",
    )
    .unwrap();
    let (config, _, _) = mindtape::load_config_layered(dir.path()).unwrap();
    let diags = config_warnings(dir.path(), &config);
    let text = crate::diag::plain(diags.first().unwrap());
    assert!(
        text.starts_with("warning: team.toml:6: tasks.rules[0].assert"),
        "{text}"
    );
}
