//! Tests for status-value rendering and prelude-shortcut drift.

use super::{STATUS_SHORTCUTS, status_value};

use crate::test_support::PRELUDE;

#[test]
fn status_literals_use_shortcuts_and_escape_nonblank_notes() {
    for (name, note, expected) in [
        ("done", None, "done(2026, 6, 28)"),
        ("icebox", None, "status(\"icebox\", 2026, 6, 28)"),
        ("wip", Some("on it"), "wip(2026, 6, 28)[on it]"),
        (
            "icebox",
            Some("later"),
            "status(\"icebox\", 2026, 6, 28, note: [later])",
        ),
        ("done", Some("   "), "done(2026, 6, 28)"),
        (
            "done",
            Some("see [#1] *now*"),
            r"done(2026, 6, 28)[see \[\#1\] \*now\*]",
        ),
    ] {
        assert_eq!(status_value(name, (2026, 6, 28), note), expected);
    }
}

#[test]
fn note_projection_reads_lists_but_never_accepts_a_missing_note() {
    assert_eq!(
        super::projected_note("First\n\n- a\n- b").trim(),
        "First a b"
    );
    // A comment consumes the closing bracket of a standalone block. Keep
    // the requested text for comparison rather than assuming an empty note.
    assert_eq!(super::projected_note("// comment"), "// comment");
}

#[test]
fn shortcuts_match_prelude() {
    // Every `_mk("…")` binding in the prelude must appear in STATUS_SHORTCUTS and
    // vice versa, so the shortcut rendering never names a function the prelude
    // lacks (nor misses one it ships).
    let from_prelude: std::collections::BTreeSet<&str> = PRELUDE
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#let "))
        .filter_map(|rest| rest.split_once("= _mk(\""))
        .filter_map(|(_, tail)| tail.split_once("\")"))
        .map(|(name, _)| name)
        .collect();
    let from_const: std::collections::BTreeSet<&str> = STATUS_SHORTCUTS.iter().copied().collect();
    assert_eq!(from_const, from_prelude);
}
