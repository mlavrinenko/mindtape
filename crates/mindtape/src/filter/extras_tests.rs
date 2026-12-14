//! Reading an `x-<ns>` extension slot's value. A scalar compares like a core
//! field, a list answers membership through `has(field, value)`, and a dict
//! stays presence-only. A dotted name reads a leaf of a record. Only a field
//! `[tasks.fields]` declares is readable. The reader refuses an undeclared
//! name.

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::{hit_with, sample};
use crate::config::{Config, parse_config};
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::sort::validate_sort_spec_with;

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

/// A config declaring each name as a string field.
fn strings(names: &[&str]) -> Config {
    let fields: String = names
        .iter()
        .map(|name| format!("[tasks.fields.{name}]\ntype = \"string\"\n"))
        .collect();
    parse_config(&fields).unwrap()
}

/// A config declaring `name` as a list of strings.
fn list_field(name: &str) -> Config {
    parse_config(&format!(
        "[tasks.fields.{name}]\ntype = {{ type = \"array\", items = \"string\" }}\n"
    ))
    .unwrap()
}

/// A config declaring `x-goals` as the two-level record the tests walk.
fn goals_config() -> Config {
    parse_config(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = { type = \"object\", properties = { effect = \"string\", reason = \"string\" } } } }\n",
    )
    .unwrap()
}

#[test]
fn a_scalar_extra_compares_like_a_core_field() {
    let cfg = parse_config(
        "[tasks.fields.x-machine]\ntype = \"string\"\n\
         [tasks.fields.x-points]\ntype = \"number\"\n\
         [tasks.fields.x-shared]\ntype = \"boolean\"\n",
    )
    .unwrap();
    let task = with_extra("x-machine", text("alpha"));
    assert!(hit_with(r#"x-machine == "alpha""#, &task, &cfg));
    assert!(!hit_with(r#"x-machine != "alpha""#, &task, &cfg));
    assert!(!hit_with(r#"x-machine == "gamma""#, &task, &cfg));
    assert!(hit_with(r#"x-machine < "z""#, &task, &cfg));
    assert!(hit_with(r#"matches(x-machine, "^al")"#, &task, &cfg));
    assert!(hit_with(r#"has(x-machine, "alpha")"#, &task, &cfg));
    assert!(!hit_with(r#"has(x-machine, "gamma")"#, &task, &cfg));
    let numeric = with_extra("x-points", HVal::Int(3));
    assert!(hit_with("x-points > 2", &numeric, &cfg));
    assert!(!hit_with("x-points > 3", &numeric, &cfg));
    let flag = with_extra("x-shared", HVal::Bool(true));
    assert!(hit_with("x-shared == true", &flag, &cfg));
}

#[test]
fn a_list_extra_answers_membership_and_never_equals() {
    let cfg = list_field("x-machine");
    let task = with_extra("x-machine", machines(&["alpha", "gamma"]));
    assert!(hit_with(r#"has(x-machine, "alpha")"#, &task, &cfg));
    assert!(hit_with(r#"has(x-machine, "gamma")"#, &task, &cfg));
    assert!(!hit_with(r#"has(x-machine, "other")"#, &task, &cfg));
    assert!(!hit_with(r#"x-machine == "alpha""#, &task, &cfg));
    assert!(hit_with(r#"x-machine != "alpha""#, &task, &cfg));
    for expr in [
        r#"type(x-machine) != array and x-machine < "z""#,
        r#"type(x-machine) != array and x-machine >= "a""#,
    ] {
        assert!(!hit_with(expr, &task, &cfg), "{expr}");
    }
    assert!(!hit_with(r#"matches(x-machine, "alpha")"#, &task, &cfg));
}

#[test]
fn a_missing_extra_is_unequal_to_every_value() {
    let cfg = strings(&["x-machine"]);
    let task = sample();
    assert!(hit_with(r#"x-machine != "alpha""#, &task, &cfg));
    assert!(!hit_with(r#"x-machine == "alpha""#, &task, &cfg));
    assert!(!hit_with(r#"x-machine < "z""#, &task, &cfg));
    assert!(!hit_with(r#"has(x-machine, "alpha")"#, &task, &cfg));
}

/// A slot written `none` reads as unset on every surface: `has()` and `miss()`
/// agree, and both agree with the value a comparison reads.
#[test]
fn an_extra_written_none_reads_as_unset() {
    let cfg = strings(&["x-machine"]);
    let task = with_extra("x-machine", HVal::Null);
    assert!(!hit_with("has(x-machine)", &task, &cfg));
    assert!(hit_with("miss(x-machine)", &task, &cfg));
    assert!(!hit_with(r#"has(x-machine, "alpha")"#, &task, &cfg));
    assert!(!hit_with(r#"x-machine == "alpha""#, &task, &cfg));
    assert!(hit_with(r#"x-machine != "alpha""#, &task, &cfg));
}

/// A dotted path into a record whose leaf is `none` reads the same way as the
/// bare slot.
#[test]
fn a_record_leaf_written_none_reads_as_unset() {
    let cfg = goals_config();
    let task = with_extra(
        "x-goals",
        HVal::Dict(BTreeMap::from([(
            "product".to_owned(),
            HVal::Dict(BTreeMap::from([("effect".to_owned(), HVal::Null)])),
        )])),
    );
    assert!(!hit_with("has(x-goals.product.effect)", &task, &cfg));
    assert!(hit_with("miss(x-goals.product.effect)", &task, &cfg));
    assert!(hit_with(
        r#"x-goals.product.effect != "helps""#,
        &task,
        &cfg
    ));
    // The record itself still reads present.
    assert!(hit_with("has(x-goals.product)", &task, &cfg));
}

#[test]
fn a_dict_extra_stays_presence_only() {
    let cfg = goals_config();
    let goals = HVal::Dict(BTreeMap::from([("product".to_owned(), text("helps"))]));
    let task = with_extra("x-goals", goals);
    assert!(hit_with("has(x-goals)", &task, &cfg));
    assert!(hit_with(r#"has(x-goals, "product")"#, &task, &cfg));
    assert!(!hit_with(r#"has(x-goals, "process")"#, &task, &cfg));
    let err = Filter::parse(r#"x-goals == "product""#)
        .unwrap()
        .matches(&task, &cfg)
        .unwrap_err();
    assert!(
        err.to_string().contains("has(), as in has(x-goals"),
        "{err}"
    );
}

/// An `x-` name no `[tasks.fields]` entry declares never reaches a task, and a
/// filter refuses it by name with the table to add.
#[test]
fn an_undeclared_extra_is_refused() {
    let task = with_extra("x-machine", text("alpha"));
    let cfg = Config::default();
    for expr in [
        r#"x-machine == "alpha""#,
        "has(x-machine)",
        r#"has(x-machine, "alpha")"#,
        "len(x-machine) > 0",
        "x-machine != none",
    ] {
        let err = Filter::parse(expr)
            .unwrap()
            .matches(&task, &cfg)
            .unwrap_err();
        assert!(
            matches!(
                &err,
                FilterError::UndeclaredXField { name, root }
                    if name == "x-machine" && root == "x-machine"
            ),
            "{expr}: {err:?}"
        );
    }
    assert!(validate_sort_spec_with("x-machine:desc", &cfg).is_err());
}

/// The refusal does not depend on a task holding the name. A filter over an
/// empty set still reports the missing declaration.
#[test]
fn an_undeclared_extra_is_refused_over_an_empty_set() {
    let filter = Filter::parse("x-team == none").unwrap();
    let err = crate::select(
        Vec::new(),
        Some(&filter),
        &Config::default(),
        &Readiness::empty(),
    )
    .unwrap_err();
    assert!(
        matches!(
            err,
            FilterError::UndeclaredXField { ref name, ref root }
                if name == "x-team" && root == "x-team"
        ),
        "{err:?}"
    );
}

/// `err` as the refusal of a path under `root`, whose hint names `leaf`.
fn assert_unknown_path(err: &FilterError, root: &str, leaf: &str) {
    assert!(
        matches!(
            err,
            FilterError::UnknownPath { root: got, declared, .. }
                if got.as_str() == root && declared.contains(leaf)
        ),
        "{err:?}"
    );
}

/// The filter refuses a dotted path the declared type does not carry, naming
/// the type the root declares, before it reads any task. A carried path still
/// passes, and a path under a scalar leaf gets the same refusal.
#[test]
fn a_dotted_path_the_declared_type_lacks_is_refused() {
    let cfg = goals_config();
    let refused = |expr: &str| {
        let filter = Filter::parse(expr).unwrap();
        crate::select(Vec::new(), Some(&filter), &cfg, &Readiness::empty()).unwrap_err()
    };
    let err = refused("x-goals.product.nope == none and true");
    assert_eq!(
        err.to_string(),
        "`x-goals.product.nope` is not a field of `x-goals`"
    );
    assert_unknown_path(&err, "x-goals", "effect");
    let err = refused("x-goals.product.effect.nope == none and true");
    assert_eq!(
        err.to_string(),
        "`x-goals.product.effect.nope` is not a field of `x-goals`"
    );
    let filter = Filter::parse("x-goals.product.effect == none and true").unwrap();
    assert!(
        crate::select(Vec::new(), Some(&filter), &cfg, &Readiness::empty()).is_ok(),
        "a carried path must pass"
    );
}

/// An open record accepts any key, so a path into it is a legal filter name. A
/// closed record still refuses one, with the type it declares.
#[test]
fn an_open_record_accepts_a_path_a_closed_one_refuses() {
    let open = parse_config(
        "[tasks.fields.x-reviewed]\ntype = { type = \"object\", additionalProperties = true }\n",
    )
    .unwrap();
    let closed = parse_config(
        "[tasks.fields.x-reviewed]\ntype = { type = \"object\", properties = { at = \"date\" } }\n",
    )
    .unwrap();
    let filter = Filter::parse("x-reviewed.when == none and true").unwrap();
    assert!(
        filter.check_declared(&open).is_ok(),
        "an open record accepts the path"
    );
    let err = filter.check_declared(&closed).unwrap_err();
    assert_eq!(
        err.to_string(),
        "`x-reviewed.when` is not a field of `x-reviewed`"
    );
    assert_unknown_path(&err, "x-reviewed", "at");
}

#[test]
fn has_with_a_value_reads_a_core_field_by_equality() {
    let cfg = strings(&["x-kind"]);
    let task = sample();
    assert!(hit_with(r#"has(x-kind, "feature")"#, &task, &cfg));
    assert!(!hit_with(r#"has(x-kind, "bug")"#, &task, &cfg));
    assert!(!hit_with(r#"has(title, "Other")"#, &task, &cfg));
}

#[test]
fn has_refuses_a_third_argument() {
    let cfg = strings(&["x-machine"]);
    let err = Filter::parse(r#"has(x-machine, "alpha", "other") and true"#)
        .unwrap()
        .matches(&sample(), &cfg)
        .unwrap_err();
    assert!(err.to_string().contains("has("), "{err}");
}

#[test]
fn has_reads_the_core_list_and_dict_fields() {
    let mut task = sample();
    task.tags = vec!["frontend".to_owned()];
    task.derived_tags = vec!["web".to_owned()];
    task.estimate = BTreeMap::from([("days".to_owned(), 2.0)]);
    assert!(hit_with(
        r#"has(tags, "frontend")"#,
        &task,
        &Config::default()
    ));
    assert!(hit_with(r#"has(tags, "web")"#, &task, &Config::default()));
    assert!(!hit_with(
        r#"has(tags, "backend")"#,
        &task,
        &Config::default()
    ));
    assert!(hit_with(
        r#"has(estimate, "days")"#,
        &task,
        &Config::default()
    ));
    assert!(!hit_with(
        r#"has(estimate, "hours")"#,
        &task,
        &Config::default()
    ));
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
    assert!(hit_with(
        "x-due == datetime(year: 2026, month: 1, day: 1)",
        &task,
        &config
    ));
}

#[test]
fn a_dotted_path_reads_a_record_leaf() {
    let config = goals_config();
    let task = with_extra("x-goals", goals());
    assert!(hit_with(
        r#"x-goals.product.effect == "helps""#,
        &task,
        &config
    ));
    assert!(hit_with(r"has(x-goals.product)", &task, &config));
    assert!(hit_with(
        r#"has(x-goals.product, "effect")"#,
        &task,
        &config
    ));
    assert!(!hit_with(
        r#"has(x-goals.at("process", default: none)) and true"#,
        &task,
        &config
    ));
    assert!(hit_with(
        r#"miss(x-goals.at("process", default: none)) and true"#,
        &task,
        &config
    ));
    assert!(hit_with(
        r#"x-goals.at("process", default: (:)).at("effect", default: none) != "helps" and true"#,
        &task,
        &config
    ));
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
        r#"x-goals.at("product", default: (:)).at("other", default: none) == "helps" and true"#,
        &task,
        &config
    ));
    assert!(hit_with(
        r#"x-goals.at("product", default: (:)).at("other", default: none) != "helps" and true"#,
        &task,
        &config
    ));
}

/// Whether `filter` matches a task carrying `x-approved` as `value`.
fn hits(value: bool, filter: &str) -> bool {
    let cfg = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    hit_with(filter, &with_extra("x-approved", HVal::Bool(value)), &cfg)
}

/// A boolean compares with `true` and `false`, and orders false before true.
/// `>` then reads "approved and not a draft".
#[test]
fn a_boolean_extra_compares_with_true_and_false() {
    assert!(hits(true, "x-approved == true"));
    assert!(!hits(true, "x-approved == false"));
    assert!(hits(false, "x-approved == false"));
    assert!(!hits(false, "x-approved == true"));
    assert!(hits(true, "x-approved > false"));
    assert!(!hits(false, "x-approved > false"));
}

/// Text that spells the boolean reads through `repr()`, and a word that
/// spells neither is incomparable, so only `!=` holds.
#[test]
fn a_boolean_reads_a_literal_that_spells_it() {
    // The old engine coerced the literal to the field's type. Native Typst has
    // no such coercion, so the text spelling asks for `repr()` explicitly.
    assert!(hits(true, "repr(x-approved) == \"true\" and true"));
    assert!(!hits(true, "repr(x-approved) == \"yes\" and true"));
    assert!(hits(true, "repr(x-approved) != \"yes\" and true"));
    assert!(!hits(true, "x-approved == 1 and true"));
}

/// `has()` reads a boolean by the same rule as `==`.
#[test]
fn has_reads_a_boolean_against_true() {
    assert!(hits(true, "has(x-approved, true)"));
    assert!(!hits(true, "has(x-approved, false)"));
}

/// A boolean against a value that is not one follows one rule whichever side
/// it sits on, so `a < b` and `b > a` never disagree.
#[test]
fn a_boolean_against_another_value_follows_one_rule() {
    let cfg = parse_config(
        "[tasks.fields.x-approved]\ntype = \"boolean\"\n[tasks.fields.x-count]\ntype = \"integer\"\n",
    )
    .unwrap();
    let mut task = with_extra("x-approved", HVal::Bool(true));
    task.extras.insert("x-count".to_owned(), HVal::Int(3));
    task.title = "true".to_owned();
    let reads = |filter: &str| hit_with(filter, &task, &cfg);
    // A number is not a boolean, so the pair is not ordered either way; a
    // native comparison spells the type guard the old engine applied.
    assert!(!reads(
        "type(x-approved) == type(x-count) and x-approved > x-count"
    ));
    assert!(!reads(
        "type(x-count) == type(x-approved) and x-count < x-approved"
    ));
    assert!(reads("x-approved != x-count and true"));
    // Text that spells the boolean is the boolean, both ways, through `repr()`.
    assert!(reads("repr(x-approved) == title and true"));
    assert!(reads("title == repr(x-approved) and true"));
}
