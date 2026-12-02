//! The body-marker half of the candidate seam. A candidate harvest supplies
//! both the `mindtape.task` marker and every other marker its body emits, so a
//! `check` rule over `field = "markers"` sees what a load of the written file
//! would. This module sits apart from `validate/candidate_tests.rs`, which was
//! near the linecop cap, along the marker-versus-shape seam. The shared
//! `marker`/`setup` helpers stay in the parent test module.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::Path;

use super::tests::{marker, setup};
use super::{BodyRules, Candidate, check_candidate, harvest_candidate};
use crate::test_support::{project_with_file, write_file};

/// A project whose one rule reads the body markers a task emits and refuses a
/// body with none. It is the rule `mt add` runs before it writes.
const MARKERS_RULE: &str = "\
[tasks]
roots = [\"tasks\"]

[[tasks.rules]]
name = \"goal-marker\"
when = \"!terminal\"
check = { typst = \"check.typ\", function = \"check-markers\", field = \"markers\" }
message = \"rate a goal in the body\"
severity = \"error\"
";

/// The rule calls a function that expects exactly one labelled marker.
const CHECK_MARKERS: &str = "\
#let check-markers(markers) = {
  if markers.len() != 1 { return (\"one marker expected: \" + repr(markers),) }
  if markers.at(0).label != \"goals\" { return (\"label: \" + repr(markers),) }
  ()
}
";

/// A task marker source with one labelled body marker after it.
fn with_goals(status: &str) -> String {
    format!(
        "{}\n#metadata((goal: \"implementable-tasks\", verdict: \"helps\")) <goals>\n",
        marker(status)
    )
}

/// A marker carrying `old` in `extras`, the shape a retired non-core field
/// takes once the prelude accepts it.
fn with_retired(status: &str) -> String {
    format!(
        "#metadata((\n  marker: \"mindtape.task\",\n  fields: (\n    title: \"Build\",\n    status: (name: {status:?}, date: datetime(year: 2026, month: 6, day: 1), note: none),\n  ),\n  extras: (old: \"v\"),\n))\n"
    )
}

/// A terminal candidate loses a retired value. An open candidate reports the
/// same refusal a load does.
#[test]
fn a_candidate_applies_the_retired_field_rule() {
    let dir = setup();
    let mut config = crate::parse_config("").unwrap();
    config.tasks.retired.fields = vec!["old".to_owned()];

    let terminal = with_retired("done");
    let task = harvest_candidate(
        dir.path(),
        &config,
        Candidate {
            rel: Path::new("tasks/t.typ"),
            source: &terminal,
        },
    )
    .unwrap();
    assert!(!task.extras.contains_key("old"), "{:?}", task.extras);

    let open = with_retired("wip");
    let error = harvest_candidate(
        dir.path(),
        &config,
        Candidate {
            rel: Path::new("tasks/t.typ"),
            source: &open,
        },
    )
    .unwrap_err();
    assert_eq!(
        error.message,
        "retired field `old` may only appear on a terminal task"
    );
    assert_eq!(error.hints, ["write `x-old` instead, or close the task"]);
}

/// A retired extra written as `none` still names the field, and the candidate
/// applies the same open-or-terminal rule.
#[test]
fn a_null_retired_extra_on_a_candidate_counts_as_written() {
    let dir = setup();
    let mut config = crate::parse_config("").unwrap();
    config.tasks.retired.fields = vec!["old".to_owned()];
    let null = |status: &str| {
        format!(
            "#metadata((\n  marker: \"mindtape.task\",\n  fields: (\n    title: \"Build\",\n    status: (name: {status:?}, date: datetime(year: 2026, month: 6, day: 1), note: none),\n  ),\n  extras: (old: none),\n))\n"
        )
    };

    let terminal = null("done");
    let task = harvest_candidate(
        dir.path(),
        &config,
        Candidate {
            rel: Path::new("tasks/t.typ"),
            source: &terminal,
        },
    )
    .unwrap();
    assert!(!task.extras.contains_key("old"), "{:?}", task.extras);

    let open = null("wip");
    assert!(
        harvest_candidate(
            dir.path(),
            &config,
            Candidate {
                rel: Path::new("tasks/t.typ"),
                source: &open,
            },
        )
        .is_err()
    );
}

/// One harvest gives the candidate both the marker that makes it a task and
/// the markers its body emits. A rule dressed as `check-goals` sees them before
/// the write, and a body without the marker is still refused. The door passed
/// an empty list before this, and refused an add the load accepted.
#[test]
fn a_candidate_sees_the_body_markers_its_source_emits() {
    let dir = project_with_file(setup(), ".mindtape/config.toml", MARKERS_RULE);
    write_file(dir.path(), "check.typ", CHECK_MARKERS);
    let config = crate::load_config(dir.path()).unwrap();
    let source = with_goals("wip");
    let candidate = Candidate {
        rel: Path::new("tasks/build.typ"),
        source: &source,
    };

    let task = harvest_candidate(dir.path(), &config, candidate).unwrap();
    assert_eq!(task.markers.len(), 1, "{:?}", task.markers);
    assert_eq!(task.markers[0].label.as_deref(), Some("goals"));

    let violations =
        check_candidate(dir.path(), &config, &[], candidate, BodyRules::default()).unwrap();
    assert!(violations.is_empty(), "{violations:?}");

    let bare = marker("wip");
    let refused = check_candidate(
        dir.path(),
        &config,
        &[],
        Candidate {
            rel: candidate.rel,
            source: &bare,
        },
        BodyRules::default(),
    )
    .unwrap();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0].field, "rules.goal-marker");
}
