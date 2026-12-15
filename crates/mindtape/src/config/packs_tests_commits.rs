//! The `mindtape:tweaks` and `mindtape:commits` packs, loaded through the
//! real registry: each alone over the floor, beside `mindtape:budget`, and the
//! rules and path sets they carry. How the rules judge a commit is the CLI
//! tests' business (`commit_packs_e2e.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::tests_budget::load;
use crate::config::Config;
use crate::config::commits::CommitRuleSpec;

fn commit_rule<'a>(config: &'a Config, name: &str) -> &'a CommitRuleSpec {
    config
        .commits
        .rules
        .iter()
        .find(|rule| rule.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no commit rule {name}"))
}

fn has_task_rule(config: &Config, name: &str) -> bool {
    config
        .tasks
        .rules
        .iter()
        .any(|rule| rule.name.as_deref() == Some(name))
}

fn flip_rule() -> CommitRuleSpec {
    let config = load("extends = [\"mindtape:tasks\"]\n");
    commit_rule(&config, "flip-task-with-its-work").clone()
}

#[test]
fn tweaks_ships_the_task_rule_and_the_commit_rule() {
    let config = load("extends = [\"mindtape:tweaks\"]\n");
    assert!(has_task_rule(&config, "file-tweak-done"));
    let rule = commit_rule(&config, "keep-tweak-to-one-source-file");
    assert_eq!(rule.assertion, r#"count_paths(files, "@source") <= 1"#);
    assert_eq!(config.dicts["source"].values, ["**"]);
}

#[test]
fn tweaks_and_budget_agree_on_the_source_set() {
    let config = load("extends = [\"mindtape:tweaks\", \"mindtape:budget\"]\n");
    assert_eq!(config.dicts["source"].values, ["**"]);
    assert!(has_task_rule(
        &config,
        "cap-judgment-work-at-max-source-files"
    ));
    commit_rule(&config, "keep-tweak-to-one-source-file");
}

#[test]
fn commits_ships_both_commit_rules() {
    let config = load("extends = [\"mindtape:commits\"]\n");
    let changelog = commit_rule(&config, "add-changelog-entry-for-product-change");
    let when = changelog.when.as_deref().unwrap();
    assert!(
        when.contains(r#"count_paths(files, "@product") >= 1"#),
        "{when}"
    );
    assert!(when.contains("fixup|squash|amend"), "{when}");
    assert!(when.contains("Changelog: none"), "{when}");
    assert_eq!(
        changelog.assertion,
        r#"files.any(f => f.contains(regex("^CHANGELOG[.]md$")))"#
    );
    let refs = commit_rule(&config, "start-named-task-in-its-commit");
    assert_eq!(
        refs.assertion,
        r#"staged(status != none and (status.name == "wip" or terminal))"#
    );
    assert_eq!(config.dicts["product"].values, ["**"]);
}

#[test]
fn flip_with_work_reads_the_decision_kind_not_a_tag() {
    let config = load("extends = [\"mindtape:tasks\"]\n");
    let rule = commit_rule(&config, "flip-task-with-its-work");
    assert!(
        rule.assertion.contains(r#"staged(x-kind == "decision")"#),
        "{}",
        rule.assertion
    );
    assert!(!rule.assertion.contains("has_tag"), "{}", rule.assertion);
}

#[test]
fn flip_with_work_admits_a_record_edit() {
    let rule = flip_rule();
    assert!(
        rule.assertion.contains("records-other"),
        "{}",
        rule.assertion
    );
    let message = rule.message.as_deref().unwrap();
    assert!(
        message.contains("decision") && message.contains("milestone"),
        "{message}"
    );
}

#[test]
fn a_projects_product_set_replaces_the_packs() {
    let config = load(
        "extends = [\"mindtape:commits\"]\n\n[dicts.product]\nvalues = [\"crates/**\", \"!**/*_tests.rs\"]\n",
    );
    assert_eq!(
        config.dicts["product"].values,
        ["crates/**", "!**/*_tests.rs"]
    );
}

#[test]
fn every_flagship_pack_adopts_together() {
    let config = load(
        "extends = [\"mindtape:tasks\", \"mindtape:wip-caps\", \"mindtape:budget\", \
         \"mindtape:tweaks\", \"mindtape:commits\"]\n",
    );
    commit_rule(&config, "keep-tweak-to-one-source-file");
    commit_rule(&config, "start-named-task-in-its-commit");
    commit_rule(&config, "flip-task-with-its-work");
}
