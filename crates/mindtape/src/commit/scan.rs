//! Static reads of a commit-rule source: the state wrappers `head(...)`,
//! `staged(...)` and `worktree(...)`, the calls that read the working tree,
//! and the literal `count_paths(files, ...)` calls.
//!
//! The scan finds a wrapper lexically so its inner expression can carry
//! `@view` sugar before the filter parser rewrites it. The scan reads
//! `count_paths` from the syntax tree after replacing every wrapper. A
//! wrapper's own filter never reaches the commit query's `count_paths`
//! dispatcher.

use std::ops::Range;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{LinkedNode, SyntaxKind};

use crate::filter::native::{ident_end, ident_start, skip_literal, skip_space};

/// The state wrapper names, in the order an error lists them.
pub(crate) const STATES: [&str; 3] = ["head", "staged", "worktree"];

/// Where one rewrite moved. Byte ranges, original first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shift {
    pub(crate) original: Range<usize>,
    pub(crate) rewritten: Range<usize>,
}

/// One `head(...)`, `staged(...)` or `worktree(...)` call in the author's
/// source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateCallScan {
    pub(crate) name: &'static str,
    /// The whole call, from its name through its closing `)`.
    pub(crate) call: Range<usize>,
    /// The text between the parentheses.
    pub(crate) inner: Range<usize>,
    /// Whether a top-level comma gives the wrapper more than one argument.
    pub(crate) comma: bool,
}

/// What a static scan refused, at a byte offset in the source it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScanError {
    pub(crate) problem: String,
    pub(crate) hint: Option<String>,
    pub(crate) offset: usize,
}

/// One literal `count_paths(files, ...)` call in the commit's outer source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CountCallScan {
    pub(crate) offset: usize,
    pub(crate) sets: Vec<String>,
}

/// `problem` at `offset` in `source`, as the Typst error a commit expression
/// carries.
pub(crate) fn error_at(
    source: &str,
    offset: usize,
    problem: impl Into<String>,
    hint: Option<String>,
) -> crate::filter::FilterError {
    let (line, column) = crate::expr::line_column(source, offset).unwrap_or((1, 1));
    crate::filter::FilterError::Expr(crate::expr::ExprError {
        message: problem.into(),
        hint,
        line,
        column,
    })
}

/// The source's characters beside their byte offsets, so one scan yields
/// both a byte range and a line and column.
struct Text<'a> {
    source: &'a str,
    chars: Vec<char>,
    offsets: Vec<usize>,
}

impl<'a> Text<'a> {
    fn new(source: &'a str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let offsets = source
            .char_indices()
            .map(|(index, _)| index)
            .chain([source.len()])
            .collect();
        Self {
            source,
            chars,
            offsets,
        }
    }

    fn byte(&self, index: usize) -> usize {
        self.offsets
            .get(index)
            .copied()
            .unwrap_or(self.source.len())
    }

    fn slice(&self, range: Range<usize>) -> &'a str {
        self.source
            .get(self.byte(range.start)..self.byte(range.end))
            .unwrap_or_default()
    }
}

/// Whether `start` follows a dot, ignoring spaces.
fn after_dot(chars: &[char], start: usize) -> bool {
    let mut index = start;
    while index > 0 {
        index -= 1;
        let Some(&ch) = chars.get(index) else { break };
        if ch.is_whitespace() {
            continue;
        }
        return ch == '.';
    }
    false
}

/// Every wrapper call in `source`, outermost only. A wrapper inside another
/// wrapper's argument stays part of that argument. The inner filter parser
/// refuses it.
///
/// # Errors
/// A wrapper whose opening `(` never closes.
pub(crate) fn state_calls(source: &str) -> Result<Vec<StateCallScan>, ScanError> {
    let text = Text::new(source);
    let mut calls = Vec::new();
    let mut index = 0;
    while let Some(&ch) = text.chars.get(index) {
        if let Some(after) = skip_literal(&text.chars, index) {
            index = after;
            continue;
        }
        if ident_start(ch) {
            let end = ident_end(&text.chars, index);
            let word = text.slice(index..end);
            if let Some(name) = STATES.iter().find(|name| **name == word)
                && !after_dot(&text.chars, index)
            {
                let open = skip_space(&text.chars, end);
                if text.chars.get(open) == Some(&'(') {
                    let Some((close, comma)) = paren_end(&text, open) else {
                        return Err(ScanError {
                            problem: format!("{name}() is missing its closing ')'"),
                            hint: None,
                            offset: text.byte(open),
                        });
                    };
                    calls.push(StateCallScan {
                        name,
                        call: text.byte(index)..text.byte(close + 1),
                        inner: text.byte(open + 1)..text.byte(close),
                        comma,
                    });
                    index = close + 1;
                    continue;
                }
            }
            index = end;
            continue;
        }
        index += 1;
    }
    Ok(calls)
}

/// The closing `)` of the call opened at `open`, and whether a top-level comma
/// separated arguments inside it.
fn paren_end(text: &Text<'_>, open: usize) -> Option<(usize, bool)> {
    let chars = &text.chars;
    let mut paren = 0_usize;
    let mut bracket = 0_usize;
    let mut brace = 0_usize;
    let mut comma = false;
    let mut index = open;
    while index < chars.len() {
        if let Some(after) = skip_literal(chars, index) {
            index = after;
            continue;
        }
        match chars.get(index) {
            Some('(') => paren += 1,
            Some(')') => {
                paren = paren.saturating_sub(1);
                if paren == 0 && bracket == 0 && brace == 0 {
                    return Some((index, comma));
                }
            }
            Some('[') => bracket += 1,
            Some(']') => bracket = bracket.saturating_sub(1),
            Some('{') => brace += 1,
            Some('}') => brace = brace.saturating_sub(1),
            Some(',') if paren == 1 && bracket == 0 && brace == 0 => comma = true,
            _ => {}
        }
        index += 1;
    }
    None
}

/// Whether `source` calls `worktree(...)` or `changed(...)` anywhere, nested
/// inside a state wrapper included.
#[must_use]
pub(crate) fn calls_worktree_or_changed(source: &str) -> bool {
    let text = Text::new(source);
    let mut index = 0;
    while let Some(&ch) = text.chars.get(index) {
        if let Some(after) = skip_literal(&text.chars, index) {
            index = after;
            continue;
        }
        if ident_start(ch) {
            let end = ident_end(&text.chars, index);
            let word = text.slice(index..end);
            if matches!(word, "worktree" | "changed")
                && !after_dot(&text.chars, index)
                && text.chars.get(skip_space(&text.chars, end)) == Some(&'(')
            {
                return true;
            }
            index = end;
            continue;
        }
        index += 1;
    }
    false
}

/// The first byte offset of the identifier `name` outside strings and
/// comments.
#[must_use]
pub(crate) fn find_identifier(source: &str, name: &str) -> Option<usize> {
    let text = Text::new(source);
    let mut index = 0;
    while let Some(&ch) = text.chars.get(index) {
        if let Some(after) = skip_literal(&text.chars, index) {
            index = after;
            continue;
        }
        if ident_start(ch) {
            let end = ident_end(&text.chars, index);
            if text.slice(index..end) == name {
                return Some(text.byte(index));
            }
            index = end;
            continue;
        }
        index += 1;
    }
    None
}

/// Map a byte offset in the rewritten source back to the original source.
#[must_use]
pub(crate) fn map_offset(shifts: &[Shift], offset: usize) -> usize {
    let mut delta: isize = 0;
    for shift in shifts {
        if offset < shift.rewritten.start {
            break;
        }
        if offset < shift.rewritten.end {
            return shift.original.start;
        }
        delta += (shift.rewritten.len() as isize) - (shift.original.len() as isize);
    }
    (offset as isize - delta).max(0).cast_unsigned()
}

/// Every literal `count_paths(files, ...)` call in `source`, in source order.
/// A syntax error returns no calls. The Typst compile then reports it with
/// its own place.
///
/// # Errors
/// A `count_paths` call whose field is not `files`, or whose path sets are not
/// quoted strings.
pub(crate) fn count_path_calls(source: &str) -> Result<Vec<CountCallScan>, ScanError> {
    let root = typst_syntax::parse_code(source);
    let (errors, _warnings) = root.errors_and_warnings();
    if !errors.is_empty() {
        return Ok(Vec::new());
    }
    let linked = LinkedNode::new(&root);
    let mut calls = Vec::new();
    walk_counts(&linked, &mut calls)?;
    Ok(calls)
}

fn walk_counts(node: &LinkedNode<'_>, calls: &mut Vec<CountCallScan>) -> Result<(), ScanError> {
    let raw = node.get();
    if raw.kind() == SyntaxKind::FuncCall
        && let Some(ast::Expr::FuncCall(call)) = ast::Expr::from_untyped(raw)
        && let ast::Expr::Ident(callee) = call.callee()
        && callee.as_str() == "count_paths"
    {
        calls.push(read_count_call(call, node.range().start)?);
    }
    for child in node.children() {
        walk_counts(&child, calls)?;
    }
    Ok(())
}

const COUNT_EXAMPLE: &str = "count_paths(files, \"@source\")";

fn read_count_call(call: ast::FuncCall<'_>, offset: usize) -> Result<CountCallScan, ScanError> {
    let invalid = |problem: String, hint: Option<&str>| ScanError {
        problem,
        hint: hint.map(str::to_owned),
        offset,
    };
    let mut positional = Vec::new();
    for arg in call.args().items() {
        match arg {
            ast::Arg::Pos(expr) => positional.push(expr),
            _ => {
                return Err(invalid(
                    "count_paths() reads its field and path sets positionally".to_owned(),
                    Some(COUNT_EXAMPLE),
                ));
            }
        }
    }
    let Some((field, sets)) = positional.split_first() else {
        return Err(invalid(
            "count_paths() needs files and then path sets".to_owned(),
            Some(COUNT_EXAMPLE),
        ));
    };
    match field {
        ast::Expr::Ident(ident) if ident.as_str() == "files" => {}
        ast::Expr::Ident(ident) => {
            return Err(invalid(
                format!("count_paths() counts 'files', not '{}'", ident.as_str()),
                Some(COUNT_EXAMPLE),
            ));
        }
        _ => {
            return Err(invalid(
                "count_paths() reads a field by name, such as files".to_owned(),
                Some(COUNT_EXAMPLE),
            ));
        }
    }
    let mut literals = Vec::with_capacity(sets.len());
    for arg in sets {
        let ast::Expr::Str(text) = arg else {
            return Err(invalid(
                "count_paths() reads its path sets as quoted strings".to_owned(),
                Some(COUNT_EXAMPLE),
            ));
        };
        literals.push(text.get().to_string());
    }
    Ok(CountCallScan {
        offset,
        sets: literals,
    })
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
