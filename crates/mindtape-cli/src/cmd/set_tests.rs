//! Unit tests for `cmd/set.rs`'s decision table: which field is writable, what
//! literal a value renders to, and what the command refuses before it reads a
//! file. A project fixture also checks the evaluated rewrite before it lands.
#![allow(clippy::unwrap_used)]

use mindtape::Atom;
use mindtape::Config;
use mindtape::config::FieldConfig;
use mindtape::model::writable::{self as writer, FieldOp};
use mindtape::test_support::{PRELUDE, bare_task, declared_fields_config, list_of, tempdir};

use super::{long_about, op_text, parse_assignment, run_in, writable, writable_fields};
use crate::test_util::make_project_with_lib;

/// [`declared_fields_config`] with `x-ship` declared as a list of dates,
/// `x-flags` as a list of booleans and `x-review-log` as a list of timestamps.
fn list_config() -> Config {
    let mut config = declared_fields_config();
    for (name, ty) in [
        ("x-ship", list_of(Atom::Date)),
        ("x-flags", list_of(Atom::Bool)),
        ("x-review-log", list_of(Atom::DateTime)),
    ] {
        config.tasks.fields.insert(
            name.to_owned(),
            FieldConfig {
                ty: ty.into(),
                ..FieldConfig::default()
            },
        );
    }
    config
}

/// Render one assignment against a task carrying `tags`, the way `run` does.
fn rendered(token: &str, tags: &[&str]) -> Result<Option<String>, crate::diag::Diag> {
    let mut task = bare_task("subject");
    task.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
    rendered_in(&declared_fields_config(), token, &task)
}

/// Render one assignment against `config` and `task`, the way `run` does.
fn rendered_in(
    config: &Config,
    token: &str,
    task: &mindtape::model::Task,
) -> Result<Option<String>, crate::diag::Diag> {
    let (name, assigned) = parse_assignment(token)?;
    writer::render_op_in(&writable(&name, config)?, &assigned, task, config)
        .map_err(crate::diag::Diag::from)
}

/// Assert that `token` renders `literal`, against a task carrying no tags.
fn assert_renders(token: &str, literal: &str) {
    assert_eq!(
        rendered(token, &[]).unwrap(),
        Some(literal.to_owned()),
        "{token}"
    );
}

#[test]
fn a_text_field_renders_a_quoted_literal() {
    assert_renders("title=Wire OAuth", "\"Wire OAuth\"");
}

/// The writer escapes a quote in the value rather than leaving it to close the
/// literal early, the one mistake that would write a file the compiler cannot
/// parse.
#[test]
fn a_text_value_is_escaped() {
    assert_renders("title=say \"hi\"", "\"say \\\"hi\\\"\"");
}

#[test]
fn a_numeric_field_renders_a_bare_number() {
    assert_renders("x-points=8", "8");
    assert_renders("x-points=2.5", "2.5");
}

#[test]
fn a_date_field_renders_an_on_call() {
    assert_renders("start=2026-07-01", "on(2026, 7, 1)");
}

/// A one-element array needs its trailing comma, or Typst reads it as a
/// parenthesized string.
#[test]
fn a_plain_assignment_replaces_a_list_with_one_element() {
    assert_eq!(
        rendered("tags=docs", &["backend"]).unwrap(),
        Some("(\"docs\",)".to_owned())
    );
}

#[test]
fn an_append_keeps_the_items_already_there() {
    assert_eq!(
        rendered("tags+=auth", &["backend"]).unwrap(),
        Some("(\"backend\", \"auth\")".to_owned())
    );
}

/// Appending what the task already carries is a no-op, not a repeated entry.
#[test]
fn an_append_of_a_held_item_renders_nothing() {
    assert_eq!(rendered("tags+=backend", &["backend"]).unwrap(), None);
}

#[test]
fn appending_to_a_scalar_field_is_refused_naming_the_field() {
    let err = rendered("x-points+=8", &[]).unwrap_err().to_string();
    assert!(err.contains("x-points"), "{err}");
    assert!(err.contains("list"), "{err}");
}

#[test]
fn a_non_numeric_value_is_refused_naming_the_field() {
    let err = rendered("x-points=high", &[]).unwrap_err().to_string();
    assert!(err.contains("x-points"), "{err}");
    assert!(err.contains("number"), "{err}");
}

/// An infinite value parses as a float and would render as a Typst
/// identifier, not a number.
#[test]
fn a_non_finite_number_is_refused() {
    assert!(rendered("x-points=inf", &[]).is_err());
}

#[test]
fn a_non_date_value_is_refused_naming_the_format() {
    let err = rendered("start=next tuesday", &[]).unwrap_err().to_string();
    assert!(err.contains("YYYY-MM-DD"), "{err}");
}

/// [`declared_fields_config`] with `x-reviewed` declared as a date-time.
fn timestamped_config() -> Config {
    let mut config = declared_fields_config();
    config.tasks.fields.insert(
        "x-reviewed".to_owned(),
        FieldConfig {
            ty: mindtape::config::Shape::atom(Atom::DateTime).into(),
            ..FieldConfig::default()
        },
    );
    config
}

/// A `date-time` field renders the quoted timestamp, and a value that is not
/// one draws the refusal that states the format.
#[test]
fn a_date_time_field_renders_a_quoted_timestamp() {
    let task = bare_task("subject");
    assert_eq!(
        rendered_in(
            &timestamped_config(),
            "x-reviewed=2026-12-09T08:00:00",
            &task
        )
        .unwrap(),
        Some("\"2026-12-09T08:00:00\"".to_owned())
    );
    assert_eq!(
        rendered_in(&list_config(), "x-review-log+=2026-12-09T08:00:00", &task).unwrap(),
        Some("(\"2026-12-09T08:00:00\",)".to_owned())
    );
    let err = rendered_in(&timestamped_config(), "x-reviewed=2026-12-09", &task)
        .unwrap_err()
        .to_string();
    assert!(err.contains("YYYY-MM-DDTHH:MM:SS"), "{err}");
}

/// A declared `x-` field renders the literal its type spells, and `+=` reaches
/// a declared list.
#[test]
fn a_declared_field_renders_by_its_type() {
    assert_renders("x-machine=alpha", "\"alpha\"");
    assert_renders("x-shipped=true", "true");
    assert_renders("x-owners+=max", "(\"max\",)");
}

/// A record field earns the hand-edit refusal, not the unknown-name one, and a
/// dotted path renders the literal its leaf declares.
#[test]
fn a_record_field_names_the_hand_edit_and_a_dotted_path_renders() {
    let err = crate::diag::plain(&rendered("x-goals=3", &[]).unwrap_err());
    assert!(err.contains("hand edit"), "{err}");
    assert!(err.contains("mt set <task> <path>=<value>"), "{err}");
    assert_renders("x-goals.impact=3", "3");
}

/// A config whose `x-goals` is a record of records of records, the shape a
/// project rates a goal in.
const NESTED_CONFIG: &str = r#"
[tasks.fields.x-goals]
type = { type = "object", properties = { product = { type = "object", properties = { readable-tasks = { type = "object", properties = { effect = "string", reason = "string" } } } } } }
"#;

/// A dotted path resolves to its leaf, renders the literal the leaf's declared
/// type spells, and rewrites that one value span. Every other leaf, the
/// author's order, the line breaks and the prose stay as written.
#[test]
fn a_dotted_path_rewrites_one_leaf_and_keeps_the_layout() {
    let source = mindtape::typst_task!(
        r#"(x-goals: (product: (readable-tasks: (
  effect: "helps",
  reason: "titles explain the work",
))))
"#
    );
    let config = toml::from_str(NESTED_CONFIG).unwrap();
    let (name, op) = parse_assignment("x-goals.product.readable-tasks.effect=hurts").unwrap();
    let field = writable(&name, &config).unwrap();
    assert!(!field.is_leaf());
    assert_eq!(field.path(), "x-goals.product.readable-tasks.effect");
    let value = writer::render_op_in(&field, &op, &bare_task("subject"), &config)
        .unwrap()
        .unwrap();
    assert_eq!(value, "\"hurts\"");
    let out = crate::task_edit::rewrite_leaf_in(source, field.path(), &value).unwrap();
    assert_eq!(out, source.replace("\"helps\"", "\"hurts\""));
}

fn assert_write_refused(source: &str, config: &str, assignment: &str) {
    let (dir, project) = make_project_with_lib(PRELUDE, &[("a.typ", source)], config);
    let (task, _) = crate::util::resolve_task(&project, "a").unwrap();
    assert_eq!(task.title, "Old");

    let result = run_in(&project, "a", assignment);
    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.to_string().contains("unexpected value")),
        "{result:?}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("tasks/a.typ")).unwrap(),
        source
    );
}

#[test]
fn refuses_a_title_overridden_by_a_later_spread() {
    let source =
        mindtape::typst_task!(r#"(title: "Fallback", status: wip(2026, 6, 1), ..(title: "Old"))"#);
    assert_write_refused(source, "", "title=New");
}

#[test]
fn refuses_a_leaf_edit_that_would_drop_a_sibling_from_a_spread() {
    let source = mindtape::typst_task!(
        r#"(
  title: "Old",
  status: wip(2026, 6, 1),
  ..(x-goals: (product: (readable-tasks: (reason: "Keep me")))),
)
"#
    );
    assert_write_refused(
        source,
        NESTED_CONFIG,
        "x-goals.product.readable-tasks.effect=hurts",
    );
}

/// A key the declared type does not carry reads as an unknown field, and a
/// record leaf earns the hand-edit refusal.
#[test]
fn a_dotted_path_refuses_a_key_the_type_lacks() {
    let config = toml::from_str(NESTED_CONFIG).unwrap();
    let err = crate::diag::plain(&writable("x-goals.product.nope", &config).unwrap_err());
    assert!(err.contains("unknown field"), "{err}");
    let field = writable("x-goals.product", &config).unwrap();
    let refused = writer::render_op_in(
        &field,
        &FieldOp::Set(mindtape::RawValue::Str("1".to_owned())),
        &bare_task("subject"),
        &config,
    )
    .unwrap_err();
    let err = crate::diag::plain(&crate::diag::Diag::from(refused));
    assert!(err.contains("hand edit"), "{err}");
}

#[test]
fn an_undeclared_x_field_names_the_table_to_declare() {
    let err = crate::diag::plain(&writable("x-team", &Config::default()).unwrap_err());
    assert_eq!(
        err,
        "error: undeclared x-field: 'x-team'\nhint: declare [tasks.fields.x-team] first\n"
    );
}

/// A field the core dropped points at the record that replaces it.
#[test]
fn a_removed_core_field_points_at_its_record() {
    let err = crate::diag::plain(&writable("priority", &Config::default()).unwrap_err());
    assert_eq!(
        err,
        "error: this field is gone: 'priority'\n\
         hint: use x-priority.impact=<n> (and its siblings) instead; derived.priority scores it\n"
    );
}

#[test]
fn an_unknown_field_is_refused_with_a_suggestion_and_where_to_list_the_fields() {
    let err = crate::diag::plain(&writable("titel", &declared_fields_config()).unwrap_err());
    assert_eq!(
        err,
        "error: unknown field: 'titel'\nhint: did you mean title?\n\
         hint: run mt set --help to see the fields you can set\n"
    );
}

/// The refusal lists the project's declared `x-` fields beside the core ones,
/// so a near-miss of one earns a suggestion rather than an unknown name.
#[test]
fn the_refusal_knows_the_declared_fields() {
    let err = crate::diag::plain(&writable("x-machin", &declared_fields_config()).unwrap_err());
    assert!(err.contains("did you mean x-machine?"), "{err}");
}

/// Every field with a writer of its own references that writer, so none of them
/// can read as a near-miss of a field that is writable here.
#[test]
fn a_field_written_elsewhere_names_its_own_command() {
    for (field, verb) in [
        ("status", "mt flip"),
        ("links", "mt link"),
        ("reviewed", "mt review"),
        ("recur", "mt recur"),
        ("id", "mt mv"),
    ] {
        let err = crate::diag::plain(&writable(field, &declared_fields_config()).unwrap_err());
        assert!(
            err.starts_with(&format!(
                "error: mt set does not write this field: '{field}'\nhint: use {verb} "
            )),
            "{field}: {err}"
        );
    }
    let err = crate::diag::plain(&writable("estimate", &declared_fields_config()).unwrap_err());
    assert!(err.contains("unit dict"), "{err}");
}

/// The `@` operator comes along with the shared grammar rather than being a
/// second spelling to maintain here.
#[test]
fn a_file_operator_token_reads_the_value_out_of_the_file() {
    let dir = tempdir();
    let path = dir.path().join("title.txt");
    std::fs::write(&path, "From a file\n").unwrap();
    assert_renders(&format!("title@{}", path.display()), "\"From a file\"");
}

#[test]
fn a_token_with_no_operator_is_refused() {
    let err = parse_assignment("x-points").unwrap_err().to_string();
    assert!(err.contains("key=value"), "{err}");
}

/// A refusal or a no-op quotes the value back exactly as the caller typed it,
/// for both operators, not a rendered literal and not a placeholder.
#[test]
fn an_assignment_quotes_back_the_value_as_typed() {
    assert_eq!(
        op_text(&FieldOp::Set(mindtape::RawValue::Str(
            "Wire OAuth".to_owned()
        ))),
        "Wire OAuth"
    );
    assert_eq!(op_text(&FieldOp::Append("auth".to_owned())), "auth");
}

/// `parse_assignment` splits the name off the operator for both carriers.
#[test]
fn both_operators_parse_to_the_same_field_name() {
    let (set, _) = parse_assignment("tags=a").unwrap();
    let (append, value) = parse_assignment("tags+=b").unwrap();
    assert_eq!(set, "tags");
    assert_eq!(append, "tags");
    assert!(matches!(value, FieldOp::Append(ref item) if item == "b"));
}

/// `mt set --help` names every field the command writes, so the list can't
/// drift from the table again, as it did when `waits-on` was missing.
#[test]
fn the_long_help_names_every_writable_field() {
    let config = declared_fields_config();
    let help = long_about(&config);
    for field in writable_fields(&config) {
        assert!(help.contains(&format!("`{field}`")), "{field}: {help}");
    }
}

/// Assert that `help` annotates each `(field, annotation)` pair. A field's
/// shape then reads beside its name.
fn assert_annotations(help: &str, pairs: &[(&str, &str)]) {
    for (field, annotation) in pairs {
        assert!(
            help.contains(&format!("`{field}` {annotation}")),
            "{field}: {help}"
        );
    }
}

/// The help says what each shape takes: `x-shipped` wants `true` or `false`,
/// `x-due` a `YYYY-MM-DD` date, and `x-points` a number. A text field has no
/// annotation.
#[test]
fn the_long_help_says_what_each_shape_takes() {
    let help = long_about(&declared_fields_config());
    assert_annotations(
        &help,
        &[
            ("x-points", "(as a number)"),
            ("tags", "(as a list)"),
            ("x-shipped", "(as true or false)"),
            ("x-due", "(as YYYY-MM-DD)"),
            ("x-owners", "(as a list)"),
        ],
    );
    assert!(!help.contains("`title` ("), "{help}");
    assert_annotations(
        &long_about(&timestamped_config()),
        &[("x-reviewed", "(as YYYY-MM-DDTHH:MM:SS)")],
    );
}

/// A list field's annotation says what one item is. A reader then passes one at
/// a time, not a comma-separated list the field would refuse. A list of text
/// keeps the bare `(as a list)`, which already says its items are text.
#[test]
fn the_long_help_says_what_a_list_field_s_items_are() {
    assert_annotations(
        &long_about(&list_config()),
        &[
            ("x-ship", "(as a YYYY-MM-DD date, one at a time)"),
            (
                "x-review-log",
                "(as a YYYY-MM-DDTHH:MM:SS timestamp, one at a time)",
            ),
            ("x-flags", "(as true or false, one at a time)"),
            ("x-scores", "(as a number, one at a time)"),
            ("x-owners", "(as a list)"),
            ("tags", "(as a list)"),
        ],
    );
}

/// The help a project with no `x-` field gets lists the core fields alone, and
/// the one a project with declared fields gets lists those too.
#[test]
fn the_long_help_follows_the_config() {
    let bare = long_about(&Config::default());
    assert!(!bare.contains("x-machine"), "{bare}");
    let declared = long_about(&declared_fields_config());
    assert!(declared.contains("`x-machine`"), "{declared}");
    assert!(!declared.contains("`x-goals`"), "{declared}");
}

#[test]
fn a_non_string_set_renders_as_no_text() {
    assert_eq!(op_text(&FieldOp::Set(mindtape::RawValue::Int(3))), "");
}
