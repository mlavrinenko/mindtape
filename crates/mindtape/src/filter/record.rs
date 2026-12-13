//! The Typst side of a filter: a record-native query compiled once per source
//! and called per task.
//!
//! A filter such as `status == "wip"` or `has_tag("found") && !terminal`
//! reaches a task as the Typst record [`crate::expr::task_value`] builds.
//! [`translate`] rewrites the words the author writes into Typst. It turns
//! `&&`, `||` and `!` into `and`, `or` and `not`, drops the `()` of a
//! no-argument call, and renames the dotted `status.*` parts. [`prelude`] binds
//! every field to its bare name and defines the few words a record can answer.
//! [`Query`] holds the compiled function, so the `select` loop pays one compile
//! and one call per task.
//!
//! # What stays on `evalexpr` this wave
//!
//! The set and string words (`count`, `len`, `old`, `changed`, `touches`,
//! `in_dict`, `word`, `matches`, `date`, `stale`) keep the `evalexpr` walk
//! ([`crate::filter::Filter::eval_with_old`]). So do `contains`, `has`, `miss`,
//! `has_link`, `starts_with`, `in_view` and `exists`. An expression that reads
//! a `date` or `date-time` field keeps it too. [`can_compile`] decides, from
//! the names and calls the parsed tree already exposes, whether a source is
//! record-native. A source outside that subset falls back. This wave then
//! changes the engine without changing a project's config or a helper word's
//! answer.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use typst::foundations::Value;

use crate::config::{Atom, Config};
use crate::expr::{Compiled, bindings, derived_keys, record_keys, task_value};
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::model::fields;

/// The parameters a compiled query takes, in order: the task record and the
/// three predicates the caller computes once per task.
const PARAMS: [&str; 4] = ["task", "__mt_terminal", "__mt_ready", "__mt_blocked"];

/// The per-filter compiled-query cache, shared by a clone.
pub(crate) type Cache = Rc<RefCell<Query>>;

/// A fresh cache that has no compiled query yet.
pub(crate) fn cache() -> Cache {
    Rc::new(RefCell::new(Query::default()))
}

/// The one compiled function a filter keeps, keyed by the prelude (which
/// carries the config's field names). A later call with the same key reuses it.
/// A different config rebuilds it.
#[derive(Default)]
pub(crate) struct Query {
    key: Option<String>,
    compiled: Option<Compiled>,
}

impl Query {
    /// The query's answer on `task`, or `None` when it cannot answer: a compile
    /// failed, the source does not evaluate to a boolean, or a value raised a
    /// type error. `None` sends the caller to the `evalexpr` walk, which keeps
    /// the answer a project already expects.
    pub(crate) fn answer(
        &mut self,
        source: &str,
        task: &Task,
        config: &Config,
        readiness: &Readiness,
    ) -> Option<bool> {
        let prelude = prelude(config);
        if self.key.as_deref() != Some(prelude.as_str()) {
            self.compiled = Compiled::with_prelude(source, &PARAMS, &prelude).ok();
            self.key = Some(prelude);
        }
        let args = [
            task_value(task, config),
            Value::Bool(task.is_terminal(&config.tasks.status.terminal())),
            Value::Bool(readiness.is_ready(task)),
            Value::Bool(readiness.is_blocked(task)),
        ];
        match self.compiled.as_mut()?.call(&args) {
            Ok(Value::Bool(flag)) => Some(flag),
            _ => None,
        }
    }
}

/// The Typst answer for a record-native source, or `None` for the walk. A
/// helper word, a date field, or a compile or runtime error keeps the
/// `evalexpr` walk, which answers it as a project expects.
///
/// # Errors
/// Returns [`FilterError::UnknownStatus`] for a status the legend does not
/// declare, the same refusal the walk gives.
pub(crate) fn typst_answer(
    filter: &Filter,
    task: &Task,
    config: &Config,
    readiness: &Readiness,
) -> Result<Option<bool>, FilterError> {
    let Some(source) = filter.typst.as_deref() else {
        return Ok(None);
    };
    if !can_compile(&filter.names(), &filter.calls(), config) {
        return Ok(None);
    }
    filter.check_statuses(&config.tasks.status)?;
    Ok(filter
        .query
        .borrow_mut()
        .answer(source, task, config, readiness))
}

/// Whether a filter reading `names` and `calls` is record-native enough for
/// [`Query`]. Every call must be a word the prelude defines. Every name must
/// be a field the record binds or one of the three predicates. A `date`,
/// `date-time` or non-scalar name sends the source to the old walk.
pub(crate) fn can_compile(
    names: &BTreeSet<String>,
    calls: &BTreeSet<String>,
    config: &Config,
) -> bool {
    const OK_CALLS: [&str; 4] = ["has_tag", "ready", "blocked", "terminal"];
    if calls.iter().any(|call| !OK_CALLS.contains(&call.as_str())) {
        return false;
    }
    let keys = record_keys(config);
    let derived: Vec<&str> = derived_keys(config).collect();
    names
        .iter()
        .all(|name| allowed(name, &keys, &derived, config))
}

/// Whether one bare name is a record key (or a status part or predicate) the
/// prelude binds and the record answers without a date or non-scalar
/// comparison. A list or a dict keeps the old walk. It refuses comparing one,
/// where a quiet `false` would be a different answer.
fn allowed(name: &str, keys: &[&str], derived: &[&str], config: &Config) -> bool {
    if name == "status.date" {
        return false;
    }
    if matches!(
        name,
        "status" | "status.name" | "status.note" | "status.index"
    ) {
        return true;
    }
    if !(keys.contains(&name) || derived.contains(&name) || is_predicate(name)) {
        return false;
    }
    is_scalar(name, config) && !needs_walk(name, config)
}

/// Whether `name`'s record value is a scalar a comparison reads, not a list, a
/// dict, or a prose field only `contains()` searches.
fn is_scalar(name: &str, config: &Config) -> bool {
    if matches!(name, "body" | "note" | "estimate" | "derived") {
        return false;
    }
    if crate::model::collection::collection(name).is_some() {
        return false;
    }
    fields::extra_type(config, name).is_none_or(|shape| shape.single_atom().is_some())
}

/// Whether a `date`, `date-time` or `boolean` field keeps the old walk. A date
/// compares as text this wave. A boolean reads a text literal that spells
/// `true` or `false`, which a Typst comparison does not.
fn needs_walk(name: &str, config: &Config) -> bool {
    matches!(
        fields::atom_of(config, name),
        Some(Atom::Date | Atom::DateTime | Atom::Bool)
    )
}

/// Whether `name` is one of the predicates the caller injects, not a field.
fn is_predicate(name: &str) -> bool {
    matches!(name, "terminal" | "ready" | "blocked")
}

/// The `let` lines a record-native query runs before the author's source.
/// Every field gets its bare name. `status` splits into the lifecycle name and
/// its dotted parts. The three predicates and `has_tag` follow.
fn prelude(config: &Config) -> String {
    let mut text = bindings(config);
    text.push_str(STATUS);
    text.push_str(NULLARY);
    text.push_str(HAS_TAG);
    text
}

/// `status` reads its lifecycle name, so a bare `status == "wip"` still holds,
/// and each dotted part keeps a name of its own (`status.note` reaches
/// `status_note`). A missing status answers `none` for every one.
const STATUS: &str = "\
let __status = task.at(\"status\", default: none)\n\
let status = if __status == none { none } else { __status.at(\"name\", default: none) }\n\
let status_date = if __status == none { none } else { __status.at(\"date\", default: none) }\n\
let status_note = if __status == none { none } else { __status.at(\"note\", default: none) }\n\
let status_index = if __status == none { none } else { __status.at(\"index\", default: none) }\n";

/// The three predicates the caller computes per task and passes in.
const NULLARY: &str = "\
let terminal = __mt_terminal\n\
let ready = __mt_ready\n\
let blocked = __mt_blocked\n";

/// `has_tag("name")` reads the `tags` array, which already folds the task's
/// derived tags in (`Task::all_tags`).
const HAS_TAG: &str = "let has_tag(tag) = tags.contains(tag)\n";

/// Rewrite the words a project writes into their Typst spelling, outside string
/// literals. `&&`, `||` and `!` become `and`, `or` and `not`. A no-argument
/// call drops its `()`. The dotted `status` parts take the names the prelude
/// binds.
pub(crate) fn translate(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 16);
    let (mut i, mut in_string, mut escaped) = (0, false, false);
    while let Some(&ch) = chars.get(i) {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
                i += 1;
            }
            '&' | '|' if chars.get(i + 1) == Some(&ch) => {
                out.push_str(if ch == '&' { " and " } else { " or " });
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push_str("!=");
                i += 2;
            }
            '!' => {
                out.push_str("not ");
                i += 1;
            }
            c if is_ident_start(c) => {
                let start = i;
                while chars.get(i).is_some_and(|&next| is_ident_continue(next)) {
                    i += 1;
                }
                let token: String = chars
                    .get(start..i)
                    .map_or_else(String::new, |slice| slice.iter().collect());
                if is_nullary(&token)
                    && chars.get(i) == Some(&'(')
                    && chars.get(i + 1) == Some(&')')
                {
                    out.push_str(&token);
                    i += 2;
                } else {
                    out.push_str(map_name(&token));
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Whether `name` is a predicate written either bare or as a call.
fn is_nullary(name: &str) -> bool {
    matches!(name, "terminal" | "ready" | "blocked")
}

/// A dotted `status` part's prelude name, or the token unchanged.
fn map_name(token: &str) -> &str {
    match token {
        "status.name" => "status",
        "status.date" => "status_date",
        "status.note" => "status_note",
        "status.index" => "status_index",
        other => other,
    }
}

/// Whether `ch` starts an identifier Typst would lex: a letter or `_`.
fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

/// Whether `ch` continues an identifier: either of the above, a digit, or the
/// `-` and `.` a kebab or dotted field name carries.
fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}
