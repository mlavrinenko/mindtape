//! `output_stem`: the stem a task file gets, and the naming template that
//! shapes it.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use mindtape::{Config, RawValue, parse_config};

use super::output_stem;
use super::tests::bare_args;

#[test]
fn output_stem_prefers_name_then_title_slug() {
    let config = Config::default();
    let mut args = bare_args();
    args.name = Some("explicit".to_owned());
    assert_eq!(
        output_stem(&args, &BTreeMap::new(), &config).unwrap(),
        "explicit"
    );

    let args = bare_args();
    let mut values = BTreeMap::new();
    values.insert("title".to_owned(), RawValue::Str("My New Task".to_owned()));
    assert_eq!(output_stem(&args, &values, &config).unwrap(), "my-new-task");
}

#[test]
fn output_stem_errors_without_name_or_title() {
    let config = Config::default();
    assert!(output_stem(&bare_args(), &BTreeMap::new(), &config).is_err());
}

/// The `title` value shared by the naming-template tests below.
fn ship_it_values() -> BTreeMap<String, RawValue> {
    let mut values = BTreeMap::new();
    values.insert("title".to_owned(), RawValue::Str("Ship it".to_owned()));
    values
}

#[test]
fn output_stem_applies_naming_template_when_configured() {
    let mut config = Config::default();
    config.tasks.naming.stem = Some("{slug}.task-{yy}{mm}{dd}".to_owned());

    let stem = output_stem(&bare_args(), &ship_it_values(), &config).unwrap();
    assert!(stem.starts_with("ship-it.task-"), "{stem}");
    assert_eq!(stem.len(), "ship-it.task-".len() + 6);
}

/// `output_stem` is pure minting: it never consults a destination and never
/// disambiguates, even when the rendered stem would collide. That decision
/// moved wholesale into `resolve_outcome`/`cmd::add::dedup::resolve`, the one
/// place that resolves a collision under any stem shape. See `add_dedup_e2e.rs`
/// for the full dedup-mode × stem-shape matrix this enables.
#[test]
fn output_stem_never_disambiguates_a_templated_collision() {
    let mut config = Config::default();
    config.tasks.naming.stem = Some("{slug}".to_owned());

    let stem = output_stem(&bare_args(), &ship_it_values(), &config).unwrap();
    assert_eq!(stem, "ship-it");
}

#[test]
fn output_stem_unset_naming_keeps_bare_slug() {
    let config = Config::default();
    let stem = output_stem(&bare_args(), &ship_it_values(), &config).unwrap();
    assert_eq!(stem, "ship-it");
}

/// A stem template resolves a field the config declares.
#[test]
fn output_stem_resolves_a_declared_field() {
    let mut config = parse_config("[tasks.fields.x-kind]\ntype = \"string\"\n").unwrap();
    config.tasks.naming.stem = Some("{x-kind}-{slug}".to_owned());
    let mut values = ship_it_values();
    values.insert("x-kind".to_owned(), RawValue::Str("fix".to_owned()));
    assert_eq!(
        output_stem(&bare_args(), &values, &config).unwrap(),
        "fix-ship-it"
    );
}

#[test]
fn a_bad_stem_template_is_a_failure_that_points_at_the_config() {
    let config = parse_config("[tasks.naming]\nstem = \"{nope}-{slug}\"\n").unwrap();
    let mut values = BTreeMap::new();
    values.insert("title".to_owned(), RawValue::Str("A task".to_owned()));
    let err = output_stem(&bare_args(), &values, &config).unwrap_err();
    crate::diag::assert_plain(
        &err,
        "error: can't mint the file stem: unknown stem template macro {nope}; \
         a template may use {slug}, {date}, {yy}, {mm}, {dd}, {n}\n\
         hint: check stem under [tasks.naming]\n",
    );
}
