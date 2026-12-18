#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{TargetScan, TargetSpan, link_edges, link_target_scan, link_target_spans, scan_edges};
use crate::link::Link;

/// One evaluated edge, for authority tests. `kind` is irrelevant to source
/// span matching, which compares the target's normalized stem.
fn link(task: &str) -> Link {
    Link {
        task: task.to_owned(),
        kind: "related".to_owned(),
        note: None,
    }
}

/// The raw strings of `spans`.
fn span_raws(spans: &[TargetSpan]) -> Vec<&str> {
    spans.iter().map(|span| span.raw.as_str()).collect()
}

/// The raw strings of a scan's accepted spans.
fn accepted_raws(scan: &TargetScan) -> Vec<&str> {
    span_raws(&scan.spans)
}

/// The raw strings of a scan's ambiguous spans.
fn ambiguous_raws(scan: &TargetScan) -> Vec<&str> {
    span_raws(&scan.ambiguous)
}

/// The scan of `source` under the evaluated `edges`.
fn scan_with(source: &str, edges: &[Link]) -> TargetScan {
    link_target_scan(source, Some(edges))
}

/// Assert `scan` accepted exactly `accepted`, with no ambiguous or unresolved
/// spans.
fn assert_clean(scan: &TargetScan, accepted: &[&str]) {
    assert_eq!(accepted_raws(scan), accepted);
    assert!(scan.ambiguous.is_empty());
    assert!(scan.unresolved.is_empty());
}

/// The raw targets a scan finds, in scan order (`link()` first, then helpers).
fn raws(source: &str) -> Vec<String> {
    link_target_spans(source)
        .into_iter()
        .map(|span| span.raw)
        .collect()
}

/// Wrap `links` into a minimal task marker so the scan runs on realistic source.
fn task(links: &str) -> String {
    format!("#import \"@local/mindtape:0.6.0\": *\n#show: task.with(\n  links: {links},\n)\n")
}

/// A task whose `links:` value is `links`, followed by `body`.
fn task_with_body(links: &str, body: &str) -> String {
    format!("{}== Body\n{body}\n", task(links))
}

/// The single edge call `source` yields.
fn only_call(source: &str) -> super::EdgeScan {
    let mut calls = scan_edges(source);
    assert_eq!(calls.len(), 1);
    calls.remove(0)
}

#[test]
fn finds_depends_on_targets() {
    let got = raws(&task("depends-on(\"a.typ\", \"b.typ\")"));
    assert_eq!(got, vec!["a.typ".to_owned(), "b.typ".to_owned()]);
}

#[test]
fn finds_targets_across_combined_kinds() {
    let got = raws(&task("depends-on(\"a.typ\") + related(\"b.typ\")[why]"));
    assert_eq!(got, vec!["a.typ".to_owned(), "b.typ".to_owned()]);
}

#[test]
fn edge_kind_argument_is_not_a_target() {
    // `edge("blocks", "a.typ")`: only the second positional is a target — the
    // leading kind string must never be reported, or retiring a task named
    // after a kind would corrupt the edge.
    let got = raws(&task("edge(\"blocks\", \"a.typ\")"));
    assert_eq!(got, vec!["a.typ".to_owned()]);
}

#[test]
fn note_content_block_is_not_a_target() {
    // The `[why]` note is a content block, not a string arg — never scanned.
    let spans = link_target_spans(&task("related(\"a.typ\")[why not b]"));
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].raw, "a.typ");
}

#[test]
fn still_finds_legacy_link_calls() {
    // A bare `link("…")` (body cross-reference or a legacy edge form) is still
    // reported, so retiring a task tombstones those too.
    let got = raws("see #link(\"a.typ\")[here]");
    assert_eq!(got, vec!["a.typ".to_owned()]);
}

#[test]
fn legacy_link_reads_a_named_string_argument() {
    let got = raws("see #link(dest: \"a.typ\")[here]");
    assert_eq!(got, vec!["a.typ".to_owned()]);
}

#[test]
fn legacy_link_ignores_a_spread_argument() {
    assert!(raws("see #link(..targets)[here]").is_empty());
}

#[test]
fn a_link_call_inside_links_is_not_an_edge() {
    let source = task("link(\"a.typ\")");
    assert!(scan_edges(&source).is_empty());
    assert_eq!(raws(&source), ["a.typ"]);
}

#[test]
fn link_edges_projects_scanned_calls() {
    let source = task("mod.edge(\"blocks\", \"a.typ\")[why]");
    let calls = link_edges(&source);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].name, "mod.edge");
    assert_eq!(
        &source[calls[0].range.clone()],
        "mod.edge(\"blocks\", \"a.typ\")[why]"
    );
    assert_eq!(span_raws(&calls[0].targets), ["a.typ"]);
}

#[test]
fn authority_accepts_a_legacy_link_without_reporting_it_unresolved() {
    // Without a `links:` argument, a matching evaluated edge belongs to the
    // legacy body link and must not be reported as a computed target.
    let source = "#show: task.with(title: \"T\")\n\n#link(\"a.typ\")[here]\n";
    let scan = scan_with(source, &[link("a.typ")]);
    assert_clean(&scan, &["a.typ"]);
}

#[test]
fn a_legacy_link_stays_rewritable_without_an_evaluated_edge() {
    let source = "see #link(\"a.typ\")[here]";
    let scan = scan_with(source, &[]);
    assert_eq!(accepted_raws(&scan), ["a.typ"]);
    assert!(scan.unresolved.is_empty());
}

#[test]
fn a_legacy_link_does_not_mask_an_unaccounted_links_edge() {
    // The `links:` value has no literal for `a.typ`, so an evaluated edge there
    // must stay unresolved even when body prose links to the same target.
    let source = task_with_body("related(\"inside.typ\")", "#link(\"a.typ\")[here]");
    let edges = [link("inside.typ"), link("a.typ")];
    let scan = scan_with(&source, &edges);
    assert_eq!(accepted_raws(&scan), ["a.typ", "inside.typ"]);
    assert_eq!(scan.unresolved, ["a.typ"]);
}

#[test]
fn a_links_edge_and_a_body_link_share_one_evaluated_edge() {
    let source = task_with_body("depends-on(\"a.typ\")", "#link(\"a.typ\")[here]");
    let scan = scan_with(&source, &[link("a.typ")]);
    assert_clean(&scan, &["a.typ", "a.typ"]);
}

#[test]
fn span_covers_the_quoted_literal() {
    let source = task("depends-on(\"a.typ\")");
    let spans = link_target_spans(&source);
    assert_eq!(spans.len(), 1);
    let TargetSpan { range, .. } = &spans[0];
    // The span is the quoted literal, quotes included — ready to splice.
    assert_eq!(&source[range.clone()], "\"a.typ\"");
}

#[test]
fn no_links_yields_no_spans() {
    let source = crate::typst_task!("(title: \"x\")\n");
    assert!(link_target_spans(source).is_empty());
}

#[test]
fn finds_targets_in_an_unknown_custom_wrapper() {
    let source = task("my-helper(\"a.typ\", \"b.typ\")[why]");
    let call = only_call(&source);
    assert_eq!(call.name, "my-helper");
    assert!(!call.ambiguous);
    assert_eq!(span_raws(&call.targets), ["a.typ", "b.typ"]);
    assert_eq!(&source[call.range], "my-helper(\"a.typ\", \"b.typ\")[why]");
}

#[test]
fn ignores_helper_calls_outside_the_links_value() {
    let source = task_with_body(
        "related(\"inside.typ\")",
        "#related(\"outside.typ\")\n#let x = depends-on(\"more.typ\")",
    );
    assert_eq!(raws(&source), ["inside.typ"]);
    assert_eq!(scan_edges(&source).len(), 1);
}

#[test]
fn field_access_generic_edge_still_skips_its_kind() {
    let source = task("mod.edge(\"blocks\", \"a.typ\")");
    let call = only_call(&source);
    assert_eq!(call.name, "mod.edge");
    assert_eq!(call.generic_kind.as_deref(), Some("blocks"));
    assert_eq!(raws(&source), ["a.typ"]);
}

#[test]
fn named_arguments_make_an_unknown_wrapper_ambiguous() {
    let source = task("my-helper(\"a.typ\", style: \"x\")");
    let call = only_call(&source);
    assert!(call.ambiguous);
    let scan = scan_with(&source, &[link("a.typ")]);
    assert!(scan.spans.is_empty());
    assert_eq!(ambiguous_raws(&scan), ["a.typ"]);
    assert!(scan.unresolved.is_empty());
}

#[test]
fn an_ambiguous_call_with_no_evaluated_edge_is_not_authorized() {
    let source = task("my-helper(note: \"a.typ\")");
    let scan = scan_with(&source, &[link("b.typ")]);
    assert!(scan.spans.is_empty());
    assert!(scan.ambiguous.is_empty());
    assert_eq!(scan.unresolved, ["b.typ"]);
}

#[test]
fn authority_accepts_only_matching_literals() {
    let source = task("depends-on(\"a.typ\") + custom(\"b.typ\")");
    let scan = scan_with(&source, &[link("a.typ")]);
    assert_clean(&scan, &["a.typ"]);
}

#[test]
fn authority_reports_a_computed_target_as_unresolved() {
    let source = task("custom(\"a.typ\") + custom(target)");
    let edges = [link("a.typ"), link("computed.typ")];
    let scan = scan_with(&source, &edges);
    assert_eq!(accepted_raws(&scan), ["a.typ"]);
    assert_eq!(scan.unresolved, ["computed.typ"]);
}

#[test]
fn authority_flags_a_duplicate_literal_beyond_the_evaluated_edges() {
    let source = task("depends-on(\"a.typ\", \"a.typ\")");
    let scan = scan_with(&source, &[link("a.typ")]);
    assert_eq!(accepted_raws(&scan), ["a.typ"]);
    assert_eq!(ambiguous_raws(&scan), ["a.typ"]);
    assert!(scan.unresolved.is_empty());
}

#[test]
fn authority_ignores_history_pointers() {
    let pointer = "swh:1:rev:0000000000000000000000000000000000000000;path=tasks/a.typ";
    let source = task(&format!(
        "depends-on(\"a.typ\") + depends-on(\"{pointer}\")"
    ));
    let scan = scan_with(&source, &[link("a.typ")]);
    assert_clean(&scan, &["a.typ"]);
}

#[test]
fn computed_generic_kind_is_ambiguous() {
    let source = task("edge(kind, \"a.typ\")");
    let call = only_call(&source);
    assert!(call.ambiguous);
    assert!(call.generic_kind.is_none());
    let scan = scan_with(&source, &[link("a.typ")]);
    assert!(scan.spans.is_empty());
    assert_eq!(ambiguous_raws(&scan), ["a.typ"]);
}

#[test]
fn spread_arguments_make_a_wrapper_ambiguous() {
    let source = task("custom(\"a.typ\", ..rest)");
    let call = only_call(&source);
    assert!(call.ambiguous);
    assert_eq!(call.targets[0].raw, "a.typ");
}

#[test]
fn array_and_code_block_links_find_calls() {
    let array = task("(depends-on(\"a.typ\"), custom(\"b.typ\"))");
    assert_eq!(raws(&array), ["a.typ", "b.typ"]);
    let block = task("{ let x = depends-on(\"a.typ\"); x + custom(\"b.typ\") }");
    assert_eq!(raws(&block), ["a.typ", "b.typ"]);
}

#[test]
fn parenthesized_links_find_calls() {
    let source = task("(depends-on(\"a.typ\"))");
    assert_eq!(raws(&source), ["a.typ"]);
}

#[test]
fn generic_edge_without_a_kind_is_ambiguous() {
    let empty = only_call(&task("edge()"));
    assert!(empty.targets.is_empty() && empty.generic_kind.is_none());
    assert!(empty.ambiguous);
}

#[test]
fn note_strings_inside_generic_edge_are_not_targets() {
    let source = task("edge(\"blocks\", \"a.typ\", [why not b])");
    assert_eq!(raws(&source), ["a.typ"]);
}
