//! Tests for ordered operations: slot resolution and unknown-key rejection.
//! The source parsers and their dispatch live in `values_tests.rs`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mindtape::{Config, FieldOp, RawValue, discover_slots};

use super::{BUILTIN_TASK, collect_values, reject_unknown_keys};
use crate::cmd::add::support_tests::{
    collected, list, ops, reject_plain, slot_values, specs_of, x_config,
};

/// The refusal `reject_unknown_keys` reports for `pairs` under `config`.
fn refuse(pairs: &[(&str, &str)], config: &Config) -> String {
    let specs = specs_of(BUILTIN_TASK); // one `title` slot
    crate::diag::plain(&reject_unknown_keys(&ops(pairs), &specs, config).unwrap_err())
}

#[test]
fn reject_unknown_keys_allows_known_slots_and_writable_fields() {
    let specs = specs_of(BUILTIN_TASK); // one `title` slot
    let config = Config::default();
    assert!(
        reject_unknown_keys(
            &ops(&[("title", "Fine"), ("start", "2026-01-01")]),
            &specs,
            &config
        )
        .is_ok()
    );
}

#[test]
fn reject_unknown_keys_names_the_declaration_for_an_undeclared_x_field() {
    let err = refuse(&[("x-team", "alpha")], &Config::default());
    assert_eq!(
        err,
        "error: undeclared x-field: 'x-team'\nhint: declare [tasks.fields.x-team] first\n"
    );
}

#[test]
fn reject_unknown_keys_errors_naming_the_key_and_known_slots() {
    let err = refuse(&[("title", "Fine"), ("weights", "3")], &Config::default());
    assert_eq!(
        err,
        "error: unknown slot or field: 'weights'\nhint: run mt set --help to see the fields you can set\n"
    );
}

/// A declared `x-` field is a key `mt add` accepts, and a near miss of one
/// earns a suggestion. The refusal lists the project's own fields beside the
/// core ones.
#[test]
fn reject_unknown_keys_knows_the_declared_fields() {
    let specs = specs_of(BUILTIN_TASK); // one `title` slot
    let config = x_config();
    assert!(
        reject_unknown_keys(
            &ops(&[("x-machine", "alpha"), ("x-owners", "max")]),
            &specs,
            &config
        )
        .is_ok()
    );
    let err = refuse(&[("x-machin", "alpha")], &config);
    assert!(err.contains("did you mean x-machine?"), "{err}");
}

/// A record field earns the hand-edit refusal rather than the unknown-key one,
/// and a dotted path into it is a field of its own. A `+=` on a declared scalar
/// earns its own refusal.
#[test]
fn reject_unknown_keys_refuses_a_record_and_a_scalar_append() {
    let specs = specs_of(BUILTIN_TASK); // one `title` slot
    let config = x_config();
    let err = refuse(&[("x-goals", "3")], &config);
    assert!(err.contains("record field"), "{err}");
    assert!(err.contains("mt set <task> <path>=<value>"), "{err}");
    assert!(
        reject_unknown_keys(&ops(&[("x-goals.impact", "3")]), &specs, &config).is_ok(),
        "a dotted path into the record is a field of its own"
    );
    let err = crate::diag::plain(
        &reject_unknown_keys(
            &[("x-machine".to_owned(), FieldOp::Append("alpha".to_owned()))],
            &specs,
            &config,
        )
        .unwrap_err(),
    );
    assert!(err.contains("x-machine"), "{err}");
    assert!(err.contains("list"), "{err}");
}

#[test]
fn dir_is_refused_with_the_add_or_rename_hint() {
    let err = reject_plain(&[("dir", "fixes")]);
    assert!(err.contains("--dir"), "{err}");
    assert!(err.contains("mt mv"), "{err}");
}

#[test]
fn an_append_to_a_scalar_writable_field_is_refused_by_name() {
    let specs = specs_of(BUILTIN_TASK);
    let err = crate::diag::plain(
        &reject_unknown_keys(
            &[("start".to_owned(), FieldOp::Append("8".to_owned()))],
            &specs,
            &Config::default(),
        )
        .unwrap_err(),
    );
    assert!(err.contains("start"), "{err}");
    assert!(err.contains("list"), "{err}");
}

// --- suggest wiring for an unknown `--set`/`-f` key
// (`truth/tasks/2026-09/adopt-nearest-match-suggestions-at-the-remaining-unknown-name-errors.typ`) --

#[test]
fn reject_unknown_keys_near_miss_offers_a_suggestion() {
    let err = reject_plain(&[("titel", "Typo")]);
    assert!(err.contains("hint: did you mean title?\n"), "{err}");
}

#[test]
fn reject_unknown_keys_far_miss_omits_the_suggestion() {
    let specs = specs_of(BUILTIN_TASK); // one `title` slot
    let err = crate::diag::plain(
        &reject_unknown_keys(&ops(&[("zzzzzzzz", "Nope")]), &specs, &Config::default())
            .unwrap_err(),
    );
    assert!(!err.contains("did you mean"), "{err}");
}

#[test]
fn reject_unknown_keys_with_no_slots_omits_the_suggestion() {
    let err = reject_plain(&[("anything", "x")]);
    assert!(!err.contains("did you mean"), "{err}");
    assert!(err.contains("hint: run mt set --help"), "{err}");
}

/// The pre-release `key[]=value` append spelling carries no diagnostic of its
/// own any more. `collect_values` accepts the bracketed text as an ordinary
/// key, and it fails downstream exactly as any other unknown key does.
#[test]
fn bracket_append_spelling_is_an_unknown_key_like_any_other() {
    let collected = collected(&["tags[]=docs"]);
    let specs = specs_of(BUILTIN_TASK); // one `title` slot, no `tags[]`
    let err = reject_unknown_keys(&collected.ops, &specs, &Config::default())
        .unwrap_err()
        .to_string();
    assert!(err.contains("tags[]"), "{err}");
}

/// Every unknown key comes out as one error: the first is the value, the rest
/// are notes, so none disappears on the first re-run.
#[test]
fn reject_unknown_keys_names_every_unknown_key() {
    let err = refuse(&[("alpha", "1"), ("beta", "2")], &Config::default());
    assert!(
        err.starts_with("error: unknown slot or field: 'alpha'\n"),
        "{err}"
    );
    assert!(err.contains("note: also unknown: 'beta'\n"), "{err}");
}

const TAGS_DEFAULT: &str = r#"#f(tags: slot("tags", kind: "list", default: ("base",)))"#;

/// `+=` on a list slot starts from the template's default, not from an empty
/// list, and a later `=` drops the earlier appends.
#[test]
fn a_list_slot_append_starts_from_its_default() {
    let slots = slot_values(TAGS_DEFAULT, &["tags+=a"]);
    assert_eq!(slots.get("tags"), Some(&list(&["base", "a"])));

    let slots = slot_values(TAGS_DEFAULT, &["tags+=a", "tags=b"]);
    assert_eq!(slots.get("tags"), Some(&list(&["b"])));
}

/// An explicit base is where a following `+=` appends, whichever carrier gave
/// it, and `=` means one item for a writable list field.
#[test]
fn an_explicit_list_base_feeds_the_following_appends() {
    let slots = slot_values(TAGS_DEFAULT, &["tags=b", "tags+=a"]);
    assert_eq!(slots.get("tags"), Some(&list(&["b", "a"])));
}

/// A slot with no operation is absent from the fill map, so `fill` keeps the
/// template's own default instead of replacing it.
#[test]
fn an_untouched_slot_is_absent_from_the_fill_map() {
    let slots = slot_values(TAGS_DEFAULT, &[]);
    assert!(slots.is_empty());
}

#[test]
fn an_append_to_a_scalar_slot_is_refused_by_name() {
    let collected = collect_values(&[], &["impact+=8".to_owned()], &[]).unwrap();
    let err = collected
        .slot_values(&discover_slots(
            r#"#f(impact: slot("impact", kind: "int"))"#,
        ))
        .unwrap_err();
    let text = crate::diag::plain(&err);
    assert!(text.contains("impact"), "{text}");
    assert!(text.contains("list"), "{text}");
}

/// The ordered operations survive collection, so a writer can tell `+=` from
/// `=` instead of seeing only a collapsed list.
#[test]
fn collect_keeps_the_operations_in_argument_order() {
    let collected = collect_values(
        &[],
        &["tags+=a".to_owned()],
        &["title=T".to_owned(), "tags=b".to_owned()],
    )
    .unwrap();
    let ops: Vec<(&str, &mindtape::FieldOp)> = collected
        .ops
        .iter()
        .map(|(name, op)| (name.as_str(), op))
        .collect();
    assert_eq!(ops.len(), 3);
    assert!(matches!(ops[0].1, mindtape::FieldOp::Append(item) if item == "a"));
    assert!(matches!(ops[1].1, mindtape::FieldOp::Set(_)));
    assert!(matches!(ops[2].1, mindtape::FieldOp::Set(_)));
}

#[test]
fn a_scalar_value_renders_every_shape() {
    use crate::cmd::add::values_ops::scalar_text;
    assert_eq!(scalar_text(&RawValue::Str("x".to_owned())), "x");
    assert_eq!(scalar_text(&RawValue::Int(2)), "2");
    assert_eq!(scalar_text(&RawValue::Float(2.5)), "2.5");
    assert_eq!(scalar_text(&RawValue::Bool(true)), "true");
    assert_eq!(scalar_text(&RawValue::List(vec!["x".to_owned()])), "");
    assert_eq!(scalar_text(&RawValue::Links(Vec::new())), "");
}

#[test]
fn a_list_slot_accepts_an_array_or_one_scalar() {
    let spec = discover_slots(r#"#f(tags: slot("tags", kind: "list"))"#)
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(
        crate::cmd::add::values_ops::base_value(&spec, &list(&["a"])),
        list(&["a"])
    );
    assert_eq!(
        crate::cmd::add::values_ops::base_value(&spec, &RawValue::Int(3)),
        RawValue::List(vec!["3".to_owned()])
    );
}

#[test]
fn appending_to_a_non_list_value_starts_a_list() {
    let mut value = RawValue::Str("a".to_owned());
    crate::cmd::add::values_ops::append_item(&mut value, "b");
    assert_eq!(value, list(&["b"]));
}

/// A retired field points at the declared `x-` replacement in `mt add`'s refusal.
#[test]
fn a_retired_field_points_at_the_declared_replacement() {
    let config = mindtape::parse_config(
        "[tasks.retired]\nfields = [\"assignee\"]\n\n\
         [tasks.fields.x-assignee]\ntype = \"string\"\n",
    )
    .unwrap();
    let err = refuse(&[("assignee", "agent")], &config);
    assert!(err.contains("field is retired: 'assignee'"), "{err}");
    assert!(err.contains("use x-assignee instead"), "{err}");
}

/// A field the core dropped points at the record that replaces it, in `mt add`'s
/// refusal.
#[test]
fn a_removed_core_field_points_at_its_record() {
    let err = refuse(&[("priority", "7")], &Config::default());
    assert!(err.contains("this field is gone: 'priority'"), "{err}");
    assert!(err.contains("use x-priority.impact=<n>"), "{err}");
}
