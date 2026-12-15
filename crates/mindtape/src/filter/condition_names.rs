//! Static name and environment checks for condition expressions, split out of
//! `condition.rs` for the line cap.

use crate::expr::ExprError;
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

/// Typst names a condition may read besides the ambient record and locals.
pub(super) const BUILTINS: [&str; 8] = [
    "datetime", "type", "str", "int", "float", "repr", "len", "contains",
];

/// Reject a name the ambient record does not bind, even in a branch the probe
/// short-circuits. A `column` key must be one the dictionary carries.
pub(super) fn validate_names(
    source: &str,
    root: &typst_syntax::LinkedNode<'_>,
) -> Result<(), ConditionError> {
    let mut leaves = Vec::new();
    collect_leaves(root, &mut leaves);
    let mut locals: Vec<String> = Vec::new();
    for pair in leaves.windows(2) {
        if let [first, second] = pair
            && first.0 == "let"
        {
            locals.push(second.0.clone());
        }
    }
    for (text, start, end) in &leaves {
        if text == "let" {
            continue;
        }
        let before = source[..*start].trim_end();
        let after = source[*end..].trim_start();
        if after.starts_with(':') {
            continue;
        }
        if let Some(receiver_text) = before.strip_suffix('.') {
            let recv_end = receiver_text.trim_end();
            let recv_start = recv_end
                .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
                .map_or(0, |index| index + 1);
            let receiver = &recv_end[recv_start..];
            if receiver == "column"
                && !COLUMN_KEYS.contains(&text.as_str())
                && !COLUMN_METHODS.contains(&text.as_str())
            {
                let mut candidates: Vec<&str> = COLUMN_KEYS.to_vec();
                candidates.extend(COLUMN_METHODS);
                return Err(expr_with_hint(
                    source,
                    *start,
                    format!("unknown variable: column.{text}"),
                    crate::suggest::nearest_owned(text, &candidates),
                ));
            }
            continue;
        }
        if ROOT_NAMES.contains(&text.as_str())
            || BUILTINS.contains(&text.as_str())
            || locals.contains(text)
        {
            continue;
        }
        let mut candidates: Vec<&str> = ROOT_NAMES.to_vec();
        candidates.extend(BUILTINS);
        return Err(expr_with_hint(
            source,
            *start,
            format!("unknown variable: {text}"),
            crate::suggest::nearest_owned(text, &candidates),
        ));
    }
    Ok(())
}

/// All identifier leaves under `node`, in order, with their byte ranges.
fn collect_leaves(node: &typst_syntax::LinkedNode<'_>, out: &mut Vec<(String, usize, usize)>) {
    let raw = node.get();
    if raw.kind() == typst_syntax::SyntaxKind::Ident || raw.leaf_text().as_str() == "let" {
        let range = node.range();
        out.push((raw.leaf_text().to_string(), range.start, range.end));
        return;
    }
    for child in node.children() {
        collect_leaves(&child, out);
    }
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
