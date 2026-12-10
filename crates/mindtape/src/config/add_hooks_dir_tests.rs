//! The date macros a static `dir` takes: which names it accepts, the names
//! [`DirTemplate::parse`] reports, and each one's expansion from a given date.
#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::config::parse_config;

use super::{DirTemplate, date_macro_value, is_date_macro, validate_date_dir, validate_dir};

/// Assert that `dir` loads as a hook's destination under `config`.
fn accepts_with(config: &Config, dir: &str) {
    if let Err(err) = validate_dir(dir, config) {
        panic!("expected {dir:?} to load: {err}");
    }
}

/// Assert that `dir` loads as a hook's destination in a project that declares
/// no `x-` field.
fn accepts(dir: &str) {
    accepts_with(&Config::default(), dir);
}

/// Assert that `dir` draws a refusal whose error contains `needle`.
fn refuses(dir: &str, needle: &str) {
    match validate_dir(dir, &Config::default()) {
        Ok(()) => panic!("expected {dir:?} to be refused"),
        Err(err) => assert!(err.contains(needle), "{err}"),
    }
}

/// A static `dir` takes `[tasks.naming] stem`'s date macros, and only those
/// names: a near miss is still an unknown macro.
#[test]
fn a_dir_accepts_the_date_macros_and_refuses_a_near_miss() {
    for good in [
        "tasks/{date}",
        "tasks/{date:YYYY}-{date:MM}",
        "tasks/{yy}/{mm}/{dd}",
    ] {
        accepts(good);
    }
    for bad in ["datex", "dates:YYYY", "YYYY"] {
        refuses(
            &format!("tasks/{{{bad}}}"),
            &format!("unknown dir macro: {{{bad}}}"),
        );
    }
}

/// A declared `x-` field is a macro a `dir` template may expand, and an
/// undeclared one is still an unknown macro.
#[test]
fn a_dir_expands_a_declared_x_field() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = \"string\"\n\n\
         [tasks.fields.x-owners]\ntype = { type = \"array\", items = \"string\" }\n\n\
         [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" } }\n",
    )
    .unwrap();
    accepts_with(&config, "tasks/{x-machine}");
    for bad in ["x-owners", "x-goals", "x-nope"] {
        match validate_dir(&format!("tasks/{{{bad}}}"), &config) {
            Ok(()) => panic!("expected {bad:?} to be refused"),
            Err(err) => assert!(
                err.contains(&format!("unknown dir macro: {{{bad}}}")),
                "{err}"
            ),
        }
    }
}

/// `{date:YYYY}` is one macro whose name holds its format, not a `date` macro
/// followed by literal text.
#[test]
fn a_dir_template_reports_each_date_macro_name() {
    let template = DirTemplate::parse("tasks/{date:YYYY}-{date:MM}/{yy}").unwrap();
    assert_eq!(
        template.macros().collect::<Vec<_>>(),
        ["date:YYYY", "date:MM", "yy"]
    );
}

#[test]
fn date_macros_expand_from_the_given_date() {
    let date = (2026, 11, 3);
    for (name, expected) in [
        ("date", "2026-11-03"),
        ("date:YYYY-MM", "2026-11"),
        ("date:DD.MM.YYYY", "03.11.2026"),
        ("yy", "26"),
        ("mm", "11"),
        ("dd", "03"),
    ] {
        assert_eq!(
            date_macro_value(name, date).as_deref(),
            Some(expected),
            "{name}"
        );
    }
    for unknown in ["nope", "datex"] {
        assert_eq!(date_macro_value(unknown, date), None, "{unknown}");
        assert!(!is_date_macro(unknown), "{unknown}");
    }
    assert!(is_date_macro("date:YYYY"));
}

/// A flip's `dir` takes the date macros and nothing else: `{template}` and an
/// add-safe field have nothing to expand to, since the file already exists.
#[test]
fn a_flip_dir_takes_the_date_macros_only() {
    for good in ["", "tasks/{date}", "archive/{yy}/{mm}", "tasks/{date:YYYY}"] {
        assert!(
            validate_date_dir(good).is_ok(),
            "expected {good:?} to load: {:?}",
            validate_date_dir(good)
        );
    }
    for (bad, needle) in [
        ("tasks/{template}", "unknown dir macro: {template}"),
        ("tasks/{assignee}", "unknown dir macro: {assignee}"),
        ("/tasks", "dir must be relative to the project root"),
        ("../out", "dir must not hold `.` or `..`"),
    ] {
        match validate_date_dir(bad) {
            Ok(()) => panic!("expected {bad:?} to be refused"),
            Err(err) => assert!(err.contains(needle), "{bad}: {err}"),
        }
    }
}
