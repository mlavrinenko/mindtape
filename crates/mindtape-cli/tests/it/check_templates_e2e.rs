//! `mt check` files every template `mt add` accepts with each slot's
//! `example`, else its `default`, and reports every breach of the result at
//! the template's file and line. A slot with neither leaves the field empty.
//! The check then reports a template error with the slot name.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;
use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;

/// The two template paths every expected message in this file names.
const TEMPLATES: &[&str] = &[
    ".mindtape/templates/bug.typ",
    ".mindtape/templates/task.typ",
];

const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"fix\"] }\n\
     [tasks.fields.x-due]\ntype = \"date\"\n";

/// A project whose one template is `bug.typ`, also written as `task.typ` so
/// the built-in fallback is out of the listing.
fn scaffold(template: &str) -> tempfile::TempDir {
    scaffold_with(CONFIG, template)
}

fn scaffold_with(config: &str, template: &str) -> tempfile::TempDir {
    let dir = tempdir();
    let templates = dir.path().join(".mindtape/templates");
    std::fs::create_dir_all(&templates).unwrap();
    write_file(dir.path(), ".mindtape/config.toml", config);
    write_file(&templates, "bug.typ", template);
    write_file(&templates, "task.typ", template);
    support::install_lib(dir.path());
    dir
}

fn check(dir: &std::path::Path) -> (bool, String) {
    support::run_text(dir, &["check"])
}

fn template(kind: &str) -> String {
    format!(
        "#import \"@local/mindtape:0.6.0\": *\n#show: task.with(\n  \
         title: slot(\"title\", example: \"Fix the crash on save\"),\n  x-kind: {kind},\n)\n"
    )
}

/// The template's `x-kind` is `slot` source, and a check fails naming `wanted`.
fn assert_kind_slot_fails(slot: &str, wanted: &str) {
    assert_kind_slot_fails_with(CONFIG, slot, wanted);
}

/// The same, in a project whose config is `config`.
fn assert_kind_slot_fails_with(config: &str, slot: &str, wanted: &str) {
    let dir = scaffold_with(config, &template(slot));
    support::assert_check_fails(dir.path(), wanted);
}

#[test]
fn a_stale_literal_fails_naming_the_template_line() {
    assert_kind_slot_fails(
        "\"bug\"",
        &support::shown(
            "error: .mindtape/templates/bug.typ:4: x-kind: `bug` is not an allowed value",
            TEMPLATES,
        ),
    );
}

#[test]
fn a_stale_example_fails() {
    assert_kind_slot_fails(
        "slot(\"kind\", example: \"bug\")",
        &support::shown(
            ".mindtape/templates/bug.typ:4: x-kind: `bug` is not an allowed value",
            TEMPLATES,
        ),
    );
}

#[test]
fn a_stale_default_fails() {
    assert_kind_slot_fails(
        "slot(\"kind\", default: \"bug\")",
        &support::shown(
            ".mindtape/templates/bug.typ:4: x-kind: `bug` is not an allowed value",
            TEMPLATES,
        ),
    );
}

/// Under `[templates] check-defaults`, the check files both values. The
/// example's `bug` then fails even with a good default beside it, and the
/// default's `bug` fails even with a good example.
#[test]
fn both_the_example_and_the_default_are_filed() {
    let config = format!("{CONFIG}[templates]\ncheck-defaults = true\n");
    for slot in [
        "slot(\"kind\", default: \"fix\", example: \"bug\")",
        "slot(\"kind\", default: \"bug\", example: \"fix\")",
    ] {
        assert_kind_slot_fails_with(&config, slot, "`bug` is not an allowed value");
    }
}

/// A template's defaults are a task `mt add` files, so a default a rule
/// refuses fails under `[templates] check-defaults` even when the example
/// beside it passes. Off by default, the same template passes, because a
/// template may leave a goal neutral for `mt add` to refuse.
#[test]
fn defaults_are_filed_only_under_check_defaults() {
    let body = "#import \"@local/mindtape:0.6.0\": *\n#show: task.with(\n  \
         title: slot(\"title\", example: \"Fix the crash on save\"),\n  x-kind: \"fix\",\n  \
         x-machine: slot(\"x-machine\", kind: \"list\", default: (\"beta\",), \
         example: (\"alpha\",)),\n)\n";
    let machine = "[tasks.fields.x-machine]\ntype = { type = \"array\", items = { type = \"string\", enum = [\"alpha\", \"beta\"] } }\n[[tasks.rules]]\nname = \"names-alpha\"\n\
         assert = 'x-machine != none and \"alpha\" in x-machine'\nseverity = \"error\"\n";
    let off = scaffold_with(&format!("{CONFIG}{machine}"), body);
    support::check_ok(off.path());
    let on = scaffold_with(
        &format!("{CONFIG}[templates]\ncheck-defaults = true\n{machine}"),
        body,
    );
    support::assert_check_fails(
        on.path(),
        &support::shown(
            ".mindtape/templates/bug.typ:2: rules.names-alpha",
            TEMPLATES,
        ),
    );
}

#[test]
fn a_slot_with_neither_example_nor_default_names_the_slot() {
    let dir = scaffold(&template("slot(\"kind\")"));
    support::assert_check_fails(
        dir.path(),
        &support::shown(
            ".mindtape/templates/bug.typ:4: template: slot `kind` has no example",
            TEMPLATES,
        ),
    );
}

/// A `text` slot's example that shows a code span files as backslashes once
/// `mt add` escapes it. The check then reports the slot at its line.
#[test]
fn a_text_slot_example_with_markup_names_the_slot() {
    let body = "\n#slot(\"why\", kind: \"text\", example: \"the `retire` verb\")\n";
    let dir = scaffold(&format!("{}{body}", template("\"fix\"")));
    support::assert_check_fails(
        dir.path(),
        &support::shown(
            ".mindtape/templates/bug.typ:7: template: slot `why` is `text`, so `mt add` files the code span",
            TEMPLATES,
        ),
    );
}

/// A slot `mt add` adds for a config-required field the template omits takes
/// its example from config, and that example passes the config's own checks.
#[test]
fn a_slot_added_for_a_required_field_fills_from_config() {
    let config = format!(
        "{CONFIG}[tasks.fields.x-difficulty]\ntype = \"integer\"\nrequired = true\nexamples = [5]\n\
         [tasks.estimate]\nunits = [\"src-files\"]\nrequired = true\nexample = {{ src-files = 2 }}\n\
         [tasks.fields.x-assignee]\ntype = {{ type = \"string\", enum = [\"max\", \"agent\"] }}\nrequired = \"not terminal\"\nexamples = [\"max\"]\n\
         [tasks.fields.x-team]\nrequired = true\nexamples = [\"core\"]\n"
    );
    let dir = scaffold_with(&config, &template("\"fix\""));
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A field whose shape a rule holds: only a configured example fills it.
fn ticket(example: &str) -> String {
    format!(
        "{CONFIG}[tasks.fields.x-ticket]\nrequired = true\n{example}\
         [[tasks.rules]]\nname = \"ticket-shape\"\n\
         assert = 'x-ticket != none and x-ticket.contains(regex(\"^[A-Z]+-[0-9]+$\"))'\nseverity = \"error\"\n"
    )
}

#[test]
fn a_configured_example_fills_a_spliced_slot() {
    let config = ticket("examples = [\"ABC-1\"]\n");
    let dir = scaffold_with(&config, &template("\"fix\""));
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

#[test]
fn a_spliced_slot_without_an_example_names_its_config_path() {
    let config = ticket("");
    let dir = scaffold_with(&config, &template("\"fix\""));
    support::assert_check_fails(
        dir.path(),
        "slot `x-ticket` has no example; set `examples` in [tasks.fields.x-ticket]",
    );
}

#[test]
fn a_healthy_template_passes() {
    let dir = scaffold(&template("slot(\"kind\", example: \"fix\")"));
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A project whose root is `.` reaches the template dir as a subtree. The
/// template is not listed as a task, and checking the backlog passes once its
/// own slots are valid.
#[test]
fn a_root_dot_project_lists_only_the_real_task_and_passes() {
    let config = "[tasks]\nroots = [\".\"]\n[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"fix\"] }\n";
    let dir = scaffold_with(config, &template("slot(\"kind\", example: \"fix\")"));
    add_task(dir.path(), "dev/real-task", "Real task");

    let listing = support::stdout(dir.path(), &["ls", "", "--format", "path"]);
    assert_eq!(
        listing.lines().collect::<Vec<_>>(),
        [support::native("tasks/dev/real-task.typ")]
    );

    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
    assert!(text.contains("ok: 1 task"), "{text}");
}

#[test]
fn a_template_that_fails_to_evaluate_is_one_breach() {
    let dir = scaffold(&template("no-such-helper()"));
    let (ok, text) = check(dir.path());
    assert!(!ok, "{text}");
    let breaches: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(&support::shown(".mindtape/templates/bug.typ", TEMPLATES)))
        .collect();
    assert_eq!(breaches.len(), 1, "{text}");
    assert!(
        breaches.first().unwrap().contains("no-such-helper"),
        "{text}"
    );
    assert!(
        text.contains(&support::shown(
            "error: .mindtape/templates/bug.typ:4:11: unknown variable: no-such-helper",
            TEMPLATES
        )),
        "the load failure reads as a task file's does: {text}"
    );
}

/// Typst's hints follow a template's load failure as `hint:` lines.
#[test]
fn a_template_load_failure_keeps_typsts_hints() {
    let dir = scaffold(&template("some-name-here"));
    support::assert_check_fails(dir.path(), "unknown variable: some-name-here\nhint: ");
}

/// The body rules check a body slot's raw-block example like a literal body.
#[test]
fn a_body_rule_reads_the_body_s_example() {
    let rule = "[[tasks.body.headers.rules]]\nname = \"only-problem\"\n\
                action = \"allowlist\"\nallowed = [{ match = \"^Problem$\" }]\n";
    let body = |heading: &str| {
        format!(
            "{}\n#slot(\"body\", kind: \"raw\", example: ```typ\n= {heading}\n\nIt crashes.\n```)\n",
            template("\"fix\"")
        )
    };
    let dir = scaffold_with(&format!("{CONFIG}{rule}"), &body("Problem"));
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");

    let dir = scaffold_with(&format!("{CONFIG}{rule}"), &body("Context"));
    support::assert_check_fails(
        dir.path(),
        &support::shown(
            ".mindtape/templates/bug.typ:8: body.headers.rules.only-problem",
            TEMPLATES,
        ),
    );
}

fn rule(name: &str, assert: &str) -> String {
    format!(
        "{CONFIG}[[tasks.rules]]\nname = \"{name}\"\nassert = '{assert}'\nseverity = \"error\"\n"
    )
}

/// `config` checked against `template` fails on `reported` and stays silent on
/// `dropped`: the report leaves out a rule the template cannot fix.
fn assert_reports(reported: &str, dropped: &str, config: &str, template: &str) {
    let dir = scaffold_with(config, template);
    let (ok, text) = check(dir.path());
    assert!(!ok, "{text}");
    assert!(text.contains(reported), "{text}");
    assert!(!text.contains(dropped), "{text}");
}

/// Every breach of the filled template counts, a rule's included.
#[test]
fn a_rule_breach_on_an_example_counts() {
    let dir = scaffold_with(
        &rule("no-bare-fix", "x-kind != \"fix\""),
        &template("slot(\"kind\", example: \"fix\")"),
    );
    support::assert_check_fails(
        dir.path(),
        &support::shown(
            ".mindtape/templates/bug.typ:2: rules.no-bare-fix",
            TEMPLATES,
        ),
    );
}

/// A template's own `status:` names the status `mt add` files it at, so a
/// rule that holds a template's tasks to that status passes the check.
#[test]
fn a_template_status_is_the_status_it_is_filed_at() {
    let filed_done =
        template("\"fix\"").replace("  x-kind:", "  status: done(2026, 1, 1),\n  x-kind:");
    let dir = scaffold_with(&rule("lands-done", "terminal"), &filed_done);
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A project with no `task.typ` gets the built-in template, whose breaches
/// warn unless `[templates] fallback-severity` says `error`.
fn fallback_project(extra: &str) -> tempfile::TempDir {
    support::scaffold_project(&format!("{}{extra}", rule("dated", "x-due != none")))
}

#[test]
fn the_built_in_template_warns_by_default() {
    let dir = fallback_project("");
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
    assert!(
        text.contains("warning: built-in template task:3: rules.dated"),
        "{text}"
    );
}

#[test]
fn fallback_severity_error_fails_on_the_built_in_template() {
    let dir = fallback_project("[templates]\nfallback-severity = \"error\"\n");
    support::assert_check_fails(dir.path(), "error: built-in template task:3: rules.dated");
}

/// The key is settable in the global defaults layer like any other.
#[test]
fn fallback_severity_reads_the_global_defaults_layer() {
    let dir = fallback_project("");
    let (_, home) = support::isolated_env(dir.path())
        .into_iter()
        .find(|(key, _)| *key == mindtape::CONFIG_HOME_ENV)
        .unwrap();
    std::fs::create_dir_all(home.join("mindtape")).unwrap();
    write_file(
        &home,
        "mindtape/defaults.toml",
        "[templates]\nfallback-severity = \"error\"\n",
    );
    support::assert_check_fails(dir.path(), "error: built-in template task:3: rules.dated");
}

/// A task file at `tasks/<stem>.typ`, valid under [`CONFIG`].
fn add_task(dir: &std::path::Path, stem: &str, title: &str) {
    let file = dir.join(format!("tasks/{stem}.typ"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let source = format!(
        "#import \"@local/mindtape:0.6.0\": *\n#show: task.with(\n  title: \"{title}\",\n  \
         x-kind: \"fix\",\n  status: proposed(2026, 1, 1),\n)\n"
    );
    std::fs::write(file, source).unwrap();
}

/// A cap the backlog holds is not the template's to break. The check reads each
/// template alone, against no tasks, and a breach that reads the whole set is
/// not one the template can fix.
#[test]
fn a_backlog_at_its_count_cap_does_not_fail_a_template() {
    let dir = scaffold_with(
        &rule("open-cap", "tasks.filter(t => not t.terminal).len() <= 4"),
        &template("\"fix\""),
    );
    for index in 0..4 {
        add_task(
            dir.path(),
            &format!("open-{index}"),
            &format!("Open {index}"),
        );
    }
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A cap a template alone would break reads the set. The pass drops it too,
/// since the template cannot fix it.
#[test]
fn a_count_cap_of_zero_is_not_a_template_breach() {
    let dir = scaffold_with(
        &rule("none-open", "tasks.filter(t => not t.terminal).len() <= 0"),
        &template("\"fix\""),
    );
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A rule that doesn't read a set still counts on the template alone.
#[test]
fn a_rule_that_reads_no_set_still_counts_beside_a_set_rule() {
    let config = format!(
        "{}[[tasks.rules]]\nname = \"no-fix\"\nassert = 'x-kind != \"fix\"'\nseverity = \"error\"\n",
        rule("open-cap", "tasks.filter(t => not t.terminal).len() <= 0",)
    );
    assert_reports(
        "rules.no-fix",
        "rules.open-cap",
        &config,
        &template("\"fix\""),
    );
}

/// A rule about where a task lives reads `path`, which a template's filled
/// example cannot supply. The example is not a task file. The template pass
/// drops the rule. A rule about the template's own shape still reports, so a
/// stale template cannot hide behind the drop.
#[test]
fn a_path_rule_is_dropped_but_a_shape_rule_still_reports() {
    let rules = "\
[[tasks.rules]]
name = \"fixes-live-under-fixes\"
when = 'x-kind == \"fix\"'
assert = 'path.contains(regex(\"^tasks/fixes/\"))'
severity = \"error\"

[[tasks.rules]]
name = \"titles-start-with-bug\"
assert = 'lower(title).starts-with(\"bug\")'
severity = \"error\"
";
    assert_reports(
        "rules.titles-start-with-bug",
        "rules.fixes-live-under-fixes",
        &format!("{CONFIG}{rules}"),
        &template("slot(\"kind\", example: \"fix\")"),
    );
}

/// A path rule reached through a view is still a path rule. The view's own names
/// are part of what the rule reads, and the template pass drops it too.
#[test]
fn a_path_rule_reached_through_a_view_is_dropped() {
    let rules = "[views.all]\nfilter = 'x-kind == \"fix\"'\n\
                 [[tasks.rules]]\nname = \"live-under-fixes\"\nwhen = '@all'\n\
                 assert = 'dir == \"tasks/fixes\"'\nseverity = \"error\"\n";
    let dir = scaffold_with(
        &format!("{CONFIG}{rules}"),
        &template("slot(\"kind\", example: \"fix\")"),
    );
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// The check takes the candidate name from the example title, where `mt add`
/// would write it, so a task named like the template collides with nothing.
#[test]
fn a_task_named_like_a_template_collides_with_nothing() {
    let dir = scaffold(&template("\"fix\""));
    add_task(dir.path(), "archive/bug", "Some other task");
    add_task(dir.path(), "archive/task", "Another task");
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}

/// A template may link to a task of the backlog. Checked alone it has no backlog
/// to resolve the target in, which is not the template's breach.
#[test]
fn a_link_to_a_backlog_task_is_not_a_template_breach() {
    let linked = template("\"fix\"").replace(
        "  x-kind:",
        "  links: edge(\"related\", \"anchor.typ\")[same session],\n  x-kind:",
    );
    let dir = scaffold(&linked);
    add_task(dir.path(), "anchor", "Anchor");
    let (ok, text) = check(dir.path());
    assert!(ok, "{text}");
}
