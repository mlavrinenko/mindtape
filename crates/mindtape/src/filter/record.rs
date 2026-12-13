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

use evalexpr::{DefaultNumericTypes, Node, Operator, Value as EvalValue};
use typst::foundations::Value;

use crate::config::{Atom, Config, Shape};
use crate::expr::{Compiled, bindings, derived_keys, record_keys, task_value};
use crate::filter::expr::{identifier_of, unwrap_root};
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
    if !can_compile(&filter.names(), &filter.calls(), config) || !safe_comparisons(filter, config) {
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
/// `date-time`, boolean or non-scalar name sends the source to the old walk.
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

/// Whether one name is a record key (or a status part or predicate) the
/// prelude binds and the record answers without a date or non-scalar
/// comparison. A list or a dict keeps the old walk. It refuses comparing one,
/// where a quiet `false` would be a different answer.
///
/// A derived name arrives dotted (`derived.<collector>` or a path inside it) or
/// bare (a collector name, which `bindings` binds), and reads the leaf the
/// collector's `returns` type declares. A bare name whose leaf a date or a
/// boolean keeps on the walk, which reads it as text.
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
    if is_predicate(name) {
        return true;
    }
    if fields::is_extra(name) {
        return config.tasks.declares(name)
            && fields::atom_of(config, name).is_some_and(walkable_atom);
    }
    if keys.contains(&name) {
        return is_scalar(name, config) && !needs_walk(name, config);
    }
    if fields::is_derived(name) {
        return derived_scalar(name, config);
    }
    derived.contains(&name) && derived_scalar(&format!("derived.{name}"), config)
}

/// Whether a derived name's declared leaf is a scalar a Typst comparison reads
/// without coercion: not a list, a record, a union, a date or a boolean.
fn derived_scalar(name: &str, config: &Config) -> bool {
    fields::derived_type(config, name)
        .and_then(Shape::single_atom)
        .is_some_and(walkable_atom)
}

/// Whether a scalar atom compares the same in Typst and in the walk this wave.
/// A date compares as text in the walk and as a `datetime` in the record. A
/// boolean reads a text literal `true` or `false` in the walk, which a Typst
/// comparison against a string does not.
fn walkable_atom(atom: Atom) -> bool {
    !matches!(atom, Atom::Date | Atom::DateTime | Atom::Bool)
}

/// Whether `name`'s record value is a scalar a comparison reads, not a list, a
/// dict, or a prose field only `contains()` searches. The leaf its declared
/// type carries settles an `x-` name before this runs.
fn is_scalar(name: &str, config: &Config) -> bool {
    if matches!(name, "body" | "note" | "estimate" | "derived") {
        return false;
    }
    if crate::model::collection::collection(name).is_some() {
        return false;
    }
    fields::extra_type(config, name).is_none_or(|shape| shape.single_atom().is_some())
}

/// Whether every comparison in the parsed tree reads the field on the left and
/// a literal on the right, and never compares a number to text. Both limits
/// keep a Typst answer from disagreeing with the walk this wave.
///
/// A comparison between two values (not a field and a literal) reads `none` as
/// missing in the walk. Typst reads it as equal to itself. So `x == y` with
/// both unset answers `false` there and `true` here.
///
/// A numeric field compared with a text literal reads its text as a number in
/// the walk, so `7` reads `"7"`. Typst refuses that comparison, and
/// `priority == "7"` answers `true` there and `false` here.
fn safe_comparisons(filter: &Filter, config: &Config) -> bool {
    filter
        .tree
        .as_ref()
        .is_none_or(|tree| comparisons_are_safe(tree, config))
}

fn comparisons_are_safe(node: &Node<DefaultNumericTypes>, config: &Config) -> bool {
    if is_comparison(node.operator()) {
        let [lhs, rhs] = node.children() else {
            return false;
        };
        let Some(name) = identifier_of(lhs) else {
            return false;
        };
        // A predicate is a value only in Typst; the walk reads a bare
        // `terminal` in boolean position and refuses it in a comparison.
        if is_predicate(name.as_ref()) || identifier_of(rhs).is_some() {
            return false;
        }
        return !(numeric(&name, config) && is_text_literal(rhs));
    }
    node.children()
        .iter()
        .all(|child| comparisons_are_safe(child, config))
}

fn is_comparison(op: &Operator<DefaultNumericTypes>) -> bool {
    matches!(
        op,
        Operator::Eq | Operator::Neq | Operator::Lt | Operator::Gt | Operator::Leq | Operator::Geq
    )
}

/// Whether `node` is a string constant, the literal a number must not meet.
fn is_text_literal(node: &Node<DefaultNumericTypes>) -> bool {
    matches!(
        unwrap_root(node).operator(),
        Operator::Const {
            value: EvalValue::String(_)
        }
    )
}

/// Whether `name` answers a number, which the walk also compares to a numeric
/// text literal and Typst does not.
fn numeric(name: &str, config: &Config) -> bool {
    if fields::is_derived(name) {
        return derived_number(name, config);
    }
    if fields::is_extra(name) {
        return matches!(
            fields::atom_of(config, name),
            Some(Atom::Int | Atom::Number)
        );
    }
    if fields::get(name).is_some() || crate::model::collection::collection(name).is_some() {
        return matches!(
            name,
            "status.index" | "depth" | "topo" | "blocks" | "children" | "progress"
        );
    }
    derived_keys(config).any(|collector| collector == name)
        && derived_number(&format!("derived.{name}"), config)
}

/// Whether the collector behind a `derived.` name returns a number.
fn derived_number(name: &str, config: &Config) -> bool {
    let atom = fields::derived_type(config, name).and_then(Shape::single_atom);
    matches!(atom, Some(Atom::Int | Atom::Number))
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
