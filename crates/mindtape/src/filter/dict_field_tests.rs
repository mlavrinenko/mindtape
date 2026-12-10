//! Reading a dictionary item's property through a declared `x-<ns>` field:
//! the scalar compare, the list membership, the list field's join, and both
//! refusals. The corpus side lives in `dicts_e2e.rs`.

#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use super::tests::sample;
use super::{Filter, FilterError, expr_problem, unknown_extra_path};
use crate::config::{Config, parse_config};
use crate::model::Task;

/// The records the fixture dictionary reads: `max` is human and holds
/// `maintainer`, `agent` is a model with no role.
const ACTORS: &str = "[[items]]\n\
    value = \"max\"\n\
    kind = \"human\"\n\
    roles = [\"maintainer\"]\n\
    \n\
    [[items]]\n\
    value = \"agent\"\n\
    kind = \"llm\"\n\
    roles = []\n";

/// A scalar field and a list field, both sourced from `@dicts.actors`.
const CONFIG: &str = "[dicts.actors]\npath = \"actors.toml\"\n\n\
    [tasks.fields.x-assignee]\n\
    type = { type = \"string\", enum = [\"@dicts.actors\"] }\n\n\
    [tasks.fields.x-reviewers]\n\
    type = { type = \"array\", items = { type = \"string\", enum = [\"@dicts.actors\"] } }\n";

/// `source`, with the dictionary `file` of `items` compiled and the field
/// enums expanded against it, the way config load does.
fn expanded(source: &str, file: &str, items: &str) -> Config {
    let dir = crate::test_support::tempdir_with_files(&[(file, items)]);
    let mut config = parse_config(source).unwrap();
    config.dict_cache = crate::config::compile_dicts(&config.dicts, dir.path())
        .unwrap()
        .into();
    let dicts = config.compiled_dicts().clone();
    crate::config::tasks::expand_dict_refs(&mut config.tasks, &dicts).unwrap();
    config
}

/// A config whose dictionary reads `actors.toml`, with the field enums
/// expanded against it.
fn config() -> Config {
    expanded(CONFIG, "actors.toml", ACTORS)
}

/// [`sample`] carrying `assignee` and `reviewers` in its extras.
fn task(assignee: &str, reviewers: &[&str]) -> Task {
    let mut task = sample();
    task.extras
        .insert("x-assignee".to_owned(), HVal::Str(assignee.to_owned()));
    task.extras.insert(
        "x-reviewers".to_owned(),
        HVal::Array(
            reviewers
                .iter()
                .map(|name| HVal::Str((*name).to_owned()))
                .collect(),
        ),
    );
    task
}

fn hit(config: &Config, task: &Task, expr: &str) -> bool {
    Filter::parse(expr).unwrap().matches(task, config).unwrap()
}

/// Assert each `(expression, expected)` reads as expected.
fn cases(config: &Config, task: &Task, pairs: &[(&str, bool)]) {
    for (expr, expected) in pairs {
        assert_eq!(hit(config, task, expr), *expected, "{expr}");
    }
}

#[test]
fn a_property_reads_like_a_field_and_a_list_takes_has() {
    let config = config();
    let task = task("max", &[]);
    cases(
        &config,
        &task,
        &[
            ("x-assignee.kind == \"human\"", true),
            ("x-assignee.kind == \"llm\"", false),
            ("has(x-assignee.kind, \"human\")", true),
            ("has(x-assignee.kind, \"llm\")", false),
            ("has(x-assignee.roles, \"maintainer\")", true),
            ("has(x-assignee.roles, \"reviewer\")", false),
            ("x-assignee.roles == \"maintainer\"", false),
            ("x-assignee.roles != \"maintainer\"", true),
        ],
    );
}

#[test]
fn a_list_field_reads_every_items_property() {
    let config = config();
    let task = task("agent", &["max", "agent"]);
    cases(
        &config,
        &task,
        &[
            ("has(x-reviewers.roles, \"maintainer\")", true),
            ("has(x-reviewers.kind, \"human\")", true),
            ("has(x-reviewers.kind, \"llm\")", true),
            ("has(x-reviewers.roles, \"reviewer\")", false),
            ("x-reviewers.roles == \"maintainer\"", false),
        ],
    );
}

#[test]
fn a_missing_item_or_field_reads_missing() {
    let config = config();
    let outside = task("ghost", &["ghost"]);
    cases(
        &config,
        &outside,
        &[
            ("has(x-assignee.roles, \"maintainer\")", false),
            ("x-assignee.roles != \"maintainer\"", true),
            ("has(x-reviewers.roles)", false),
            ("miss(x-reviewers.roles)", true),
        ],
    );
    let absent = sample();
    cases(
        &config,
        &absent,
        &[
            ("has(x-assignee.roles)", false),
            ("miss(x-assignee.roles)", true),
            ("x-assignee.kind != \"human\"", true),
        ],
    );
}

#[test]
fn an_unknown_property_is_refused_with_the_known_ones() {
    let config = config();
    let problem = unknown_extra_path("x-assignee.nope == \"x\"", &config).unwrap();
    assert!(problem.text.contains("x-assignee.nope"), "{problem}");
    let unknown = problem.unknown.as_ref().unwrap();
    assert_eq!(unknown.nearest, None);
    assert_eq!(unknown.names, ["kind", "roles"]);

    let err = Filter::parse("has(x-assignee.nope)")
        .unwrap()
        .check_declared(&config)
        .unwrap_err();
    assert!(
        matches!(
            err,
            FilterError::UnknownProperty {
                ref property,
                ref known,
                ..
            } if property == "nope" && known == &["kind", "roles"]
        ),
        "{err:?}"
    );
}

#[test]
fn a_dotted_name_without_a_dictionary_hints_at_the_enum() {
    let config = parse_config("[tasks.fields.x-machine]\ntype = \"string\"\n").unwrap();
    let problem = unknown_extra_path("x-machine.kind == \"x\"", &config).unwrap();
    assert!(
        problem
            .hint
            .as_deref()
            .is_some_and(|hint| hint.contains("@dicts.<name>")),
        "{problem:?}"
    );

    let err = Filter::parse("has(x-machine.kind)")
        .unwrap()
        .check_declared(&config)
        .unwrap_err();
    assert!(matches!(err, FilterError::NoDictionary { .. }), "{err:?}");
}

#[test]
fn a_list_of_records_keeps_the_not_a_field_message() {
    let config = parse_config(
        "[tasks.fields.x-points]\n\
         type = { type = \"array\", items = { type = \"object\", additionalProperties = true } }\n",
    )
    .unwrap();
    let problem = unknown_extra_path("x-points.nope == \"x\"", &config).unwrap();
    assert!(
        problem.text.contains("is not a field of `x-points`"),
        "{problem}"
    );
    assert!(
        !problem
            .hint
            .as_deref()
            .unwrap_or_default()
            .contains("@dicts"),
        "{problem:?}"
    );
}

#[test]
fn a_saved_filter_with_an_unknown_property_fails_the_config() {
    let mut config = config();
    config.views.insert(
        "bad".to_owned(),
        crate::config::ViewSpec {
            filter: "x-assignee.nope == \"x\"".to_owned(),
            ..crate::config::ViewSpec::default()
        },
    );
    let problem = config.validate().unwrap_err();
    assert!(problem.text.contains("views.bad.filter"), "{problem}");
    assert!(problem.text.contains("x-assignee.nope"), "{problem}");
    assert_eq!(problem.unknown.as_ref().unwrap().names, ["kind", "roles"]);
}

#[test]
fn the_role_field_is_gone_with_its_replacement_hint() {
    let expr = "role == \"maintainer\"";
    let err = Filter::parse(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err();
    assert_eq!(err.to_string(), "unknown field in filter: role");
    let problem = expr_problem(expr, &sample(), &Config::default()).unwrap();
    assert_eq!(problem.hint.as_deref(), Some(crate::filter::ROLE_HINT));
}

/// A core field the cut removed earns the hint pointing at its replacement. A
/// name that never was core earns none.
#[test]
fn a_removed_core_field_earns_its_replacement_hint() {
    for (field, needle) in [
        ("assignee", "use x-assignee instead"),
        ("difficulty", "use x-difficulty instead"),
        ("priority", "use derived.priority instead"),
    ] {
        let expr = format!("{field} >= 1");
        let problem = expr_problem(&expr, &sample(), &Config::default()).unwrap();
        let hint = problem.hint.as_deref().unwrap_or_default();
        assert!(hint.contains(needle), "{field}: {hint}");
    }
    assert_eq!(crate::filter::removed_field_hint("title"), None);
}

/// A dictionary whose item carries a boolean property, with the field that
/// reads it. Kept apart from [`ACTORS`] so the property list the refusal names
/// stays the one the other tests pin.
const SHIPPED: &str = "[[items]]\n\
    value = \"max\"\n\
    shipped = true\n\
    \n\
    [[items]]\n\
    value = \"agent\"\n\
    shipped = false\n";

/// A config whose dictionary reads [`SHIPPED`].
fn shipped_config() -> Config {
    expanded(
        "[dicts.shipped]\npath = \"shipped.toml\"\n\n\
         [tasks.fields.x-assignee]\n\
         type = { type = \"string\", enum = [\"@dicts.shipped\"] }\n",
        "shipped.toml",
        SHIPPED,
    )
}

/// A boolean property reads as a boolean, so `==` compares values rather than
/// the words `true` and `false`.
#[test]
fn a_boolean_property_reads_as_a_boolean() {
    let config = shipped_config();
    let shipped = task("max", &[]);
    let draft = task("agent", &[]);
    cases(
        &config,
        &shipped,
        &[
            ("x-assignee.shipped == true", true),
            ("x-assignee.shipped == false", false),
            ("x-assignee.shipped == \"yes\"", false),
        ],
    );
    cases(
        &config,
        &draft,
        &[
            ("x-assignee.shipped == false", true),
            ("x-assignee.shipped > false", false),
        ],
    );
}
