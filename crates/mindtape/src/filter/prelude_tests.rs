//! The prelude's one non-Typst helper: the string literal escaping.

#![allow(clippy::unwrap_used)]

#[test]
fn quoted_escapes_control_characters() {
    assert_eq!(
        super::quoted("a\nb\rc\td\\\"e"),
        "\"a\\nb\\rc\\td\\\\\\\"e\""
    );
}
