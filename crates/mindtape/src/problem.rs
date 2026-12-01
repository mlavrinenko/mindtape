//! One config problem, holding the message and what an unknown name in it
//! could have been. The CLI turns the second into `hint:` lines, so no message
//! carries a `did you mean` clause of its own. [`Problem::join`] folds more
//! than one into a single message and keeps each part's own unknown name and
//! next step. The CLI prints every hint under the problem it belongs to.

use std::fmt;
use std::ops::Deref;
use std::path::Path;

use crate::suggest::Unknown;

/// A problem found while checking a config or a filter, led by the dotted key
/// it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The message, without a did-you-mean or a list of legal names.
    pub text: String,
    /// The nearest known name and the legal names, for an unknown name.
    pub unknown: Option<Unknown>,
    /// What to try next, when the problem has an obvious next step.
    pub hint: Option<String>,
    /// The problems [`Problem::join`] folded into this one, in order, each
    /// with its own unknown name and next step. Empty when this problem is one
    /// problem.
    pub parts: Vec<Self>,
}

impl Problem {
    /// A problem that has no unknown name to suggest.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            unknown: None,
            hint: None,
            parts: Vec::new(),
        }
    }

    /// A problem led by `path`, the file it is about: `<path>: <text>`.
    #[must_use]
    pub fn at(path: &Path, text: impl fmt::Display) -> Self {
        Self::new(format!("{}: {text}", crate::display_path(path)))
    }

    /// `self` with what the unknown name could have been. Empty when the
    /// caller has nothing to offer, and the code then skips the hint.
    #[must_use]
    pub fn with(mut self, unknown: Unknown) -> Self {
        if unknown.nearest.is_some() || !unknown.names.is_empty() {
            self.unknown = Some(unknown);
        }
        self
    }

    /// `self` with the next step a reader should take.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl From<String> for Problem {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&str> for Problem {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl Deref for Problem {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl PartialEq<str> for Problem {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for Problem {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl Problem {
    /// `self` led by the dotted key it is about: `<key>: <text>`.
    #[must_use]
    pub fn under(mut self, key: &str) -> Self {
        self.text = format!("{key}: {}", self.text);
        self
    }

    /// `problems` as one problem: the texts joined one per line, and each
    /// part's own unknown name and next step kept in [`Problem::parts`]. The
    /// joined problem's own `unknown` and `hint` are the first part's.
    #[must_use]
    pub fn join(problems: Vec<Self>) -> Self {
        let text = problems
            .iter()
            .map(|problem| problem.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let first = problems.first();
        let unknown = first.and_then(|first| first.unknown.clone());
        let hint = first.and_then(|first| first.hint.clone());
        Self {
            text,
            unknown,
            hint,
            parts: problems,
        }
    }

    /// `self` as the problems it stands for: the parts [`Problem::join`] folded
    /// in, or `self` alone.
    #[must_use]
    pub fn into_parts(self) -> Vec<Self> {
        if self.parts.is_empty() {
            vec![self]
        } else {
            self.parts
        }
    }
}

#[cfg(test)]
#[path = "problem_tests.rs"]
mod tests;
