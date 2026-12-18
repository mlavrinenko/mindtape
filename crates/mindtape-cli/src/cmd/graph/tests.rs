#![allow(clippy::unwrap_used)]

use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;
use mindtape::test_support::{TASK_SRC, bare_task, link_edge, linked_task, noted_edge};
use mindtape::{LoadOutcome, Status, Task};

use super::{GraphArgs, build};
use crate::cmd::graph::render::GraphFormat;
use crate::util::Project;

fn with_status(mut task: Task, name: &str) -> Task {
    task.status = Some(Status {
        name: name.to_owned(),
        date: None,
        note: None,
    });
    task
}

fn stub_project(tasks: Vec<Task>) -> Project {
    // `parse_config("")` supplies the embedded legend floor, so `done` counts as
    // terminal (a bare `Config::default()` has an empty legend).
    project_with(tasks, "")
}

/// A stub project whose config is `config_toml` layered over the floor.
fn project_with(tasks: Vec<Task>, config_toml: &str) -> Project {
    Project {
        root: ".".into(),
        config: mindtape::parse_config(config_toml).unwrap(),
        outcome: LoadOutcome {
            tasks,
            errors: vec![],
            ..LoadOutcome::default()
        },
        hyperlinks: false,
    }
}

/// A project declaring one kind that points outside the backlog, validated by
/// `validate` (`url`, `any`, …).
fn external_project(tasks: Vec<Task>, validate: &str) -> Project {
    project_with(
        tasks,
        &format!("[[tasks.links.kinds]]\nname = \"discharged-by\"\nvalidate = \"{validate}\"\n"),
    )
}

fn args(format: GraphFormat, filter: Option<&str>, no_terminal: bool) -> GraphArgs {
    GraphArgs {
        filter: filter.map(ToOwned::to_owned),
        format,
        json: false,
        no_terminal,
    }
}

/// An open `a` with one `kind` edge to a `b` in `b_status`.
fn one_edge(kind: &str, b_status: &str) -> Vec<Task> {
    let a = linked_task("a", vec![link_edge("b.typ", kind)]);
    vec![with_status(a, "wip"), with_status(bare_task("b"), b_status)]
}

/// The graph of an open `a` with one `kind` edge to a done `b`, in `format`.
fn graph_of_one_edge(format: GraphFormat, kind: &str) -> String {
    build(
        &args(format, None, false),
        stub_project(one_edge(kind, "done")),
    )
    .unwrap()
}

/// A task `name` with one `discharged-by` edge to the external PR URL.
fn external_task(name: &str) -> Task {
    linked_task(
        name,
        vec![link_edge("https://example.com/pr/7", "discharged-by")],
    )
}

/// The graph of one open task pointing at the external PR URL, in `format`.
fn external_graph(format: GraphFormat) -> String {
    let a = external_task("a");
    build(
        &args(format, None, false),
        external_project(vec![with_status(a, "wip")], "url"),
    )
    .unwrap()
}

#[test]
fn dot_renders_an_edge_per_relation_kind() {
    let mut a = bare_task("a");
    a.title = "Alpha".to_owned();
    a.links = vec![
        link_edge("b.typ", "depends-on"),
        link_edge("c.typ", "parent"),
        noted_edge("d.typ", "related", "see also"),
    ];
    let tasks = vec![
        with_status(a, "wip"),
        with_status(bare_task("b"), "done"),
        bare_task("c"),
        bare_task("d"),
    ];
    let out = build(&args(GraphFormat::Dot, None, false), stub_project(tasks)).unwrap();
    assert!(out.contains("digraph mindtape"));
    assert!(out.contains("\"a\" -> \"b\" [label=\"depends-on\", style=solid"));
    assert!(
        out.contains("#c0392b"),
        "depends-on edge must use red colour"
    );
    assert!(out.contains("\"a\" -> \"c\" [label=\"parent\", style=bold"));
    assert!(out.contains("\"a\" -> \"d\" [label=\"related\", style=dashed"));
    assert!(out.contains("label=\"Alpha [wip]\""));
}

#[test]
fn dot_renders_a_cycle() {
    // a -> b -> a: rendering is a plain projection, so a dependency cycle draws
    // both edges (no toposort, nothing to reject).
    let a = linked_task("a", vec![link_edge("b.typ", "depends-on")]);
    let b = linked_task("b", vec![link_edge("a.typ", "depends-on")]);
    let out = build(
        &args(GraphFormat::Dot, None, false),
        stub_project(vec![a, b]),
    )
    .unwrap();
    assert!(out.contains("\"a\" -> \"b\""));
    assert!(out.contains("\"b\" -> \"a\""));
}

#[test]
fn filter_scopes_to_the_induced_subgraph() {
    // `not terminal` drops the done task b; a's edge to it is not induced.
    let out = build(
        &args(GraphFormat::Dot, Some("not terminal"), false),
        stub_project(one_edge("depends-on", "done")),
    )
    .unwrap();
    assert!(out.contains("\"a\""));
    assert!(!out.contains("\"b\""));
    assert!(!out.contains("->"));
}

#[test]
fn no_terminal_prunes_settled_tasks() {
    let out = build(
        &args(GraphFormat::Dot, None, true),
        stub_project(one_edge("depends-on", "done")),
    )
    .unwrap();
    assert!(out.contains("\"a\""));
    assert!(!out.contains("\"b\" [label"));
}

#[test]
fn dot_styles_blocked_and_ready_nodes() {
    // a depends on still-open b: a is blocked, b is ready.
    let out = build(
        &args(GraphFormat::Dot, None, false),
        stub_project(one_edge("depends-on", "wip")),
    )
    .unwrap();
    assert!(out.contains("\"a\" [label=\"a [wip]\", fillcolor=\"#fadbd8\"]"));
    assert!(out.contains("\"b\" [label=\"b [wip]\", fillcolor=\"#d5f5e3\"]"));
}

#[test]
fn mermaid_renders_nodes_edges_and_classes() {
    let out = build(
        &args(GraphFormat::Mermaid, None, false),
        stub_project(one_edge("depends-on", "done")),
    )
    .unwrap();
    assert!(out.starts_with("graph LR"));
    assert!(out.contains("-->|depends-on|"));
    assert!(out.contains(":::ready"));
    assert!(out.contains(":::settled"));
    assert!(out.contains("classDef ready"));
}

/// Assert the DOT graph of one `kind` edge contains each fragment.
fn assert_dot_edge(kind: &str, fragments: &[&str]) {
    let out = graph_of_one_edge(GraphFormat::Dot, kind);
    for fragment in fragments {
        assert!(out.contains(fragment), "{kind}: {out}");
    }
}

#[test]
fn dot_renders_recurred_from_edge() {
    assert_dot_edge("recurred-from", &["recurred-from", "dotted", "#7d3c98"]);
}

#[test]
fn dot_renders_supersedes_edge() {
    assert_dot_edge("supersedes", &["supersedes", "style=dashed", "#7f8c8d"]);
}

#[test]
fn dot_renders_duplicates_edge() {
    assert_dot_edge("duplicates", &["duplicates", "dashed", "#7f8c8d"]);
}

#[test]
fn mermaid_renders_recurred_edge() {
    let out = graph_of_one_edge(GraphFormat::Mermaid, "recurred-from");
    assert!(out.contains("-.->"));
}

#[test]
fn mermaid_renders_parent_edge() {
    let out = graph_of_one_edge(GraphFormat::Mermaid, "parent");
    assert!(out.contains("==>"));
}

#[test]
fn mermaid_renders_related_edge() {
    let out = graph_of_one_edge(GraphFormat::Mermaid, "related");
    assert!(out.contains("-.->"));
}

/// Styles follow the configured kind's rules and role, not its spelling. A
/// renamed blocking kind draws solid red, a renamed hierarchy kind bold, a
/// renamed recurrence kind dotted, and a plain configured kind dashed.
#[test]
fn dot_styles_a_renamed_kind_by_its_rule_and_role() {
    let config = "[[tasks.links.kinds]]\nname = \"needs\"\nblocking = true\n\
                  [[tasks.links.kinds]]\nname = \"epic\"\nrole = \"hierarchy\"\n\
                  [[tasks.links.kinds]]\nname = \"follows\"\nrole = \"recurrence\"\n\
                  [[tasks.links.kinds]]\nname = \"see-also\"\nnote = \"required\"\n";
    let project = |kind: &str| {
        let a = linked_task("a", vec![noted_edge("b.typ", kind, "why")]);
        project_with(
            vec![with_status(a, "wip"), with_status(bare_task("b"), "done")],
            config,
        )
    };
    let render =
        |format: GraphFormat, kind: &str| build(&args(format, None, false), project(kind)).unwrap();
    for (kind, dot_style, mermaid_edge) in [
        ("needs", "style=solid, color=\"#c0392b\"", "-->|needs|"),
        ("epic", "style=bold, color=\"#2471a3\"", "==>|epic|"),
        (
            "follows",
            "style=dotted, color=\"#7d3c98\"",
            "-.->|follows|",
        ),
        (
            "see-also",
            "style=dashed, color=\"#7f8c8d\"",
            "-.->|see-also|",
        ),
    ] {
        assert!(render(GraphFormat::Dot, kind).contains(dot_style), "{kind}");
        assert!(
            render(GraphFormat::Mermaid, kind).contains(mermaid_edge),
            "{kind}"
        );
    }
}

/// A kind the config does not declare (including under an empty kinds list)
/// falls back to the neutral solid style.
#[test]
fn unknown_or_undeclared_kind_gets_the_neutral_style() {
    let a = linked_task("a", vec![link_edge("b.typ", "depends-on")]);
    let out = build(
        &args(GraphFormat::Dot, None, false),
        project_with(
            vec![with_status(a, "wip"), bare_task("b")],
            "[tasks.links]\nkinds = []\n",
        ),
    )
    .unwrap();
    assert!(out.contains("style=solid, color=\"#34495e\""), "{out}");
}

/// A target outside the backlog renders as its own distinctly-styled leaf,
/// never a task node, and never on the readiness palette.
#[test]
fn dot_renders_an_external_target_as_a_distinct_node() {
    let out = external_graph(GraphFormat::Dot);
    assert!(
        out.contains(
            "\"external:https://example.com/pr/7\" [label=\"https://example.com/pr/7\", shape=note"
        ),
        "external node must render distinctly: {out}"
    );
    assert!(out.contains("#fdf3d0"), "external fill: {out}");
    assert!(
        out.contains("\"a\" -> \"external:https://example.com/pr/7\" [label=\"discharged-by\""),
        "{out}"
    );
}

/// The exclusion follows the `validate` axis, not the target string: a target
/// that happens to spell a loaded task's stem is still never traversed.
#[test]
fn external_kind_is_never_traversed_even_when_it_spells_a_stem() {
    let out = build(
        &args(GraphFormat::Dot, None, false),
        external_project(one_edge("discharged-by", "wip"), "any"),
    )
    .unwrap();
    assert!(
        !out.contains("\"a\" -> \"b\""),
        "an external edge is not a task-graph edge: {out}"
    );
    assert!(out.contains("\"a\" -> \"external:b.typ\""), "{out}");
    // `a` has no task-graph dependency, so it reads ready, not blocked.
    assert!(
        out.contains("\"a\" [label=\"a [wip]\", fillcolor=\"#d5f5e3\"]"),
        "{out}"
    );
}

#[test]
fn mermaid_renders_external_targets_in_their_own_class() {
    let out = external_graph(GraphFormat::Mermaid);
    assert!(
        out.contains("x0([\"https://example.com/pr/7\"]):::external"),
        "{out}"
    );
    assert!(out.contains("n0 -.->|discharged-by| x0"), "{out}");
    assert!(out.contains("classDef external"), "{out}");
}

/// Two tasks pointing at the same artifact share one node.
#[test]
fn repeated_external_target_renders_once() {
    let a = external_task("a");
    let b = external_task("b");
    let out = build(
        &args(GraphFormat::Dot, None, false),
        external_project(vec![with_status(a, "wip"), with_status(b, "wip")], "url"),
    )
    .unwrap();
    assert_eq!(
        out.matches("[label=\"https://example.com/pr/7\", shape=note")
            .count(),
        1,
        "{out}"
    );
}

#[test]
fn invalid_filter_errors() {
    let project = stub_project(vec![bare_task("a")]);
    let result = build(&args(GraphFormat::Dot, Some("!!bad!!"), false), project);
    assert!(result.is_err());
}

/// `run` must load a project from disk and print graph output. A body replaced
/// with `Ok(())` would exit 0 without output, caught by the stdout assertion.
#[test]
fn run_prints_graph_from_disk() {
    if std::env::var("_MT_GRAPH_RUN").is_err() {
        let dir = tempdir();
        // Scaffold project manually (must exist before run() calls open()).
        mindtape::test_support::write_bare_project(dir.path());
        write_file(dir.path(), "tasks/a.typ", TASK_SRC);
        // Need lib override for HarvestWorld evaluation.
        std::fs::create_dir_all(dir.path().join("lib")).unwrap();
        write_file(
            dir.path(),
            "lib/typst.toml",
            "[package]\nname = \"mindtape\"\nversion = \"0.6.0\"\nentrypoint = \"prelude.typ\"\n",
        );
        write_file(
            dir.path(),
            "lib/prelude.typ",
            mindtape::test_support::PRELUDE,
        );

        let output = mindtape::test_support::run_self_test(
            &mindtape::test_support::current_test_name(),
            "_MT_GRAPH_RUN",
            |child| {
                child.current_dir(dir.path());
            },
        );
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("digraph mindtape"),
            "run() should print graph output"
        );
        return;
    }
    // Child: call run() from cwd (the temp project).
    let args = GraphArgs {
        filter: None,
        format: GraphFormat::Dot,
        json: false,
        no_terminal: false,
    };
    assert!(super::run(&args).is_ok());
}
