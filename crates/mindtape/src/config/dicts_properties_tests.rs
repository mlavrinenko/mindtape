//! Tests for dictionary items with properties. They cover the `.toml` source,
//! the merge by value, the case rule and the shape refusal. The plain `.txt`
//! and inline behaviors stay in `dicts_tests.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use crate::problem::Problem;
use crate::test_support::{tempdir_with_files, write_file};

use super::tests::compile;
use super::{DictValue, Dicts};

/// Compile `config` against a tempdir holding `files`.
fn compile_files(files: &[(&str, &str)], config: &str) -> Result<Dicts, Problem> {
    let dir = tempdir_with_files(files);
    compile(config, dir.path())
}

/// The properties of `value` in `dict`.
fn properties<'a>(dicts: &'a Dicts, dict: &str, value: &str) -> &'a BTreeMap<String, DictValue> {
    dicts
        .get(dict)
        .unwrap_or_else(|| panic!("dict `{dict}` compiled"))
        .properties(value)
        .unwrap_or_else(|| panic!("item `{value}` exists in `{dict}`"))
}

/// Compile `[dicts.one]` from a `.toml` source named `one.toml`.
fn one_dict(document: &str) -> Dicts {
    one_dict_in(document, "")
}

/// [`one_dict`] with extra `[dicts.one]` keys, such as `case = "fold"`.
fn one_dict_in(document: &str, extra: &str) -> Dicts {
    let dir = tempdir_with_files(&[("one.toml", document)]);
    compile(
        &format!("[dicts.one]\npath = \"one.toml\"\n{extra}"),
        dir.path(),
    )
    .expect("dict compiles")
}

/// The refusal of `[dicts.one]` from a `.toml` source named `one.toml`.
fn one_refusal(document: &str) -> Problem {
    let dir = tempdir_with_files(&[("one.toml", document)]);
    compile("[dicts.one]\npath = \"one.toml\"\n", dir.path()).expect_err("dict is refused")
}

/// Assert every `needle` appears in `err`.
fn assert_refusal(err: &Problem, needles: &[&str]) {
    for needle in needles {
        assert!(err.contains(needle), "{needle}: {err}");
    }
}

/// Assert the `property` of `value` in `dict` equals `expected`.
fn assert_property(dicts: &Dicts, dict: &str, value: &str, property: &str, expected: &DictValue) {
    assert_eq!(&properties(dicts, dict, value)[property], expected);
}

/// A property map from `(name, value)` pairs.
fn map<const N: usize>(entries: [(&'static str, DictValue); N]) -> BTreeMap<String, DictValue> {
    entries
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// The records the task quotes each carry `kind` and `roles`.
const ACTORS: &str = "[[items]]\n\
    value = \"max\"\n\
    kind = \"human\"\n\
    roles = [\"maintainer\"]\n\
    \n\
    [[items]]\n\
    value = \"agent\"\n\
    kind = \"llm\"\n\
    roles = []\n";

/// A `.toml` path reads `[[items]]` records, and the compiled dictionary
/// exposes each value with its properties.
#[test]
fn a_toml_path_reads_records_with_properties() {
    let dicts = compile_files(
        &[("actors.toml", ACTORS)],
        "[dicts.actors]\npath = \"actors.toml\"\n",
    )
    .unwrap();
    let dict = dicts.get("actors").unwrap();
    assert!(dict.properties("agent").is_some());
    assert_eq!(
        dict.properties("max").unwrap(),
        &map([
            ("kind", DictValue::String("human".into())),
            ("roles", DictValue::List(vec!["maintainer".into()])),
        ])
    );
}

/// A property is a string, a number, a boolean or a list of strings. An
/// integer and a float both read as a number.
#[test]
fn a_property_takes_the_four_declared_types() {
    let dicts = one_dict(
        "[[items]]\n\
         value = \"one\"\n\
         label = \"One\"\n\
         count = 3\n\
         ratio = 0.5\n\
         active = true\n\
         tags = [\"a\", \"b\"]\n",
    );
    let props = properties(&dicts, "one", "one");
    assert_eq!(props["label"], DictValue::String("One".into()));
    assert_eq!(props["active"], DictValue::Bool(true));
    assert_eq!(props["tags"], DictValue::List(vec!["a".into(), "b".into()]));
    assert_eq!(
        props["count"],
        DictValue::Number(serde_json::Number::from(3))
    );
    assert_eq!(
        props["ratio"],
        DictValue::Number(serde_json::Number::from_f64(0.5).unwrap())
    );
}

/// A record may hold its value alone. An item with no properties is plain, the
/// same shape a `.txt` line and a `values` entry compile to.
#[test]
fn an_item_with_only_a_value_is_plain() {
    let dicts = one_dict("[[items]]\nvalue = \"one\"\n");
    let item = dicts.get("one").unwrap().items().next().unwrap().1;
    assert!(item.is_plain());
    assert!(properties(&dicts, "one", "one").is_empty());
}

/// `fold` lowercases the value for lookup and storage and leaves every
/// property's spelling alone.
#[test]
fn fold_lowercases_the_value_and_keeps_property_text() {
    let dicts = one_dict_in(
        "[[items]]\nvalue = \"MAX\"\nkind = \"Human\"\n",
        "case = \"fold\"\n",
    );
    let dict = dicts.get("one").unwrap();
    assert_eq!(dict.entries().next(), Some("max"));
    assert!(dict.contains("max"));
    assert!(dict.contains("MaX"));
    assert_property(
        &dicts,
        "one",
        "max",
        "kind",
        &DictValue::String("Human".into()),
    );
}

/// `include` merges by value. The including dictionary's same-named property
/// wins, and an included property it does not set survives.
#[test]
fn include_merges_properties_by_value() {
    let dicts = compile_files(
        &[
            (
                "base.toml",
                "[[items]]\nvalue = \"max\"\nkind = \"human\"\nroles = [\"maintainer\"]\n",
            ),
            (
                "actors.toml",
                "[[items]]\nvalue = \"max\"\nkind = \"llm\"\n\n\
                 [[items]]\nvalue = \"agent\"\nkind = \"llm\"\nroles = []\n",
            ),
        ],
        "[dicts.base]\npath = \"base.toml\"\n\n\
         [dicts.actors]\npath = \"actors.toml\"\ninclude = [\"base\"]\n",
    )
    .unwrap();
    assert_eq!(
        properties(&dicts, "actors", "max"),
        &map([
            ("kind", DictValue::String("llm".into())),
            ("roles", DictValue::List(vec!["maintainer".into()])),
        ])
    );
    assert_eq!(
        properties(&dicts, "actors", "agent"),
        &map([
            ("kind", DictValue::String("llm".into())),
            ("roles", DictValue::List(Vec::new())),
        ])
    );
}

/// Two includes merge in declaration order. The first one to set a property
/// keeps it, and a property only the later one sets still arrives.
#[test]
fn the_first_include_wins_a_shared_property() {
    let dicts = compile_files(
        &[
            (
                "one.toml",
                "[[items]]\nvalue = \"max\"\nkind = \"human\"\nteam = \"a\"\n",
            ),
            (
                "two.toml",
                "[[items]]\nvalue = \"max\"\nkind = \"llm\"\nlevel = 2\n",
            ),
        ],
        "[dicts.one]\npath = \"one.toml\"\n\n\
         [dicts.two]\npath = \"two.toml\"\n\n\
         [dicts.actors]\nvalues = [\"max\"]\ninclude = [\"one\", \"two\"]\n",
    )
    .unwrap();
    assert_eq!(
        properties(&dicts, "actors", "max"),
        &map([
            ("kind", DictValue::String("human".into())),
            ("team", DictValue::String("a".into())),
            ("level", DictValue::Number(serde_json::Number::from(2))),
        ])
    );
}

/// A missing property is a mismatch. The message reports the item, the
/// property and the two types, one of them missing.
#[test]
fn a_missing_property_is_a_shape_mismatch() {
    let err = one_refusal(
        "[[items]]\nvalue = \"max\"\nkind = \"human\"\nroles = [\"maintainer\"]\n\n\
         [[items]]\nvalue = \"agent\"\nkind = \"llm\"\n",
    );
    assert_refusal(
        &err,
        &[
            "dicts.one",
            "item 'agent'",
            "property 'roles'",
            "missing",
            "list of strings",
            "'max'",
        ],
    );
}

/// Two types for one property are a mismatch too, and the message reports
/// both.
#[test]
fn a_different_type_is_a_shape_mismatch() {
    let err = one_refusal(
        "[[items]]\nvalue = \"max\"\nkind = \"human\"\n\n\
         [[items]]\nvalue = \"agent\"\nkind = 1\n",
    );
    assert_refusal(&err, &["item 'max'", "property 'kind'", "string", "number"]);
}

/// A boolean beside a string is the same kind of mismatch, and its type name
/// reads as `boolean`.
#[test]
fn a_boolean_type_is_named_in_a_shape_mismatch() {
    let err = one_refusal(
        "[[items]]\nvalue = \"max\"\nactive = true\n\n\
         [[items]]\nvalue = \"agent\"\nactive = \"yes\"\n",
    );
    assert_refusal(
        &err,
        &["item 'max'", "property 'active'", "string", "boolean"],
    );
}

/// Each property value prints as `mt dicts <name>` shows it: text unquoted, a
/// number and a boolean as they are, and a list in brackets.
#[test]
fn a_property_value_prints_as_text() {
    assert_eq!(DictValue::String("human".into()).to_string(), "human");
    assert_eq!(
        DictValue::Number(serde_json::Number::from(3)).to_string(),
        "3"
    );
    assert_eq!(DictValue::Bool(true).to_string(), "true");
    assert_eq!(
        DictValue::List(vec!["a".into(), "b".into()]).to_string(),
        "[a, b]"
    );
}

/// An inline value carries no properties. It mismatches a `.toml` record that
/// holds one, and the message reports the missing property.
#[test]
fn an_inline_value_beside_a_property_record_is_a_mismatch() {
    let err = compile_files(
        &[(
            "actors.toml",
            "[[items]]\nvalue = \"max\"\nkind = \"human\"\n",
        )],
        "[dicts.actors]\nvalues = [\"agent\"]\npath = \"actors.toml\"\n",
    )
    .unwrap_err();
    assert_refusal(
        &err,
        &["item 'agent'", "property 'kind'", "missing", "string"],
    );
}

/// A `.toml` property outside the four types fails the load before any shape
/// check.
#[test]
fn a_property_outside_the_four_types_is_refused() {
    for (document, expected) in [
        (
            "[[items]]\nvalue = \"one\"\nkind = { name = \"human\" }\n",
            "table",
        ),
        ("[[items]]\nvalue = \"one\"\nroles = [1, 2]\n", "integer"),
        (
            "[[items]]\nvalue = \"one\"\nsince = 1979-05-27\n",
            "datetime",
        ),
    ] {
        let err = one_refusal(document);
        assert_refusal(&err, &["dicts.one.path", expected]);
    }
}

/// A number property must be finite, because JSON cannot carry a NaN or an
/// infinity.
#[test]
fn a_non_finite_number_is_refused() {
    let err = one_refusal("[[items]]\nvalue = \"one\"\nratio = nan\n");
    assert_refusal(&err, &["property 'ratio'", "finite number"]);
}

/// A record needs a string `value`, and the refusal reports the record.
#[test]
fn a_record_needs_a_string_value() {
    for (document, expected) in [
        ("[[items]]\nkind = \"human\"\n", "no value"),
        (
            "[[items]]\nvalue = 3\n",
            "value: takes a string, got integer",
        ),
    ] {
        let err = one_refusal(document);
        assert_refusal(&err, &["dicts.one.path", "item 1", expected]);
    }
}

/// `value` belongs to the item, not to the property set. A record with it
/// twice fails the TOML parse, and the load reports the file and the key.
#[test]
fn a_second_value_key_fails_the_load() {
    let err = one_refusal("[[items]]\nvalue = \"max\"\nvalue = \"agent\"\n");
    assert_refusal(&err, &["dicts.one.path", "value"]);
}

/// The extension picks the format. `mt` refuses a third one with the fix.
#[test]
fn a_path_extension_outside_txt_and_toml_is_refused() {
    let dir = tempdir_with_files(&[("words.md", "add\n")]);
    let err = compile("[dicts.one]\npath = \"words.md\"\n", dir.path()).unwrap_err();
    assert_refusal(&err, &["dicts.one.path", "expected a .txt or .toml file"]);
}

/// A malformed `.toml` file fails the load, and the message reports the file.
#[test]
fn a_malformed_toml_path_is_refused() {
    let err = one_refusal("[[items]\nvalue = \"one\"\n");
    assert_refusal(&err, &["dicts.one.path", "can't parse"]);
}

/// An empty `.toml` file compiles to an empty item list. The dictionary fails
/// as empty, like an empty `.txt` file.
#[test]
fn an_empty_toml_file_resolves_to_no_items() {
    let err = one_refusal("# no records\n");
    assert_refusal(&err, &["dicts.one", "no entries"]);
}

/// `values` and `path` feed one set, so a plain inline value does not erase the
/// properties the `.toml` record with the same value declares.
#[test]
fn an_inline_value_keeps_the_properties_its_record_declares() {
    let dicts = compile_files(
        &[(
            "actors.toml",
            "[[items]]\nvalue = \"max\"\nkind = \"human\"\n\n\
             [[items]]\nvalue = \"agent\"\nkind = \"llm\"\n",
        )],
        "[dicts.actors]\nvalues = [\"max\"]\npath = \"actors.toml\"\n",
    )
    .unwrap();
    assert_property(
        &dicts,
        "actors",
        "max",
        "kind",
        &DictValue::String("human".into()),
    );
    assert_property(
        &dicts,
        "actors",
        "agent",
        "kind",
        &DictValue::String("llm".into()),
    );
}

/// A `.txt` path keeps its one-value-per-line reader. Its items are plain.
#[test]
fn a_txt_path_still_reads_plain_items() {
    let dir = tempdir_with_files(&[("words.txt", "# header\n\nadd\nfix\n")]);
    let dicts = compile("[dicts.verbs]\npath = \"words.txt\"\n", dir.path()).unwrap();
    let dict = dicts.get("verbs").unwrap();
    assert_eq!(dict.entries().count(), 2);
    assert!(dict.contains("add"));
    assert!(dict.contains("fix"));
    assert!(dict.items().all(|(_, item)| item.is_plain()));
}

/// A property lookup follows the dictionary's case policy. An unknown value
/// reads as `None`.
#[test]
fn a_property_lookup_follows_the_case_and_an_unknown_value_is_none() {
    let dicts = one_dict_in(
        "[[items]]\nvalue = \"MAX\"\nkind = \"human\"\n",
        "case = \"fold\"\n",
    );
    let dict = dicts.get("one").unwrap();
    assert!(dict.properties("max").is_some());
    assert!(dict.properties("MAX").is_some());
    assert!(dict.properties("agent").is_none());
}

/// The shape check reads the merged set. An included property fills the item
/// with the same value. A different value the including dictionary adds still
/// lacks it, and the merge fails rather than leaving one item short.
#[test]
fn an_included_property_fills_only_the_same_value() {
    let err = compile_files(
        &[
            (
                "base.toml",
                "[[items]]\nvalue = \"max\"\nkind = \"human\"\n",
            ),
            ("extra.txt", "max\nagent\n"),
        ],
        "[dicts.base]\npath = \"base.toml\"\n\n\
         [dicts.actors]\npath = \"extra.txt\"\ninclude = [\"base\"]\n",
    )
    .unwrap_err();
    assert_refusal(&err, &["item 'agent'", "property 'kind'", "missing"]);
}

/// A path outside the dictionary's own directory still resolves, the same
/// rule `path` follows.
#[test]
fn a_toml_path_may_leave_the_project_root() {
    let dir = tempdir_with_files(&[(
        "shared/actors.toml",
        "[[items]]\nvalue = \"max\"\nkind = \"human\"\n",
    )]);
    write_file(dir.path(), "project/.keep", "");
    let dicts = compile(
        "[dicts.actors]\npath = \"../shared/actors.toml\"\n",
        &dir.path().join("project"),
    )
    .unwrap();
    assert_property(
        &dicts,
        "actors",
        "max",
        "kind",
        &DictValue::String("human".into()),
    );
}
