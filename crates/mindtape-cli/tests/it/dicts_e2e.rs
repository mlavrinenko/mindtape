//! End-to-end tests for `mt dicts`: the listing with each dictionary's count,
//! case and source, one dictionary's items, and the two JSON shapes.
#![allow(clippy::indexing_slicing)]

use crate::support;

use mindtape::test_support::write_file;
use support::{json, run_text, scaffold_project, stdout};

/// Two inline dictionaries, one of each case, one that merges the two built-in
/// word lists, and one that reads `[[items]]` records with properties.
const CONFIG: &str = "[tasks]\nroots = [\"tasks\"]\n\n\
    [dicts.labels]\nvalues = [\"BILLING\", \"Auth\"]\ncase = \"exact\"\n\n\
    [dicts.verbs]\nvalues = [\"vote\", \"Rose\", \"rotate\"]\n\n\
    [dicts.all]\ninclude = [\"mindtape-verbs\", \"mindtape-dev-verbs\"]\n\n\
    [dicts.actors]\npath = \"actors.toml\"\ncase = \"fold\"\n";

/// The two records `actors.toml` holds each carry a string property and a
/// list.
const ACTORS: &str = "[[items]]\n\
    value = \"max\"\n\
    kind = \"human\"\n\
    roles = [\"maintainer\"]\n\
    \n\
    [[items]]\n\
    value = \"agent\"\n\
    kind = \"llm\"\n\
    roles = []\n";

fn project() -> tempfile::TempDir {
    let dir = scaffold_project(CONFIG);
    write_file(dir.path(), "actors.toml", ACTORS);
    dir
}

/// The line `mt dicts` prints for `name`.
fn line<'a>(text: &'a str, name: &str) -> &'a str {
    text.lines()
        .find(|line| line.split_whitespace().next() == Some(name))
        .unwrap_or_else(|| panic!("no line for {name:?} in:\n{text}"))
}

#[test]
fn lists_each_dictionary_with_count_case_and_source() {
    let dir = project();
    let text = stdout(dir.path(), &["dicts"]);
    for (name, count) in [
        ("labels", "2"),
        ("verbs", "3"),
        ("all", "818"),
        ("actors", "2"),
    ] {
        assert_eq!(
            line(&text, name).split_whitespace().nth(1),
            Some(count),
            "{text}"
        );
    }
    assert!(line(&text, "labels").contains("case exact"), "{text}");
    assert!(line(&text, "labels").ends_with("inline"), "{text}");
    assert!(line(&text, "verbs").contains("case fold"), "{text}");
    assert!(
        line(&text, "all").contains("include: mindtape-verbs, mindtape-dev-verbs"),
        "{text}"
    );
    assert!(line(&text, "mindtape-verbs").ends_with("inline"), "{text}");
}

#[test]
fn one_name_prints_its_entries() {
    let dir = project();
    for (name, entries) in [
        ("labels", "Auth\nBILLING\n"),
        ("verbs", "rose\nrotate\nvote\n"),
        (
            "actors",
            "agent  kind=llm    roles=[]\nmax    kind=human  roles=[maintainer]\n",
        ),
    ] {
        assert_eq!(stdout(dir.path(), &["dicts", name]), entries, "{name}");
    }
}

#[test]
fn json_carries_the_source_and_the_included_names() {
    let dir = project();
    let value = json(dir.path(), &["dicts", "--json"]);
    mindtape::test_support::assert_schema_at(&value, "dicts", 2);
    let dicts = &value["dicts"];
    assert_eq!(
        dicts["labels"],
        serde_json::json!({
            "case": "exact", "count": 2, "source": "inline", "include": [],
        })
    );
    assert_eq!(
        dicts["all"],
        serde_json::json!({
            "case": "fold",
            "count": 818,
            "source": "include",
            "include": ["mindtape-verbs", "mindtape-dev-verbs"],
        })
    );
    assert_eq!(
        dicts["actors"],
        serde_json::json!({
            "case": "fold", "count": 2, "source": "inline", "include": [],
        })
    );
}

#[test]
fn dict_json_carries_each_value_and_its_properties() {
    let dir = project();
    let value = json(dir.path(), &["dicts", "actors", "--json"]);
    mindtape::test_support::assert_schema_at(&value, "dict", 2);
    assert_eq!(value["name"], "actors");
    assert_eq!(value["case"], "fold");
    assert_eq!(value["count"], 2);
    assert_eq!(
        value["items"],
        serde_json::json!([
            {"value": "agent", "properties": {"kind": "llm", "roles": []}},
            {
                "value": "max",
                "properties": {"kind": "human", "roles": ["maintainer"]},
            },
        ])
    );
}

#[test]
fn an_unknown_name_hints_at_the_nearest() {
    let dir = project();
    let (ok, text) = run_text(dir.path(), &["dicts", "verbz"]);
    assert!(!ok, "{text}");
    assert!(text.contains("error: unknown dict: 'verbz'"), "{text}");
    assert!(text.contains("hint: did you mean verbs?"), "{text}");
    assert!(text.contains("hint: use one of:"), "{text}");
}
