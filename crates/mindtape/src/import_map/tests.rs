#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use serde_json::json;
use typst_harvest::HVal;

use super::*;
use crate::config::{Config, parse_config};
use crate::model::canonical::{CanonicalLink, CanonicalNum, CanonicalPriority, CanonicalTask};
use crate::model::numeric::{InputValue, NumValue};
use crate::recur::{CanonicalRecur, CanonicalRule};
use crate::test_support::task_kind;

pub(super) fn canonical(title: &str) -> CanonicalTask {
    CanonicalTask {
        id: "c1".to_owned(),
        title: title.to_owned(),
        ..Default::default()
    }
}

/// Legend `proposed`/`done`, a `backend`-only tag allow-list, an `x-kind`
/// enum of `bug`/`feature`, and a `Summary`-requiring body-header rule. This
/// is the shared fixture for every test that does not need a priority
/// framework.
pub(super) fn config() -> Config {
    parse_config(
        r#"
[[tasks.status]]
value = "proposed"
[[tasks.status]]
value = "done"
terminal = true

[tasks.tags]
allowed = ["backend"]

[tasks.fields.x-kind]
type = { type = "string", enum = ["bug", "feature"] }

[[tasks.body.headers.rules]]
path = ["Summary"]
action = "unique"
"#,
    )
    .unwrap()
}

/// Asserts the report carries a `Violated` entry for `field`.
pub(super) fn assert_violated(mapped: &Mapped, field: &str) {
    assert_violated_with(mapped, field, "");
}

/// Asserts the report carries a `Violated` entry for `field` whose message
/// contains `needle`.
pub(super) fn assert_violated_with(mapped: &Mapped, field: &str, needle: &str) {
    assert!(
        mapped.report.entries.iter().any(|e| e.field == field
            && e.kind == EntryKind::Violated
            && e.message.contains(needle)),
        "no violated `{field}` entry containing {needle:?}: {:?}",
        mapped.report.entries
    );
}

fn strict_ice_config() -> Config {
    parse_config("[tasks.priority]\nmin = 0\nmax = 9\nframework = \"ice\"\nallow-manual = false\n")
        .unwrap()
}

fn ice_inputs(impact: f64, confidence: f64, ease: f64) -> BTreeMap<String, serde_json::Value> {
    BTreeMap::from([
        ("impact".to_owned(), json!(impact)),
        ("confidence".to_owned(), json!(confidence)),
        ("ease".to_owned(), json!(ease)),
    ])
}

// priority

#[test]
fn framework_priority_is_preserved_with_converted_inputs() {
    let mut c = canonical("Ship it");
    c.priority = Some(CanonicalPriority::Framework {
        framework: "ice".to_owned(),
        inputs: ice_inputs(8.0, 0.75, 4.0),
        score: Some(2.0),
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    match mapped.task.priority {
        Some(NumValue::Framework { name, inputs }) => {
            assert_eq!(name, "ice");
            assert_eq!(inputs.get("impact"), Some(&InputValue::Num(8.0)));
            assert_eq!(inputs.get("confidence"), Some(&InputValue::Num(0.75)));
            assert_eq!(inputs.get("ease"), Some(&InputValue::Num(4.0)));
        }
        other => panic!("expected a framework priority, got {other:?}"),
    }
    assert!(
        !mapped.report.has_violations(),
        "unexpected violations: {:?}",
        mapped.report.entries
    );
}

#[test]
fn unknown_priority_framework_is_reported() {
    let mut c = canonical("x");
    c.priority = Some(CanonicalPriority::Framework {
        framework: "nope".to_owned(),
        inputs: BTreeMap::new(),
        score: None,
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_violated_with(&mapped, "priority", "unknown");
}

#[test]
fn priority_input_out_of_bounds_is_reported() {
    let mut c = canonical("x");
    c.priority = Some(CanonicalPriority::Framework {
        framework: "ice".to_owned(),
        inputs: ice_inputs(999.0, 0.5, 5.0),
        score: None,
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_violated(&mapped, "priority");
}

#[test]
fn strict_framework_project_rejects_scalar_priority() {
    let mut c = canonical("x");
    c.priority = Some(CanonicalPriority::Num(5.0));
    let mapped = map_canonical(&c, &strict_ice_config(), &MapOptions::default());
    assert_eq!(mapped.task.priority, Some(NumValue::Num(5.0)));
    assert_violated_with(&mapped, "priority", "manual");
}

// difficulty

#[test]
fn difficulty_out_of_scale_is_reported_but_kept() {
    let mut c = canonical("x");
    c.difficulty = Some(CanonicalNum::Num(999.0));
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.difficulty, Some(NumValue::Num(999.0)));
    assert_violated(&mapped, "difficulty");
}

#[test]
fn difficulty_in_scale_is_clean() {
    let mut c = canonical("x");
    c.difficulty = Some(CanonicalNum::Num(3.0));
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert!(!mapped.report.has_violations());
}

// tags

#[test]
fn out_of_allowlist_tag_is_reported_and_kept_by_default() {
    let mut c = canonical("x");
    c.tags = vec!["backend".to_owned(), "frontend".to_owned()];
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(
        mapped.task.tags,
        vec!["backend".to_owned(), "frontend".to_owned()]
    );
    assert_violated_with(&mapped, "tags", "frontend");
}

#[test]
fn out_of_allowlist_tag_is_dropped_with_option() {
    let mut c = canonical("x");
    c.tags = vec!["backend".to_owned(), "frontend".to_owned()];
    let opts = MapOptions {
        drop_unmapped_tags: true,
        ..MapOptions::default()
    };
    let mapped = map_canonical(&c, &config(), &opts);
    assert_eq!(mapped.task.tags, vec!["backend".to_owned()]);
    assert!(
        mapped
            .report
            .entries
            .iter()
            .any(|e| e.field == "tags" && e.kind == EntryKind::Dropped)
    );
}

// x-kind

/// The mapper carries `x-kind` through untouched. Its enum is a
/// declared-field constraint. The ordinary validator reports it after import.
#[test]
fn out_of_enum_x_kind_reaches_the_task_for_the_validator() {
    let mut c = canonical("x");
    c.extras
        .insert("x-kind".to_owned(), HVal::Str("chore".to_owned()));
    let config = config();
    let mapped = map_canonical(&c, &config, &MapOptions::default());
    assert_eq!(task_kind(&mapped.task), Some("chore"));
    assert!(
        !mapped.report.entries.iter().any(|e| e.field == "x-kind"),
        "the mapper does not re-check a declared field: {:?}",
        mapped.report.entries
    );
    let violations = crate::validate::validate(std::slice::from_ref(&mapped.task), &config);
    assert!(
        violations.iter().any(|v| v.field == "x-kind"),
        "the validator must flag the kind: {violations:?}"
    );
}

#[test]
fn x_kind_in_enum_is_clean() {
    let mut c = canonical("x");
    c.extras
        .insert("x-kind".to_owned(), HVal::Str("bug".to_owned()));
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert!(!mapped.report.has_violations());
}

// body

#[test]
fn empty_body_synthesizes_summary_when_required() {
    let c = canonical("Fix the thing");
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert!(mapped.task.body.starts_with("== Summary"));
    assert!(mapped.task.body.contains("Fix the thing"));
    assert!(
        mapped
            .report
            .entries
            .iter()
            .any(|e| e.field == "body" && e.kind == EntryKind::Defaulted)
    );
}

#[test]
fn empty_body_stays_empty_without_a_summary_rule() {
    let c = canonical("x");
    let mapped = map_canonical(&c, &Config::default(), &MapOptions::default());
    assert_eq!(mapped.task.body, "");
}

#[test]
fn nonempty_body_passes_through_untouched() {
    let mut c = canonical("x");
    c.body = "== Summary\n\nAlready written.".to_owned();
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.body, "== Summary\n\nAlready written.");
    assert!(!mapped.report.entries.iter().any(|e| e.field == "body"));
}

// extras

#[test]
fn extras_carry_declared_x_ns_keys_through() {
    let mut c = canonical("x");
    c.extras.insert(
        "x-speconaut".to_owned(),
        serde_json::from_value(json!({"kind": "story", "count": 3})).unwrap(),
    );
    let mut cfg = config();
    cfg.tasks.fields.insert(
        "x-speconaut".to_owned(),
        crate::config::FieldConfig::default(),
    );
    let mapped = map_canonical(&c, &cfg, &MapOptions::default());
    assert_eq!(mapped.report.carried_extras, vec!["x-speconaut".to_owned()]);
    match mapped.task.extras.get("x-speconaut") {
        Some(HVal::Dict(dict)) => {
            assert_eq!(dict.get("kind"), Some(&HVal::Str("story".to_owned())));
            assert_eq!(dict.get("count"), Some(&HVal::Int(3)));
        }
        other => panic!("expected a dict extra, got {other:?}"),
    }
}

/// The mapper carries an `x-` key no `[tasks.fields]` entry declares with a
/// violation. The add path's declaration check then refuses the record before
/// it files, and the emitted source never reaches disk.
#[test]
fn extras_carry_an_undeclared_x_ns_key_for_the_write_check() {
    let mut c = canonical("x");
    c.extras
        .insert("x-team".to_owned(), HVal::Str("alpha".to_owned()));
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert!(mapped.task.extras.contains_key("x-team"));
    assert_violated_with(&mapped, "extras", "[tasks.fields");
}

/// A retired name is in the allowed set. The mapper carries it, and the add
/// path's retirement door decides whether the status may keep it.
#[test]
fn extras_carry_a_retired_name_for_the_add_door() {
    let mut c = canonical("x");
    c.extras
        .insert("x-old".to_owned(), HVal::Str("v".to_owned()));
    let mut cfg = config();
    cfg.tasks.retired.fields = vec!["x-old".to_owned()];
    let mapped = map_canonical(&c, &cfg, &MapOptions::default());
    assert!(mapped.task.extras.contains_key("x-old"));
    assert!(!mapped.report.has_violations());
}

#[test]
fn extras_reject_keys_missing_the_x_prefix() {
    let mut c = canonical("x");
    c.extras.insert("foo".to_owned(), HVal::Int(1));
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert!(!mapped.task.extras.contains_key("foo"));
    assert_violated(&mapped, "extras");
}

// links / identity

#[test]
fn links_carry_through_unchanged() {
    let mut c = canonical("x");
    c.links.push(CanonicalLink {
        task: "other.typ".to_owned(),
        kind: "depends-on".to_owned(),
        note: None,
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.links.len(), 1);
    assert_eq!(mapped.task.links[0].task, "other.typ");
    assert_eq!(mapped.task.links[0].kind, "depends-on");
}

#[test]
fn recur_carries_through_for_an_every_period() {
    let mut c = canonical("x");
    c.recur = Some(CanonicalRecur {
        rule: CanonicalRule::Period {
            unit: "weeks".to_owned(),
            value: 2,
            on: vec!["mon".to_owned()],
            start: None,
        },
        anchor: Some("due".to_owned()),
        until: None,
        count: None,
        materialize: None,
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.recur, Some(c.recur.unwrap().to_recur()));
}

#[test]
fn recur_carries_through_for_the_rrule_escape_hatch() {
    let mut c = canonical("x");
    c.recur = Some(CanonicalRecur {
        rule: CanonicalRule::Rrule {
            raw: "FREQ=MONTHLY;BYDAY=1MO".to_owned(),
        },
        anchor: None,
        until: None,
        count: None,
        materialize: None,
    });
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.recur, Some(c.recur.unwrap().to_recur()));
}

#[test]
fn absent_recur_maps_to_none() {
    let mapped = map_canonical(&canonical("x"), &config(), &MapOptions::default());
    assert_eq!(mapped.task.recur, None);
}

#[test]
fn mapped_task_carries_the_canonical_id_with_a_placeholder_path() {
    let c = canonical("x");
    let mapped = map_canonical(&c, &config(), &MapOptions::default());
    assert_eq!(mapped.task.id, "c1");
    assert_eq!(mapped.task.file, std::path::PathBuf::new());
}

// stem/slug

#[test]
fn slug_from_title_lowercases_and_collapses() {
    assert_eq!(slug_from_title("Fix Login Bug!!"), "fix-login-bug");
}

#[test]
fn slug_from_title_drops_apostrophes_instead_of_slugging_them() {
    assert_eq!(
        slug_from_title("make a page's active argument an error"),
        "make-a-pages-active-argument-an-error"
    );
    assert_eq!(slug_from_title("Ada’s drills"), "adas-drills");
}

#[test]
fn stem_for_title_defaults_to_bare_slug() {
    let config = Config::default();
    assert_eq!(
        stem_for_title("Fix Login Bug", &config, (2026, 7, 13)).unwrap(),
        "fix-login-bug"
    );
}

#[test]
fn stem_for_title_expands_the_naming_template() {
    let config = parse_config("[tasks.naming]\nstem = \"{date}-{slug}\"\n").unwrap();
    assert_eq!(
        stem_for_title("Fix bug", &config, (2026, 7, 13)).unwrap(),
        "2026-07-13-fix-bug"
    );
}
