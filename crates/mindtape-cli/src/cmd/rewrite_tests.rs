//! The inbound-edge walk retargets a stem for `mt mv`, strips or repoints an
//! edge for `mt rm`, and sweeps the operator both rely on. These cases pin each
//! of those.

#![allow(clippy::unwrap_used)]

use std::collections::{HashMap, HashSet};

use swhid_mint::{Kind, Swhid};

use super::{
    retarget_raw, splice, strip_edits, sweep_operator, task_with, tombstone_edits, whole_links_edit,
};

/// An edit the source cannot hold is a refusal that reports the file, not a
/// panic and not a half-spliced source.
#[test]
fn a_splice_the_source_cannot_hold_is_refused() {
    let edit = typst_edit::Edit::new(200..201, "\"x\"");
    let err = splice("short", vec![edit], std::path::Path::new("tasks/beta.typ")).unwrap_err();
    let text = crate::diag::plain(&err);
    assert!(text.contains("can't rewrite links"), "{text}");
    assert!(text.contains("tasks/beta.typ"), "{text}");
}

fn ids(values: &[&str]) -> HashSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// A revision SWHID for `path`, as `mt rm` mints one.
fn swhid(path: &str) -> Swhid {
    Swhid {
        kind: Kind::Revision,
        hash: "0".repeat(40),
        path: Some(path.to_owned()),
    }
}

/// `raw` retargeted to the stem `new` reads as `expected`.
fn retargets(raw: &str, expected: &str) {
    assert_eq!(retarget_raw(raw, "new"), expected);
}

#[test]
fn retargeting_keeps_the_relative_prefix_and_the_extension() {
    retargets("old.typ", "new.typ");
    retargets("../sub/old.typ", "../sub/new.typ");
}

#[test]
fn retargeting_a_bare_stem_invents_no_extension() {
    retargets("old", "new");
    retargets("sub/old", "sub/new");
}

#[test]
fn retargeting_replaces_the_whole_stem_dots_included() {
    retargets("old.task-260101.typ", "new.typ");
}

#[test]
fn retargeting_a_hidden_target_reads_the_leading_dot_as_a_name() {
    retargets(".hidden", "new");
    retargets("../.hidden", "../new");
}

/// The wrapping whitespace on either side of an edge belongs to the operator
/// sweep. Removing `edge` from `a + edge` must take the ` + ` too, whatever
/// whitespace the author used, or a dangling operator remains.
#[test]
fn sweep_attaches_a_leading_operator_and_its_whitespace() {
    assert_eq!(sweep_operator(4..8, "a + edge"), 1..8);
}

#[test]
fn sweep_attaches_a_trailing_operator_and_its_whitespace() {
    assert_eq!(sweep_operator(0..4, "edge + b"), 0..7);
}

/// The sweep counts the whitespace after a trailing `+` from the byte after the
/// operator, so each side can carry a different run length.
#[test]
fn sweep_counts_whitespace_on_only_one_side_of_a_trailing_operator() {
    assert_eq!(sweep_operator(0..4, "edge+  b"), 0..7);
    assert_eq!(sweep_operator(0..4, "edge +b"), 0..6);
}

#[test]
fn sweep_reads_a_leading_operator_without_whitespace_before_it() {
    assert_eq!(sweep_operator(3..7, "a+ edge"), 1..7);
}

/// The scan stops at the start of the source rather than reading past it. An
/// all-whitespace prefix (or one that reaches index 0 before a `+`) is where an
/// inclusive bound would underflow.
#[test]
fn sweep_stops_at_the_start_of_the_source_without_underflow() {
    assert_eq!(sweep_operator(2..2, "  "), 2..2);
    assert_eq!(sweep_operator(4..4, "  + "), 0..4);
}

/// Two removed edges in one sum either side of a `+` overlap after the operator
/// sweep, so they splice as one range rather than two adjacent edits.
#[test]
fn overlapping_removals_merge_into_one_range() {
    let strip = ids(&["a", "b"]);
    let (ranges, stripped) = strip_edits(
        "#let x = depends-on(\"a.typ\") + depends-on(\"b.typ\")",
        |id| strip.contains(id),
    );
    assert_eq!(ranges.len(), 1, "{ranges:?}");
    assert_eq!(stripped, 2);
}

/// Removals with a kept edge between them stay separate, or the merge would
/// delete the kept edge with them.
#[test]
fn separated_removals_stay_separate() {
    let strip = ids(&["a", "b"]);
    let (ranges, stripped) = strip_edits(
        "#let x = depends-on(\"a.typ\") + depends-on(\"keep.typ\") + depends-on(\"b.typ\")",
        |id| strip.contains(id),
    );
    assert_eq!(ranges.len(), 2, "{ranges:?}");
    assert_eq!(stripped, 2);
}

/// The whole-`links:` end is the end of the merged edits that start inside the
/// value. An edit beginning exactly at the value's end is outside it and must
/// not stretch the removal any further.
#[test]
#[allow(clippy::single_range_in_vec_init)]
fn whole_links_edit_extends_the_end_from_ranges_inside_the_value_only() {
    let source = "#show: task.with(title: \"T\", links: \"abc\")\n";
    let value = task_with(source)
        .unwrap()
        .named("links")
        .unwrap()
        .value_range
        .clone();
    let runs_past_the_value = vec![value.start..value.end + 1];
    let starts_at_the_value_end = vec![value.start..value.end, value.end..value.end + 2];
    assert_eq!(
        whole_links_edit(source, &runs_past_the_value).map(|range| range.end),
        Some(value.end + 1)
    );
    assert_eq!(
        whole_links_edit(source, &starts_at_the_value_end).map(|range| range.end),
        Some(value.end)
    );
}

/// A survivor that references one recoverable task and one it cannot gets both
/// splices in one edit list: the minted edge becomes the SWHID, the other edge
/// goes whole.
#[test]
fn one_survivor_gets_a_repoint_and_a_strip_in_one_pass() {
    let source = "#show: task.with(\n  title: \"Live\",\n  \
                  links: depends-on(\"kept.typ\") + depends-on(\"gone.typ\"),\n)\n";
    let map = HashMap::from([
        ("kept".to_owned(), Some(swhid("tasks/kept.typ"))),
        ("gone".to_owned(), None),
    ]);

    let (edits, links) = tombstone_edits(source, &map);
    let spliced = typst_edit::apply(source, edits).unwrap();

    assert_eq!(links, 2);
    assert!(spliced.contains("swh:1:rev:"), "{spliced}");
    assert!(spliced.contains("path=tasks/kept.typ"), "{spliced}");
    assert!(!spliced.contains("gone.typ"), "{spliced}");
    assert!(!spliced.contains('+'), "dangling operator: {spliced}");
}

/// `source` spliced for a map that strips `gone`, and how many edges the splice
/// touched.
fn strip_gone(source: &str) -> (String, usize) {
    let map = HashMap::from([("gone".to_owned(), None)]);
    let (edits, links) = tombstone_edits(source, &map);
    (typst_edit::apply(source, edits).unwrap(), links)
}

/// A task the map maps to `None` loses its edge, and the `links:` argument goes
/// with it when the value carries only that edge.
#[test]
fn an_unminted_task_loses_its_edge_and_the_empty_links_argument() {
    let (spliced, links) = strip_gone(
        "#show: task.with(\n  title: \"Live\",\n  links: depends-on(\"gone.typ\"),\n)\n",
    );

    assert_eq!(links, 1);
    assert!(!spliced.contains("links:"), "{spliced}");
    assert!(spliced.contains("#show: task.with("), "{spliced}");
}

/// A survivor that references the task from body text with `#link("gone.typ")`
/// loses the whole call, and a computed argument stays, because only a quoted
/// string references a task.
#[test]
fn a_legacy_link_call_goes_whole_and_a_computed_one_stays() {
    let (spliced, links) = strip_gone(
        "#show: task.with(title: \"Live\")\n\n== Summary\n\n\
         #link(\"gone.typ\")[Depends on gone]\n\
         #link(gone.typ)[Unquoted]\n",
    );

    assert_eq!(links, 1);
    assert!(!spliced.contains("#link(\"gone.typ\")"), "{spliced}");
    assert!(!spliced.contains("#\n"), "dangling hash: {spliced}");
    assert!(spliced.contains("#link(gone.typ)[Unquoted]"), "{spliced}");
}

/// A stripped edge followed by whitespace before the separator comma still
/// takes the whole `links:` argument. The drop skips the gap before it looks
/// for the comma.
#[test]
fn a_whole_links_drop_skips_whitespace_before_the_comma() {
    let (spliced, links) = strip_gone(
        "#show: task.with(\n  title: \"Live\",\n  links: depends-on(\"gone.typ\") ,\n)\n",
    );

    assert_eq!(links, 1);
    assert_eq!(spliced, "#show: task.with(\n  title: \"Live\",\n)\n");
}

/// The walk skips an existing history pointer, even when a task id happens to
/// normalize to the same text.
#[test]
fn an_existing_history_pointer_survives_untouched() {
    let pointer = swhid("tasks/old.typ").render();
    let source =
        format!("#show: task.with(\n  title: \"Live\",\n  links: depends-on(\"{pointer}\"),\n)\n");
    let map = HashMap::from([("gone".to_owned(), Some(swhid("tasks/gone.typ")))]);

    let (edits, links) = tombstone_edits(&source, &map);

    assert_eq!(links, 0);
    assert!(edits.is_empty(), "{edits:?}");
}
