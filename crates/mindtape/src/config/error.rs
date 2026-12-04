//! What a config layer that fails to read, parse or validate reports.
//!
//! For the TOML cases [`ConfigError`] carries the message rather than a
//! `source`, so a caller printing the chain prints it once.
//! [`crate::config`] re-exports it, and the CLI's `diag::from_lib` matches
//! every variant to pick a kind and words.

use thiserror::Error;

use crate::config::ConfigPlace;
use crate::problem::Problem;

/// Errors from loading or locating a config file.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The config file failed to read.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// The config file contained invalid TOML. The TOML error is the message,
    /// not a source, so a caller printing the chain prints it once.
    #[error("parse error: {0}")]
    Parse(toml::de::Error),
    /// A config layer or pack other than the project's own contained invalid
    /// TOML. `origin` names the file, or `pack <name>` for an embedded pack.
    #[error("parse error in {origin}: {error}")]
    ParseIn {
        /// The file path, or `pack <name>`, the TOML error is in.
        origin: String,
        /// The TOML error, in the message rather than a `source` link, which
        /// lets a chain print it once.
        error: toml::de::Error,
    },
    /// The config parsed but failed a semantic check (such as band coverage).
    #[error("invalid config: {}", problems_text(.problems))]
    Invalid {
        /// The problems, in the order the checks found them, each with its own
        /// unknown name and next step.
        problems: Vec<Problem>,
        /// Each problem's place, index for index with [`Self::Invalid::problems`].
        /// One per problem, so a refusal with two stale keys locates both.
        places: Vec<Option<ConfigPlace>>,
    },
}

/// The problems' texts, one per line, for the error's `Display`.
fn problems_text(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

impl ConfigError {
    /// A semantic failure not yet tied to a file.
    #[must_use]
    pub fn invalid(problem: impl Into<Problem>) -> Self {
        let problems = problem.into().into_parts();
        let places = vec![None; problems.len()];
        Self::Invalid { problems, places }
    }

    /// `self` with `next` as what to try next for its last problem, when it is
    /// [`ConfigError::Invalid`].
    #[must_use]
    pub fn with_hint(mut self, next: impl Into<Box<str>>) -> Self {
        if let Self::Invalid { problems, .. } = &mut self
            && let Some(problem) = problems.last_mut()
        {
            problem.hint = Some(next.into().to_string());
        }
        self
    }
}

impl From<toml::de::Error> for ConfigError {
    fn from(error: toml::de::Error) -> Self {
        Self::Parse(error)
    }
}
