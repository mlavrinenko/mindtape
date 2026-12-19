//! Tests for `add` template helpers: filename slugging, stdin title
//! extraction, `--describe` rendering, and template resolution/listing.
//! Value-source merging (`-f`/`--set`/env, JSON/YAML dispatch) lives in
//! `cmd/add/values_tests.rs`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mindtape::test_support::tempdir;
use mindtape::test_support::write_file;
use mindtape::{Config, discover_slots};

use super::{BUILTIN_TASK, DescribeFormat, list_templates, resolve_template, slug, stdin_title};
use crate::cmd::add::support_tests::{describe_json, describe_text, specs_of};

#[test]
fn slug_lowercases_and_collapses() {
    assert_eq!(slug("Wire the Add Command!"), "wire-the-add-command");
    assert_eq!(slug("  spaced  out  "), "spaced-out");
    // Unicode alphanumerics are kept and lowercased, not dropped.
    assert_eq!(slug("Café 99"), "café-99");
    assert_eq!(slug("помыть посуду"), "помыть-посуду");
    assert_eq!(slug("施工 任务"), "施工-任务");
}

#[test]
fn slug_drops_apostrophes_instead_of_slugging_them() {
    assert_eq!(
        slug("make a page's active argument an error"),
        "make-a-pages-active-argument-an-error"
    );
    assert_eq!(slug("Ada’s drills"), "adas-drills");
}

#[test]
fn stdin_title_takes_first_nonblank_line() {
    assert_eq!(stdin_title("hello world\n"), Some("hello world".to_owned()));
    assert_eq!(stdin_title("  spaced  \n"), Some("spaced".to_owned()));
    assert_eq!(stdin_title("\n\nfirst\nsecond\n"), Some("first".to_owned()));
    assert_eq!(stdin_title(""), None);
    assert_eq!(stdin_title("   \n\t\n"), None);
}

#[test]
fn add_values_render_each_toml_shape() {
    use mindtape::config::add_hooks::AddValue;

    assert_eq!(crate::cmd::hooks::add_value(&AddValue::Int(3)), "3");
    assert_eq!(crate::cmd::hooks::add_value(&AddValue::Float(2.5)), "2.5");
    assert_eq!(crate::cmd::hooks::add_value(&AddValue::Bool(true)), "true");
    assert_eq!(
        crate::cmd::hooks::add_value(&AddValue::List(vec!["a".to_owned()])),
        "[\"a\"]"
    );
}

#[test]
fn describe_format_parses() {
    assert_eq!(DescribeFormat::parse("text").unwrap(), DescribeFormat::Text);
    assert_eq!(DescribeFormat::parse("json").unwrap(), DescribeFormat::Json);
    assert!(DescribeFormat::parse("yaml").is_err());
}

#[test]
fn describe_json_lists_builtin_slots() {
    let specs = specs_of(BUILTIN_TASK);
    let parsed = describe_json(&specs);
    let names: Vec<&str> = parsed["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row.get("name").and_then(serde_json::Value::as_str))
        .collect();
    // The built-in template is barebones: a single required `title` slot. Other
    // core fields surface only when the project config requires them.
    assert_eq!(names, vec!["title"]);
}

/// An optional slot with no default reads "optional", not "required", which
/// distinguishes the `&&` operator from `||`.
#[test]
fn describe_text_marks_optional_correctly() {
    use mindtape::SlotKind;

    let specs = [mindtape::SlotSpec {
        name: "my-slot".into(),
        kind: SlotKind::Text,
        required: false,
        default: None,
        prompt: None,
        env: None,
        choices: None,
        default_string: None,
        example: None,
        example_string: None,
        markup: false,
        unknown_kind: None,
        range: 0..0,
    }];
    let text = describe_text(&specs);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains("optional"),
        "non-required slot with no default should be 'optional', got: {}",
        lines[0]
    );
    // Sanity: it should NOT say "required".
    assert!(
        !lines[0].contains("required"),
        "non-required slot must not be labeled 'required'"
    );
}

#[test]
fn describe_text_marks_required() {
    let specs = specs_of(BUILTIN_TASK);
    let text = describe_text(&specs);
    assert!(
        text.lines()
            .any(|line| line.contains("title") && line.contains("required"))
    );
}

#[test]
fn describe_surfaces_declared_env() {
    let specs =
        discover_slots(r#"#f(t: slot("title", env: "MINDTAPE_PRINCIPAL", default: "untitled"))"#);

    let text = describe_text(&specs);
    assert!(
        text.lines()
            .any(|line| line.contains("env: MINDTAPE_PRINCIPAL")),
        "text describe should name the env variable, got: {text}"
    );

    let parsed = describe_json(&specs);
    assert_eq!(parsed["slots"][0]["env"], "MINDTAPE_PRINCIPAL");

    // A slot without `env` stays quiet in both formats.
    let plain = specs_of(BUILTIN_TASK);
    let text = describe_text(&plain);
    assert!(!text.contains("env:"));
    let parsed = describe_json(&plain);
    assert!(parsed["slots"][0]["env"].is_null());
}

#[test]
fn resolve_falls_back_to_builtin_when_no_custom_templates_exist() {
    let dir = tempdir();
    let config = Config::default();
    assert_eq!(
        resolve_template(&config, dir.path(), Some("built-in"))
            .unwrap()
            .1,
        BUILTIN_TASK
    );
    assert!(resolve_template(&config, dir.path(), Some("task")).is_err());
}

#[test]
fn resolve_unknown_template_errors() {
    let dir = tempdir();
    assert!(resolve_template(&Config::default(), dir.path(), Some("bug")).is_err());
}

/// A missing template is a usage error quoting the name, with where to list the
/// templates, or the nearest one when a name is close.
#[test]
fn an_unknown_template_hints_where_to_list_them() {
    let dir = tempdir();
    let err = resolve_template(&Config::default(), dir.path(), Some("bug")).unwrap_err();
    crate::diag::assert_plain(
        &err,
        "error: unknown template: 'bug'\nhint: run mt templates to see the templates\n",
    );
    let near = resolve_template(&Config::default(), dir.path(), Some("buit-in")).unwrap_err();
    assert_eq!(
        crate::diag::plain(&near),
        "error: unknown template: 'buit-in'\nhint: did you mean built-in?\n"
    );
}

#[test]
fn an_unknown_describe_format_says_what_it_takes() {
    let err = DescribeFormat::parse("yaml").unwrap_err();
    crate::diag::assert_plain(
        &err,
        "error: unknown describe format: 'yaml'\nhint: use text or json\n",
    );
}

#[test]
fn local_templates_displace_the_builtin() {
    let dir = tempdir();
    write_file(dir.path(), ".mindtape/templates/bug.typ", "x");
    let config = Config::default();
    assert_eq!(list_templates(&config, dir.path()), ["bug"]);
    assert!(resolve_template(&config, dir.path(), Some("built-in")).is_err());
}

#[test]
fn describe_shows_each_slot_s_example() {
    let source = "#f(t: slot(\"title\", example: \"Retry failed payments\"))\n\
                  #slot(\"problem\", kind: \"raw\", example: ```typ\n+ one\n+ two\n```)\n";
    let specs = mindtape::discover_slots(source);
    let text = describe_text(&specs);
    assert!(
        text.contains("title  string  required\n    e.g. Retry failed payments"),
        "{text}"
    );
    assert!(text.contains("\n    e.g. + one\n         + two"), "{text}");
    let rows = describe_json(&specs);
    assert_eq!(rows["slots"][0]["example"], "Retry failed payments");
    assert_eq!(rows["slots"][1]["example"], "+ one\n+ two");
}

fn describe_hooks(hooks: &str) -> String {
    let config = mindtape::parse_config(hooks).unwrap();
    let hooks: Vec<&mindtape::config::add_hooks::AddHook> = config.on.add.iter().collect();
    let specs = discover_slots(r#"#f(t: slot("title"))"#);
    super::describe_with(&hooks, &specs, super::DescribeFormat::Text).unwrap()
}

#[test]
fn describe_text_separates_slots_from_hooks() {
    let text = describe_hooks(
        "[[on.add]]\nname = \"ready-hook\"\nbefore = [{ set = { assignee = \"x\" } }]\n",
    );
    assert!(text.starts_with("slots\n"), "{text}");
    assert!(text.contains("\n\nhooks\n"), "{text}");
    assert!(text.contains("ready-hook"), "{text}");
}

#[test]
fn describe_text_lists_a_choice_slots_choices() {
    let specs = discover_slots(r#"#f(k: slot("kind", kind: "choice", choices: ("feat", "test")))"#);
    let text = describe_text(&specs);
    assert!(
        text.starts_with("kind  choice  required  one of: feat, test"),
        "{text}"
    );
}

/// A choice over numbers lists them as written, not quoted.
#[test]
fn describe_text_lists_a_numeric_choice_as_written() {
    let specs = discover_slots(r#"#f(k: slot("points", kind: "choice", choices: (1, 2, 3)))"#);
    let text = describe_text(&specs);
    assert!(
        text.starts_with("points  choice  required  one of: 1, 2, 3"),
        "{text}"
    );
}

/// The JSON shape carries the same written form.
#[test]
fn describe_json_lists_a_numeric_choice_as_written() {
    let specs = discover_slots(r#"#f(k: slot("points", kind: "choice", choices: (1, 2, 3)))"#);
    let json = describe_json(&specs);
    assert_eq!(
        json["slots"][0]["choices"],
        serde_json::json!(["1", "2", "3"]),
        "{json}"
    );
}
