//! Tests for the embedded pack registry and the tags its packs read.

use std::collections::BTreeSet;

use super::{collect_pack_tags, collect_pack_tags_in, pack_tags};

#[test]
fn pack_tags_names_every_tag_the_embedded_packs_test_for() {
    let tags: Vec<(String, String)> = pack_tags()
        .into_iter()
        .map(|entry| (entry.tag, entry.pack))
        .collect();
    assert_eq!(
        tags,
        [
            ("gating".to_owned(), "mindtape:tasks".to_owned()),
            ("no-repro".to_owned(), "mindtape:tasks".to_owned()),
            ("no-ui-ux".to_owned(), "mindtape:tasks".to_owned()),
            ("stateful".to_owned(), "mindtape:tasks".to_owned()),
            ("stateless".to_owned(), "mindtape:tasks".to_owned()),
            ("tweak".to_owned(), "mindtape:tweaks".to_owned()),
        ]
    );
}

#[test]
fn pack_tags_reads_both_spellings_and_skips_what_is_not_a_literal() {
    let mut rule = toml::Table::new();
    rule.insert(
        "when".to_owned(),
        toml::Value::String("tags.contains(tag) and \"a\" in tags".to_owned()),
    );
    rule.insert(
        "assert".to_owned(),
        toml::Value::String("tags.contains(\"b\")".to_owned()),
    );
    let mut found = BTreeSet::new();
    collect_pack_tags(&toml::Value::Table(rule), "mindtape:test", &mut found);
    assert_eq!(
        found,
        BTreeSet::from([
            ("a".to_owned(), "mindtape:test".to_owned()),
            ("b".to_owned(), "mindtape:test".to_owned()),
        ])
    );
}

#[test]
fn pack_tags_skips_a_pack_that_does_not_parse() {
    let mut found = BTreeSet::new();
    collect_pack_tags_in("broken", "when = ", &mut found);
    assert!(found.is_empty(), "{found:?}");
}
