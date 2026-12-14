#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::filter::{Filter, FilterError};
use crate::model::Task;
use crate::parse_config;

/// A task with a two-word title and no due date, the missing-field arm every
/// one of these functions has to answer.
fn titled(title: &str) -> Task {
    Task {
        id: "add-auth".to_owned(),
        title: title.to_owned(),
        ..Task::default()
    }
}

fn hit(expr: &str, task: &Task, config: &Config) -> bool {
    Filter::parse(expr).unwrap().matches(task, config).unwrap()
}

fn err(expr: &str, task: &Task, config: &Config) -> FilterError {
    Filter::parse(expr)
        .unwrap()
        .matches(task, config)
        .unwrap_err()
}

/// A `fold` dict (the default) declared inline, plus an `exact` twin over the
/// same entry, so one config answers both halves of the case cross product.
fn cased_config() -> Config {
    parse_config(
        "[dicts.verbs]\nvalues = [\"add\", \"wire\"]\n\n\
         [dicts.strict]\nvalues = [\"add\"]\ncase = \"exact\"\n",
    )
    .unwrap()
}

/// The punctuation trim `word()` applied to both ends of a token.
const TRIM: &str = r#"trim(regex("[^\\p{L}\\p{N}]"))"#;

/// The first whitespace-separated word of `value`, trimmed.
fn first(value: &str) -> String {
    format!(r#"{value}.split().first(default: "").{TRIM}"#)
}

/// The 0-based `index` word of `value`, trimmed: `word(value, n)` spells
/// `.at(n - 1)`.
fn nth(value: &str, index: usize) -> String {
    format!(r#"{value}.split().at({index}, default: "").{TRIM}"#)
}

/// `expr` folded for a `fold` dictionary lookup. Typst 0.15 spells the fold
/// as the `lower(...)` function. There is no `.lower()` method.
fn lower(expr: &str) -> String {
    format!("lower({expr})")
}

/// A dictionary membership test for `word`.
fn word_in(word: &str, dict: &str) -> String {
    format!("{word} in {dict}")
}

/// Whether `word` is in `dict` for a task titled `title`.
fn word_member(word: &str, dict: &str, title: &str, config: &Config) -> bool {
    hit(&word_in(word, dict), &titled(title), config)
}

// word()

#[test]
fn word_is_one_based() {
    let cfg = Config::default();
    let task = titled("Add auth to the gateway");
    assert!(hit(
        r#"title.split(" ").first(default: "") == "Add""#,
        &task,
        &cfg
    ));
    assert!(hit(
        r#"title.split(" ").at(1, default: "") == "auth""#,
        &task,
        &cfg
    ));
}

#[test]
fn word_trims_surrounding_punctuation() {
    let cfg = Config::default();
    assert!(hit(
        &format!("{} == \"Fix\"", first("title")),
        &titled("Fix: the slug"),
        &cfg
    ));
    assert!(hit(
        &format!("{} == \"Add\"", first("title")),
        &titled("**Add** auth"),
        &cfg
    ));
}

/// The rule the task artifact spells out: the split does not read Typst
/// markup. A title opening with a code span then yields the bare token inside
/// the ticks, which is not a verb. A verb rule then fires, and the author
/// exempts it with a regex.
#[test]
fn a_backticked_first_word_yields_the_span_not_a_verb() {
    let cfg = Config::default();
    let task = titled("`mt ls` should print the path");
    assert!(hit(&format!("{} == \"mt\"", first("title")), &task, &cfg));
    assert!(!word_member(
        &first("title"),
        "mindtape-verbs",
        "`mt ls` should print the path",
        &cfg
    ));
    assert!(hit(r#"title.contains(regex("^`"))"#, &task, &cfg));
}

#[test]
fn a_word_index_past_the_end_is_a_non_match() {
    let cfg = Config::default();
    let task = titled("Add auth");
    assert!(!hit(
        "title.split().at(8, default: none) in mindtape-verbs",
        &task,
        &cfg
    ));
    assert!(!hit(
        "title.split().at(8, default: none) != none",
        &task,
        &cfg
    ));
}

#[test]
fn a_missing_field_is_a_non_match_not_an_error() {
    let cfg = Config::default();
    let task = titled("Add auth"); // no due date
    assert!(!hit(
        &format!(
            "start != none and {}",
            word_in(&first("start"), "mindtape-verbs")
        ),
        &task,
        &cfg
    ));
    assert!(!hit(
        "start != none and start.contains(regex(\"\"))",
        &task,
        &cfg
    ));
}

/// A token with no alphanumeric character trims to nothing, which reads the
/// same as no word at all.
#[test]
fn an_all_punctuation_word_resolves_to_nothing() {
    let cfg = Config::default();
    let word = first("title");
    assert!(hit(&format!("{word} == \"\""), &titled("— dashed"), &cfg));
    assert!(!word_member(&word, "mindtape-verbs", "— dashed", &cfg));
}

#[test]
fn word_nests_inside_word() {
    let cfg = Config::default();
    // The first word of a one-word string is that string.
    let task = titled("Add auth");
    assert!(hit(
        &format!("{} == \"auth\"", first(&nth("title", 1))),
        &task,
        &cfg
    ));
}

#[test]
fn word_reads_a_string_literal_too() {
    let cfg = Config::default();
    assert!(word_member(
        &first("\"add the thing\""),
        "mindtape-verbs",
        "Add auth",
        &cfg
    ));
}

// dictionary membership

#[test]
fn in_dict_reads_the_first_word_of_the_title() {
    let cfg = cased_config();
    let word = lower(&first("title"));
    assert!(word_member(&word, "verbs", "Add auth to the gateway", &cfg));
    assert!(!word_member(&word, "verbs", "Gateway auth", &cfg));
}

/// `fold` (the default) matches a capitalised title word against a lowercase
/// entry once the author folds it, and `exact` over the same entry does not.
#[test]
fn a_fold_dict_matches_a_capitalised_word_and_an_exact_one_does_not() {
    let cfg = cased_config();
    assert!(word_member(
        &lower(&first("title")),
        "verbs",
        "Add auth",
        &cfg
    ));
    assert!(!word_member(&first("title"), "strict", "Add auth", &cfg));
    assert!(word_member(&first("title"), "strict", "add auth", &cfg));
}

#[test]
fn the_builtins_resolve_without_a_dicts_section() {
    let cfg = Config::default();
    let word = lower(&first("title"));
    assert!(word_member(&word, "mindtape-verbs", "Add auth", &cfg));
    assert!(word_member(
        &word,
        "mindtape-dev-verbs",
        "Refactor the walker",
        &cfg
    ));
    assert!(!word_member(
        &word,
        "mindtape-verbs",
        "Refactor the walker",
        &cfg
    ));
}

#[test]
fn in_dict_takes_a_bare_field_and_a_literal() {
    let cfg = cased_config();
    let task = titled("Add auth");
    assert!(hit(r#""wire" in verbs"#, &task, &cfg));
    assert!(!hit("id in verbs", &task, &cfg));
}

#[test]
fn an_unknown_dict_name_is_a_typst_diagnostic() {
    let got = err(r#""add" in verb"#, &titled("Add auth"), &cased_config());
    let FilterError::Expr(err) = &got else {
        panic!("{got:?}");
    };
    assert_eq!(err.message, "unknown variable: verb");
    assert_eq!((err.line, err.column), (1, 10));
}

// matches

#[test]
fn matches_runs_a_regex_over_a_string_field() {
    let cfg = Config::default();
    assert!(hit(
        r#"title.contains(regex("^Add "))"#,
        &titled("Add auth"),
        &cfg
    ));
    assert!(!hit(
        r#"title.contains(regex("^Fix "))"#,
        &titled("Add auth"),
        &cfg
    ));
    assert!(hit(
        r#"id.contains(regex("auth$"))"#,
        &titled("Add auth"),
        &cfg
    ));
}

/// A regex reads the text-only fields `contains` reads: the prose body, every
/// link note joined, and the tags, authored and derived, joined.
#[test]
fn matches_reads_the_text_only_fields() {
    let cfg = Config::default();
    let mut task = titled("Add auth");
    task.body = "== Summary\n\n- TODO: say what is wrong\n".to_owned();
    task.links = vec![crate::test_support::noted_edge(
        "other.typ",
        "related",
        "blocked on review",
    )];
    task.tags = vec!["backend".to_owned()];
    task.derived_tags = vec!["auth".to_owned()];
    assert!(hit(r#"body.contains(regex("(?m)^- TODO:"))"#, &task, &cfg));
    assert!(hit(r#"note.contains(regex("on review$"))"#, &task, &cfg));
    assert!(hit(
        r#"tags.join(" ").contains(regex("^backend auth$"))"#,
        &task,
        &cfg
    ));

    task.body = "== Summary\n\nThe login drops a TODO: marker.\n".to_owned();
    assert!(!hit(r#"body.contains(regex("(?m)^- TODO:"))"#, &task, &cfg));
}

#[test]
fn an_invalid_regex_errors_naming_the_pattern() {
    let got = err(
        r#"title.contains(regex("["))"#,
        &titled("Add auth"),
        &Config::default(),
    );
    let FilterError::Expr(err) = &got else {
        panic!("{got:?}");
    };
    assert!(err.message.contains("regex"), "{}", err.message);
    assert!(err.message.contains('['), "{}", err.message);
}

// error discipline

#[test]
fn a_numeric_field_in_string_position_errors() {
    let cfg = Config::default();
    let task = titled("Add auth");
    // `depth` is the field that is always numeric and never absent, so it
    // reaches the type check rather than the missing one.
    for expr in [
        r#"depth.split().first(default: "")"#,
        r#"depth.contains(regex("0"))"#,
    ] {
        let got = err(expr, &task, &cfg);
        assert!(
            matches!(&got, FilterError::Expr(err) if err.message.contains("float")),
            "{expr}: {got:?}"
        );
    }
}

#[test]
fn an_unknown_field_in_string_position_errors() {
    let got = err(
        r#"bogus.split().first(default: "")"#,
        &titled("Add auth"),
        &Config::default(),
    );
    assert!(
        matches!(&got, FilterError::Expr(err) if err.message.contains("bogus")),
        "{got:?}"
    );
}

#[test]
fn a_wrong_argument_count_errors_per_call() {
    let cfg = Config::default();
    let task = titled("Add auth");
    for (expr, needle) in [
        (r"title.contains()", "missing argument: pattern"),
        (r"title.split().at()", "missing argument: index"),
        (r"title.split().first(1, 2)", "unexpected argument"),
    ] {
        let got = err(expr, &task, &cfg);
        assert!(
            matches!(&got, FilterError::Expr(err) if err.message.contains(needle)),
            "{expr}: {got:?}"
        );
    }
}

/// Typst indexes from zero. The author-facing count stays one-based by
/// spelling `word(f, n)` as `.at(n - 1)`.
#[test]
fn a_word_index_counts_from_zero_in_typst() {
    let task = titled("Add auth");
    assert!(hit(
        r#"title.split().at(0, default: "") == "Add" and title.split().at(1, default: "") == "auth""#,
        &task,
        &Config::default()
    ));
}

#[test]
fn word_in_boolean_position_errors() {
    let got = err(&first("title"), &titled("Add auth"), &Config::default());
    assert!(
        matches!(&got, FilterError::Invalid(text) if text.contains("not a condition")),
        "{got:?}"
    );
}

#[test]
fn a_boolean_in_a_text_position_errors() {
    let got = err("true in title", &titled("Add auth"), &Config::default());
    assert!(matches!(&got, FilterError::Expr(_)), "{got:?}");
}

/// An operator where a string belongs is an error, not a value: Typst has no
/// string `-`, unlike the old walk's refusal of `title + id`.
#[test]
fn an_operator_in_string_position_errors() {
    let cfg = Config::default();
    let minus = err(
        r#"(title - id).contains(regex("x"))"#,
        &titled("Add auth"),
        &cfg,
    );
    assert!(matches!(&minus, FilterError::Expr(_)), "{minus:?}");
    let neg = err(
        r#"(-title).contains(regex("x"))"#,
        &titled("Add auth"),
        &cfg,
    );
    assert!(matches!(neg, FilterError::Expr(_)), "{neg:?}");
}

/// A wrong type on either side of `in` is a Typst diagnostic placed in the
/// author's text, not a silent false.
#[test]
fn a_wrong_type_on_either_side_of_in_errors() {
    let cfg = Config::default();
    let task = titled("Add auth");
    for expr in ["topo in title and true", "title in topo and true"] {
        let got = err(expr, &task, &cfg);
        let FilterError::Expr(err) = &got else {
            panic!("{expr}: {got:?}");
        };
        assert!(err.message.contains("cannot apply 'in'"), "{expr}: {got:?}");
        assert_eq!((err.line, err.column), (1, 1), "{expr}");
    }
}

/// The whole point of the seam: these compose with everything else in the
/// language, including a view reference.
#[test]
fn in_dict_composes_with_the_rest_of_the_language() {
    let filter = word_in(&lower(&first("title")), "verbs");
    let cfg = parse_config(&format!(
        "[dicts.verbs]\nvalues = [\"add\"]\n\n[views.verbed]\nfilter = '{filter}'\n"
    ))
    .unwrap();
    assert!(hit("@verbed and title != none", &titled("Add auth"), &cfg));
    assert!(!hit("@verbed and true", &titled("Gateway auth"), &cfg));
}
