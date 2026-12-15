#![allow(clippy::unwrap_used)]
// The legacy tests exercise a temporary module that the commit-record
// migration deletes, so clones against durable tests are intentional.
// jscpd:ignore-start

use typst_harvest::HVal;

use super::*;
use crate::filter::{Filter, Readiness};
use crate::parse_config;

fn config() -> Config {
    parse_config(
        "[dicts.verbs]\nvalues = [\"fix\", \"add\"]\n\n\
         [tasks.fields.x-flag]\ntype = \"boolean\"\n\n\
         [tasks.fields.x-count]\ntype = \"integer\"\n\n\
         [tasks.fields.x-list]\ntype = { type = \"array\", items = \"string\" }\n\n\
         [tasks.fields.x-record]\ntype = { type = \"object\", properties = { key = \"string\" } }\n",
    )
    .unwrap()
}

fn task() -> Task {
    let mut task = Task {
        id: "fix-login".to_owned(),
        title: "Fix: login bug".to_owned(),
        body: "Fix body".to_owned(),
        tags: vec!["backend".to_owned()],
        topo: 8,
        ..Task::default()
    };
    task.extras.insert("x-flag".to_owned(), HVal::Bool(true));
    task.extras.insert(
        "x-list".to_owned(),
        HVal::Array(vec![HVal::Str("a".to_owned())]),
    );
    task.extras.insert(
        "x-record".to_owned(),
        HVal::Dict(std::collections::BTreeMap::from([(
            "key".to_owned(),
            HVal::Str("value".to_owned()),
        )])),
    );
    task
}

fn eval_with(
    expr: &str,
    task: &Task,
    config: &Config,
    old: Option<&Task>,
) -> Result<bool, FilterError> {
    let readiness = Readiness::empty();
    let mut ctx = Ctx::in_state(task, config, &readiness, true, false);
    ctx.old = old;
    let filter = Filter::parse_old(expr).unwrap();
    crate::filter::eval_bool(filter.tree.as_ref().unwrap(), &ctx)
}

fn eval(expr: &str) -> Result<bool, FilterError> {
    let task = task();
    eval_with(expr, &task, &config(), None)
}

fn holds(expr: &str) -> bool {
    eval(expr).unwrap()
}

fn fails(expr: &str, needle: &str) {
    let err = eval(expr).unwrap_err();
    assert!(err.to_string().contains(needle), "{expr}: {err}");
}

#[test]
fn retired_predicates_evaluate_for_a_task_scope_rule() {
    for expr in [
        "has(title)",
        "has(tags, \"backend\")",
        "miss(start)",
        "has_tag(\"backend\")",
        "contains(\"login\")",
        "contains(\"fix\", title)",
        "contains(\"8\", topo)",
        "starts_with(\"fix\", title)",
        "matches(title, \"^Fix\")",
        "matches(body, \"^Fix\")",
        "matches(\"literal\", \"^lit\")",
        "matches(word(title, 1), \"^Fix$\")",
        "in_dict(\"verbs\", word(title, 1))",
        "in_dict(\"verbs\", \"fix\")",
        "len(tags) <= 2",
        "len(x-list) <= 2",
        "len(start) <= 1",
    ] {
        assert!(holds(expr), "{expr}");
    }
    for expr in [
        "has(estimate)",
        "miss(title)",
        "has_tag(\"other\")",
        "has_link(\"depends-on\")",
        "contains(\"absent\")",
        "matches(title, \"nomatch\")",
        "matches(word(start, 1), \"x\")",
        "matches(word(title, 8), \"x\")",
        "len(tags) <= 0",
    ] {
        assert!(!holds(expr), "{expr}");
    }
}

#[test]
fn retired_predicate_refusals_keep_their_old_messages() {
    for (expr, needle) in [
        ("miss(bogus)", "bogus"),
        ("contains()", "contains() needs"),
        ("contains(\"x\", bogus)", "bogus"),
        (
            "starts_with(title, \"Fix\")",
            "starts_with() takes the text first",
        ),
        (
            "starts_with(\"Fix\", 1)",
            "starts_with() takes one field second",
        ),
        ("starts_with(\"Fix\", bogus)", "starts_with() reads a field"),
        ("starts_with(\"8\", topo)", "not text"),
        ("matches(title, title)", "pattern second"),
        ("matches(title, \"(\")", "bad regex"),
        ("matches(links, \"x\")", "not text"),
        ("matches(topo, \"8\")", "is a number"),
        ("matches(x-flag, \"true\")", "is a boolean"),
        ("matches(title == title, \"x\")", "expected a string"),
        (
            "matches(contains(\"fix\"), \"x\")",
            "is a condition, not text",
        ),
        ("in_dict(verbs, \"fix\")", "dictionary name first"),
        ("in_dict(\"nosuch\", \"fix\")", "unknown dict"),
        ("matches(word(title), \"x\")", "takes two arguments"),
        ("matches(word(title, 0), \"x\")", "counts from 1"),
        ("word(title, 1)", "gives text, not a condition"),
        ("len(tags)", "is a number, not a condition"),
        ("count(terminal)", "is a number, not a condition"),
        ("len() <= 2", "needs one field"),
        ("len(topo) <= 1", "reads a list field"),
        ("bogus(1)", "unknown function"),
        ("links == \"x\"", "a comparison reads a scalar"),
        ("has(links, \"x\")", "not text"),
        ("x-record == \"x\"", "holds a dict"),
        ("x-missing == \"x\"", "undeclared x-field"),
    ] {
        fails(expr, needle);
    }
}

#[test]
fn old_reads_text_and_refuses_other_shapes_in_a_legacy_rule() {
    let config = config();
    let current = task();
    let mut before = task();
    before.title = "Add login".to_owned();
    before.extras.insert("x-count".to_owned(), HVal::Int(3));
    assert!(
        eval_with(
            "matches(old(\"title\"), \"^Add\")",
            &current,
            &config,
            Some(&before)
        )
        .unwrap()
    );
    assert!(
        !eval_with(
            "matches(old(\"start\"), \"^x\")",
            &current,
            &config,
            Some(&before)
        )
        .unwrap()
    );
    for (expr, needle) in [
        ("matches(old(\"x-count\"), \"3\")", "number"),
        ("matches(old(\"x-flag\"), \"true\")", "boolean"),
    ] {
        let err = eval_with(expr, &current, &config, Some(&before)).unwrap_err();
        assert!(err.to_string().contains(needle), "{expr}: {err}");
    }
}

#[test]
fn a_punctuation_only_word_reads_no_word() {
    let mut task = task();
    task.title = "—".to_owned();
    let config = config();
    assert!(!eval_with("matches(word(title, 1), \"x\")", &task, &config, None).unwrap());
    assert_eq!(nth_word("", 1), None);
    assert_eq!(nth_word("—", 1), None);
    assert_eq!(nth_word("Fix: bug", 1).as_deref(), Some("Fix"));
}
// jscpd:ignore-end
