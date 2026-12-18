#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::{TargetValidator, Validators, accepts, validate_link_kinds};
use crate::config::{Config, parse_config};
use crate::graph::ready::Readiness;
use crate::link::{LinkKind, LinkRole, LinksConfig, default_kinds};
use crate::model::Task;
use crate::test_support::bare_task;

/// A custom kind with `validate` set and everything else at its default.
fn kind(name: &str, validate: TargetValidator) -> LinkKind {
    LinkKind {
        name: name.to_owned(),
        validate,
        ..LinkKind::default()
    }
}

/// A links config holding one custom kind.
fn one(kind_spec: LinkKind) -> LinksConfig {
    LinksConfig {
        kinds: vec![kind_spec],
    }
}

/// Parse `toml` and assert its links config validates clean.
fn parsed_valid(toml: &str) -> Config {
    let config = parse_config(toml).unwrap();
    assert!(config.validate().is_ok(), "{toml}");
    config
}

/// The kind names in `config`, in order.
fn kind_names(config: &Config) -> Vec<&str> {
    config
        .tasks
        .links
        .kinds
        .iter()
        .map(|kind| kind.name.as_str())
        .collect()
}

/// The single links-config problem `toml` produces.
fn one_problem(toml: &str) -> String {
    let problems = validate_link_kinds(&parse_config(toml).unwrap());
    assert_eq!(problems.len(), 1, "{problems:?}");
    problems.first().unwrap().clone()
}

/// Assert `problem` contains every `needle`.
fn assert_contains_all(problem: &str, needles: &[&str]) {
    for needle in needles {
        assert!(problem.contains(needle), "missing {needle}: {problem}");
    }
}

/// Whether `validator` accepts `value`, with no sibling pattern. Every bundled
/// validator except `regex` goes through this.
fn takes(validator: TargetValidator, value: &str) -> bool {
    accepts(validator, value, None)
}

/// Assert the accept/reject pair of one validator through the live config path
/// (`Validators::problem`), not just the raw dispatch.
fn assert_pair(validator: TargetValidator, good: &str, bad: &str) {
    let config = one(kind("artifact", validator));
    let validators = Validators::build(&config);
    assert_eq!(
        validators.problem("artifact", good),
        None,
        "`{}` should accept `{good}`",
        validator.name()
    );
    let problem = validators
        .problem("artifact", bad)
        .unwrap_or_else(|| panic!("`{}` should reject `{bad}`", validator.name()));
    assert!(problem.contains("artifact"), "names the kind: {problem}");
    assert!(
        problem.contains(validator.name()),
        "names the validator: {problem}"
    );
    assert!(problem.contains(bad), "names the value: {problem}");
}

#[test]
fn url_validator_accepts_and_rejects() {
    assert_pair(
        TargetValidator::Url,
        "https://example.com/pr/7?x=1#h",
        "nope",
    );
    assert!(takes(TargetValidator::Url, "mailto:dev@example.com"));
    // No scheme, a space, and a non-alphabetic scheme start: all rejected.
    assert!(!takes(TargetValidator::Url, "example.com/pr/7"));
    assert!(!takes(TargetValidator::Url, "https://exa mple.com"));
    assert!(!takes(TargetValidator::Url, "1http://example.com"));
    assert!(!takes(TargetValidator::Url, "https:"));
}

#[test]
fn git_sha_validator_accepts_and_rejects() {
    assert_pair(TargetValidator::GitSha, "0123abc", "0123ab");
    // Abbreviated SHA-1 (7) through full SHA-256 (64) inclusive.
    assert!(takes(TargetValidator::GitSha, &"a".repeat(40)));
    assert!(takes(TargetValidator::GitSha, &"a".repeat(64)));
    assert!(!takes(TargetValidator::GitSha, &"a".repeat(65)));
    assert!(!takes(TargetValidator::GitSha, "0123abg"));
}

#[test]
fn uuid_validator_accepts_and_rejects() {
    assert_pair(
        TargetValidator::Uuid,
        "8f14e45f-ea6d-4b1e-9f6e-2c9f8f2a1b3c",
        "8f14e45f-not-a-uuid",
    );
}

#[test]
fn any_validator_accepts_anything_but_emptiness() {
    assert_pair(TargetValidator::Any, "RFC-1149 // whatever", "");
}

#[test]
fn regex_validator_uses_the_sibling_pattern() {
    let config = one(LinkKind {
        regex: Some("^JIRA-[0-9]+$".to_owned()),
        ..kind("ticket", TargetValidator::Regex)
    });
    let validators = Validators::build(&config);
    assert_eq!(validators.problem("ticket", "JIRA-42"), None);
    let problem = validators.problem("ticket", "JIRA-x").unwrap();
    assert!(problem.contains("regex"), "names the validator: {problem}");
    assert_eq!(
        problem,
        "'ticket' edge target 'JIRA-x' is not a valid 'regex'"
    );
}

/// `validate = "regex"` with no sibling `regex` key is a config error, not a
/// silently permissive kind: the loader catches it before it reads any task.
#[test]
fn regex_without_pattern_is_a_config_error() {
    let err = parse_config("[[tasks.links.kinds]]\nname = \"ticket\"\nvalidate = \"regex\"\n")
        .expect("parses")
        .validate()
        .expect_err("regex without a pattern must fail validation");
    assert!(err.contains("tasks.links.kinds.ticket"), "{err}");
    assert!(err.contains("regex"), "{err}");
}

#[test]
fn uncompilable_regex_is_a_config_error() {
    let config = Config {
        tasks: crate::config::TasksConfig {
            links: one(LinkKind {
                regex: Some("(unclosed".to_owned()),
                ..kind("ticket", TargetValidator::Regex)
            }),
            ..crate::config::TasksConfig::default()
        },
        ..Config::default()
    };
    let problems = validate_link_kinds(&config);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems.first().unwrap().contains("invalid pattern"));
}

/// A `regex` key on any other validator is dead config, flagged rather than
/// silently ignored.
#[test]
fn regex_key_on_another_validator_is_a_config_error() {
    let config = Config {
        tasks: crate::config::TasksConfig {
            links: one(LinkKind {
                regex: Some("^x$".to_owned()),
                ..kind("commit", TargetValidator::GitSha)
            }),
            ..crate::config::TasksConfig::default()
        },
        ..Config::default()
    };
    let problems = validate_link_kinds(&config);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems.first().unwrap().contains("git-sha"));
}

#[test]
fn well_formed_kinds_have_no_config_problems() {
    let config = parsed_valid(
        "[[tasks.links.kinds]]\nname = \"commit\"\nvalidate = \"git-sha\"\n\
         [[tasks.links.kinds]]\nname = \"ticket\"\nvalidate = \"regex\"\nregex = \"^T-[0-9]+$\"\n",
    );
    assert!(validate_link_kinds(&config).is_empty());
}

/// A `local-task-path` kind carries no shape check of its own. Resolution
/// against the loaded task set is its check, so `Validators` never holds it.
#[test]
fn local_task_path_kinds_are_not_shape_checked() {
    let config = one(kind("child-of", TargetValidator::LocalTaskPath));
    let validators = Validators::build(&config);
    assert_eq!(validators.problem("child-of", "anything at all"), None);
    assert_eq!(validators.problem("depends-on", "b.typ"), None);
    assert!(takes(TargetValidator::LocalTaskPath, "b.typ"));
}

/// A pattern that failed to compile rejects every target rather than waving
/// them through. The failure stays loud even when config validation never runs.
#[test]
fn broken_pattern_rejects_every_target() {
    let config = one(LinkKind {
        regex: Some("(unclosed".to_owned()),
        ..kind("ticket", TargetValidator::Regex)
    });
    let validators = Validators::build(&config);
    assert!(validators.problem("ticket", "anything").is_some());
}

/// `mt ls` never follows a non-task target: a kind pointing outside the backlog
/// cannot block, so the linking task still reads ready.
#[test]
fn readiness_never_follows_an_external_target() {
    let config = parse_config(
        "[[tasks.links.kinds]]\nname = \"discharged-by\"\nvalidate = \"url\"\nblocking = true\n",
    )
    .unwrap();
    let mut task: Task = bare_task("a");
    task.links = vec![crate::link::Link {
        task: "https://example.com/pr/7".to_owned(),
        kind: "discharged-by".to_owned(),
        note: None,
    }];
    let readiness = Readiness::compute(std::slice::from_ref(&task), &config);
    assert!(readiness.is_ready(&task), "external edge must not block");
}

#[test]
fn the_default_kinds_validate_with_their_roles() {
    let config = Config::default();
    assert!(validate_link_kinds(&config).is_empty());
    assert!(config.validate().is_ok());
    let roles: Vec<(LinkRole, &str)> = config
        .tasks
        .links
        .kinds
        .iter()
        .filter_map(|kind| kind.role.map(|role| (role, kind.name.as_str())))
        .collect();
    assert_eq!(
        roles,
        [
            (LinkRole::Hierarchy, "parent"),
            (LinkRole::Recurrence, "recurred-from"),
        ]
    );
}

#[test]
fn omitted_kinds_keep_the_default_pack() {
    let config = parse_config("[[tasks.status]]\nvalue = \"wip\"\n").unwrap();
    assert_eq!(config.tasks.links.kinds, default_kinds());
}

#[test]
fn an_empty_kinds_list_is_valid_and_leaves_none() {
    let config = parsed_valid("[tasks.links]\nkinds = []\n");
    assert!(config.tasks.links.kinds.is_empty());
}

#[test]
fn a_declared_kinds_list_replaces_the_defaults() {
    let config = parsed_valid("[[tasks.links.kinds]]\nname = \"epic\"\nrole = \"hierarchy\"\n");
    assert_eq!(config.tasks.links.kinds.len(), 1);
    assert_eq!(config.tasks.links.kinds[0].name, "epic");
    assert_eq!(config.tasks.links.kinds[0].role, Some(LinkRole::Hierarchy));
}

#[test]
fn renaming_both_roles_validates() {
    let config = parsed_valid(
        "[[tasks.links.kinds]]\nname = \"epic\"\nrole = \"hierarchy\"\n\
         [[tasks.links.kinds]]\nname = \"follows\"\nrole = \"recurrence\"\n",
    );
    assert_eq!(kind_names(&config), ["epic", "follows"]);
}

#[test]
fn a_same_named_kind_overrides_the_default_rules() {
    let config = parsed_valid(
        "[[tasks.links.kinds]]\nname = \"parent\"\nmax = 2\nblocking = true\n\
         [[tasks.links.kinds]]\nname = \"related\"\nnote = \"forbidden\"\n",
    );
    let parent = &config.tasks.links.kinds[0];
    assert_eq!(parent.max, Some(2));
    assert!(parent.blocking);
    assert_eq!(parent.role, None);
    assert_eq!(
        config.tasks.links.kinds[1].note,
        crate::link::NoteRule::Forbidden
    );
}

#[test]
fn duplicate_kind_names_are_a_config_error() {
    let problem = one_problem(
        "[[tasks.links.kinds]]\nname = \"same\"\n\
         [[tasks.links.kinds]]\nname = \"same\"\n",
    );
    assert_contains_all(
        &problem,
        &["tasks.links.kinds.same", "duplicate kind name 'same'"],
    );
}

#[test]
fn duplicate_roles_are_a_config_error() {
    let problem = one_problem(
        "[[tasks.links.kinds]]\nname = \"one\"\nrole = \"hierarchy\"\n\
         [[tasks.links.kinds]]\nname = \"two\"\nrole = \"hierarchy\"\n",
    );
    assert_contains_all(
        &problem,
        &[
            "tasks.links.kinds.two",
            "role 'hierarchy' is already held by 'one'",
        ],
    );
}

#[test]
fn a_role_on_an_external_validator_is_a_config_error() {
    let problem = one_problem(
        "[[tasks.links.kinds]]\nname = \"epic\"\nvalidate = \"url\"\nrole = \"recurrence\"\n",
    );
    assert_contains_all(
        &problem,
        &[
            "tasks.links.kinds.epic",
            "role 'recurrence'",
            "local-task-path",
        ],
    );
}

#[test]
fn validator_names_round_trip_their_config_spelling() {
    // jscpd:ignore-start
    // A `(variant, spelling)` table, the same shape as any other such table.
    for (validator, spelling) in [
        (TargetValidator::LocalTaskPath, "local-task-path"),
        (TargetValidator::Url, "url"),
        (TargetValidator::GitSha, "git-sha"),
        (TargetValidator::Uuid, "uuid"),
        (TargetValidator::Regex, "regex"),
        (TargetValidator::Any, "any"),
        // jscpd:ignore-end
    ] {
        assert_eq!(validator.name(), spelling);
        let toml = format!("[[tasks.links.kinds]]\nname = \"k\"\nvalidate = \"{spelling}\"\n");
        let config = parse_config(&toml).unwrap();
        assert_eq!(
            config.tasks.links.kinds.first().unwrap().validate,
            validator
        );
    }
}

/// Load a real project config through `layers`' embedded-pack registry.
fn load_extending(own: &str) -> Config {
    let (_tmp, home, project) = crate::test_support::home_and_project();
    std::fs::write(project.join(".mindtape").join("config.toml"), own).unwrap();
    crate::config::layers::load_config_layered_from(&project, Some(&home), None)
        .unwrap()
        .0
}

#[test]
fn extending_the_links_pack_loads_the_default_kinds() {
    let config = load_extending("extends = [\"mindtape:links\"]\n");
    assert_eq!(config.tasks.links.kinds, default_kinds());
}

#[test]
fn project_kinds_replace_the_extended_links_pack() {
    let config = load_extending(
        "extends = [\"mindtape:links\"]\n\n\
         [[tasks.links.kinds]]\nname = \"epic\"\nrole = \"hierarchy\"\n",
    );
    let kinds = &config.tasks.links.kinds;
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0].name, "epic");
    assert_eq!(kinds[0].role, Some(LinkRole::Hierarchy));
}

#[test]
fn empty_project_kinds_clear_the_extended_links_pack() {
    let config = load_extending("extends = [\"mindtape:links\"]\n\n[tasks.links]\nkinds = []\n");
    assert!(config.tasks.links.kinds.is_empty());
}
