#![allow(clippy::unwrap_used)]

//! The `x-` column's cell: one value read by the type `[tasks.fields]`
//! declares, rendered the way that type reads.
//!
//! The fixture is [`declared_fields_config`], which declares one field of each
//! shape a cell can render, plus a record for a dotted path. A serialized date
//! reads back as text. The date cases pin that a warm load formats it the way a
//! cold load's `datetime` formats.

use std::collections::BTreeMap;

use mindtape::config::{Atom, DisplayRule, Legend, LegendEntry, Shape};
use mindtape::test_support::{bare_task, declared_fields_config, typed_field};
use mindtape::{Config, FieldValue, Status, Task};
use typst_harvest::HVal;

use super::{cell, derived_cell, derived_raw, raw, render};

/// [`declared_fields_config`] with `[ls] date-format` set.
fn dated(date_format: &str) -> Config {
    let mut config = declared_fields_config();
    config.ls.date_format = Some(date_format.to_owned());
    config
}

/// A config declaring one `x-` field of `ty`, with `[ls] date-format` set.
fn declaring(name: &str, ty: Shape, date_format: &str) -> Config {
    let mut config = dated(date_format);
    config.tasks.fields.insert(name.to_owned(), typed_field(ty));
    config
}

/// A task carrying `name` as `value`.
fn holding(name: &str, value: HVal) -> Task {
    let mut task = bare_task("t");
    task.extras.insert(name.to_owned(), value);
    task
}

/// A task carrying `name` as a list of `items`.
fn holding_list(name: &str, items: Vec<HVal>) -> Task {
    holding(name, HVal::Array(items))
}

/// The table cell's text for `name` on `task`.
fn text(task: &Task, name: &str, config: &Config) -> String {
    cell(task, name, config).text
}

#[test]
fn a_scalar_reads_by_its_declared_type() {
    let config = declared_fields_config();
    let cases = [
        ("x-machine", HVal::Str("alpha".to_owned()), "alpha"),
        ("x-points", HVal::Float(3.0), "3"),
        ("x-points", HVal::Float(2.5), "2.5"),
        ("x-count", HVal::Int(7), "7"),
        ("x-shipped", HVal::Bool(true), "true"),
        ("x-shipped", HVal::Bool(false), "false"),
    ];
    for (name, value, expected) in cases {
        assert_eq!(
            text(&holding(name, value), name, &config),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_list_joins_its_elements() {
    let config = declared_fields_config();
    let owners = holding_list(
        "x-owners",
        vec![HVal::Str("alpha".to_owned()), HVal::Str("beta".to_owned())],
    );
    assert_eq!(text(&owners, "x-owners", &config), "alpha, beta");
    let scores = holding_list("x-scores", vec![HVal::Int(3), HVal::Float(2.5)]);
    assert_eq!(text(&scores, "x-scores", &config), "3, 2.5");
}

#[test]
fn a_date_reads_through_the_configured_format() {
    let config = dated("DD.MM.YYYY");
    let cold = holding("x-due", HVal::Date("2026-11-28".to_owned()));
    let warm = holding("x-due", HVal::Str("2026-11-28".to_owned()));
    assert_eq!(text(&cold, "x-due", &config), "28.11.2026");
    assert_eq!(text(&warm, "x-due", &config), "28.11.2026");
}

#[test]
fn a_date_defaults_to_iso() {
    let task = holding("x-due", HVal::Date("2026-11-28".to_owned()));
    assert_eq!(
        text(&task, "x-due", &declared_fields_config()),
        "2026-11-28"
    );
}

#[test]
fn csv_leaves_a_date_as_its_iso_text() {
    let task = holding("x-due", HVal::Date("2026-11-28".to_owned()));
    assert_eq!(raw(&task, "x-due", &dated("DD.MM.YYYY")), "2026-11-28");
}

#[test]
fn a_date_list_formats_every_element() {
    let config = declaring(
        "x-dates",
        Shape::list(Shape::atom(Atom::Date)),
        "DD.MM.YYYY",
    );
    let task = holding_list(
        "x-dates",
        vec![
            HVal::Date("2026-01-02".to_owned()),
            HVal::Date("2026-03-04".to_owned()),
        ],
    );
    assert_eq!(text(&task, "x-dates", &config), "02.01.2026, 04.03.2026");
}

#[test]
fn a_dotted_path_reads_its_leaf() {
    let task = holding(
        "x-goals",
        HVal::Dict(BTreeMap::from([("impact".to_owned(), HVal::Int(3))])),
    );
    assert_eq!(
        text(&task, "x-goals.impact", &declared_fields_config()),
        "3"
    );
}

#[test]
fn a_missing_value_is_blank() {
    let config = declared_fields_config();
    assert_eq!(text(&bare_task("t"), "x-machine", &config), "");
    let empty = holding("x-goals", HVal::Dict(BTreeMap::new()));
    assert_eq!(text(&empty, "x-goals.impact", &config), "");
}

#[test]
fn an_undeclared_field_reads_by_its_value() {
    // A declaration adds validation, not readability: with no `[tasks.fields]`
    // entry the `HVal` variant decides, and a date keeps its ISO text because
    // nothing says it is one.
    let undeclared = holding("x-ns", HVal::Date("2026-11-28".to_owned()));
    assert_eq!(
        text(&undeclared, "x-ns", &dated("DD.MM.YYYY")),
        "2026-11-28"
    );
}

#[test]
fn a_record_leaf_and_a_missing_value_render_blank() {
    // A column never reaches a record: `is_column` refuses a record root and a
    // path that resolves to one. The arm stays blank rather than printing a
    // dict's `repr`.
    assert_eq!(render(&FieldValue::Record(Vec::new()), None, None), None);
    assert_eq!(render(&FieldValue::Missing, None, None), None);
}

/// The cell drops an item the declared type cannot read, rather than leaving
/// its separator behind. `mt check` already refuses the task. This only shows
/// on an invalid file.
#[test]
fn a_list_drops_an_item_it_cannot_render() {
    let config = declared_fields_config();
    let task = holding_list("x-scores", vec![HVal::Int(1), HVal::Str("two".to_owned())]);
    assert_eq!(text(&task, "x-scores", &config), "1");
    let unreadable = holding_list("x-scores", vec![HVal::Str("two".to_owned())]);
    assert_eq!(text(&unreadable, "x-scores", &config), "");
}

#[test]
fn an_x_cell_carries_no_glyph_or_colour() {
    let task = holding("x-machine", HVal::Str("alpha".to_owned()));
    let spec = cell(&task, "x-machine", &declared_fields_config());
    assert!(spec.glyph.is_none());
    assert!(spec.color.is_none());
}

/// A config declaring `name` with `rules` as its `display`.
fn displaying(name: &str, ty: Shape, rules: Vec<DisplayRule>) -> Config {
    let mut config = declared_fields_config();
    let mut field = typed_field(ty);
    field.display = rules;
    config.tasks.fields.insert(name.to_owned(), field);
    config
}

fn rule(when: Option<&str>, value: &str, color: Option<&str>) -> DisplayRule {
    DisplayRule {
        when: when.map(str::to_owned),
        value: Some(value.to_owned()),
        color: color.map(str::to_owned),
    }
}

/// A rule with no `value`. The cell keeps its raw text and takes the color
/// alone.
fn color_only(when: Option<&str>, color: &str) -> DisplayRule {
    DisplayRule {
        when: when.map(str::to_owned),
        value: None,
        color: Some(color.to_owned()),
    }
}

#[test]
fn a_display_rule_replaces_the_cell_text() {
    let config = displaying(
        "x-difficulty",
        Shape::atom(Atom::Int),
        vec![
            rule(Some("value < 3"), "junior", None),
            rule(None, "senior", None),
        ],
    );
    assert_eq!(
        text(
            &holding("x-difficulty", HVal::Int(2)),
            "x-difficulty",
            &config
        ),
        "junior"
    );
    assert_eq!(
        text(
            &holding("x-difficulty", HVal::Int(7)),
            "x-difficulty",
            &config
        ),
        "senior"
    );
}

#[test]
fn a_display_rule_colors_the_cell() {
    let config = displaying(
        "x-difficulty",
        Shape::atom(Atom::Int),
        vec![rule(None, "junior", Some("green"))],
    );
    let spec = cell(
        &holding("x-difficulty", HVal::Int(2)),
        "x-difficulty",
        &config,
    );
    assert_eq!(spec.text, "junior");
    assert!(spec.color.is_some());
}

#[test]
fn a_dotted_path_ignores_the_root_display() {
    let config = displaying(
        "x-goals",
        Shape::record(BTreeMap::from([(
            "impact".to_owned(),
            Shape::atom(Atom::Number),
        )])),
        vec![rule(None, "root", None)],
    );
    let task = holding(
        "x-goals",
        HVal::Dict(BTreeMap::from([("impact".to_owned(), HVal::Int(3))])),
    );
    assert_eq!(text(&task, "x-goals.impact", &config), "3");
}

#[test]
fn a_missing_value_ignores_the_display() {
    let config = displaying(
        "x-difficulty",
        Shape::atom(Atom::Int),
        vec![rule(None, "junior", None)],
    );
    assert_eq!(text(&bare_task("t"), "x-difficulty", &config), "");
}

#[test]
fn csv_keeps_the_raw_value() {
    let config = displaying(
        "x-difficulty",
        Shape::atom(Atom::Int),
        vec![rule(None, "junior", None)],
    );
    let task = holding("x-difficulty", HVal::Int(2));
    assert_eq!(raw(&task, "x-difficulty", &config), "2");
}

/// `config` with a legend whose `done` status is terminal.
fn with_terminal(mut config: Config) -> Config {
    config.tasks.status = Legend {
        entries: vec![
            LegendEntry {
                value: "wip".to_owned(),
                ..LegendEntry::default()
            },
            LegendEntry {
                value: "done".to_owned(),
                terminal: true,
                ..LegendEntry::default()
            },
        ],
    };
    config
}

/// `task` in the `done` status.
fn done(mut task: Task) -> Task {
    task.status = Some(Status {
        name: "done".to_owned(),
        date: None,
        note: None,
    });
    task
}

/// A rule with no `value` keeps the raw cell text and applies the color alone.
/// It is the general form of the overdue accent.
#[test]
fn a_color_only_rule_keeps_the_cell_text() {
    let config = displaying(
        "x-due",
        Shape::atom(Atom::Date),
        vec![color_only(Some("value < datetime.today()"), "red")],
    );
    let spec = cell(
        &holding("x-due", HVal::Date("2020-01-01".to_owned())),
        "x-due",
        &config,
    );
    assert_eq!(spec.text, "2020-01-01");
    assert!(spec.color.is_some());
}

/// A terminal task skips a rule that reads `terminal`. A closed task keeps its
/// plain cell.
#[test]
fn a_terminal_task_skips_a_rule_that_reads_terminal() {
    let config = with_terminal(displaying(
        "x-due",
        Shape::atom(Atom::Date),
        vec![
            color_only(
                Some("value < datetime.today() - duration(days: 7) and not terminal"),
                "red",
            ),
            color_only(Some("value < datetime.today() and not terminal"), "yellow"),
        ],
    ));
    let open = holding("x-due", HVal::Date("2020-01-01".to_owned()));
    assert!(cell(&open, "x-due", &config).color.is_some());
    let spec = cell(&done(open), "x-due", &config);
    assert_eq!(spec.text, "2020-01-01");
    assert!(spec.color.is_none());
}

/// [`crate::test_util::derived_config`] with `rules` as the `score` collector's
/// `display`.
fn displaying_score(rules: Vec<DisplayRule>) -> Config {
    let mut config = crate::test_util::derived_config();
    let spec = config.tasks.collectors.first_mut().unwrap();
    spec.display = rules;
    config
}

/// A task carrying `derived.score` as `value`.
fn scored(value: HVal) -> Task {
    let mut task = bare_task("t");
    task.derived.insert("score".to_owned(), value);
    task
}

#[test]
fn a_derived_display_rule_replaces_the_cell_text() {
    let config = displaying_score(vec![
        rule(Some("value <= 2"), "low", None),
        rule(Some("value <= 6"), "normal", None),
        rule(None, "high", None),
    ]);
    for (value, expected) in [(1, "low"), (6, "normal"), (9, "high")] {
        assert_eq!(
            derived_cell(&scored(HVal::Int(value)), "derived.score", &config).text,
            expected,
            "{value}"
        );
    }
}

/// A derived rule colors the cell, and one with no `value` keeps the raw text.
#[test]
fn a_derived_display_rule_colors_the_cell() {
    let labelled = displaying_score(vec![rule(None, "normal", Some("yellow"))]);
    let spec = derived_cell(&scored(HVal::Int(6)), "derived.score", &labelled);
    assert_eq!(spec.text, "normal");
    assert!(spec.color.is_some());
    let colored = displaying_score(vec![color_only(Some("value <= 6"), "yellow")]);
    let spec = derived_cell(&scored(HVal::Int(6)), "derived.score", &colored);
    assert_eq!(spec.text, "6");
    assert!(spec.color.is_some());
}

#[test]
fn a_missing_derived_value_ignores_the_display() {
    let config = displaying_score(vec![rule(None, "normal", None)]);
    assert_eq!(
        derived_cell(&bare_task("t"), "derived.score", &config).text,
        ""
    );
}

#[test]
fn csv_keeps_the_raw_derived_value() {
    let config = displaying_score(vec![rule(None, "normal", Some("yellow"))]);
    assert_eq!(
        derived_raw(&scored(HVal::Int(6)), "derived.score", &config),
        "6"
    );
}

#[test]
fn a_dotted_derived_path_ignores_the_collector_display() {
    let config = mindtape::parse_config(
        "[[tasks.collectors]]\nname = \"goals\"\nwhen = \"false\"\n\
         query = { section = \"Changes\", pattern = \"x\" }\n\
         returns = { type = \"object\", properties = { effect = \"string\" } }\n\
         display = [{ value = \"root\" }]\n",
    )
    .unwrap();
    let mut task = bare_task("t");
    task.derived.insert(
        "goals".to_owned(),
        HVal::Dict(BTreeMap::from([(
            "effect".to_owned(),
            HVal::Str("big".to_owned()),
        )])),
    );
    assert_eq!(
        derived_cell(&task, "derived.goals.effect", &config).text,
        "big"
    );
}

/// A boolean cell reads the word it spells, not its typst or JSON form.
#[test]
fn a_boolean_cell_reads_true_and_false() {
    let config = declaring("x-shipped", Shape::atom(Atom::Bool), "%Y-%m-%d");
    assert_eq!(
        text(
            &holding("x-shipped", HVal::Bool(true)),
            "x-shipped",
            &config
        ),
        "true"
    );
    assert_eq!(
        text(
            &holding("x-shipped", HVal::Bool(false)),
            "x-shipped",
            &config
        ),
        "false"
    );
}
