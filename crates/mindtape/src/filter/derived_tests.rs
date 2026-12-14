#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use crate::config::{Atom, CollectorSpec, Config, RegexQuery, SectionSpec, Shape};
use crate::filter::Filter;
use crate::model::Task;

/// A derived list and a derived record, the two shapes a collector returns.
pub(super) fn config() -> Config {
    let mut config = Config::default();
    config.tasks.collectors.push(CollectorSpec {
        name: "changes".to_owned(),
        when: None,
        query: crate::config::CollectorQuery::Regex(RegexQuery {
            section: SectionSpec::Name("Changes".to_owned()),
            pattern: "x".to_owned(),
            group: None,
        }),
        returns: Shape::list(Shape::atom(Atom::Path)),
        display: Vec::new(),
        root: None,
    });
    config.tasks.collectors.push(CollectorSpec {
        name: "summary".to_owned(),
        when: None,
        query: crate::config::CollectorQuery::Regex(RegexQuery {
            section: SectionSpec::Name("Changes".to_owned()),
            pattern: "x".to_owned(),
            group: None,
        }),
        returns: Shape::record(BTreeMap::from([
            ("count".to_owned(), Shape::atom(Atom::Number)),
            ("name".to_owned(), Shape::atom(Atom::String)),
        ])),
        display: Vec::new(),
        root: None,
    });
    config
}

pub(super) fn subject_with(derived: BTreeMap<String, HVal>) -> Task {
    Task {
        id: "t".to_owned(),
        derived,
        ..Task::default()
    }
}

pub(super) fn changes(paths: &[&str]) -> BTreeMap<String, HVal> {
    BTreeMap::from([(
        "changes".to_owned(),
        HVal::Array(
            paths
                .iter()
                .map(|path| HVal::Str((*path).to_owned()))
                .collect(),
        ),
    )])
}

/// A task carrying one collected path, the fixture the refusal tests share.
fn one_change() -> Task {
    subject_with(changes(&["src/a.rs"]))
}

pub(super) fn matches(
    filter: &str,
    task: &Task,
    config: &Config,
) -> Result<bool, crate::FilterError> {
    Filter::parse(filter).unwrap().matches(task, config)
}

#[test]
fn len_reads_tags_a_derived_list_and_a_missing_field() {
    let config = config();
    let mut subject = subject_with(changes(&["src/a.rs", "src/b.rs"]));
    subject.tags = vec!["backend".to_owned()];
    assert!(matches("tags.len() == 1", &subject, &config).unwrap());
    assert!(matches("derived.changes.len() == 2", &subject, &config).unwrap());
    let empty = subject_with(BTreeMap::new());
    assert!(matches("derived.changes == none", &empty, &config).unwrap());
    assert!(matches("not has(derived.changes)", &empty, &config).unwrap());
}

#[test]
fn the_len_word_refuses_a_non_list_and_a_wrong_arity() {
    let config = config();
    let subject = one_change();
    assert!(matches("len(title) == 0 and true", &subject, &config).is_err());
    assert!(matches("len(\"x\") == 0 and true", &subject, &config).is_err());
    assert!(matches("len() == 0 and true", &subject, &config).is_err());
}

/// Typst's own `.len()` reads a string. The refusal above belongs to the
/// prelude's `len()` word rather than to every `.len()`.
#[test]
fn a_string_len_is_typst_not_the_len_word() {
    let config = config();
    let subject = one_change();
    assert!(matches("title.len() == 0", &subject, &config).unwrap());
}

#[test]
fn count_paths_reads_none_one_and_many_sets() {
    let config = crate::parse_config(
        r#"
[[tasks.collectors]]
name = "changes"
query = { section = "Changes", pattern = "x" }
returns = { type = "array", items = "path" }

[dicts.source]
case = "exact"
values = ["src/**"]
"#,
    )
    .unwrap();
    let subject = subject_with(changes(&[
        "./src/a.rs",
        "src/a.rs",
        "src\\\\b.rs",
        "docs/c.md",
        "../src/d.rs",
    ]));
    assert!(
        matches(
            "count_paths(derived.changes) == 4 and true",
            &subject,
            &config
        )
        .unwrap()
    );
    assert!(
        matches(
            "count_paths(derived.changes, \"@source\") == 2 and true",
            &subject,
            &config
        )
        .unwrap()
    );
    assert!(
        matches(
            "count_paths(derived.changes, \"docs/**\") == 1 and true",
            &subject,
            &config
        )
        .unwrap()
    );
}

#[test]
fn count_paths_reads_zero_for_a_missing_field() {
    let config = config();
    let subject = subject_with(BTreeMap::new());
    assert!(
        matches(
            "count_paths(derived.changes) == 0 and true",
            &subject,
            &config
        )
        .unwrap()
    );
}

#[test]
fn count_paths_refuses_a_non_path_field_and_a_bad_argument() {
    let config = config();
    let subject = one_change();
    assert!(
        matches(
            "count_paths(derived.summary) == 0 and true",
            &subject,
            &config
        )
        .is_err()
    );
    assert!(matches("count_paths(derived.nope) == 0 and true", &subject, &config).is_err());
    assert!(matches("count_paths(\"x\") == 0 and true", &subject, &config).is_err());
    assert!(matches("count_paths() == 0 and true", &subject, &config).is_err());
    assert!(
        matches(
            "count_paths(derived.changes, other) == 0 and true",
            &subject,
            &config
        )
        .is_err()
    );
}

#[test]
fn has_reads_a_list_a_record_a_scalar_and_a_missing_field() {
    let config = config();
    let mut subject = one_change();
    subject.derived.insert(
        "summary".to_owned(),
        HVal::Dict(BTreeMap::from([
            ("count".to_owned(), HVal::Int(2)),
            ("name".to_owned(), HVal::Str("x".to_owned())),
        ])),
    );
    assert!(
        matches(
            "has(derived.changes, \"src/a.rs\") and true",
            &subject,
            &config
        )
        .unwrap()
    );
    assert!(
        matches(
            "has(derived.summary, \"count\") and true",
            &subject,
            &config
        )
        .unwrap()
    );
    assert!(matches("has(derived.summary.count) and true", &subject, &config).unwrap());
    assert!(matches("has(derived.missing) and true", &subject, &config).is_err());
    let gated = subject_with(BTreeMap::new());
    assert!(!matches("has(derived.changes) and true", &gated, &config).unwrap());
}

/// A collector name the record binds reads the same entry as `derived.<name>`.
#[test]
fn a_bare_collector_name_reads_the_derived_entry() {
    let config = config();
    let subject = one_change();
    assert!(matches("changes.len() == 1", &subject, &config).unwrap());
    assert!(matches("has(changes, \"src/a.rs\") and true", &subject, &config).unwrap());
}

#[test]
fn a_derived_name_is_a_term() {
    let config = config();
    assert!(Filter::names_term("derived.changes", &config));
    assert!(!Filter::names_term("derived.nope", &config));
}
