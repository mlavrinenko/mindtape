#![allow(clippy::unwrap_used, clippy::many_single_char_names)]

use chrono::NaiveDate;

use super::super::tests::assert_failure;
use super::{
    apply_edits, count_edit, due_start_edits, on_call, set_recurred_from, shift_start, status_edit,
};
use crate::task_edit::task_with;

const SOURCE: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  priority: 3,
  x-due: on(2026, 6, 8),
  start: on(2026, 6, 6),
  recur: every(weeks: 1, count: 5),
)

== Body
"#
);

const SOURCE_NO_RECUR_LINKS: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  priority: 3,
  recur: every(weeks: 1),
)
"#
);

const SOURCE_WITH_LINKS: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  priority: 3,
  links: edge("depends-on", "other.typ"),
  recur: every(weeks: 1),
)
"#
);

/// An occurrence that is itself a spawn: it already carries the
/// `recurred-from` edge pointing at the hop before it.
const SOURCE_ALREADY_SPAWNED: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  priority: 3,
  links: edge("depends-on", "other.typ") + edge("recurred-from", "chore.typ"),
  recur: every(weeks: 1),
)
"#
);

/// The same, with a noted edge, the case a re-render would flatten.
const SOURCE_NOTED_LINKS: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  links: edge("related", "other.typ")[same _room_] + edge("recurred-from", "chore.typ"),
  recur: every(weeks: 1),
)
"#
);

/// The already-spawned links argument plus an edge helper call elsewhere in
/// the document (a body `related`), that is, outside the `links:` value range.
const SOURCE_BODY_EDGE_CALL: &str = mindtape::typst_task!(
    r#"(
  title: "Water plants",
  status: done(2026, 6, 1),
  priority: 3,
  links: edge("depends-on", "other.typ") + edge("recurred-from", "chore.typ"),
  recur: every(weeks: 1),
)

== Body
#edge("related", "body.typ")
"#
);

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// `source` after `set_recurred_from` points its recurrence at `target` under
/// `kind`, applied.
fn recurred(source: &str, target: &str, kind: &str) -> String {
    let edit = set_recurred_from(source, target, kind).unwrap();
    apply_edits(source, vec![edit]).unwrap()
}

/// Assert `result` contains `needle`.
fn assert_contains(result: &str, needle: &str) {
    assert!(result.contains(needle), "{result}");
}

fn assert_edit_error<T: std::fmt::Debug>(result: crate::diag::Result<T>, message: &str) {
    assert_contains(&crate::diag::plain(&result.unwrap_err()), message);
}

fn edit_count(source: &str, count: Option<u32>) -> crate::diag::Result<Option<typst_edit::Edit>> {
    count_edit(source, &task_with(source)?, count)
}

#[test]
fn on_call_renders_typst_source() {
    assert_eq!(on_call(date(2026, 6, 18)), "on(2026, 6, 18)");
}

#[test]
fn shift_start_moves_by_the_due_delta() {
    let shifted = shift_start(
        Some(date(2026, 6, 8)),
        Some(date(2026, 6, 6)),
        date(2026, 6, 15),
    );
    assert_eq!(shifted, Some(date(2026, 6, 13)));
}

#[test]
fn shift_start_none_without_both_dates() {
    assert_eq!(
        shift_start(None, Some(date(2026, 6, 6)), date(2026, 6, 15)),
        None
    );
    assert_eq!(
        shift_start(Some(date(2026, 6, 8)), None, date(2026, 6, 15)),
        None
    );
}

#[test]
fn due_start_edits_sets_both_when_start_given() {
    let call = task_with(SOURCE).unwrap();
    let edits = due_start_edits(
        SOURCE,
        &call,
        "x-due",
        date(2026, 6, 15),
        Some(date(2026, 6, 13)),
    )
    .unwrap();
    let result = apply_edits(SOURCE, edits).unwrap();
    assert!(result.contains("x-due: on(2026, 6, 15)"));
    assert!(result.contains("start: on(2026, 6, 13)"));
}

#[test]
fn due_start_edits_skips_start_when_no_shift() {
    let call = task_with(SOURCE).unwrap();
    let edits = due_start_edits(SOURCE, &call, "x-due", date(2026, 6, 15), None).unwrap();
    let result = apply_edits(SOURCE, edits).unwrap();
    assert!(result.contains("x-due: on(2026, 6, 15)"));
    assert!(
        result.contains("start: on(2026, 6, 6)"),
        "start left untouched"
    );
}

#[test]
fn status_edit_stamps_the_initial_legend_value() {
    // `Config::default()` alone carries an empty legend (the deliberate
    // unconstrained shape); the embedded floor is what supplies the shipped
    // "proposed" first value, same as a real project sees.
    let config = mindtape::parse_config("").unwrap();
    let call = task_with(SOURCE).unwrap();
    let (edit, expected) = status_edit(SOURCE, &call, &config, date(2026, 6, 15)).unwrap();
    let result = apply_edits(SOURCE, vec![edit]).unwrap();
    // The embedded floor's first non-terminal legend value is "proposed".
    assert!(result.contains("proposed(2026, 6, 15)"));
    assert_eq!(expected.name, "proposed");
    assert_eq!(expected.date.as_deref(), Some("2026-06-15"));
    assert_eq!(expected.note, None);
}

#[test]
fn set_recurred_from_creates_links_when_absent() {
    let result = recurred(SOURCE_NO_RECUR_LINKS, "chore", "recurred-from");
    assert_contains(&result, r#"links: edge("recurred-from", "chore.typ"),"#);
}

#[test]
fn set_recurred_from_writes_the_configured_kind() {
    let result = recurred(SOURCE_NO_RECUR_LINKS, "chore", "follows");
    assert_contains(&result, r#"links: edge("follows", "chore.typ"),"#);
}

#[test]
fn set_recurred_from_preserves_existing_edges() {
    let result = recurred(SOURCE_WITH_LINKS, "chore", "recurred-from");
    assert_contains(
        &result,
        r#"edge("depends-on", "other.typ") + edge("recurred-from", "chore.typ")"#,
    );
}

/// Spawning from an occurrence that is itself a spawn replaces its own
/// recurrence edge rather than adding to it. The default kind allows one edge
/// per task, so appending wrote an occurrence `mt check` refuses, and that is
/// every second hop of the ordinary recurrence loop, not a corner.
#[test]
fn set_recurred_from_replaces_the_predecessors_own_edge() {
    let result = recurred(SOURCE_ALREADY_SPAWNED, "chore-2026-06-08", "recurred-from");
    assert_contains(
        &result,
        r#"links: edge("depends-on", "other.typ") + edge("recurred-from", "chore-2026-06-08.typ")"#,
    );
    assert!(
        !result.contains(r#"edge("recurred-from", "chore.typ")"#),
        "the older hop must not survive: {result}"
    );
}

#[test]
fn set_recurred_from_replaces_a_legacy_named_edge() {
    // A historical occurrence written before the named helpers moved into the
    // project prelude. Its legacy `recurred-from(...)` still names the hop to
    // replace, and the legacy `depends-on(...)` beside it must survive.
    let source = SOURCE_WITH_LINKS.replace(
        r#"edge("depends-on", "other.typ")"#,
        r#"depends-on("other.typ") + recurred-from("chore.typ")"#,
    );
    let result = recurred(&source, "chore-2026-06-08", "recurred-from");
    assert_contains(
        &result,
        r#"links: depends-on("other.typ") + edge("recurred-from", "chore-2026-06-08.typ")"#,
    );
    assert!(
        !result.contains(r#"recurred-from("chore.typ")"#),
        "the older hop must not survive: {result}"
    );
}

/// A renamed recurrence kind replaces only edges of that kind. The old
/// predecessor edge goes, the older kind name survives on other kinds, and the
/// new edge uses the configured kind.
#[test]
fn set_recurred_from_replaces_a_renamed_kind_edge() {
    let source = SOURCE_ALREADY_SPAWNED.replace("recurred-from", "follows");
    let result = recurred(&source, "chore-2026-06-08", "follows");
    assert_contains(
        &result,
        r#"links: edge("depends-on", "other.typ") + edge("follows", "chore-2026-06-08.typ")"#,
    );
    assert!(
        !result.contains(r#"edge("follows", "chore.typ")"#),
        "the older hop must not survive: {result}"
    );
}

/// A note's markup passes through verbatim rather than being re-rendered: the
/// rewrite copies the surviving calls out of the source by span rather than
/// rebuilding them.
#[test]
fn set_recurred_from_keeps_a_noted_edge_verbatim() {
    let result = recurred(SOURCE_NOTED_LINKS, "chore-2026-06-08", "recurred-from");
    assert_contains(&result, r#"edge("related", "other.typ")[same _room_]"#);
}

/// An edge helper call outside the `links:` value's byte range is not part of
/// the argument, so it must not enter the replacement scan. Including it makes
/// the gap check fail, the rewrite bail, and the predecessor's own
/// `recurred-from` survive as a duplicate.
#[test]
fn set_recurred_from_ignores_edges_outside_the_links_value() {
    let result = recurred(SOURCE_BODY_EDGE_CALL, "chore-2026-06-08", "recurred-from");
    assert!(
        !result.contains(r#"edge("recurred-from", "chore.typ")"#),
        "the older hop must not survive: {result}"
    );
    assert_contains(&result, r#"edge("recurred-from", "chore-2026-06-08.typ")"#);
    assert!(
        result.contains(r#"edge("related", "body.typ")"#),
        "the body edge must be left untouched: {result}"
    );
}

#[test]
fn set_recurred_from_preserves_a_custom_wrapper_beside_the_edge() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Water plants",
  links: my-helper("other.typ")[why] + edge("recurred-from", "chore.typ"),
)

== Body
#my-helper("body.typ")
"#
    );
    let result = recurred(source, "chore-2026-06-08", "recurred-from");
    assert_contains(
        &result,
        r#"links: my-helper("other.typ")[why] + edge("recurred-from", "chore-2026-06-08.typ")"#,
    );
    assert!(
        result.contains(r#"#my-helper("body.typ")"#),
        "body call must stay untouched: {result}"
    );
}

#[test]
fn set_recurred_from_keeps_an_ambiguous_unrelated_wrapper() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Water plants",
  links: my-helper("other.typ", style: "tag") + edge("recurred-from", "chore.typ"),
)
"#
    );
    let result = recurred(source, "chore-2026-06-08", "recurred-from");
    assert_contains(
        &result,
        r#"my-helper("other.typ", style: "tag") + edge("recurred-from", "chore-2026-06-08.typ")"#,
    );
}

#[test]
fn partial_expression_cannot_gain_a_second_predecessor() {
    let source = mindtape::typst_task!(r#"(links: variable + edge("previous", "chore.typ"))"#);
    assert!(set_recurred_from(source, "next", "previous").is_err());
}

#[test]
fn set_recurred_from_appends_beside_an_unknown_wrapper_name() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Water plants",
  links: my-recur("chore.typ"),
)
"#
    );
    let result = recurred(source, "chore-2026-06-08", "recurred-from");
    assert_contains(
        &result,
        r#"links: my-recur("chore.typ") + edge("recurred-from", "chore-2026-06-08.typ")"#,
    );
}

#[test]
fn set_recurred_from_refuses_an_ambiguous_recurrence_edge() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Water plants",
  links: edge("recurred-from", target) + depends-on("other.typ"),
)
"#
    );
    assert_edit_error(
        set_recurred_from(source, "chore-2026-06-08", "recurred-from"),
        "ambiguous recurrence edge",
    );
}

#[test]
fn count_edit_leaves_an_unbounded_rule_alone() {
    assert!(edit_count(SOURCE_NO_RECUR_LINKS, None).unwrap().is_none());
}

#[test]
fn count_edit_ignores_an_unused_every_before_recur() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Water plants",
  recur: rrule("FREQ=WEEKLY", count: 1),
)
"#
    )
    .replace("#show:", "#let unused = every(days: 1, count: 99)\n#show:");
    let edit = edit_count(&source, Some(0)).unwrap().unwrap();
    let result = apply_edits(&source, vec![edit]).unwrap();
    assert!(result.contains("let unused = every(days: 1, count: 99)"));
    assert!(result.contains(r#"recur: rrule("FREQ=WEEKLY", count: 0)"#));
}

#[test]
fn count_edit_refuses_ambiguous_calls_inside_recur() {
    let source = mindtape::typst_task!(
        "(recur: if true { every(days: 1, count: 2) } else { every(days: 2, count: 2) })"
    );
    assert_edit_error(
        edit_count(source, Some(1)),
        "can't tell which recurrence call to update",
    );
}

#[test]
fn a_project_with_no_statuses_cannot_stamp_a_fresh_occurrence() {
    let call = task_with(SOURCE).unwrap();
    let result = status_edit(
        SOURCE,
        &call,
        &mindtape::Config::default(),
        date(2026, 6, 18),
    );
    assert_failure(
        result,
        "error: can't stamp a fresh occurrence: [tasks.status] is empty\n\
         hint: declare the statuses in [tasks.status]\n",
    );
}

#[test]
fn a_count_without_a_recur_call_to_update_says_what_is_missing() {
    assert_failure(
        edit_count(SOURCE_WITH_LINKS_NO_CALL, Some(3)),
        "error: can't find the every() or rrule() call to update its count\n",
    );
}

#[test]
fn overlapping_edits_are_reported_as_a_failed_apply() {
    let call = task_with(SOURCE).unwrap();
    let edit = |text: &str| typst_edit::Edit::new(call.range.clone(), text.to_owned());
    assert_edit_error(
        apply_edits(SOURCE, vec![edit("a"), edit("b")]),
        "error: can't apply the edits: ",
    );
}

const SOURCE_WITH_LINKS_NO_CALL: &str = mindtape::typst_task!(
    r#"(title: "Water plants")
"#
);
