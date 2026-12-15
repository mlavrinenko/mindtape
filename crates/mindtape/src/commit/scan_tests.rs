#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn state_calls_find_nested_wrappers_and_error_on_an_unclosed_call() {
    let missing = state_calls("head(status").unwrap_err();
    assert!(
        missing.problem.contains("missing its closing"),
        "{missing:?}"
    );
    let calls = state_calls("head(status) and staged([1, {2}])").unwrap();
    assert_eq!(calls.len(), 2);
    let first = calls.first().unwrap();
    assert_eq!(first.name, "head");
    assert!(!first.comma);
    let comma = state_calls("staged(a, b)").unwrap();
    assert!(comma.first().unwrap().comma);
    assert!(state_calls("title.staged(x)").unwrap().is_empty());
    assert!(state_calls("head").unwrap().is_empty());
    assert!(state_calls("head x").unwrap().is_empty());
    assert!(
        state_calls("/* head(x) */ \"staged(y)\" title")
            .unwrap()
            .is_empty()
    );
    assert!(state_calls("worktree(x").is_err());
}

#[test]
fn worktree_and_changed_detection_skips_strings_comments_and_methods() {
    assert!(calls_worktree_or_changed(
        "staged(changed(\"staged\", \"**\"))"
    ));
    assert!(calls_worktree_or_changed("worktree(exists)"));
    assert!(!calls_worktree_or_changed(
        "\"worktree(\" // changed(\n/* worktree() */"
    ));
    assert!(!calls_worktree_or_changed("title.worktree(x)"));
    assert!(!calls_worktree_or_changed(""));
}

#[test]
fn find_identifier_skips_literals_and_comments() {
    assert_eq!(find_identifier("/* into */ title", "into"), None);
    assert_eq!(find_identifier("\"into\"\ninto(\"x\")", "into"), Some(7));
    assert_eq!(find_identifier("title", "into"), None);
}

#[test]
fn map_offset_maps_before_inside_and_after_shifts() {
    let shifts = vec![
        Shift {
            original: 0..10,
            rewritten: 0..2,
        },
        Shift {
            original: 12..24,
            rewritten: 4..6,
        },
    ];
    assert_eq!(map_offset(&shifts, 0), 0);
    assert_eq!(map_offset(&shifts, 5), 12);
    assert_eq!(map_offset(&shifts, 8), 26);
    assert_eq!(map_offset(&shifts, 2), 10);
}

#[test]
fn count_path_calls_validate_argument_shapes() {
    let named = count_path_calls("count_paths(files, a: 1)").unwrap_err();
    assert!(named.problem.contains("positionally"), "{named:?}");
    let literal = count_path_calls("count_paths(\"files\", \"**\")").unwrap_err();
    assert!(literal.problem.contains("by name"), "{literal:?}");
    let not_string = count_path_calls("count_paths(files, tags)").unwrap_err();
    assert!(not_string.problem.contains("quoted"), "{not_string:?}");
    let no_field = count_path_calls("count_paths()").unwrap_err();
    assert!(no_field.problem.contains("needs files"), "{no_field:?}");
    let good =
        count_path_calls("count_paths(files, \"**\") and count_paths(files, \"@source\")").unwrap();
    assert_eq!(good.len(), 2);
    assert!(count_path_calls("count_paths(").unwrap().is_empty());
}
