//! End-to-end tests for the config-derived values `add` splices into a task
//! when the project config is not the barebones default. Those values are a
//! required priority slot in each of its shapes (raw int, real scale, strict
//! framework) and an initial status derived from a custom legend. They also
//! include a required estimate's bounded default, and the rule check that
//! `--print` shares with the write it previews.
//!
//! These live here (not as inline `#[path]` unit tests) because `cargo_bin`
//! needs the compiled binary: Cargo builds it before running integration tests
//! and exports `CARGO_BIN_EXE_mt`, a guarantee `--lib` unit tests don't get.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use crate::support;
use mindtape::test_support::write_file;

/// A config that requires `[tasks.priority]`: the barebones template omits
/// priority, so `add` must splice it in.
const PRIORITY_REQUIRED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n";

#[test]
fn injects_config_required_priority_slot() {
    let dir = support::scaffold_project(PRIORITY_REQUIRED_CONFIG);

    // `--describe` surfaces the spliced-in priority slot.
    let names = support::describe_slot_names(dir.path());
    assert!(names.iter().any(|n| n == "priority"), "{names:?}");

    // Filling it writes a valid task.
    let written = support::add_and_read(
        dir.path(),
        "with-pri",
        &["--set", "title=T", "--set", "priority=7"],
    );
    assert!(written.contains("priority: 7"), "{written}");
    assert!(!written.contains("slot("), "slots must be gone: {written}");

    // Omitting a config-required field is the existing missing-slot hard error.
    support::assert_fails(dir.path(), &["add", "--name", "no-pri", "--set", "title=T"]);
}

/// A config that requires the `x-priority` record. The barebones template
/// doesn't write the record, so `add` must splice one leaf slot per property,
/// each defaulted from the field's example. A single string slot would demand
/// a value `--set` refuses, since a record field is a hand edit.
const RECORD_REQUIRED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-priority]\ntype = { type = \"object\", properties = { impact = \"integer\", confidence = \"number\", ease = \"integer\" } }\nrequired = \"!terminal\"\nexamples = [{ impact = 3, confidence = 0.9, ease = 6 }]\n";

#[test]
fn add_splices_a_required_record_field_as_leaf_slots() {
    let dir = support::scaffold_project(RECORD_REQUIRED_CONFIG);

    // `--describe` surfaces one leaf slot per declared property.
    let names = support::describe_slot_names(dir.path());
    for leaf in [
        "x-priority.impact",
        "x-priority.confidence",
        "x-priority.ease",
    ] {
        assert!(names.iter().any(|name| name == leaf), "{names:?}");
    }

    // Filling one leaf leaves the rest at the example.
    let sets = ["--set", "title=T", "--set", "x-priority.impact=8"];
    let written = support::add_and_read(dir.path(), "with-record", &sets);
    assert!(
        written.contains("x-priority: (confidence: 0.9, ease: 6, impact: 8)"),
        "{written}"
    );
    assert!(!written.contains("slot("), "slots must be gone: {written}");

    support::check_ok(dir.path());
}

/// A config whose `[tasks.priority]` is real-scaled and required. The
/// barebones template omits priority, so `add` must splice in a `real`-kind
/// slot, not the `int` it would wrongly emit for an int-scaled field.
///
/// `bands = []` clears the embedded floor's int-contiguous bands (0-2/3-6/7-9),
/// which are non-contiguous under real semantics. A real-scale project either
/// defines real bands or drops them.
const REAL_PRIORITY_REQUIRED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.priority]\nkind = \"real\"\nmin = 0\nmax = 9\nrequired = true\nbands = []\n";

#[test]
fn injects_real_scale_priority_slot_and_round_trips_a_decimal() {
    let dir = support::scaffold_project(REAL_PRIORITY_REQUIRED_CONFIG);

    // `--describe=json` reports the spliced-in priority slot as `real`.
    assert_eq!(support::describe_slot_kind(dir.path(), "priority"), "real");

    // Filling it with a decimal writes a float literal without truncation.
    let written = support::add_and_read(
        dir.path(),
        "with-real-pri",
        &["--set", "title=T", "--set", "priority=2.5"],
    );
    assert!(written.contains("priority: 2.5"), "{written}");
    assert!(!written.contains("slot("), "slots must be gone: {written}");

    // The filed task with a real priority value passes `check`.
    support::check_ok(dir.path());
}

/// A config whose priority is a required strict framework (`allow-manual =
/// false`). A scalar priority is invalid by construction, so `add` must splice
/// the framework call itself with one leaf slot per input. Otherwise the
/// fallback template could never file a valid task in this project.
const STRICT_ICE_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = \"!terminal\"\n\
     framework = \"ice\"\nallow-manual = false\n";

#[test]
fn injects_framework_leaf_slots_for_a_strict_framework_priority() {
    let dir = support::scaffold_project(STRICT_ICE_CONFIG);

    // `--describe` surfaces the framework leaves, not a scalar priority.
    let names = support::describe_slot_names(dir.path());
    for leaf in ["impact", "confidence", "ease"] {
        assert!(names.iter().any(|n| n == leaf), "{names:?}");
    }
    assert!(!names.iter().any(|n| n == "priority"), "{names:?}");

    // Filling the leaves writes a valid framework priority.
    let written = support::add_and_read(
        dir.path(),
        "with-ice",
        &[
            "--set",
            "title=T",
            "--set",
            "impact=9",
            "--set",
            "confidence=0.9",
            "--set",
            "ease=6",
        ],
    );
    assert!(written.contains("priority: framework(\"ice\""), "{written}");
    assert!(written.contains("impact: 9.0"), "{written}");
    assert!(!written.contains("slot("), "slots must be gone: {written}");

    // The filed task passes `check` (the framework score lands in the scale).
    support::check_ok(dir.path());

    // Omitting a leaf is the existing missing-slot hard error, before any write.
    support::assert_fails(
        dir.path(),
        &[
            "add",
            "--name",
            "no-ease",
            "--set",
            "title=T",
            "--set",
            "impact=9",
            "--set",
            "confidence=0.9",
        ],
    );
    assert!(!dir.path().join("tasks/no-ease.typ").exists());
}

/// A config whose legend has no `"proposed"` entry at all. `add` must derive
/// the initial status it stamps from this legend, not from a hardcoded literal
/// that would fail `check`.
const CUSTOM_LEGEND_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [[tasks.status]]\nvalue = \"todo\"\n\
     [[tasks.status]]\nvalue = \"done\"\nterminal = true\n";

#[test]
fn derives_initial_status_from_a_custom_legend() {
    let dir = support::scaffold_project(CUSTOM_LEGEND_CONFIG);

    let written = support::add_and_read(dir.path(), "custom-legend", &["--set", "title=T"]);
    assert!(written.contains("status: todo("), "{written}");
    assert!(!written.contains("proposed"), "{written}");

    // The filed task passes `check` even though the legend has no `proposed`.
    support::check_ok(dir.path());
}

/// A template's own `status:` names the status `add` files at. `add` keeps the
/// name, stamps the date again, and `--status` still overrides it.
#[test]
fn files_at_the_status_the_template_names() {
    let dir = support::scaffold_project(CUSTOM_LEGEND_CONFIG);
    let templates = dir.path().join(".mindtape/templates");
    std::fs::create_dir_all(&templates).unwrap();
    write_file(
        &templates,
        "task.typ",
        mindtape::typst_task!("(title: slot(\"title\"), status: done(2020, 1, 1))\n"),
    );

    let add = |name: &str, extra: &[&str]| {
        support::mt(dir.path())
            .args(["add", "--name", name, "--set", "title=T"])
            .args(extra)
            .assert()
            .success();
        std::fs::read_to_string(dir.path().join(format!("tasks/{name}.typ"))).unwrap()
    };
    let written = add("named", &[]);
    assert!(written.contains("status: done("), "{written}");
    assert!(!written.contains("2020"), "{written}");
    let written = add("overridden", &["--status", "todo"]);
    assert!(written.contains("status: todo("), "{written}");
}

/// The real `.mindtape/templates/task.typ` this repo carries, so a drift in its
/// shape fails this test rather than only surfacing at dogfood `mt check`
/// time. It has no `estimate` slot: `add` splices a required estimate in from
/// `[tasks.estimate] example`.
const PRODUCTION_TEMPLATE: &str = include_str!("../../../../.mindtape/templates/task.typ");

/// The goal verdicts the production template's `goals` slot requires. It rates
/// every goal once, with one helps, and the template supplies the heading. The
/// filed task then clears the goal check.
const PRODUCTION_GOALS: &str = "+ #Helps(adopter, to: guide-the-implementer)[because the production template carries one goal block].\n\
    + #Neutral(read-tasks-at-a-glance, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).";

/// Mirrors a project's `[tasks.estimate]`: required on every non-terminal
/// task, capped at 5 `src-files` by a rule, no minimum, and an example that
/// fills the spliced slot. The production template writes `x-priority` beside
/// `priority`. The config declares that record, as the repo's own config does.
const ESTIMATE_REQUIRED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.priority]\nframework = \"ice\"\n\
     [tasks.fields.x-kind]\ntype = \"string\"\n\
     [tasks.fields.x-difficulty]\ntype = \"integer\"\n\
     [tasks.fields.x-priority]\ntype = { type = \"object\", additionalProperties = true }\nrequired = \"!terminal\"\n\
     [tasks.estimate]\nunits = [\"src-files\"]\nrequired = \"!terminal\"\n\
     example = { src-files = 2 }\n\
     [[tasks.rules]]\nassert = \"estimate.src-files <= 5\"\nseverity = \"error\"\n";

/// `add` splices in a required estimate the production template omits, and the
/// caller fills it with a dict inside the cap. The task then passes `check` the
/// moment it lands.
#[test]
fn add_splices_a_required_estimate_into_the_production_template() {
    let dir = support::goal_project(ESTIMATE_REQUIRED_CONFIG);
    std::fs::create_dir_all(dir.path().join(".mindtape/templates")).unwrap();
    write_file(
        dir.path(),
        ".mindtape/templates/task.typ",
        PRODUCTION_TEMPLATE,
    );

    assert!(
        support::describe_slot_names(dir.path())
            .iter()
            .any(|name| name == "estimate"),
        "a required estimate is spliced into the production template"
    );

    let goals = format!("goals={PRODUCTION_GOALS}");
    let written = support::add_and_read(
        dir.path(),
        "with-estimate",
        &[
            "--set",
            "title=With estimate",
            "--set",
            "as-is=+ A step.",
            "--set",
            "to-be=- An end state.",
            "--set",
            "changes=- `a.rs`: a change.",
            "--set",
            "out-of-scope=- Nothing.",
            "--set",
            "dogfood=Not applicable.",
            "--set",
            "kind=test",
            "--set",
            "estimate=(src-files: 2)",
            "--set",
            &goals,
        ],
    );
    assert!(written.contains("estimate: (src-files: 2)"), "{written}");
    assert!(
        written.contains("+ #Helps(adopter, to: guide-the-implementer)"),
        "{written}"
    );
    assert_eq!(
        written.matches("== Goals").count(),
        1,
        "the template supplies one heading: {written}"
    );
    assert!(!written.contains("slot("), "slots must be gone: {written}");

    support::check_ok(dir.path());
}

/// A config whose declared estimate unit is `src-files` and whose one rule
/// caps it at 1, so a fill of 2 has something to refuse it on.
const ESTIMATE_UNIT_CONFIG: &str = r#"[tasks]
roots = ["tasks"]

[tasks.estimate]
units = ["src-files"]

[[tasks.rules]]
name = "cap"
assert = "estimate.src-files <= 1"
message = "keep it to one source file"
severity = "error"
"#;

/// A template filling an estimate of two source files, one over
/// [`ESTIMATE_UNIT_CONFIG`]'s cap.
const TWO_SOURCE_FILES_TEMPLATE: &str = mindtape::typst_task!(
    r#"(
  title: slot("title"),
  estimate: slot("estimate", kind: "text", default: "(src-files: 2)"),
)

== Summary
"#
);

/// `--print` promises the task a write would produce, so it must run the same
/// pre-write check. A fill the config refuses fails the preview with the error
/// the write would raise, before the preview writes or prints anything. A
/// preview that exits 0 while the write it previews fails is how the sweep
/// released a retired estimate unit. The dry run stayed green while `--write`
/// died on its first finding.
#[test]
fn print_refuses_the_fill_a_write_would_refuse() {
    let dir =
        support::project_with_template_and_config(ESTIMATE_UNIT_CONFIG, TWO_SOURCE_FILES_TEMPLATE);

    let output = support::mt(dir.path())
        .args([
            "add",
            "--name",
            "over-cap",
            "--set",
            "title=Over cap",
            "--print",
        ])
        .assert()
        .failure()
        .get_output()
        .clone();

    assert!(
        !dir.path().join("tasks/over-cap.typ").exists(),
        "a preview never writes, refused or not"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("<new task from template 'task'>:3: rules.cap: keep it to one source file"),
        "the preview must report the rule a write would report: {stderr}"
    );
    assert!(
        !stderr.contains("validation issue"),
        "the refusal is the breach, with no summary of its own: {stderr}"
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).is_empty(),
        "a refused fill must not print a preview: {output:?}"
    );

    // Under the cap the same preview prints, silently, and still writes nothing.
    let output = support::mt(dir.path())
        .args([
            "add",
            "--name",
            "under-cap",
            "--set",
            "title=Under cap",
            "--set",
            "estimate=(src-files: 1)",
            "--print",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("estimate: (src-files: 1)"),
        "a valid fill still previews: {output:?}"
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).is_empty(),
        "a clean fill has nothing to warn about: {output:?}"
    );
    assert!(
        !dir.path().join("tasks/under-cap.typ").exists(),
        "--print never writes"
    );
}

/// A config that requires `[tasks.fields.x-assignee]` with a declared allowed
/// list, so the injected value must be a real actor. `$MINDTAPE_PRINCIPAL`
/// fills it when the caller says nothing.
const ASSIGNEE_REQUIRED_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"ada\", \"lin\"] }\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\nnoun = \"assignee\"\n";

/// A config that requires `[tasks.fields.x-kind]` with a default, so `add`
/// splices a choice slot and fills it from the config when the caller says
/// nothing.
const KIND_DEFAULT_CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
     [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feature\", \"bug\"] }\nrequired = true\ndefault = \"feature\"\n";

/// Scaffold `config`, run `add --name <name> --set title=T` with `principal` in
/// `$MINDTAPE_PRINCIPAL` plus `extra` args, and return the child's stderr.
fn add_capture_stderr(
    config: &str,
    name: &str,
    principal: &str,
    extra: &[&str],
) -> (tempfile::TempDir, String) {
    let dir = support::scaffold_project(config);
    let output = support::mt(dir.path())
        .env("MINDTAPE_PRINCIPAL", principal)
        .args(["add", "--name", name, "--set", "title=T"])
        .args(extra)
        .assert()
        .success()
        .get_output()
        .clone();
    (dir, String::from_utf8_lossy(&output.stderr).into_owned())
}

/// The env-filled x-assignee gets a note that states the value, the config
/// path and the environment it came from. The note lets a caller see that the
/// default happened and how to override it.
#[test]
fn notes_the_env_filled_assignee() {
    let (dir, stderr) = add_capture_stderr(ASSIGNEE_REQUIRED_CONFIG, "noted", "ada", &[]);
    assert!(
        stderr.contains(
            "note: filled in from config: x-assignee = ada ([tasks.fields.x-assignee] env MINDTAPE_PRINCIPAL)"
        ),
        "the env origin must be named: {stderr}"
    );
    assert!(
        stderr.contains("--set x-assignee=<value>"),
        "the override spelling must be named: {stderr}"
    );
    let written = std::fs::read_to_string(dir.path().join("tasks/noted.typ")).unwrap();
    assert!(written.contains("x-assignee: \"ada\""), "{written}");
}

/// A default-filled `x-kind` gets the same note, naming the config path and
/// that the value is a config default rather than something the caller typed.
#[test]
fn notes_the_default_filled_x_kind() {
    let (dir, stderr) = add_capture_stderr(KIND_DEFAULT_CONFIG, "defaulted", "ada", &[]);
    assert!(
        stderr.contains(
            "note: filled in from config: x-kind = feature ([tasks.fields.x-kind] default)"
        ),
        "the config default must be named: {stderr}"
    );
    let written = std::fs::read_to_string(dir.path().join("tasks/defaulted.typ")).unwrap();
    assert!(written.contains("x-kind: \"feature\""), "{written}");
}

/// `add` splices a required `x-<ns>` field like `x-kind`: a choice over its
/// `@dict`-expanded values, set from the caller or filled from its default.
#[test]
fn splices_a_required_extension_field() {
    const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\
         [dicts.machines]\nvalues = [\"alpha\", \"desk\"]\n\
         [tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"@dicts.machines\"] }\nrequired = true\ndefault = \"alpha\"\n";
    let (dir, stderr) = add_capture_stderr(CONFIG, "filled", "ada", &[]);
    assert!(
        stderr.contains(
            "note: filled in from config: x-machine = alpha ([tasks.fields.x-machine] default)"
        ),
        "{stderr}"
    );
    let written = support::add_and_read(
        dir.path(),
        "chosen",
        &["--set", "title=T", "--set", "x-machine=desk"],
    );
    assert!(written.contains("x-machine: \"desk\""), "{written}");
}

/// A field the caller set itself draws no note, even when the config also
/// backs it with an environment.
#[test]
fn an_explicitly_set_field_draws_no_note() {
    let (dir, stderr) = add_capture_stderr(
        ASSIGNEE_REQUIRED_CONFIG,
        "chosen",
        "ada",
        &["--set", "x-assignee=lin"],
    );
    assert!(
        !stderr.contains("note: x-assignee"),
        "an explicit --set must suppress the note: {stderr}"
    );
    let written = std::fs::read_to_string(dir.path().join("tasks/chosen.typ")).unwrap();
    assert!(written.contains("x-assignee: \"lin\""), "{written}");
}
