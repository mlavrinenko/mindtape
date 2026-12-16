//! The sweep files implementation work, not product or harness decisions.
//! Exercise the real emitters so stale slot names fail before a live sweep.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support::{checkout, shell};
use mindtape::test_support::tempdir;

fn sweep(script: &str) -> String {
    let dir = tempdir();
    let setup = r#"
        mkdir -p .mindtape truth/tasks
        cp -r "$REPO"/.mindtape/{actors.toml,config.toml,templates} .mindtape/
        cp -r "$REPO"/truth/{*.typ,prelude} truth/
        cp -r "$REPO/lib" .
        for arm in size mutants dry undertested; do
            source "$REPO/contrib/ask-refactoring/$arm.sh"
        done
        stem_for() { echo "example-$1"; }
        file_finding() {
            shift 5
            "$MT" "$@" --verify --print
        }
    "#;
    let out = shell("bash", dir.path())
        .args(["-eo", "pipefail", "-c", &format!("{setup}\n{script}")])
        .env("REPO", checkout())
        .env("MT", env!("CARGO_BIN_EXE_mt"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{script}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tasks = String::from_utf8(out.stdout).unwrap();
    for retired in ["== Goals", "x-priority:", "== Dogfood", "== Changes"] {
        assert!(!tasks.contains(retired), "{tasks}");
    }
    assert_eq!(tasks.matches("== AS-IS").count(), 2);
    assert_eq!(tasks.matches("== TO-BE").count(), 2);
    tasks
}

#[test]
fn refactoring_findings_keep_the_measurement_without_goal_verdicts() {
    let tasks = sweep(
        r"
        emit_size src/lib.rs Rust 'Only two lines left.' production 8 0.9 6 3
        emit_dry src/lib.rs 12 2 48 32 2 'let x = 1;' 'src/lib.rs:12\nsrc/a.rs:5' 5 7
        ",
    );
    assert!(tasks.contains("Only two lines left."));
    assert!(tasks.contains("let x = 1;"));
    assert_eq!(tasks.matches("x-kind: \"refactor\"").count(), 2);
}

#[test]
fn test_findings_keep_the_failure_without_goal_verdicts() {
    let tasks = sweep(
        r#"
        MUTANTS_JSON=report.json
        echo '{"outcomes":[],"total_mutants":1,"missed":1,"timeout":0}' > "$MUTANTS_JSON"
        emit_mutants src/lib.rs render 22 'replace > with >=' 7 0.8 4 3 22:2
        emit_undertested src/lib.rs render 12 55 5 80 7 0.85 3 5
        "#,
    );
    assert!(tasks.contains("replace > with >="));
    assert!(tasks.contains("55% coverage"));
    assert_eq!(tasks.matches("x-kind: \"test\"").count(), 2);
}
