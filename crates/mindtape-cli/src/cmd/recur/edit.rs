//! Typst-source rewriting helpers for `mt recur`.
//!
//! The status/due/start edits shared by spawn and mutate, the `links:`
//! recurrence-role edge rewrite (spawn only), and the nested `every()`/`rrule()`
//! `count:` decrement. Same `task_edit::{task_with, upsert_named_arg}` +
//! `typst_edit::apply` shape as `cmd/flip/mod.rs`'s `status_edit` and `cmd/review.rs`'s
//! `build_edit`, just more fields rewritten at once.

use std::ops::Range;

use crate::diag::Result;
use chrono::{Datelike, NaiveDate};
use mindtape::Config;
use mindtape::link::scan::{EdgeScan, scan_edges};
use typst_edit::{Call, Edit, apply, find_calls};

use crate::diag::{Diag, Hint};
use crate::task_edit::{initial_status, task_with, upsert_named_arg};

/// Render a Typst `on(y, m, d)` call for `date`, the same literal shape
/// `cmd/review.rs`'s `build_edit` writes for `reviewed:`.
#[must_use]
pub fn on_call(date: NaiveDate) -> String {
    format!("on({}, {}, {})", date.year(), date.month(), date.day())
}

/// The date inputs one occurrence-advance needs: today (for the status
/// stamp), the source task's current anchor date and `start`, and the freshly
/// computed `next_due`. Bundled so [`status_due_start_edits`] takes one
/// argument instead of four.
#[derive(Debug, Clone, Copy)]
pub struct OccurrenceDates {
    /// Today's date, which the status stamp carries.
    pub today: (i32, u8, u8),
    /// The source task's current date in the `[tasks.recur] due-field` field,
    /// if it set one.
    pub old_due: Option<NaiveDate>,
    /// The source task's current `start:`, if it set one.
    pub old_start: Option<NaiveDate>,
    /// The freshly computed next occurrence date.
    pub next_due: NaiveDate,
}

/// The shifted `start` for one occurrence advance: moves by the same delta as
/// `due` (a "N days before due" offset stays constant across occurrences).
/// `None` when the source task did not set both `due` and `start`, so there is
/// nothing to shift.
#[must_use]
pub fn shift_start(
    old_due: Option<NaiveDate>,
    old_start: Option<NaiveDate>,
    next_due: NaiveDate,
) -> Option<NaiveDate> {
    let (due, start) = (old_due?, old_start?);
    let delta = next_due.signed_duration_since(due);
    start.checked_add_signed(delta)
}

/// The anchor-field/`start:` edits for one occurrence advance: `field` (the
/// name `[tasks.recur] due-field` gives) set to `next_due`, and `start` set to
/// `next_start` when the caller computed a shift (see [`shift_start`]).
///
/// `upsert_named_arg` writes `{name}: {value}` verbatim, so a kebab-case field
/// name doesn't need escaping.
pub fn due_start_edits(
    source: &str,
    call: &Call,
    field: &str,
    next_due: NaiveDate,
    next_start: Option<NaiveDate>,
) -> Result<Vec<Edit>> {
    let mut edits = vec![upsert_named_arg(source, call, field, &on_call(next_due))?];
    if let Some(start) = next_start {
        edits.push(upsert_named_arg(source, call, "start", &on_call(start))?);
    }
    Ok(edits)
}

/// The full set of edits a fresh occurrence needs: status reset to the
/// initial legend value dated `today`, plus [`due_start_edits`]. Shared by
/// spawn (on the copied source) and mutate (in place). `mt recur --skip` calls
/// [`due_start_edits`] directly since it must not touch status.
///
/// # Errors
/// Returns an error when `source` holds no `task.with(…)` call, the config has
/// no status to stamp, or an edit fails to build.
pub fn status_due_start_edits(
    source: &str,
    config: &Config,
    dates: &OccurrenceDates,
) -> Result<Vec<Edit>> {
    let call = task_with(source)?;
    let Some(status) = initial_status(config) else {
        return Err(
            Diag::failed("can't stamp a fresh occurrence: [tasks.status] is empty")
                .hint(Hint::new("declare the statuses in [tasks.status]")),
        );
    };
    let mut edits = vec![upsert_named_arg(
        source,
        &call,
        "status",
        &mindtape::status_value(&status, dates.today, None),
    )?];
    let next_start = shift_start(dates.old_due, dates.old_start, dates.next_due);
    let field = &config.tasks.recur.due_field;
    let due_edits = due_start_edits(source, &call, field, dates.next_due, next_start)?;
    edits.extend(due_edits);
    Ok(edits)
}

/// Point `links:` at `predecessor_stem` with a single `edge(kind,
/// "<stem>.typ")` edge, where `kind` is the configured recurrence-role kind.
/// It creates the `links:` argument when absent and preserves every edge of any
/// other kind.
///
/// It replaces rather than appends, and the difference is the whole point. A
/// spawn's source is its predecessor's source, so an occurrence spawned from an
/// occurrence already carries its recurrence edge. The chain is a linked list,
/// and each occurrence references only the one before it. Appending wrote a
/// second edge, which the default recurrence kind's `max = 1` makes a file `mt
/// check` refuses.
///
/// # Errors
/// Returns an error when `source` carries no `task.with(…)` call, or when the
/// edge of `kind` to replace has an ambiguous shape (computed kind or target,
/// named or spread arguments).
pub fn set_recurred_from(source: &str, predecessor_stem: &str, kind: &str) -> Result<Edit> {
    let call = task_with(source)?;
    let edge = format!(
        "edge({}, \"{predecessor_stem}.typ\")",
        mindtape::typ_str(kind)
    );
    let value_text = match call.named("links") {
        Some(existing) => match without_edge_kind(source, &existing.value_range, &edge, kind)? {
            Some(rewritten) => rewritten,
            None => format!("{} + {edge}", existing.value),
        },
        None => edge,
    };
    upsert_named_arg(source, &call, "links", &value_text)
}

/// The `links:` value in `range` rewritten as every edge call that is not one
/// of `kind`, then `edge`. The rewrite copies each surviving call's text
/// verbatim, which lets a note's markup and custom wrappers pass through
/// untouched rather than being re-rendered. It handles both a named helper and
/// `edge("<kind>", ...)`.
///
/// `Ok(None)` when there is nothing to replace (no edge of `kind` in there, so
/// the plain append is enough). Refuse to rebuild a partial expression:
/// appending would leave two predecessors, and replacement could lose data.
///
/// # Errors
/// The rewrite refuses a call that is recognizably the recurrence edge but has
/// an ambiguous shape (computed kind or target, named or spread arguments),
/// rather than guessing.
fn without_edge_kind(
    source: &str,
    range: &Range<usize>,
    edge: &str,
    kind: &str,
) -> Result<Option<String>> {
    let calls: Vec<EdgeScan> = scan_edges(source);
    let mut matching = calls
        .iter()
        .filter(|call| is_kind_edge(call, kind))
        .peekable();
    if matching.peek().is_none() {
        return Ok(None);
    }
    if matching.any(|call| call.ambiguous) || !calls_account_for_value(source, range, &calls) {
        return Err(Diag::refused("can't replace an ambiguous recurrence edge")
            .value(kind)
            .hint(Hint::new(
                "write it as edge(\"kind\", \"target\") or edit the file by hand",
            )));
    }

    let mut kept: Vec<&str> = calls
        .iter()
        .filter(|call| !is_kind_edge(call, kind))
        .map(|call| source.get(call.range.clone()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| Diag::failed("can't read the surviving edge calls"))?;
    kept.push(edge);
    Ok(Some(kept.join(" + ")))
}

/// Whether `call` is an edge of `kind`, either a named helper (possibly
/// module-qualified) or the generic `edge("<kind>", ...)` form. A computed
/// generic kind is not recognizable here and stays preserved.
fn is_kind_edge(call: &EdgeScan, kind: &str) -> bool {
    call.name == kind
        || call.name.rsplit('.').next() == Some(kind)
        || call.generic_kind.as_deref() == Some(kind)
}

/// Whether the scanned calls cover the whole `links:` value apart from `+` and
/// whitespace, so copying the kept calls preserves everything else.
fn calls_account_for_value(source: &str, range: &Range<usize>, calls: &[EdgeScan]) -> bool {
    let mut cursor = range.start;
    for call in calls {
        let gap = source.get(cursor..call.range.start);
        if !gap.is_some_and(|gap| gap.chars().all(|ch| ch.is_whitespace() || ch == '+')) {
            return false;
        }
        cursor = call.range.end;
    }
    source
        .get(cursor..range.end)
        .is_some_and(|tail| tail.chars().all(|ch| ch.is_whitespace() || ch == '+'))
}

/// Decrement the recur rule's `count:` in place, when the task set one
/// (`None` stays unbounded, so there is nothing to rewrite).
///
/// # Errors
/// Returns an error when `old_count` holds a value but `source` has no
/// `every(...)`/`rrule(...)` call.
pub fn decrement_count_edit(source: &str, old_count: Option<u32>) -> Result<Option<Edit>> {
    let Some(old_count) = old_count else {
        return Ok(None);
    };
    let call = recur_call(source)?;
    let new_count = old_count.saturating_sub(1);
    Ok(Some(upsert_named_arg(
        source,
        &call,
        "count",
        &new_count.to_string(),
    )?))
}

/// Locate the task's `every(...)`/`rrule(...)` call (the `recur:` value).
fn recur_call(source: &str) -> Result<Call> {
    find_calls(source, "every")
        .into_iter()
        .chain(find_calls(source, "rrule"))
        .next()
        .ok_or_else(|| Diag::failed("can't find the every() or rrule() call to update its count"))
}

/// Apply `edits` to `source` with the recur rule's `count:` decremented
/// ([`decrement_count_edit`]), in one atomic splice.
///
/// # Errors
/// Returns an error when the command cannot find the count or apply the edits.
pub fn apply_counted(source: &str, mut edits: Vec<Edit>, count: Option<u32>) -> Result<String> {
    if let Some(edit) = decrement_count_edit(source, count)? {
        edits.push(edit);
    }
    apply_edits(source, edits)
}

/// Apply `edits` to `source` in one atomic splice.
///
/// # Errors
/// Returns an error when the edits overlap or fall out of bounds.
pub fn apply_edits(source: &str, edits: Vec<Edit>) -> Result<String> {
    apply(source, edits).map_err(|err| Diag::failed("can't apply the edits").cause(&err))
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
