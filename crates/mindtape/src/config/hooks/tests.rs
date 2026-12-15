#![allow(clippy::unwrap_used)]

use super::into::{copy_in_string, scan_expression};
use super::{
    ALWAYS, ActionKind, FlipAction, NEVER, desugar_into, into_targets, matching_flip_hooks,
    validate_flip_hooks,
};
use crate::config::{Config, Legend, parse_config};
use crate::filter::Filter;
use crate::graph::ready::Readiness;
use crate::model::{Status, Task};
use crate::shell::ConfigCommand;
use crate::test_support::bare_task;

/// A task at `status`, for scoping a `when` against the status a flip leaves.
pub(super) fn task_at(id: &str, status: &str) -> Task {
    let mut task = bare_task(id);
    task.status = Some(Status {
        name: status.to_owned(),
        date: Some("2026-07-22".to_owned()),
        note: None,
    });
    task
}

pub(super) fn config_with(hooks: &str) -> Config {
    parse_config(hooks).unwrap()
}

/// The two atoms `into(...)` rewrites to must really be constant, since every
/// hook's scoping rests on them. `id == id` holds for any task because
/// `Task::id` is a plain `String` that is never absent. `id != id` is its
/// complement. If the filter language ever makes `id` optional, this fails
/// first.
#[test]
fn into_atoms_are_constant() {
    let config = Config::default();
    for task in [Task::default(), bare_task("x"), task_at("y", "wip")] {
        assert!(
            Filter::parse(ALWAYS)
                .unwrap()
                .matches(&task, &config)
                .unwrap(),
            "ALWAYS must match every task"
        );
        assert!(
            !Filter::parse(NEVER)
                .unwrap()
                .matches(&task, &config)
                .unwrap(),
            "NEVER must match no task"
        );
    }
}

/// A rewrite that reports more bytes than it consumed ends the scan rather
/// than reading past the expression.
#[test]
fn a_rewrite_that_overshoots_ends_the_scan() {
    let mut out = String::new();
    scan_expression(r#"into("done")"#, &mut out, &mut |rest, out| {
        out.push('!');
        Some(rest.len().saturating_add(1))
    });
    assert_eq!(out, "!");
}

#[test]
fn desugar_into_rewrites_on_target_match() {
    assert_eq!(
        desugar_into(r#"into("done")"#, "done", &Legend::default()),
        ALWAYS
    );
    assert_eq!(
        desugar_into(r#"into("done")"#, "wip", &Legend::default()),
        NEVER
    );
}

#[test]
fn desugar_into_accepts_whitespace_in_the_call() {
    assert_eq!(
        desugar_into(r#"into ( "done" )"#, "done", &Legend::default()),
        ALWAYS
    );
}

#[test]
fn desugar_into_keeps_the_rest_of_the_expression() {
    let out = desugar_into(
        r#"into("done") and "api" in tags"#,
        "done",
        &Legend::default(),
    );
    assert_eq!(out, format!("{ALWAYS} and \"api\" in tags"));
}

/// An `into(` inside a string literal is data, not a call.
#[test]
fn desugar_into_skips_string_literals() {
    let expr = r#"title.contains("into(\"done\")")"#;
    assert_eq!(desugar_into(expr, "done", &Legend::default()), expr);
    assert!(into_targets(expr).is_empty());
}

/// A backslash inside a literal consumes the character after it. The escaped
/// quote does not close the string, and a following `into(...)` stays data.
#[test]
fn copy_in_string_consumes_the_escaped_character() {
    let mut out = String::new();
    let mut in_string = true;
    let consumed = copy_in_string("\\\"rest", '\\', &mut out, &mut in_string);
    assert_eq!(consumed, 2, "backslash and its escaped quote are one unit");
    assert_eq!(out, "\\\"");
    assert!(in_string, "an escaped quote must not close the literal");
}

/// An unescaped `"` clears `in_string`. The scanner then resumes looking for
/// `into(...)` calls after the literal.
#[test]
fn copy_in_string_closes_on_the_unescaped_quote() {
    let mut out = String::new();
    let mut in_string = true;
    let consumed = copy_in_string("\"rest", '"', &mut out, &mut in_string);
    assert_eq!(consumed, 1);
    assert_eq!(out, "\"");
    assert!(!in_string, "an unescaped quote must close the literal");
}

/// The scanner matches `into` as a whole identifier only.
#[test]
fn desugar_into_leaves_longer_identifiers_alone() {
    for expr in [r#"zinto("done")"#, r#"into_view("done")"#] {
        assert_eq!(desugar_into(expr, "done", &Legend::default()), expr);
    }
}

/// A malformed call passes through. The filter parser then reports it by name
/// rather than the hook silently never firing.
#[test]
fn desugar_into_passes_malformed_calls_through() {
    let expr = "into(done)";
    assert_eq!(desugar_into(expr, "done", &Legend::default()), expr);
    assert!(
        Filter::parse(expr)
            .unwrap()
            .matches(&Task::default(), &Config::default())
            .is_err()
    );
}

#[test]
fn into_targets_collects_every_name_in_order() {
    let expr = r#"into("done") || into("cancelled")"#;
    assert_eq!(into_targets(expr), vec!["done", "cancelled"]);
}

// action kinds

fn action(toml: &str) -> FlipAction {
    toml::from_str(toml).unwrap()
}

#[test]
fn action_kinds_resolve() {
    assert_eq!(
        action(r#"show = "hi""#).kind().unwrap(),
        ActionKind::Show("hi")
    );
    assert_eq!(
        action(
            r#"list = "@wip"
title = "In flight""#
        )
        .kind()
        .unwrap(),
        ActionKind::List {
            filter: "@wip",
            title: Some("In flight"),
        }
    );
    assert_eq!(
        action(
            r#"run = "just check"
gate = true"#
        )
        .kind()
        .unwrap(),
        ActionKind::Run {
            command: Some(&ConfigCommand::Line("just check".to_owned())),
            gate: true,
            message: None,
        }
    );
}

/// `run` is optional on a gating action: `gate = true` with no `run` still
/// resolves to `Run`, just with no command to execute. The flip refuses
/// unconditionally whenever the hook's `when` matches.
#[test]
fn a_gate_with_no_run_resolves_as_a_runless_gate() {
    assert_eq!(
        action(
            r#"gate = true
message = "re-read the scope""#
        )
        .kind()
        .unwrap(),
        ActionKind::Run {
            command: None,
            gate: true,
            message: Some("re-read the scope"),
        }
    );
}

/// `message` is optional too, same as a `run` gate. The runner falls back to
/// its default advice.
#[test]
fn a_runless_gate_needs_no_message() {
    assert_eq!(
        action("gate = true").kind().unwrap(),
        ActionKind::Run {
            command: None,
            gate: true,
            message: None,
        }
    );
}

#[test]
fn action_without_a_kind_is_rejected() {
    let err = action(r#"title = "x""#).kind().unwrap_err();
    assert!(err.contains("declares no kind"), "{err}");
}

/// `gate = false` alone (the default) is the same "nothing to do" shape as no
/// fields at all: no command to run, and no unconditional refusal either.
#[test]
fn a_bare_gate_false_action_is_rejected() {
    let err = action("gate = false").kind().unwrap_err();
    assert!(err.contains("declares no kind"), "{err}");
}

#[test]
fn action_with_two_kinds_is_rejected() {
    let err = action(
        r#"show = "a"
run = "b""#,
    )
    .kind()
    .unwrap_err();
    assert!(err.contains("more than one"), "{err}");
}

#[test]
fn modifiers_belonging_to_another_kind_are_rejected() {
    for toml in [
        "show = \"a\"\ngate = true",
        "show = \"a\"\ntitle = \"t\"",
        "show = \"a\"\nmessage = \"m\"",
        "list = \"@wip\"\ngate = true",
        "run = \"true\"\ntitle = \"t\"",
        "gate = true\ntitle = \"t\"",
    ] {
        let err = action(toml).kind().unwrap_err();
        assert!(err.contains("applies only to"), "{toml}: {err}");
    }
}

// selection

const TWO_HOOKS: &str = r#"
[[on.flip]]
when = 'into("done")'
before = [{ run = "true", gate = true }]

[[on.flip]]
when = 'into("wip") and status.name == "accepted"'
before = [{ show = "starting" }]
"#;

#[test]
fn hooks_fire_only_on_the_matching_transition() {
    let config = config_with(TWO_HOOKS);
    let task = task_at("t", "accepted");
    let ready = Readiness::empty();

    let into_done = matching_flip_hooks(&config, &task, "done", &ready).unwrap();
    assert_eq!(into_done.len(), 1);
    assert_eq!(into_done.first().unwrap().1.when, r#"into("done")"#);

    let into_wip = matching_flip_hooks(&config, &task, "wip", &ready).unwrap();
    assert_eq!(into_wip.len(), 1);
    assert!(into_wip.first().unwrap().1.when.contains("accepted"));

    let into_cancelled = matching_flip_hooks(&config, &task, "cancelled", &ready).unwrap();
    assert!(into_cancelled.is_empty());
}

/// The task half of `when` reads the status a flip leaves, not the one arriving.
#[test]
fn when_reads_the_status_being_left() {
    let config = config_with(TWO_HOOKS);
    let ready = Readiness::empty();
    let wrong_source = task_at("t", "proposed");
    assert!(
        matching_flip_hooks(&config, &wrong_source, "wip", &ready)
            .unwrap()
            .is_empty()
    );
}

/// `actions` has no alias: a config that keeps it fails to load and names the
/// key it should use.
#[test]
fn the_old_actions_key_is_an_unknown_field() {
    for section in ["on.flip", "on.rm", "on.add"] {
        let err = parse_config(&format!(
            "[[{section}]]\nwhen = ''\nactions = [{{ show = \"x\" }}]\n"
        ))
        .unwrap_err();
        let text = err.to_string();
        assert!(text.contains("unknown field `actions`"), "{text}");
        assert!(text.contains("`before`"), "{text}");
    }
}

#[test]
fn empty_when_fires_on_every_flip() {
    let config = config_with("[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\n");
    let fired = matching_flip_hooks(&config, &task_at("t", "wip"), "done", &Readiness::empty());
    assert_eq!(fired.unwrap().len(), 1);
}

#[test]
fn an_unevaluable_when_names_its_index() {
    let mut config = config_with("[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\n");
    config
        .on
        .flip
        .first_mut()
        .unwrap()
        .when
        .push_str("no_such_field == 1");
    let err = matching_flip_hooks(&config, &task_at("t", "wip"), "done", &Readiness::empty())
        .unwrap_err();
    assert_eq!(err.index, 0);
    assert!(err.to_string().contains("on.flip[0].when"), "{err}");
}

#[test]
fn no_hooks_means_nothing_fires() {
    let config = Config::default();
    let fired = matching_flip_hooks(&config, &task_at("t", "wip"), "done", &Readiness::empty());
    assert!(fired.unwrap().is_empty());
}

// load-time validation

/// Every problem `validate_flip_hooks` reports, each from a config that is
/// otherwise well-formed.
#[test]
fn validation_reports_each_problem() {
    let cases = [
        (
            "[[on.flip]]\nwhen = 'into(\"shipped\")'\nbefore = [{ show = \"x\" }]\n",
            "unknown status: 'shipped'",
        ),
        (
            "[[on.flip]]\nwhen = 'no_such_field == 1'\nbefore = [{ show = \"x\" }]\n",
            "on.flip[0].when",
        ),
        ("[[on.flip]]\nwhen = ''\nbefore = []\n", "no actions"),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ list = \"@ghost\" }]\n",
            "on.flip[0].before[0].list",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ title = \"x\" }]\n",
            "on.flip[0].before[0]",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ gate = true }]\n",
            "on.flip[0].after[0].gate",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ title = \"x\" }]\n",
            "on.flip[0].after[0]",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ list = \"@ghost\" }]\n",
            "on.flip[0].after[0].list",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ dir = \".archive\" }]\n",
            "on.flip[0].before[0].dir",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ dir = \"/tmp\" }]\n",
            "on.flip[0].after[0].dir",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ dir = \"{template}\" }]\n",
            "unknown dir macro: {template}",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ dir = \"a\", run = \"true\" }]\n",
            "more than one",
        ),
        (
            "[[on.flip]]\nwhen = ''\nbefore = [{ show = \"x\" }]\nafter = [{ dir = \"a\", gate = true }]\n",
            "applies only to run",
        ),
    ];
    for (toml, expected) in cases {
        // parse_config, not a bare deserialize: the shipped legend has to be in
        // place for the `into(...)` name check to have anything to check against.
        let problems = validate_flip_hooks(&config_with(toml))
            .iter()
            .map(|problem| problem.text.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        assert!(problems.contains(expected), "{toml} -> {problems}");
    }
}

/// A valid hook against the default legend passes both the module check and the
/// whole-config check `mt check` runs.
#[test]
fn a_valid_hook_passes_validation() {
    let config = config_with(
        "[views.wip]\nfilter = 'status == \"wip\"'\n\
         [[on.flip]]\nwhen = 'into(\"done\") and not (\"chore\" in tags)'\n\
         before = [{ list = \"@wip\", title = \"T\" }, { run = \"true\", gate = true }]\n",
    );
    assert!(validate_flip_hooks(&config).is_empty());
    assert!(config.validate().is_ok());
}

/// A run-less gate (`gate = true` and `message`, no `run`) is a valid hook.
/// The task's Scope shows that config as the motivating example.
#[test]
fn a_runless_gate_passes_validation() {
    let config = config_with(
        "[[on.flip]]\nwhen = 'into(\"wip\") and stale(30)'\n\
         before = [{ gate = true, message = \"re-read the scope\" }]\n",
    );
    assert!(validate_flip_hooks(&config).is_empty());
    assert!(config.validate().is_ok());
}

/// An after-the-write action takes the same kinds as a pre-write one, minus
/// `gate`: the write it would refuse has already landed.
#[test]
fn an_after_action_passes_validation() {
    let config = config_with(
        "[[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ run = \"true\", gate = true }]\n\
         after = [{ run = \"refresh\", message = \"refresh it\" }, { show = \"done\" }]\n",
    );
    assert!(validate_flip_hooks(&config).is_empty());
    assert!(config.validate().is_ok());
}

/// The selection reports a hook's position, which is what the batch remembers
/// to run that hook's `after` actions once, and the hook carries them.
#[test]
fn after_actions_are_selected_with_their_hook() {
    let config = config_with(
        "[[on.flip]]\nwhen = 'into(\"wip\")'\nbefore = [{ show = \"x\" }]\n\
         [[on.flip]]\nwhen = 'into(\"done\")'\nbefore = [{ show = \"y\" }]\n\
         after = [{ run = \"refresh\" }]\n",
    );
    let fired =
        matching_flip_hooks(&config, &task_at("t", "wip"), "done", &Readiness::empty()).unwrap();
    assert_eq!(fired.len(), 1);
    let (index, hook) = fired.first().unwrap();
    assert_eq!(*index, 1);
    assert_eq!(
        hook.after.first().unwrap().run,
        Some(ConfigCommand::Line("refresh".to_owned()))
    );
}

/// An empty legend unconstrains `into(...)` rather than rejecting every name.
#[test]
fn an_empty_legend_accepts_any_into_name() {
    let config = config_with(
        "[tasks]\nstatus = []\n[[on.flip]]\nwhen = 'into(\"whatever\")'\n\
         before = [{ show = \"x\" }]\n",
    );
    assert!(validate_flip_hooks(&config).is_empty());
}

/// A malformed hook is a load error, so no command ever reaches the run path.
#[test]
fn a_malformed_hook_fails_config_validation() {
    let config = config_with("[[on.flip]]\nwhen = 'into(\"nope\")'\nbefore = [{ show = \"x\" }]\n");
    assert!(config.validate().is_err());
}
