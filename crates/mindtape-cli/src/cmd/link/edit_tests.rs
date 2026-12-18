//! Unit tests for the pure edge rendering and `links:` reconciliation.
//!
//! Targets arrive here already settled: `cmd::link::plan::settle_targets`
//! decides whether a kind's target carries `.typ`. Every spec below spells the
//! target the way `settle_targets` returns it, except where a test is about the
//! dedupe itself, which compares filename stems and so must see both spellings.

use mindtape::link::Link;
use mindtape::test_support::{link_edge, noted_edge};

use super::{EdgeSpec, Mode, links_edit, quote, render_edges};
use crate::test_util::edge_spec as edge;

const NO_LINKS: &str = mindtape::typst_task!(
    r#"(
  title: "Do thing",
  status: proposed(2026, 6, 1),
)

== Body
"#
);

const WITH_LINKS: &str = mindtape::typst_task!(
    r#"(
  title: "Do thing",
  status: proposed(2026, 6, 1),
  links: edge("depends-on", "alpha.typ"),
)

== Body
"#
);

/// A file whose only edge is a SWHID tombstone, what `mt rm` leaves behind
/// when `mt rm` retired the task it pointed at.
const WITH_TOMBSTONE: &str = mindtape::typst_task!(
    r#"(
  title: "Do thing",
  links: edge("supersedes", "swh:1:cnt:0000000000000000000000000000000000000000"),
)
"#
);

/// Apply the computed edit and hand back the rewritten source. `None` means
/// the reconciliation found nothing to write.
fn applied(source: &str, existing: &[Link], desired: &[EdgeSpec], mode: Mode) -> Option<String> {
    let edit = links_edit(source, existing, desired, mode).expect("edit must build")?;
    Some(typst_edit::apply(source, vec![edit.edit]).expect("splice must apply"))
}

/// The rewritten source after `applied`, panicking with `why` when
/// reconciliation found nothing to write.
fn rewritten(
    source: &str,
    existing: &[Link],
    desired: &[EdgeSpec],
    mode: Mode,
    why: &str,
) -> String {
    applied(source, existing, desired, mode).expect(why)
}

/// `source` after merging one edge of `kind` to `target` into an empty value.
fn merged(source: &str, kind: &str, target: &str, why: &str) -> String {
    let desired = [edge(kind, target, None)];
    rewritten(source, &[], &desired, Mode::Merge, why)
}

/// `source` after replacing `existing` with one edge of `kind` to `target`.
fn replaced(source: &str, existing: &[Link], kind: &str, target: &str, why: &str) -> String {
    let desired = [edge(kind, target, None)];
    rewritten(source, existing, &desired, Mode::Replace, why)
}

/// Assert `out` contains the rendered `links: edge("kind", "target")` value.
fn assert_written_edge(out: &str, kind: &str, target: &str) {
    let expected = format!(r#"links: edge("{kind}", "{target}")"#);
    assert!(out.contains(&expected), "{out}");
}

/// The refusal from replacing `source`'s links with one `parent` edge.
fn replace_refusal(source: &str, why: &str) -> String {
    let desired = [edge("parent", "alpha.typ", None)];
    links_edit(source, &[], &desired, Mode::Replace)
        .expect_err(why)
        .to_string()
}

/// Assert the refusal mentions the history pointer it would drop.
fn assert_history_pointer_refusal(err: &str) {
    assert!(err.contains("history pointer"), "{err}");
    assert!(err.contains("swh:1:cnt:"), "{err}");
}

#[test]
fn builtin_kind_renders_the_generic_edge_helper() {
    let rendered = render_edges(&[edge("depends-on", "alpha.typ", None)]);
    assert_eq!(rendered, r#"edge("depends-on", "alpha.typ")"#);
}

#[test]
fn custom_kind_renders_the_generic_edge_helper() {
    // The prelude binds only the generic `edge` helper, so a bare
    // `discharged-by(...)` would be an unknown identifier. The target arrives
    // settled, so a kind pointing outside the backlog keeps its URL.
    let rendered = render_edges(&[edge("discharged-by", "https://x/pull/42", None)]);
    assert_eq!(rendered, r#"edge("discharged-by", "https://x/pull/42")"#);
}

#[test]
fn consecutive_noteless_edges_of_one_kind_collapse_into_one_call() {
    let rendered = render_edges(&[
        edge("depends-on", "alpha.typ", None),
        edge("depends-on", "beta.typ", None),
    ]);
    assert_eq!(rendered, r#"edge("depends-on", "alpha.typ", "beta.typ")"#);
}

#[test]
fn a_noted_edge_never_joins_a_run() {
    // The trailing block is the note for EVERY target in its call, so folding
    // a noted edge into a run would attach its note to the others.
    let rendered = render_edges(&[
        edge("related", "alpha.typ", Some("why")),
        edge("related", "beta.typ", Some("other")),
    ]);
    assert_eq!(
        rendered,
        r#"edge("related", "alpha.typ")[why] + edge("related", "beta.typ")[other]"#
    );
}

#[test]
fn a_note_is_markup_escaped() {
    let rendered = render_edges(&[edge("related", "alpha.typ", Some("see *this* #now"))]);
    assert_eq!(
        rendered,
        r#"edge("related", "alpha.typ")[see \*this\* \#now]"#
    );
}

#[test]
fn merge_inserts_links_when_the_task_has_none() {
    let out = merged(
        NO_LINKS,
        "depends-on",
        "alpha.typ",
        "a first edge must be an edit",
    );
    assert_written_edge(&out, "depends-on", "alpha.typ");
}

#[test]
fn merge_appends_beside_the_edges_already_there() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    let desired = [edge("related", "beta.typ", Some("why"))];
    let out = rewritten(
        WITH_LINKS,
        &existing,
        &desired,
        Mode::Merge,
        "a new edge must be an edit",
    );
    assert!(
        out.contains(
            r#"links: edge("depends-on", "alpha.typ") + edge("related", "beta.typ")[why]"#
        ),
        "{out}"
    );
}

#[test]
fn merge_dedupes_on_the_target_stem_so_a_rerun_is_a_no_op() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    // The dedupe compares filename stems, so an existing `alpha.typ` and a
    // requested bare `alpha` are the same edge, not a second one.
    let desired = [edge("depends-on", "alpha", None)];
    let edit = links_edit(WITH_LINKS, &existing, &desired, Mode::Merge).expect("must not fail");
    assert!(edit.is_none(), "an already-present edge must write nothing");
}

#[test]
fn merge_keeps_the_new_edges_only() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    let desired = [
        edge("depends-on", "alpha.typ", None),
        edge("depends-on", "beta.typ", None),
    ];
    let edit = links_edit(WITH_LINKS, &existing, &desired, Mode::Merge)
        .expect("must not fail")
        .expect("one edge is new");
    assert_eq!(edit.added, vec![edge("depends-on", "beta.typ", None)]);
    assert_eq!(edit.removed, 0);
}

#[test]
fn replace_makes_the_given_set_the_whole_value() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    let out = replaced(
        WITH_LINKS,
        &existing,
        "parent",
        "umbrella.typ",
        "a different set must be an edit",
    );
    assert_written_edge(&out, "parent", "umbrella.typ");
    assert!(!out.contains("depends-on"), "{out}");
}

#[test]
fn replace_reports_what_it_drops() {
    let existing = [
        link_edge("alpha.typ", "depends-on"),
        link_edge("beta.typ", "depends-on"),
    ];
    let desired = [edge("depends-on", "alpha.typ", None)];
    let edit = links_edit(WITH_LINKS, &existing, &desired, Mode::Replace)
        .expect("must not fail")
        .expect("dropping an edge is a change");
    assert_eq!(edit.removed, 1);
    assert!(edit.added.is_empty());
}

#[test]
fn replace_with_the_same_set_is_a_no_op() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    let desired = [edge("depends-on", "alpha.typ", None)];
    let edit = links_edit(WITH_LINKS, &existing, &desired, Mode::Replace).expect("must not fail");
    assert!(edit.is_none(), "an identical set must write nothing");
}

#[test]
fn replace_rewrites_when_only_a_note_changed() {
    // The key sets match, so nothing but the note comparison can catch this.
    let existing = [noted_edge("alpha.typ", "related", "old reason")];
    let desired = [edge("related", "alpha.typ", Some("new reason"))];
    let out = rewritten(
        WITH_LINKS,
        &existing,
        &desired,
        Mode::Replace,
        "a reworded note is a change",
    );
    assert!(out.contains("[new reason]"), "{out}");
}

#[test]
fn replace_with_no_edges_writes_the_empty_array() {
    let existing = [link_edge("alpha.typ", "depends-on")];
    let out = rewritten(
        WITH_LINKS,
        &existing,
        &[],
        Mode::Replace,
        "clearing the set is a change",
    );
    assert!(out.contains("links: ()"), "{out}");
}

#[test]
fn replace_refuses_to_drop_a_history_pointer() {
    let err = replace_refusal(WITH_TOMBSTONE, "a tombstone must refuse the rewrite");
    assert_history_pointer_refusal(&err);
}

#[test]
fn replace_refuses_a_history_pointer_in_a_custom_wrapper() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Do thing",
  links: my-helper("swh:1:cnt:0000000000000000000000000000000000000000"),
)
"#
    );
    let err = replace_refusal(source, "a custom-wrapper tombstone must refuse the rewrite");
    assert_history_pointer_refusal(&err);
}

#[test]
fn replace_refuses_a_history_pointer_in_a_named_argument() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Do thing",
  links: my-helper(anchor: "swh:1:cnt:0000000000000000000000000000000000000000"),
)
"#
    );
    let err = replace_refusal(source, "a named tombstone must refuse the rewrite");
    assert!(err.contains("history pointer"), "{err}");
}

#[test]
fn replace_ignores_a_history_pointer_outside_the_links_value() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Do thing",
  links: edge("related", "alpha.typ"),
)

== Body
#my-helper("swh:1:cnt:0000000000000000000000000000000000000000")
"#
    );
    let existing = [link_edge("alpha.typ", "related")];
    let out = replaced(
        source,
        &existing,
        "parent",
        "beta.typ",
        "a body call outside links must not refuse the rewrite",
    );
    assert_written_edge(&out, "parent", "beta.typ");
    assert!(out.contains("#my-helper(\"swh:1:cnt:"), "{out}");
}

#[test]
fn merge_still_works_on_a_file_carrying_a_history_pointer() {
    let out = merged(
        WITH_TOMBSTONE,
        "parent",
        "alpha.typ",
        "merge must not refuse",
    );
    assert!(out.contains("swh:1:cnt:"), "the pointer survives: {out}");
    assert!(out.contains(r#"edge("parent", "alpha.typ")"#), "{out}");
}

#[test]
fn a_source_with_no_task_call_is_an_error() {
    let desired = [edge("parent", "a.typ", None)];
    assert!(links_edit("not a task file", &[], &desired, Mode::Merge).is_err());
}

// --- quote ---
//
// `\` and `"` are the only two characters that can end a Typst string literal
// early, and each is escaped independently. The first two assertions take the
// two sides of `ch == '\\' || ch == '"'`; the third pins the untouched ordinary
// character, so a `||` -> `&&` mutant (which escapes neither) and a
// blanket-escaper both fail.

#[test]
fn quote_escapes_a_backslash() {
    assert_eq!(quote(r"a\b"), r#""a\\b""#);
}

#[test]
fn quote_escapes_a_quote() {
    assert_eq!(quote("a\"b"), r#""a\"b""#);
}

#[test]
fn quote_leaves_an_ordinary_stem_verbatim() {
    assert_eq!(quote("ship-it"), r#""ship-it""#);
}

// --- render_edges ---
//
// Consecutive note-less edges of one kind collapse; a run is flushed the moment
// the kind changes or the previous edge carried a note. Both guards in the
// `extends` chain are exercised here: a note-less edge of a *different* kind
// must not fold into the previous run (the outer `&&`), and a note-less edge
// whose predecessor carries a note must not either (the inner `&&`).

#[test]
fn a_note_less_edge_of_another_kind_opens_its_own_call() {
    let edges = [
        edge("depends-on", "a.typ", None),
        edge("related", "b.typ", None),
    ];
    assert_eq!(
        render_edges(&edges),
        r#"edge("depends-on", "a.typ") + edge("related", "b.typ")"#
    );
}

#[test]
fn a_note_less_edge_after_a_noted_one_opens_its_own_call() {
    let edges = [
        edge("depends-on", "a.typ", Some("why")),
        edge("depends-on", "b.typ", None),
    ];
    assert_eq!(
        render_edges(&edges),
        r#"edge("depends-on", "a.typ")[why] + edge("depends-on", "b.typ")"#
    );
}
