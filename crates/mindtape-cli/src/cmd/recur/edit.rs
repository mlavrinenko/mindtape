//! Typst-source rewriting helpers for `mt recur`.
//!
//! Edits for status, the two task dates, the recurrence-role edge, and the
//! `count:` inside the active `recur:` argument.

use std::ops::Range;

use crate::diag::Result;
use chrono::{Datelike, NaiveDate};
use mindtape::link::scan::{EdgeScan, scan_edges};
use mindtape::recur::dates::{date_to_ymd, format_iso};
use mindtape::{Config, Status};
use typst_edit::{Call, Edit, apply, find_calls};

use crate::diag::{Diag, Hint};
use crate::task_edit::{initial_status, task_with, upsert_named_arg};

/// Render a Typst `on(y, m, d)` call for `date`, the same literal shape
/// `cmd/review.rs`'s `build_edit` writes for `reviewed:`.
#[must_use]
pub fn on_call(date: NaiveDate) -> String {
    format!("on({}, {}, {})", date.year(), date.month(), date.day())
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

/// Reset a fresh occurrence to the initial status dated `today`, with no note.
pub(super) fn status_edit(
    source: &str,
    call: &Call,
    config: &Config,
    today: NaiveDate,
) -> Result<(Edit, Status)> {
    let Some(name) = initial_status(config) else {
        return Err(
            Diag::failed("can't stamp a fresh occurrence: [tasks.status] is empty")
                .hint(Hint::new("declare the statuses in [tasks.status]")),
        );
    };
    let value = mindtape::status_value(&name, date_to_ymd(today), None);
    let edit = upsert_named_arg(source, call, "status", &value)?;
    Ok((
        edit,
        Status {
            name,
            date: Some(format_iso(today)),
            note: None,
        },
    ))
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

/// Write the planned count unless the series runs indefinitely.
pub(super) fn count_edit(source: &str, task: &Call, count: Option<u32>) -> Result<Option<Edit>> {
    let Some(count) = count else {
        return Ok(None);
    };
    let missing = || Diag::failed("can't find the every() or rrule() call to update its count");
    let range = &task.named("recur").ok_or_else(missing)?.value_range;
    let mut calls = find_calls(source, "every")
        .into_iter()
        .chain(find_calls(source, "rrule"))
        .filter(|call| range.start <= call.range.start && call.range.end <= range.end);
    let call = calls.next().ok_or_else(missing)?;
    if calls.next().is_some() {
        return Err(
            Diag::refused("can't tell which recurrence call to update").hint(Hint::new(
                "use one every() or rrule() call in recur: or edit the file by hand",
            )),
        );
    }
    upsert_named_arg(source, &call, "count", &count.to_string()).map(Some)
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
