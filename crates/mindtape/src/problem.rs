//! One config problem, holding the message and what an unknown name in it
//! could have been. The CLI turns the second into `hint:` lines, so no message
//! carries a `did you mean` clause of its own.

use std::fmt;
use std::ops::Deref;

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
}

impl Problem {
    /// A problem that has no unknown name to suggest.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            unknown: None,
            hint: None,
        }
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

    /// `problems` as one problem: the texts joined one per line, and the
    /// first one's unknown name and next step.
    #[must_use]
    pub fn join(problems: Vec<Self>) -> Self {
        let text = problems
            .iter()
            .map(|problem| problem.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let first = problems.into_iter().next();
        let unknown = first.as_ref().and_then(|first| first.unknown.clone());
        let hint = first.and_then(|first| first.hint);
        Self {
            text,
            unknown,
            hint,
        }
    }
}

#[cfg(test)]
#[path = "problem_tests.rs"]
mod tests;
