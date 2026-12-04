#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

//! Tests for the resolved view's key check, one shape of merged config at a
//! time.

use super::unknown_keys;

/// A merged document as the check reads it: the TOML text, parsed.
fn table(text: &str) -> toml::Table {
    toml::from_str(text).unwrap()
}

#[test]
fn a_top_level_unknown_key_names_the_nearest_known_key() {
    let unknown = unknown_keys(&table("[taskz]\nroots = [\"tasks\"]\n"));
    assert_eq!(unknown.len(), 1);
    let key = &unknown[0];
    assert_eq!(key.path, "taskz");
    assert_eq!(key.problem.text, "unknown key: `taskz`");
    let nearest = key.problem.unknown.as_ref().unwrap().nearest.as_deref();
    assert_eq!(nearest, Some("tasks"));
    assert_eq!(
        key.problem.hint, None,
        "a near match needs no dictionary hint"
    );
}

#[test]
fn a_remote_top_level_key_hints_the_dictionary_spelling() {
    let unknown = unknown_keys(&table("[zzz]\nvalue = 1\n"));
    assert_eq!(unknown.len(), 1);
    let key = &unknown[0];
    assert_eq!(key.problem.text, "unknown key: `zzz`");
    assert!(key.problem.unknown.is_none(), "{:?}", key.problem.unknown);
    assert_eq!(
        key.problem.hint.as_deref(),
        Some("the config schema has no `zzz`; declare a dictionary as `[dicts.zzz]`")
    );
}

#[test]
fn a_nested_unknown_key_names_its_path() {
    let unknown = unknown_keys(&table("[ls]\nbogus = 1\n"));
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].path, "ls.bogus");
    assert_eq!(unknown[0].problem.text, "unknown key: `ls.bogus`");
    assert_eq!(
        unknown[0].problem.hint, None,
        "a nested key takes no dictionary hint"
    );
}

#[test]
fn an_unknown_key_in_an_array_entry_names_its_index() {
    let unknown = unknown_keys(&table(
        "[[tasks.rules]]\nname = \"one\"\nassert = \"true\"\nbogus = 1\n",
    ));
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].path, "tasks.rules[0].bogus");
}

#[test]
fn an_unknown_key_in_a_dictionary_names_the_dictionary() {
    let unknown = unknown_keys(&table("[dicts.verbs]\nvalues = [\"add\"]\nbogus = 1\n"));
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].path, "dicts.verbs.bogus");
}

#[test]
fn every_known_key_passes() {
    let doc = table(
        "[project]\ncode = \"demo\"\n\n\
         [tasks]\nroots = [\"tasks\"]\n\n\
         [[tasks.rules]]\nname = \"one\"\nassert = \"true\"\n\n\
         [dicts.verbs]\nvalues = [\"add\"]\n\n\
         [ls]\nhyperlinks = \"never\"\n",
    );
    assert!(unknown_keys(&doc).is_empty(), "{:?}", paths(&doc));
}

/// The removed registry: `[[actors]]` and `[[roles]]` are unknown keys, and a
/// top-level one with no near match hints the dictionary spelling.
#[test]
fn the_actor_registry_keys_are_unknown() {
    for (text, key) in [
        ("[[actors]]\nname = \"agent\"\nkind = \"llm\"\n", "actors"),
        ("[[roles]]\nname = \"maintainer\"\n", "roles"),
    ] {
        let unknown = unknown_keys(&table(text));
        assert_eq!(unknown.len(), 1);
        assert_eq!(unknown[0].path, key);
        assert_eq!(unknown[0].problem.text, format!("unknown key: `{key}`"));
        let hint =
            format!("the config schema has no `{key}`; declare a dictionary as `[dicts.{key}]`");
        assert_eq!(unknown[0].problem.hint.as_deref(), Some(hint.as_str()));
    }
}

/// The paths the check reports, for a readable failure.
fn paths(doc: &toml::Table) -> Vec<String> {
    unknown_keys(doc).into_iter().map(|key| key.path).collect()
}
