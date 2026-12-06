//! The table header of each resolved `ls` column.
//!
//! A built-in column keeps one header: `slug#` reads `SLUG#` and `due` reads
//! `DUE`. A declared column reads the `label` its `[ls.columns]` entry sets.
//! With no label it reads the shortest suffix of its key that no other column
//! in the same table shares, with the `x-` prefix dropped. A reader sees
//! `MACHINE` rather than `X-MACHINE`, and `PRODUCT.EFFECT` rather than
//! `X-GOALS.PRODUCT.EFFECT`. A `derived.<name>` column takes the same rule, so
//! `derived.score` reads `SCORE`.
//!
//! The header is a property of the whole resolved order, not of one column. A
//! lone `x-goals.product.readable-tasks.effect` reads `EFFECT`, and the same
//! column beside `x-goals.process.effect` reads `PRODUCT.EFFECT`. That is why
//! [`headers`] takes the order rather than answering per column.
//!
//! CSV does not use these. `--format csv` emits a column under its key, which
//! is stable and unambiguous. The short header is for a reader.

use mindtape::Config;

use super::columns::ColumnId;

/// The worked examples the design states, one row per case: the `x-` keys a
/// table shows and the header each reads. `/columns/` renders the table, so a
/// change to the algorithm's examples reaches the page. The tests hold
/// [`headers`] to every row.
pub const WORKED: [(&[&str], &[&str]); 6] = [
    (&["x-machine"], &["MACHINE"]),
    (&["x-goals.product.readable-tasks.effect"], &["EFFECT"]),
    (
        &["x-goals.product.effect", "x-goals.process.effect"],
        &["PRODUCT.EFFECT", "PROCESS.EFFECT"],
    ),
    (&["x-a.b.c", "x-a.b.d"], &["C", "D"]),
    (&["x-a.b.c", "x-d.b.c"], &["A.B.C", "D.B.C"]),
    (&["x-a.b.c", "x-b.c"], &["A.B.C", "X-B.C"]),
];

/// The cases where an `x-` key collides with the built-in `status` column. The
/// `x-` column lengthens until it clears the built-in's header. `/columns/`
/// renders them after [`WORKED`].
pub const WORKED_BUILT_IN: [(&str, &str); 2] =
    [("x-status", "X-STATUS"), ("x-a.status", "A.STATUS")];

/// One header per column in `order`. A built-in column keeps its fixed label.
/// A declared column reads its configured `label`, and one with none reads the
/// shortest suffix of its key that no other column in the order shares.
///
/// Every `x-` column starts at one segment. While two columns share a header,
/// each colliding `x-` column lengthens by one segment, so the shortest
/// unambiguous suffix wins. `x-goals.product.effect` and
/// `x-goals.process.effect` read `PRODUCT.EFFECT` and `PROCESS.EFFECT`, while
/// `x-a.b.c` beside `x-a.b.d` reads `C` and `D`. A column that runs out of
/// segments falls back to its full key, `x-` prefix included. `x-b.c` beside
/// `x-a.b.c` reads `X-B.C`, and `x-status` beside the built-in `status` reads
/// `X-STATUS`.
///
/// A label never changes, and lengthening cannot separate it from another
/// column. The loop leaves a labelled column at its label and lengthens the
/// unlabelled one beside it. Config load refuses the collisions that leaves, a
/// label against another label or against a built-in header.
#[must_use]
pub fn headers(order: &[ColumnId], config: &Config) -> Vec<String> {
    let fixed: Vec<Option<String>> = order.iter().map(|id| configured(id, config)).collect();
    let mut depths: Vec<usize> = order
        .iter()
        .map(|id| usize::from(matches!(id, ColumnId::Extra(_) | ColumnId::Derived(_))))
        .collect();
    loop {
        let labels: Vec<String> = order
            .iter()
            .zip(&depths)
            .zip(&fixed)
            .map(|((id, depth), fixed)| match fixed {
                Some(label) => label.clone(),
                None => label(id, *depth),
            })
            .collect();
        let mut grew = false;
        for (((id, depth), label), fixed) in
            order.iter().zip(depths.iter_mut()).zip(&labels).zip(&fixed)
        {
            let (ColumnId::Extra(key) | ColumnId::Derived(key)) = id else {
                continue;
            };
            // A label never changes, so a labelled column has nowhere to
            // lengthen to.
            if fixed.is_some() {
                continue;
            }
            if labels.iter().filter(|other| *other == label).count() < 2 {
                continue;
            }
            // The full key is the last resort, so a column that already reads
            // it has nowhere left to lengthen to.
            if *depth <= key.split('.').count() {
                *depth += 1;
                grew = true;
            }
        }
        if !grew {
            return labels;
        }
    }
}

/// The label `[ls.columns]` sets for `id`, or `None` when the column keeps the
/// derived header. A built-in column has no label: its header never changes.
fn configured(id: &ColumnId, config: &Config) -> Option<String> {
    let (ColumnId::Extra(key) | ColumnId::Derived(key)) = id else {
        return None;
    };
    config.ls.columns.get(key)?.label.clone()
}

/// The header `id` reads at `depth` segments, when `[ls.columns]` has no label
/// for it. A built-in reads its key in upper case, and a declared column reads
/// its suffix.
///
/// Every built-in's header is its key in upper case, so `slug#` reads `SLUG#`
/// and `due` reads `DUE`. Deriving it from [`ColumnId::key`] keeps the two
/// tables from drifting, and the header test pins all twelve.
fn label(id: &ColumnId, depth: usize) -> String {
    match id {
        ColumnId::Extra(key) | ColumnId::Derived(key) => suffix(key, depth),
        builtin => builtin.key().to_uppercase(),
    }
}

/// The last `depth` segments of a declared key, in upper case and joined with
/// `.`. The first segment loses its `x-` prefix. A key with fewer than `depth`
/// segments reads whole, `x-` prefix included: the fallback a column takes when
/// it runs out of segments while still colliding.
fn suffix(key: &str, depth: usize) -> String {
    let segments: Vec<&str> = key.strip_prefix("x-").unwrap_or(key).split('.').collect();
    if depth > segments.len() {
        return key.to_uppercase();
    }
    let keep = segments.len().saturating_sub(depth);
    let parts: Vec<String> = segments
        .iter()
        .copied()
        .skip(keep)
        .map(str::to_uppercase)
        .collect();
    parts.join(".")
}

#[cfg(test)]
#[path = "headers_tests.rs"]
mod tests;
