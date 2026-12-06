//! Column descriptors for the `ls` table.
//!
//! One place maps each [`mindtape::LS_COLUMNS`] name to its per-task
//! [`CellSpec`] builder, and each declared `x-` field to the cell its declared
//! type reads. `table.rs` drives rendering off a resolved list of these, so
//! column order and visibility are data, not hardcoded control flow.
//!
//! # Why visibility resolves here
//!
//! A column renders when its `[ls.columns.<name>] when` expression holds. That
//! expression reads facts about the rows: whether any cell carries text,
//! whether the rows disagree, whether anything blocks the column
//! (`nonempty()`, `contested()`, `blocked()`). It also reads whether the caller
//! named the column (`named()`). This module holds the rows, so it evaluates
//! the expression here, against the [`mindtape::ColumnFacts`] built here per
//! column.
//!
//! No visibility policy lives in this file. The per-column defaults are lines
//! of `crates/mindtape/src/config/defaults.toml`, and a column with no `when` at all
//! does not render. The one exception is an `x-` column, which has no floor
//! entry: with no `[ls.columns]` entry of its own it defaults to `named()`, so
//! a bare `mt ls` keeps its built-in look.

use crate::diag::Result;
use mindtape::{
    ColumnFacts, Condition, ConditionEnv, Config, ReadyState, StemHashes, Task, column_names,
    format_iso, is_column, today_iso, waits_on,
};

use super::RenderCtx;
use super::color::parse_color;
use super::extra;
use super::field::{CellSpec, Field};
use super::fields::{Status as StatusField, priority_cell_spec};
use super::file_path;
use crate::diag::Diag;

/// The `when` an `x-` column falls back to when `[ls.columns]` does not
/// describe it: it shows only when the caller named it.
const NAMED: &str = "named()";

/// The `ls` columns: the built-in set, plus one arm per declared `x-` field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnId {
    /// The set member a row comes from: first, and only on a set's listing
    /// ([`RenderCtx::project`]). No config names it, so it is not in
    /// [`BUILTIN`].
    Project,
    StemHash,
    Status,
    Ready,
    Priority,
    Due,
    Title,
    Why,
    Children,
    Progress,
    File,
    /// A declared `x-<ns>` field, or a dotted path into a declared record. The
    /// payload is the key the config accepted, so `[ls.columns]` and CSV both
    /// read it back verbatim.
    Extra(String),
}

/// Built-in column order, used when `[ls] columns-order` is unset. `File` is
/// last: under the built-in floor it renders only when named explicitly or when
/// the output is a captured table. Appending it after `Title` cannot disturb
/// the built-in look of an unconfigured `mt ls` on a terminal.
///
/// A project that declares `x-assignee` gets that column after `Due`, with the
/// other short scalars and before the flex `Title`. When it renders at all, the
/// rows disagree about it, and that is metadata to read alongside status and
/// priority, not a trailing path.
const BUILTIN: [ColumnId; 10] = [
    ColumnId::StemHash,
    ColumnId::Status,
    ColumnId::Ready,
    ColumnId::Priority,
    ColumnId::Due,
    ColumnId::Title,
    ColumnId::Why,
    ColumnId::Children,
    ColumnId::Progress,
    ColumnId::File,
];

/// The declared field whose column keeps the old core `assignee` position.
const X_ASSIGNEE: &str = "x-assignee";

/// The render order for one run: [`BUILTIN`] with the `x-` fields
/// `[tasks.fields]` declares inserted before `File`.
///
/// A declared field lands in the tail rather than beside the built-in it
/// resembles, because nothing says which built-in that is. Its `when` decides
/// whether it shows, and with no `[ls.columns]` entry it defaults to
/// `named()`. The tail then costs a bare `mt ls` nothing.
#[must_use]
pub fn order(config: &Config) -> Vec<ColumnId> {
    let mut order: Vec<ColumnId> = BUILTIN.to_vec();
    let file = order.pop();
    order.extend(declared(config));
    order.extend(file);
    if config.tasks.declares(X_ASSIGNEE) {
        let after_due = order
            .iter()
            .position(|col| *col == ColumnId::Due)
            .map_or(order.len(), |at| at + 1);
        order.insert(after_due, ColumnId::Extra(X_ASSIGNEE.to_owned()));
    }
    order
}

/// The `x-` fields `[tasks.fields]` declares that a column can show, in name
/// order. A declared record root is not one: [`is_column`] refuses it, because
/// it would print an empty column.
fn declared(config: &Config) -> impl Iterator<Item = ColumnId> + '_ {
    column_names(&config.tasks.fields)
        .into_iter()
        .filter(|name| {
            !mindtape::LS_COLUMNS.contains(name) && is_column(name, &config.tasks.fields)
        })
        .map(|name| ColumnId::Extra(name.to_owned()))
}

impl ColumnId {
    /// Config / `columns-order` name (matches [`mindtape::LS_COLUMNS`], plus a
    /// declared `x-` field's own key).
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            ColumnId::Project => "project",
            ColumnId::StemHash => "slug#",
            ColumnId::Status => "status",
            ColumnId::Ready => "ready",
            ColumnId::Priority => "priority",
            ColumnId::Due => "due",
            ColumnId::Title => "title",
            ColumnId::Why => "why",
            ColumnId::Children => "children",
            ColumnId::Progress => "progress",
            ColumnId::File => "file",
            ColumnId::Extra(name) => name,
        }
    }

    /// Resolve a `columns-order` name to its column. Config validation already
    /// rejects unknown names, so callers can treat `None` as a no-op.
    #[must_use]
    pub fn from_key(key: &str, config: &Config) -> Option<Self> {
        BUILTIN
            .iter()
            .find(|col| col.key() == key)
            .cloned()
            .or_else(|| {
                is_column(key, &config.tasks.fields).then(|| ColumnId::Extra(key.to_owned()))
            })
    }

    /// The flex column absorbs remaining terminal width, and the rest size to
    /// their natural content. Only `title` flexes today.
    #[must_use]
    pub fn is_flex(&self) -> bool {
        matches!(self, ColumnId::Title)
    }

    /// Build this column's cell for one task. `hash` is the task's stem hash,
    /// the `slug#` column's text.
    #[must_use]
    pub fn cell(&self, hash: &str, task: &Task, ctx: RenderCtx<'_>) -> CellSpec {
        let (config, readiness) = (ctx.config, ctx.readiness);
        match self {
            ColumnId::Project => plain(ctx.project.unwrap_or_default().to_owned()),
            ColumnId::StemHash => plain(hash.to_owned()),
            ColumnId::Status => status_cell(task, config),
            ColumnId::Ready => ready_cell(readiness.state(task), config),
            ColumnId::Priority => priority_cell(task, config),
            ColumnId::Due => due_cell(task, config),
            ColumnId::Title => plain(task.title.clone()),
            ColumnId::Why => plain(waits_on(readiness.blockers(task))),
            ColumnId::Children => plain(children_text(task)),
            ColumnId::Progress => plain(progress_text(task)),
            ColumnId::File => plain(file_path::cell_text(ctx.root, &task.file)),
            ColumnId::Extra(name) => extra::cell(task, name, config),
        }
    }

    /// The listing facts this column's `when` expression decides against: the
    /// four it reads as `nonempty()`, `contested()`, `named()` and `blocked()`.
    ///
    /// `nonempty` and `contested` come from one pass over the rows, which stops
    /// as soon as it settles both: a column whose first two cells differ and
    /// carry text never touches row three. A blank counts as its own value for
    /// `contested`, which makes a half-filled column contested. The blanks are
    /// exactly what a reader wants to see there.
    #[must_use]
    pub fn facts(&self, rows: &[(String, &Task)], ctx: RenderCtx<'_>, named: bool) -> ColumnFacts {
        let mut facts = ColumnFacts {
            named,
            blocked: rows.iter().any(|(_, task)| ctx.readiness.is_blocked(task)),
            ..ColumnFacts::default()
        };
        let mut first: Option<String> = None;
        for (hash, task) in rows {
            let text = match self {
                ColumnId::Extra(name) => extra::raw(task, name, ctx.config),
                _ => self.cell(hash, task, ctx).text,
            };
            facts.nonempty |= !text.is_empty();
            match &first {
                None => first = Some(text),
                Some(seen) => facts.contested |= *seen != text,
            }
            if facts.nonempty && facts.contested {
                break;
            }
        }
        facts
    }

    /// Resolve this column's visibility for one run: evaluate
    /// `[ls.columns.<key>] when` against the facts `env` carries.
    ///
    /// A built-in column the config does not describe, with no entry or an
    /// entry with no `when`, does not render. The embedded floor carries one
    /// per built-in, so reaching that case means a config layer deleted the
    /// column's answer, not that a built-in one is waiting. An `x-` column has
    /// no floor entry, so it falls back to [`NAMED`].
    ///
    /// # Errors
    /// Returns an error that specifies the column if the expression fails to
    /// parse or evaluate. Config load already validates every one of them, so
    /// this only recurs for a config built in memory rather than parsed.
    fn visible(&self, config: &Config, env: &ConditionEnv) -> Result<bool> {
        let key = self.key();
        let expr = match config
            .ls
            .columns
            .get(key)
            .and_then(|column| column.when.as_deref())
        {
            Some(expr) => expr,
            None if matches!(self, ColumnId::Extra(_)) => NAMED,
            None => return Ok(false),
        };
        Condition::parse(expr)
            .and_then(|condition| condition.matches(env))
            .map_err(|err| {
                Diag::from(err)
                    .rule(format!("ls.columns.{key}.when"))
                    .value(expr)
            })
    }
}

/// Each task paired with its stem hash from `hashes`, in listing order: the
/// rows every renderer walks.
#[must_use]
pub fn rows<'t>(tasks: &'t [Task], hashes: &StemHashes) -> Vec<(String, &'t Task)> {
    tasks
        .iter()
        .map(|task| {
            (
                hashes.hash_of(&task.id).unwrap_or_default().to_owned(),
                task,
            )
        })
        .collect()
}

/// The render order (built-in or `[ls] columns-order`), filtered to the
/// columns that resolve visible for this task list.
///
/// Shared by every `ls` renderer (`table`, `csv`) so they agree on which
/// columns render and in what order. Only their per-cell formatting differs.
///
/// Each column resolves against `ctx.env` with its own [`ColumnFacts`] swapped
/// in, so a `when` asking `nonempty()` gets this column's answer and the next
/// column's `when` gets its own.
///
/// # Errors
/// Returns an error if a column's `when` fails to parse or evaluate (see
/// [`ColumnId::visible`]).
pub fn resolve_order(rows: &[(String, &Task)], ctx: RenderCtx<'_>) -> Result<Vec<ColumnId>> {
    // Whether the render order was explicitly named — `cmd/ls/mod.rs` assigns
    // `columns_order` uniformly for `--columns`, a view's `columns`, and an
    // `[[ls.rules]]` columns override, so this one check covers every explicit
    // path. It is per-column `named()` too, and not by approximation: when the
    // order is explicit it IS the requested list, so every column reaching the
    // loop below was named by the caller.
    let named = !ctx.config.ls.columns_order.is_empty();
    let wanted: Vec<ColumnId> = if named {
        ctx.config
            .ls
            .columns_order
            .iter()
            .filter_map(|key| ColumnId::from_key(key, ctx.config))
            .collect()
    } else {
        order(ctx.config)
    };
    let mut env = ctx.env.clone();
    let mut visible = Vec::with_capacity(wanted.len() + 1);
    if ctx.project.is_some() {
        visible.push(ColumnId::Project);
    }
    for col in wanted {
        env.column = col.facts(rows, ctx, named);
        if col.visible(ctx.config, &env)? {
            visible.push(col);
        }
    }
    Ok(visible)
}

/// Each listing's rows (as [`rows`] pairs them), and the columns of the
/// table that joins them.
pub type Joined<'t> = (Vec<Vec<(String, &'t Task)>>, Vec<ColumnId>);

/// [`Joined`]: each listing's rows, and the columns of the table that joins them
/// ([`union_order`] of what each resolves visible): the start of every
/// renderer of a set.
///
/// # Errors
/// As [`resolve_order`].
pub fn joined_rows<'t>(groups: &[(&'t [Task], RenderCtx<'_>)]) -> Result<Joined<'t>> {
    let rows: Vec<Vec<(String, &Task)>> = groups
        .iter()
        .map(|(tasks, ctx)| rows(tasks, ctx.hashes))
        .collect();
    let shown = groups
        .iter()
        .zip(&rows)
        .map(|((_, ctx), rows)| resolve_order(rows, *ctx))
        .collect::<Result<Vec<_>>>()?;
    Ok((rows, union_order(&shown)))
}

/// The columns of a table that joins more than one listing: every column any of
/// `shown` resolved visible, each listing's own order kept. A column new to
/// the union lands right after the column it follows in its own listing, so
/// `[slug#, title]` then `[slug#, status, title]` joins as
/// `[slug#, status, title]`.
#[must_use]
pub fn union_order(shown: &[Vec<ColumnId>]) -> Vec<ColumnId> {
    let mut union: Vec<ColumnId> = Vec::new();
    for listing in shown {
        let mut at = 0;
        for col in listing {
            if let Some(found) = union.iter().position(|seen| seen == col) {
                at = found + 1;
            } else {
                union.insert(at, col.clone());
                at += 1;
            }
        }
    }
    union
}

/// Per-row hyperlink target URIs, shared by every column OSC 8 wraps (`slug#`
/// and `file`). See `render/link.rs`. The target is a property of the row (the
/// task's file), not of any one column. The render builds it once and attaches
/// the same list to both columns rather than recomputing it per column. It
/// comes from `[ls] hyperlink-target`, defaulting to
/// [`file_path::DEFAULT_HYPERLINK_TARGET`]. `table.rs` decides whether to
/// actually apply it (`--hyperlinks`).
#[must_use]
pub fn row_hyperlink_targets(rows: &[(String, &Task)], ctx: RenderCtx<'_>) -> Vec<String> {
    let template = ctx
        .config
        .ls
        .hyperlink_target
        .as_deref()
        .unwrap_or(file_path::DEFAULT_HYPERLINK_TARGET);
    rows.iter()
        .map(|(_, task)| file_path::hyperlink_target(ctx.root, &task.file, template))
        .collect()
}

fn plain(text: String) -> CellSpec {
    CellSpec {
        text,
        glyph: None,
        color: None,
    }
}

/// A readiness cell holds a glyph and a short label, coloured per `[ls.ready]`
/// (green/ready, red/blocked by embedded-floor default). Settled (terminal)
/// tasks render blank.
#[must_use]
pub fn ready_cell(state: ReadyState, config: &Config) -> CellSpec {
    let ready = &config.ls.ready;
    match state {
        ReadyState::Ready => CellSpec {
            text: ready
                .ready_label
                .clone()
                .unwrap_or_else(|| "ready".to_owned()),
            glyph: Some(ready.ready_glyph.clone().unwrap_or_else(|| "▶".to_owned())),
            color: parse_color(ready.ready_color.as_deref().unwrap_or("green")),
        },
        ReadyState::Blocked => CellSpec {
            text: ready
                .blocked_label
                .clone()
                .unwrap_or_else(|| "blocked".to_owned()),
            glyph: Some(
                ready
                    .blocked_glyph
                    .clone()
                    .unwrap_or_else(|| "🔒".to_owned()),
            ),
            color: parse_color(ready.blocked_color.as_deref().unwrap_or("red")),
        },
        ReadyState::Settled => plain(String::new()),
    }
}

/// The child count, blank for a task with none. A leaf is not a parent with
/// zero children to a reader scanning the column.
fn children_text(task: &Task) -> String {
    if task.children == 0 {
        String::new()
    } else {
        task.children.to_string()
    }
}

/// Progress as `done/children` (`3/5`), blank with no children. The table
/// shows the counts a reader can check. The filter language, `--json` and CSV
/// carry the same value as the `0..1` fraction (`progress == 1`).
fn progress_text(task: &Task) -> String {
    if task.children == 0 {
        String::new()
    } else {
        format!("{}/{}", task.children_done, task.children)
    }
}

fn status_cell(task: &Task, config: &Config) -> CellSpec {
    match StatusField::values(task).first() {
        Some(name) => StatusField::cell_spec(name, config),
        None => plain(String::new()),
    }
}

fn priority_cell(task: &Task, config: &Config) -> CellSpec {
    match &task.priority {
        Some(value) => priority_cell_spec(value, config),
        None => plain(String::new()),
    }
}

/// Due cell: accented with `[ls] overdue-color` (red by embedded-floor
/// default) when the task is overdue (past due, non-terminal), else plain.
///
/// The overdue check compares the raw ISO value. Only the displayed text goes
/// through the configured `date_format` (or the default `YYYY-MM-DD`).
#[must_use]
pub fn due_cell(task: &Task, config: &Config) -> CellSpec {
    let raw = task.due.as_deref().unwrap_or_default();
    let overdue = task
        .due
        .as_deref()
        .is_some_and(|due| due < today_iso().as_str())
        && !task.is_terminal(&config.tasks.status.terminal());
    let fmt = config.ls.date_format.as_deref().unwrap_or("YYYY-MM-DD");
    let text = if raw.is_empty() {
        String::new()
    } else {
        format_iso(raw, fmt)
    };
    let overdue_color = config.ls.overdue_color.as_deref().unwrap_or("red");
    CellSpec {
        text,
        glyph: None,
        color: if overdue {
            parse_color(overdue_color)
        } else {
            None
        },
    }
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "columns_tests_rules.rs"]
mod tests_rules;
