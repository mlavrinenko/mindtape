//! A dict-key span edit writes one leaf inside a record argument of
//! `task.with(…)`.
//!
//! A record argument is a dict literal, and a dotted path points at one leaf of
//! it. [`leaf_edit`] walks the literal to that leaf and replaces its value's
//! span, so every other leaf, the author's order, line breaks and prose stay as
//! written. A key the literal lacks appends at its end, and a record the call
//! lacks becomes a new argument.

use std::ops::Range;

use typst_edit::{Call, Edit};

use super::upsert_named_arg;
use crate::diag::{Diag, Hint, Result};

/// Build an edit setting the leaf at `path` to `value_text` in `call`.
///
/// `path` is a dotted path into a record argument: `x-goals.product.effect`.
/// The edit replaces the leaf's value span, so every other leaf, the author's
/// order, line breaks and prose stay as written. A key the dict lacks appends
/// at the end of the literal, and a record the call lacks becomes a new
/// argument.
///
/// # Errors
/// Returns an error when the argument's value is not a dict literal, or when
/// the call has no room for a new argument.
pub fn leaf_edit(source: &str, call: &Call, path: &str, value_text: &str) -> Result<Edit> {
    let (root, tail) = split_path(path);
    let Some(arg) = call.named(root) else {
        return upsert_named_arg(source, call, root, &record_literal(tail, value_text));
    };
    if tail.is_empty() {
        return Ok(Edit::new(arg.value_range.clone(), value_text));
    }
    dict_edit(source, &arg.value_range, tail, value_text)
}

/// `path` split into its first segment and the rest, which is empty for a path
/// with no dot.
fn split_path(path: &str) -> (&str, &str) {
    path.split_once('.').unwrap_or((path, ""))
}

/// The dict literal a dotted `tail` and its `value_text` spell: `product.effect`
/// becomes `(product: (effect: "helps"))`.
fn record_literal(tail: &str, value_text: &str) -> String {
    tail.rsplit('.')
        .filter(|key| !key.is_empty())
        .fold(value_text.to_owned(), |literal, key| {
            format!("({}: {literal})", dict_key(key))
        })
}

/// `key` as a dict key: bare when it is a Typst identifier, quoted otherwise.
fn dict_key(key: &str) -> String {
    if is_ident(key) {
        return key.to_owned();
    }
    format!("\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Whether `key` is a Typst identifier: a letter or `_`, then letters, digits
/// and `_`, with each `-` followed by a letter or `_`.
fn is_ident(key: &str) -> bool {
    let mut chars = key.chars().peekable();
    if !chars
        .next()
        .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
    {
        return false;
    }
    while let Some(ch) = chars.next() {
        match ch {
            ch if ch.is_alphanumeric() || ch == '_' => {}
            '-' if chars
                .peek()
                .is_some_and(|next| next.is_alphabetic() || *next == '_') => {}
            _ => return false,
        }
    }
    true
}

/// Build an edit setting the leaf at `tail` inside the dict literal at `range`.
///
/// # Errors
/// Returns an error when the range does not hold a dict literal.
fn dict_edit(source: &str, range: &Range<usize>, tail: &str, value_text: &str) -> Result<Edit> {
    let entries = dict_entries(source, range)?;
    let (key, rest) = split_path(tail);
    match entries.iter().find(|(name, _)| name == key) {
        Some((_, value)) if rest.is_empty() => Ok(Edit::new(value.clone(), value_text)),
        Some((_, value)) => dict_edit(source, value, rest, value_text),
        None => append_key(source, range, key, &record_literal(rest, value_text)),
    }
}

/// The named entries of the dict literal at `range`, each with its value's byte
/// range.
///
/// The read wraps the literal in a call and takes that call's named arguments.
/// A nested dict, a string holding a comma and a comment then read the way the
/// compiler reads them. The `#` puts the call in markup, which is where a task
/// file's `task.with(…)` call sits.
///
/// # Errors
/// Returns an error when the range does not hold a dict literal.
fn dict_entries(source: &str, range: &Range<usize>) -> Result<Vec<(String, Range<usize>)>> {
    let text = source
        .get(range.clone())
        .ok_or_else(|| Diag::failed("the dict literal is out of bounds"))?;
    let wrapped = format!("#f{text}");
    let call = typst_edit::find_calls(&wrapped, "f")
        .into_iter()
        .next()
        .ok_or_else(not_a_dict)?;
    if call.args.iter().any(|arg| arg.name.is_none()) {
        return Err(not_a_dict());
    }
    // `wrapped` carries `#f` in front of `text`, so a wrapped offset is two past
    // its offset in `source`.
    Ok(call
        .args
        .iter()
        .filter_map(|arg| {
            let name = arg.name.clone()?;
            let start = range.start + arg.value_range.start - 2;
            let end = range.start + arg.value_range.end - 2;
            Some((name, start..end))
        })
        .collect())
}

/// The refusal a value that is not a dict literal earns.
fn not_a_dict() -> Diag {
    Diag::failed("the value is not a dict literal").hint(Hint::new(
        "write the record as a dict literal, or edit it by hand and run mt check",
    ))
}

/// Build an edit appending `key: literal` at the end of the dict literal at
/// `range`, keeping the literal's own line breaks and indentation.
///
/// # Errors
/// Returns an error when the range is empty.
fn append_key(source: &str, range: &Range<usize>, key: &str, literal: &str) -> Result<Edit> {
    let close = range
        .end
        .checked_sub(1)
        .ok_or_else(|| Diag::failed("the dict literal is empty"))?;
    let before = source.get(range.start..close).unwrap_or_default();
    let entry = format!("{}: {literal}", dict_key(key));
    if !before.contains('\n') {
        return Ok(Edit::new(
            close..close,
            format!("{}{entry}", separator(before)),
        ));
    }
    let close_indent = line_indent(source, close);
    let entry_indent = last_entry_indent(before, &close_indent);
    // The insertion point already sits after the closing paren's own indent, so
    // only the difference between the two indents goes in.
    let lead = entry_indent
        .strip_prefix(close_indent.as_str())
        .unwrap_or(entry_indent.as_str());
    Ok(Edit::new(
        close..close,
        format!("{lead}{entry},\n{close_indent}"),
    ))
}

/// What separates a new entry from the ones already in a one-line dict literal.
fn separator(before: &str) -> &'static str {
    let trimmed = before.trim_end();
    if trimmed.ends_with('(') {
        ""
    } else if trimmed.ends_with(',') {
        " "
    } else {
        ", "
    }
}

/// The indentation of the line `at` sits on.
fn line_indent(source: &str, at: usize) -> String {
    let begin = source
        .get(..at)
        .and_then(|head| head.rfind('\n'))
        .map_or(0, |pos| pos + 1);
    source
        .get(begin..at)
        .unwrap_or_default()
        .chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect()
}

/// The indentation a new entry takes: the last entry's own, or two spaces past
/// the closing paren when the literal carries no entry yet.
fn last_entry_indent(before: &str, close_indent: &str) -> String {
    let trimmed = before.trim_end();
    let line = trimmed.rsplit('\n').next().unwrap_or_default();
    if line.trim() == "(" {
        return format!("{close_indent}  ");
    }
    line.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect()
}
