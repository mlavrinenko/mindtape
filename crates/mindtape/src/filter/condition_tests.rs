#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use crate::filter::condition_env::ColumnFacts;

use super::{Condition, ConditionEnv, ConditionError, ConditionKind};

fn env(branch: Option<&str>, today: &str) -> ConditionEnv {
    ConditionEnv {
        branch: branch.map(str::to_owned),
        today: today.to_owned(),
        env: BTreeMap::new(),
        tty: false,
        stdin_tty: false,
        format: String::new(),
        column: ColumnFacts::default(),
    }
}

/// An environment carrying only these listing facts, with everything ambient
/// left at its default, since the four column facts read nothing else.
fn column_env(column: ColumnFacts) -> ConditionEnv {
    ConditionEnv {
        column,
        ..ConditionEnv::default()
    }
}

fn env_with_mode(mode: &str) -> ConditionEnv {
    let mut e = env(None, "2026-07-12");
    e.env.insert("MODE".to_owned(), mode.to_owned());
    e
}

/// Parse `expr` and evaluate it against [`env`]`(branch, today)`.
fn holds(expr: &str, branch: Option<&str>, today: &str) -> bool {
    Condition::parse(expr)
        .unwrap()
        .matches(&env(branch, today))
        .unwrap()
}

/// Assert that parsing `$expr` fails with an error matching `$pat`.
macro_rules! assert_parse_err {
    ($expr:expr, $($pat:tt)+) => {{
        let err = Condition::parse($expr).unwrap_err();
        assert!(matches!(&err, $($pat)+), "{err}");
    }};
}

/// Assert that parsing `expr` fails with [`ConditionError::Invalid`].
fn assert_invalid(expr: &str) {
    assert_parse_err!(expr, ConditionError::Invalid(_));
}

#[test]
fn debug_names_the_always_flag() {
    let always = format!("{:?}", Condition::parse("").unwrap());
    assert!(always.contains("always: true"), "{always}");
    let conditional = format!("{:?}", Condition::parse("tty").unwrap());
    assert!(conditional.contains("always: false"), "{conditional}");
}

#[test]
fn a_load_problem_carries_a_nearest_name_hint() {
    let err = Condition::parse("column.emtpy").unwrap_err();
    let problem = super::problem("ls.columns.title.when", &err);
    assert_eq!(problem.hint.as_deref(), Some("did you mean empty?"));
    let err = Condition::parse("ttyy").unwrap_err();
    let problem = super::problem("add.verify-when", &err);
    assert_eq!(problem.hint.as_deref(), Some("did you mean tty?"));
}

#[test]
fn empty_condition_always_matches() {
    let condition = Condition::parse("").unwrap();
    assert!(condition.matches(&ConditionEnv::default()).unwrap());
}

#[test]
fn whitespace_only_condition_always_matches() {
    let condition = Condition::parse("   ").unwrap();
    assert!(condition.matches(&ConditionEnv::default()).unwrap());
}

#[test]
fn on_branch_matches_exact_name() {
    assert!(holds(r#"on_branch("main")"#, Some("main"), "2026-07-12"));
    assert!(!holds(r#"on_branch("main")"#, Some("dev"), "2026-07-12"));
}

#[test]
fn on_branch_glob_matches_prefix() {
    assert!(holds(
        r#"on_branch("release/*")"#,
        Some("release/1.0"),
        "2026-07-12"
    ));
    assert!(!holds(
        r#"on_branch("release/*")"#,
        Some("main"),
        "2026-07-12"
    ));
}

#[test]
fn on_branch_false_with_no_git() {
    assert!(!holds(r#"on_branch("*")"#, None, "2026-07-12"));
}

#[test]
fn env_unset_reads_as_empty_string() {
    assert!(holds(
        r#"env.at("MODE", default: "") == """#,
        None,
        "2026-07-12"
    ));
}

/// A missing variable is absent from the dict, so the `default: ""` form
/// preserves the old `env("CI") != "false"` answer for an unset var.
#[test]
fn env_missing_variable_keeps_the_old_answer() {
    let condition = Condition::parse(r#"env.at("CI", default: "") != "false""#).unwrap();
    assert!(condition.matches(&env(None, "2026-07-12")).unwrap());
    let mut ci_false = env(None, "2026-07-12");
    ci_false.env.insert("CI".to_owned(), "false".to_owned());
    assert!(!condition.matches(&ci_false).unwrap());
}

#[test]
fn value_may_appear_on_either_side_of_a_comparison() {
    let reviewing = env_with_mode("review");
    let exprs = [
        r#"env.at("MODE", default: "") == "review""#,
        r#""review" == env.at("MODE", default: "")"#,
    ];
    for expr in exprs {
        assert!(Condition::parse(expr).unwrap().matches(&reviewing).unwrap());
    }
}

#[test]
fn weekday_compares_numerically() {
    // 2026-07-12 is a Sunday -> weekday 7.
    assert!(holds("today.weekday() == 7", None, "2026-07-12"));
    assert!(holds("today.weekday() >= 6", None, "2026-07-12"));
    assert!(holds("today.weekday() == 1", None, "2026-07-13"));
}

#[test]
fn today_compares_dates() {
    assert!(holds(
        "today >= datetime(year: 2026, month: 7, day: 1)",
        None,
        "2026-07-12"
    ));
    assert!(!holds(
        "today >= datetime(year: 2026, month: 7, day: 1)",
        None,
        "2026-06-01"
    ));
    assert!(holds(
        "today < datetime(year: 2026, month: 12, day: 31)",
        None,
        "2026-07-12"
    ));
}

#[test]
fn and_or_not_combine_predicates() {
    assert!(!holds(
        r#"on_branch("main") and today.weekday() <= 5"#,
        Some("main"),
        "2026-07-12"
    ));
    assert!(holds(
        r#"on_branch("main") or today.weekday() >= 6"#,
        Some("dev"),
        "2026-07-12"
    ));
    assert!(holds(r#"not on_branch("main")"#, Some("dev"), "2026-07-12"));
}

#[test]
fn task_field_identifier_is_load_time_error() {
    for expr in ["priority > 5", "priority"] {
        assert_parse_err!(expr, ConditionError::Expr(err) if err.message.contains("unknown variable: priority"));
    }
}

#[test]
fn retired_predicate_is_load_time_error() {
    // `nonempty()` and `ready()` were old predicates; Typst now reports the
    // unknown variable at the place it is written.
    assert_parse_err!("nonempty()", ConditionError::Expr(err) if err.message.contains("nonempty"));
    assert_parse_err!("ready()", ConditionError::Expr(err) if err.message.contains("ready"));
}

/// The call prelude for `on_branch` does not shift the author's line or column.
#[test]
fn typst_error_carries_the_authors_line_and_column() {
    let err = Condition::parse("let ok = on_branch(\"main\")\nok or nope").unwrap_err();
    match &err {
        ConditionError::Expr(err) => {
            assert_eq!(err.message, "unknown variable: nope");
            assert_eq!((err.line, err.column), (2, 7));
        }
        other => panic!("{other}"),
    }
}

#[test]
fn bare_value_is_not_boolean() {
    assert_invalid(r#"env.at("MODE", default: "")"#);
}

#[test]
fn bool_comparison_is_false_not_an_error() {
    // Typst equality across different types answers `false`.
    assert!(!holds(
        r#"on_branch("main") == "main""#,
        Some("main"),
        "2026-07-12"
    ));
    assert!(!holds(
        r#"env.at("MODE", default: "") == true"#,
        None,
        "2026-07-12"
    ));
}

#[test]
fn malformed_glob_is_load_time_error() {
    assert_parse_err!(r#"on_branch("[")"#, ConditionError::Expr(err) if err.message.contains("bad glob"));
}

#[test]
fn a_typo_in_a_short_circuited_branch_is_a_load_time_error() {
    assert_parse_err!(
        r#"branch == "main" and ttyy"#,
        ConditionError::Expr(err) if err.message.contains("ttyy")
    );
    assert_parse_err!(
        "not column.empty and column.emtpy",
        ConditionError::Expr(err) if err.message.contains("emtpy")
    );
}

#[test]
fn env_at_without_a_default_still_loads() {
    let condition = Condition::parse(r#"env.at("CI") == "1""#).unwrap();
    let mut ci = env(None, "2026-07-12");
    ci.env.insert("CI".to_owned(), "1".to_owned());
    assert!(condition.matches(&ci).unwrap());
}

#[test]
fn an_indirect_on_branch_call_fails_instead_of_answering_false() {
    let err = Condition::parse("let f = on_branch\nf(\"main\")").unwrap_err();
    assert!(
        matches!(&err, ConditionError::Expr(err) if err.message.contains("does not contain key")),
        "{err}"
    );
}

#[test]
fn syntax_error_is_parse_error() {
    assert_parse_err!("on_branch(", ConditionError::Expr(_));
}

#[test]
fn weekday_needs_no_arguments() {
    assert_parse_err!(r#"today.weekday("mon") == 1"#, ConditionError::Expr(_));
}

#[test]
fn bare_literal_in_boolean_position_is_invalid() {
    // Typst compiles `5`; the dry run refuses an expression that is not a bool.
    assert_invalid("5");
}

/// Parse `expr` and evaluate it against the default (all-false/empty)
/// environment.
fn matches_default(expr: &str) -> bool {
    Condition::parse(expr)
        .unwrap()
        .matches(&ConditionEnv::default())
        .unwrap()
}

#[test]
fn bare_boolean_literals_match() {
    assert!(matches_default("true"));
    assert!(!matches_default("false"));
}

#[test]
fn boolean_literals_compose_with_operators() {
    assert!(matches_default("not false"));
    let condition = Condition::parse("true and not tty").unwrap();
    assert!(condition.matches(&env(None, "2026-07-12")).unwrap());
    let mut tty_env = env(None, "2026-07-12");
    tty_env.tty = true;
    assert!(!condition.matches(&tty_env).unwrap());
}

#[test]
fn stdin_tty_reads_its_own_stream() {
    let condition = Condition::parse("not tty or not stdin-tty").unwrap();
    let mut half = env(None, "2026-07-12");
    half.tty = true;
    assert!(
        condition.matches(&half).unwrap(),
        "a terminal on stdout with /dev/null on stdin still verifies"
    );
    let mut full = env(None, "2026-07-12");
    full.tty = true;
    full.stdin_tty = true;
    assert!(
        !condition.matches(&full).unwrap(),
        "a person at a terminal files leniently"
    );
}

#[test]
fn ambient_booleans_are_values_not_functions() {
    assert_parse_err!("stdin-tty(true)", ConditionError::Expr(_));
    assert_parse_err!("tty()", ConditionError::Expr(_));
}

#[test]
fn capitalized_true_is_unknown_identifier_not_a_literal() {
    assert_parse_err!("True", ConditionError::Expr(err) if err.message.contains("unknown variable: True"));
}

#[test]
fn boolean_literal_in_comparison_is_false() {
    assert!(!matches_default("true == false"));
    assert_parse_err!("1 and true", ConditionError::Expr(_));
}

#[test]
fn mixed_type_comparison_is_false() {
    assert!(!holds(r#"today.weekday() == "monday""#, None, "2026-07-13"));
}

#[test]
fn non_boolean_operand_is_an_error() {
    assert_parse_err!("(1 and 1) == 1", ConditionError::Expr(_));
}

#[test]
fn weekday_with_malformed_today_is_invalid_at_match_time() {
    let condition = Condition::parse("today.weekday() == 1").unwrap();
    let err = condition.matches(&env(None, "not-a-date")).unwrap_err();
    assert!(matches!(&err, ConditionError::Expr(_)), "{err}");
}

#[test]
fn unknown_function_is_compile_error() {
    assert_parse_err!(r"foo() == 1", ConditionError::Expr(err) if err.message.contains("foo"));
}

#[test]
fn wrong_arg_count_to_on_branch_is_invalid() {
    assert_parse_err!(r#"on_branch("a", "b")"#, ConditionError::Expr(_));
    assert_parse_err!(r"on_branch()", ConditionError::Expr(_));
}

#[test]
fn non_literal_on_branch_argument_is_invalid() {
    assert_parse_err!(
        "let pattern = \"main\"\non_branch(pattern)",
        ConditionError::Expr(_)
    );
}

// the listing facts

/// Every `ColumnFacts` field set, so a fact reading the wrong one still
/// answers `true` and the per-field tests below are what separate them.
const ALL_FACTS: ColumnFacts = ColumnFacts {
    nonempty: true,
    contested: true,
    named: true,
    blocked: true,
};

/// Whether `expr` holds for a column with only `field` set, the assertion
/// that each fact reads its own field and not a neighbour's.
fn holds_for_only(expr: &str, field: fn(&mut ColumnFacts)) -> bool {
    let mut facts = ColumnFacts::default();
    field(&mut facts);
    Condition::parse(expr)
        .unwrap()
        .matches(&column_env(facts))
        .unwrap()
}

#[test]
fn each_listing_fact_reads_its_own_field() {
    assert!(holds_for_only("not column.empty", |f| f.nonempty = true));
    assert!(holds_for_only("column.contested", |f| f.contested = true));
    assert!(holds_for_only("column.named", |f| f.named = true));
    assert!(holds_for_only("column.blocked", |f| f.blocked = true));
    // The negative half: a fact must not answer off a sibling's field.
    assert!(!holds_for_only("not column.empty", |f| f.contested = true));
    assert!(!holds_for_only("column.contested", |f| f.named = true));
    assert!(!holds_for_only("column.named", |f| f.blocked = true));
    assert!(!holds_for_only("column.blocked", |f| f.nonempty = true));
}

#[test]
fn listing_facts_are_false_by_default_and_empty_is_true() {
    // The answer an `[[ls.rules]]` condition gets: that cascade resolves no
    // column, so there is no cell text and `column.empty` is true.
    assert!(matches_default("column.empty"));
    for expr in ["column.contested", "column.named", "column.blocked"] {
        let condition = Condition::parse(expr).unwrap();
        assert!(
            !condition.matches(&ConditionEnv::default()).unwrap(),
            "{expr} must be false with no column resolved"
        );
    }
}

#[test]
fn listing_facts_compose_with_the_ambient_ones() {
    let condition = Condition::parse("not column.empty and not column.named and not tty").unwrap();
    assert!(
        condition
            .matches(&column_env(ColumnFacts {
                named: false,
                ..ALL_FACTS
            }))
            .unwrap()
    );
    assert!(!condition.matches(&column_env(ALL_FACTS)).unwrap());
}

#[test]
fn listing_facts_take_no_arguments() {
    assert_parse_err!("column.empty(1)", ConditionError::Expr(_));
    assert_parse_err!(r#"column.named("file")"#, ConditionError::Expr(_));
}

#[test]
fn listing_facts_compare_false_rather_than_error() {
    assert!(!matches_default("column.empty == 1"));
    assert!(!matches_default(r#""x" == column.blocked"#));
}

/// The dry run against [`ConditionEnv::probe`] makes a typo fail at config
/// load. A fact that silently never matches is indistinguishable from a column
/// nobody meant to show.
#[test]
fn a_misspelled_listing_fact_is_a_load_time_error() {
    assert_parse_err!("column.emtpy", ConditionError::Expr(err) if err.message.contains("emtpy"));
}

/// Every name in the registry compiles in a boolean shape, and a name outside
/// it does not. `mt _cli --json` carries this table for the docs to render the
/// names the compiler accepts.
#[test]
fn every_registered_name_dispatches() {
    for f in super::functions() {
        let expr = match (f.kind, f.arity.min) {
            (ConditionKind::Bool, 0) => f.name.to_owned(),
            (ConditionKind::Bool, _) => format!(r#"{}("main")"#, f.name),
            (ConditionKind::Value, _) => format!(r#"repr({}) == "x""#, f.name),
        };
        Condition::parse(&expr)
            .unwrap_or_else(|err| panic!("{} is in FUNCTIONS but does not compile: {err}", f.name));
    }
    let err = Condition::parse("nope()").unwrap_err();
    assert!(matches!(err, ConditionError::Expr(_)), "{err}");
}

/// The `const fn` builders run at compile time, so only a runtime call covers
/// them. This one also pins what each helper means.
#[test]
fn the_table_helpers_build_a_row() {
    let predicate = super::bool0("tty");
    assert_eq!(predicate.kind, ConditionKind::Bool);
    assert_eq!(predicate.arity, super::exactly(0));
    let value = super::value0("today");
    assert_eq!(value.kind, ConditionKind::Value);
    assert_eq!(value.arity, super::exactly(0));
    let one = super::cond("on_branch", super::exactly(1), ConditionKind::Bool);
    assert_eq!(one.arity.max, Some(1));
}
