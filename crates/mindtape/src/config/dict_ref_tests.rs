#![allow(clippy::unwrap_used)]

use super::{DictRef, bare_problem, read};

/// The canonical spelling references a dictionary, the old one is bare, and a
/// plain value is neither.
#[test]
fn a_reference_reads_its_namespace() {
    assert_eq!(read("@dicts.actors"), DictRef::Dict("actors"));
    assert_eq!(read("@actors"), DictRef::Bare("actors"));
    assert_eq!(read("agent"), DictRef::Value);
    assert_eq!(read(""), DictRef::Value);
}

/// A bare reference quotes the entry and points at `@dicts.<name>`.
#[test]
fn a_bare_reference_carries_the_canonical_spelling() {
    let problem = bare_problem("tasks.tags.allowed", "areas");
    assert_eq!(
        problem.text,
        "tasks.tags.allowed: '@areas' is not a dictionary reference"
    );
    assert_eq!(problem.hint.as_deref(), Some("write `@dicts.areas`"));
}
