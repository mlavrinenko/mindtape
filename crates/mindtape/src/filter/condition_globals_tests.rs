#![allow(clippy::unwrap_used)]

use crate::config::Config;
use crate::expr::record_keys;
use crate::filter::condition_env::ColumnFacts;

use super::{Condition, ConditionEnv, ConditionError};

/// Parse `expr` and evaluate it against a branch and the fixed probe date.
fn holds(expr: &str, branch: Option<&str>) -> bool {
    let env = ConditionEnv {
        branch: branch.map(str::to_owned),
        today: "2026-07-12".to_owned(),
        ..ConditionEnv::default()
    };
    Condition::parse(expr).unwrap().matches(&env).unwrap()
}

/// An environment carrying `pairs` as process environment variables.
fn env_with(pairs: &[(&str, &str)]) -> ConditionEnv {
    let mut env = ConditionEnv {
        today: "2026-07-12".to_owned(),
        ..ConditionEnv::default()
    };
    for (key, value) in pairs {
        env.env.insert((*key).to_owned(), (*value).to_owned());
    }
    env
}

/// The expression error of parsing `expr`, which must fail statically.
fn parse_error(expr: &str) -> ConditionError {
    Condition::parse(expr).unwrap_err()
}

#[test]
fn task_fields_sharing_a_typst_global_stay_unknown() {
    for expr in ["path", "start", "title"] {
        let err = parse_error(expr);
        assert!(
            matches!(&err, ConditionError::Expr(err) if err.message.contains("unknown variable:")),
            "{err}"
        );
    }
    let err = parse_error("branchh");
    assert!(
        matches!(&err, ConditionError::Expr(err) if err.hint.as_deref() == Some("did you mean branch?")),
        "{err}"
    );
}

#[test]
fn every_task_record_root_is_rejected_live_and_dead() {
    for field in record_keys(&Config::default()) {
        for expr in [field.to_owned(), format!("tty and {field}")] {
            let err = parse_error(&expr);
            assert!(
                matches!(
                    &err,
                    ConditionError::Expr(err)
                        if err.message.contains(&format!("unknown variable: {field}"))
                ),
                "{expr}: {err}"
            );
        }
    }
}

#[test]
fn standard_typst_globals_run_in_conditions() {
    let folded = r#"branch != none and lower(branch).contains("release")"#;
    assert!(holds(folded, Some("Release/1.0")));
    assert!(!holds(folded, Some("main")));
    assert!(!holds(folded, None));
    let pattern = r#"branch != none and branch.contains(regex("^release/"))"#;
    assert!(holds(pattern, Some("release/1.0")));
    assert!(!holds(pattern, Some("main")));
}

#[test]
fn closure_and_loop_bindings_are_in_scope() {
    let any_ci = r#"env.values().any(v => v == "CI")"#;
    let condition = Condition::parse(any_ci).unwrap();
    assert!(condition.matches(&env_with(&[("CI", "CI")])).unwrap());
    assert!(!condition.matches(&env_with(&[("MODE", "review")])).unwrap());

    let named_default = "let f(x, y: 1) = x + y > 1\nf(1)";
    assert!(holds(named_default, None));

    let looped =
        "{ for (k, v) in env { let pair = k + v; let used = pair.len() > 0; }; env.len() > 0 }";
    let condition = Condition::parse(looped).unwrap();
    assert!(condition.matches(&env_with(&[("CI", "1")])).unwrap());
    assert!(!condition.matches(&env_with(&[])).unwrap());
}

#[test]
fn assignment_inside_a_condition_loop_walks_locals() {
    let expr =
        "{ let seen = false; for v in env.values() { if v == \"CI\" { seen = true } }; seen }";
    let condition = Condition::parse(expr).unwrap();
    assert!(condition.matches(&env_with(&[("CI", "CI")])).unwrap());
    assert!(!condition.matches(&env_with(&[("MODE", "review")])).unwrap());
}

#[test]
fn column_bad_keys_stay_rejected() {
    let err = parse_error("column.emtpy");
    assert!(
        matches!(
            &err,
            ConditionError::Expr(err)
                if err.message == "unknown variable: column.emtpy"
                    && err.hint.as_deref() == Some("did you mean empty?")
        ),
        "{err}"
    );
    let err = parse_error("not column.empty and column.bogus");
    assert!(
        matches!(&err, ConditionError::Expr(err) if err.message == "unknown variable: column.bogus"),
        "{err}"
    );
}

/// The hint of the static error parsing `expr` reports, or `None`.
fn hint(expr: &str) -> Option<String> {
    match parse_error(expr) {
        ConditionError::Expr(err) => err.hint,
        other => panic!("{expr}: {other}"),
    }
}

#[test]
fn hints_prefer_condition_names_over_globals() {
    assert_eq!(hint("branchh").as_deref(), Some("did you mean branch?"));
    assert_eq!(hint("ttyy").as_deref(), Some("did you mean tty?"));
    assert_eq!(hint("lowerr").as_deref(), Some("did you mean lower?"));
    for word in ["ready", "blocked", "start"] {
        assert_eq!(hint(word), None, "{word}");
    }
}

#[test]
fn column_facts_are_readable_inside_a_closure() {
    let condition = Condition::parse("env.values().any(v => column.empty and v == \"1\")").unwrap();
    let mut env = env_with(&[("x", "1")]);
    env.column = ColumnFacts::default();
    assert!(condition.matches(&env).unwrap());
}
