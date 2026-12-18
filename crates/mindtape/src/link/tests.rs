#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::{
    Link, LinkKind, LinkRole, LinksConfig, NoteRule, TargetValidator, acyclic_kinds,
    blocking_kinds, default_kinds, kind_names, kind_targets_tasks, parse_links, resolve_kind,
};

/// A custom kind carrying only its name: every other field at its default
/// (unbounded, optional note, non-blocking, acyclic off, no role,
/// `local-task-path`).
fn custom(name: &str) -> LinkKind {
    LinkKind {
        name: name.to_owned(),
        ..LinkKind::default()
    }
}

/// A links config holding exactly `kinds`.
fn with_kinds(kinds: Vec<LinkKind>) -> LinksConfig {
    LinksConfig { kinds }
}

fn dict(pairs: Vec<(&str, HVal)>) -> HVal {
    HVal::Dict(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn edge(task: &str, kind: &str, note: Option<&str>) -> HVal {
    dict(vec![
        ("task", HVal::Str(task.to_owned())),
        ("kind", HVal::Str(kind.to_owned())),
        ("note", note.map_or(HVal::Null, |n| HVal::Str(n.to_owned()))),
    ])
}

/// [`parse_links`] without caring about shape errors. Most tests here feed it
/// a well-shaped array, and shape-error tests call `parse_links` directly.
fn parse(value: Option<&HVal>) -> Vec<super::Link> {
    parse_links(value, &mut Vec::new())
}

/// Assert `link` is the noted `related` edge to `task` the dict fixtures share.
fn assert_noted_related(link: &Link, task: &str) {
    assert_eq!(link.task, task);
    assert_eq!(link.kind, "related");
    assert_eq!(link.note.as_deref(), Some("why"));
}

#[test]
fn parse_links_absent_is_empty() {
    assert_eq!(parse(None), Vec::new());
}

#[test]
fn parse_links_reads_dict_edges() {
    let arr = HVal::Array(vec![
        edge("a.typ", "depends-on", None),
        edge("b.typ", "related", Some("why")),
    ]);
    let links = parse(Some(&arr));
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].task, "a.typ");
    assert_eq!(links[0].kind, "depends-on");
    assert_eq!(links[0].note, None);
    assert_noted_related(&links[1], "b.typ");
}

#[test]
fn parse_links_bare_string_gets_empty_kind() {
    // No helper used: kept (not silently dropped) so validation can flag it as
    // an unknown-kind edge — never a matching configured kind.
    let arr = HVal::Array(vec![HVal::Str("bare.typ".to_owned())]);
    let links = parse(Some(&arr));
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].task, "bare.typ");
    assert_eq!(links[0].kind, "");
}

#[test]
fn parse_links_non_array_reports_shape_error_not_silent_empty() {
    let mut errors = Vec::new();
    let value = HVal::Str("a.typ".to_owned());
    let links = parse_links(Some(&value), &mut errors);
    assert!(links.is_empty());
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, "links");
    assert_eq!(errors[0].message, "expected an array, found a string");
}

#[test]
fn parse_links_flattens_the_array_spelling_of_concatenation() {
    // `links: (edge("depends-on", "a.typ"), edge("depends-on", "b.typ"))` —
    // each edge call returns an array, so the array spelling nests. Every edge
    // survives; the `+` form and this one differ only in source text.
    let arr = HVal::Array(vec![
        HVal::Array(vec![edge("a.typ", "depends-on", None)]),
        HVal::Array(vec![edge("b.typ", "depends-on", None)]),
    ]);
    let mut errors = Vec::new();
    let links = parse_links(Some(&arr), &mut errors);
    assert!(
        errors.is_empty(),
        "the array form is a spelling, not an error"
    );
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].task, "a.typ");
    assert_eq!(links[1].task, "b.typ");
}

#[test]
fn parse_links_keeps_a_nested_entry_mixed_with_a_flat_one() {
    // The partial-loss case: `edge("depends-on", "a.typ") + (edge("depends-on",
    // "b.typ"),)` used to keep exactly one of two edges — half a dependency
    // graph, which is harder to notice than none of it.
    let arr = HVal::Array(vec![
        edge("a.typ", "depends-on", None),
        HVal::Array(vec![HVal::Array(vec![edge(
            "b.typ",
            "related",
            Some("why"),
        )])]),
    ]);
    let mut errors = Vec::new();
    let links = parse_links(Some(&arr), &mut errors);
    assert!(errors.is_empty());
    assert_eq!(links.len(), 2);
    assert_noted_related(&links[1], "b.typ");
}

#[test]
fn parse_links_rejects_an_authored_path_by_position() {
    // `path` is derived from the resolved target, never authored on an edge.
    let spoofed = dict(vec![
        ("task", HVal::Str("a.typ".to_owned())),
        ("kind", HVal::Str("depends-on".to_owned())),
        ("note", HVal::Null),
        ("path", HVal::Str("spoofed.typ".to_owned())),
    ]);
    let arr = HVal::Array(vec![HVal::Array(vec![spoofed])]);
    let mut errors = Vec::new();
    let links = parse_links(Some(&arr), &mut errors);
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].task, "a.typ");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, "links[0][0].path");
    assert!(
        errors[0].message.contains("derived"),
        "{}",
        errors[0].message
    );
}

#[test]
fn parse_links_reports_a_non_edge_entry_by_position() {
    // Neither an edge nor a nest: the drop that flattening must not re-hide.
    let arr = HVal::Array(vec![
        edge("a.typ", "depends-on", None),
        HVal::Array(vec![HVal::Int(42)]),
    ]);
    let mut errors = Vec::new();
    let links = parse_links(Some(&arr), &mut errors);
    assert_eq!(links.len(), 1);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, "links[1][0]");
    assert_eq!(
        errors[0].message,
        "expected an edge like edge(\"depends-on\", \"other.typ\"), found a number"
    );
}

#[test]
fn parse_links_empty_nest_contributes_nothing_and_reports_nothing() {
    let arr = HVal::Array(vec![HVal::Array(Vec::new())]);
    let mut errors = Vec::new();
    assert!(parse_links(Some(&arr), &mut errors).is_empty());
    assert!(errors.is_empty());
}

#[test]
fn parse_links_excludes_history_pointers() {
    let arr = HVal::Array(vec![
        edge(
            "swh:1:rev:0123456789abcdef0123456789abcdef01234567;path=tasks/gone.typ",
            "depends-on",
            None,
        ),
        edge("live.typ", "depends-on", None),
    ]);
    let links = parse(Some(&arr));
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].task, "live.typ");
}

#[test]
fn default_pack_declares_the_six_default_kinds_in_order() {
    let names: Vec<&str> = default_kinds().iter().map(|k| k.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "depends-on",
            "parent",
            "recurred-from",
            "supersedes",
            "duplicates",
            "related",
        ]
    );
}

#[test]
fn default_pack_carries_each_default_kinds_rules_and_role() {
    let by_name = |name: &str| {
        default_kinds()
            .iter()
            .find(|kind| kind.name == name)
            .unwrap_or_else(|| panic!("{name} should be a default kind"))
    };

    let depends = by_name("depends-on");
    assert!(depends.blocking && depends.acyclic);
    assert_eq!(depends.max, None);
    assert_eq!(depends.role, None);
    assert_eq!(depends.note, NoteRule::Optional);

    let parent = by_name("parent");
    assert_eq!(parent.max, Some(1));
    assert!(!parent.blocking && parent.acyclic);
    assert_eq!(parent.role, Some(LinkRole::Hierarchy));

    let recurred = by_name("recurred-from");
    assert_eq!(recurred.max, Some(1));
    assert!(!recurred.blocking && !recurred.acyclic);
    assert_eq!(recurred.role, Some(LinkRole::Recurrence));

    for name in ["supersedes", "duplicates"] {
        let kind = by_name(name);
        assert!(!kind.blocking && !kind.acyclic, "{name}");
        assert_eq!(kind.role, None);
        assert_eq!(kind.note, NoteRule::Optional);
    }
    let related = by_name("related");
    assert_eq!(related.note, NoteRule::Required);
    assert!(!related.blocking && !related.acyclic);
    assert_eq!(related.role, None);
}

#[test]
fn omitted_kinds_keep_the_defaults_while_an_empty_list_leaves_none() {
    let omitted: LinksConfig = toml::from_str("").unwrap();
    assert_eq!(omitted.kinds, default_kinds());
    let explicit: LinksConfig = toml::from_str("kinds = []").unwrap();
    assert!(explicit.kinds.is_empty());
    assert!(LinksConfig::default().kinds == default_kinds());
}

#[test]
fn a_declared_kinds_list_replaces_the_defaults_whole() {
    let config: LinksConfig =
        toml::from_str("kinds = [{ name = \"epic\", role = \"hierarchy\" }]").unwrap();
    assert_eq!(config.kinds.len(), 1);
    assert_eq!(config.kinds[0].name, "epic");
    assert_eq!(config.kinds[0].role, Some(LinkRole::Hierarchy));
    assert!(!config.kinds[0].blocking);
    assert!(!config.kinds[0].acyclic);
    assert!(resolve_kind("depends-on", &config).is_none());
    assert!(resolve_kind("epic", &config).is_some());
}

#[test]
fn role_spellings_round_trip() {
    for (role, spelling) in [
        (LinkRole::Hierarchy, "hierarchy"),
        (LinkRole::Recurrence, "recurrence"),
    ] {
        let config: LinksConfig = toml::from_str(&format!(
            "kinds = [{{ name = \"k\", role = \"{spelling}\" }}]"
        ))
        .unwrap();
        assert_eq!(config.kinds[0].role, Some(role));
        let text = toml::to_string(&config).unwrap();
        let reparsed: LinksConfig = toml::from_str(&text).unwrap();
        assert_eq!(reparsed, config);
    }
}

#[test]
fn kind_names_lists_configured_kinds_once_in_order() {
    // A duplicate custom name must not add a second copy: the enumeration is
    // the candidate set a writer suggests, and a repeated kind there is noise.
    let config = with_kinds(vec![custom("depends-on"), custom("gates"), custom("gates")]);
    assert_eq!(kind_names(&config), vec!["depends-on", "gates"]);
    assert!(kind_names(&with_kinds(Vec::new())).is_empty());
}

#[test]
fn resolve_kind_finds_every_default_kind() {
    let config = LinksConfig::default();
    for name in [
        "depends-on",
        "parent",
        "recurred-from",
        "supersedes",
        "duplicates",
        "related",
    ] {
        assert!(
            resolve_kind(name, &config).is_some(),
            "{name} should resolve"
        );
    }
}

#[test]
fn resolve_kind_unknown_is_none() {
    let config = LinksConfig::default();
    assert!(resolve_kind("bogus", &config).is_none());
    assert!(resolve_kind("bogus", &with_kinds(Vec::new())).is_none());
}

#[test]
fn resolve_kind_finds_custom_config_kind() {
    let config = with_kinds(vec![custom("blocks-release")]);
    let rule = resolve_kind("blocks-release", &config).expect("custom kind resolves");
    assert_eq!(rule.max, None);
    assert!(resolve_kind("depends-on", &config).is_none());
}

#[test]
fn a_same_named_kind_overrides_the_default_rules() {
    // The configured `parent` replaces the default's rule: an unbounded custom
    // entry wins, and restating defaults is how a project keeps them.
    let override_config = with_kinds(vec![custom("parent")]);
    let rule = resolve_kind("parent", &override_config).unwrap();
    assert_eq!(rule.max, None);
    assert!(!rule.acyclic);
    let restated = with_kinds(vec![LinkKind {
        max: Some(1),
        acyclic: true,
        role: Some(LinkRole::Hierarchy),
        ..custom("parent")
    }]);
    let rule = resolve_kind("parent", &restated).unwrap();
    assert_eq!(rule.max, Some(1));
    assert!(rule.acyclic);
}

#[test]
fn blocking_kinds_follows_the_configured_flag() {
    assert_eq!(blocking_kinds(&LinksConfig::default()), vec!["depends-on"]);
    assert!(blocking_kinds(&with_kinds(Vec::new())).is_empty());
    let config = with_kinds(vec![
        LinkKind {
            blocking: true,
            ..custom("needs")
        },
        custom("gates"),
    ]);
    assert_eq!(blocking_kinds(&config), vec!["needs"]);
    let turned_off = with_kinds(vec![LinkKind {
        name: "depends-on".to_owned(),
        ..LinkKind::default()
    }]);
    assert!(blocking_kinds(&turned_off).is_empty());
}

#[test]
fn acyclic_kinds_follows_the_configured_flag() {
    let defaults = LinksConfig::default();
    let kinds = acyclic_kinds(&defaults);
    assert!(kinds.contains(&"depends-on"));
    assert!(kinds.contains(&"parent"));
    assert_eq!(kinds.len(), 2);
    assert!(acyclic_kinds(&with_kinds(Vec::new())).is_empty());
    let config = with_kinds(vec![LinkKind {
        acyclic: true,
        ..custom("gates")
    }]);
    assert_eq!(acyclic_kinds(&config), vec!["gates"]);
}

/// A kind pointing outside the backlog takes no part in the task graph, even
/// when it opts into `blocking`/`acyclic`: those flags describe task↔task
/// edges, and this kind has none.
#[test]
fn external_kind_never_blocks_or_gates_cycles() {
    let config = with_kinds(vec![LinkKind {
        blocking: true,
        acyclic: true,
        validate: TargetValidator::Url,
        ..custom("discharged-by")
    }]);
    assert!(blocking_kinds(&config).is_empty());
    assert!(acyclic_kinds(&config).is_empty());
}

#[test]
fn kind_targets_tasks_reads_the_validate_axis() {
    let config = with_kinds(vec![
        custom("local"),
        LinkKind {
            validate: TargetValidator::GitSha,
            ..custom("commit")
        },
    ]);
    // An unknown kind is treated as one so it still reports unresolved rather
    // than skipping resolution.
    assert!(kind_targets_tasks("depends-on", &LinksConfig::default()));
    assert!(kind_targets_tasks("bogus", &config));
    assert!(kind_targets_tasks("local", &config));
    assert!(!kind_targets_tasks("commit", &config));
}

/// The default `validate` is `local-task-path`, so a config written before the
/// field existed keeps every kind in the task graph.
#[test]
fn custom_kind_defaults_to_local_task_path() {
    assert_eq!(
        LinkKind::default().validate,
        TargetValidator::LocalTaskPath,
        "an omitted `validate` must keep today's behaviour"
    );
    assert!(LinkKind::default().validate.targets_tasks());
    assert_eq!(LinkKind::default().note, NoteRule::Optional);
    assert_eq!(LinkKind::default().role, None);
}

#[test]
#[should_panic(expected = "the embedded config floor is invalid")]
fn a_missing_embedded_pack_must_not_silently_disable_links() {
    super::kinds::load_default_kinds("");
}

#[test]
fn repeated_kind_does_not_override_the_first_rule_in_an_unvalidated_list() {
    let mut later = custom("needs");
    later.blocking = true;
    assert!(blocking_kinds(&with_kinds(vec![custom("needs"), later])).is_empty());
}
