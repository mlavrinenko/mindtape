//! End-to-end proof that `mt ls --json | mt import` preserves `recur`, as
//! `truth/tasks/2026-09/carry-recur-through-the-canonical-task-json-round-trip.typ`
//! records. `examples/recurring` is both the fixture and the dogfood.
//! `mt ls --json` reads it directly, a pure command, and the export takes no
//! scratch copy. The test pipes the export into a scratch project sharing its
//! `[tasks.recur]` policy and status legend. The fixture's one `rrule(...)`
//! task needs `[tasks.recur] rrule = true`, which the scratch config carries
//! too.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

use crate::support;

fn repo_root() -> PathBuf {
    mindtape::canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

/// A scratch project sharing `examples/recurring`'s status legend,
/// `[tasks.recur]` policy and `x-priority` declaration, and not its
/// `[[typst.local-packages]]` override, which `support::install_lib`
/// substitutes with the in-tree prelude directly regardless of project
/// location. The `x-due` declaration `mt recur` needs comes from
/// [`support::with_due_field`].
fn scaffold() -> tempfile::TempDir {
    support::scaffold_project(&support::with_due_field(
        "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.recur]\nrrule = true\n\
         [tasks.fields.x-priority]\ntype = { type = \"object\", additionalProperties = true }\n\
         [[tasks.status]]\nvalue = \"todo\"\n\
         [[tasks.status]]\nvalue = \"wip\"\n\
         [[tasks.status]]\nvalue = \"done\"\nterminal = true\n\
         [[tasks.status]]\nvalue = \"cancelled\"\nterminal = true\n",
    ))
}

/// `(title, recur)` pairs from `mt ls --json`'s envelope (`{"tasks": [...],
/// ...}`, since `mt ls` always has rule/view context and so always
/// envelope-wraps, unlike `mt eval --json`'s bare array). The pairs sort by
/// title. Two duplicate titles (the fixture's pair of "Post standup notes"
/// instances) then compare as a multiset rather than colliding in a map.
fn recur_pairs(json: &str) -> Vec<(String, serde_json::Value)> {
    let envelope: serde_json::Value = serde_json::from_str(json).unwrap();
    let mut pairs: Vec<(String, serde_json::Value)> = envelope
        .get("tasks")
        .and_then(serde_json::Value::as_array)
        .expect("mt ls --json always envelopes a `tasks` array")
        .iter()
        .map(|record| {
            let title = record
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap()
                .to_owned();
            let recur = record
                .get("recur")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            (title, recur)
        })
        .collect();
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    pairs
}

#[test]
fn recur_survives_ls_json_piped_into_import() {
    let fixture = repo_root().join("examples/recurring");
    // An explicit (empty) filter overrides the project's default `!terminal`
    // rule, so the export carries every task — including the terminal
    // "Post standup notes" instance the other one's `recurred-from` link
    // targets, which a filtered export would drop and leave unresolved.
    let exported = support::mt(&fixture)
        .args(["ls", "", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let exported = String::from_utf8(exported).unwrap();

    let dir = scaffold();
    support::mt(dir.path())
        .arg("import")
        .write_stdin(exported.clone())
        .assert()
        .success();

    let reimported = support::mt(dir.path())
        .args(["ls", "", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let reimported = String::from_utf8(reimported).unwrap();

    let before = recur_pairs(&exported);
    let after = recur_pairs(&reimported);
    assert!(
        before
            .iter()
            .any(|(title, _)| title == "Send the cost report"),
        "the export lacks the fixture's rrule(...) task:\n{exported}"
    );
    assert_eq!(
        before, after,
        "recur did not survive the round trip:\n--- exported ---\n{exported}\n--- reimported ---\n{reimported}"
    );
}
