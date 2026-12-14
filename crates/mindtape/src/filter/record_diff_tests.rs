//! Differential checks: the old `evalexpr` walk is the oracle. For every
//! source the language accepts, the compiled Typst query must answer what the
//! walk answered.

#![allow(clippy::unwrap_used)]

use super::Filter;
use super::tests::sample;
use crate::config::{Atom, CollectorSpec, Config, Shape};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::parse_config;
use typst_harvest::HVal;

/// Both engines' answers on one source.
fn both(expr: &str, task: &Task, config: &Config) -> (bool, bool) {
    let filter = Filter::parse(expr).unwrap();
    let walk = filter
        .eval(task, config, &Readiness::empty(), false)
        .unwrap();
    let typst = filter
        .matches_with(task, config, &Readiness::empty())
        .unwrap();
    (walk, typst)
}

/// Check that every source in the table produces one answer in both engines.
fn same(task: &Task, config: &Config, table: &[&str]) {
    for expr in table {
        let (walk, typst) = both(expr, task, config);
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
            "has(status.note)",
            "miss(status.note)",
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
fn numeric_text_literals_agree() {
    let task = sample();
    same(
        &task,
        &defaults(),
        &["topo == \"8\"", "topo != \"8\"", "status.index == \"0\""],
    );
    same(&task, &defaults(), &["topo == title"]);
}

#[test]
fn an_unset_pair_compared_to_itself_agrees() {
    let mut task = sample();
    task.status = None;
    same(
        &task,
        &defaults(),
        &["status.index == status.index", "topo == depth"],
    );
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
    same(&task, &config, &["x-points == \"10\""]);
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
            "x-goals.product.missing == \"helps\"",
            "x-goals.product.missing != \"helps\"",
        ],
    );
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
    same(&task, &config, &["derived.priority == \"7\""]);
}

/// A bare collector name binds from the `derived` dict. The walk never accepts
/// that bare name. The record does.
#[test]
fn a_bare_derived_field_answers_through_the_record() {
    let (config, task) = with_priority();
    assert!(
        Filter::parse("priority == 7")
            .unwrap()
            .matches(&task, &config)
            .unwrap()
    );
    assert!(
        Filter::parse("priority == \"7\"")
            .unwrap()
            .matches(&task, &config)
            .unwrap()
    );
}

#[test]
fn text_words_agree() {
    let config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    let mut task = sample();
    task.title = "Fix: the login".to_owned();
    task.body = "A login fix".to_owned();
    task.extras
        .insert("x-kind".to_owned(), HVal::Str("bug".to_owned()));
    same(
        &task,
        &config,
        &[
            "contains(\"login\")",
            "contains(\"LOGIN\", title)",
            "contains(\"fix\", body)",
            "contains(\"8\", topo)",
            "starts_with(\"Fix\", title)",
            "matches(title, \"^Fix\")",
            "matches(word(title, 1), \"^Fix$\")",
            "in_dict(\"mindtape-verbs\", word(title, 1))",
            "has(x-kind, \"bug\")",
            "has(x-kind)",
            "miss(x-kind)",
            "has_link(\"related\")",
            "len(links) == 1",
            "len(tags) == 1",
            "has(tags, \"backend\")",
            "has(estimate, \"hours\")",
            "estimate.hours == 8",
            "estimate.src-files != 0",
        ],
    );
}

#[test]
fn dates_and_staleness_agree() {
    let mut task = sample();
    task.status = Some(crate::model::Status {
        name: "done".to_owned(),
        date: Some("2026-06-14".to_owned()),
        note: None,
    });
    task.modified = Some("2026-06-14T09:30:00".to_owned());
    task.reviewed = Some("2020-01-01".to_owned());
    same(
        &task,
        &defaults(),
        &[
            "status.date == \"2026-06-14\"",
            "status.date < \"2026-07-01\"",
            "date(modified) == status.date",
            "date(modified) >= \"2026-06-14\"",
            "date(modified) > \"2026-06-14\"",
            "modified >= now()",
            "modified < now()",
            "miss(start) || start <= now()",
            "stale(1)",
            "stale(30)",
        ],
    );
}

#[test]
fn boolean_and_missing_comparisons_agree() {
    let config = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    let mut task = sample();
    task.extras
        .insert("x-approved".to_owned(), HVal::Bool(true));
    same(
        &task,
        &config,
        &[
            "x-approved == true",
            "x-approved == \"true\"",
            "x-approved != \"yes\"",
            "x-approved > false",
            "has(x-approved, true)",
        ],
    );
    task.extras.clear();
    same(
        &task,
        &config,
        &[
            "x-approved == true",
            "x-approved != true",
            "has(x-approved)",
        ],
    );
}
