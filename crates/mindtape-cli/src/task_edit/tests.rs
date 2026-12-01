#![allow(clippy::unwrap_used)]

use tempfile::TempDir;
use typst_edit::apply;

use super::{rewrite_leaf_in, task_with, upsert_named_arg, verify_written};

use mindtape::test_support::PRELUDE;
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n";
const IMPORT: &str = mindtape::typst_import!("");

/// Scaffold a project holding a single `tasks/<name>` file and return the temp
/// dir plus the absolute path of that file, ready for [`verify_written`].
fn project_with(name: &str, body: &str) -> (TempDir, std::path::PathBuf) {
    let (dir, _) = crate::test_util::make_project_with_lib(PRELUDE, &[(name, body)], CONFIG);
    let file = dir.path().join("tasks").join(name);
    (dir, file)
}

/// Upsert each `(name, value)` into `source`'s `task.with(…)` call and splice
/// the whole set at once. This is the shape every write path builds, so what
/// these tests read is what would reach the file. The helper computes all the
/// edits against the same untouched `source`, which is what makes insertions
/// that share one anchor worth pinning.
fn upsert(source: &str, args: &[(&str, &str)]) -> String {
    let call = task_with(source).unwrap();
    let edits = args
        .iter()
        .map(|(name, value)| upsert_named_arg(source, &call, name, value).unwrap())
        .collect();
    apply(source, edits).unwrap()
}

/// Assert that `source` is a task file that loads and validates, by writing it
/// into a throwaway project. That is the one property a separator bug destroys,
/// and the one an assertion on the rendered text alone cannot see.
fn assert_loads(name: &str, source: &str) {
    let (dir, file) = project_with(name, source);
    verify_written(dir.path(), &file).unwrap();
}

/// This seam guards against a `task.with(…)` call written on one line, which
/// ends with no separator before its closing paren. An injected `status:` must
/// not land glued to the previous value:
/// `title: "One line"status: wip(…)`, a file that cannot parse. Legal Typst
/// in, loadable Typst out.
#[test]
fn injects_into_a_single_line_call() {
    let out = upsert(
        &format!("{IMPORT}#show: task.with(title: \"One line\")\n"),
        &[("status", "wip(2026, 1, 1)")],
    );
    assert_eq!(
        out,
        format!("{IMPORT}#show: task.with(title: \"One line\", status: wip(2026, 1, 1))\n")
    );
    assert_loads("one-line.typ", &out);
}

/// The same missing separator appears one line down, in a multi-line call whose
/// last argument carries no trailing comma. A newline is not an argument
/// separator in Typst. The injected argument needs the comma just as much as
/// the single-line shape does, and it merely looked plausible.
#[test]
fn injects_into_a_multi_line_call_with_no_trailing_comma() {
    let out = upsert(
        &format!("{IMPORT}\n#show: task.with(\n  title: \"No comma\"\n)\n"),
        &[("status", "wip(2026, 1, 1)")],
    );
    assert_eq!(
        out,
        format!(
            "{IMPORT}\n#show: task.with(\n  title: \"No comma\",\n  status: wip(2026, 1, 1)\n)\n"
        )
    );
    assert_loads("no-comma.typ", &out);
}

/// Every in-tree template uses the multi-line, trailing-comma shape, and that
/// shape stays byte-identical to what the old anchor produced. The fix moved
/// where the insertion lands, so this test pins the case that always worked. It
/// also keeps that case from showing up as churn in a task file's diff.
#[test]
fn injects_into_a_multi_line_call_unchanged() {
    let out = upsert(
        &format!("{IMPORT}\n#show: task.with(\n  title: \"Multi\",\n)\n"),
        &[("status", "wip(2026, 1, 1)")],
    );
    assert_eq!(
        out,
        format!(
            "{IMPORT}\n#show: task.with(\n  title: \"Multi\",\n  status: wip(2026, 1, 1),\n)\n"
        )
    );
    assert_loads("multi.typ", &out);
}

/// An empty argument list is the mirror case: nothing precedes the injected
/// argument, so it must take no leading comma. `task.with(,status: …)` would be
/// as unparseable as the glued form this fix removes.
#[test]
fn injects_into_an_empty_argument_list_without_a_leading_comma() {
    let out = upsert(
        &format!("{IMPORT}#show: task.with()\n"),
        &[("status", "wip(2026, 1, 1)"), ("title", "\"Empty\"")],
    );
    assert!(!out.contains("with(,"), "no leading comma: {out}");
    assert!(out.contains("status: wip(2026, 1, 1)"), "{out}");
    assert!(out.contains("title: \"Empty\""), "{out}");
    assert_loads("empty-args.typ", &out);
}

/// Two insertions computed against the same source share one anchor. Each then
/// carries its own separator, or the second glues onto the first. `mt add`
/// injects `status` and `id` exactly this way, in one splice.
#[test]
fn several_insertions_are_each_separated() {
    let out = upsert(
        &format!("{IMPORT}#show: task.with(title: \"Two\")\n"),
        &[("status", "wip(2026, 1, 1)"), ("priority", "3")],
    );
    assert_eq!(
        out,
        format!("{IMPORT}#show: task.with(title: \"Two\", status: wip(2026, 1, 1), priority: 3)\n")
    );
    assert_loads("two-inserts.typ", &out);
}

/// The edit replaces an argument the call already carries in place, separators
/// and all. That is the path the insertion rules must not disturb.
#[test]
fn replaces_an_existing_argument_in_place() {
    let out = upsert(
        &format!("{IMPORT}\n#show: task.with(\n  title: \"Old\",\n  status: wip(2026, 1, 1),\n)\n"),
        &[("title", "\"New\"")],
    );
    assert_eq!(
        out,
        format!("{IMPORT}\n#show: task.with(\n  title: \"New\",\n  status: wip(2026, 1, 1),\n)\n")
    );
    assert_loads("replaced.typ", &out);
}

/// A task that harvests cleanly and validates: [`verify_written`] returns `Ok`.
/// Guards against a mutant that always bails.
#[test]
fn verify_written_accepts_a_valid_task() {
    let (dir, file) = project_with(
        "good.typ",
        mindtape::typst_task!("(title: \"Good\", status: wip(2026, 1, 1), priority: 3)\n"),
    );
    verify_written(dir.path(), &file).unwrap();
}

/// A file that fails to load (imports a package that does not exist) must
/// report as a load failure. Kills `verify_written -> Ok(())` and the `==`
/// on the error-lookup line: flipping it to `!=` would miss the on-`rel` error
/// and fall through to the "did not harvest" branch, so we pin the message.
#[test]
fn verify_written_reports_a_load_error_on_the_file() {
    let (dir, file) = project_with("broken.typ", "#import \"@local/nope:9.9.9\": *\n");
    let err = verify_written(dir.path(), &file).unwrap_err();
    assert!(
        err.to_string().contains("failed to load"),
        "expected a load-failure message, got: {err}"
    );
}

/// A project whose config carries an `start-title-with-verb` rule at `severity`
/// plus one task that breaches it, under the in-tree prelude.
fn rules_project(severity: &str) -> (TempDir, std::path::PathBuf) {
    let config = format!(
        "{CONFIG}\n[[tasks.rules]]\n\
         name = \"start-title-with-verb\"\n\
         assert = 'matches(title, \"^Refactor\")'\n\
         message = \"start the title with an imperative verb\"\n\
         severity = \"{severity}\"\n"
    );
    let body = format!(
        "{IMPORT}#show: task.with(title: \"Loader refactoring\", status: wip(2026, 1, 1))\n"
    );
    let (dir, _) = crate::test_util::make_project_with_lib(PRELUDE, &[("bad.typ", &body)], &config);
    let file = dir.path().join("tasks/bad.typ");
    (dir, file)
}

/// The post-write fallback prints a fatal violation as `error:` and a
/// `severity = "warn"` breach as `warning:`. That is the same distinction the
/// pre-write seam makes, so the per-issue lines match what the caller does with
/// the write. `stderr` is only observable from a fresh process, so the test
/// re-execs itself.
#[test]
fn verify_written_prefixes_each_issue_by_its_severity() {
    const CHILD: &str = "_MT_VERIFY_WRITTEN_SEVERITY";
    if let Some(stderr) = mindtape::test_support::rerun_isolated_stderr(CHILD) {
        assert!(
            stderr.contains("error: ")
                && stderr.contains("bad.typ:")
                && stderr.contains(": rules.start-title-with-verb"),
            "a fatal rule breach prints as an error: {stderr}"
        );
        assert!(
            stderr.contains("warning: ")
                && stderr.contains("bad.typ:")
                && stderr.contains(": rules.start-title-with-verb"),
            "a warn rule breach prints as a warning: {stderr}"
        );
        return;
    }

    let (dir, file) = rules_project("error");
    // The refusal is the command's error, printed by `main`.
    let err = verify_written(dir.path(), &file).unwrap_err();
    crate::diag::emit(&err);
    let (dir, file) = rules_project("warn");
    verify_written(dir.path(), &file).unwrap();
}

/// A task that harvests but violates the priority scale (max 9) must produce a
/// report. Kills `verify_written -> Ok(())` and the `==` on the violation
/// filter: flipping it to `!=` keeps only *other* tasks' violations, which are
/// empty here, so the mutant would wrongly return `Ok`.
#[test]
fn verify_written_reports_a_validation_violation_on_the_file() {
    let (dir, file) = project_with(
        "outofscale.typ",
        mindtape::typst_task!("(title: \"Out of scale\", status: wip(2026, 1, 1), priority: 99)\n"),
    );
    let err = verify_written(dir.path(), &file).unwrap_err();
    assert!(
        err.to_string().contains("priority") && !err.to_string().contains("validation issue"),
        "expected the breach itself, with no summary, got: {err}"
    );
}

fn filing(template: &str, explicit: Option<&str>) -> Option<String> {
    let config = mindtape::parse_config(CONFIG).unwrap();
    super::filing_status(&config, template, explicit)
}

#[test]
fn filing_status_reads_the_template_s_status_shortcut() {
    let template = "#show: task.with(title: slot(\"t\"), status: done(2026, 1, 1)[why])\n";
    assert_eq!(filing(template, None).as_deref(), Some("done"));
    assert_eq!(filing(template, Some("wip")).as_deref(), Some("wip"));
    let generic = "#show: task.with(status: status(\"shelved\", 2026, 1, 1))\n";
    assert_eq!(filing(generic, None).as_deref(), Some("shelved"));
}

#[test]
fn filing_status_falls_back_to_the_initial_status() {
    let initial = filing("#show: task.with(title: \"t\")\n", None);
    assert!(initial.is_some());
    for status in ["\"done\"", "slot(\"status\")", "(name: \"done\")"] {
        let template = format!("#show: task.with(status: {status})\n");
        assert_eq!(filing(&template, None), initial, "{status}");
    }
}

/// A destination outside the project root has no project-relative path to
/// evaluate the candidate at. The check never runs. It doesn't report a
/// problem.
#[test]
fn candidate_problems_skips_a_destination_outside_the_root() {
    let (_root, project) = crate::test_util::make_project(&[], mindtape::parse_config("").unwrap());
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("outside.typ");

    let problems = super::candidate_problems(
        &project,
        &file,
        "#show: task.with(title: \"Outside\")\n",
        "task",
    )
    .unwrap();

    assert!(problems.is_none());
}

/// A task whose `x-goals` record follows the layout an author writes: one leaf
/// per line, with prose in `reason`.
const NESTED: &str = "#show: task.with(\n  title: \"Ship\",\n  x-goals: (\n    product: (\n      readable-tasks: (\n        effect: \"helps\",\n        reason: \"a reader names the open work in one line\",\n      ),\n    ),\n  ),\n)\n";

/// [`rewrite_leaf_in`] over [`NESTED`], asserting it succeeds.
fn leaf(path: &str, value: &str) -> String {
    rewrite_leaf_in(NESTED, path, value).unwrap()
}

/// A leaf rewrite replaces that one value span. Every other leaf, the author's
/// order, the line breaks and the prose stay as written.
#[test]
fn a_leaf_rewrite_keeps_every_other_byte() {
    assert_eq!(
        leaf("x-goals.product.readable-tasks.effect", "\"hurts\""),
        NESTED.replace("\"helps\"", "\"hurts\"")
    );
}

/// A key the dict lacks appends at the end of the literal, on its own line and
/// at the indentation the entries already use.
#[test]
fn a_key_the_dict_lacks_appends_at_the_end() {
    let out = leaf("x-goals.product.readable-tasks.confidence", "\"high\"");
    assert!(
        out.contains("        reason: \"a reader names the open work in one line\",\n        confidence: \"high\",\n      ),"),
        "{out}"
    );
}

/// A record the dict lacks appends as a nested literal, so a required record
/// field stops being a dead end.
#[test]
fn a_missing_record_appends_as_a_nested_literal() {
    let out = leaf("x-goals.product.trust.effect", "\"helps\"");
    assert!(
        out.contains("      trust: (effect: \"helps\"),\n    ),"),
        "{out}"
    );
}

/// A record the call lacks becomes a new `task.with(…)` argument, spelled from
/// the path and the value.
#[test]
fn a_record_the_call_lacks_becomes_a_new_argument() {
    let source = "#show: task.with(\n  title: \"Ship\",\n)\n";
    let out = rewrite_leaf_in(source, "x-goals.product.effect", "\"helps\"").unwrap();
    assert_eq!(
        out,
        "#show: task.with(\n  title: \"Ship\",\n  x-goals: (product: (effect: \"helps\")),\n)\n"
    );
}

/// A one-line dict takes the new key before its closing paren, separated from
/// the entry already there.
#[test]
fn a_one_line_dict_takes_the_key_before_its_paren() {
    let source = "#show: task.with(x-goals: (effect: \"helps\"))\n";
    let out = rewrite_leaf_in(source, "x-goals.reason", "\"why\"").unwrap();
    assert_eq!(
        out,
        "#show: task.with(x-goals: (effect: \"helps\", reason: \"why\"))\n"
    );
}

/// A key that is not a Typst identifier takes quotes. The literal still parses.
#[test]
fn a_key_that_is_not_an_identifier_is_quoted() {
    let source = "#show: task.with(title: \"Ship\")\n";
    let out = rewrite_leaf_in(source, "x-goals.2fa.effect", "\"helps\"").unwrap();
    assert!(
        out.contains("x-goals: (\"2fa\": (effect: \"helps\"))"),
        "{out}"
    );
}

/// A value that is not a dict literal has no key to walk to. The write refuses
/// rather than splicing a key into something else.
#[test]
fn a_value_that_is_not_a_dict_literal_is_refused() {
    let source = "#show: task.with(x-goals: my-goals)\n";
    let err = rewrite_leaf_in(source, "x-goals.effect", "\"helps\"").unwrap_err();
    assert!(err.to_string().contains("not a dict literal"), "{err}");
}

/// A path with no dot replaces the whole argument, the same as `mt set` on a
/// scalar field.
#[test]
fn a_path_with_no_dot_replaces_the_argument() {
    let source = "#show: task.with(x-goals: (effect: \"helps\"))\n";
    let out = rewrite_leaf_in(source, "x-goals", "(effect: \"hurts\")").unwrap();
    assert_eq!(out, "#show: task.with(x-goals: (effect: \"hurts\"))\n");
}

/// A key whose `-` ends it, and one holding a character a Typst identifier
/// refuses, both take quotes.
#[test]
fn a_key_with_a_trailing_dash_or_a_stray_character_is_quoted() {
    let source = "#show: task.with(title: \"Ship\")\n";
    for key in ["x-", "x y"] {
        let out = rewrite_leaf_in(source, &format!("x-goals.{key}.effect"), "\"helps\"").unwrap();
        assert!(
            out.contains(&format!("\"{key}\": (effect: \"helps\")")),
            "{key}: {out}"
        );
    }
}

/// A dict literal holding a positional entry has no key to walk to. The write
/// refuses.
#[test]
fn a_dict_with_a_positional_entry_is_refused() {
    let source = "#show: task.with(x-goals: (1, 2))\n";
    let err = rewrite_leaf_in(source, "x-goals.effect", "\"helps\"").unwrap_err();
    assert!(err.to_string().contains("not a dict literal"), "{err}");
}

/// An empty dict takes the new key with no separator, and one ending in a
/// comma keeps its own.
#[test]
fn an_empty_dict_and_a_trailing_comma_take_the_key() {
    let empty = "#show: task.with(x-goals: ())\n";
    assert_eq!(
        rewrite_leaf_in(empty, "x-goals.effect", "\"helps\"").unwrap(),
        "#show: task.with(x-goals: (effect: \"helps\"))\n"
    );
    let comma = "#show: task.with(x-goals: (effect: \"helps\",))\n";
    assert_eq!(
        rewrite_leaf_in(comma, "x-goals.reason", "\"why\"").unwrap(),
        "#show: task.with(x-goals: (effect: \"helps\", reason: \"why\"))\n"
    );
}

/// A multi-line dict with no entry yet takes the key two spaces past the
/// closing paren.
#[test]
fn a_multiline_dict_with_no_entry_takes_the_key() {
    let source = "#show: task.with(\n  x-goals: (\n  ),\n)\n";
    let out = rewrite_leaf_in(source, "x-goals.effect", "\"helps\"").unwrap();
    assert!(
        out.contains("  x-goals: (\n    effect: \"helps\",\n  ),"),
        "{out}"
    );
}
