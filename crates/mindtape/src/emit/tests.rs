//! Round-trip property tests for [`super::emit_task`]. For a representative
//! spread of `Task` values, emit then re-harvest through the real prelude
//! yields an equal task, modulo the loader-derived `file`/`derived_tags`/
//! `topo`/`blocks` and the order-normalized `links`. Grouping by kind/note can
//! reorder same-kind edges. The emitted source also passes
//! [`crate::validate::validate`] clean for that task's id.
#![allow(clippy::unwrap_used)]

use crate::test_support::tempdir;
use crate::test_support::write_file;
use std::collections::BTreeMap;
use std::path::Path;

use typst_harvest::HVal;

use crate::config::parse_config;
use crate::link::Link;
use crate::loader::{LoadOutcome, load_project};
use crate::model::numeric::{InputValue, NumValue};
use crate::model::{Status, Task};
use crate::test_support::{bare_task, set_kind};
use crate::validate::validate;

use super::{emit_task, emit_task_with};

use crate::test_support::PRELUDE;

/// Activates `ice` as the priority framework, leaving manual priority
/// allowed (the default), so both framework- and scalar-priority fixtures
/// validate against the same project.
pub(super) const CONFIG: &str = "[tasks.priority]\nframework = \"ice\"\n[tasks.fields.x-kind]\ntype = \"string\"\n\
     [tasks.fields.x-assignee]\ntype = \"string\"\n";

/// `CONFIG` plus a project-declared custom link kind, for the `edge(...)`
/// escape-hatch coverage.
const LINKS_CONFIG: &str = "[tasks.priority]\nframework = \"ice\"\n\
     [[tasks.links.kinds]]\nname = \"blocks\"\nnote = \"optional\"\n";

/// A minimal, self-valid stub task written at a link target's path so
/// resolution succeeds. Its own violations (if any) are irrelevant, since the
/// tests only assert the fixture-under-test's violations are empty.
const STUB: &str = crate::typst_task!("(\n  title: \"Stub\",\n  status: wip(2026, 1, 1),\n)\n");

/// Write the in-tree `lib/` package override, `config_text` to
/// `.mindtape/config.toml`, and every `(name, source)` under `tasks/`, then
/// load the project. Mirrors `crates/mindtape-cli/src/cmd/flip/tests.rs::setup`,
/// minus the CLI's `test_util::make_project` (unavailable from this crate).
pub(super) fn setup(dir: &Path, config_text: &str, files: &[(String, String)]) -> LoadOutcome {
    crate::test_support::write_lib_package(dir, PRELUDE);
    std::fs::create_dir_all(dir.join(".mindtape")).unwrap();
    let config_text = &format!("{config_text}{}", crate::test_support::LIB_ENTRY);
    write_file(dir, ".mindtape/config.toml", config_text);
    std::fs::create_dir_all(dir.join("tasks")).unwrap();
    for (name, source) in files {
        std::fs::write(dir.join("tasks").join(name), source).unwrap();
    }
    let config = parse_config(config_text).unwrap();
    load_project(dir, &config)
}

/// A `kind, task, note` sort key, so link-order differences introduced by
/// grouping (same kind, different notes) don't fail the round-trip compare.
fn link_sort_key(link: &Link) -> (String, String, Option<String>) {
    (link.kind.clone(), link.task.clone(), link.note.clone())
}

/// Round-trip `task` through `emit_task` + reload against `config_text`,
/// writing `stub_ids` as extra minimal tasks so `task`'s link targets
/// resolve. Asserts: the source parses to exactly one task, it equals `task`
/// field-by-field (modulo the loader-derived `file`/`derived_tags`/`topo`/
/// `blocks` and link order), and it passes validation with no violation
/// attributed to `task.id`.
pub(super) fn assert_round_trips(task: &Task, config_text: &str, stub_ids: &[&str]) {
    assert_round_trips_with(task, config_text, stub_ids, &[], &[]);
}

/// [`assert_round_trips`] with the project modules a body calls: `imports` are
/// the root-absolute paths the emitter writes as `#import "<path>": *`, and
/// each `modules` entry is a `(root-relative path, source)` the load resolves
/// one against.
pub(super) fn assert_round_trips_with(
    task: &Task,
    config_text: &str,
    stub_ids: &[&str],
    imports: &[&str],
    modules: &[(&str, &str)],
) {
    let dir = tempdir();
    for &(path, source) in modules {
        write_file(dir.path(), path, source);
    }
    let imports: Vec<String> = imports.iter().map(|path| (*path).to_owned()).collect();
    let source = emit_task_with(task, &imports);
    let mut files = vec![(format!("{}.typ", task.id), source.clone())];
    for id in stub_ids {
        files.push((format!("{id}.typ"), STUB.to_owned()));
    }
    let outcome = setup(dir.path(), config_text, &files);
    assert!(
        outcome.errors.is_empty(),
        "{:?}\n--- source ---\n{source}",
        outcome.errors
    );
    let mut reloaded = outcome
        .tasks
        .into_iter()
        .find(|found| found.id == task.id)
        .unwrap_or_else(|| panic!("task `{}` did not load\n--- source ---\n{source}", task.id));
    reloaded.file.clone_from(&task.file);
    reloaded.derived_tags.clone_from(&task.derived_tags);
    // `topo`/`blocks` are derived from the whole loaded set (`crate::graph::dep_rank`)
    // exactly as `derived_tags` is, and nothing about them is written to the
    // file — so the stub link targets this fixture plants give the reloaded
    // task a graph position the authored one never carried. Not a round-trip
    // property; `graph/dep_rank_tests.rs` is what pins their values.
    reloaded.topo = task.topo;
    reloaded.blocks = task.blocks;
    // Likewise `spans`: the loader reads it off the source it is handed,
    // and the authored fixture was built in memory with no source at all. What
    // a round trip owes is the fields the emitter writes — a line number is a
    // property of the file, not of the task.
    reloaded.spans = task.spans.clone();
    // And `answers`: the loader asks each `waits-on` checker now, which says
    // nothing about what the file holds.
    reloaded.answers.clone_from(&task.answers);
    // And `modified`: the loader stats the file it just wrote, which says
    // nothing about what the file holds.
    reloaded.modified.clone_from(&task.modified);
    reloaded.links.sort_by_key(link_sort_key);

    let mut expected = task.clone();
    expected.links.sort_by_key(link_sort_key);
    assert_eq!(reloaded, expected, "--- source ---\n{source}");

    let config = parse_config(config_text).unwrap();
    let all_tasks: Vec<Task> = {
        let mut fresh = setup(dir.path(), config_text, &files).tasks;
        fresh.retain(|found| found.id == task.id || stub_ids.contains(&found.id.as_str()));
        fresh
    };
    let violations = validate(&all_tasks, &config);
    let for_task: Vec<_> = violations
        .iter()
        .filter(|violation| violation.task_id == task.id)
        .collect();
    assert!(
        for_task.is_empty(),
        "{for_task:?}\n--- source ---\n{source}"
    );
}

/// A `wip` task named `id`, the prologue every round-trip test repeats.
pub(super) fn wip_task(id: &str) -> Task {
    let mut task = bare_task(id);
    task.status = Some(status("wip", "2026-06-01"));
    task
}

pub(super) fn status(name: &str, date: &str) -> Status {
    Status {
        name: name.to_owned(),
        date: Some(date.to_owned()),
        note: None,
    }
}

#[test]
fn round_trips_scalar_priority_and_difficulty() {
    let mut task = wip_task("scalar-priority");
    task.priority = Some(NumValue::Num(4.0));
    task.difficulty = Some(NumValue::Num(6.0));
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn round_trips_framework_priority() {
    let mut task = wip_task("framework-priority");
    let mut inputs = BTreeMap::new();
    inputs.insert("impact".to_owned(), InputValue::Num(8.0));
    inputs.insert("confidence".to_owned(), InputValue::Num(0.75));
    inputs.insert("ease".to_owned(), InputValue::Num(4.0));
    task.priority = Some(NumValue::Framework {
        name: "ice".to_owned(),
        inputs,
    });
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn round_trips_multi_kind_links_with_notes() {
    let mut task = wip_task("multi-kind-links");
    task.links = vec![
        Link {
            task: "alpha.typ".to_owned(),
            kind: "depends-on".to_owned(),
            note: None,
        },
        Link {
            task: "beta.typ".to_owned(),
            kind: "depends-on".to_owned(),
            note: Some("after the migration".to_owned()),
        },
        Link {
            task: "gamma.typ".to_owned(),
            kind: "related".to_owned(),
            note: Some("see also [prior] work \\ notes".to_owned()),
        },
    ];
    assert_round_trips(&task, CONFIG, &["alpha", "beta", "gamma"]);
}

#[test]
fn round_trips_custom_link_kind() {
    let mut task = wip_task("custom-link-kind");
    task.links = vec![Link {
        task: "delta.typ".to_owned(),
        kind: "blocks".to_owned(),
        note: Some("waiting on delta".to_owned()),
    }];
    assert_round_trips(&task, LINKS_CONFIG, &["delta"]);
}

#[test]
fn round_trips_estimate_and_dates() {
    let mut task = wip_task("estimate-and-dates");
    task.estimate = BTreeMap::from([("days".to_owned(), 1.0), ("hours".to_owned(), 2.5)]);
    task.due = Some("2026-07-01".to_owned());
    task.start = Some("2026-06-15".to_owned());
    task.reviewed = Some("2026-06-20".to_owned());
    task.tags = vec!["backend".to_owned()];
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn round_trips_waits_on_beside_tags() {
    let mut task = wip_task("waits-on");
    task.waits_on = vec!["up:pr-7".to_owned(), "up:a/b#9".to_owned()];
    task.tags = vec!["backend".to_owned()];
    let config = format!("{CONFIG}\n[[tasks.waits]]\nname = \"up\"\nrun = \"exit 0\"\n");
    assert_round_trips(&task, &config, &[]);
    assert!(
        emit_task(&task).contains("waits-on: (\"up:pr-7\", \"up:a/b#9\"),"),
        "{}",
        emit_task(&task)
    );
}

#[test]
fn round_trips_multi_tag() {
    let mut task = wip_task("multi-tag");
    task.tags = vec!["backend".to_owned(), "cli".to_owned()];
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn round_trips_extras_scalars_and_nested() {
    let mut task = wip_task("extras");
    task.extras = BTreeMap::from([
        ("x-str".to_owned(), HVal::Str("hello \"world\"".to_owned())),
        ("x-int".to_owned(), HVal::Int(3)),
        ("x-float".to_owned(), HVal::Float(3.0)),
        ("x-bool".to_owned(), HVal::Bool(true)),
        (
            "x-list".to_owned(),
            HVal::Array(vec![
                HVal::Str("one".to_owned()),
                HVal::Str("two".to_owned()),
            ]),
        ),
        (
            "x-map".to_owned(),
            HVal::Dict(BTreeMap::from([
                ("a".to_owned(), HVal::Int(1)),
                ("in-review".to_owned(), HVal::Bool(false)),
            ])),
        ),
    ]);
    let extras = format!(
        "{CONFIG}\
         [tasks.fields.x-str]\ntype = \"string\"\n\
         [tasks.fields.x-int]\ntype = \"integer\"\n\
         [tasks.fields.x-float]\ntype = \"number\"\n\
         [tasks.fields.x-bool]\ntype = \"boolean\"\n\
         [tasks.fields.x-list]\ntype = {{ type = \"array\", items = \"string\" }}\n\
         [tasks.fields.x-map]\ntype = {{ type = \"object\", additionalProperties = true }}\n"
    );
    assert_round_trips(&task, &extras, &[]);
}

#[test]
fn round_trips_status_with_note() {
    let mut task = bare_task("status-note");
    task.status = Some(Status {
        name: "wip".to_owned(),
        date: Some("2026-06-05".to_owned()),
        note: Some("waiting on * review".to_owned()),
    });
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn round_trips_non_empty_body() {
    let mut task = wip_task("with-body");
    task.body = "== Summary\n\nSome prose about the task.".to_owned();
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn emits_nothing_after_marker_when_body_empty() {
    let task = wip_task("empty-body");
    let source = emit_task(&task);
    assert!(source.ends_with(")\n"), "{source}");
}

#[test]
fn round_trips_kind_and_assignee() {
    let mut task = wip_task("kind-and-assignee");
    set_kind(&mut task, Some("bug"));
    task.extras
        .insert("x-assignee".to_owned(), HVal::Str("ada".to_owned()));
    assert_round_trips(&task, CONFIG, &[]);
}

#[test]
fn emits_label_priority_as_a_string() {
    let mut task = wip_task("label-priority");
    task.priority = Some(NumValue::Label("high".to_owned()));
    let source = emit_task(&task);
    assert!(source.contains("priority: \"high\""), "{source}");
}

#[test]
fn emits_moscow_framework_as_a_positional_call() {
    // `moscow(level)` takes one positional argument, not a named one —
    // distinct emission shape from every other named framework.
    let mut task = wip_task("moscow-priority");
    task.priority = Some(NumValue::Framework {
        name: "moscow".to_owned(),
        inputs: BTreeMap::from([("level".to_owned(), InputValue::Text("must".to_owned()))]),
    });
    let source = emit_task(&task);
    assert!(source.contains("priority: moscow(\"must\")"), "{source}");
}

#[test]
fn emits_unnamed_framework_via_the_generic_escape_hatch() {
    let mut task = wip_task("custom-framework-priority");
    task.priority = Some(NumValue::Framework {
        name: "custom".to_owned(),
        inputs: BTreeMap::new(),
    });
    let source = emit_task(&task);
    assert!(
        source.contains("priority: framework(\"custom\")"),
        "{source}"
    );
}

#[test]
fn emits_unnamed_framework_with_inputs_via_the_generic_escape_hatch() {
    let mut task = wip_task("custom-framework-with-inputs");
    task.priority = Some(NumValue::Framework {
        name: "custom".to_owned(),
        inputs: BTreeMap::from([
            ("flag".to_owned(), InputValue::Bool(true)),
            ("note".to_owned(), InputValue::Text("careful".to_owned())),
        ]),
    });
    let source = emit_task(&task);
    assert!(
        source.contains(r#"priority: framework("custom", flag: true, note: "careful")"#),
        "{source}"
    );
}

/// A body that calls a project helper evaluates when the emitter writes the
/// project's import above it, and the round trip carries the body unchanged.
/// The module exports its own `task` too, and the prelude imported last keeps
/// that name.
#[test]
fn round_trips_a_body_that_calls_a_project_helper() {
    let mut task = bare_task("helper-call");
    task.body = "== Summary\n\n#emphasize[A body that calls the project helper.]".to_owned();
    task.status = Some(status("wip", "2026-06-01"));
    assert_round_trips_with(
        &task,
        CONFIG,
        &[],
        &["/truth/prelude/2/lib.typ"],
        &[(
            "truth/prelude/2/lib.typ",
            "#let emphasize(body) = text(weight: \"bold\", body)\n\
             #let task(..) = [shadow]\n",
        )],
    );
}

/// An empty import list writes the exact file the emitter wrote before the
/// list existed: the prelude import, a blank line, then the `#show` header.
#[test]
fn an_empty_import_list_writes_the_unchanged_file() {
    let mut task = wip_task("no-imports");
    task.body = "== Summary\n\nSome prose.".to_owned();
    let expected = "#import \"@local/mindtape:0.7.0\": *\n\n\
         #show: task.with(\n  title: \"no-imports\",\n  status: wip(2026, 6, 1),\n)\n\n\
         == Summary\n\nSome prose.\n";
    assert_eq!(emit_task_with(&task, &[]), expected);
}

/// Each configured import comes before the prelude import, in order, and the
/// blank line that starts the body still separates the header from the `#show`
/// call. A project wildcard imported earlier cannot shadow a core name.
#[test]
fn emits_configured_imports_in_order_before_the_prelude() {
    let task = bare_task("ordered-imports");
    let source = emit_task_with(
        &task,
        &[
            "/truth/prelude/2/lib.typ".to_owned(),
            "/helpers/labels.typ".to_owned(),
        ],
    );
    let expected = "#import \"/truth/prelude/2/lib.typ\": *\n\
         #import \"/helpers/labels.typ\": *\n\
         #import \"@local/mindtape:0.7.0\": *\n\n\
         #show: task.with(\n";
    assert!(source.starts_with(expected), "{source}");
}

#[test]
fn emits_deterministic_field_order() {
    let mut task = wip_task("deterministic");
    task.priority = Some(NumValue::Num(4.0));
    task.tags = vec!["a".to_owned()];
    let first = emit_task(&task);
    let second = emit_task(&task);
    assert_eq!(first, second);
}

/// A `count(...)` unit writes back as the count. A plain regex or ast-grep
/// pattern writes as a raw block, one holding a backtick or a line break as an
/// escaped string, and a glob's quote escaped. What resolves is the loader's
/// business. The test compares only the authored half.
#[test]
fn round_trips_a_count_estimate() {
    use crate::estimate_queries::CountEstimate;
    use crate::query::Query;
    let grep = |regex: &str, glob: Option<&str>| Query::Grep {
        regex: regex.to_owned(),
        glob: glob.map(str::to_owned),
    };
    let count = CountEstimate {
        manual: 2.0,
        queries: vec![
            grep(r"fn \w+\(", Some("src/**")),
            grep("a`b\nc", None),
            Query::Glob {
                pattern: "docs/\"q\"*".to_owned(),
            },
            Query::AstGrep {
                language: "rust".to_owned(),
                pattern: "parse_task($$$ARGS)".to_owned(),
                glob: Some("crates/**".to_owned()),
            },
            Query::AstGrep {
                language: "rs".to_owned(),
                pattern: "a`b".to_owned(),
                glob: None,
            },
        ],
        matches: Vec::new(),
        problem: None,
    };
    let mut task = bare_task("counted");
    task.estimate.insert("hours".to_owned(), 1.0);
    task.estimate.insert("files".to_owned(), 9.0);
    task.estimate_counts
        .insert("files".to_owned(), count.clone());
    let source = emit_task(&task);
    assert!(
        source.contains(r#"count(2, grep(`fn \w+\(`, "src/**"), grep("a`b"#),
        "{source}"
    );
    assert!(
        source.contains("ast_grep(\"rust\", `parse_task($$$ARGS)`, \"crates/**\")"),
        "{source}"
    );
    assert!(source.contains("ast_grep(\"rs\", \"a`b\")"), "{source}");
    let dir = tempdir();
    let outcome = setup(
        dir.path(),
        CONFIG,
        &[("counted.typ".to_owned(), source.clone())],
    );
    let reloaded = outcome.tasks.first().unwrap();
    let mut back = reloaded.estimate_counts.get("files").unwrap().clone();
    back.problem = None;
    back.matches.clear();
    assert_eq!(back, count, "--- source ---\n{source}");
    assert_eq!(reloaded.estimate.get("hours"), Some(&1.0));
}
