//! The `let` lines a query's wrapper runs before the author's own source: one
//! bare name per field the record carries.
//!
//! A query writes `status != none` as readily as `task.status`. The wrapper
//! binds every key the record holds ([`crate::expr::value::record_keys`]) and
//! every name the `derived` dict holds
//! ([`crate::expr::value::derived_keys`]) to that key of the `task` parameter:
//!
//! ```text
//! let status = task.at("status", default: none)
//! let x-kind = task.at("x-kind", default: none)
//! let priority = derived.at("priority", default: none)
//! ```
//!
//! Each line reads `default: none`. A field the task leaves unset then answers
//! `none` rather than a missing-key error, the same `none` the record holds
//! for it.
//!
//! # The lines Typst cannot take
//!
//! A `let` needs a name, so [`bindable`] asks Typst's own parser whether the
//! line would parse rather than keeping the list of what it refuses. A field
//! named with a `-` is fine, since Typst allows one inside an identifier, and
//! `x-kind` binds like any other name. A keyword does not bind, and a collector
//! may carry one. A name that repeats a field's, such as a collector called
//! `status`, keeps its `derived.` spelling. The field the record holds keeps
//! its bare one.

use crate::config::Config;
use crate::expr::value;

/// The `let` lines that give every field its bare name, in the order the record
/// lists them, ready to splice into a query's wrapper. The core fields always
/// bind, and a config only adds the names it declares.
#[must_use]
pub fn bindings(config: &Config) -> String {
    let keys = value::record_keys(config);
    let mut lines = String::new();
    for key in &keys {
        push(&mut lines, "task", key);
    }
    for name in value::derived_keys(config) {
        if !keys.contains(&name) {
            push(&mut lines, "derived", name);
        }
    }
    lines
}

/// The bare names [`bindings`] defines, in the same order. This is the one
/// binding list the filter vocabulary, `names_term` and the docs read.
#[must_use]
pub fn binding_names(config: &Config) -> Vec<String> {
    let keys = value::record_keys(config);
    let mut names = Vec::new();
    for key in &keys {
        if bindable(key) {
            names.push((*key).to_owned());
        }
    }
    for name in value::derived_keys(config) {
        if !keys.contains(&name) && bindable(name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// One `let` line reading `key` out of `source`, or nothing when Typst cannot
/// bind that name.
fn push(lines: &mut String, source: &str, key: &str) {
    if !bindable(key) {
        return;
    }
    lines.push_str(&format!(
        "let {key} = {source}.at(\"{key}\", default: none)\n"
    ));
}

/// Whether `name` can stand on the left of a `let`. Typst's parser decides. A
/// name it reads as a keyword fails, and one it reads as an identifier passes.
fn bindable(name: &str) -> bool {
    let (errors, _warnings) =
        typst_syntax::parse_code(&format!("let {name} = none")).errors_and_warnings();
    errors.is_empty()
}
