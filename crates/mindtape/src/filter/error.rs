//! [`FilterError`], what parsing or evaluating a filter expression can fail with.

use thiserror::Error;

use crate::model::dict_field::Refusal;

/// The next step for a filter that uses the removed `role` field.
pub const ROLE_HINT: &str =
    "read the property through the field: has(x-assignee.roles, \"maintainer\")";

/// The hint for a dotted path the declared type does not carry: the type as
/// the config spells it. A stored filter and a command-line filter print one
/// message, so both read this.
#[must_use]
pub fn declared_type_hint(root: &str, declared: &str) -> String {
    format!("`{root}` is declared `type = {declared}`")
}

/// The hint a removed core field earns in a filter: the field that replaces
/// it, and how a project gets one. `None` for a name that never was core.
#[must_use]
pub fn removed_field_hint(name: &str) -> Option<&'static str> {
    match name {
        "assignee" => Some("use x-assignee instead; declare it in [tasks.fields.x-assignee]"),
        "difficulty" => Some("use x-difficulty instead; declare it in [tasks.fields.x-difficulty]"),
        "priority" => {
            Some("use derived.priority instead; declare it with a [[tasks.collectors]] entry")
        }
        "due" => Some("use x-due instead; declare it in [tasks.fields.x-due]"),
        _ => None,
    }
}

/// Errors from parsing or evaluating a filter expression.
#[derive(Debug, Error)]
pub enum FilterError {
    /// The expression failed to parse.
    #[error("failed to parse filter: {0}")]
    Parse(String),
    /// An operator that the filter language does not support.
    #[error("unsupported in filter: {0}")]
    Unsupported(String),
    /// A call or operator used wrongly, with a correct example for the
    /// `hint:` line under the message.
    #[error("{problem} (for example {example})")]
    Call {
        /// What is wrong, in plain words.
        problem: String,
        /// A correct use, as the user would write it.
        example: &'static str,
    },
    /// A field name the filter language does not know.
    #[error("unknown field in filter: {0}")]
    UnknownField(String),
    /// A dotted `x-<ns>` name the declared field's dictionary does not carry.
    #[error("unknown field in filter: {name}")]
    UnknownProperty {
        /// The name as written.
        name: String,
        /// The dictionary the field's `enum` references.
        dictionary: String,
        /// The property after the `x-<ns>` root.
        property: String,
        /// Every property the dictionary carries.
        known: Vec<String>,
    },
    /// A dotted name under a declared field whose `enum` doesn't reference a
    /// dictionary.
    #[error("unknown field in filter: {name}")]
    NoDictionary {
        /// The name as written.
        name: String,
        /// The declared `x-<ns>` slot the name starts with.
        root: String,
    },
    /// An `x-<ns>` name `[tasks.fields]` does not declare. `root` is the slot
    /// the name starts with, the key the declaration would use.
    #[error("undeclared x-field in filter: {name}; declare it in [tasks.fields.{root}]")]
    UndeclaredXField {
        /// The name as written, which may be a dotted path.
        name: String,
        /// The `x-<ns>` slot the name starts with.
        root: String,
    },
    /// A dotted path under a declared `x-<ns>` field whose type does not carry
    /// it. `root` is the slot the name starts with, `declared` the type the
    /// config spells for that slot.
    #[error("`{name}` is not a field of `{root}`")]
    UnknownPath {
        /// The name as written, which is a dotted path.
        name: String,
        /// The `x-<ns>` slot the name starts with.
        root: String,
        /// The type `[tasks.fields]` declares for `root`, as
        /// [`crate::config::Shape::describe`] spells it.
        declared: String,
    },
    /// A status compared with `status` that no `[[tasks.status]]` entry
    /// declares, so the comparison could never match.
    #[error("unknown status in filter: '{value}'")]
    UnknownStatus {
        /// The status as written in the expression.
        value: String,
        /// The closest declared status and every declared status.
        unknown: crate::suggest::Unknown,
    },
    /// An `in_view` / `@` reference to an undeclared view.
    #[error("unknown view in filter: {0}")]
    UnknownView(String),
    /// An `in_dict` reference to a dictionary the config never compiles,
    /// neither a `[dicts.<name>]` section nor a built-in. `unknown` carries the
    /// nearest match and every dictionary name, because a dictionary name is
    /// invisible in the listing a wrong one produces.
    #[error("unknown dict in filter: {name}")]
    UnknownDict {
        /// The name as written in the expression.
        name: String,
        /// The nearest dictionary and the dictionaries to choose from.
        unknown: crate::suggest::Unknown,
    },
    /// A `@name` path set in `changed()` or `count(files, ...)` that the
    /// dictionaries don't cover.
    #[error("unknown path set '@{name}'; declare it as [dicts.{name}]")]
    UnknownPathSet {
        /// The set as written, without its `@`.
        name: String,
        /// The nearest dictionary and the dictionaries to choose from.
        unknown: crate::suggest::Unknown,
    },
    /// A function the filter language does not have. `nearest` is the closest
    /// real one, when any is close.
    #[error("unknown function in filter: {name}")]
    UnknownFunction {
        /// The name as written in the expression.
        name: String,
        /// The closest function of the language, if one is near.
        nearest: Option<String>,
    },
    /// A structurally invalid expression.
    #[error("invalid filter: {0}")]
    Invalid(String),
    /// The compiled Typst query refused the source: a name Typst cannot bind
    /// or a source it cannot compile. The language's own value refusals are
    /// [`Self::Invalid`] or [`Self::Call`]. The message carries Typst's
    /// diagnosis and its place in the generated query.
    #[error("{0}")]
    Expr(#[from] crate::expr::ExprError),
    /// `changed()` or `touches()` asked git and git could not answer: outside
    /// a repository, or git missing. The code skips a `[[tasks.rules]]` entry
    /// that reads it rather than failing it ([`crate::rules`]).
    #[error("{call}() cannot read git: {reason}")]
    Git {
        /// The function that asked.
        call: &'static str,
        /// Why git could not answer.
        reason: String,
    },
}

impl FilterError {
    /// A call used wrongly: `problem` in plain words, `example` a correct use.
    pub(crate) fn call(problem: impl Into<String>, example: &'static str) -> Self {
        Self::Call {
            problem: problem.into(),
            example,
        }
    }
}

impl FilterError {
    /// A dotted-name refusal as the filter error it becomes.
    pub(crate) fn from_refusal(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NoDictionary { name, root } => Self::NoDictionary { name, root },
            Refusal::UnknownProperty {
                name,
                dictionary,
                property,
                known,
            } => Self::UnknownProperty {
                name,
                dictionary,
                property,
                known,
            },
        }
    }
}
