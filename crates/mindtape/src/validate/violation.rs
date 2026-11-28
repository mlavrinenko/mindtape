//! A check reports one violation, and where in the source it points.
//!
//! Separate from [`mod@crate::validate`], which holds the checks themselves.
//! Every pass that can fail a task builds one of these: the core field checks,
//! the body-shape gates ([`crate::body::gate`], [`crate::body::content_gate`]),
//! the comment scan ([`crate::config::comments`]) and the config-declared rules
//! ([`crate::rules`]). Every consumer reads exactly these fields, so the report
//! type outliving any one pass is the point.
//!
//! Both types are re-exported from [`mod@crate::validate`], where callers have
//! always found them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::filter::Filter;
use crate::validate::severity::Severity;

/// Where a violation points: a line of a file the reader can open, or of a
/// source that has no file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// A line of a file, relative to the project root: a task's
    /// `task.with(…)` call, one of its fields, headings or comments, or an entry
    /// of the project config.
    File {
        /// File path relative to the project root.
        file: PathBuf,
        /// One-based line number.
        line: usize,
    },
    /// A line of a built-in template's source. The template lives inside
    /// `mt`, so there is no file to open.
    Builtin {
        /// The template's name, as `mt add -t` takes it.
        template: String,
        /// One-based line number within the template's source.
        line: usize,
    },
    /// A line of a built-in rule pack's source. The pack lives inside `mt`,
    /// so there is no file to open.
    Pack {
        /// The pack's name, as `extends` takes it.
        pack: String,
        /// One-based line number within the pack's source.
        line: usize,
    },
    /// A line of a task that is not on disk yet, as `mt add` filled it. The
    /// file the line belongs to does not exist, so there is no path to open.
    Filled {
        /// One-based line number within the task as filled.
        line: usize,
        /// The template the fill used, when it used one.
        template: Option<String>,
    },
}

impl Location {
    /// A line of `file`, relative to the project root.
    #[must_use]
    pub fn at(file: impl Into<PathBuf>, line: usize) -> Self {
        Self::File {
            file: file.into(),
            line,
        }
    }

    /// The one-based line, in whichever source this names.
    #[must_use]
    pub const fn line(&self) -> usize {
        match self {
            Self::File { line, .. }
            | Self::Builtin { line, .. }
            | Self::Pack { line, .. }
            | Self::Filled { line, .. } => *line,
        }
    }

    /// What stands in for the path of a task not yet on disk:
    /// `<new task from template 'task'>`, or `<new task>` when no template
    /// made it. The angle brackets keep it from reading as a file.
    #[must_use]
    pub fn filled_label(template: Option<&str>) -> String {
        match template {
            Some(name) => format!("<new task from template '{name}'>"),
            None => "<new task>".to_owned(),
        }
    }

    /// The file this names, or `None` for a source with no file.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::File { file, .. } => Some(file),
            Self::Builtin { .. } | Self::Pack { .. } | Self::Filled { .. } => None,
        }
    }
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { file, line } => write!(f, "{}:{line}", crate::display_path(file)),
            Self::Builtin { template, line } => write!(f, "built-in template {template}:{line}"),
            Self::Pack { pack, line } => write!(f, "pack {pack}:{line}"),
            Self::Filled { line, template } => {
                write!(f, "{}:{line}", Self::filled_label(template.as_deref()))
            }
        }
    }
}

/// What a [`Violation`] is, for the callers that act on one kind of breach. The
/// check that raises it sets this where it builds the breach. A caller then
/// never recovers it from the wording of [`Violation::message`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViolationKind {
    /// A breach that every caller treats like the rest.
    #[default]
    Other,
    /// An edge whose target is not in the set of tasks checked, which only the
    /// set around the task can settle.
    UnresolvedLink,
    /// A `[[tasks.rules]]` rule skipped because git could not answer. The
    /// fault is the config's, and the report lands once at the rule's entry.
    SkippedRule,
    /// A collector could not produce its field: an eval error, a panic or a
    /// value that does not match `returns`.
    Collector,
}

/// A single validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Offending task id.
    pub task_id: String,
    /// Field or aspect at fault (`status`, `priority`, `tags`, `depends-on`,
    /// `rules.<name>`, …).
    pub field: String,
    /// Human-readable message.
    pub message: String,
    /// The check's own words, kept when a configured message replaced them
    /// in [`Violation::message`]: which sentence, which count. `None` when the
    /// message is the check's own.
    pub detail: Option<String>,
    /// Where the violation points: the line of the offending field, heading
    /// or comment, else the `task.with(…)` call itself. For a breach of the
    /// config, its entry there.
    pub location: Location,
    /// How loudly this violation reports, and whether it fails the command.
    ///
    /// Every check `Mindtape` makes on its own is [`Severity::Error`]: a
    /// malformed artifact is not a matter of degree. A breach a project chose
    /// the level of (a `[[tasks.rules]]` entry, a `[tasks.comments]` policy of
    /// `warn`, a built-in template under `fallback-severity`) carries that
    /// level. Every report prints it ([`Severity::label`]) and
    /// [`Violation::is_fatal`] answers from it.
    pub severity: Severity,
    /// What sort of breach this is. It is [`ViolationKind::Other`] unless a
    /// caller acts on the kind.
    pub kind: ViolationKind,
    /// The task fields the check read to decide this breach. Those are a rule's
    /// `when` and `assert` names, a body rule's `when` names, or the field a
    /// field check is about. `None` when it may be about any field, as for a
    /// rule reaching through a view, or a `check` handed the whole task. The
    /// reserved `markers` check input is not a task field and stays out of the
    /// set, which then lists only task fields. A caller that offers a remedy
    /// (the `mt add` template hint) matches these names, never the text of
    /// [`Violation::field`].
    pub reads: Option<BTreeSet<String>>,
    /// The nearest known name for an unknown name in the message, plus the
    /// names to choose from.
    pub unknown: Option<crate::suggest::Unknown>,
    /// The `in_dict()` miss that made a rule's `assert` read false: the
    /// dictionary, the word it lacks and its nearest entries.
    pub dict_miss: Option<crate::filter::DictMiss>,
    /// What to try next, when the check knows the key that fixes the breach.
    pub hint: Option<String>,
}

/// What a check about `field` (a name or a path into one, such as
/// `priority.impact`) read: its first segment.
pub(crate) fn reads_of_field(field: &str) -> BTreeSet<String> {
    let root = field.split(['.', '[']).next().unwrap_or(field);
    BTreeSet::from([root.to_owned()])
}

/// The names `filters` read together, or `None` when one reaches through a
/// view and so may be about any field.
pub(crate) fn reads_of<'a>(
    filters: impl IntoIterator<Item = &'a Filter>,
) -> Option<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for filter in filters {
        if !filter.view_refs().is_empty() {
            return None;
        }
        names.extend(filter.names());
    }
    Some(names)
}

impl Violation {
    /// Whether this violation fails the command it surfaced in, and, for a
    /// write command, refuses the write.
    ///
    /// Fatal exactly when the severity is [`Severity::Error`].
    #[must_use]
    pub fn is_fatal(&self) -> bool {
        self.severity.is_error()
    }
}
