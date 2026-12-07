//! The dogfood project (this repo's own `.mindtape/config.toml` +
//! `truth/tasks/**/*.typ`) must pass full task validation, not just the
//! JSON-schema shape check `config_schema_validate.rs` runs. Otherwise someone
//! could flip a required field like `estimate` on in config while the actual
//! backlog silently fails only via the git pre-commit hook, never `cargo test`.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

fn root() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", ".."].iter().collect()
}

/// Loads the config with both environment-derived directories dropped. Through
/// `load_config` this would merge the global `defaults.toml` of whoever runs the
/// suite, and a `[tasks]` line there could fail the repo's own backlog on their
/// machine alone.
fn config() -> mindtape::Config {
    mindtape::load_config_layered_from(&root(), None, None)
        .unwrap()
        .0
}

#[test]
fn dogfood_truth_tasks_pass_validation() {
    let root = root();
    let config = config();
    let outcome = mindtape::load_project(&root, &config);
    assert!(outcome.errors.is_empty(), "{:#?}", outcome.errors);

    // Only what fails `mt check` counts: a warn rule such as `keep-work-inside-changes-plan`
    // reads the git working tree, so it fires on whatever is in flight.
    let violations: Vec<_> = mindtape::validate(&outcome.tasks, &config)
        .into_iter()
        .filter(mindtape::Violation::is_fatal)
        .collect();
    assert!(violations.is_empty(), "{violations:#?}");
}

/// The first task in this repo's loaded backlog, under `config`.
fn first_task(config: &mindtape::Config) -> mindtape::Task {
    let outcome = mindtape::load_project(&root(), config);
    outcome.tasks.first().unwrap().clone()
}

/// `kind` names the kind of work a task is. The dogfood config declares the
/// vocabulary, so a misspelled or invented kind fails `mt check` rather than
/// silently falling out of every `x-kind == "milestone"` filter (the WIP limits).
#[test]
fn dogfood_config_rejects_an_unknown_kind() {
    let config = config();
    let item = first_task(&config);

    for known in KINDS {
        let violations = validate_with_kind(&item, &config, known);
        assert!(
            !violations.iter().any(|v| v.field == "x-kind"),
            "{known}: {violations:#?}"
        );
    }

    // `task` says nothing a task file does not already say; `chore` and
    // `umbrella` are the retired spellings of `dev` and `milestone`.
    for unknown in ["epic", "task", "chore", "umbrella"] {
        let violations = validate_with_kind(&item, &config, unknown);
        assert!(
            violations.iter().any(|v| v.field == "x-kind"),
            "{unknown} must be flagged: {violations:#?}"
        );
    }
}

/// `item` with `kind` stamped into its `x-kind` field, validated under `config`.
fn validate_with_kind(
    item: &mindtape::Task,
    config: &mindtape::Config,
    kind: &str,
) -> Vec<mindtape::Violation> {
    let mut item = item.clone();
    item.extras.insert(
        "x-kind".to_owned(),
        typst_harvest::HVal::Str(kind.to_owned()),
    );
    mindtape::validate(std::slice::from_ref(&item), config)
}

/// The commit types a task closes with (`dev` for the harness around the repo),
/// plus `milestone`, which closes through its leaves rather than a commit of its
/// own.
const KINDS: [&str; 7] = [
    "feat",
    "fix",
    "refactor",
    "docs",
    "test",
    "dev",
    "milestone",
];

/// An open task carries its kind, and a closed one is exempt, so history is not
/// backfilled.
///
/// The test stamps both halves onto a loaded task rather than searching for them
/// in the backlog. A backlog where every task has closed is a legitimate state,
/// the one this test unwraps a `None` on. The assertion is about the config's
/// `required` rule, not about what the backlog holds today.
#[test]
fn dogfood_config_requires_kind_on_open_tasks_only() {
    let config = config();
    let base = first_task(&config);
    let kind_flagged = |status: &str| {
        let mut item = base.clone();
        item.extras.remove("x-kind");
        item.status = Some(mindtape::Status {
            name: status.to_owned(),
            date: base.status.as_ref().and_then(|stamp| stamp.date.clone()),
            note: None,
        });
        mindtape::validate(&[item], &config)
            .iter()
            .any(|v| v.field == "x-kind")
    };

    let open = config.tasks.status.initial().unwrap().value.clone();
    let closed = config.tasks.status.terminal().first().unwrap().clone();
    assert!(kind_flagged(&open), "an open task without kind");
    assert!(!kind_flagged(&closed), "a closed task without kind");
}

/// A sweep template files one kind of finding, so it stamps that kind into
/// the `task.with(…)` head. `task.typ` files anything, so it leaves `kind` out
/// and `mt add` splices a choice over the configured vocabulary instead of a
/// second copy of it. `tweak.typ` files anything too, done, where the commit
/// subject carries the kind. The match uses the head's own two-space indent. A
/// body `slot(…, kind: "text")` argument sits there too, but never in the head,
/// which opens at `#show: task.with(` and ends at the first `)` line after it.
#[test]
fn dogfood_templates_stamp_a_known_kind_or_leave_it_to_config() {
    let config = config();
    let allowed = config
        .tasks
        .fields
        .get("x-kind")
        .unwrap()
        .ty
        .ty()
        .constraints()
        .enum_literals();
    let dir = root().join(".mindtape/templates");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let source = std::fs::read_to_string(&path).unwrap();
        let kind = source
            .lines()
            .skip_while(|line| !line.starts_with("#show: task.with("))
            .take_while(|line| *line != ")")
            .find_map(|line| line.strip_prefix("  x-kind: \""))
            .and_then(|rest| rest.strip_suffix("\","));
        let generic =
            ["task.typ", "tweak.typ"].contains(&path.file_name().unwrap().to_str().unwrap());
        match kind {
            None => assert!(generic, "{} stamps no kind", mindtape::display_path(path)),
            Some(kind) => {
                assert!(
                    !generic
                        && allowed
                            .iter()
                            .any(|value| value
                                == &mindtape::config::FieldLiteral::Str(kind.to_owned())),
                    "{} stamps `{kind}`; allowed {allowed:?}",
                    mindtape::display_path(path)
                );
            }
        }
    }
}
