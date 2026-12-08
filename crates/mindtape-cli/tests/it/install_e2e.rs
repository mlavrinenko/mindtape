//! End-to-end tests for the `install` command that shell out to the `mt`
//! binary, exercising real app-directory resolution
//! (`mindtape::config_home()` / `mindtape::data_home()`).
//!
//! The tests stage through `$MINDTAPE_CONFIG_HOME`/`$MINDTAPE_DATA_HOME` rather
//! than the XDG pair. `dirs` reads the environment on Unix only, so an
//! XDG-injected directory is not where a Windows `mt install` writes. Every
//! assertion below would then be about a path nothing touched.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;
use std::path::{Path, PathBuf};

/// Point the config and data homes at fresh tempdirs under `home` and run
/// `mt <args>` with them, returning the command's `Assert`.
fn run_install(home: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .env(mindtape::CONFIG_HOME_ENV, home.join("config"))
        .env(mindtape::DATA_HOME_ENV, home.join("data"))
        .args(args)
        .assert()
}

fn defaults_path(home: &Path) -> PathBuf {
    home.join("config/mindtape/defaults.toml")
}

fn schema_path(home: &Path) -> PathBuf {
    home.join("config/mindtape/config.schema.json")
}

/// Each schema `mt install` writes, beside `config.schema.json`, with the
/// text it must hold.
fn schemas(home: &Path) -> [(PathBuf, String); 2] {
    let config = schema_path(home);
    let at = config.with_file_name("at.schema.json");
    [
        (config, mindtape::config_schema_json()),
        (at, mindtape::at::schema_json()),
    ]
}

/// One installed prelude version's package directory under `home`'s data
/// home.
fn package_dir(home: &Path, version: &str) -> PathBuf {
    home.join("data/typst/packages/local/mindtape")
        .join(version)
}

fn lib_typst_toml(home: &Path) -> PathBuf {
    package_dir(home, "0.10.0").join("typst.toml")
}

fn lib_prelude(home: &Path) -> PathBuf {
    package_dir(home, "0.10.0").join("prelude.typ")
}

/// Seed an existing XDG `defaults.toml` (sentinel content) under `home`,
/// returning its path.
fn seed_existing_defaults(home: &Path) -> PathBuf {
    let path = defaults_path(home);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "# existing").unwrap();
    path
}

/// Bare `mt install` writes the Typst package files, the XDG global
/// `defaults.toml`, and both JSON Schemas.
#[test]
fn install_writes_lib_defaults_and_schema() {
    let home = tempdir();
    run_install(home.path(), &["install"]).success();

    assert!(lib_typst_toml(home.path()).exists());
    assert!(lib_prelude(home.path()).exists());
    let content = std::fs::read_to_string(defaults_path(home.path())).unwrap();
    assert_eq!(content, mindtape::embedded_defaults());
    for (path, expected) in schemas(home.path()) {
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            expected,
            "{path:?}"
        );
    }
}

/// The files each `--no-*` flag skips, by flag: every other part still lands.
fn parts(home: &Path) -> [(&'static str, Vec<PathBuf>); 3] {
    [
        ("--no-lib", vec![lib_typst_toml(home), lib_prelude(home)]),
        ("--no-defaults", vec![defaults_path(home)]),
        (
            "--no-schema",
            schemas(home).into_iter().map(|(path, _)| path).collect(),
        ),
    ]
}

/// Each of `--no-lib`, `--no-defaults` and `--no-schema` skips its own files
/// and only those.
#[test]
fn each_skip_flag_skips_only_its_part() {
    for (flag, _) in parts(Path::new("")) {
        let home = tempdir();
        run_install(home.path(), &["install", flag]).success();
        for (part, paths) in parts(home.path()) {
            for path in paths {
                assert_eq!(path.exists(), part != flag, "{flag}: {path:?}");
            }
        }
    }
}

/// Skipping every config-home part never resolves that directory, so a capture
/// run with `MINDTAPE_CONFIG_HOME` empty (the docs build does this) succeeds.
#[test]
fn skipping_every_config_part_needs_no_config_home() {
    let home = tempdir();
    assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .env(mindtape::CONFIG_HOME_ENV, "")
        .env(mindtape::DATA_HOME_ENV, home.path().join("data"))
        .args([
            "install",
            "--no-lib",
            "--no-defaults",
            "--no-schema",
            "--no-completions",
        ])
        .assert()
        .success();
}

/// `mt install` writes every prelude this binary supports, each with its own
/// manifest and source, so an old pin doesn't need a download.
#[test]
fn install_writes_every_supported_prelude() {
    let home = tempdir();
    run_install(home.path(), &["install"]).success();

    for snapshot in mindtape::PRELUDE_SNAPSHOTS {
        let dir = package_dir(home.path(), snapshot.version);
        assert_eq!(
            std::fs::read_to_string(dir.join("typst.toml")).unwrap(),
            snapshot.manifest(),
            "{}",
            snapshot.version
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("prelude.typ")).unwrap(),
            snapshot.source,
            "{}",
            snapshot.version
        );
    }
}

/// A bare `mt install` refreshes an existing generated schema, including the
/// output schemas. A compatible change then reaches the installed copy without
/// `--force`.
#[test]
fn schema_refreshes_without_force() {
    let home = tempdir();
    write_file(home.path(), "config/mindtape/config.schema.json", "{}");
    write_file(
        home.path(),
        "config/mindtape/schema/output/ls/6.schema.json",
        "{}",
    );
    let path = schema_path(home.path());
    let output = home
        .path()
        .join("config/mindtape/schema/output/ls/6.schema.json");

    run_install(home.path(), &["install", "--no-lib", "--no-defaults"]).success();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        mindtape::config_schema_json()
    );
    assert!(std::fs::read_to_string(&output).unwrap().contains("$id"));
}

/// An existing XDG `defaults.toml` survives a bare `mt install`.
#[test]
fn existing_defaults_preserved_without_force() {
    let home = tempdir();
    let path = seed_existing_defaults(home.path());

    run_install(home.path(), &["install"]).success();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# existing");
}

/// `--force` overwrites an existing XDG `defaults.toml`.
#[test]
fn existing_defaults_overwritten_with_force() {
    let home = tempdir();
    let path = seed_existing_defaults(home.path());

    run_install(home.path(), &["install", "--force"]).success();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        mindtape::embedded_defaults()
    );
}

/// The seeded `defaults.toml` parses and validates through `parse_config`. It
/// is the floor text verbatim, which always merges cleanly with itself.
#[test]
fn seeded_defaults_parses_through_parse_config() {
    let home = tempdir();
    run_install(home.path(), &["install"]).success();

    let content = std::fs::read_to_string(defaults_path(home.path())).unwrap();
    let config = mindtape::parse_config(&content).unwrap();
    config.validate().unwrap();
}

/// `install-lib` is an unknown command, not a renamed one. It is neither a
/// recognised subcommand nor a legend shortcut verb. It falls through to the
/// same "unknown command" error any other typo does, naming nothing to replace
/// it with.
#[test]
fn install_lib_is_an_unknown_command() {
    let home = tempdir();
    let assert = run_install(home.path(), &["install-lib"]).failure();
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("unknown command: 'install-lib'"),
        "{stderr}"
    );
}

/// Every skip flag `InstallArgs` declares appears in `install`'s own long
/// help, which is the text `mt _cli --json` carries into the docs site's CLI
/// reference. `--no-schema` landed without ever reaching that sentence. The
/// site then rendered "performs both by default" directly above the
/// hand-written note listing all three, and the derived reference contradicted
/// itself on one page. Deriving the reference from clap moved the drift into
/// the doc comment, where nothing was watching. This test watches it.
#[test]
fn install_long_help_names_every_skip_flag() {
    let home = tempdir();
    let assert = run_install(home.path(), &["install", "--help"]).success();
    let output = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    // The flag list under Options: is clap's own render of the struct, so
    // split there and read only the prose above it — the half a human writes.
    let long_about = output.split("Usage:").next().unwrap();
    for flag in ["--no-lib", "--no-defaults", "--no-schema"] {
        assert!(
            long_about.contains(flag),
            "`mt install`'s long help never mentions {flag}:\n{long_about}"
        );
    }
}

/// A project with no in-tree `lib/`, so its one task can only load through the
/// data home's installed package. Returned so the caller keeps the tempdir
/// alive.
fn project_without_a_lib() -> tempfile::TempDir {
    let dir = tempdir();
    mindtape::test_support::write_bare_project(dir.path());
    write_file(
        dir.path(),
        "tasks/only.typ",
        mindtape::typst_task!("(title: \"Only task\")\n"),
    );
    dir
}

/// A project whose one task imports a prelude version this `mt` does not
/// support, as a project pinned to another release does.
fn project_on_an_unsupported_prelude() -> tempfile::TempDir {
    let dir = tempdir();
    mindtape::test_support::write_bare_project(dir.path());
    write_file(dir.path(), "tasks/only.typ", UNSUPPORTED_TASK);
    dir
}

const UNSUPPORTED_TASK: &str =
    "#import \"@local/mindtape:0.1.0\": *\n#show: task.with(title: \"Only task\")\n";

/// `mt ls` in `project`, with the data home pointed at `data` (verbatim, which
/// keeps an empty value empty) and the global config layer out of reach.
fn ls_with_data_home(project: &Path, data: &std::ffi::OsStr) -> assert_cmd::assert::Assert {
    assert_cmd::Command::cargo_bin("mt")
        .unwrap()
        .current_dir(project)
        .env(mindtape::CONFIG_HOME_ENV, project.join("no-global-config"))
        .env(mindtape::DATA_HOME_ENV, data)
        .args(["--color", "never", "ls"])
        .assert()
}

/// `mt ls` that succeeded, as `(stdout, stderr)`.
fn ls_output(project: &Path, data: &std::ffi::OsStr) -> (String, String) {
    let assert = ls_with_data_home(project, data).success();
    let output = assert.get_output();
    (
        String::from_utf8(output.stdout.clone()).unwrap(),
        String::from_utf8(output.stderr.clone()).unwrap(),
    )
}

/// The install and the read must resolve the same directory.
/// `$MINDTAPE_DATA_HOME` moved where `mt install` writes the `@local/mindtape`
/// package long before it moved where the loader reads it. Resolution went
/// through `typst-world`, which looked the directory up through `dirs` and had
/// never heard of the variable. Pointed at a tempdir, `mt install` filled that
/// tempdir while every task file kept importing the machine's own package.
///
/// The pair makes this a test rather than a coincidence. A data home that has
/// the package loads the task, and a second one that does not still loads it
/// from the copy in the binary.
#[test]
fn ls_resolves_the_prelude_from_the_configured_data_home() {
    let home = tempdir();
    run_install(home.path(), &["install", "--no-defaults", "--no-schema"]).success();
    let installed = package_dir(home.path(), "0.10.0").join("prelude.typ");
    std::fs::write(&installed, crate::support::INSTALLED_PRELUDE).unwrap();
    let project = project_without_a_lib();

    let (stdout, _) = ls_output(project.path(), home.path().join("data").as_os_str());
    assert!(
        stdout.contains("Installed"),
        "the data home's copy is the one read: {stdout}"
    );

    let elsewhere = tempdir();
    let (stdout, _) = ls_output(project.path(), elsewhere.path().as_os_str());
    assert!(
        stdout.contains("Only task"),
        "a data home without the package falls back to the embedded copy: {stdout}"
    );
}

/// `mt ls` refuses an unsupported prelude before it searches any package
/// directory: a working `0.1.0` copy under the data home cannot serve it.
#[test]
fn ls_refuses_an_unsupported_prelude_whatever_the_data_home_holds() {
    let data = tempdir();
    let old = data.path().join("typst/packages/local/mindtape/0.1.0");
    mindtape::test_support::write_package_version(&old, "0.1.0", mindtape::test_support::PRELUDE);
    let project = project_on_an_unsupported_prelude();

    let (stdout, stderr) = ls_output(project.path(), data.path().as_os_str());
    assert!(!stdout.contains("Only task"), "{stdout}");
    crate::support::assert_unsupported_prelude(&stderr, "0.1.0");
    assert!(
        !stderr.contains("searched at"),
        "the gate runs before the disk:\n{stderr}"
    );
}

/// A machine where `mt install` never ran reads the prelude `mt` embeds, as a
/// CI runner or a fresh clone does.
#[test]
fn an_uninstalled_data_home_reads_the_embedded_prelude() {
    let project = project_without_a_lib();
    let empty = tempdir();

    let (stdout, _) = ls_output(project.path(), empty.path().as_os_str());
    assert!(stdout.contains("Only task"), "{stdout}");
}

/// Set but empty is `app_dirs`'s "no such directory", and a read honours it the
/// same way a write does. No global package resolves at all, and the task
/// reads the copy in the binary.
#[test]
fn an_empty_data_home_reads_the_embedded_prelude() {
    let project = project_without_a_lib();

    let (stdout, _) = ls_output(project.path(), std::ffi::OsStr::new(""));
    assert!(stdout.contains("Only task"), "{stdout}");
}

/// A prelude this `mt` does not support fails every task file the same way.
/// The listing says so once per version, naming the first file, the set and
/// the rewrite, not once per file.
#[test]
fn an_unsupported_prelude_is_one_error_however_many_tasks_fail() {
    let project = project_on_an_unsupported_prelude();
    write_file(
        project.path(),
        "tasks/second.typ",
        UNSUPPORTED_TASK.replace("Only", "Second"),
    );

    let (_, stderr) = ls_output(project.path(), std::ffi::OsStr::new(""));
    assert_eq!(
        stderr.matches("imports @local/mindtape:0.1.0").count(),
        1,
        "{stderr}"
    );
    crate::support::assert_unsupported_prelude(&stderr, "0.1.0");
    assert!(
        stderr.contains("run mt fix to rewrite it to @local/mindtape:0.10.0"),
        "{stderr}"
    );
}

/// A package dir at `version` that links elsewhere, such as a checkout's
/// `lib/`, under `home`, with a sentinel prelude at the link's target.
/// Returns the target's prelude path.
#[cfg(unix)]
fn link_package_dir(home: &Path, version: &str) -> PathBuf {
    let checkout = home.join(format!("checkout-{version}/lib"));
    std::fs::create_dir_all(&checkout).unwrap();
    std::fs::write(checkout.join("prelude.typ"), "// dev").unwrap();
    let link = package_dir(home, version);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&checkout, &link).unwrap();
    checkout.join("prelude.typ")
}

/// `mt install` leaves a symlinked package dir alone at every version and says
/// where it links, so an older binary never rewrites the checkout a developer
/// linked in.
#[cfg(unix)]
#[test]
fn install_keeps_a_symlinked_package_dir_per_version() {
    let home = tempdir();
    let targets: Vec<(&str, PathBuf)> = mindtape::PRELUDE_SUPPORTED
        .iter()
        .map(|version| (*version, link_package_dir(home.path(), version)))
        .collect();
    let assert = run_install(home.path(), &["install", "--no-defaults", "--no-schema"]).success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    for (version, target) in targets {
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "// dev");
        assert!(
            stdout.contains(&format!("kept @local/mindtape:{version}")),
            "{stdout}"
        );
    }
}

/// `--force` replaces the link with this binary's own copy at every version
/// and leaves each link's target as it was.
#[cfg(unix)]
#[test]
fn install_force_replaces_a_symlinked_package_dir_per_version() {
    for version in mindtape::PRELUDE_SUPPORTED {
        let home = tempdir();
        let target = link_package_dir(home.path(), version);
        run_install(
            home.path(),
            &["install", "--no-defaults", "--no-schema", "--force"],
        )
        .success();
        let dir = package_dir(home.path(), version);
        assert!(!dir.symlink_metadata().unwrap().is_symlink(), "{version}");
        let snapshot = mindtape::prelude_snapshot(version).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("prelude.typ")).unwrap(),
            snapshot.source,
            "{version}"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "// dev");
    }
}
