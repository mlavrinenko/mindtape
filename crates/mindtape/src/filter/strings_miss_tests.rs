//! `in_dict()`'s miss explanation on the old-language path. These cases keep
//! the diagnostic a rule reports until `delete-evalexpr`. The native Typst
//! spelling `word in verbs` has no walk to explain.
#![allow(clippy::unwrap_used)]

use typst_harvest::HVal;

use crate::config::Config;
use crate::filter::{DictMiss, Filter, FilterError};
use crate::model::Task;
use crate::parse_config;

fn titled(title: &str) -> Task {
    Task {
        id: "add-auth".to_owned(),
        title: title.to_owned(),
        ..Task::default()
    }
}

fn cased_config() -> Config {
    parse_config(
        "[dicts.verbs]\nvalues = [\"add\", \"wire\"]\n\n\
         [dicts.strict]\nvalues = [\"add\"]\ncase = \"exact\"\n",
    )
    .unwrap()
}

fn miss(expr: &str, title: &str) -> Option<DictMiss> {
    Filter::parse(expr)
        .unwrap()
        .dict_miss(&titled(title), &cased_config())
}

fn verbs_miss(word: &str, nearest: &[&str]) -> DictMiss {
    DictMiss {
        dict: "verbs".to_owned(),
        word: word.to_owned(),
        nearest: nearest.iter().map(|entry| (*entry).to_owned()).collect(),
    }
}

const VERB_FIRST: &str = "in_dict(\"verbs\", word(title, 1))";

#[test]
fn a_miss_names_the_dict_the_word_as_written_and_the_nearest_entries() {
    assert_eq!(
        miss(VERB_FIRST, "Ad auth"),
        Some(verbs_miss("Ad", &["add"]))
    );
    assert_eq!(
        miss(VERB_FIRST, "Zzyzx auth"),
        Some(verbs_miss("Zzyzx", &[]))
    );
}

#[test]
fn a_hit_or_a_missing_word_is_no_miss() {
    assert_eq!(miss(VERB_FIRST, "Add auth"), None);
    assert_eq!(miss("in_dict(\"verbs\", word(title, 9))", "Ad auth"), None);
    assert_eq!(miss("", "Ad auth"), None);
}

#[test]
fn an_exact_miss_keeps_the_case_of_the_word() {
    let found = miss("in_dict(\"strict\", word(title, 1))", "Add auth").unwrap();
    assert_eq!(
        (found.dict.as_str(), found.word.as_str()),
        ("strict", "Add")
    );
    assert_eq!(found.nearest, ["add"]);
}

#[test]
fn and_or_and_parentheses_reach_the_call() {
    let expected = Some(verbs_miss("Ad", &["add"]));
    for expr in [
        "has(title) && in_dict(\"verbs\", word(title, 1))",
        "matches(title, \"^x\") || in_dict(\"verbs\", word(title, 1))",
        "(in_dict(\"verbs\", word(title, 1)))",
    ] {
        assert_eq!(miss(expr, "Ad auth"), expected, "{expr}");
    }
}

#[test]
fn a_negated_nested_or_other_call_explains_nothing() {
    for expr in [
        "!in_dict(\"verbs\", word(title, 1))",
        "count(in_dict(\"verbs\", word(title, 1))) > 0",
        "in_view(\"verbed\")",
        "contains(\"verbs\", title)",
    ] {
        assert_eq!(miss(expr, "Ad auth"), None, "{expr}");
    }
}

#[test]
fn the_first_miss_in_reading_order_wins() {
    let found = miss(
        "in_dict(\"strict\", word(title, 1)) || in_dict(\"verbs\", word(title, 1))",
        "Ad auth",
    );
    assert_eq!(found.unwrap().dict, "strict");
}

#[test]
fn a_boolean_field_in_string_position_errors() {
    let cfg = parse_config("[tasks.fields.x-approved]\ntype = \"boolean\"\n").unwrap();
    let mut task = titled("Add auth");
    task.extras
        .insert("x-approved".to_owned(), HVal::Bool(true));
    let got = Filter::parse("matches(x-approved, \"t\")")
        .unwrap()
        .matches(&task, &cfg)
        .unwrap_err();
    assert!(
        matches!(&got, FilterError::Invalid(msg) if msg.contains("is a boolean")),
        "{got:?}"
    );
}
