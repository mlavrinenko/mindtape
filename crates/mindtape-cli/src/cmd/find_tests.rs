#![allow(clippy::unwrap_used)]

use mindtape::test_support::bare_task;
use mindtape::{Config, Filter, Readiness, Task, select};

fn selected(tasks: Vec<Task>, expr: &str) -> Vec<Task> {
    let filter = Filter::parse(expr).unwrap();
    select(
        tasks,
        Some(&filter),
        &Config::default(),
        &Readiness::empty(),
    )
    .unwrap()
}

use super::{FindArgs, desugar, quote, run_with};
use crate::cmd::ls::LsFlags;

fn fields(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn default_fields() -> Vec<String> {
    fields(&["title", "id", "body"])
}

fn args(terms: &[&str]) -> FindArgs {
    FindArgs {
        terms: terms.iter().map(|t| (*t).to_owned()).collect(),
        flags: LsFlags {
            format: crate::render::output::OutputFormat::Table,
            json: false,
            limit: None,
            skip: None,
            sort: vec![],
            columns: None,
            interactive: false,
            hyperlinks: Default::default(),
        },
    }
}

#[test]
fn desugar_wraps_one_term_in_native_contains_over_the_default_haystack() {
    assert_eq!(
        desugar(&["login".to_owned()], &default_fields()),
        "(lower(title).contains(\"login\") or lower(id).contains(\"login\") or lower(body).contains(\"login\"))"
    );
}

#[test]
fn desugar_conjoins_several_terms_with_and() {
    assert_eq!(
        desugar(&["login".to_owned(), "bug".to_owned()], &default_fields()),
        "(lower(title).contains(\"login\") or lower(id).contains(\"login\") or lower(body).contains(\"login\")) and (lower(title).contains(\"bug\") or lower(id).contains(\"bug\") or lower(body).contains(\"bug\"))"
    );
}

#[test]
fn desugar_uses_the_configured_haystack_and_joins_tags() {
    assert_eq!(
        desugar(&["auth".to_owned()], &fields(&["title", "tags"])),
        "(lower(title).contains(\"auth\") or lower(tags.join(\" \")).contains(\"auth\"))"
    );
}

#[test]
fn desugar_guards_optional_and_formats_non_text_fields() {
    let needle = "\"x\"";
    assert_eq!(
        super::field_arm("status", needle),
        "(status != none and status.name != none and lower(status.name).contains(\"x\"))"
    );
    assert_eq!(
        super::field_arm("topo", needle),
        "(topo != none and str(topo).contains(\"x\"))"
    );
    assert_eq!(
        super::field_arm("progress", needle),
        "(progress != none and str(progress).contains(\"x\"))"
    );
    let date = super::field_arm("start", needle);
    assert!(date.contains("start != none"), "{date}");
    assert!(date.contains("start.display("), "{date}");
    let status_date = super::field_arm("status.date", needle);
    assert!(
        status_date.contains("status != none and status.date != none"),
        "{status_date}"
    );
    assert!(super::field_arm("status.note", needle).contains("status.note != none"));
    assert!(super::field_arm("status.index", needle).contains("str(status.index)"));
    assert!(super::field_arm("other", needle).contains("str(other)"));
}

#[test]
fn desugared_optional_and_non_text_fields_evaluate_without_error() {
    let mut task = bare_task("a");
    task.title = "fix login flow".to_owned();
    task.topo = 8;
    let expr = desugar(
        &["8".to_owned()],
        &fields(&["title", "topo", "start", "progress", "status"]),
    );
    let kept = selected(vec![task], &expr);
    assert_eq!(kept.len(), 1);
}

#[test]
fn desugar_folds_a_term_with_uppercase_through_typst_lower() {
    assert_eq!(
        desugar(&["Login".to_owned()], &fields(&["title"])),
        "(lower(title).contains(lower(\"Login\")))"
    );
}

#[test]
fn quote_escapes_backslash_before_quote() {
    // Backslash must escape first: a literal `\"` in the term should come out
    // as `\\\"` (escaped backslash, escaped quote), not `\\"` (which would
    // close the string early).
    assert_eq!(quote(r#"a\"b"#), r#""a\\\"b""#);
}

#[test]
fn quote_escapes_control_characters() {
    assert_eq!(quote("a\nb\tc\rd"), "\"a\\nb\\tc\\rd\"");
}

#[test]
fn quote_plain_term_is_unchanged_inside_the_literal() {
    assert_eq!(quote("login"), "\"login\"");
}

/// The desugared expression must be the exact same string the native filter
/// language accepts directly. That proves `find` doesn't add semantics of its
/// own, only syntax sugar over the filter language.
#[test]
fn desugared_expression_parses_and_matches_via_native_contains() {
    let mut login_task = bare_task("a");
    login_task.title = "fix login flow".to_owned();
    let mut bug_task = bare_task("b");
    bug_task.title = "squash a bug".to_owned();
    let mut both_task = bare_task("c");
    both_task.title = "login bug triage".to_owned();
    let mut neither_task = bare_task("d");
    neither_task.title = "unrelated cleanup".to_owned();

    let expr = desugar(&["login".to_owned(), "bug".to_owned()], &default_fields());
    let tasks = vec![login_task, bug_task, both_task, neither_task];
    let kept = selected(tasks, &expr);

    let ids: Vec<&str> = kept.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["c"], "only the task matching both terms survives");
}

#[test]
fn a_term_with_quotes_and_backslashes_round_trips() {
    let expr = desugar(&[r#"a\"b\\c"#.to_owned()], &default_fields());
    let mut task = bare_task("a");
    task.title = r#"has a\"b\\c inside"#.to_owned();
    let kept = selected(vec![task], &expr);
    assert_eq!(kept.len(), 1);
}

fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, crate::util::Project) {
    crate::test_util::make_project(files, Config::default())
}

#[test]
fn run_with_a_single_term_succeeds() {
    let (_dir, proj) = project(&[("x.typ", mindtape::test_support::TASK_SRC)]);
    assert!(run_with(&args(&["task"]), proj).is_ok());
}

#[test]
fn run_with_several_terms_succeeds() {
    let (_dir, proj) = project(&[("x.typ", mindtape::test_support::TASK_SRC)]);
    assert!(run_with(&args(&["task", "x"]), proj).is_ok());
}

#[test]
fn run_with_forwards_the_format_flag() {
    let (_dir, proj) = project(&[("x.typ", mindtape::test_support::TASK_SRC)]);
    let mut find_args = args(&["task"]);
    find_args.flags.format = crate::render::output::OutputFormat::Json;
    assert!(run_with(&find_args, proj).is_ok());
}
