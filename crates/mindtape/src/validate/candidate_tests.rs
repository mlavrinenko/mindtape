#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::test_support::tempdir;
use crate::test_support::{project_with_file, write_file};
use std::collections::HashSet;
use std::path::Path;

use super::{
    BodyRules, Candidate, check_candidate, check_candidates, elsewhere_violations,
    harvest_candidate,
};
use crate::config::Config;
use crate::loader::load_project;
use crate::model::Task;
use crate::parse_config;
use crate::validate::{Violation, validate};

/// The embedded floor config. `Config::default()` carries an empty status
/// legend, under which no status name is out of bounds and half these tests
/// would assert nothing.
fn floor() -> Config {
    parse_config("").unwrap()
}

/// A task marker source with the given status name, written the way the loader
/// tests do: a bare `#metadata(...)`, so these run without installing a
/// `@local/mindtape` package.
pub(crate) fn marker(status: &str) -> String {
    format!(
        "#metadata((
  marker: \"mindtape.task\",
  fields: (
    title: \"Build\",
    status: (name: {status:?}, date: datetime(year: 2026, month: 6, day: 1), note: none),
  ),
  extras: (:),
))
"
    )
}

pub(crate) fn setup() -> tempfile::TempDir {
    let dir = tempdir();
    crate::test_support::write_bare_project(dir.path());
    dir
}

/// The check evaluates and validates a candidate with nothing on disk at its
/// destination, and evaluating it puts nothing there either.
#[test]
fn checks_a_candidate_without_creating_its_file() {
    let dir = setup();
    let rel = Path::new("tasks/build.typ");
    let violations = check_at(dir.path(), &floor(), &[], rel, &marker("wip"));

    assert!(violations.is_empty(), "{violations:?}");
    assert!(
        !dir.path().join(rel).exists(),
        "checking a candidate must not write it"
    );

    let bad = check_at(dir.path(), &floor(), &[], rel, &marker("bogus"));
    assert_eq!(bad.len(), 1, "{bad:?}");
    let problem = &bad[0];
    assert_eq!((&*problem.task_id, &*problem.field), ("build", "status"));
    assert!(!dir.path().join(rel).exists());
}

/// [`check_candidate`] for `source` at `rel` against `existing`.
fn check_at(
    dir: &Path,
    config: &Config,
    existing: &[Task],
    rel: &Path,
    source: &str,
) -> Vec<Violation> {
    check_candidate(
        dir,
        config,
        existing,
        Candidate { rel, source },
        BodyRules::default(),
    )
    .unwrap()
}

/// [`check_candidate`] against `existing`, for a `"wip"` candidate at
/// `tasks/build.typ` under the floor config. Both
/// [`filters_out_violations_of_the_existing_tasks`] and
/// [`replaces_an_existing_task_at_the_same_path`] make this call, against
/// different `existing` sets.
fn check_wip_candidate_for_build(dir: &Path, config: &Config, existing: &[Task]) -> Vec<Violation> {
    check_at(
        dir,
        config,
        existing,
        Path::new("tasks/build.typ"),
        &marker("wip"),
    )
}

/// Violations on the tasks already on disk belong to the project, not to this
/// write. The check returns only the candidate's own.
#[test]
fn filters_out_violations_of_the_existing_tasks() {
    let dir = project_with_file(setup(), "tasks/old.typ", marker("bogus"));
    let config = floor();
    let existing = load_project(dir.path(), &config).tasks;
    assert_eq!(existing.len(), 1);

    let violations = check_wip_candidate_for_build(dir.path(), &config, &existing);

    assert!(violations.is_empty(), "{violations:?}");
}

/// The check evaluates the candidate *at its destination*, so the folder-derived
/// tags and nesting depth are the ones the written file would carry. They are
/// not the ones of wherever a staging copy might have sat.
#[test]
fn derives_tags_and_depth_from_the_destination_path() {
    let dir = setup();
    let config = parse_config(
        r#"
[[tasks.roots]]
path = "tasks"
name = "mt"
derive-tags = true

[tasks.derive-tags]
collect = ["segments"]
"#,
    )
    .unwrap();
    let source = marker("wip");

    let task = harvest_candidate(
        dir.path(),
        &config,
        Candidate {
            rel: Path::new("tasks/backend/auth/login.typ"),
            source: &source,
        },
    )
    .unwrap();

    assert_eq!(task.id, "login");
    assert_eq!(
        task.derived_tags,
        vec!["mt".to_owned(), "backend".to_owned(), "auth".to_owned()]
    );
    assert_eq!(task.depth, 2);
}

/// A source that evaluates but carries no task marker is a source failure, and
/// says so: there is no file to blame it on.
#[test]
fn errors_when_the_source_harvests_no_marker() {
    let dir = setup();
    let err = harvest_candidate(
        dir.path(),
        &floor(),
        Candidate {
            rel: Path::new("tasks/build.typ"),
            source: "= Just notes\n",
        },
    )
    .unwrap_err();

    assert_eq!(err.file, Path::new("tasks/build.typ"));
    assert!(err.message.contains("no task marker"), "{}", err.message);
}

/// The check reports a source Typst cannot evaluate as a load error rather than
/// panicking or mistaking it for a clean parse.
#[test]
fn errors_when_the_source_fails_to_evaluate() {
    let dir = setup();
    let err = harvest_candidate(
        dir.path(),
        &floor(),
        Candidate {
            rel: Path::new("tasks/build.typ"),
            source: "#import \"@local/nope:9.9.9\": *\n",
        },
    )
    .unwrap_err();

    assert_eq!(err.file, Path::new("tasks/build.typ"));
    assert!(!err.message.is_empty());
    assert_eq!(err.line, Some(1));
}

/// A destination that climbs out of the root still evaluates. Its source reads
/// at a reserved in-root path, and the field door can refuse an undeclared
/// name there. The task keeps the destination's path.
#[test]
fn an_outside_destination_still_evaluates() {
    let dir = setup();
    let task = harvest_candidate(
        dir.path(),
        &floor(),
        Candidate {
            rel: Path::new("../build.typ"),
            source: &marker("wip"),
        },
    )
    .unwrap();

    assert_eq!(task.file, Path::new("../build.typ"));
    assert_eq!(task.title, "Build");
}

/// A task marker with `depends-on` edges, the batch fixture, since an edge is
/// the cheapest rule that one candidate alone cannot answer.
fn linked(deps: &[&str]) -> String {
    let links: String = deps
        .iter()
        .map(|dep| format!("(task: {dep:?}, kind: \"depends-on\", note: none),"))
        .collect();
    format!(
        "#metadata((
  marker: \"mindtape.task\",
  fields: (
    title: \"Build\",
    status: (name: \"wip\", date: none, note: none),
    links: ({links}),
  ),
  extras: (:),
))
"
    )
}

/// The reason a batch is one call and not a loop: `a` depends on `b`, and `b`
/// exists only as the other candidate. Together the edge resolves.
#[test]
fn resolves_an_edge_between_two_candidates_in_one_batch() {
    let dir = setup();
    let a = linked(&["b.typ"]);
    let b = linked(&[]);
    let batch = [
        Candidate {
            rel: Path::new("tasks/a.typ"),
            source: &a,
        },
        Candidate {
            rel: Path::new("tasks/b.typ"),
            source: &b,
        },
    ];

    let results = check_candidates(dir.path(), &floor(), &[], &batch, BodyRules::default());

    assert_eq!(results.len(), 2);
    let checked = results[0].as_ref().unwrap();
    assert_eq!(checked.task.id, "a");
    assert!(checked.violations.is_empty(), "{:?}", checked.violations);
}

/// The same candidate checked alone cannot see its peer. This is the negative
/// half of the pair above, which pins "checked together" as necessary rather
/// than merely true.
#[test]
fn an_edge_to_a_batch_peer_fails_when_checked_alone() {
    let dir = setup();
    let a = linked(&["b.typ"]);

    let violations = check_candidate(
        dir.path(),
        &floor(),
        &[],
        Candidate {
            rel: Path::new("tasks/a.typ"),
            source: &a,
        },
        BodyRules::default(),
    )
    .unwrap();

    assert!(!violations.is_empty());
}

/// One entry that does not evaluate is its own `Err` and does not cost the rest
/// their verdict: a batch reports per entry, so a writer can land the good ones.
#[test]
fn a_candidate_that_fails_to_evaluate_does_not_sink_the_batch() {
    let dir = setup();
    let good = marker("wip");
    let batch = [
        Candidate {
            rel: Path::new("tasks/broken.typ"),
            source: "= no marker here\n",
        },
        Candidate {
            rel: Path::new("tasks/good.typ"),
            source: &good,
        },
    ];

    let results = check_candidates(dir.path(), &floor(), &[], &batch, BodyRules::default());

    assert!(results[0].is_err());
    let checked = results[1].as_ref().unwrap();
    assert_eq!(checked.task.id, "good");
    assert!(checked.violations.is_empty(), "{:?}", checked.violations);
}

/// The check treats a candidate overwriting a task already at its path as a
/// rewrite: the old copy drops out, so the two never collide on the shared id.
#[test]
fn replaces_an_existing_task_at_the_same_path() {
    let dir = project_with_file(setup(), "tasks/build.typ", marker("bogus"));
    let config = floor();
    let existing = load_project(dir.path(), &config).tasks;

    let violations = check_wip_candidate_for_build(dir.path(), &config, &existing);

    assert!(violations.is_empty(), "{violations:?}");
}

/// One candidate at `tasks/b.typ`, checked against the project as loaded. The
/// two cycle tests below share this invocation and differ only in their source
/// body, so it lives here rather than copied into both.
fn candidate_at_b(root: &Path, config: &Config, existing: &[Task], source: &str) -> Vec<Violation> {
    check_candidate(
        root,
        config,
        existing,
        Candidate {
            rel: Path::new("tasks/b.typ"),
            source,
        },
        BodyRules::default(),
    )
    .unwrap()
}

/// The check returns a batch edge that closes a cycle with a task already on
/// disk as the candidate's `elsewhere` breach, on the task it reports on. The
/// cycle reports on the existing member, which the batch never writes.
/// Dropping it as "not the candidate's" would let the write land a graph
/// `mt check` rejects on a neighbour. Its message is `mt check`'s own.
#[test]
fn a_batch_edge_that_closes_a_cycle_comes_back_as_elsewhere() {
    let dir = project_with_file(setup(), "tasks/a.typ", linked(&["b.typ"]));
    let config = floor();
    let existing = load_project(dir.path(), &config).tasks;
    assert_eq!(existing.len(), 1);

    let b = linked(&["a.typ"]);
    let candidate = Candidate {
        rel: Path::new("tasks/b.typ"),
        source: &b,
    };
    let answer = check_candidates(
        dir.path(),
        &config,
        &existing,
        &[candidate],
        BodyRules::default(),
    )
    .remove(0)
    .unwrap();

    assert!(answer.violations.is_empty(), "{:?}", answer.violations);
    assert_eq!(answer.elsewhere.len(), 1, "{:?}", answer.elsewhere);
    assert_eq!(answer.elsewhere[0].task_id, "a");
    assert_eq!(answer.elsewhere[0].field, "depends-on");
    assert!(
        !answer.elsewhere[0].message.contains("(reported on"),
        "{}",
        answer.elsewhere[0].message
    );
    // The single-candidate door still refuses on it.
    let violations = candidate_at_b(dir.path(), &config, &existing, &b);
    assert_eq!(violations.len(), 1, "{violations:?}");
}

/// The mirror case, where the cycle belongs to the candidate itself. The
/// candidate's direct list already carries it, so the elsewhere pass must not
/// re-add it as a second, unreworded copy.
#[test]
fn a_cycle_on_the_candidate_is_not_reported_twice() {
    let dir = project_with_file(setup(), "tasks/z.typ", linked(&["b.typ"]));
    let config = floor();
    let existing = load_project(dir.path(), &config).tasks;
    assert_eq!(existing.len(), 1);

    let b = linked(&["z.typ"]);
    let violations = candidate_at_b(dir.path(), &config, &existing, &b);

    assert_eq!(violations.len(), 1, "{violations:?}");
    assert_eq!(violations[0].task_id, "b");
    assert!(
        !violations[0].message.contains("(reported on"),
        "{}",
        violations[0].message
    );
}

/// A violation the project already carried before the batch is not the batch's
/// doing. The check drops an identical triple field by field, so a pre-existing
/// cycle does not come back on every unrelated write.
#[test]
fn an_already_present_cycle_is_not_attributed_to_the_batch() {
    let dir = project_with_file(setup(), "tasks/a.typ", linked(&["b.typ"]));
    write_file(dir.path(), "tasks/b.typ", linked(&["a.typ"]));
    let config = floor();
    let existing = load_project(dir.path(), &config).tasks;

    let mut sorted = existing.clone();
    sorted.sort_by(|left, right| left.id.cmp(&right.id));
    let before = validate(&sorted, &config);
    let cycle = before
        .iter()
        .find(|violation| violation.field == "depends-on")
        .expect("the fixture is a cycle");

    let none: HashSet<&str> = HashSet::new();
    let kept = elsewhere_violations(&existing, &config, &none, std::slice::from_ref(cycle));

    assert!(kept.is_empty(), "{kept:?}");
}

/// The `links[].path` rule refuses a write when the loaded target moved to
/// another month and the edge doesn't point at the approved path.
#[test]
fn a_link_path_rule_refuses_a_write_when_the_target_moved() {
    let dir = setup();
    let config = parse_config(
        "[[tasks.rules]]\nname = \"approved-target\"\nassert = 'links.all(l => l.kind != \"depends-on\" or l.path == \"tasks/2026-11/approved.typ\")'\n",
    )
    .unwrap();
    let mut approved = crate::test_support::bare_task("approved");
    let rel = Path::new("tasks/2026-12/source.typ");
    for (month, refused) in [("2026-11", false), ("2026-10", true)] {
        approved.file = format!("tasks/{month}/approved.typ").into();
        let source = linked(&[&format!("../{month}/approved.typ")]);
        let violations = check_at(
            dir.path(),
            &config,
            std::slice::from_ref(&approved),
            rel,
            &source,
        );
        assert_eq!(
            violations
                .iter()
                .any(|v| v.field == "rules.approved-target"),
            refused,
            "{violations:?}"
        );
        assert!(
            !violations.iter().any(|v| v.field == "depends-on"),
            "the target resolves: {violations:?}"
        );
    }
}

#[test]
fn deleting_a_target_breaks_even_a_non_acyclic_edge_on_a_survivor() {
    let dir = setup();
    let config = floor();
    let source = linked(&["b.typ"]).replace("depends-on", "duplicates");
    write_file(dir.path(), "tasks/a.typ", &source);
    write_file(dir.path(), "tasks/b.typ", linked(&[]));
    let existing = load_project(dir.path(), &config).tasks;
    assert!(validate(&existing, &config).is_empty());
    let change = super::Change {
        removed: &[Path::new("tasks/b.typ")],
        ..Default::default()
    };
    let (answers, breaches) = super::check_change(
        dir.path(),
        &config,
        &existing,
        &change,
        BodyRules::default(),
    );
    assert!(answers.is_empty());
    assert_eq!(breaches.len(), 1, "{breaches:?}");
    assert_eq!(breaches[0].task_id, "a");
}
