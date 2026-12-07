#![allow(clippy::unwrap_used)]

//! The derived-column half of [`super::tests`], split out so each file stays
//! under the repo's line cap.

use mindtape::Config;
use mindtape::config::DisplayRule;
use mindtape::test_support::TASK_SRC as TASK;
use serde_json::json;
use typst_harvest::HVal;

use super::tests::default_args;
use super::{Listing, resolve_and_select};
use crate::render::output::OutputFormat;

// --- a derived field is a column
// (`truth/tasks/2026-12/let-a-derived-field-be-a-column.typ`) --

/// The date format both render tests set, so a cell that ignores
/// `[ls] date-format` prints `2026-12-06` and fails the assertion.
const DATE_FORMAT: &str = "DD.MM.YYYY";

/// [`crate::test_util::derived_config`] with a non-default `[ls] date-format`.
fn dated_config() -> Config {
    let mut config = crate::test_util::derived_config();
    config.ls.date_format = Some(DATE_FORMAT.to_owned());
    config
}

/// A listing over two tasks, the first carrying every derived value and the
/// second none, with `columns` requested through `--columns`.
fn derived_listing(config: Config, columns: &str) -> (tempfile::TempDir, Listing) {
    let (dir, project) =
        crate::test_util::make_project(&[("a.typ", TASK), ("b.typ", TASK)], config);
    let mut args = default_args();
    args.flags.columns = Some(columns.to_owned());
    let mut listing = resolve_and_select(&args, project).unwrap();
    let task = listing.tasks.first_mut().unwrap();
    task.derived.insert("score".to_owned(), HVal::Int(6));
    task.derived
        .insert("reviewed".to_owned(), HVal::Date("2026-12-06".to_owned()));
    task.derived.insert(
        "changes".to_owned(),
        HVal::Array(vec![HVal::Str("src/a.rs".to_owned())]),
    );
    (dir, listing)
}

/// `listing` rendered in `format`, with no envelope.
fn rendered(listing: &Listing, format: OutputFormat) -> String {
    crate::render::output::render(&listing.tasks, format, listing.render_ctx(), None).unwrap()
}

/// The table renders each derived cell by the collector's `returns` type: a
/// number as digits, a date through `[ls] date-format`, a list joined, and a
/// missing value blank.
#[test]
fn a_derived_column_renders_by_its_returns_type() {
    let (_dir, listing) = derived_listing(
        dated_config(),
        "title,derived.score,derived.reviewed,derived.changes",
    );
    let table = rendered(&listing, OutputFormat::Table);
    let mut lines = table.lines();
    let header = lines.next().unwrap();
    for label in ["TITLE", "SCORE", "REVIEWED", "CHANGES"] {
        assert!(header.contains(label), "{header}");
    }
    let filled = lines.next().unwrap();
    for cell in ["6", "06.12.2026", "src/a.rs"] {
        assert!(filled.contains(cell), "{filled}");
    }
    let blank = lines.next().unwrap();
    assert!(!blank.contains('6'), "{blank}");
    assert!(!blank.contains("06.12.2026"), "{blank}");
}

/// `listing` rendered as CSV and as JSON.
fn csv_and_json(listing: &Listing) -> (String, serde_json::Value) {
    let csv = rendered(listing, OutputFormat::Csv);
    let json = rendered(listing, OutputFormat::Json);
    (csv, serde_json::from_str(&json).unwrap())
}

/// `--json` and CSV carry the same value, and a missing one is blank in both.
/// CSV leaves a date as its ISO text, so the same `[ls] date-format` the table
/// applies does not reach it.
#[test]
fn csv_and_json_carry_the_same_derived_value() {
    let (_dir, listing) = derived_listing(dated_config(), "title,derived.score,derived.reviewed");
    let (csv, payload) = csv_and_json(&listing);
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("title,derived.score,derived.reviewed"));
    assert_eq!(lines.next(), Some("Task X,6,2026-12-06"));
    assert_eq!(lines.next(), Some("Task X,,"));
    assert_eq!(payload.pointer("/0/derived/score"), Some(&json!(6)));
    assert_eq!(
        payload.pointer("/0/derived/reviewed"),
        Some(&json!("2026-12-06"))
    );
}

/// The vocabulary refuses a derived record's root, as it refuses a declared
/// record's, and names a leaf that is a column.
#[test]
fn a_derived_record_root_is_refused() {
    let config = mindtape::parse_config(
        "[[tasks.collectors]]\nname = \"goals\"\nwhen = \"false\"\nquery = { section = \"Changes\", pattern = \"x\" }\nreturns = { type = \"object\", properties = { effect = \"string\" } }\n",
    )
    .unwrap();
    let (_dir, project) = crate::test_util::make_project(&[("a.typ", TASK)], config);
    let mut args = default_args();
    args.flags.columns = Some("derived.goals".to_owned());
    let err = resolve_and_select(&args, project).err().unwrap();
    crate::diag::assert_plain(
        &err,
        "error: unknown column: 'derived.goals'\nhint: name a leaf, such as derived.goals.effect\n",
    );
}

// --- a collector carries a display
// (`truth/tasks/2026-12/let-a-collector-carry-a-display.typ`) --

/// [`dated_config`] with the `score` collector's `display` rules: one band per
/// value, so a cell that ignores them prints the digits.
fn labelled_config() -> Config {
    let mut config = dated_config();
    let spec = config.tasks.collectors.first_mut().unwrap();
    spec.display = vec![
        display_rule("value <= 2", "🟢 low", "green"),
        display_rule("value <= 6", "🟡 normal", "yellow"),
        display_rule("value <= 9", "🔴 high", "red"),
    ];
    config
}

fn display_rule(when: &str, value: &str, color: &str) -> DisplayRule {
    DisplayRule {
        when: Some(when.to_owned()),
        value: Some(value.to_owned()),
        color: Some(color.to_owned()),
    }
}

/// The table shows the rule's text in place of the derived value.
#[test]
fn a_derived_display_rule_labels_the_table_cell() {
    let (_dir, listing) = derived_listing(labelled_config(), "title,derived.score");
    let table = rendered(&listing, OutputFormat::Table);
    let mut lines = table.lines();
    assert!(lines.next().unwrap().contains("SCORE"));
    let filled = lines.next().unwrap();
    assert!(filled.contains("🟡 normal"), "{filled}");
    assert!(!filled.contains('6'), "{filled}");
}

/// CSV and `--json` carry the raw value, not the rule's text.
#[test]
fn csv_and_json_keep_the_raw_derived_value() {
    let (_dir, listing) = derived_listing(labelled_config(), "title,derived.score");
    let (csv, payload) = csv_and_json(&listing);
    assert_eq!(csv, "title,derived.score\nTask X,6\nTask X,\n");
    assert_eq!(payload.pointer("/0/derived/score"), Some(&json!(6)));
}

/// A sort orders by the raw value. The labels sort the other way round, since
/// `🔴` precedes `🟡`, so a label-backed sort would put the lower score first.
#[test]
fn a_sort_reads_the_raw_derived_value() {
    let (_dir, mut listing) = derived_listing(labelled_config(), "title,derived.score");
    let second = listing.tasks.get_mut(1).unwrap();
    second.derived.insert("score".to_owned(), HVal::Int(9));
    mindtape::sort::sort_by_specs(
        &mut listing.tasks,
        &["derived.score:desc".to_owned()],
        &listing.config,
        &listing.readiness,
    )
    .unwrap();
    let table = rendered(&listing, OutputFormat::Table);
    let mut lines = table.lines();
    lines.next();
    assert!(lines.next().unwrap().contains("🔴 high"));
    assert!(lines.next().unwrap().contains("🟡 normal"));
}
