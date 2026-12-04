//! How `mt` reports a problem. This module builds a line for stderr as a
//! [`Diag`] and [`render`] prints it, so a message can't leave the format.
//! Every command returns `Result<_, Diag>`, and clippy refuses
//! `std::io::stderr` outside this folder, so no line reaches stderr unrendered.
//!
//! ```text
//! error: <what failed>: '<value>'[: <why>]
//! hint: <the next step>
//! note: <context, no action>
//! warning: <same shape as error; nothing was refused>
//! ```
//!
//! - The text is a `&'static str`, so no value can enter it by formatting. A
//!   value the user typed goes through [`Diag::value`] or [`Diag::context`],
//!   which single-quote it the way a shell takes it back: `'it'\''s'`.
//!   [`Diag::values`] takes a list and quotes each entry: `'a', 'b'`.
//! - A field or rule name is bare: [`Diag::rule`].
//! - A problem tied to a file starts with its place: [`Diag::at`] renders
//!   `error: tasks/x.typ:2: rules.one-wip: <message>`.
//! - A cause chain joins into the one line with `: `. Rust's `Error:` and
//!   `Caused by:` never print, because `main` returns an `ExitCode`.
//! - A message may report more than one problem ([`Diag::problem`]), each its
//!   own `error:` line with its own hints. The first takes the message line.
//! - At most two hints per problem, each a [`Hint`]: a sentence, a command to
//!   run, a did-you-mean, or the names to choose from (`use one of: a, b`).
//!   Typst's own hints on an error ([`Diag::typst_hints`]) come on top of that,
//!   verbatim.
//! - Words that are not ours, such as Typst's message, are not a `&'static str`,
//!   so [`Diag::verbatim`] takes them whole, after the place:
//!   `error: tasks/x.typ:2:3: unexpected argument: titel`.
//! - A read or write that failed is [`Diag::cannot_read`] or
//!   [`Diag::cannot_write`]: `error: can't read: 'nope.typ': no such file or
//!   directory`. [`Diag::io`] adds the OS reason to any other message.
//! - The [`Kind`] decides the exit code: 2 when the command line was wrong
//!   ([`Diag::usage`]), 1 when the project refused the work or it failed
//!   ([`Diag::refused`], [`Diag::failed`]). No command picks a number.
//! - For a write command, `error:` means the command left that task unchanged.
//!   A batch of many targets ends with one [`Diag::batch`] summary. A
//!   single target gets none.
//! - Colour goes on the prefix only, when stderr is a terminal or `--color`
//!   says so.
//!
//! # Files
//!
//! - `hint.rs`: [`Hint`], [`Note`] and [`Command`], the lines under an error.
//! - `json.rs`: a [`Diag`] as a JSON object, for `--json` reports.
//! - `render.rs`: the renderer and the one writer to stderr.
//! - `summary.rs`, `summary_tests.rs`: the closing count of a command that
//!   found more than one problem, and the exit status of a command it ran.
//! - `io.rs`: the failed read or write and the OS's reason for it.
//! - `prompt.rs`: the confirmation question. A prompt is not a diagnostic, so
//!   it has no prefix, and it is the one line stderr gets that isn't a `Diag`.
//! - `cleanup.rs`: a typst-cleanup error into a `Diag`, every unpinnable file named.
//! - `from_lib.rs` and `filter_diag.rs`: library errors into a [`Diag`].
//! - `quoting.rs`: the quoted form of a filter whose bare word the user meant
//!   as text, for the hint under `unknown field`.
//! - `from_lib_tests.rs`: unit tests for the library-error conversions.
//! - `from_lib_config_tests.rs`: a config that fails a check, one line each.
//! - `from_lib_writable_tests.rs`: the `WritableError` conversion.
//! - `from_lib_hint_tests.rs`: a breach's library hint, rendered as a `hint:` line.
//! - `tests.rs`, `tests_cleanup.rs`, `tests_dict.rs`, `tests_fill.rs`: unit tests.
mod cleanup;
mod filter_diag;
mod from_lib;
mod hint;
mod io;
#[cfg(test)]
pub(crate) use io::{NOT_FOUND, PATH_NOT_FOUND};
mod json;
#[allow(
    clippy::disallowed_methods,
    reason = "the confirmation prompt is the one stderr line that is not a Diag"
)]
mod prompt;
mod quoting;
#[allow(
    clippy::disallowed_methods,
    reason = "the renderer, and emit_text for a report, own stderr"
)]
mod render;
mod summary;

use std::fmt;
use std::path::{Path, PathBuf};

pub(crate) use filter_diag::filter;
pub(crate) use hint::{Command, Hint, Note};
pub(crate) use json::ProblemJson;
pub(crate) use prompt::confirm;
pub(crate) use render::{
    emit, emit_note, emit_text, line, quote, report, shell_word, stderr_is_terminal,
};
pub(crate) use summary::dedupe_notes;

/// The `next:` line a command prints on stdout when it points at the command to
/// run next, as `mt init` does. A successful command is not a [`Diag`], so this
/// returns the line for its caller to print.
pub(crate) fn next_line(text: impl fmt::Display) -> String {
    format!("next: {text}")
}

/// The `hint:` line a read command prints on stdout at a dead end, quoting a
/// command the same way a refusal's hint does.
pub(crate) fn hint_line(text: impl fmt::Display) -> String {
    format!("hint: {text}")
}

/// The refusal for a name the project does not declare: the nearest known name
/// when one is close, else the command that lists every one.
pub(crate) fn unknown_name(
    kind: &'static str,
    name: &str,
    known: &[&str],
    listing: &'static [&'static str],
    purpose: &'static str,
) -> Diag {
    let hint = listing
        .iter()
        .fold(Command::mt(), |cmd, word| cmd.word(word));
    let hint = Hint::run(hint, purpose);
    Diag::usage(kind)
        .value(name)
        .did_you_mean_or(name, known, hint)
}

/// A command's result, or the [`Diag`] `main` prints.
pub(crate) type Result<T, E = Diag> = std::result::Result<T, E>;

/// What kind of problem a [`Diag`] reports, which decides the exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The command line was wrong: an unknown command, status, view or field,
    /// a filter that doesn't parse, missing targets. Exit 2, as clap's own.
    Usage,
    /// The project's rules refused the work. Exit 1.
    Refused,
    /// The work failed, on a missing task, I/O, git or a broken config. Exit 1.
    Failed,
    /// The command did not refuse the work. Printed with [`emit`]. Returned as
    /// an error it exits 1.
    Warning,
}

impl Kind {
    /// The process exit code for this kind.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Usage => 2,
            Self::Refused | Self::Failed | Self::Warning => 1,
        }
    }

    /// The line prefix, without its colon.
    fn label(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Usage | Self::Refused | Self::Failed => "error",
        }
    }
}

/// A batch summary's counts: `flipped 1 of 3 tasks; 2 failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tally {
    done: usize,
    total: usize,
}

/// Where a problem sits.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// A file, with its line and column when known.
    File {
        path: PathBuf,
        line: Option<usize>,
        col: Option<usize>,
    },
    /// A place with no file, such as `pack <name>:3`, already in words.
    Words(String),
}

impl Place {
    /// `path:line[:col]` with the path written by `path_text`: as people
    /// read it ([`mindtape::display_path`]) or as a program does
    /// ([`mindtape::slash_path`]).
    fn text(&self, path_text: fn(&Path) -> String) -> String {
        match self {
            Self::File { path, line, col } => {
                let mut text = path_text(path);
                if let Some(line) = line {
                    text.push_str(&format!(":{line}"));
                    if let Some(col) = col {
                        text.push_str(&format!(":{col}"));
                    }
                }
                text
            }
            Self::Words(words) => words.clone(),
        }
    }
}

/// One problem, built with the methods below and printed by [`render`]. Boxed,
/// so a `Result<_, Diag>` stays a pointer wide.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub(crate) struct Diag(Box<Parts>);

/// A problem past the first prints as its own `error:` line, with the hints
/// that belong to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    /// The problem's text, without a place.
    pub(crate) text: String,
    /// What to try next for this problem, at most two.
    pub(crate) hints: Vec<Hint>,
}

/// What a [`Diag`] holds, in the order [`render`] prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Parts {
    kind: Kind,
    /// The file and line the problem sits at, or a place with no file.
    place: Option<Place>,
    rule: Option<String>,
    what: &'static str,
    tally: Option<Tally>,
    /// The values that failed, each rendered single-quoted, joined with `, `.
    values: Vec<String>,
    context: Option<(&'static str, String)>,
    reason: Option<String>,
    hints: Vec<Hint>,
    /// The problems past the first, each with the hints that belong to it.
    problems: Vec<Problem>,
    notes: Vec<Note>,
    /// The task fields the breaches behind a refused candidate read, or `None`
    /// when one may be about any field. The outer option is `None` for any
    /// other problem.
    reads: Option<Option<std::collections::BTreeSet<String>>>,
}

impl Diag {
    fn new(kind: Kind, what: &'static str) -> Self {
        Self(Box::new(Parts {
            kind,
            place: None,
            rule: None,
            what,
            tally: None,
            values: Vec::new(),
            context: None,
            reason: None,
            hints: Vec::new(),
            problems: Vec::new(),
            notes: Vec::new(),
            reads: None,
        }))
    }

    /// The command line was wrong. Exits 2.
    pub(crate) fn usage(what: &'static str) -> Self {
        Self::new(Kind::Usage, what)
    }

    /// The project's rules refused the work. Exits 1.
    pub(crate) fn refused(what: &'static str) -> Self {
        Self::new(Kind::Refused, what)
    }

    /// The work failed. Exits 1.
    pub(crate) fn failed(what: &'static str) -> Self {
        Self::new(Kind::Failed, what)
    }

    /// Something worth saying that refused nothing.
    pub(crate) fn warning(what: &'static str) -> Self {
        Self::new(Kind::Warning, what)
    }

    /// A problem of `kind` with no text of ours, whose whole message is
    /// `message` as another program worded it (Typst, a library), kept as is.
    /// Give it a place with [`Self::at`].
    pub(crate) fn verbatim(kind: Kind, message: impl Into<String>) -> Self {
        Self::new(kind, "").reason(message)
    }

    /// A problem of `kind` with `what` as its text.
    pub(crate) fn of(kind: Kind, what: &'static str) -> Self {
        Self::new(kind, what)
    }

    /// Typst's hints on the error, each a `hint:` line in Typst's words. They
    /// are not held to the two-hint limit, which is for hints we write.
    pub(crate) fn typst_hints(mut self, hints: impl IntoIterator<Item = String>) -> Self {
        self.0.hints.extend(hints.into_iter().map(Hint::typst));
        self
    }

    /// The last line of a batch with a failure: `verb` `done` of `total`
    /// tasks, and how many failed when some landed.
    pub(crate) fn batch(verb: &'static str, done: usize, total: usize) -> Self {
        let mut diag = Self::new(Kind::Failed, verb);
        diag.0.tally = Some(Tally { done, total });
        diag
    }

    /// The value that failed, as the user typed it. Rendered single-quoted.
    pub(crate) fn value(mut self, value: impl Into<String>) -> Self {
        self.0.values = vec![value.into()];
        self
    }

    /// The values that failed, as the user typed them. The renderer
    /// single-quotes each one: `'to-be', 'changes'`.
    pub(crate) fn values(mut self, values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.0.values = values.into_iter().map(Into::into).collect();
        self
    }

    /// Where the value sits: `.context("in filter", expr)` renders
    /// `in filter '<expr>'` after the value.
    pub(crate) fn context(mut self, label: &'static str, value: impl Into<String>) -> Self {
        self.0.context = Some((label, value.into()));
        self
    }

    /// The file place that holds the problem: `path:line[:col]`.
    pub(crate) fn at(mut self, path: &Path, line: usize, col: Option<usize>) -> Self {
        self.0.place = Some(Place::File {
            path: path.to_path_buf(),
            line: Some(line),
            col,
        });
        self
    }

    /// The file that holds the problem, when the code has no line for it.
    pub(crate) fn at_file(mut self, path: &Path) -> Self {
        self.0.place = Some(Place::File {
            path: path.to_path_buf(),
            line: None,
            col: None,
        });
        self
    }

    /// A place with no file, already in words, such as `pack <name>:3`.
    fn at_words(mut self, words: String) -> Self {
        self.0.place = Some(Place::Words(words));
        self
    }

    /// The field or rule the problem is about, rendered bare after the place.
    pub(crate) fn rule(mut self, name: impl Into<String>) -> Self {
        self.0.rule = Some(name.into());
        self
    }

    /// Why it failed: an error and its sources, joined with `: `.
    pub(crate) fn cause(self, err: &(dyn std::error::Error + 'static)) -> Self {
        let mut parts = vec![err.to_string()];
        let mut source = err.source();
        while let Some(next) = source {
            parts.push(next.to_string());
            source = next.source();
        }
        self.reason(parts.join(": "))
    }

    /// Why it failed, as a library or the OS words it. Private to this module,
    /// so a command can't pass free text: it passes an error to [`Self::cause`].
    fn reason(mut self, reason: impl Into<String>) -> Self {
        self.0.reason = Some(reason.into());
        self
    }

    /// The next step. At most two per message.
    ///
    /// # Panics
    /// In a debug build, on a third hint.
    pub(crate) fn hint(mut self, hint: Hint) -> Self {
        debug_assert!(self.0.hints.len() < 2, "a message takes at most two hints");
        self.0.hints.push(hint);
        self
    }

    /// Whether [`Self::hint`] can take another hint, for a caller that adds
    /// to a message it didn't build.
    pub(crate) fn has_hint_room(&self) -> bool {
        self.0.hints.len() < 2
    }

    /// The hints that belong to the message, in place of the ones it has.
    ///
    /// # Panics
    /// In a debug build, on more than two.
    pub(crate) fn hints(mut self, hints: impl IntoIterator<Item = Hint>) -> Self {
        self.0.hints = hints.into_iter().collect();
        debug_assert!(self.0.hints.len() <= 2, "a message takes at most two hints");
        self
    }

    /// A further problem under the same message: its own `error:` line, then
    /// the hints that belong to it.
    ///
    /// # Panics
    /// In a debug build, on more than two hints.
    pub(crate) fn problem(
        mut self,
        text: impl Into<String>,
        hints: impl IntoIterator<Item = Hint>,
    ) -> Self {
        let hints: Vec<Hint> = hints.into_iter().collect();
        debug_assert!(hints.len() <= 2, "a problem takes at most two hints");
        self.0.problems.push(Problem {
            text: text.into(),
            hints,
        });
        self
    }

    /// Context the reader may need, with no action.
    pub(crate) fn note(mut self, note: Note) -> Self {
        self.0.notes.push(note);
        self
    }

    /// Marks the problem as a candidate task's refusal, whose breaches read
    /// `reads` ([`mindtape::Violation::reads`]), so a caller can tell what they
    /// are about.
    pub(crate) fn reading(mut self, reads: Option<std::collections::BTreeSet<String>>) -> Self {
        self.0.reads = Some(reads);
        self
    }

    /// The fields a refused candidate's breaches read, if this is one: `Some(None)`
    /// when a breach may be about any field.
    pub(crate) fn reads(&self) -> Option<&Option<std::collections::BTreeSet<String>>> {
        self.0.reads.as_ref()
    }

    /// The kind, which decides the exit code.
    pub(crate) fn kind(&self) -> Kind {
        self.0.kind
    }

    /// The same message under another kind, for a value that came from the
    /// project rather than the command line. A config hook's bad value counts
    /// as a failed write, not a usage error.
    pub(crate) fn reclassified(mut self, kind: Kind) -> Self {
        self.0.kind = kind;
        self
    }
}

impl fmt::Display for Diag {
    /// The message line without its prefix, hints or notes, for code that
    /// still formats an error into a string of its own.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&render::message(self))
    }
}

impl std::error::Error for Diag {}

/// Every line of `diag` as stderr gets it, without colour, for a test that
/// pins the whole message.
#[cfg(test)]
pub(crate) fn plain(diag: &Diag) -> String {
    render::render(diag, false)
}

/// Assert `diag` renders, uncoloured, as exactly `expected`.
#[cfg(test)]
pub(crate) fn assert_plain(diag: &Diag, expected: &str) {
    assert_eq!(plain(diag), expected);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod from_lib_config_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod from_lib_hint_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod from_lib_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod from_lib_writable_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

#[cfg(test)]
mod tests_cleanup;
#[cfg(test)]
mod tests_dict;
#[cfg(test)]
mod tests_fill;
