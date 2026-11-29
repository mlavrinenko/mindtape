//! Unit tests for the parse entry point's two decisions: whether a run reads
//! the project's config for `mt set`'s help, and what `--path-separator` takes.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;

use super::{asks_for_set_help, separator};

fn argv(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// Only `mt set` with a help request makes a run read the config. Every other
/// command pays nothing for that help.
#[test]
fn only_set_with_a_help_request_asks_for_its_help() {
    assert!(asks_for_set_help(&argv(&["mt", "set", "--help"])));
    assert!(asks_for_set_help(&argv(&["mt", "set", "-h"])));
    assert!(asks_for_set_help(&argv(&[
        "mt", "-w", "x", "set", "--help"
    ])));
    // `mt help set` is the documented way to read a command's help, so it
    // lists the project's fields too.
    assert!(asks_for_set_help(&argv(&["mt", "help", "set"])));
    assert!(asks_for_set_help(&argv(&["mt", "-w", "x", "help", "set"])));
    assert!(!asks_for_set_help(&argv(&["mt", "help"])));
    assert!(!asks_for_set_help(&argv(&["mt", "help", "ls"])));
    assert!(!asks_for_set_help(&argv(&["mt", "--help"])));
    assert!(!asks_for_set_help(&argv(&["mt", "set", "7tw", "title=x"])));
    assert!(!asks_for_set_help(&argv(&["mt", "ls"])));
    // A value that merely holds the letters is not the flag.
    assert!(!asks_for_set_help(&argv(&[
        "mt",
        "set",
        "7tw",
        "title=--help"
    ])));
    assert!(!asks_for_set_help(&argv(&[])));
}

/// `--path-separator` takes one ASCII character. A multi-byte or empty value
/// earns the refusal that says so.
#[test]
fn the_separator_is_one_ascii_character() {
    assert_eq!(separator("/").unwrap(), '/');
    assert_eq!(separator("\\").unwrap(), '\\');
    assert!(separator("//").is_err());
    assert!(separator("").is_err());
    assert!(separator("→").is_err());
}
