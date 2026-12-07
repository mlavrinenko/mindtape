//! `[tasks.fields.<name>] type.enum`, `default` and `examples` take the literal the
//! field's `type` spells, and `mt check` compares a held value canonically on
//! every type.
//!
//! The warm/cold pair is the point of the date case. The cache writes JSON,
//! which has no date type. A cold load hands validation an `HVal::Date`, and a
//! warm one the `YYYY-MM-DD` text it reads back as. Both loads must reach the
//! same verdict on the same tree.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::path::Path;

use crate::support;

/// A project declaring one field of each scalar type, each with an `enum` list
/// written as its own literal.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
     [tasks.fields.x-points]\ntype = { type = \"number\", enum = [1, 2, 3] }\n\n\
     [tasks.fields.x-count]\ntype = { type = \"integer\", enum = [\"3\"] }\n\n\
     [tasks.fields.x-shipped]\ntype = { type = \"boolean\", enum = [true] }\n\n\
     [tasks.fields.x-due]\ntype = { type = \"date\", enum = [\"2026-1-1\"] }\n\n\
     [tasks.fields.x-scores]\ntype = { type = \"array\", items = { type = \"number\", enum = [3, 4] } }\n";

/// A task holding `extras` as its `x-` fields.
fn task(extras: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n\n#show: task.with(\n  \
         title: \"T\",\n  status: proposed(2026, 1, 1),\n  {extras},\n)\n"
    )
}

/// A project with [`CONFIG`] and one task per `(name, extras)` pair.
fn project(tasks: &[(&str, &str)]) -> tempfile::TempDir {
    let sources: Vec<String> = tasks.iter().map(|(_, extras)| task(extras)).collect();
    let files: Vec<(&str, &str)> = tasks
        .iter()
        .zip(&sources)
        .map(|((name, _), source)| (*name, source.as_str()))
        .collect();
    support::scaffold_config(CONFIG, &files)
}

/// `mt check` in `dir`: whether it passed and what it printed.
fn check(dir: &Path) -> (bool, String) {
    let out = support::run(dir, &["check"]);
    support::text_of(&out)
}

/// A value inside the set passes on every scalar type. One outside it draws a
/// refusal that lists the values the field accepts.
#[test]
fn a_value_outside_the_set_is_refused_on_every_scalar_type() {
    let dir = project(&[(
        "score.typ",
        "x-points: 4, x-count: 9, x-shipped: false, x-due: on(2026, 2, 2)",
    )]);
    let (ok, text) = check(dir.path());
    assert!(!ok, "{text}");
    for want in [
        "x-points: `4` is not an allowed value",
        "x-count: `9` is not an allowed value",
        "x-shipped: `false` is not an allowed value",
        "x-due: `2026-02-02` is not an allowed value",
    ] {
        assert!(text.contains(want), "{want} missing from {text}");
    }
    assert!(text.contains("use one of: 1, 2, 3"), "{text}");
}

/// A value inside the set passes on every scalar type, including a `date`
/// written in the short form the config used.
#[test]
fn a_value_inside_the_set_passes_on_every_scalar_type() {
    let dir = project(&[(
        "score.typ",
        "x-points: 2, x-count: 3, x-shipped: true, x-due: on(2026, 1, 1)",
    )]);
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// The same tree reaches the same verdict cold and warm, for a `date` field
/// whose `enum` entry takes the short form.
#[test]
fn a_date_field_reaches_the_same_verdict_cold_and_warm() {
    let dir = project(&[
        ("inside.typ", "x-due: on(2026, 1, 1)"),
        ("outside.typ", "x-due: on(2026, 2, 2)"),
    ]);
    let cold = check(dir.path());
    // The first run wrote the cache the second one reads, so the pair really is
    // a cold load and a warm one rather than two cold ones.
    assert!(
        dir.path().join(".mindtape/cache").is_dir(),
        "the cold run must leave a cache for the warm one"
    );
    let warm = check(dir.path());
    assert!(!cold.0, "{}", cold.1);
    assert_eq!(cold, warm, "a warm load must agree with the cold one");
    assert!(
        cold.1
            .contains("x-due: `2026-02-02` is not an allowed value"),
        "{}",
        cold.1
    );
    assert!(
        !cold.1.contains("inside.typ"),
        "the value inside the set must pass: {}",
        cold.1
    );
}

/// A `["number"]` list compares canonically, so `(3, 3.0)` is one entry twice
/// and `(3, 4)` passes.
#[test]
fn a_number_list_compares_canonically() {
    let dir = project(&[("twice.typ", "x-scores: (3, 3.0)")]);
    let (ok, text) = check(dir.path());
    assert!(!ok, "{text}");
    assert!(text.contains("`3` is listed twice"), "{text}");

    let dir = project(&[("fine.typ", "x-scores: (3, 4)")]);
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// `mt check` on a project whose config is `config`, which must fail to load.
/// Returns everything the run printed.
fn refused_config(config: &str) -> String {
    let dir = support::scaffold_config(config, &[]);
    let (ok, text) = check(dir.path());
    assert!(!ok, "{text}");
    text
}

/// An `enum` entry the field's type cannot read fails config load, naming the
/// entry and the type, rather than loading and refusing every task.
#[test]
fn an_enum_entry_the_type_cannot_read_fails_load() {
    let text = refused_config(
        "[tasks]\nroots = [\"tasks\"]\n\n\
         [tasks.fields.x-points]\ntype = { type = \"number\", enum = [\"three\"] }\n",
    );
    assert!(
        text.contains("tasks.fields.x-points.type.enum: `three` is not a number"),
        "{text}"
    );
}

/// A record's values belong to its leaves. `enum` on a record fails load with
/// a message that says `mt` doesn't support it yet.
#[test]
fn an_enum_list_on_a_record_is_not_supported_yet() {
    let text = refused_config(
        "[tasks]\nroots = [\"tasks\"]\n\n\
         [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { impact = \"number\" }, enum = [\"a\"] }\n",
    );
    assert!(
        text.contains("tasks.fields.x-goals.enum: not supported yet"),
        "{text}"
    );
}

/// A record field's example fills the leaf slots `mt add` splices into the
/// built-in template, and the record reaches the checked task as the Typst
/// source a task writes. Without the example the leaf slot is unfillable, and
/// the built-in template's breach is a warning.
#[test]
fn a_record_example_fills_the_built_in_template_slot() {
    let config = "[tasks]\nroots = [\"tasks\"]\n\
         [tasks.fields.x-priority]\n\
         type = { type = \"object\", properties = { impact = \"integer\" } }\n\
         required = true\n";
    let dir = support::scaffold_config(config, &[]);
    let (_, text) = check(dir.path());
    assert!(
        text.contains("slot `x-priority.impact` has no example"),
        "{text}"
    );
    let dir = support::scaffold_config(&format!("{config}examples = [{{ impact = 3 }}]\n"), &[]);
    let (ok, text) = check(dir.path());
    assert!(ok && !text.contains("x-priority"), "{text}");
}
