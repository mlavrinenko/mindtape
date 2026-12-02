//! Reading an `x-<ns>` extension slot's value. A scalar compares like a core
//! field, a list answers membership through `has(field, value)`, and a dict
//! stays presence-only. A dotted name reads a leaf of a record. Readability
//! does not depend on `[tasks.fields.x-<ns>]`, and a declaration only changes
//! how a held value reads.

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::{hit, hit_with, sample};
use crate::config::{Config, parse_config};
use crate::filter::Filter;
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::sort::{sort_by_specs, validate_sort_spec};

fn with_extra(name: &str, value: HVal) -> Task {
    let mut task = sample();
    task.extras.insert(name.to_owned(), value);
    task
}

fn text(value: &str) -> HVal {
    HVal::Str(value.to_owned())
}

fn machines(names: &[&str]) -> HVal {
    HVal::Array(names.iter().map(|name| text(name)).collect())
}

#[test]
fn a_scalar_extra_compares_like_a_core_field() {
    let task = with_extra("x-machine", text("alpha"));
    assert!(hit(r#"x-machine == "alpha""#, &task));
    assert!(!hit(r#"x-machine != "alpha""#, &task));
    assert!(!hit(r#"x-machine == "gamma""#, &task));
    assert!(hit(r#"x-machine < "z""#, &task));
    assert!(hit(r#"matches(x-machine, "^al")"#, &task));
    assert!(hit(r#"has(x-machine, "alpha")"#, &task));
    assert!(!hit(r#"has(x-machine, "gamma")"#, &task));
    let numeric = with_extra("x-points", HVal::Int(3));
    assert!(hit("x-points > 2", &numeric));
    assert!(!hit("x-points > 3", &numeric));
    let flag = with_extra("x-shared", HVal::Bool(true));
    assert!(hit("x-shared == true", &flag));
}

#[test]
fn a_list_extra_answers_membership_and_never_equals() {
    let task = with_extra("x-machine", machines(&["alpha", "gamma"]));
    assert!(hit(r#"has(x-machine, "alpha")"#, &task));
    assert!(hit(r#"has(x-machine, "gamma")"#, &task));
    assert!(!hit(r#"has(x-machine, "other")"#, &task));
    assert!(!hit(r#"x-machine == "alpha""#, &task));
    assert!(hit(r#"x-machine != "alpha""#, &task));
    assert!(!hit(r#"x-machine < "z""#, &task));
    assert!(!hit(r#"x-machine >= "a""#, &task));
    assert!(!hit(r#"matches(x-machine, "alpha")"#, &task));
}

#[test]
fn a_missing_extra_is_unequal_to_every_value() {
    let task = sample();
    assert!(hit(r#"x-machine != "alpha""#, &task));
    assert!(!hit(r#"x-machine == "alpha""#, &task));
    assert!(!hit(r#"x-machine < "z""#, &task));
    assert!(!hit(r#"has(x-machine, "alpha")"#, &task));
}

/// A slot written `none` reads as unset on every surface: `has()` and `miss()`
/// agree, and both agree with the value a comparison reads.
#[test]
fn an_extra_written_none_reads_as_unset() {
    let task = with_extra("x-machine", HVal::Null);
    assert!(!hit("has(x-machine)", &task));
    assert!(hit("miss(x-machine)", &task));
    assert!(!hit(r#"has(x-machine, "alpha")"#, &task));
    assert!(!hit(r#"x-machine == "alpha""#, &task));
    assert!(hit(r#"x-machine != "alpha""#, &task));
}

/// A dotted path into a record whose leaf is `none` reads the same way as the
/// bare slot.
#[test]
fn a_record_leaf_written_none_reads_as_unset() {
    let task = with_extra(
        "x-goals",
        HVal::Dict(BTreeMap::from([(
            "product".to_owned(),
            HVal::Dict(BTreeMap::from([("effect".to_owned(), HVal::Null)])),
        )])),
    );
    assert!(!hit("has(x-goals.product.effect)", &task));
    assert!(hit("miss(x-goals.product.effect)", &task));
    assert!(hit(r#"x-goals.product.effect != "helps""#, &task));
    // The record itself still reads present.
    assert!(hit("has(x-goals.product)", &task));
}

#[test]
fn a_dict_extra_stays_presence_only() {
    let goals = HVal::Dict(BTreeMap::from([("product".to_owned(), text("helps"))]));
    let task = with_extra("x-goals", goals);
    assert!(hit("has(x-goals)", &task));
    assert!(hit(r#"has(x-goals, "product")"#, &task));
    assert!(!hit(r#"has(x-goals, "process")"#, &task));
    let err = Filter::parse(r#"x-goals == "product""#)
        .unwrap()
        .matches(&task, &Config::default())
        .unwrap_err();
    assert!(
        err.to_string().contains("has(), as in has(x-goals"),
        "{err}"
    );
}

#[test]
fn has_with_a_value_reads_a_core_field_by_equality() {
    let task = sample();
    assert!(hit(r#"has(x-kind, "feature")"#, &task));
    assert!(!hit(r#"has(x-kind, "bug")"#, &task));
    assert!(!hit(r#"has(assignee, "ada")"#, &task));
}

#[test]
fn has_refuses_a_third_argument() {
    let err = Filter::parse(r#"has(x-machine, "alpha", "other")"#)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err();
    assert!(err.to_string().contains("has("), "{err}");
}

#[test]
fn a_scalar_extra_sorts_with_missing_last() {
    assert!(validate_sort_spec("x-machine:desc").is_ok());
    let mut tasks = vec![
        with_extra("x-machine", text("alpha")),
        sample(),
        with_extra("x-machine", text("gamma")),
    ];
    for (index, task) in tasks.iter_mut().enumerate() {
        task.id = format!("t{index}");
    }
    let config = Config::default();
    sort_by_specs(
        &mut tasks,
        &["x-machine".to_owned()],
        &config,
        &Readiness::empty(),
    )
    .unwrap();
    let order: Vec<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(order, ["t0", "t2", "t1"]);
}

#[test]
fn has_reads_the_core_list_and_dict_fields() {
    let mut task = sample();
    task.tags = vec!["frontend".to_owned()];
    task.derived_tags = vec!["web".to_owned()];
    task.estimate = BTreeMap::from([("days".to_owned(), 2.0)]);
    assert!(hit(r#"has(tags, "frontend")"#, &task));
    assert!(hit(r#"has(tags, "web")"#, &task));
    assert!(!hit(r#"has(tags, "backend")"#, &task));
    assert!(hit(r#"has(estimate, "days")"#, &task));
    assert!(!hit(r#"has(estimate, "hours")"#, &task));
}

/// A config declaring `[tasks.fields]` entries. A test reads a typed slot
/// through it.
fn typed(toml: &str) -> Config {
    parse_config(toml).unwrap()
}

/// A two-level record, the shape `x-goals` takes on a real backlog.
fn goals() -> HVal {
    HVal::Dict(BTreeMap::from([(
        "product".to_owned(),
        HVal::Dict(BTreeMap::from([
            ("effect".to_owned(), text("helps")),
            ("reason".to_owned(), text("why")),
        ])),
    )]))
}

#[test]
fn a_declared_number_reads_as_a_number() {
    let config = typed("[tasks.fields.x-points]\ntype = \"number\"\n");
    let task = with_extra("x-points", HVal::Int(10));
    assert!(hit_with("x-points > 9", &task, &config));
    // Text on a number field is a type breach the write check reports, so it
    // has no comparable value rather than comparing as text.
    let written = with_extra("x-points", text("10"));
    assert!(!hit_with("x-points > 9", &written, &config));
    assert!(hit_with("x-points != 9", &written, &config));
}

#[test]
fn a_declared_bool_reads_as_text() {
    let config = typed("[tasks.fields.x-shared]\ntype = \"boolean\"\n");
    let task = with_extra("x-shared", HVal::Bool(false));
    assert!(hit_with("x-shared == false", &task, &config));
    assert!(hit_with("x-shared < true", &task, &config));
}

#[test]
fn a_declared_date_reads_as_iso_text() {
    let config = typed("[tasks.fields.x-due]\ntype = \"date\"\n");
    let task = with_extra("x-due", text("2026-1-1"));
    assert!(hit_with(r#"x-due == "2026-01-01""#, &task, &config));
}

#[test]
fn a_dotted_path_reads_a_record_leaf() {
    let task = with_extra("x-goals", goals());
    assert!(hit(r#"x-goals.product.effect == "helps""#, &task));
    assert!(hit(r"has(x-goals.product)", &task));
    assert!(hit(r#"has(x-goals.product, "effect")"#, &task));
    assert!(!hit(r"has(x-goals.process)", &task));
    assert!(hit(r"miss(x-goals.process)", &task));
    assert!(hit(r#"x-goals.process.effect != "helps""#, &task));
}

#[test]
fn a_declared_record_carries_its_leaf_paths() {
    let config = typed(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\", reason = \"string\" } } } }\n",
    );
    let task = with_extra("x-goals", goals());
    assert!(hit_with(
        r#"x-goals.product.effect == "helps""#,
        &task,
        &config
    ));
    // A path the declared type does not carry reads missing.
    assert!(!hit_with(
        r#"x-goals.product.other == "helps""#,
        &task,
        &config
    ));
    assert!(hit_with(
        r#"x-goals.product.other != "helps""#,
        &task,
        &config
    ));
}
