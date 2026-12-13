//! One Typst diagnostic a query raised, placed in the string its author wrote.

use thiserror::Error;

/// A query's error: Typst's message, the hint it gave, and where the problem
/// sits in the source passed to [`Compiled::new`](crate::expr::Compiled::new).
///
/// The place is the author's, never the wrapper's. `line` 1 is the first line
/// of that source, and `column` counts characters from 1, as an editor's status
/// bar does. A diagnostic whose span lies outside the author's text, which
/// includes the wrapper around it, reports line 1, column 1 rather than a
/// position the author never wrote.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message} (line {line}, column {column})")]
pub struct ExprError {
    /// Typst's own message, such as `unknown variable: rate`.
    pub message: String,
    /// Typst's hint, when it gives one.
    pub hint: Option<String>,
    /// 1-based line in the author's source.
    pub line: usize,
    /// 1-based column in that line, counted in characters.
    pub column: usize,
}

impl ExprError {
    /// An error with no place in the author's text: the message sits on line 1,
    /// column 1.
    pub(crate) fn at_start(message: String) -> Self {
        Self {
            message,
            hint: None,
            line: 1,
            column: 1,
        }
    }
}
