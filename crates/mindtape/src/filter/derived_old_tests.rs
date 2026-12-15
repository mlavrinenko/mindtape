//! The old-language diagnostics over derived names, kept until
//! `delete-evalexpr`: a record has no comparable value, and an undeclared
//! `derived.<name>` fails by name. The native Typst spelling in
//! `derived_tests.rs` reads `derived.summary.count` and a bare collector name.

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::Filter;
use super::derived_tests::{config, subject_with};
use crate::config::Config;
use crate::model::Task;

fn matches(filter: &str, task: &Task, config: &Config) -> Result<bool, crate::FilterError> {
    Filter::parse_old(filter).unwrap().matches(task, config)
}

#[test]
fn comparing_a_record_fails() {
    let config = config();
    let mut subject = subject_with(BTreeMap::new());
    subject.derived.insert(
        "summary".to_owned(),
        HVal::Dict(BTreeMap::from([("count".to_owned(), HVal::Int(2))])),
    );
    let err = matches("derived.summary == \"x\"", &subject, &config).unwrap_err();
    assert!(err.to_string().contains("use `.len()`"), "{err}");
    assert!(matches("derived.summary.count == 2", &subject, &config).unwrap());
}

#[test]
fn a_required_filter_naming_an_undeclared_derived_field_fails_once() {
    let config =
        crate::parse_config("[tasks.fields.x-team]\nrequired = 'derived.nope == \"x\"'\n").unwrap();
    let problem = config.validate().unwrap_err();
    assert_eq!(problem.text.lines().count(), 1, "{problem}");
    assert!(
        problem
            .text
            .starts_with("tasks.fields.x-team.required: unknown derived field: derived.nope"),
        "{problem}"
    );
}
