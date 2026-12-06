#![allow(clippy::unwrap_used)]

//! The derived-column half of [`super::tests`], split out so each file stays
//! under the repo's line cap.

use mindtape::Config;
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

/// `--json` and CSV carry the same value, and a missing one is blank in both.
/// CSV leaves a date as its ISO text, so the same `[ls] date-format` the table
/// applies does not reach it.
#[test]
fn csv_and_json_carry_the_same_derived_value() {
    let (_dir, listing) = derived_listing(dated_config(), "title,derived.score,derived.reviewed");
    let csv = rendered(&listing, OutputFormat::Csv);
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("title,derived.score,derived.reviewed"));
    assert_eq!(lines.next(), Some("Task X,6,2026-12-06"));
    assert_eq!(lines.next(), Some("Task X,,"));
    let json = rendered(&listing, OutputFormat::Json);
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value.pointer("/0/derived/score"), Some(&json!(6)));
    assert_eq!(
        value.pointer("/0/derived/reviewed"),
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
