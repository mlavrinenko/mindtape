//! Differential checks: wherever a source is record-native, the Typst query
//! and the `evalexpr` walk must answer the same thing.

#![allow(clippy::unwrap_used)]

use super::Filter;
use super::record;
use super::tests::sample;
use crate::config::{Atom, CollectorSpec, Config, Shape};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::parse_config;
use typst_harvest::HVal;

/// Both engines' answers on one source, or `None` when the source stays on the
/// walk.
fn both(expr: &str, task: &Task, config: &Config) -> Option<(bool, bool)> {
    let filter = Filter::parse(expr).unwrap();
    let walk = filter
        .eval(task, config, &Readiness::empty(), false)
        .unwrap();
    let typst = record::typst_answer(&filter, task, config, &Readiness::empty()).unwrap()?;
    Some((walk, typst))
}

/// Assert `expr` stays on the walk even though its names and calls would suit
/// the record, and that the walk's answer is what the caller sees.
fn falls_back(expr: &str, task: &Task, config: &Config) -> bool {
    let filter = Filter::parse(expr).unwrap();
    assert!(
        record::can_compile(&filter.names(), &filter.calls(), config),
        "{expr} should reach the record gate"
    );
    assert!(
        record::typst_answer(&filter, task, config, &Readiness::empty())
            .unwrap()
            .is_none(),
        "{expr} should stay on the walk"
    );
    filter
        .eval(task, config, &Readiness::empty(), false)
        .unwrap()
}

/// Check that every source in the table produces one answer in both engines,
/// and that each one really is record-native.
fn same(task: &Task, config: &Config, table: &[&str]) {
    for expr in table {
        let (walk, typst) = both(expr, task, config)
            .unwrap_or_else(|| panic!("{expr} unexpectedly fell back to the walk"));
        assert_eq!(walk, typst, "{expr}: walk={walk} typst={typst}");
    }
}

fn defaults() -> Config {
    Config::default()
}

#[test]
fn scalar_fields_agree() {
    let task = sample();
    same(
        &task,
        &defaults(),
        &[
            "status == \"wip\"",
            "status != \"wip\"",
            "status.name == \"wip\"",
            "status.index == 0",
            "title == \"Add Auth\"",
            "id == \"add-auth\"",
            "topo == 8",
            "depth == 0",
            "depth < 1",
            "path == \"tasks/add-auth.typ\"",
            "has_tag(\"backend\")",
            "has_tag(\"nope\")",
            "terminal",
            "ready",
            "blocked",
            "!terminal",
            "!has_tag(\"backend\")",
            "has_tag(\"backend\") && !terminal",
            "has_tag(\"backend\") || terminal",
        ],
    );
}

#[test]
fn a_missing_status_agrees() {
    let mut task = sample();
    task.status = None;
    same(
        &task,
        &defaults(),
        &[
            "status == \"wip\"",
            "status != \"wip\"",
            "status.name == \"wip\"",
            "status.index == 0",
            "status.index != 0",
        ],
    );
}

#[test]
fn derived_tags_reach_has_tag() {
    let mut task = sample();
    task.tags.clear();
    task.derived_tags = vec!["folder".to_owned()];
    same(
        &task,
        &defaults(),
        &["has_tag(\"folder\")", "has_tag(\"nope\")"],
    );
}

#[test]
fn numeric_text_literals_fall_back() {
    let task = sample();
    assert!(falls_back("topo == \"8\"", &task, &defaults()));
    assert!(!falls_back("topo != \"8\"", &task, &defaults()));
    assert!(!falls_back("status.index == \"0\"", &task, &defaults()));
    assert!(!falls_back("topo == title", &task, &defaults()));
}

#[test]
fn an_unset_pair_compared_to_itself_falls_back() {
    let mut task = sample();
    task.status = None;
    assert!(!falls_back(
        "status.index == status.index",
        &task,
        &defaults()
    ));
    assert!(!falls_back("topo == depth", &task, &defaults()));
}

#[test]
fn an_unset_extra_agrees() {
    let config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    let mut task = sample();
    task.extras.clear();
    same(
        &task,
        &config,
        &[
            "x-kind == \"feature\"",
            "x-kind != \"feature\"",
            "x-kind == \"\"",
        ],
    );
}

#[test]
fn a_declared_number_agrees_with_a_text_literal() {
    let config = parse_config("[tasks.fields.x-points]\ntype = \"number\"\n").unwrap();
    let mut task = sample();
    task.extras.insert("x-points".to_owned(), HVal::Int(10));
    same(&task, &config, &["x-points == 10", "x-points >= 9"]);
    assert!(falls_back("x-points == \"10\"", &task, &config));
}

#[test]
fn a_dotted_extra_path_agrees() {
    let config = parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\", reason = \"string\" } } } }\n",
    )
    .unwrap();
    let mut task = sample();
    task.extras.insert(
        "x-goals".to_owned(),
        HVal::Dict(std::collections::BTreeMap::from([(
            "product".to_owned(),
            HVal::Dict(std::collections::BTreeMap::from([
                ("effect".to_owned(), HVal::Str("helps".to_owned())),
                ("reason".to_owned(), HVal::Str("why".to_owned())),
            ])),
        )])),
    );
    same(
        &task,
        &config,
        &[
            "x-goals.product.effect == \"helps\"",
            "x-goals.product.effect != \"hurts\"",
        ],
    );
    assert!(both("x-goals.product.missing == \"helps\"", &task, &config).is_none());
}

/// A config with one integer collector and a task carrying its value.
fn with_priority() -> (Config, Task) {
    let mut config = Config::default();
    // jscpd:ignore-start
    config.tasks.collectors.push(CollectorSpec {
        name: "priority".to_owned(),
        when: None,
        query: crate::config::CollectorQuery::Regex(crate::config::RegexQuery {
            section: crate::config::SectionSpec::Name("Facts".to_owned()),
            pattern: "x".to_owned(),
            group: None,
        }),
        returns: Shape::atom(Atom::Int),
        display: Vec::new(),
        root: None,
    });
    // jscpd:ignore-end
    let mut task = sample();
    task.derived.insert("priority".to_owned(), HVal::Int(7));
    (config, task)
}

#[test]
fn a_derived_integer_agrees() {
    let (config, task) = with_priority();
    same(
        &task,
        &config,
        &["derived.priority == 7", "derived.priority >= 7"],
    );
    assert!(falls_back("derived.priority == \"7\"", &task, &config));
    assert!(!falls_back("derived.priority != \"7\"", &task, &config));
}

/// A bare collector name binds from the `derived` dict. A number literal
/// answers through the record. The walk never accepts that bare name. A text
/// literal falls back and reports the unknown field there.
#[test]
fn a_bare_derived_field_answers_through_the_record() {
    let (config, task) = with_priority();
    let filter = Filter::parse("priority == 7").unwrap();
    assert!(record::can_compile(
        &filter.names(),
        &filter.calls(),
        &config
    ));
    assert!(filter.matches(&task, &config).unwrap());
    assert!(
        Filter::parse("priority == \"7\"")
            .unwrap()
            .matches(&task, &config)
            .is_err()
    );
}
