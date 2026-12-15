#![allow(clippy::unwrap_used)]

use super::{Requirement, RequirementRule};
use crate::config::{Config, parse_config};
use crate::model::{Status, Task};
use crate::test_support::{bare_task, set_kind};
use crate::validate::validate;

/// A config whose `[tasks.estimate] required` is the given TOML value text
/// (`true`, `false`, `"not terminal"`, …), over a two-state `wip`/`done` legend.
fn estimate_config(required: &str) -> Config {
    parse_config(&format!(
        r#"
[[tasks.status]]
value = "wip"
[[tasks.status]]
value = "done"
terminal = true

[tasks.estimate]
required = {required}

[tasks.fields.x-kind]
type = "string"
"#
    ))
    .unwrap()
}

/// A task in `status` carrying no estimate, the shape every `required` rule
/// receives.
fn task(id: &str, status: &str) -> Task {
    let mut item = bare_task(id);
    item.status = Some(Status {
        name: status.to_owned(),
        date: None,
        note: None,
    });
    item
}

fn estimate_violations(config: &Config, item: Task) -> usize {
    validate(&[item], config)
        .iter()
        .filter(|violation| violation.field == "estimate")
        .count()
}

// --- deserialization ---

#[test]
fn booleans_deserialize_to_the_fixed_requirements() {
    assert_eq!(
        estimate_config("true").tasks.estimate.required,
        Requirement::Always
    );
    assert_eq!(
        estimate_config("false").tasks.estimate.required,
        Requirement::No
    );
}

#[test]
fn quoted_booleans_still_deserialize_to_the_fixed_requirements() {
    assert_eq!(
        estimate_config("\"true\"").tasks.estimate.required,
        Requirement::Always
    );
    assert_eq!(
        estimate_config("\"false\"").tasks.estimate.required,
        Requirement::No
    );
}

#[test]
fn any_other_string_deserializes_as_a_filter_expression() {
    assert_eq!(
        estimate_config("\"not terminal\"").tasks.estimate.required,
        Requirement::Expr("not terminal".to_owned())
    );
}

// --- evaluation: the fixed requirements are unchanged ---

#[test]
fn required_true_flags_every_task() {
    let config = estimate_config("true");
    assert_eq!(estimate_violations(&config, task("a", "wip")), 1);
    assert_eq!(estimate_violations(&config, task("a", "done")), 1);
}

#[test]
fn required_false_flags_nothing() {
    let config = estimate_config("false");
    assert_eq!(estimate_violations(&config, task("a", "wip")), 0);
    assert_eq!(estimate_violations(&config, task("a", "done")), 0);
}

// --- evaluation: `not terminal` is the idiom `"non-terminal"` used to spell ---

#[test]
fn not_terminal_flags_a_non_terminal_task() {
    let config = estimate_config("\"not terminal\"");
    assert_eq!(estimate_violations(&config, task("a", "wip")), 1);
}

#[test]
fn not_terminal_relaxes_a_terminal_task() {
    let config = estimate_config("\"not terminal\"");
    assert_eq!(estimate_violations(&config, task("a", "done")), 0);
}

#[test]
fn a_set_field_is_never_flagged_missing() {
    let config = estimate_config("\"not terminal\"");
    let mut item = task("a", "wip");
    item.estimate.insert("days".to_owned(), 5.0);
    assert_eq!(estimate_violations(&config, item), 0);
}

// --- evaluation: anything else the filter language can say ---

#[test]
fn an_expression_can_require_a_field_for_one_kind_only() {
    let config = estimate_config("\"x-kind == \\\"bug\\\"\"");
    let mut bug = task("a", "wip");
    set_kind(&mut bug, Some("bug"));
    let mut chore = task("b", "wip");
    set_kind(&mut chore, Some("chore"));
    assert_eq!(estimate_violations(&config, bug), 1);
    assert_eq!(estimate_violations(&config, chore), 0);
}

#[test]
fn an_expression_governs_an_enum_field() {
    let config = parse_config(
        r#"
[[tasks.status]]
value = "wip"
[[tasks.status]]
value = "done"
terminal = true

[tasks.fields.x-kind]
type = { type = "string", enum = ["bug", "chore"] }
required = "not terminal"
"#,
    )
    .unwrap();
    assert!(
        validate(&[task("a", "wip")], &config)
            .iter()
            .any(|violation| violation.field == "x-kind")
    );
    assert!(
        !validate(&[task("b", "done")], &config)
            .iter()
            .any(|violation| violation.field == "x-kind")
    );
}

// --- load-time validation ---

#[test]
fn a_malformed_expression_fails_config_validation_naming_the_field() {
    let problems = estimate_config("\"estimate >=\"").validate().unwrap_err();
    assert!(
        problems.contains("tasks.estimate.required"),
        "the field must be named: {problems}"
    );
}

#[test]
fn an_unknown_field_in_an_expression_fails_at_load_not_per_task() {
    let problems = estimate_config("\"bogus == 1\"").validate().unwrap_err();
    assert!(
        problems.contains("tasks.estimate.required") && problems.contains("bogus"),
        "the dry-run must catch an unknown field: {problems}"
    );
}

#[test]
fn the_non_terminal_string_fails_at_load_naming_the_field_not_a_replacement() {
    // `"non-terminal"` carries no special-cased hint any more: it is dry-run
    // as an ordinary filter expression like any other, and whatever that
    // expression fails on is reported under the field's path — same as
    // `an_unknown_field_in_an_expression_fails_at_load_not_per_task` above.
    let problems = estimate_config("\"non-terminal\"").validate().unwrap_err();
    assert!(
        problems.contains("tasks.estimate.required"),
        "the field must still be named: {problems}"
    );
    assert!(
        !problems.contains("not terminal"),
        "there is no replacement to point at any more: {problems}"
    );
}

#[test]
fn the_non_terminal_string_is_reported_under_every_field_path() {
    let config = parse_config(
        r#"
[tasks.fields.x-difficulty]
type = "integer"
required = "non-terminal"

[tasks.estimate]
required = "non-terminal"

[tasks.fields.x-kind]
required = "non-terminal"
"#,
    )
    .unwrap();
    let problems = config.validate().unwrap_err();
    for path in [
        "tasks.fields.x-difficulty.required",
        "tasks.estimate.required",
        "tasks.fields.x-kind.required",
    ] {
        assert!(problems.contains(path), "{path} must be named: {problems}");
    }
}

#[test]
fn a_usable_expression_passes_config_validation() {
    estimate_config("\"not terminal\"").validate().unwrap();
    estimate_config("true").validate().unwrap();
}

// --- the compiled rule ---

#[test]
fn may_apply_is_false_only_for_the_never_requirement() {
    assert!(!Requirement::No.may_apply());
    assert!(Requirement::Always.may_apply());
    assert!(Requirement::Expr("not terminal".to_owned()).may_apply());
}

/// Config load rejects an unparsable expression, so this only covers a config
/// built by hand: the rule constrains nothing rather than flagging every task.
#[test]
fn an_unparsable_expression_compiles_to_never_required() {
    let rule = RequirementRule::compile(&Requirement::Expr("(".to_owned()));
    assert!(matches!(rule, RequirementRule::Fixed(false)));
    assert!(!rule.applies(&task("a", "wip"), &estimate_config("false")));
}

/// An expression that parses but fails to evaluate also reads as not required.
#[test]
fn an_unevaluatable_expression_reads_as_not_required() {
    let rule = RequirementRule::compile(&Requirement::Expr("bogus == 1".to_owned()));
    assert!(matches!(rule, RequirementRule::Expr(_)));
    assert!(!rule.applies(&task("a", "wip"), &estimate_config("false")));
}
