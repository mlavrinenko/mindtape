//! Unit tests for the static Typst-source scan.

use std::collections::BTreeSet;

use typst_syntax::{SyntaxKind, SyntaxNode};

use super::{DynCall, Scan, read_chain, scan, walk, walk_args, walk_binary};

/// The names a source reads.
fn names(source: &str) -> BTreeSet<String> {
    scan(source).names
}

/// The calls a source makes.
fn calls(source: &str) -> BTreeSet<String> {
    scan(source).calls
}

/// The tags a source reads.
fn tags(source: &str) -> BTreeSet<String> {
    scan(source).tags
}

/// Every source in `sources` must read `tag`.
fn assert_tag(sources: &[&str], tag: &str) {
    for source in sources {
        let facts = scan(source);
        assert!(facts.tags.contains(tag), "{source}: {:?}", facts.tags);
    }
}

/// The scan refuses every source in `sources` as a computed call.
fn refused(sources: &[&str]) {
    for source in sources {
        let facts = scan(source);
        assert!(facts.dyn_error.is_some(), "{source}: {facts:?}");
    }
}

/// The facts one walk over `node` reads.
fn scanned(node: &SyntaxNode, read: fn(&SyntaxNode, &mut Scan, &BTreeSet<String>)) -> Scan {
    let mut facts = Scan::default();
    read(node, &mut facts, &BTreeSet::new());
    facts
}

/// The facts a plain `walk` reads.
fn walked(node: &SyntaxNode) -> Scan {
    scanned(node, walk)
}

/// One synthetic inner node with `children`.
fn inner(kind: SyntaxKind, children: Vec<SyntaxNode>) -> SyntaxNode {
    SyntaxNode::inner(kind, children)
}

/// One synthetic identifier leaf.
fn ident(text: &str) -> SyntaxNode {
    SyntaxNode::leaf(SyntaxKind::Ident, text)
}

/// Both dictionary-key tests read the value and not the key.
fn topo_without_key(facts: &Scan) {
    assert!(facts.names.contains("topo"), "{:?}", facts.names);
    assert!(!facts.names.contains("key"), "{:?}", facts.names);
}

/// One `count_paths(field, "@source")` call as the scan records it.
fn count_paths_call(field: &str) -> DynCall {
    DynCall::CountPaths {
        field: field.to_owned(),
        sets: vec!["@source".to_owned()],
    }
}

#[test]
fn a_bare_field_reads_its_name() {
    assert!(names("topo > 5").contains("topo"));
    assert!(!scan("topo > 5").reads_tasks());
}

#[test]
fn a_record_prefix_and_a_closure_parameter_come_off() {
    let facts = scan("task.status.name == \"wip\" and tasks.filter(t => t.tags.len() > 0)");
    assert!(facts.names.contains("status.name"), "{:?}", facts.names);
    assert!(facts.names.contains("tags"), "{:?}", facts.names);
    assert!(!facts.names.iter().any(|name| name == "t" || name == "task"));
    assert!(facts.reads_tasks());
}

#[test]
fn method_calls_are_calls_not_field_names() {
    assert!(calls("title.contains(\"bug\")").contains("contains"));
    assert!(names("title.contains(\"bug\")").contains("title"));
}

#[test]
fn tags_read_through_each_spelling() {
    assert_tag(
        &[
            "has_tag(\"found\")",
            "has(tags, \"found\")",
            "\"found\" in tags",
            "tags.contains(\"found\")",
        ],
        "found",
    );
}

#[test]
fn task_prefixed_tags_are_tag_reads() {
    let sources = [
        "task.tags.contains(\"found\")",
        "\"found\" in task.tags",
        "has(task.tags, \"found\")",
    ];
    assert_tag(&sources, "found");
    for source in sources {
        assert!(names(source).contains("tags"), "{source}");
    }
}

#[test]
fn a_nested_tag_read_inside_a_closure_is_collected() {
    assert_tag(&["tasks.filter(t => tags.contains(\"found\"))"], "found");
}

#[test]
fn a_view_reference_is_collected() {
    let facts = scan("in_view(\"ready\") and not terminal");
    assert_eq!(facts.views, ["ready"]);
    assert!(facts.calls.contains("in_view"));
}

#[test]
fn a_non_literal_view_reference_is_reported() {
    let facts = scan("in_view(name)");
    assert!(facts.view_error);
}

#[test]
fn an_in_view_with_the_wrong_arity_is_reported() {
    for source in ["in_view()", "in_view(\"a\", \"b\")"] {
        let facts = scan(source);
        assert!(facts.view_error, "{source}: {facts:?}");
    }
}

#[test]
fn a_status_literal_is_collected_from_either_side() {
    let facts = scan("status.name == \"wip\" and \"done\" == status");
    assert_eq!(facts.status_literals, ["wip", "done"]);
}

#[test]
fn a_tag_is_not_read_outside_a_tag_test() {
    assert!(tags("x-machine == \"alpha\"").is_empty());
}

#[test]
fn the_dynamic_calls_keep_their_literals() {
    let facts = scan(
        "changed(\"worktree\", \"src/**\") <= 5 and touches(\"src/lib.rs\") and count_paths(derived.changes, \"@source\") > 0",
    );
    assert_eq!(facts.dyn_calls.len(), 3, "{:?}", facts.dyn_calls);
}

#[test]
fn a_non_literal_dynamic_argument_is_reported() {
    refused(&["changed(states)"]);
}

#[test]
fn a_named_or_spread_computed_argument_is_reported() {
    refused(&[
        "changed(\"worktree\", globs: \"src/**\")",
        "changed(\"worktree\", ..globs)",
        "touches(path: \"src/lib.rs\")",
        "count_paths(derived.changes, sets: \"@source\")",
        "count_paths(derived.changes, ..sets)",
    ]);
}

#[test]
fn changed_needs_a_states_argument() {
    refused(&["changed()"]);
}

#[test]
fn touches_needs_exactly_one_quoted_path() {
    refused(&["touches()", "touches(\"a\", \"b\")", "touches(path)"]);
}

#[test]
fn count_paths_needs_a_field_then_quoted_sets() {
    refused(&[
        "count_paths()",
        "count_paths(\"changes\", \"@source\")",
        "count_paths(derived.changes, sets)",
    ]);
}

#[test]
fn count_paths_reads_a_bare_field_name() {
    assert_eq!(
        scan("count_paths(changes, \"@source\")").dyn_calls,
        [count_paths_call("changes")]
    );
}

#[test]
fn count_paths_removes_the_record_prefix_from_its_field() {
    assert_eq!(
        scan("count_paths(task.derived.changes, \"@source\")").dyn_calls,
        [count_paths_call("derived.changes")]
    );
}

#[test]
fn a_named_or_dictionary_key_is_not_a_read() {
    topo_without_key(&scan("(kind: topo) == none"));
}

#[test]
fn a_named_argument_reads_only_its_value() {
    let node = inner(SyntaxKind::Named, vec![ident("key"), ident("topo")]);
    topo_without_key(&walked(&node));
}

#[test]
fn a_let_binding_reads_only_its_value() {
    assert!(names("let x = topo\nx > 1").contains("topo"));
}

#[test]
fn a_field_off_a_call_reads_its_target() {
    let facts = scan("word(title, 1).len == 3");
    assert!(facts.calls.contains("word"), "{:?}", facts.calls);
    assert!(facts.names.contains("title"), "{:?}", facts.names);
}

#[test]
fn a_field_chain_off_tasks_marks_the_set_read() {
    assert!(scan("tasks.len == none").reads_tasks());
}

#[test]
fn a_bare_identifier_in_a_closure_is_a_binding_not_a_read() {
    assert!(!names("tasks.filter(t => t != none)").contains("t"));
}

#[test]
fn a_spread_argument_is_walked() {
    assert!(names("contains(..fields)").contains("fields"));
}

#[test]
fn exists_is_recorded_for_the_commit_state_check() {
    assert!(scan("exists and true").reads_exists);
    assert!(!scan("status == none").reads_exists);
    assert!(!scan("has(\"exists\")").reads_exists);
}

#[test]
fn a_parameter_list_holds_bindings_not_reads() {
    let node = inner(SyntaxKind::Params, vec![ident("t")]);
    assert!(walked(&node).names.is_empty());
}

#[test]
fn a_call_node_without_a_callee_is_ignored() {
    assert!(
        walked(&inner(SyntaxKind::FuncCall, Vec::new()))
            .calls
            .is_empty()
    );
}

#[test]
fn an_empty_identifier_leaf_is_ignored() {
    assert!(walked(&ident("")).names.is_empty());
}

#[test]
fn a_call_with_an_empty_callee_name_is_ignored() {
    let node = inner(
        SyntaxKind::FuncCall,
        vec![ident(""), inner(SyntaxKind::Args, Vec::new())],
    );
    assert!(walked(&node).calls.is_empty());
}

#[test]
fn a_call_with_a_parenthesized_callee_reads_its_target() {
    let node = inner(
        SyntaxKind::FuncCall,
        vec![
            inner(SyntaxKind::Parenthesized, vec![ident("topo")]),
            inner(SyntaxKind::Args, Vec::new()),
        ],
    );
    assert!(walked(&node).names.contains("topo"));
}

#[test]
fn a_call_without_arguments_is_ignored_after_its_callee() {
    let node = inner(SyntaxKind::FuncCall, vec![ident("terminal")]);
    assert!(walked(&node).calls.contains("terminal"));
}

#[test]
fn walk_args_ignores_a_node_that_is_not_an_argument_list() {
    assert!(scanned(&ident("topo"), walk_args).names.is_empty());
}

#[test]
fn walk_binary_walks_children_of_a_non_comparison() {
    let node = inner(SyntaxKind::Parenthesized, vec![ident("topo")]);
    assert!(scanned(&node, walk_binary).names.contains("topo"));
}

#[test]
fn read_chain_names_a_bare_root() {
    let mut facts = Scan::default();
    read_chain("tags", &[], &mut facts, &BTreeSet::new());
    assert!(facts.names.contains("tags"), "{:?}", facts.names);
}

/// A `task.` read of an `x-<ns>` path is one computed leaf, and its name is the
/// path without the record prefix.
#[test]
fn read_chain_reads_a_task_prefixed_extra_path() {
    let mut facts = Scan::default();
    read_chain(
        "task",
        &["x-assignee".to_owned(), "kind".to_owned()],
        &mut facts,
        &BTreeSet::new(),
    );
    assert_eq!(
        facts.dyn_calls,
        vec![DynCall::DictField {
            name: "x-assignee.kind".to_owned()
        }]
    );
    assert!(facts.names.contains("x-assignee.kind"), "{:?}", facts.names);
}
