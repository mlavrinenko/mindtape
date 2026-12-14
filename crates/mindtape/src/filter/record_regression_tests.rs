//! Regressions found reviewing the record-native engine. They cover the
//! answers a project already expects from the `evalexpr` walk. They also cover
//! the config changes that must rebuild the compiled query, and the errors the
//! prelude must report as the language's own.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::tests::sample;
use super::{Filter, FilterError};
use crate::config::Config;
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::parse_config;
use crate::test_support::{git_init, tempdir, tempdir_with_files, write_file};

/// The walk and the record engine answer `expr` the same, both successfully.
fn agree(expr: &str, task: &Task, config: &Config) {
    let filter = Filter::parse(expr).unwrap();
    let walk = filter
        .eval(task, config, &Readiness::empty(), false)
        .unwrap();
    let typst = filter
        .matches_with(task, config, &Readiness::empty())
        .unwrap();
    assert_eq!(walk, typst, "{expr}");
}

fn declared(source: &str) -> Config {
    parse_config(source).unwrap()
}

/// A task with every date shape a filter can read: a core date, a core
/// timestamp, a status date and a declared date slot.
fn dated() -> (Task, Config) {
    let mut task = sample();
    task.start = Some("2026-06-14".to_owned());
    task.reviewed = Some("2026-01-01".to_owned());
    task.modified = Some("2026-06-14T09:30:00".to_owned());
    task.extras
        .insert("x-review".to_owned(), HVal::Str("2026-06-14".to_owned()));
    let config = declared("[tasks.fields.x-review]\ntype = \"date\"\n");
    (task, config)
}

/// A date field reaches a text word as the text the task file wrote, not as
/// an absent value because the record carries a Typst `datetime`.
#[test]
fn date_fields_answer_text_calls_like_the_walk() {
    let (task, config) = dated();
    for expr in [
        "matches(start, \"^2026\")",
        "matches(status.date, \"^2026\")",
        "matches(modified, \"^2026\")",
        "matches(x-review, \"^2026\")",
        "matches(word(start, 1), \"^2026-06-14$\")",
        "matches(word(status.date, 1), \"^2026-06-14$\")",
        "matches(word(x-review, 1), \"^2026-06-14$\")",
        "contains(\"2026\", start)",
        "contains(\"2026\", status.date)",
        "contains(\"2026\", modified)",
        "starts_with(\"2026\", start)",
        "starts_with(\"2026\", status.date)",
        "in_dict(\"mindtape-verbs\", word(start, 1))",
        "date(\"2026-01-01 01:02\") == \"2026-01-01\"",
        "date(\"2026-01-01T01:02:03.5\") == \"2026-01-01\"",
        "date(\"2026-01-01T01:02:03+01:00\") == \"2026-01-01\"",
        "date(\"2024-02-29\") == \"2024-02-29\"",
        "start == \"2026-06-14foo\"",
        "start < \"2026-06-14Tgarbage\"",
        "matches(old(\"start\"), \"^2026-06-14$\")",
    ] {
        if expr.starts_with("matches(old(") {
            let filter = Filter::parse(expr).unwrap();
            let before = task.clone();
            assert!(
                filter
                    .matches_add(&task, &before, &config, &Readiness::empty())
                    .unwrap(),
                "{expr}"
            );
            continue;
        }
        agree(expr, &task, &config);
    }
    // The positive cases above must hold, not merely agree on `false`.
    let filter = Filter::parse("matches(start, \"^2026\")").unwrap();
    assert!(
        filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap()
    );
}

/// A date and a number compare as text on either side, as the walk did, so a
/// field-to-field ordering does not silently collapse to `!=`.
#[test]
fn a_date_compared_with_a_number_orders_as_text() {
    let mut task = sample();
    task.start = Some("2026-06-14".to_owned());
    task.modified = Some("2026-06-14T09:30:00".to_owned());
    task.extras
        .insert("x-due".to_owned(), HVal::Str("2026-06-14".to_owned()));
    let config = declared("[tasks.fields.x-due]\ntype = \"date\"\n");
    for expr in [
        "start < topo",
        "start > topo",
        "topo < start",
        "topo > start",
        "modified < topo",
        "modified > topo",
        "topo < modified",
        "topo > modified",
        "x-due < topo",
        "x-due > topo",
        "topo < x-due",
        "topo > x-due",
        "status.date < topo",
        "topo > status.date",
    ] {
        agree(expr, &task, &config);
    }
    let filter = Filter::parse("start < topo").unwrap();
    assert!(
        filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap(),
        "a 2026 date orders before the text '8'"
    );
}

/// A `fold` dictionary lowercases ASCII only, like its compiled entries. A
/// Unicode-lowercase probe must not miss an uppercase non-ASCII entry.
#[test]
fn a_fold_dictionary_folds_ascii_only() {
    let dir = tempdir_with_files(&[("words.txt", "Ä\nadd\n")]);
    let mut config = parse_config("[dicts.words]\npath = \"words.txt\"\n").unwrap();
    config.dict_cache = crate::config::compile_dicts(&config.dicts, dir.path())
        .unwrap()
        .into();
    let mut task = sample();
    task.title = "Ä add".to_owned();
    for expr in [
        "in_dict(\"words\", word(title, 1))",
        "in_dict(\"words\", word(title, 2))",
        "in_dict(\"words\", \"Ä\")",
    ] {
        agree(expr, &task, &config);
    }
    let filter = Filter::parse("in_dict(\"words\", \"Ä\")").unwrap();
    assert!(
        filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap()
    );
}

/// A `fold` dictionary lowercases ASCII only, like its compiled entries. A
/// A dictionary swap is a new compiled dictionary set, so `in_dict()` reads
/// the second one.
#[test]
fn a_dictionary_change_rebuilds_the_query() {
    let mut task = sample();
    task.title = "add".to_owned();
    let first = parse_config("[dicts.words]\nvalues = [\"add\"]\n").unwrap();
    let second = parse_config("[dicts.words]\nvalues = [\"wire\"]\n").unwrap();
    let filter = Filter::parse("in_dict(\"words\", title)").unwrap();
    assert!(filter.matches(&task, &first).unwrap());
    assert!(!filter.matches(&task, &second).unwrap());
}

/// `changed()` answers from the config's git root, so a filter reused with a
/// second root must not answer the first root's cached count.
#[test]
fn the_changed_cache_is_keyed_by_the_git_root() {
    let repo = tempdir();
    git_init(repo.path());
    write_file(repo.path(), "src/lib.rs", "x\n");
    let mut inside = parse_config("").unwrap();
    inside.git.set_root(repo.path());
    let outside = tempdir();
    let mut away = parse_config("").unwrap();
    away.git.set_root(outside.path());

    let filter = Filter::parse("changed(\"worktree\") == 1").unwrap();
    let task = sample();
    assert!(filter.matches(&task, &inside).unwrap());
    assert!(filter.matches(&task, &inside).unwrap());
    let err = filter.matches(&task, &away).unwrap_err();
    assert!(matches!(err, FilterError::Git { .. }), "{err:?}");
    assert!(filter.matches(&task, &inside).unwrap());
}

/// With a draft in hand, `old()` checks the field name and refuses one the
/// config does not declare. The walk did the same. Without a draft, the
/// hook-context error comes first.
#[test]
fn old_field_names_are_checked_when_a_draft_exists() {
    let config = Config::default();
    let task = sample();
    let err = Filter::parse("old(\"bogus\") == \"x\"")
        .unwrap()
        .matches_add(&task, &task, &config, &Readiness::empty())
        .unwrap_err();
    assert!(
        matches!(err, FilterError::UnknownField(ref name) if name == "bogus"),
        "{err:?}"
    );

    let err = Filter::parse("old(\"links\") != \"x\"")
        .unwrap()
        .matches_add(&task, &task, &config, &Readiness::empty())
        .unwrap_err();
    assert!(err.to_string().contains("edge records"), "{err}");

    let err = Filter::parse("old(\"estimate\") != \"x\"")
        .unwrap()
        .matches_add(&task, &task, &config, &Readiness::empty())
        .unwrap_err();
    assert!(
        matches!(err, FilterError::UnknownField(ref name) if name == "estimate"),
        "{err:?}"
    );

    let err = Filter::parse("old(\"x-missing\") != \"x\"")
        .unwrap()
        .matches_add(&task, &task, &config, &Readiness::empty())
        .unwrap_err();
    assert!(
        matches!(err, FilterError::UndeclaredXField { ref name, .. } if name == "x-missing"),
        "{err:?}"
    );

    let err = Filter::parse("old(\"bogus\") == \"x\"")
        .unwrap()
        .matches(&task, &config)
        .unwrap_err();
    assert!(err.to_string().contains("on.add"), "{err}");
}

/// `count()` clears the add draft, so an `old()` inside its argument keeps the
/// hook-context error rather than a field-name refusal.
#[test]
fn old_inside_count_keeps_the_hook_context() {
    let config = Config::default();
    let task = sample();
    let set = [task.clone()];
    let readiness = Readiness::compute(&set, &config);
    let filter = Filter::parse("count(old(\"bogus\") == \"x\") <= 1").unwrap();
    let err = filter
        .matches_add(&task, &task, &config, &readiness)
        .unwrap_err();
    assert!(err.to_string().contains("on.add"), "{err}");
}

/// `old("tags")` reads authored and derived tags as one text, as the walk did.
#[test]
fn old_tags_include_derived_tags_in_text_position() {
    let config = Config::default();
    let mut task = sample();
    task.tags.clear();
    task.derived_tags = vec!["folder".to_owned()];
    let filter = Filter::parse("matches(old(\"tags\"), \"folder\")").unwrap();
    assert!(
        filter
            .matches_add(&task, &task, &config, &Readiness::empty())
            .unwrap()
    );
}

/// `word()` trims punctuation at either end and keeps letters and numbers of
/// every script, exactly as the walk did.
#[test]
fn word_punctuation_and_unicode_agree_with_the_walk() {
    let titles = [
        "Fix: the login!",
        "café résumé",
        "Привет мир",
        "日本語 テスト",
        "👋 hello",
        "e\u{301}lan vital",
        "(wire)",
        "...",
        "a\tb\nc",
        "a\u{a0}b",
    ];
    let config = Config::default();
    for title in titles {
        let mut task = sample();
        task.title = title.to_owned();
        let mut candidates: Vec<String> = vec![String::new(), "x".to_owned()];
        for token in title.split_whitespace() {
            candidates.push(token.to_owned());
            candidates.push(
                token
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_owned(),
            );
        }
        for index in 1..=3 {
            for candidate in &candidates {
                let escaped = regex::escape(candidate).replace('\\', "\\\\");
                let expr = format!("matches(word(title, {index}), \"^{escaped}$\")");
                agree(&expr, &task, &config);
            }
            agree(
                &format!("matches(word(title, {index}), \".*\")"),
                &task,
                &config,
            );
        }
    }
}

/// A declared date slot holding text its type refuses reads as unset for a
/// comparison, matching `fields::extra`. Presence is the one place the walk
/// disagreed with itself: it read the raw value, so `has(x-due)` was true for
/// text a comparison never saw. The record keeps one value, so presence follows
/// the comparison and reads unset.
#[test]
fn a_malformed_declared_date_reads_as_unset() {
    let config = declared("[tasks.fields.x-due]\ntype = \"date\"\n");
    let mut task = sample();
    task.extras
        .insert("x-due".to_owned(), HVal::Str("not-a-date".to_owned()));
    for expr in [
        "x-due == \"not-a-date\"",
        "x-due != \"not-a-date\"",
        "x-due == \"2026-06-14\"",
    ] {
        agree(expr, &task, &config);
    }
    let filter = Filter::parse("x-due == \"not-a-date\"").unwrap();
    assert!(
        !filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap()
    );
    let filter = Filter::parse("has(x-due)").unwrap();
    assert!(
        !filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap(),
        "a value the declared type refuses is not present in the record"
    );

    task.extras.insert(
        "x-due".to_owned(),
        HVal::Str("2026-06-14T09:00:00".to_owned()),
    );
    let filter = Filter::parse("has(x-due)").unwrap();
    assert!(
        !filter
            .matches_with(&task, &config, &Readiness::empty())
            .unwrap(),
        "a date slot refuses a timestamp"
    );
}

/// An unknown call inside a view is still an unknown function, with the
/// nearest name the registry carries.
#[test]
fn an_unknown_call_inside_a_view_stays_unknown() {
    let config = parse_config("[views.v]\nfilter = \"no_such_func()\"\n").unwrap();
    let err = Filter::parse("@v")
        .unwrap()
        .matches(&sample(), &config)
        .unwrap_err();
    assert!(
        matches!(err, FilterError::UnknownFunction { ref name, .. } if name == "no_such_func"),
        "{err:?}"
    );
}

/// A prelude panic reported as a `Call`, with the example it carries.
fn prelude_call(config: &Config, task: &Task, expr: &str, needle: &str) {
    let err = Filter::parse(expr)
        .unwrap()
        .matches(task, config)
        .unwrap_err();
    assert!(
        matches!(&err, FilterError::Call { problem, example }
            if problem.contains(needle) && !example.is_empty()),
        "{expr}: {err:?}"
    );
    assert!(!err.to_string().contains("panicked"), "{expr}: {err}");
}

/// A prelude panic reported as the language's `Invalid` message.
fn prelude_invalid(config: &Config, task: &Task, expr: &str, needle: &str) {
    let err = Filter::parse(expr)
        .unwrap()
        .matches(task, config)
        .unwrap_err();
    assert!(
        matches!(&err, FilterError::Invalid(message) if message.contains(needle)),
        "{expr}: {err:?}"
    );
    assert!(!err.to_string().contains("panicked"), "{expr}: {err}");
}

/// A `panic()` the prelude raises is one of the language's own errors, not a
/// Typst diagnostic with a wrapper's place.
#[test]
fn prelude_panics_are_language_errors() {
    let config = declared(
        "[tasks.fields.x-goals]\ntype = { type = \"object\", properties = { product = \"string\" } }\n",
    );
    let mut task = sample();
    task.extras.insert(
        "x-goals".to_owned(),
        HVal::Dict(BTreeMap::from([(
            "product".to_owned(),
            HVal::Str("helps".to_owned()),
        )])),
    );
    prelude_call(&config, &task, "starts_with(\"x\", depth)", "starts_with");
    prelude_call(&config, &task, "date(title) == \"2026-06-14\"", "date()");
    prelude_call(
        &config,
        &task,
        "date(\"2026-01-01foo\") == \"2026-01-01\"",
        "date()",
    );
    prelude_call(
        &config,
        &task,
        "date(\"2026-13-45\") == \"2026-13-45\"",
        "date()",
    );
    prelude_call(
        &config,
        &task,
        "date(\"2026-02-31\") == \"2026-02-31\"",
        "date()",
    );
    prelude_call(
        &config,
        &task,
        "date(\"2025-02-29\") == \"2025-02-29\"",
        "date()",
    );
    prelude_call(&config, &task, "len(topo) == 1", "len()");
    prelude_invalid(&config, &task, "matches(x-goals, \"x\")", "holds a dict");
    prelude_invalid(&config, &task, "matches(topo, \"8\")", "is a number");
}

/// The record engine enforces the registry's arity where the walk ignored
/// extra arguments to a zero-argument predicate. Pinned as the deliberate
/// tightening it is.
#[test]
fn zero_argument_predicates_refuse_arguments() {
    let config = Config::default();
    for expr in ["terminal(1)", "ready(1)", "blocked(1)", "terminal(\"x\")"] {
        let err = Filter::parse(expr)
            .unwrap()
            .matches(&sample(), &config)
            .unwrap_err();
        assert!(
            matches!(&err, FilterError::Call { problem, .. } if problem.contains("wrong number")),
            "{expr}: {err:?}"
        );
    }
    for expr in ["terminal()", "ready()", "blocked()"] {
        assert!(
            Filter::parse(expr)
                .unwrap()
                .matches(&sample(), &config)
                .is_ok(),
            "{expr}"
        );
    }
}

/// `has()` on a prose field or the `derived` dict stays an unknown field, as
/// the walk refused it. Only a text call reads those record keys.
#[test]
fn has_does_not_name_prose_or_the_derived_dict() {
    for expr in ["has(body)", "has(note)", "has(derived)"] {
        let err = Filter::parse(expr)
            .unwrap()
            .matches(&sample(), &Config::default())
            .unwrap_err();
        assert!(
            matches!(err, FilterError::UnknownField(_)),
            "{expr}: {err:?}"
        );
    }
}
