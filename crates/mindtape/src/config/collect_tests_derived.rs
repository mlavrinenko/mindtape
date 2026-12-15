//! `Config::validate`'s `derived.<name>` check over every stored filter
//! position. Split out of `collect_tests.rs` for the file-size gate.

#![allow(clippy::unwrap_used)]

use crate::config::parse_config;

/// A collector declaring `derived.changes`, so a filter may read it.
const CHANGES: &str = r#"
[[tasks.collectors]]
name = "changes"
when = "not terminal"
query = { section = "Changes", pattern = "(?m)^\\s*-\\s+`([^`]+)`" }
returns = { type = "array", items = "path" }
"#;

/// Every stored position, as its label and the TOML around an `{expr}`
/// placeholder. The one list `warnings::filters` yields is what the derived
/// check reads, so a position missing here is a position the check misses.
const POSITIONS: [(&str, &str); 11] = [
    (
        "a task rule assert",
        "[[tasks.rules]]\nname = \"r\"\nassert = '{expr}'\n",
    ),
    (
        "a task rule when",
        "[[tasks.rules]]\nname = \"r\"\nassert = 'not terminal'\nwhen = '{expr}'\n",
    ),
    (
        "a header rule",
        "[[tasks.body.headers.rules]]\nname = \"h\"\naction = \"require\"\npath = [\"Changes\"]\nwhen = '{expr}'\n",
    ),
    (
        "a content rule",
        "[[tasks.body.content.rules]]\npath = [\"Changes\"]\nassert = \"non-empty\"\nwhen = '{expr}'\n",
    ),
    ("a view", "[views.bad]\nfilter = '{expr}'\n"),
    ("an ls rule", "[[ls.rules]]\nfilter = '{expr}'\n"),
    (
        "an on.flip hook",
        "[[on.flip]]\nwhen = '{expr}'\nbefore = [{ run = \"true\" }]\n",
    ),
    (
        "an on.rm hook",
        "[[on.rm]]\nwhen = '{expr}'\nbefore = [{ show = \"x\" }]\n",
    ),
    ("rm", "[rm]\ndefault-filter = '{expr}'\n"),
    (
        "a required expression",
        "[tasks.estimate]\nrequired = '{expr}'\n",
    ),
    (
        "a values-when expression",
        "[tasks.tags]\nvalues-when = '{expr}'\n",
    ),
];

/// [`POSITIONS`] with `expr` in place of the placeholder.
fn stored_positions(expr: &str) -> Vec<(&'static str, String)> {
    POSITIONS
        .iter()
        .map(|(label, shape)| {
            (
                *label,
                format!("{CHANGES}\n{}", shape.replace("{expr}", expr)),
            )
        })
        .collect()
}

#[test]
fn an_undeclared_derived_field_fails_in_every_stored_filter() {
    for (label, text) in stored_positions("derived.nope == \"x\"") {
        let problem = parse_config(&text).unwrap().validate().unwrap_err();
        assert!(problem.text.contains("derived.nope"), "{label}: {problem}");
    }
}

#[test]
fn a_declared_derived_field_passes_in_every_stored_filter() {
    for (label, text) in stored_positions("derived.changes != none and true") {
        let config = parse_config(&text).unwrap();
        assert!(
            config.validate().is_ok(),
            "{label}: {:?}",
            config.validate()
        );
    }
}
