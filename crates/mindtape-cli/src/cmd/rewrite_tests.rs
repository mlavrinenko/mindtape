//! The inbound-edge walk retargets a stem for `mt mv`, strips or repoints an
//! edge for `mt rm`, and sweeps the operator both rely on. These cases pin each
//! of those.

#![allow(clippy::unwrap_used)]

use std::collections::{HashMap, HashSet};
use std::path::Path;

use mindtape::link::Link;
use swhid_mint::{Kind, Swhid};

use super::{
    Retarget, inbound_edits, retarget_raw, splice, sweep_operator, task_with, tombstone_edits_for,
    whole_links_edit,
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

/// Strip `a` and `b` from the `links:` sum in `source`, returning the range
/// count and the number of edges touched.
fn strip_ab(source: &str) -> (usize, usize) {
    let map = HashMap::from([("a".to_owned(), None), ("b".to_owned(), None)]);
    let authority = [evaluated("a.typ"), evaluated("b.typ")];
    let (edits, stripped) =
        tombstone_edits_for(source, &map, &authority, Path::new("live.typ")).unwrap();
    (edits.len(), stripped)
}

/// Two removed edges in one sum either side of a `+` overlap after the operator
/// sweep, so they splice as one range rather than two adjacent edits.
#[test]
fn overlapping_removals_merge_into_one_range() {
    assert_eq!(
        strip_ab("#show: task.with(links: depends-on(\"a.typ\") + depends-on(\"b.typ\"))"),
        (1, 2)
    );
}

/// Removals with a kept edge between them stay separate, or the merge would
/// delete the kept edge with them.
#[test]
fn separated_removals_stay_separate() {
    assert_eq!(
        strip_ab(
            "#show: task.with(links: depends-on(\"a.typ\") + depends-on(\"keep.typ\") + depends-on(\"b.typ\"))"
        ),
        (2, 2)
    );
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

/// `source` spliced for `map`, with `authority` as the evaluated links.
fn tombstone(
    source: &str,
    map: &HashMap<String, Option<Swhid>>,
    authority: &[Link],
) -> (String, usize) {
    let live = Path::new("live.typ");
    let (edits, links) = tombstone_edits_for(source, map, authority, live).unwrap();
    (typst_edit::apply(source, edits).unwrap(), links)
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

    let (spliced, links) = tombstone(
        source,
        &map,
        &[evaluated("kept.typ"), evaluated("gone.typ")],
    );

    assert_eq!(links, 2);
    assert!(spliced.contains("swh:1:rev:"), "{spliced}");
    assert!(spliced.contains("path=tasks/kept.typ"), "{spliced}");
    assert!(!spliced.contains("gone.typ"), "{spliced}");
    assert!(!spliced.contains('+'), "dangling operator: {spliced}");
}

#[test]
fn a_partial_grouped_strip_refuses_to_drop_sibling_args() {
    let pointer = swhid("tasks/gone.typ").render();
    let history_call = format!(r#"edge("related", "gone.typ", "{pointer}")"#);
    let grouped = r#"edge("related", "gone.typ", "keep.typ")"#;
    let strip_gone = HashMap::from([("gone".to_owned(), None)]);
    let strip_both = HashMap::from([("gone".to_owned(), None), ("keep".to_owned(), None)]);
    let mint_keep = HashMap::from([
        ("gone".to_owned(), None),
        ("keep".to_owned(), Some(swhid("tasks/keep.typ"))),
    ]);
    let both = [evaluated("gone.typ"), evaluated("keep.typ")];
    let gone = &both[..1];
    for (call, map, authority) in [
        (grouped, &strip_gone, both.as_slice()),
        (grouped, &mint_keep, both.as_slice()),
        (history_call.as_str(), &strip_gone, gone),
        (r#"custom("gone.typ", "keep.typ")"#, &strip_both, gone),
    ] {
        let source = format!("#show: task.with(links: {call})");
        let err = tombstone_edits_for(&source, map, authority, Path::new("live.typ")).unwrap_err();
        let text = crate::diag::plain(&err);
        assert!(
            text.contains("can't strip part of a link call"),
            "{call}: {text}"
        );
        assert!(text.contains("live.typ"), "{text}");
        assert!(text.contains("split"), "{text}");
    }
}

#[test]
fn a_grouped_call_is_removed_when_all_targets_go() {
    let source = "#show: task.with(links: edge(\"related\", \"a.typ\", \"b.typ\")[why])\n";
    let map = HashMap::from([("a".to_owned(), None), ("b".to_owned(), None)]);
    let (spliced, links) = tombstone(source, &map, &[evaluated("a.typ"), evaluated("b.typ")]);
    assert_eq!(spliced, "#show: task.with()\n");
    assert_eq!(links, 2);
}

/// `source` spliced for a map that strips `gone`, and how many edges the splice
/// touched.
fn strip_gone(source: &str) -> (String, usize) {
    let map = HashMap::from([("gone".to_owned(), None)]);
    tombstone(source, &map, &[evaluated("gone.typ")])
}

/// Assert a splice touched `links` edges, dropped every `absent` fragment and
/// kept every `present` one.
fn assert_spliced(spliced: &str, links: usize, absent: &[&str], present: &[&str]) {
    assert_eq!(links, 1);
    for fragment in absent {
        assert!(
            !spliced.contains(fragment),
            "unexpected {fragment}: {spliced}"
        );
    }
    for fragment in present {
        assert!(spliced.contains(fragment), "missing {fragment}: {spliced}");
    }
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

    assert_spliced(
        &spliced,
        links,
        &["#link(\"gone.typ\")", "#\n"],
        &["#link(gone.typ)[Unquoted]"],
    );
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

    let (spliced, links) = tombstone(&source, &map, &[]);

    assert_eq!(links, 0);
    assert_eq!(spliced, source);
}

/// Build one evaluated edge for authority tests.
fn evaluated(task: &str) -> Link {
    Link {
        task: task.to_owned(),
        kind: "related".to_owned(),
        note: None,
    }
}

/// The tombstone strips a custom wrapper inside `links:` whole, note included.
/// A same-named call in body prose sits outside the scan and survives
/// untouched.
#[test]
fn tombstone_strips_a_custom_wrapper_and_keeps_a_body_call() {
    let source = "#show: task.with(\n  title: \"Live\",\n  links: my-helper(\"gone.typ\")[why] + depends-on(\"kept.typ\"),\n)\n\n== Body\n#my-helper(\"gone.typ\")\n";
    let map = HashMap::from([("gone".to_owned(), None)]);

    let (spliced, links) = tombstone(source, &map, &[evaluated("gone.typ")]);

    assert_spliced(
        &spliced,
        links,
        &["links: my-helper", "[why]"],
        &["depends-on(\"kept.typ\")", "#my-helper(\"gone.typ\")"],
    );
}

/// `source` retargeted from `old` to `new`, with `authority` as its evaluated
/// edges.
fn retarget(
    source: &str,
    authority: &[Link],
) -> crate::diag::Result<(Vec<typst_edit::Edit>, usize)> {
    inbound_edits(
        source,
        &ids(&["old"]),
        Path::new("live.typ"),
        Retarget::Stem("new"),
        authority,
    )
}

/// The plain refusal from retargeting `source` under `evaluated`.
fn retarget_refusal(source: &str) -> String {
    let authority = [evaluated("old.typ")];
    crate::diag::plain(&retarget(source, &authority).unwrap_err())
}

/// With evaluated edges as authority, a custom wrapper literal retargets, and
/// an unrelated custom call in body prose is not touched.
#[test]
fn authority_retargets_a_custom_wrapper_and_ignores_body_calls() {
    let source =
        "#show: task.with(\n  links: custom(\"old.typ\"),\n)\n\n== Body\n#custom(\"old.typ\")\n";
    let authority = [evaluated("old.typ")];

    let (edits, links) = retarget(source, &authority).unwrap();
    let spliced = typst_edit::apply(source, edits).unwrap();

    assert_eq!(links, 1);
    assert!(spliced.contains("links: custom(\"new.typ\")"), "{spliced}");
    assert!(spliced.contains("#custom(\"old.typ\")"), "{spliced}");
}

/// A source literal the evaluated edges do not license stays alone, even when
/// its stem matches the moved task.
#[test]
fn authority_leaves_an_unevaluated_literal_alone() {
    let source = "#show: task.with(\n  links: custom(\"old.typ\"),\n)\n";
    let authority = [evaluated("other.typ")];

    let (edits, links) = retarget(source, &authority).unwrap();

    assert_eq!(links, 0);
    assert!(edits.is_empty(), "{edits:?}");
}

/// An empty evaluated list is still authority: a literal in an inactive branch
/// stays untouched.
#[test]
fn empty_authority_leaves_an_inactive_branch_literal_alone() {
    let source = "#show: task.with(\n  links: if false { custom(\"old.typ\") } else { () },\n)\n";

    let (edits, links) = retarget(source, &[]).unwrap();

    assert_eq!(links, 0);
    assert!(edits.is_empty(), "{edits:?}");
}

/// The rewrite refuses an ambiguous custom wrapper whose literal matches the
/// evaluated edge rather than guessing.
#[test]
fn inbound_refuses_an_ambiguous_matching_target() {
    let text =
        retarget_refusal("#show: task.with(\n  links: custom(\"old.typ\", style: \"x\"),\n)\n");
    assert!(text.contains("ambiguous link target"), "{text}");
    assert!(text.contains("old.typ"), "{text}");
}

/// A path retarget uses the same authority check. It refuses a target without a
/// literal source before spelling the path.
#[test]
fn path_retarget_refuses_a_computed_matching_target() {
    let source = "#show: task.with(\n  links: custom(target),\n)\n";
    let matched = ids(&["old"]);
    let authority = [evaluated("old.typ")];

    let err = inbound_edits(
        source,
        &matched,
        Path::new("tasks/live.typ"),
        Retarget::Path(Path::new("moved/live.typ")),
        &authority,
    )
    .unwrap_err();
    let text = crate::diag::plain(&err);
    assert!(text.contains("computed link target"), "{text}");
    assert!(text.contains("old.typ"), "{text}");
}

/// An evaluated edge with a computed target has no literal span to splice. The
/// rewrite refuses instead of leaving a dangling edge behind.
#[test]
fn inbound_refuses_a_computed_matching_target() {
    let text = retarget_refusal("#show: task.with(\n  links: custom(target),\n)\n");
    assert!(text.contains("computed link target"), "{text}");
    assert!(text.contains("old.typ"), "{text}");
}

/// Authority matching skips a history pointer even when its path leaf
/// normalizes to the moved task's id. The rewrite repoints a real edge beside
/// it.
#[test]
fn authority_tombstones_old_edge_and_keeps_history_pointer() {
    let pointer = swhid("tasks/old.typ").render();
    let replacement = swhid("tasks/new.typ").render();
    let source =
        format!("#show: task.with(\n  links: custom(\"old.typ\") + custom(\"{pointer}\"),\n)\n");
    let matched = ids(&["old"]);
    let authority = [evaluated("old.typ")];
    let map = HashMap::from([("old".to_owned(), Some(swhid("tasks/new.typ")))]);

    let (edits, links) = inbound_edits(
        &source,
        &matched,
        Path::new("live.typ"),
        Retarget::Tombstones(&map),
        &authority,
    )
    .unwrap();
    let spliced = typst_edit::apply(&source, edits).unwrap();

    assert_eq!(links, 1);
    assert_eq!(spliced.matches("swh:1:rev:").count(), 2, "{spliced}");
    assert!(
        spliced.contains(&format!("custom(\"{pointer}\")")),
        "{spliced}"
    );
    assert!(
        spliced.contains(&format!("custom(\"{replacement}\")")),
        "{spliced}"
    );
    assert!(!spliced.contains("custom(\"old.typ\")"), "{spliced}");
}
