//! View-reference sugar for the filter language.
//!
//! Two lexical/structural helpers that keep the `@name` view sugar out of the
//! evaluator proper:
//!
//! - [`desugar_with_map`] rewrites `@name` to `in_view("name")` at parse time,
//!   skipping any `@` inside a string literal, so [`crate::filter::Filter`] and
//!   evalexpr only ever see the `in_view(...)` form. It also records where each
//!   rewrite landed, so a diagnostic in the rewritten source can report the
//!   author's own column instead of the longer call's.
//! - [`collect_view_refs`] walks a parsed tree and collects the view names that
//!   its `in_view(...)` calls reference, for load-time resolution and cycle
//!   checks.

use std::ops::Range;

use evalexpr::{DefaultNumericTypes, Node, Operator};

use crate::filter::expr::extract_literal;

/// A source with every `@name` rewritten, and the byte ranges that rewrite
/// moved.
#[derive(Debug, Clone, Default)]
pub(crate) struct Desugared {
    /// The rewritten source.
    pub(crate) text: String,
    /// One entry per `@name` that became `in_view("name")`, in source order.
    pub(crate) shifts: Vec<Shift>,
}

/// Where one `@name` started and where its `in_view("name")` landed. Ranges
/// are byte offsets, original first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shift {
    /// The `@name` in the author's source, `@` included.
    pub(crate) original: Range<usize>,
    /// The `in_view("name")` in the rewritten source.
    pub(crate) rewritten: Range<usize>,
}

/// The rewritten text alone, for the tests that only read the spelling.
#[cfg(test)]
#[must_use]
pub(crate) fn desugar_view_refs(expr: &str) -> String {
    desugar_with_map(expr).text
}

/// [`desugar_with_map`], also answering the ranges each rewrite moved so a
/// caller can map a diagnostic place back to the author's text.
#[must_use]
pub(crate) fn desugar_with_map(expr: &str) -> Desugared {
    let mut out = String::with_capacity(expr.len() + 16);
    let mut shifts = Vec::new();
    let mut chars = expr.char_indices().peekable();
    let mut in_string = false;
    while let Some((idx, ch)) = chars.next() {
        if in_string {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, escaped)) = chars.next() {
                    out.push(escaped);
                }
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push('"');
            }
            '@' => {
                let name_start = idx + ch.len_utf8();
                let mut name_end = name_start;
                while let Some(&(next_idx, next)) = chars.peek() {
                    if next.is_ascii_alphanumeric() || next == '_' || next == '-' {
                        name_end = next_idx + next.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                if name_end > name_start {
                    let rewritten_start = out.len();
                    out.push_str("in_view(\"");
                    out.push_str(&expr[name_start..name_end]);
                    out.push_str("\")");
                    shifts.push(Shift {
                        original: idx..name_end,
                        rewritten: rewritten_start..out.len(),
                    });
                } else {
                    out.push('@');
                }
            }
            _ => out.push(ch),
        }
    }
    Desugared { text: out, shifts }
}

/// Collect the view names referenced by `in_view("name")` calls anywhere in
/// `node`, appending to `out` in traversal order (may contain duplicates).
pub(crate) fn collect_view_refs(node: &Node<DefaultNumericTypes>, out: &mut Vec<String>) {
    if let Operator::FunctionIdentifier { identifier } = node.operator()
        && identifier == "in_view"
        && let [arg] = node.children()
        && let Ok(name) = extract_literal(arg)
    {
        out.push(name);
    }
    for child in node.children() {
        collect_view_refs(child, out);
    }
}

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;
