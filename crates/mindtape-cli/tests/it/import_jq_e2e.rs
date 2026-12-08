//! End-to-end tests for the jq source adapters (`contrib/jq/import/*.jq`,
//! `truth/tasks/2026-07/jq-source-adapters.typ`). Each test shells `jq -f` on a
//! fixture (real subprocess stdin/stdout, the same reasoning `import_e2e.rs`
//! gives for shelling `mt` itself), then pipes the adapter's output into
//! `mt import` and validates the imported project with `mt check`.
//!
//! Requires `jq` on `PATH`, added to the flake devShell specifically for this
//! coverage (`flake.nix`'s `devShells.default`). A missing or failing `jq`
//! panics with a clear message rather than silently skipping. This test
//! exists to prove the adapters work, not to be a no-op in an
//! under-provisioned environment.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use mindtape::test_support::tempdir;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::support;

/// The repo root, derived from this crate's manifest dir
/// (`crates/mindtape-cli` -> `../..`). The test finds `contrib/jq/import/*` from it
/// regardless of the working directory `cargo test` runs from.
fn repo_root() -> PathBuf {
    mindtape::canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

/// Run `jq -f <script> <input>`, returning stdout. Panics (never silently
/// skips) when `jq` is missing from `PATH` or exits non-zero.
fn run_jq(script: &Path, input: &Path) -> String {
    let output = Command::new("jq")
        .arg("-f")
        .arg(script)
        .arg(input)
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|err| {
            panic!(
                "`jq` not runnable (expected on PATH via the flake devShell): {err}; \
                 script={}, input={}",
                script.display(),
                input.display()
            )
        });
    assert!(
        output.status.success(),
        "jq -f {} {} failed:\n{}",
        script.display(),
        input.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("jq stdout is valid UTF-8")
}

/// Assert `jq -f contrib/jq/import/<source>.jq contrib/jq/import/fixtures/<source>.in.json`
/// is structurally equal (`serde_json::Value` equality: key order never
/// matters) to `contrib/jq/import/fixtures/<source>.out.json`, the golden.
fn assert_golden(source: &str) {
    let jq_dir = repo_root().join("contrib/jq/import");
    let script = jq_dir.join(format!("{source}.jq"));
    let input = jq_dir.join("fixtures").join(format!("{source}.in.json"));
    let expected_path = jq_dir.join("fixtures").join(format!("{source}.out.json"));

    let actual: serde_json::Value =
        serde_json::from_str(&run_jq(&script, &input)).expect("jq stdout is valid JSON");
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&expected_path)
            .unwrap_or_else(|err| panic!("read {}: {err}", expected_path.display())),
    )
    .expect("golden fixture is valid JSON");
    assert_eq!(
        actual, expected,
        "{source}: `jq -f {source}.jq` output does not match {source}.out.json"
    );
}

/// The project `mt init --no-input` writes, with this checkout's prelude. The
/// adapters are config-blind, so they must emit status names the default
/// legend holds. A reader's first import lands in exactly this project.
/// Each adapter carries its tracker's own keys as one `x-` extra, and the due
/// date as `x-due`, which the project declares because the import refuses an
/// undeclared name.
fn scaffold(source: &str) -> tempfile::TempDir {
    let dir = tempdir();
    support::run_ok(dir.path(), &["init", "--no-input"]);
    support::install_lib(dir.path());
    let extra = match source {
        "taskwarrior" => "x-tw",
        "github" => "x-gh",
        "todo.txt" => "x-todotxt",
        other => panic!("no extra declared for adapter {other}"),
    };
    let config = dir.path().join(".mindtape/config.toml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!(
        "\n[tasks.fields.{extra}]\ntype = {{ type = \"object\", additionalProperties = true }}\n\
         \n[tasks.fields.x-due]\ntype = \"date\"\n"
    ));
    std::fs::write(&config, text).unwrap();
    dir
}

/// Pipe `jq -f <source>.jq <source>.in.json`'s stdout into `mt import`, then
/// run `mt check`. The count below stays as a guard that every adapter record
/// became a file.
fn assert_e2e_import(source: &str) {
    let dir = scaffold(source);

    let jq_dir = repo_root().join("contrib/jq/import");
    let script = jq_dir.join(format!("{source}.jq"));
    let input = jq_dir.join("fixtures").join(format!("{source}.in.json"));
    let canonical = run_jq(&script, &input);
    let records = serde_json::from_str::<Vec<serde_json::Value>>(&canonical)
        .expect("adapter output is a JSON array")
        .len();

    support::mt(dir.path())
        .arg("import")
        .write_stdin(canonical)
        .assert()
        .success();

    support::check_ok(dir.path());

    let filed = std::fs::read_dir(dir.path().join("tasks"))
        .unwrap()
        .flatten()
        .count();
    assert_eq!(filed, records, "{source}: mt import skipped a record");
}

#[test]
fn taskwarrior_jq_matches_golden() {
    assert_golden("taskwarrior");
}

#[test]
fn github_jq_matches_golden() {
    assert_golden("github");
}

#[test]
fn taskwarrior_jq_imports_and_checks() {
    assert_e2e_import("taskwarrior");
}

#[test]
fn github_jq_imports_and_checks() {
    assert_e2e_import("github");
}

#[test]
fn todo_txt_jq_matches_golden() {
    assert_golden("todo.txt");
}

#[test]
fn todo_txt_jq_imports_and_checks() {
    assert_e2e_import("todo.txt");
}
