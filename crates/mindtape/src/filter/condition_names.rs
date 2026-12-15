//! Static name and environment checks for condition expressions, split out of
//! `condition.rs` for the line cap.

use std::sync::OnceLock;

use crate::collect::{ConditionName, scan_condition};
use crate::config::Config;
use crate::expr::{ExprError, global_names, record_keys};
use crate::filter::condition::ConditionError;
use crate::filter::condition_env::ConditionEnv;

/// Ambient names a condition may read directly.
pub(super) const ROOT_NAMES: [&str; 8] = [
    "branch",
    "tty",
    "stdin-tty",
    "today",
    "format",
    "env",
    "column",
    "on_branch",
];

/// Keys the `column` dictionary carries, plus the dictionary methods a
/// condition may call on it.
pub(super) const COLUMN_KEYS: [&str; 4] = ["empty", "contested", "named", "blocked"];
pub(super) const COLUMN_METHODS: [&str; 6] = ["at", "keys", "len", "values", "pairs", "contains"];

/// Common standard Typst names a hint may suggest and a condition may read
/// besides the ambient record, task locals and the globals the library exposes.
/// The global module lists functions and types. Method-style names such as
/// `len` and `contains` stay here because the module omits them. The rest give
/// the nearest hint a useful vocabulary beyond the ambient record.
pub(super) const BUILTINS: [&str; 11] = [
    "datetime", "type", "str", "int", "float", "repr", "len", "contains", "lower", "upper", "regex",
];

/// Task record roots a condition must never read, even when the Typst standard
/// library binds a global with the same name (`path`, `start`, `title`).
fn task_field_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let config = Config::default();
        record_keys(&config)
            .into_iter()
            .map(str::to_owned)
            .collect()
    })
}

/// Every name a condition may read: the ambient record, the extra standard
/// Typst names and every global the library binds, minus task fields that
/// share a global name.
pub(super) fn known_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let fields = task_field_names();
        let mut names: Vec<&'static str> = ROOT_NAMES.to_vec();
        names.extend(BUILTINS);
        for name in global_names() {
            if !fields.iter().any(|field| field == name) {
                names.push(name.as_str());
            }
        }
        names
    })
}

/// The nearest-name hint for an unknown condition variable. A `column` key or
/// method compares against the column dictionary's own words. Any other name
/// compares against the small ambient and common-standard vocabulary. The whole
/// Typst global scope is too broad to guess from a typo, and a task field
/// always returns `None`.
pub(super) fn name_hint(name: &str) -> Option<String> {
    if let Some(key) = name.strip_prefix("column.") {
        let mut candidates: Vec<&str> = COLUMN_KEYS.to_vec();
        candidates.extend(COLUMN_METHODS);
        return crate::suggest::nearest_owned(key, &candidates);
    }
    if task_field_names().iter().any(|field| field == name) {
        return None;
    }
    let mut candidates: Vec<&str> = ROOT_NAMES.to_vec();
    candidates.extend(BUILTINS);
    crate::suggest::nearest_owned(name, &candidates)
}

/// Reject a name the ambient record does not bind, even in a branch the probe
/// short-circuits. A `column` key must be one the dictionary carries. Task
/// fields stay rejected when a Typst global shares their name.
pub(super) fn validate_names(
    source: &str,
    root: &typst_syntax::LinkedNode<'_>,
) -> Result<(), ConditionError> {
    for entry in scan_condition(source, root)? {
        match entry {
            ConditionName::Column { field, start, .. } => {
                if COLUMN_KEYS.contains(&field.as_str()) || COLUMN_METHODS.contains(&field.as_str())
                {
                    continue;
                }
                let hint = name_hint(&format!("column.{field}"));
                return Err(expr_with_hint(
                    source,
                    start,
                    format!("unknown variable: column.{field}"),
                    hint,
                ));
            }
            ConditionName::Read { name, start, .. } => {
                if known_names().contains(&name.as_str()) {
                    continue;
                }
                let hint = name_hint(&name);
                return Err(expr_with_hint(
                    source,
                    start,
                    format!("unknown variable: {name}"),
                    hint,
                ));
            }
        }
    }
    Ok(())
}

/// Seed `probe.env` with literal `env.at("KEY"...)` names so the load dry run
/// validates the expression without depending on the process environment.
pub(super) fn seed_env_literals(probe: &mut ConditionEnv, source: &str) {
    let mut rest = source;
    while let Some(start) = rest.find("env.at(\"") {
        let after = &rest[start + "env.at(\"".len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        let key = &after[..end];
        if !key.is_empty() {
            probe.env.entry(key.to_owned()).or_default();
        }
        rest = &after[end + 1..];
    }
}

/// A structural condition error at `offset`, carrying its line and column.
pub(super) fn expr_at(source: &str, offset: usize, message: String) -> ConditionError {
    expr_with_hint(source, offset, message, None)
}

/// A structural condition error at `offset` with an optional nearest hint.
fn expr_with_hint(
    source: &str,
    offset: usize,
    message: String,
    hint: Option<String>,
) -> ConditionError {
    let (line, column) = crate::expr::line_column(source, offset).unwrap_or((1, 1));
    ConditionError::Expr(ExprError {
        message,
        hint: hint.map(|near| format!("did you mean {near}?")),
        line,
        column,
    })
}
