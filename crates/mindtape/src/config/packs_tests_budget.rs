//! The `mindtape:wip-caps` and `mindtape:budget` packs, loaded through the
//! real registry. The tests cover their rules with each parameter's default and
//! with a `with` value, and the Changes collector and path set `budget`
//! provides. They also cover the project's own keys that merge over them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::config::Config;
use crate::config::layers::load_config_layered_from;
use crate::config::{CollectorQuery, SectionSpec};
use crate::filter::Filter;
use crate::model::Task;
use crate::test_support::home_and_project;

/// The config a project holding `own` as its `.mindtape/config.toml` loads.
pub(super) fn load(own: &str) -> Config {
    let (_tmp, home, project) = home_and_project();
    std::fs::write(project.join(".mindtape").join("config.toml"), own).unwrap();
    load_config_layered_from(&project, Some(&home), None)
        .unwrap()
        .0
}

/// The `(when, assert)` of the rule `name`, with a missing one as `""`.
fn rule(config: &Config, name: &str) -> (String, String) {
    let rule = config
        .tasks
        .rules
        .iter()
        .find(|rule| rule.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no rule {name}"));
    (
        rule.when.clone().unwrap_or_default(),
        rule.assertion.clone().unwrap_or_default(),
    )
}

/// Each cap pack declares the `x-kind` its rules read, so the documented
/// one-line adoption loads without `mindtape:tasks` beside it.
#[test]
fn each_cap_pack_loads_standalone() {
    for pack in ["mindtape:wip-caps", "mindtape:budget"] {
        let config = load(&format!("extends = [\"{pack}\"]\n"));
        assert!(
            config.tasks.fields.contains_key("x-kind"),
            "{pack} must declare the field its rules read"
        );
    }
}

/// The empty declaration the caps add must not clobber the enum and required
/// rule `mindtape:tasks` declares when the flagship packs extend together.
#[test]
fn the_caps_keep_the_tasks_packs_x_kind_declaration() {
    let config =
        load("extends = [\"mindtape:tasks\", \"mindtape:wip-caps\", \"mindtape:budget\"]\n");
    let allowed: Vec<String> = config.tasks.fields["x-kind"]
        .ty
        .ty()
        .constraints()
        .enum_literals()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        allowed,
        [
            "feat",
            "fix",
            "refactor",
            "docs",
            "test",
            "dev",
            "decision",
            "milestone"
        ]
    );
}

#[test]
fn wip_caps_ships_both_caps_at_one() {
    let config = load("extends = [\"mindtape:wip-caps\"]\n");
    assert_eq!(
        rule(&config, "keep-one-milestone-in-progress"),
        (
            r#"status != none and status.name == "wip" and x-kind == "milestone""#.to_owned(),
            r#"tasks.filter(t => t.status != none and t.status.name == "wip" and t.x-kind == "milestone").len() <= 1"#.to_owned()
        )
    );
    assert_eq!(
        rule(&config, "keep-one-task-in-progress"),
        (
            r#"status != none and status.name == "wip" and x-kind != "milestone""#.to_owned(),
            r#"tasks.filter(t => t.status != none and t.status.name == "wip" and t.x-kind != "milestone").len() <= 1"#.to_owned()
        )
    );
}

#[test]
fn wip_caps_takes_each_cap_as_a_parameter() {
    let config = load(
        "extends = [{ pack = \"mindtape:wip-caps\", with = { milestones = 2, leaves = 3 } }]\n",
    );
    assert!(
        rule(&config, "keep-one-milestone-in-progress")
            .1
            .ends_with("<= 2")
    );
    assert!(
        rule(&config, "keep-one-task-in-progress")
            .1
            .ends_with("<= 3")
    );
}

#[test]
fn budget_ships_both_rules_with_their_defaults() {
    let config = load("extends = [\"mindtape:budget\"]\n");
    assert_eq!(
        rule(&config, "cap-judgment-work-at-max-source-files"),
        (
            r#"not terminal and x-kind != "milestone" and x-difficulty != none and x-difficulty >= 3"#.to_owned(),
            r#"count_paths(derived.changes, "@source") <= 5"#.to_owned()
        )
    );
    assert_eq!(
        rule(&config, "keep-work-inside-changes-plan"),
        (
            r#"status != none and status.name == "wip""#.to_owned(),
            r#"changed("staged+worktree", "@source") <= count_paths(derived.changes, "@source")"#
                .to_owned()
        )
    );
}

#[test]
fn budget_collects_the_changes_section_as_paths() {
    let config = load("extends = [\"mindtape:budget\"]\n");
    let spec = config
        .tasks
        .collectors
        .iter()
        .find(|spec| spec.name == "changes")
        .expect("the budget pack declares the changes collector");
    assert_eq!(spec.when.as_deref(), Some("not terminal"));
    assert!(spec.returns.is_path_list());
    assert!(
        matches!(&spec.query, CollectorQuery::Regex(query)
            if query.section == SectionSpec::Name("Changes".to_owned())
                && query.pattern == r"(?m)^\s*-\s+`([^`]+)`"),
        "{:?}",
        spec.query
    );

    let mut task = Task {
        id: "t".to_owned(),
        body: "== Changes\n\n- `src/a.rs`: one\n- `src/b.rs`: two\n".to_owned(),
        ..Task::default()
    };
    crate::collect::annotate(std::slice::from_mut(&mut task), &config);
    assert_eq!(
        task.derived["changes"].as_array().unwrap().len(),
        2,
        "{:?}",
        task.derived
    );
    assert!(
        Filter::parse(r#"count_paths(derived.changes, "@source") == 2"#)
            .unwrap()
            .matches(&task, &config)
            .unwrap()
    );
}

#[test]
fn budget_takes_the_cap_and_the_difficulty_floor_as_parameters() {
    let config = load(
        "extends = [{ pack = \"mindtape:budget\", with = { max-files = 8, min-difficulty = 4 } }]\n",
    );
    let (when, assertion) = rule(&config, "cap-judgment-work-at-max-source-files");
    assert!(when.ends_with("x-difficulty >= 4"), "{when}");
    assert_eq!(assertion, r#"count_paths(derived.changes, "@source") <= 8"#);
}

#[test]
fn budget_sizes_in_source_files_over_every_path() {
    let config = load("extends = [\"mindtape:budget\"]\n");
    assert_eq!(config.tasks.estimate.units, ["src-files"]);
    assert_eq!(config.dicts["source"].values, ["**"]);
}

#[test]
fn a_projects_queries_and_source_set_merge_over_the_packs() {
    let config = load(
        "extends = [\"mindtape:budget\"]\n\n\
         [tasks.estimate]\nunits = [\"src-files\", \"hunks\"]\n\n\
         [tasks.estimate.queries]\nhunks = \"@source\"\n\n\
         [dicts.source]\nvalues = [\"!docs/**\"]\n",
    );
    assert_eq!(config.tasks.estimate.units, ["src-files", "hunks"]);
    assert_eq!(config.tasks.estimate.queries["hunks"], "@source");
    assert!(!config.tasks.estimate.queries.contains_key("src-files"));
    assert_eq!(config.dicts["source"].values, ["!docs/**"]);
}

#[test]
fn both_packs_adopt_together_without_a_clash() {
    let config = load(
        "extends = [\"mindtape:tasks\", \"mindtape:wip-caps\", \
         { pack = \"mindtape:budget\", with = { max-files = 8 } }]\n",
    );
    for name in [
        "keep-one-milestone-in-progress",
        "keep-one-task-in-progress",
        "cap-judgment-work-at-max-source-files",
        "keep-work-inside-changes-plan",
    ] {
        rule(&config, name);
    }
}
