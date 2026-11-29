//! The table header of each resolved `ls` column.
//!
//! A built-in column keeps one header: `slug#` reads `SLUG#` and `due` reads
//! `DUE`. An `x-` column has no fixed label, because its key is a path the
//! project chose. It reads the shortest suffix of that key no other column in
//! the same table shares, with the `x-` prefix dropped. A reader sees
//! `MACHINE` rather than `X-MACHINE`, and `PRODUCT.EFFECT` rather than
//! `X-GOALS.PRODUCT.EFFECT`.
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

/// One header per column in `order`. A built-in column keeps its fixed label,
/// and an `x-` column reads the shortest suffix of its key that no other
/// column in the order shares.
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
/// `config` is where a custom column label will come from
/// (`label-an-x-column`), the one lookup this algorithm will gain.
#[must_use]
pub fn headers(order: &[ColumnId], _config: &Config) -> Vec<String> {
    let mut depths: Vec<usize> = order
        .iter()
        .map(|id| usize::from(matches!(id, ColumnId::Extra(_))))
        .collect();
    loop {
        let labels: Vec<String> = order
            .iter()
            .zip(&depths)
            .map(|(id, depth)| label(id, *depth))
            .collect();
        let mut grew = false;
        for ((id, depth), label) in order.iter().zip(depths.iter_mut()).zip(&labels) {
            let ColumnId::Extra(key) = id else {
                continue;
            };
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

/// The header `id` reads at `depth` segments. A built-in reads its key in upper
/// case, and an `x-` column reads its suffix.
///
/// Every built-in's header is its key in upper case, so `slug#` reads `SLUG#`
/// and `due` reads `DUE`. Deriving it from [`ColumnId::key`] keeps the two
/// tables from drifting, and the header test pins all twelve.
fn label(id: &ColumnId, depth: usize) -> String {
    match id {
        ColumnId::Extra(key) => suffix(key, depth),
        builtin => builtin.key().to_uppercase(),
    }
}

/// The last `depth` segments of an `x-` key, in upper case and joined with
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
