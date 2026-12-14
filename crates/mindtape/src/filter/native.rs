//! The Typst-native filter dialect: how a source opts in, the words its
//! prelude keeps, the view functions, and the values the caller computes ahead
//! of time.
//!
//! # Detection
//!
//! [`looks_native`] decides lexically. It never evaluates the source. A source
//! is native when it spells one of these, outside a string literal and outside
//! a comment:
//!
//! - `and`, `or`, `not`, `none`, `in`, `let`, `calc`, or a record read
//!   (`task.` / `tasks.`)
//! - a Typst-only call: `datetime(`, `duration(`, `regex(`, `type(`, `str(`,
//!   `int(`, `repr(`
//! - a method call: `.contains(`, `.filter(`, `.any(`, `.map(`, `.at(`,
//!   `.len(`, `.starts-with(`, and their neighbours
//! - the closure arrow `=>`
//!
//! Every other source keeps the old path. The rule stays conservative on
//! purpose. A saved query that parsed before this dialect existed still goes
//! through [`crate::filter::codegen`], even when Typst would also accept it.
//! The two languages disagree on what `status == "wip"` compares. A source
//! with no native marker that the old parser rejects stays an old parse error.
//! Only a marker opts a project into the new engine.
//!
//! # The words, views and computed calls
//!
//! [`words`] writes the prelude lines every native source may read.
//! [`view_functions`] writes one function per view it reaches and the
//! `in_view` dispatcher. It refuses a cycle. [`dynamics`] and
//! [`dynamic_dispatch`] turn the literal `changed()`, `touches()` and
//! `count_paths()` calls into parameters, since only Rust can compute them.
//! The three parts live in their own modules for the file-size gate.

pub(crate) use super::native_prelude::{dynamic_dispatch, dynamics, values, words};
pub(crate) use super::native_view::view_functions;

use crate::config::Config;
use crate::filter::FilterError;

use super::native_scan::{self, Scan};
use super::views::{Desugared, Shift};

/// A filter source read as Typst, with the static facts introspection reads.
#[derive(Debug, Clone)]
pub(crate) struct Native {
    /// The author's text, with `@name` already rewritten to `in_view("name")`.
    pub(crate) source: String,
    /// The static facts, read once.
    pub(crate) scan: Scan,
    /// The author's text before `@name` became `in_view("name")`.
    original: String,
    /// Where each rewrite moved. A diagnostic reads the author's place
    /// through it.
    shifts: Vec<Shift>,
    /// Where each `x-<ns>` path became `__mt_extra("<name>")`. Applied before
    /// `shifts`, which map the desugared text back to the author's.
    leaf_shifts: Vec<Shift>,
}

impl Native {
    /// Read `desugared` (the author's `original` with `@name` rewritten) as a
    /// native filter.
    pub(crate) fn parse(original: &str, desugared: Desugared) -> Self {
        let scan = native_scan::scan(&desugared.text);
        let (source, leaf_shifts) = rewrite(&desugared.text);
        Self {
            scan,
            source,
            original: original.to_owned(),
            shifts: desugared.shifts,
            leaf_shifts,
        }
    }

    /// Point `err` at the author's own text when its place lies after an
    /// `@name` rewrite. Without this, `@v and stauts` would report the column
    /// of the longer `in_view("v")` the author never wrote.
    pub(crate) fn relocate(&self, err: &mut crate::expr::ExprError) {
        if self.shifts.is_empty() && self.leaf_shifts.is_empty() {
            return;
        }
        let Some(offset) = crate::expr::byte_offset(&self.source, err.line, err.column) else {
            return;
        };
        let mapped = remap(&self.shifts, remap(&self.leaf_shifts, offset));
        if let Some((line, column)) = crate::expr::line_column(&self.original, mapped) {
            err.line = line;
            err.column = column;
        }
    }
}

/// Map a byte offset in the desugared source to the author's source. An offset
/// inside a rewrite points at its `@`, the character the author wrote.
fn remap(shifts: &[Shift], offset: usize) -> usize {
    // `in_view("name")` is always longer than `@name`, so every shift only
    // moves a later offset back.
    let mut delta: usize = 0;
    for shift in shifts {
        if offset < shift.rewritten.start {
            break;
        }
        if offset < shift.rewritten.end {
            return shift.original.start;
        }
        delta += shift.rewritten.len() - shift.original.len();
    }
    offset.saturating_sub(delta)
}

/// Refuse a string the native source compares with `status` that the legend
/// does not declare, matching the old walk's check. An empty legend accepts
/// any status.
///
/// # Errors
/// [`FilterError::UnknownStatus`] for the first undeclared literal.
pub(crate) fn check_statuses(
    scan: &Scan,
    legend: &crate::config::Legend,
) -> Result<(), FilterError> {
    if legend.entries.is_empty() {
        return Ok(());
    }
    let declared = |value: &str| legend.entries.iter().any(|entry| entry.value == value);
    let known: Vec<&str> = legend
        .entries
        .iter()
        .map(|entry| entry.value.as_str())
        .collect();
    for value in &scan.status_literals {
        if !declared(value) {
            return Err(FilterError::UnknownStatus {
                value: value.clone(),
                unknown: crate::suggest::Unknown::among(value, known.iter().copied()),
            });
        }
    }
    Ok(())
}

/// Whether `source` opts into the native dialect. See the module docs for the
/// rule and why it errs toward the old path.
pub(crate) fn looks_native(source: &str) -> bool {
    let chars: Vec<char> = source.chars().collect();
    let mut index = 0;
    while let Some(&ch) = chars.get(index) {
        if let Some(after) = skip_literal(&chars, index) {
            index = after;
            continue;
        }
        match ch {
            '=' if chars.get(index + 1) == Some(&'>') => return true,
            '.' => {
                let start = index + 1;
                let end = ident_end(&chars, start);
                let name: String = chars
                    .get(start..end)
                    .map_or_else(String::new, |slice| slice.iter().collect());
                if METHODS.contains(&name.as_str()) && next_is(&chars, end, '(') {
                    return true;
                }
                index = end.max(index + 1);
            }
            c if ident_start(c) => {
                let end = ident_end(&chars, index);
                let name: String = chars
                    .get(index..end)
                    .map_or_else(String::new, |slice| slice.iter().collect());
                // A bare `task` or `tasks` is a field read in a language that
                // has no such field, so only a record access opts in. Without
                // the dot, an old `task == "x"` keeps the old parser's
                // unknown-field refusal instead of silently comparing a record
                // with a string.
                if (name == "task" || name == "tasks") && next_is(&chars, end, '.') {
                    return true;
                }
                // `datetime.today()` is a Typst associated function; the old
                // parser reads it as a call it does not know.
                if name == "datetime" && next_is(&chars, end, '.') {
                    return true;
                }
                if KEYWORDS.contains(&name.as_str()) {
                    return true;
                }
                if CALLS.contains(&name.as_str()) && next_is(&chars, end, '(') {
                    return true;
                }
                index = end;
            }
            _ => index += 1,
        }
    }
    false
}

/// Words that only the native dialect has, as whole identifiers. `task` and
/// `tasks` opt in through [`next_is`] instead: the bare names are not
/// markers, because an old expression could spell one as an unknown field.
const KEYWORDS: [&str; 7] = ["and", "or", "not", "none", "in", "let", "calc"];

/// A bare call Typst has and the old language does not.
const CALLS: [&str; 7] = [
    "datetime", "duration", "regex", "type", "str", "int", "repr",
];

/// Methods whose call opts a source into the native dialect. A plain field
/// access (`status.name`) stays old.
const METHODS: [&str; 18] = [
    "contains",
    "filter",
    "any",
    "all",
    "map",
    "fold",
    "reduce",
    "at",
    "len",
    "starts-with",
    "ends-with",
    "split",
    "join",
    "keys",
    "values",
    "display",
    "trim",
    "first",
];

pub(super) fn ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

/// The index after a string literal or comment starting at `index`, when one
/// starts there. A scanner that copies text and one that only reads both skip
/// literals and comments the same way.
pub(super) fn skip_literal(chars: &[char], index: usize) -> Option<usize> {
    match chars.get(index) {
        Some('"') => Some(skip_string(chars, index)),
        Some('/') if chars.get(index + 1) == Some(&'/') => Some(skip_line_comment(chars, index)),
        Some('/') if chars.get(index + 1) == Some(&'*') => Some(skip_block_comment(chars, index)),
        _ => None,
    }
}

pub(super) fn ident_end(chars: &[char], start: usize) -> usize {
    let mut end = start;
    while chars
        .get(end)
        .is_some_and(|&ch| ch.is_alphanumeric() || matches!(ch, '_' | '-'))
    {
        end += 1;
    }
    end
}

/// Whether the next non-space character is `mark`: `(` for a call, `.` for a
/// record read.
fn next_is(chars: &[char], mut index: usize, mark: char) -> bool {
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    chars.get(index) == Some(&mark)
}

pub(super) fn skip_string(chars: &[char], mut index: usize) -> usize {
    index += 1;
    while let Some(&ch) = chars.get(index) {
        match ch {
            '\\' => index += 2,
            '"' => return index + 1,
            _ => index += 1,
        }
    }
    index
}

pub(super) fn skip_line_comment(chars: &[char], mut index: usize) -> usize {
    while chars.get(index).is_some_and(|&ch| ch != '\n') {
        index += 1;
    }
    index
}

pub(super) fn skip_block_comment(chars: &[char], mut index: usize) -> usize {
    index += 2;
    let mut depth = 1;
    while index < chars.len() {
        if chars.get(index) == Some(&'/') && chars.get(index + 1) == Some(&'*') {
            depth += 1;
            index += 2;
        } else if chars.get(index) == Some(&'*') && chars.get(index + 1) == Some(&'/') {
            depth -= 1;
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    index
}

/// The function name that holds view `name`.
pub(crate) fn view_function_name(config: &Config, name: &str) -> String {
    let index = config
        .views
        .keys()
        .position(|known| known == name)
        .unwrap_or_default();
    format!("__mt_view_{index}")
}

/// Rewrite every `x-<ns>` path in `source`, answering the new text and the
/// byte ranges each rewrite moved.
///
/// `x-assignee.kind` names a dictionary item's property, and `x-reviewed.at` a
/// declared record leaf. Neither is a plain Typst record read: the task record
/// holds the slot's raw value, not the property or the leaf. The native source
/// spells the leaf as `__mt_extra("<name>")` instead, and the prelude dispatches
/// that call to the value the caller computed in Rust. A diagnostic reads the
/// ranges to point at the author's own line and column.
///
/// Only a bare `x-` chain and the record-prefixed `task.` form rewrite. A
/// method call ends the chain: `x-assignee.roles.contains("x")` rewrites
/// `x-assignee.roles` and leaves the call alone.
pub(super) fn rewrite(source: &str) -> (String, Vec<Shift>) {
    let chars: Vec<char> = source.chars().collect();
    let offsets: Vec<usize> = source
        .char_indices()
        .map(|(index, _)| index)
        .chain([source.len()])
        .collect();
    let mut out = String::with_capacity(source.len() + 32);
    let mut shifts = Vec::new();
    let mut index = 0;
    let mut copied = 0;
    let byte = |position: usize| offsets.get(position).copied().unwrap_or(source.len());
    while let Some(&ch) = chars.get(index) {
        if let Some(after) = skip_literal(&chars, index) {
            index = after;
            continue;
        }
        match ch {
            c if ident_start(c) => {
                let end = ident_end(&chars, index);
                let Some((chain_end, name)) = extra_chain(&chars, index, end) else {
                    index = end;
                    continue;
                };
                let span = source.get(byte(copied)..byte(index)).unwrap_or_default();
                out.push_str(span);
                let rewritten_start = out.len();
                out.push_str("__mt_extra(\"");
                out.push_str(&name);
                out.push_str("\")");
                shifts.push(Shift {
                    original: byte(index)..byte(chain_end),
                    rewritten: rewritten_start..out.len(),
                });
                copied = chain_end;
                index = chain_end;
            }
            _ => index += 1,
        }
    }
    out.push_str(source.get(byte(copied)..).unwrap_or_default());
    (out, shifts)
}

/// The end and dotted name of an extra path starting at `start`, or `None`
/// when the identifier at `start` does not begin one.
fn extra_chain(chars: &[char], start: usize, end: usize) -> Option<(usize, String)> {
    let root: String = chars.get(start..end)?.iter().collect();
    if root == "task" {
        let dot = skip_space(chars, end);
        if chars.get(dot) != Some(&'.') {
            return None;
        }
        let field_start = skip_space(chars, dot + 1);
        let field_end = ident_end(chars, field_start);
        let field: String = chars.get(field_start..field_end)?.iter().collect();
        if !field.starts_with("x-") {
            return None;
        }
        segments(chars, field, field_end)
    } else if root.starts_with("x-") {
        segments(chars, root, end)
    } else {
        None
    }
}

/// The path starting at `root`, whose own end is `end`, or `None` when no
/// `.field` follows it.
fn segments(chars: &[char], root: String, end: usize) -> Option<(usize, String)> {
    let mut parts = vec![root];
    let mut last_end = end;
    let mut cursor = end;
    loop {
        let dot = skip_space(chars, cursor);
        if chars.get(dot) != Some(&'.') {
            break;
        }
        let start = skip_space(chars, dot + 1);
        let end = ident_end(chars, start);
        if end == start {
            break;
        }
        // A method call is the value's own, not a record key.
        let after = skip_space(chars, end);
        if chars.get(after) == Some(&'(') {
            break;
        }
        let part: String = chars.get(start..end)?.iter().collect();
        parts.push(part);
        last_end = end;
        cursor = end;
    }
    (parts.len() > 1).then(|| (last_end, parts.join(".")))
}

/// The next non-space character index at or after `index`.
fn skip_space(chars: &[char], mut index: usize) -> usize {
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    index
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
