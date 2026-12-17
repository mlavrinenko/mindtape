//! The inbound-edge walk. It finds the *other* task files that reference a task
//! this run is taking away from where it stands. It then splices each of those
//! edges so none of them dangles.
//!
//! One walk serves every command that needs it, because they differ only in
//! where the edge ends up ([`Retarget`]). `mt mv` points the edge at the file
//! stem the task moves to. A flip's `dir` action points it at the path the task
//! moves to, spelled from each referrer's own folder. `mt rm` points it at the
//! SWHID minted for the task, or strips it when git cannot recover the file.
//! Locating an inbound edge, splicing it and counting it are the same work
//! either way.
//!
//! `mt rm` decides per file, so one survivor can hold both kinds of edge at
//! once. [`Retarget::Tombstones`] reads a map from task id to `Option<Swhid>`
//! and splices every edge in one pass. A survivor that references a recoverable
//! task and an unrecoverable one gets one rewritten source, not two writes of
//! the same file.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use crate::diag::Result;
use mindtape::{Task, is_history_pointer, normalize_link};
use typst_cleanup::{Rewrite, Swhid};

use crate::diag::Diag;
use crate::task_edit::task_with;

/// Where an inbound edge to a matched task points once the run is over.
#[derive(Debug, Clone, Copy)]
pub enum Retarget<'a> {
    /// At this file stem. Each raw target keeps its own directory prefix and
    /// extension. `mt mv` renames in place, so only the last path component
    /// changes and `"../sub/old.typ"` becomes `"../sub/new.typ"`.
    Stem(&'a str),
    /// At this file, project-root-relative. Each referrer's own folder decides
    /// the spelling, so a move into another folder repoints every edge to the
    /// path that folder needs ([`mindtape::relative_target`]).
    Path(&'a Path),
    /// At the SWHID minted for the task, or nowhere when the map holds `None`.
    /// This is `mt rm`'s target: a task git can recover keeps its inbound edge
    /// as a history pointer, and one it cannot loses the edge whole.
    Tombstones(&'a HashMap<String, Option<Swhid>>),
}

/// Rewrite every inbound edge that references a task in `matched`, across the
/// task files that are *not* themselves matched. A matched task is the one
/// going away or moving, and its own file is the caller's business, not this
/// walk's.
///
/// Returns one [`Rewrite`] per file whose source actually changed, sorted by
/// relative path for a stable report. The walk leaves every file on disk
/// untouched.
///
/// # Errors
/// A referring file that fails to read, or a spliced source `typst_edit`
/// refuses to reassemble, fails the run.
pub fn inbound_rewrites(
    tasks: &[Task],
    matched: &HashSet<String>,
    root: &Path,
    to: Retarget<'_>,
) -> Result<Vec<Rewrite>> {
    let mut rewrites: Vec<Rewrite> = Vec::new();
    for task in tasks {
        if matched.contains(&task.id) {
            continue;
        }
        let abs = root.join(&task.file);
        let source =
            std::fs::read_to_string(&abs).map_err(|err| Diag::cannot_read(&task.file, &err))?;
        let (edits, links) = inbound_edits(&source, matched, &task.file, to);
        if links == 0 {
            continue;
        }
        let contents = splice(&source, edits, &task.file)?;
        rewrites.push(Rewrite {
            abs,
            rel: task.file.clone(),
            contents,
            links,
        });
    }
    rewrites.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(rewrites)
}

/// `source` with `edits` spliced in, or a refusal that reports `file`.
///
/// # Errors
/// A splice `typst_edit` refuses: an edit out of bounds, off a character
/// boundary, or overlapping the one before it.
pub(crate) fn splice(source: &str, edits: Vec<typst_edit::Edit>, file: &Path) -> Result<String> {
    typst_edit::apply(source, edits).map_err(|err| {
        Diag::failed("can't rewrite links")
            .value(mindtape::display_path(file))
            .cause(&err)
    })
}

/// The edits one referring source needs, and how many inbound edges they cover.
/// The count, not the edit count, is what the report quotes: stripping merges
/// adjacent ranges, so one edit can carry more than one edge away. `referrer`
/// is the referring file, project-root-relative, which is what a
/// [`Retarget::Path`] measures the new target from.
fn inbound_edits(
    source: &str,
    matched: &HashSet<String>,
    referrer: &Path,
    to: Retarget<'_>,
) -> (Vec<typst_edit::Edit>, usize) {
    match to {
        Retarget::Stem(stem) => {
            let edits = stem_edits(source, matched, stem);
            let count = edits.len();
            (edits, count)
        }
        Retarget::Path(path) => {
            let edits = path_edits(source, matched, referrer, path);
            let count = edits.len();
            (edits, count)
        }
        Retarget::Tombstones(map) => tombstone_edits(source, map),
    }
}

/// Point every target literal that references a matched task at `stem`, in
/// place. The edit replaces the quoted literal and moves nothing around it, so
/// a note, an `edge(…)` kind and the sibling edges of a sum survive byte for
/// byte.
fn stem_edits(source: &str, matched: &HashSet<String>, stem: &str) -> Vec<typst_edit::Edit> {
    mindtape::link_target_spans(source)
        .into_iter()
        .filter(|span| matched.contains(&normalize_link(&span.raw)))
        .map(|span| {
            let raw = retarget_raw(&span.raw, stem);
            typst_edit::Edit::new(span.range, format!("\"{raw}\""))
        })
        .collect()
}

/// Point every target literal that references a matched task at `to`, spelled
/// from `referrer`'s own folder. A move into another folder changes the whole
/// relative path, not just the last component. Each referrer then gets its own
/// answer.
fn path_edits(
    source: &str,
    matched: &HashSet<String>,
    referrer: &Path,
    to: &Path,
) -> Vec<typst_edit::Edit> {
    let from_dir = referrer.parent().unwrap_or(Path::new(""));
    let raw = mindtape::slash_path(&mindtape::relative_target(from_dir, to));
    mindtape::link_target_spans(source)
        .into_iter()
        .filter(|span| matched.contains(&normalize_link(&span.raw)))
        .map(|span| typst_edit::Edit::new(span.range, format!("\"{raw}\"")))
        .collect()
}

/// The edits one survivor needs for `mt rm`: strip every edge to a task the map
/// maps to `None`, and repoint every edge to a task it maps to a SWHID. Both
/// kinds land in one edit list, so a survivor that references both gets one
/// spliced source.
///
/// A stripped edge covers its whole helper call, so the literal it named is
/// already inside a strip range and never gets a second edit.
fn tombstone_edits(
    source: &str,
    map: &HashMap<String, Option<Swhid>>,
) -> (Vec<typst_edit::Edit>, usize) {
    let (ranges, stripped) = strip_edits(source, |id| map.get(id).is_some_and(Option::is_none));
    let mut edits: Vec<typst_edit::Edit> = ranges
        .into_iter()
        .map(|range| typst_edit::Edit::new(range, String::new()))
        .collect();
    let mut repointed = 0;
    for span in mindtape::link_target_spans(source) {
        if is_history_pointer(&span.raw) {
            continue;
        }
        let Some(Some(swhid)) = map.get(&normalize_link(&span.raw)) else {
            continue;
        };
        edits.push(typst_edit::Edit::new(
            span.range,
            format!("\"{}\"", swhid.render()),
        ));
        repointed += 1;
    }
    (edits, stripped + repointed)
}

/// `raw` with its file stem replaced by `stem`, keeping the directory prefix
/// and the extension the author wrote: `"../sub/old.typ"` with stem `new` is
/// `"../sub/new.typ"`, and a bare `"old"` is `"new"`.
///
/// String work rather than [`Path`] joining, because a link target carries `/`
/// separators on every platform and rebuilding it through `Path` would emit
/// `\` on Windows.
#[must_use]
pub fn retarget_raw(raw: &str, stem: &str) -> String {
    let (dir, name) = raw
        .rfind('/')
        .map_or(("", raw), |slash| raw.split_at(slash + 1));
    // A leading dot opens a hidden file, not an extension; a stem may itself
    // carry dots (`foo.task-260101.typ`), so only the last one counts.
    let ext = name
        .rfind('.')
        .filter(|dot| *dot > 0)
        .map_or("", |dot| name.split_at(dot).1);
    format!("{dir}{stem}{ext}")
}

/// Which byte ranges of `source` to strip to unlink every task `strip` names.
/// That covers whole edge calls (`edge("depends-on", "gone.typ") + edge("related", "gone.typ")[note]`)
/// and whole `link("gone.typ")` calls, each extended across a `+` operator (and
/// its whitespace) so no dangling operator survives. Returns the merged ranges
/// and how many edges the strip removed.
fn strip_edits(source: &str, strip: impl Fn(&str) -> bool) -> (Vec<Range<usize>>, usize) {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for call in mindtape::link_edges(source) {
        if call
            .targets
            .iter()
            .any(|target| strip(&normalize_link(&target.raw)))
        {
            ranges.push(markup_range(call.range.clone(), source));
        }
    }
    for call in typst_edit::find_calls(source, "link") {
        let targeted = call
            .args
            .iter()
            .filter(|arg| arg.name.is_none())
            .any(|arg| {
                source.as_bytes().get(arg.value_range.start) == Some(&b'"')
                    && strip(&normalize_link(&arg.value))
            });
        if targeted {
            ranges.push(markup_range(call.range.clone(), source));
        }
    }
    let stripped = ranges.len();
    if ranges.is_empty() {
        return (Vec::new(), 0);
    }
    let mut removals: Vec<Range<usize>> = ranges
        .into_iter()
        .map(|range| sweep_operator(range, source))
        .collect();
    removals.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for removal in removals {
        match merged.last_mut() {
            Some(prev) if removal.start <= prev.end => prev.end = prev.end.max(removal.end),
            _ => merged.push(removal),
        }
    }
    // Stripped edges cover the whole `links:` value: drop the named argument.
    if let Some(range) = whole_links_edit(source, &merged) {
        return (std::iter::once(range).collect(), stripped);
    }
    (merged, stripped)
}

/// `range` widened to the `#` that opens a markup call. A stripped call takes
/// its hash with it. A call inside a `links:` value carries no hash, and the
/// byte before it is not one.
fn markup_range(range: Range<usize>, source: &str) -> Range<usize> {
    match range.start.checked_sub(1) {
        Some(hash) if source.as_bytes().get(hash) == Some(&b'#') => hash..range.end,
        _ => range,
    }
}

/// When the stripped edges cover the whole `links:` value, the range of the
/// named argument itself (separator comma and all). Dropping the edges alone
/// would leave a dangling `links: ` key.
fn whole_links_edit(source: &str, merged: &[Range<usize>]) -> Option<Range<usize>> {
    if let Ok(call) = task_with(source)
        && let Some(value) = call.named("links")
    {
        let value = value.value_range.clone();
        let bytes = source.as_bytes();
        let whole = value.clone().all(|byte| {
            bytes.get(byte).is_none_or(u8::is_ascii_whitespace)
                || merged.iter().any(|range| range.contains(&byte))
        });
        if whole {
            let before = bytes
                .iter()
                .take(value.start)
                .rposition(|byte| *byte == b',' || *byte == b'(')
                .map_or(value.start, |pos| pos + 1);
            let mut end = merged
                .iter()
                .filter(|range| range.start < value.end)
                .map(|range| range.end)
                .max()
                .unwrap_or(value.end);
            let cursor = end + whitespace_from(bytes, end);
            if bytes.get(cursor) == Some(&b',') {
                end = cursor + 1;
            }
            return Some(before..end);
        }
    }
    None
}

/// Extend `range` across a `+` operator (`edge + range` or `range + edge`)
/// with its surrounding whitespace, so stripping the edge does not leave a
/// dangling `+`. Both directions: a removed operand may sit anywhere in the
/// sum.
fn sweep_operator(range: Range<usize>, source: &str) -> Range<usize> {
    let bytes = source.as_bytes();
    let mut start = range.start;
    let cursor = range.start - whitespace_before(bytes, range.start);
    if cursor > 0 && bytes.get(cursor - 1) == Some(&b'+') {
        let operator = cursor - 1;
        start = operator - whitespace_before(bytes, operator);
    }
    let ahead = range.end + whitespace_from(bytes, range.end);
    let end = if bytes.get(ahead) == Some(&b'+') {
        ahead + 1 + whitespace_from(bytes, ahead + 1)
    } else {
        range.end
    };
    Range { start, end }
}

/// The number of ASCII-whitespace bytes immediately before `end`.
fn whitespace_before(bytes: &[u8], end: usize) -> usize {
    bytes
        .get(..end)
        .unwrap_or_default()
        .iter()
        .rev()
        .take_while(|byte| byte.is_ascii_whitespace())
        .count()
}

/// The number of ASCII-whitespace bytes immediately from `from` on.
fn whitespace_from(bytes: &[u8], from: usize) -> usize {
    bytes
        .get(from..)
        .unwrap_or_default()
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace())
        .count()
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;
