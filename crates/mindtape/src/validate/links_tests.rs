#![allow(clippy::unwrap_used)]

use super::check_all;
use crate::config::{Config, parse_config};
use crate::link::{Link, LinkKind, NoteRule};
use crate::model::Task;
use crate::test_support::{bare_task, linked_task};
use crate::validate::Violation;
use crate::validate::tests::{flags, on_field};
use crate::validate::violation::ViolationKind;

pub(super) fn edge(target: &str, kind: &str) -> Link {
    Link {
        task: target.to_owned(),
        kind: kind.to_owned(),
        note: None,
    }
}

pub(super) fn noted(target: &str, kind: &str, note: &str) -> Link {
    Link {
        note: Some(note.to_owned()),
        ..edge(target, kind)
    }
}

pub(super) fn check(tasks: &[Task], config: &Config) -> Vec<Violation> {
    let mut out = Vec::new();
    check_all(tasks, config, &mut out);
    out
}

/// The violations from checking `a` with `a_links` plus a bare `b` under
/// `config`.
pub(super) fn check_a_to_b(a_links: Vec<Link>, config: &Config) -> Vec<Violation> {
    check(&[linked_task("a", a_links), bare_task("b")], config)
}

/// The violations from checking `a` with `a_links` plus bare `b` and `extra`.
fn check_a_b_extra(a_links: Vec<Link>, config: &Config) -> Vec<Violation> {
    check(
        &[
            linked_task("a", a_links),
            bare_task("b"),
            bare_task("extra"),
        ],
        config,
    )
}

/// The violations a two-task project earns: `a` carrying `a_links` and `b`
/// carrying `b_links`, checked against the default config.
fn check_pair(a_links: Vec<Link>, b_links: Vec<Link>) -> Vec<Violation> {
    check(
        &[linked_task("a", a_links), linked_task("b", b_links)],
        &Config::default(),
    )
}

/// Assert `violations` flags `field` with a message naming `needle`.
fn assert_flags(violations: &[Violation], field: &str, needle: &str) {
    assert!(flags(violations, field, needle), "got {violations:?}");
}

#[test]
fn resolves_known_edge() {
    let violations = check_pair(vec![edge("b.typ", "depends-on")], vec![]);
    assert!(violations.is_empty(), "got {violations:?}");
}

#[test]
fn flags_unresolved_edge_target() {
    let a = linked_task("a", vec![edge("missing.typ", "depends-on")]);
    let violations = check(&[a], &Config::default());
    assert_flags(&violations, "depends-on", "not found");
}

#[test]
fn names_only_an_unresolved_target_as_unresolved() {
    let violations = check_pair(
        vec![edge("missing.typ", "depends-on"), edge("b.typ", "")],
        vec![],
    );
    let unresolved: Vec<_> = violations
        .iter()
        .filter(|v| super::is_unresolved(v))
        .collect();
    assert_eq!(unresolved.len(), 1, "{violations:?}");
    assert!(
        unresolved
            .first()
            .is_some_and(|v| v.message.contains("missing.typ"))
    );
    assert!(violations.len() > 1, "{violations:?}");
}

#[test]
fn is_unresolved_reads_the_kind_and_ignores_the_wording() {
    let a = linked_task("a", vec![edge("missing.typ", "depends-on")]);
    let mut unresolved = check(&[a], &Config::default())
        .into_iter()
        .find(|v| v.field == "depends-on")
        .unwrap();
    assert_eq!(unresolved.kind, ViolationKind::UnresolvedLink);
    unresolved.message = "the target is gone".to_owned();
    assert!(super::is_unresolved(&unresolved));
    // The same words under another kind are not an unresolved target.
    unresolved.kind = ViolationKind::Other;
    unresolved.message = "link target `x.typ` not found".to_owned();
    assert!(!super::is_unresolved(&unresolved));
}

#[test]
fn flags_bare_string_edge_as_unknown_kind() {
    // No helper used: `kind` is empty, so it never matches a configured kind —
    // the escape-hatch rule requires intent be explicit.
    let violations = check_pair(vec![edge("b.typ", "")], vec![]);
    assert_flags(&violations, "links", "has no kind");
}

#[test]
fn flags_unknown_kind_name() {
    let violations = check_pair(vec![edge("b.typ", "blocks")], vec![]);
    assert_flags(&violations, "blocks", "not a configured link kind");
}

#[test]
fn parent_cardinality_one_rejects_two_parents() {
    let violations = check_a_b_extra(
        vec![edge("b.typ", "parent"), edge("extra.typ", "parent")],
        &Config::default(),
    );
    assert_flags(&violations, "parent", "at most 1");
}

#[test]
fn single_parent_is_clean() {
    let violations = check_pair(vec![edge("b.typ", "parent")], vec![]);
    assert!(!on_field(&violations, "parent"));
}

#[test]
fn depends_on_has_no_cardinality_cap() {
    let violations = check_a_b_extra(
        vec![edge("b.typ", "depends-on"), edge("extra.typ", "depends-on")],
        &Config::default(),
    );
    assert!(!on_field(&violations, "depends-on"));
}

#[test]
fn related_requires_a_note() {
    let violations = check_pair(vec![edge("b.typ", "related")], vec![]);
    assert_flags(&violations, "related", "requires a note");
}

#[test]
fn related_with_note_is_clean() {
    let violations = check_pair(vec![noted("b.typ", "related", "why it matters")], vec![]);
    assert!(!on_field(&violations, "related"));
}

#[test]
fn related_with_blank_note_still_fails() {
    let violations = check_pair(vec![noted("b.typ", "related", "   ")], vec![]);
    assert_flags(&violations, "related", "requires a note");
}

pub(super) fn config_with_custom_kind(kind: LinkKind) -> Config {
    let mut config = Config::default();
    config.tasks.links.kinds = vec![kind];
    config
}

#[test]
fn custom_config_kind_resolves() {
    let config = config_with_custom_kind(LinkKind {
        name: "blocks-release".to_owned(),
        ..LinkKind::default()
    });
    let a = linked_task("a", vec![edge("b.typ", "blocks-release")]);
    let b = bare_task("b");
    let violations = check(&[a, b], &config);
    assert!(violations.is_empty(), "got {violations:?}");
}

#[test]
fn a_same_named_kind_overrides_the_default_cardinality() {
    // A config entry named `parent` replaces the default rule: the custom entry
    // declares no max, so two parents pass. Restating the cap restores it.
    let unbounded = config_with_custom_kind(LinkKind {
        name: "parent".to_owned(),
        ..LinkKind::default()
    });
    let tasks = |config: &Config| {
        let a = linked_task(
            "a",
            vec![edge("b.typ", "parent"), edge("extra.typ", "parent")],
        );
        check(&[a, bare_task("b"), bare_task("extra")], config)
    };
    assert!(!on_field(&tasks(&unbounded), "parent"));
    let capped = parse_config("[[tasks.links.kinds]]\nname = \"parent\"\nmax = 1\n").unwrap();
    assert!(flags(&tasks(&capped), "parent", "at most 1"));
}

#[test]
fn flags_depends_on_cycle() {
    let violations = check_pair(
        vec![edge("b.typ", "depends-on")],
        vec![edge("a.typ", "depends-on")],
    );
    assert_flags(&violations, "depends-on", "cycle");
}

#[test]
fn flags_parent_cycle_separately_from_depends_on() {
    let violations = check_pair(vec![edge("b.typ", "parent")], vec![edge("a.typ", "parent")]);
    assert_flags(&violations, "parent", "cycle");
}

#[test]
fn parent_and_depends_on_cycles_are_independent() {
    // a depends-on b (fine, no cycle there) but a<->b both declare each other
    // as parent: only the parent cycle should be flagged.
    let violations = check_pair(
        vec![edge("b.typ", "depends-on"), edge("b.typ", "parent")],
        vec![edge("a.typ", "parent")],
    );
    assert!(!on_field(&violations, "depends-on"));
    assert!(on_field(&violations, "parent"));
}

#[test]
fn recurred_from_cardinality_one_rejects_two() {
    let violations = check_a_b_extra(
        vec![
            edge("b.typ", "recurred-from"),
            edge("extra.typ", "recurred-from"),
        ],
        &Config::default(),
    );
    assert_flags(&violations, "recurred-from", "at most 1");
}

#[test]
fn declaring_kinds_replaces_the_defaults_whole() {
    // Explicit `[[tasks.links.kinds]]` entries replace the default pack rather
    // than adding to it: `related` no longer resolves, and `blocks-release` does.
    let config = parse_config("[[tasks.links.kinds]]\nname = \"blocks-release\"\n").unwrap();
    let violations = check_a_to_b(vec![edge("b.typ", "related")], &config);
    assert_flags(&violations, "related", "not a configured link kind");
    assert!(
        !violations
            .iter()
            .any(|v| v.message.contains("requires a note"))
    );
    let ok = linked_task("a", vec![edge("b.typ", "blocks-release")]);
    assert!(check(&[ok, bare_task("b")], &config).is_empty());
}

/// The config declaring `no-notes-allowed` with a forbidden note rule.
fn forbidden_kind_config() -> Config {
    config_with_custom_kind(LinkKind {
        name: "no-notes-allowed".to_owned(),
        note: NoteRule::Forbidden,
        ..LinkKind::default()
    })
}

#[test]
fn forbidden_kind_without_note_is_clean() {
    let violations = check_a_to_b(
        vec![edge("b.typ", "no-notes-allowed")],
        &forbidden_kind_config(),
    );
    assert!(!on_field(&violations, "no-notes-allowed"));
}

#[test]
fn forbidden_kind_with_note_is_flagged() {
    let violations = check_a_to_b(
        vec![noted("b.typ", "no-notes-allowed", "some note")],
        &forbidden_kind_config(),
    );
    assert_flags(&violations, "no-notes-allowed", "must not carry a note");
}

#[test]
fn flags_a_blocked_task_sitting_in_an_unblocked_status() {
    use crate::test_support::{dep_config, dep_task};
    // `unblocked = true` lands on `done`, the last entry dep_config writes.
    let config = dep_config("unblocked = true\n");
    let tasks = [
        dep_task("open", "wip", &[]),
        dep_task("closed", "done", &["open.typ"]),
        dep_task("free", "done", &[]),
        dep_task("working", "wip", &["open.typ"]),
    ];
    let violations = check(&tasks, &config);
    assert_eq!(
        crate::test_support::violation_triples(&violations),
        [(
            "closed",
            "status",
            "`done` requires an unblocked task; waits on: open (wip)"
        )]
    );
    assert_eq!(
        violations.first().map(|v| v.severity),
        Some(crate::Severity::Warn)
    );
    assert!(check(&tasks, &dep_config("")).is_empty());
}
