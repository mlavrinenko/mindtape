//! `[tasks.fields.x-<ns>]`: an extension slot held to its declared `type`,
//! `enum` and `required` rule, and the load-time refusal of a
//! `[tasks.fields]` key that references nothing the table constrains. Shares
//! `validate/tests.rs`'s `config()`/`task()` fixtures.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::tests::{config, task};
use super::validate;
use crate::config::value_type::{Atom, Shape};
use crate::config::{Config, FieldConfig, Requirement, parse_config};

fn machine_config(values: &[&str]) -> Config {
    let mut cfg = config();
    cfg.tasks.fields.insert(
        "x-machine".into(),
        FieldConfig {
            ty: crate::test_support::valued_field(Shape::atom(Atom::String), values).ty,
            required: Requirement::Expr("not terminal".to_owned()),
            ..FieldConfig::default()
        },
    );
    cfg
}

/// [`machine_config`] with `x-machine` declared as a list of strings.
fn list_config(values: &[&str]) -> Config {
    let mut cfg = machine_config(values);
    cfg.tasks.fields.get_mut("x-machine").unwrap().ty =
        crate::test_support::valued_field(Shape::list(Shape::atom(Atom::String)), values).ty;
    cfg
}

fn machine_breaches(machine: Option<HVal>, status: &str, cfg: &Config) -> Vec<String> {
    let mut item = task("a", status);
    if let Some(value) = machine {
        item.extras.insert("x-machine".into(), value);
    }
    validate(&[item], cfg)
        .into_iter()
        .filter(|v| v.field == "x-machine")
        .map(|v| v.message)
        .collect()
}

fn strs(items: &[&str]) -> HVal {
    HVal::Array(items.iter().map(|&s| HVal::Str(s.into())).collect())
}

/// Every case's value against a field built by `config`, asserting the
/// breaches it draws.
fn check_cases(cases: &[(HVal, &[&str], &[&str])], config: impl Fn(&[&str]) -> Config) {
    for (value, allowed, want) in cases {
        let breaches = machine_breaches(Some(value.clone()), "wip", &config(allowed));
        assert_eq!(breaches, *want, "{value:?}");
    }
}

#[test]
fn missing_required_extra_flags() {
    let breaches = machine_breaches(None, "wip", &machine_config(&["alpha"]));
    assert_eq!(breaches, ["required field is missing"]);
}

#[test]
fn missing_extra_passes_where_required_does_not_apply() {
    assert!(machine_breaches(None, "done", &machine_config(&["alpha"])).is_empty());
}

/// A slot written `none` reads as unset, so `required` fires on it exactly as
/// it does on an absent slot.
#[test]
fn a_required_extra_written_none_is_missing() {
    let breaches = machine_breaches(Some(HVal::Null), "wip", &machine_config(&["alpha"]));
    assert_eq!(breaches, ["required field is missing"]);
}

#[test]
fn an_extra_written_none_passes_where_required_does_not_apply() {
    assert!(machine_breaches(Some(HVal::Null), "done", &machine_config(&["alpha"])).is_empty());
}

/// Every scalar value against a `string` field, as `(value, allowed, expected
/// breaches)`.
#[test]
fn a_scalar_extra_meets_its_type_and_its_values() {
    let cases: [(HVal, &[&str], &[&str]); 5] = [
        (HVal::Str("alpha".into()), &["alpha"], &[]),
        (
            HVal::Str("desktop".into()),
            &["alpha"],
            &["`desktop` is not an allowed value"],
        ),
        (HVal::Str("anything".into()), &[], &[]),
        (
            HVal::Dict(BTreeMap::new()),
            &["alpha"],
            &["takes a string, got (:)"],
        ),
        (
            HVal::Dict(BTreeMap::new()),
            &[],
            &["takes a string, got (:)"],
        ),
    ];
    check_cases(&cases, machine_config);
}

/// Every list value against a `["string"]` field, as `(value, allowed,
/// expected breaches)`.
#[test]
fn a_list_extra_meets_its_type_and_its_values() {
    let cases: [(HVal, &[&str], &[&str]); 6] = [
        (strs(&["alpha", "beta"]), &["alpha", "beta"], &[]),
        (
            strs(&["alpha", "desktop"]),
            &["alpha"],
            &["`desktop` is not an allowed value"],
        ),
        (
            HVal::Array(vec![HVal::Str("alpha".into()), HVal::Int(1)]),
            &["alpha"],
            &["takes a list of strings, got (\"alpha\", 1)"],
        ),
        (
            HVal::Array(vec![]),
            &["alpha"],
            &["an empty list names no allowed value"],
        ),
        (
            strs(&["alpha", "alpha"]),
            &["alpha"],
            &["`alpha` is listed twice"],
        ),
        (strs(&["a", "a"]), &[], &[]),
    ];
    check_cases(&cases, list_config);
}

#[test]
fn a_list_field_refuses_a_scalar() {
    let value = Some(HVal::Str("alpha".into()));
    let breaches = machine_breaches(value, "wip", &list_config(&["alpha"]));
    assert_eq!(breaches, ["takes a list of strings, got \"alpha\""]);
}

#[test]
fn a_list_field_without_values_refuses_a_scalar() {
    let value = Some(HVal::Str("alpha".into()));
    let breaches = machine_breaches(value, "wip", &list_config(&[]));
    assert_eq!(breaches, ["takes a list of strings, got \"alpha\""]);
}

#[test]
fn a_string_field_with_values_refuses_a_list() {
    let value = Some(strs(&["alpha"]));
    let breaches = machine_breaches(value, "wip", &machine_config(&["alpha"]));
    assert_eq!(breaches, ["takes a string, got (\"alpha\",)"]);
}

fn load_problem(toml: &str) -> Option<String> {
    parse_config(toml)
        .unwrap()
        .validate()
        .err()
        .map(|problem| problem.text)
}

#[test]
fn extension_field_name_loads() {
    assert_eq!(
        load_problem(
            "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\"] }\n"
        ),
        None
    );
}

#[test]
fn unknown_field_name_fails_load() {
    let problem = load_problem("[tasks.fields.machine]\nrequired = true\n").unwrap();
    assert!(problem.contains("tasks.fields.machine"), "{problem}");
    assert!(problem.contains("x-<ns>"), "{problem}");
}

#[test]
fn core_field_with_its_own_table_fails_load_naming_it() {
    let problem = load_problem("[tasks.fields.estimate]\nrequired = true\n").unwrap();
    assert!(problem.contains("tasks.fields.estimate"), "{problem}");
    assert!(problem.contains("[tasks.estimate]"), "{problem}");
}

/// The validation boundary refuses an `x-` extra no `[tasks.fields]` entry
/// declares, so a hand-built or imported task cannot smuggle one past
/// `mt check`.
#[test]
fn an_undeclared_extra_is_a_violation() {
    let mut item = task("a", "wip");
    item.extras
        .insert("x-team".to_owned(), HVal::Str("alpha".to_owned()));
    let violations = validate(&[item], &config());
    assert!(
        violations.iter().any(|violation| {
            violation.field == "x-team"
                && violation.message
                    == "undeclared x-field: x-team; declare it in [tasks.fields.x-team]"
        }),
        "{violations:?}"
    );
}

/// Assert that validation refuses an open task writing the retired `name`,
/// with `message`.
fn assert_retired_refusal(name: &str, message: &str) {
    let mut cfg = config();
    cfg.tasks.retired.fields = vec![name.to_owned()];
    let mut open = task("b", "wip");
    open.extras
        .insert(name.to_owned(), HVal::Str("v".to_owned()));
    let violations = validate(&[open], &cfg);
    assert!(
        violations
            .iter()
            .any(|violation| violation.field == name && violation.message == message),
        "{violations:?}"
    );
}

/// A retired extra is in the allowed set on a terminal task, and the
/// open/terminal rule still applies to it at validation.
#[test]
fn a_retired_extra_follows_the_open_terminal_rule() {
    let mut cfg = config();
    cfg.tasks.retired.fields = vec!["x-old".to_owned()];
    let mut done = task("a", "done");
    done.extras
        .insert("x-old".to_owned(), HVal::Str("v".to_owned()));
    assert!(validate(&[done], &cfg).is_empty());

    assert_retired_refusal(
        "x-old",
        "retired field `x-old` may only appear on a terminal task",
    );
}

/// A retired name the core once carried names its replacement in the message,
/// so an open task that still writes `due` learns where the value goes.
#[test]
fn a_retired_core_field_names_its_replacement() {
    assert_retired_refusal(
        "due",
        "retired field `due` may only appear on a terminal task; use x-due instead; declare it in [tasks.fields.x-due]",
    );
}
