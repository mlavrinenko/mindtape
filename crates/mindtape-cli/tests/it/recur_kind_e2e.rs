//! End-to-end tests for `mt recur` with configured link kinds: a project
//! binding a renamed `recurrence`-role kind, and a project whose kinds list
//! doesn't bind a recurrence role at all.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::recur_e2e::{WEEKLY_SPAWN, tasks_dir_entries};
use crate::support;

fn scaffold_with(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    support::scaffold_config(&support::with_due_field(config), files)
}

fn clean(dir: &Path) {
    support::check_ok(dir);
}

fn read_task(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join("tasks").join(name)).unwrap()
}

fn only_new_entry(entries: &[String], known: &[&str]) -> String {
    entries
        .iter()
        .find(|name| !known.contains(&name.as_str()))
        .unwrap_or_else(|| panic!("expected a new task in {entries:?}"))
        .clone()
}

fn follows_target(source: &str) -> String {
    let (_, rest) = source
        .split_once("edge(\"follows\", \"")
        .expect("source must carry a follows edge");
    let (stem, _) = rest.split_once('"').expect("closed follows target");
    stem.trim_end_matches(".typ").to_owned()
}

/// Scaffold `files` under `config`, run `args`, and return the dir with its
/// sorted task entries.
fn recur_in(
    config: &str,
    files: &[(&str, &str)],
    args: &[&str],
) -> (tempfile::TempDir, Vec<String>) {
    let dir = scaffold_with(config, files);
    support::run_ok(dir.path(), args);
    let entries = tasks_dir_entries(dir.path());
    (dir, entries)
}

/// `mt recur water-plants` over `files` under `config`.
fn spawned(config: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
    recur_in(config, files, &["recur", "water-plants"])
}

/// `mt recur water-plants --advance hops` over `files` under `config`.
fn advanced(config: &str, files: &[(&str, &str)], hops: &str) -> (tempfile::TempDir, Vec<String>) {
    recur_in(config, files, &["recur", "water-plants", "--advance", hops])
}

/// Assert `mt recur` refreshed `name` in `dir`: proposed status, no carried
/// recurrence edge, and the project checks clean.
fn assert_refreshed(dir: &Path, name: &str) {
    let refreshed = read_task(dir, name);
    assert!(refreshed.contains("status: proposed("), "{refreshed}");
    assert!(!refreshed.contains("recurred-from"), "{refreshed}");
    clean(dir);
}

const RENAMED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [[tasks.links.kinds]]\nname = \"follows\"\nmax = 1\nrole = \"recurrence\"\n";
const EMPTY_LINKS_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n[tasks.links]\nkinds = []\n";

#[test]
fn renamed_recurrence_kind_is_written_walked_and_guards() {
    let (dir, entries) = spawned(RENAMED_CONFIG, &[("water-plants.typ", WEEKLY_SPAWN)]);
    assert_eq!(entries.len(), 2, "{entries:?}");
    let first = only_new_entry(&entries, &["water-plants.typ"]);
    let first_source = read_task(dir.path(), &first);
    assert!(
        first_source.contains(r#"edge("follows", "water-plants.typ")"#),
        "{first_source}"
    );
    assert!(!first_source.contains("recurred-from"), "{first_source}");
    clean(dir.path());

    // The double-spawn guard searches for the renamed kind, not the default.
    let stderr = support::failed(
        dir.path(),
        &["recur", "water-plants"],
        "a second spawn must be refused",
    );
    assert!(stderr.contains("already has a successor"), "{stderr}");
    assert_eq!(tasks_dir_entries(dir.path()).len(), 2);

    // A second hop replaces its own follows edge rather than stacking one.
    let first_stem = first.trim_end_matches(".typ").to_owned();
    support::run_ok(dir.path(), &["recur", &first_stem]);
    let entries = tasks_dir_entries(dir.path());
    assert_eq!(entries.len(), 3, "{entries:?}");
    let second = only_new_entry(&entries, &["water-plants.typ", first.as_str()]);
    let second_source = read_task(dir.path(), &second);
    assert!(
        second_source.contains(&format!(r#"edge("follows", "{first_stem}.typ")"#)),
        "{second_source}"
    );
    assert!(
        !second_source.contains(r#"edge("follows", "water-plants.typ")"#),
        "the older hop must not be carried forward: {second_source}"
    );
    clean(dir.path());

    // --force bypasses the guard and spawns another successor from the original.
    support::run_ok(dir.path(), &["recur", "water-plants", "--force"]);
    assert_eq!(tasks_dir_entries(dir.path()).len(), 4);
}

#[test]
fn renamed_recurrence_kind_advance_chain_writes_every_hop() {
    let (dir, entries) = advanced(RENAMED_CONFIG, &[("water-plants.typ", WEEKLY_SPAWN)], "2");
    assert_eq!(entries.len(), 3, "{entries:?}");
    let new_names: Vec<String> = entries
        .iter()
        .filter(|name| name.as_str() != "water-plants.typ")
        .cloned()
        .collect();
    let new_stems: Vec<String> = new_names
        .iter()
        .map(|name| name.trim_end_matches(".typ").to_owned())
        .collect();
    let mut pairs: Vec<(String, String)> = new_names
        .iter()
        .map(|name| {
            (
                name.trim_end_matches(".typ").to_owned(),
                follows_target(&read_task(dir.path(), name)),
            )
        })
        .collect();
    pairs.sort();
    let targets: Vec<&str> = pairs.iter().map(|(_, target)| target.as_str()).collect();
    assert!(
        targets.contains(&"water-plants"),
        "one hop must point at the original: {pairs:?}"
    );
    assert!(
        pairs.iter().all(|(stem, target)| stem != target
            && (target == "water-plants" || new_stems.contains(target))),
        "{pairs:?}"
    );
    for name in &new_names {
        let source = read_task(dir.path(), name);
        assert!(!source.contains("recurred-from"), "{source}");
    }
    clean(dir.path());
}

#[test]
fn empty_kinds_refuses_spawn_force_and_advance_without_writing() {
    let dir = scaffold_with(EMPTY_LINKS_CONFIG, &[("water-plants.typ", WEEKLY_SPAWN)]);
    let before = read_task(dir.path(), "water-plants.typ");
    let expected = "error: no link kind has role `recurrence`\n\
                    hint: declare a link kind with role = \"recurrence\" in [[tasks.links.kinds]]\n";
    for args in [
        &["recur", "water-plants"][..],
        &["recur", "water-plants", "--force"][..],
        &["recur", "water-plants", "--advance", "2"][..],
    ] {
        support::assert_stderr(dir.path(), args, 1, expected);
        assert_eq!(
            tasks_dir_entries(dir.path()),
            vec!["water-plants.typ".to_owned()],
            "{args:?} must not write a file"
        );
        assert_eq!(read_task(dir.path(), "water-plants.typ"), before);
    }

    // --skip materializes nothing, so it does not need a recurrence edge.
    support::run_ok(dir.path(), &["recur", "water-plants", "--skip"]);
    let skipped = read_task(dir.path(), "water-plants.typ");
    assert_ne!(skipped, before, "skip must still advance the task");
    assert!(skipped.contains("x-due: on("), "{skipped}");
    clean(dir.path());
}

#[test]
fn empty_kinds_mutate_still_refreshes_in_place() {
    let body = WEEKLY_SPAWN.replace(
        "recur: every(weeks: 1),",
        "recur: every(weeks: 1, materialize: \"mutate\"),",
    );
    let (dir, entries) = recur_in(
        EMPTY_LINKS_CONFIG,
        &[("standup.typ", &body)],
        &["recur", "standup"],
    );
    assert_eq!(entries, vec!["standup.typ".to_owned()]);
    assert_refreshed(dir.path(), "standup.typ");
}
