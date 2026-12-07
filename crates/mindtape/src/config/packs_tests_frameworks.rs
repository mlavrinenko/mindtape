//! The four framework packs: `mindtape:rice`, `mindtape:wsjf`,
//! `mindtape:eisenhower` and `mindtape:moscow`, loaded through the real
//! registry. Each carries the same practice as `mindtape:ice`: the `x-priority`
//! record its score reads, the `priority` formula collector, the bands its
//! `display` names, and the `[tasks.priority]` table the core keeps until
//! `cut-priority-from-the-core`. The tests read the record's leaves, the
//! formula, the bands, and the score the pack's own `examples` entry produces.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::json;
use typst_harvest::HVal;

use super::tests_budget::load;
use crate::config::{CollectorQuery, Config, Requirement, Shape};
use crate::model::Task;
use crate::model::fields::FieldValue;

/// A bounded integer leaf, as the pack's `type` spells it.
const INT_0_10: &str = r#"{"type": "integer", "minimum": 0, "maximum": 10}"#;
/// A bounded integer leaf, as the pack's `type` spells it.
const INT_1_10: &str = r#"{"type": "integer", "minimum": 1, "maximum": 10}"#;
/// A bounded integer leaf, as the pack's `type` spells it.
const INT_1_5: &str = r#"{"type": "integer", "minimum": 1, "maximum": 5}"#;
/// A bounded fractional leaf, as the pack's `type` spells it.
const NUMBER_0_1: &str = r#"{"type": "number", "minimum": 0, "maximum": 1}"#;
/// A boolean leaf, as the pack's `type` spells it.
const BOOLEAN: &str = r#"{"type": "boolean"}"#;
/// The `MoSCoW` level leaf, as the pack's `type` spells it.
const LEVEL: &str = r#"{"type": "string", "enum": ["must", "should", "could", "wont"]}"#;

/// The three bands a scalar score falls in, shared by `rice` and `wsjf`.
const SCALAR_BANDS: &[(&str, &str, &str)] = &[
    ("value <= 2", "🟢 low", "green"),
    ("value <= 6", "🟡 normal", "yellow"),
    ("value <= 9", "🔴 high", "red"),
];

/// One framework pack and the facts every test reads off it.
struct Pack {
    /// The pack's name under `mindtape:`.
    name: &'static str,
    /// The framework `[tasks.priority]` activates.
    framework: &'static str,
    /// The expression the `priority` collector evaluates.
    formula: &'static str,
    /// The record's leaves, as the schema spells them, in the order a
    /// `BTreeMap` reads them.
    leaves: &'static [(&'static str, &'static str)],
    /// The `(when, value, color)` of each display rule, in order.
    bands: &'static [(&'static str, &'static str, &'static str)],
    /// The score the pack's own `examples` entry produces.
    score: i64,
    /// The label the first matching display rule shows for that score.
    band: &'static str,
}

const PACKS: [Pack; 4] = [
    Pack {
        name: "rice",
        framework: "rice",
        formula: "round(reach * impact * confidence / effort * 0.18)",
        leaves: &[
            ("confidence", NUMBER_0_1),
            ("effort", INT_1_10),
            ("impact", INT_1_5),
            ("reach", INT_0_10),
        ],
        bands: SCALAR_BANDS,
        score: 0,
        band: "🟢 low",
    },
    Pack {
        name: "wsjf",
        framework: "wsjf",
        formula: "round(cost_of_delay / job_size * 0.9)",
        leaves: &[("cost_of_delay", INT_0_10), ("job_size", INT_1_10)],
        bands: SCALAR_BANDS,
        score: 4,
        band: "🟡 normal",
    },
    Pack {
        name: "eisenhower",
        framework: "eisenhower",
        formula: "if(urgent && important, 9, if(important, 6, if(urgent, 3, 0)))",
        leaves: &[("important", BOOLEAN), ("urgent", BOOLEAN)],
        bands: &[
            ("value == 9", "🔥 do", "red"),
            ("value == 6", "📅 schedule", "yellow"),
            ("value == 3", "🤝 delegate", "cyan"),
            ("value == 0", "🗑 delete", "green"),
        ],
        score: 9,
        band: "🔥 do",
    },
    Pack {
        name: "moscow",
        framework: "moscow",
        formula: "if(level == \"must\", 9, if(level == \"should\", 6, if(level == \"could\", 3, 0)))",
        leaves: &[("level", LEVEL)],
        bands: &[
            ("value == 9", "🔴 must", "red"),
            ("value == 6", "🟠 should", "yellow"),
            ("value == 3", "🟡 could", "cyan"),
            ("value == 0", "⚪ won't", "green"),
        ],
        score: 9,
        band: "🔴 must",
    },
];

/// The config one pack's `extends` line resolves.
fn config(pack: &Pack) -> Config {
    load(&format!("extends = [\"mindtape:{}\"]\n", pack.name))
}

/// The `priority` collector `config` declares.
fn collector(config: &Config) -> &crate::config::CollectorSpec {
    config
        .tasks
        .collectors
        .iter()
        .find(|collector| collector.name == "priority")
        .unwrap()
}

#[test]
fn each_framework_pack_sets_its_framework_over_the_floors_scale() {
    for pack in &PACKS {
        let config = config(pack);
        let priority = &config.tasks.priority;
        assert_eq!(
            priority.framework.as_deref(),
            Some(pack.framework),
            "{}",
            pack.name
        );
        assert!(!priority.allow_manual, "{}", pack.name);
        assert_eq!(
            priority.field.required,
            Requirement::Expr("!terminal".to_owned()),
            "{}",
            pack.name
        );
        assert_eq!(priority.field.example, Some(3.0), "{}", pack.name);
        assert_eq!(
            (priority.field.min, priority.field.max),
            (0.0, 9.0),
            "{}",
            pack.name
        );
    }
}

#[test]
fn each_framework_pack_declares_the_record_its_score_reads() {
    for pack in &PACKS {
        let config = config(pack);
        let field = &config.tasks.fields["x-priority"];
        assert_eq!(
            field.required,
            Requirement::Expr("!terminal".to_owned()),
            "{}",
            pack.name
        );
        assert_eq!(field.examples.len(), 1, "{}", pack.name);
        let Shape::Record(record, _) = field.ty.ty() else {
            panic!("{}: x-priority is a record", pack.name);
        };
        let leaves: Vec<(&str, serde_json::Value)> = record
            .properties()
            .iter()
            .map(|(name, shape)| (name.as_str(), shape.to_schema()))
            .collect();
        let expected: Vec<(&str, serde_json::Value)> = pack
            .leaves
            .iter()
            .map(|(name, schema)| (*name, serde_json::from_str(schema).unwrap()))
            .collect();
        assert_eq!(leaves, expected, "{}", pack.name);
    }
}

#[test]
fn each_framework_pack_scores_the_record_and_names_the_bands() {
    for pack in &PACKS {
        let config = config(pack);
        let collector = collector(&config);
        assert_eq!(
            collector.when.as_deref(),
            Some("!terminal"),
            "{}",
            pack.name
        );
        let CollectorQuery::Formula(query) = &collector.query else {
            panic!("{}: a formula query", pack.name);
        };
        assert_eq!(query.formula, pack.formula, "{}", pack.name);
        assert_eq!(query.field, "x-priority", "{}", pack.name);
        assert_eq!(
            collector.returns.to_schema(),
            json!({ "type": "integer", "minimum": 0, "maximum": 9 }),
            "{}",
            pack.name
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
        let expected: Vec<(&str, &str, Option<&str>)> = pack
            .bands
            .iter()
            .map(|(when, value, color)| (*when, *value, Some(*color)))
            .collect();
        assert_eq!(shown, expected, "{}", pack.name);
    }
}

#[test]
fn each_framework_pack_scores_its_example() {
    for pack in &PACKS {
        let config = config(pack);
        let example = config.tasks.fields["x-priority"].examples[0].to_hval();
        let mut task = Task {
            id: "t".to_owned(),
            ..Task::default()
        };
        task.extras.insert("x-priority".to_owned(), example);
        let mut tasks = vec![task];
        crate::collect::annotate(&mut tasks, &config);
        assert_eq!(
            tasks[0].derived["priority"],
            HVal::Int(pack.score),
            "{}",
            pack.name
        );
        #[allow(clippy::cast_precision_loss)]
        let value = FieldValue::Num(pack.score as f64);
        let band = collector(&config).display_for(&value).unwrap();
        assert_eq!(band.value, pack.band, "{}", pack.name);
    }
}

#[test]
fn each_framework_pack_adopts_beside_the_tasks_pack() {
    for pack in &PACKS {
        let config = load(&format!(
            "extends = [\"mindtape:tasks\", \"mindtape:{}\"]\n",
            pack.name
        ));
        assert_eq!(
            config.tasks.priority.framework.as_deref(),
            Some(pack.framework),
            "{}",
            pack.name
        );
        assert!(config.tasks.fields.contains_key("x-kind"), "{}", pack.name);
    }
}
