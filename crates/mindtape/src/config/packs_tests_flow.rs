//! The `mindtape:flow` and `mindtape:ice` packs, loaded through the real
//! registry. They cover the status legend with its edges, the
//! `review-stale-task-before-starting` gate and its `days` parameter, and the
//! ICE priority. The ICE tests read the record its score reads, the formula
//! collector, the bands its display names, and the floor's scale it leaves in
//! place. A project's own legend replaces the pack's whole. How a flip moves
//! through the graph is the CLI tests' business (`flow_pack_e2e.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;

use super::tests_budget::load;
use crate::config::layers::load_config_layered_from;
use crate::config::status::LegendEntry;
use crate::config::{CollectorQuery, Config, Requirement, Shape};
use crate::test_support::home_and_project;

fn legend(config: &Config) -> &[LegendEntry] {
    &config.tasks.status.entries
}

fn entry<'a>(config: &'a Config, value: &str) -> &'a LegendEntry {
    legend(config)
        .iter()
        .find(|entry| entry.value == value)
        .unwrap()
}

fn values(config: &Config) -> Vec<&str> {
    legend(config)
        .iter()
        .map(|entry| entry.value.as_str())
        .collect()
}

#[test]
fn flow_restates_the_six_statuses_with_their_edges() {
    let config = load("extends = [\"mindtape:flow\"]\n");
    assert_eq!(
        values(&config),
        ["proposed", "accepted", "wip", "done", "cancelled", "failed"]
    );
    let edges: [(&str, &[&str]); 6] = [
        ("proposed", &["accepted", "wip", "cancelled"]),
        ("accepted", &["wip", "cancelled"]),
        ("wip", &["done", "failed", "accepted"]),
        ("done", &["wip", "cancelled", "failed"]),
        ("cancelled", &[]),
        ("failed", &["wip"]),
    ];
    for (value, to) in edges {
        assert_eq!(entry(&config, value).to, to, "{value}");
    }
    for (value, unblocked) in [("wip", true), ("done", true), ("accepted", false)] {
        assert_eq!(entry(&config, value).unblocked, unblocked, "{value}");
    }
    assert_eq!(entry(&config, "wip").glyph.as_deref(), Some("🔨"));
}

#[test]
fn flow_ships_the_stale_gate_at_thirty_days() {
    let config = load("extends = [\"mindtape:flow\"]\n");
    let hook = &config.on.flip[0];
    assert_eq!(
        hook.name.as_deref(),
        Some("review-stale-task-before-starting")
    );
    assert_eq!(hook.when, r#"into("wip") && stale(30)"#);
    assert!(hook.actions[0].gate);
    assert!(hook.actions[0].run.is_none());
}

#[test]
fn flow_takes_the_stale_days_as_a_parameter() {
    let config = load("extends = [{ pack = \"mindtape:flow\", with = { days = 7 } }]\n");
    assert_eq!(config.on.flip[0].when, r#"into("wip") && stale(7)"#);
}

#[test]
fn a_projects_own_legend_replaces_the_flow_legend_whole() {
    let config = load(
        "extends = [\"mindtape:flow\"]\n\n[[tasks.status]]\nvalue = \"open\"\n\n\
         [[tasks.status]]\nvalue = \"wip\"\n\n\
         [[tasks.status]]\nvalue = \"closed\"\nterminal = true\n",
    );
    assert_eq!(values(&config), ["open", "wip", "closed"]);
    assert!(entry(&config, "open").to.is_empty());
}

#[test]
fn a_legend_without_wip_leaves_the_stale_gate_naming_a_status_it_lacks() {
    let own = "extends = [\"mindtape:flow\"]\n\n[[tasks.status]]\nvalue = \"open\"\n";
    let (_tmp, home, project) = home_and_project();
    std::fs::write(project.join(".mindtape").join("config.toml"), own).unwrap();
    let err = load_config_layered_from(&project, Some(&home), None).unwrap_err();
    assert!(err.to_string().contains("unknown status: 'wip'"), "{err}");
    let disabled = format!("disable = [\"review-stale-task-before-starting\"]\n{own}");
    assert!(load(&disabled).on.flip.is_empty());
}

#[test]
fn ice_sets_the_framework_over_the_floors_scale_and_bands() {
    let config = load("extends = [\"mindtape:ice\"]\n");
    let priority = &config.tasks.priority;
    assert_eq!(priority.framework.as_deref(), Some("ice"));
    assert!(!priority.allow_manual);
    assert_eq!(priority.field.example, Some(3.0));
    assert_eq!((priority.field.min, priority.field.max), (0.0, 9.0));
    let labels: Vec<_> = priority
        .field
        .bands
        .iter()
        .map(|band| band.label.as_str())
        .collect();
    assert_eq!(labels, ["low", "normal", "high"]);
}

#[test]
fn ice_declares_the_record_its_score_reads() {
    let config = load("extends = [\"mindtape:ice\"]\n");
    let field = &config.tasks.fields["x-priority"];
    assert_eq!(field.required, Requirement::Expr("!terminal".to_owned()));
    assert_eq!(field.examples.len(), 1);
    let Shape::Record(record, _) = field.ty.ty() else {
        panic!("x-priority is a record");
    };
    let leaves: Vec<(&str, serde_json::Value)> = record
        .properties()
        .iter()
        .map(|(name, shape)| (name.as_str(), shape.to_schema()))
        .collect();
    assert_eq!(
        leaves,
        [
            (
                "confidence",
                json!({ "type": "number", "minimum": 0, "maximum": 1 })
            ),
            (
                "ease",
                json!({ "type": "integer", "minimum": 1, "maximum": 10 })
            ),
            (
                "impact",
                json!({ "type": "integer", "minimum": 1, "maximum": 10 })
            ),
        ]
    );
}

#[test]
fn ice_scores_the_record_and_names_the_bands() {
    let config = load("extends = [\"mindtape:ice\"]\n");
    let collector = config
        .tasks
        .collectors
        .iter()
        .find(|collector| collector.name == "priority")
        .unwrap();
    assert_eq!(collector.when.as_deref(), Some("!terminal"));
    let CollectorQuery::Formula(query) = &collector.query else {
        panic!("a formula query");
    };
    assert_eq!(query.formula, "round(impact * confidence * ease * 0.09)");
    assert_eq!(query.field, "x-priority");
    assert_eq!(
        collector.returns.to_schema(),
        json!({ "type": "integer", "minimum": 0, "maximum": 9 })
    );
    let shown: Vec<(&str, &str, Option<&str>)> = collector
        .display
        .iter()
        .map(|rule| {
            (
                rule.when.as_deref().unwrap_or_default(),
                rule.value.as_str(),
                rule.color.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("value <= 2", "🟢 low", Some("green")),
            ("value <= 6", "🟡 normal", Some("yellow")),
            ("value <= 9", "🔴 high", Some("red")),
        ]
    );
}

#[test]
fn the_packs_adopt_beside_the_tasks_pack() {
    let config = load("extends = [\"mindtape:tasks\", \"mindtape:flow\", \"mindtape:ice\"]\n");
    assert_eq!(config.on.flip.len(), 1);
    assert_eq!(config.tasks.priority.framework.as_deref(), Some("ice"));
}
