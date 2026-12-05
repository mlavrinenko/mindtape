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
/// left at its default, since the four column predicates read nothing else.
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
    assert!(holds(r#"env("MODE") == """#, None, "2026-07-12"));
}

#[test]
fn value_may_appear_on_either_side_of_a_comparison() {
    // `env(...)` reading a set variable, checked with the value leading and
    // trailing the comparison — filter/mod.rs only ever allows a field on the
    // left, condition.rs is symmetric.
    let reviewing = env_with_mode("review");
    let exprs = [r#"env("MODE") == "review""#, r#""review" == env("MODE")"#];
    for expr in exprs {
        assert!(Condition::parse(expr).unwrap().matches(&reviewing).unwrap());
    }
}

#[test]
fn weekday_compares_numerically() {
    // 2026-07-12 is a Sunday -> weekday 7.
    assert!(holds("weekday() == 7", None, "2026-07-12"));
    assert!(holds("weekday() >= 6", None, "2026-07-12"));
    assert!(holds("weekday() == 1", None, "2026-07-13"));
}

#[test]
fn now_compares_iso_dates() {
    assert!(holds(r#"now() >= "2026-07-01""#, None, "2026-07-12"));
    assert!(!holds(r#"now() >= "2026-07-01""#, None, "2026-06-01"));
}

#[test]
fn and_or_not_combine_predicates() {
    assert!(!holds(
        r#"on_branch("main") && weekday() <= 5"#,
        Some("main"),
        "2026-07-12"
    ));
    assert!(holds(
        r#"on_branch("main") || weekday() >= 6"#,
        Some("dev"),
        "2026-07-12"
    ));
    assert!(holds(r#"!on_branch("main")"#, Some("dev"), "2026-07-12"));
}

#[test]
fn task_field_identifier_is_load_time_error() {
    // A bare identifier is a task-field mistake whether it's a comparison
    // operand (`resolve_value`'s arm) or lands straight in boolean position
    // with no comparison at all (`eval_bool`'s own arm) — both routes should
    // read alike to a caller.
    assert_parse_err!("priority > 5", ConditionError::TaskField(name) if name == "priority");
    assert_parse_err!("priority", ConditionError::TaskField(name) if name == "priority");
}

#[test]
fn unknown_predicate_is_load_time_error() {
    assert_parse_err!(r"ready()", ConditionError::UnknownPredicate(_));
}

#[test]
fn bare_value_function_is_not_boolean() {
    assert_invalid(r#"env("MODE")"#);
}

#[test]
fn on_branch_in_comparison_is_invalid() {
    assert_invalid(r#"on_branch("main") == "main""#);
}

#[test]
fn malformed_glob_is_load_time_error() {
    assert_invalid(r#"on_branch("[")"#);
}

#[test]
fn syntax_error_is_parse_error() {
    assert_parse_err!("on_branch(", ConditionError::Parse(_));
}

#[test]
fn weekday_needs_no_arguments() {
    assert_invalid(r#"weekday("mon") == 1"#);
}

#[test]
fn bare_literal_in_boolean_position_is_unsupported() {
    assert_parse_err!("5", ConditionError::Unsupported(_));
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
    assert!(matches_default("!false"));
    let condition = Condition::parse("true && !tty()").unwrap();
    assert!(condition.matches(&env(None, "2026-07-12")).unwrap());
    let mut tty_env = env(None, "2026-07-12");
    tty_env.tty = true;
    assert!(!condition.matches(&tty_env).unwrap());
}

#[test]
fn stdin_tty_reads_its_own_stream() {
    let condition = Condition::parse("!tty() || !stdin_tty()").unwrap();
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
fn stdin_tty_takes_no_arguments() {
    assert_invalid("stdin_tty(true)");
}

#[test]
fn capitalized_true_is_unknown_identifier_not_a_literal() {
    assert_parse_err!("True", ConditionError::TaskField(name) if name == "True");
}

#[test]
fn boolean_literal_in_comparison_is_invalid() {
    assert_invalid(r#"env("MODE") == true"#);
    assert_invalid("true == false");
}

#[test]
fn mixed_type_comparison_falls_back_to_string_ordering() {
    // `weekday()` yields a number; compared against a non-numeric string
    // literal neither side is coerced — both display as text and compare
    // lexically, so a numeric weekday never accidentally equals a word.
    assert!(!holds(r#"weekday() == "monday""#, None, "2026-07-13"));
}

#[test]
fn non_value_node_as_comparison_operand_is_invalid() {
    // A parenthesized boolean sub-expression used where a value is expected —
    // `resolve_value` rejects any operator it does not already special-case.
    assert_invalid("(1 && 1) == 1");
}

#[test]
fn weekday_with_malformed_today_is_invalid_at_match_time() {
    // `Condition::parse`'s dry-run always probes with a valid placeholder
    // date, so a malformed `today` can only surface later, at `matches`.
    let condition = Condition::parse("weekday() == 1").unwrap();
    let err = condition.matches(&env(None, "not-a-date")).unwrap_err();
    assert!(
        matches!(&err, ConditionError::Invalid(msg) if msg.contains("can't read the date")),
        "{err}"
    );
}

#[test]
fn unknown_function_in_value_position_is_unknown_predicate() {
    // Distinct from `unknown_predicate_is_load_time_error`: that one is an
    // unknown call in boolean position (`predicate`'s arm); this one is an
    // unknown call used as a comparison operand (`resolve_function`'s arm).
    assert_parse_err!(r"foo() == 1", ConditionError::UnknownPredicate(name) if name == "foo");
}

#[test]
fn wrong_arg_count_to_on_branch_is_invalid() {
    assert_invalid(r#"on_branch("a", "b")"#);
}

#[test]
fn binary_op_with_wrong_arity_is_invalid_at_match_time() {
    // `evalexpr`'s parser always gives `&&`/`||` exactly two operands, so the
    // wrong-arity arm of `binary` is only reachable on a tree built by hand —
    // the same route `Condition::matches` documents for errors that `parse`'s
    // dry-run cannot see. Mutate a parsed tree: drop one of `And`'s operands.
    let mut tree = evalexpr::build_operator_tree("true && true").unwrap();
    let mut and = tree.children_mut().pop().unwrap();
    and.children_mut().pop();
    let condition = Condition { tree: Some(and) };
    let err = condition.matches(&env(None, "2026-07-12")).unwrap_err();
    assert!(
        matches!(&err, ConditionError::Invalid(msg) if msg.contains("incomplete")),
        "{err}"
    );
}

// the listing predicates

/// Every `ColumnFacts` field set, so a predicate reading the wrong one still
/// answers `true` and the per-field tests below are what separate them.
const ALL_FACTS: ColumnFacts = ColumnFacts {
    nonempty: true,
    contested: true,
    named: true,
    blocked: true,
};

/// Whether `expr` holds for a column with only `field` set, the assertion
/// that each predicate reads its own fact and not a neighbour's.
fn holds_for_only(expr: &str, field: fn(&mut ColumnFacts)) -> bool {
    let mut facts = ColumnFacts::default();
    field(&mut facts);
    Condition::parse(expr)
        .unwrap()
        .matches(&column_env(facts))
        .unwrap()
}

#[test]
fn each_listing_predicate_reads_its_own_fact() {
    assert!(holds_for_only("nonempty()", |f| f.nonempty = true));
    assert!(holds_for_only("contested()", |f| f.contested = true));
    assert!(holds_for_only("named()", |f| f.named = true));
    assert!(holds_for_only("blocked()", |f| f.blocked = true));
    // The negative half: a predicate must not answer off a sibling's fact.
    assert!(!holds_for_only("nonempty()", |f| f.contested = true));
    assert!(!holds_for_only("contested()", |f| f.named = true));
    assert!(!holds_for_only("named()", |f| f.blocked = true));
    assert!(!holds_for_only("blocked()", |f| f.nonempty = true));
}

#[test]
fn listing_predicates_are_false_by_default() {
    // The answer an `[[ls.rules]]` condition gets: that cascade resolves no
    // column, so there is no fact to report and the default stands.
    for expr in ["nonempty()", "contested()", "named()", "blocked()"] {
        let condition = Condition::parse(expr).unwrap();
        assert!(
            !condition.matches(&ConditionEnv::default()).unwrap(),
            "{expr} must be false with no column resolved"
        );
    }
}

#[test]
fn listing_predicates_compose_with_the_ambient_ones() {
    let condition = Condition::parse("nonempty() && !named() && !tty()").unwrap();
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
fn listing_predicates_take_no_arguments() {
    assert_invalid("nonempty(1)");
    assert_invalid(r#"named("file")"#);
}

#[test]
fn listing_predicates_are_not_comparison_operands() {
    // Boolean like `tty()`: they are written bare, never against a value.
    assert_invalid("nonempty() == 1");
    assert_invalid(r#""x" == blocked()"#);
}

/// Dry-running against [`ConditionEnv::probe`] makes a typo fail at config
/// load. A predicate that silently never matches is indistinguishable from a
/// column nobody meant to show.
#[test]
fn a_misspelled_listing_predicate_is_a_load_time_error() {
    assert_parse_err!("nonemtpy()", ConditionError::UnknownPredicate(name) if name == "nonemtpy");
}

/// Every name in the registry parses, and a name outside it does not. The two
/// `match` arms in `predicate` and `resolve_function` are the only dispatch, so
/// this is what holds them to `FUNCTIONS`.
#[test]
fn every_registered_name_dispatches() {
    for f in super::functions() {
        let expr = match (f.kind, f.arity.min) {
            (ConditionKind::Bool, 0) => format!("{}()", f.name),
            (ConditionKind::Bool, _) => format!("{}(\"main\")", f.name),
            (ConditionKind::Value, 0) => format!("{}() == \"x\"", f.name),
            (ConditionKind::Value, _) => format!("{}(\"X\") == \"x\"", f.name),
        };
        Condition::parse(&expr).unwrap_or_else(|err| {
            panic!("{} is in FUNCTIONS but does not dispatch: {err}", f.name)
        });
    }
    let err = Condition::parse("nope()").unwrap_err();
    assert!(matches!(err, ConditionError::UnknownPredicate(_)), "{err}");
}

/// The three `const fn` builders run at compile time, so only a runtime call
/// covers them. This one also pins what each helper means.
#[test]
fn the_table_helpers_build_a_row() {
    let predicate = super::bool0("tty");
    assert_eq!(predicate.kind, ConditionKind::Bool);
    assert_eq!(predicate.arity, super::exactly(0));
    let value = super::value0("now");
    assert_eq!(value.kind, ConditionKind::Value);
    assert_eq!(value.arity, super::exactly(0));
    let one = super::cond("env", super::exactly(1), ConditionKind::Value);
    assert_eq!(one.arity.max, Some(1));
}
