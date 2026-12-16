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

    for known in KINDS.into_iter().chain(["ux-change", "dx-change"]) {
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

/// The two outcome forms fix the kind. Only implementation work asks for one.
#[test]
fn dogfood_templates_stamp_a_known_kind_or_offer_work_kinds() {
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
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
    for kind in ["ux-change", "dx-change"] {
        let source = std::fs::read_to_string(dir.join(format!("{kind}.typ"))).unwrap();
        assert!(source.contains(&format!(r#"x-kind: "{kind}""#)));
        assert!(allowed.contains(&mindtape::config::FieldLiteral::Str(kind.to_owned())));
    }
    let source = std::fs::read_to_string(dir.join("implementation-change.typ")).unwrap();
    let slot = mindtape::discover_slots(&source)
        .into_iter()
        .find(|slot| slot.name == "kind")
        .unwrap();
    let choices = slot.choices.unwrap();
    assert_eq!(choices.len(), KINDS.len());
    for kind in KINDS {
        let value = mindtape::config::FieldLiteral::Str(kind.to_owned());
        assert!(choices.contains(&value) && allowed.contains(&value));
    }
}
