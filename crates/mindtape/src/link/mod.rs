//! Typed relation edges: the `links:` field's model, scanner and kind registry.
//!
//! A task's `links:` field is a flat array of edges, each shaped
//! `(task: "stem.typ", kind: "…", note: none)` by the prelude's generic
//! `edge(kind, ..targets)` helper (a project may also define shorthand helpers
//! over it). [`Link`] is the parsed
//! Rust projection of one edge, and [`parse_links`] projects the whole marker
//! field. The default kinds live in the public `mindtape:links` pack
//! ([`default_kinds`]). A project's `[[tasks.links.kinds]]` replaces that list
//! whole ([`LinksConfig`]). [`resolve_kind`] and the `*_kinds` helpers are the
//! single place that answers a kind, so validation, readiness, the dependency
//! graph, recurrence and the renderer never hand-roll the lookup.
//!
//! # Files
//!
//! - `kinds.rs`: the kind registry, config and role bindings.
//! - `scan.rs`: the parse-plane scan for a task's outbound link targets.

mod kinds;
pub mod scan;

pub use kinds::{
    KindRule, LinkKind, LinkRole, LinksConfig, NoteRule, acyclic_kinds, blocking_kinds,
    default_kinds, kind_names, kind_targets_tasks, resolve_kind,
};

use typst_harvest::HVal;

pub use crate::config::links_validate::TargetValidator;

/// One typed relation edge, holding a target task, its kind, and an optional
/// note.
///
/// [`parse_links`] produces it from the `links:` marker field. A bare string
/// entry (no helper used) parses to an empty `kind`, which never matches a
/// configured kind. Validation then rejects it as unknown-kind rather than
/// silently dropping it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Raw target path/stem, as written by the authoring helper (such as
    /// `"other.typ"`). Resolved against a loaded task at validation time.
    pub task: String,
    /// Edge kind, matched against the project's configured
    /// `[[tasks.links.kinds]]`. Empty when the marker held a bare string.
    pub kind: String,
    /// Free-form note, required, optional, or forbidden depending on the
    /// kind's [`NoteRule`].
    pub note: Option<String>,
}

/// Parse the `links:` marker field into edges. History-pointer targets
/// (SWHID tombstones minted by `cleanup` in place of a retired task) drop out:
/// they don't reference a loaded task, so they are not a task↔task edge. See
/// [`crate::model::is_history_pointer`]. A present-but-not-an-array value (a
/// bare string, say) reports a [`crate::model::marker::ShapeError`] into `errors`
/// rather than silently coercing to no edges.
///
/// The parser flattens a nested entry rather than dropping it. Each edge call
/// returns an array, so `links: (edge("depends-on", "a.typ"), edge("depends-on", "b.typ"))`,
/// the array spelling of the `+` concatenation, arrives as an array of arrays.
/// The prelude normalizes that at the source, but the prelude comes as a
/// versioned Typst package installed per machine (`mt install`). A project still
/// resolving an older copy emits the nested shape to a current binary. This
/// keeps its edges rather than losing half a dependency graph to a version skew.
/// Anything that is neither an edge nor a nest (a number, a date) reports a
/// [`ShapeError`](crate::model::marker::ShapeError) naming its position, closing
/// the last silent drop on this field. An edge dict carrying `path` reports one
/// too. The engine derives `path` from the resolved target, and authors never
/// supply it.
#[must_use]
pub fn parse_links(
    value: Option<&HVal>,
    errors: &mut Vec<crate::model::marker::ShapeError>,
) -> Vec<Link> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        errors.push(crate::model::marker::shape_error(
            "links", "an array", value,
        ));
        return Vec::new();
    };
    let mut links = Vec::new();
    collect_links(items, &mut Vec::new(), &mut links, errors);
    links
}

/// Append every edge in `items` to `out`, descending into a nested array and
/// reporting anything else. `path` is the entry's index trail from the `links:`
/// field down (`[0]`, `[1][0]`). A report then gives the offending position in a
/// shape the author can count to in their own source.
fn collect_links(
    items: &[HVal],
    path: &mut Vec<usize>,
    out: &mut Vec<Link>,
    errors: &mut Vec<crate::model::marker::ShapeError>,
) {
    for (index, item) in items.iter().enumerate() {
        path.push(index);
        if let Some(nested) = item.as_array() {
            collect_links(nested, path, out, errors);
        } else if let Some(dict) = item.as_dict() {
            if dict.contains_key("path") {
                errors.push(crate::model::marker::shape_message(
                    &format!("links{}.path", index_path(path)),
                    "`path` is derived from the resolved link target and cannot be authored",
                ));
            }
            out.extend(parse_one(item));
        } else if item.as_str().is_some() {
            out.extend(parse_one(item));
        } else {
            errors.push(crate::model::marker::shape_error(
                &format!("links{}", index_path(path)),
                "an edge like edge(\"depends-on\", \"other.typ\")",
                item,
            ));
        }
        path.pop();
    }
}

/// An index trail rendered as Typst-ish subscripts: `[0]`, `[1][0]`.
fn index_path(path: &[usize]) -> String {
    path.iter().map(|index| format!("[{index}]")).collect()
}

/// Parse one `links:` entry: the helper-shaped dict (`task`, `kind`, `note`),
/// or a bare string (kept with an empty `kind` so validation can flag it, see
/// [`Link::kind`]). `None` only for a history pointer. A wrong-shaped entry
/// never reaches here (see [`collect_links`]).
fn parse_one(item: &HVal) -> Option<Link> {
    let (task, kind, note) = if let Some(dict) = item.as_dict() {
        (
            dict.get("task")
                .and_then(HVal::as_str)
                .unwrap_or_default()
                .to_owned(),
            dict.get("kind")
                .and_then(HVal::as_str)
                .unwrap_or_default()
                .to_owned(),
            dict.get("note")
                .and_then(HVal::as_str)
                .map(ToOwned::to_owned),
        )
    } else {
        (item.as_str()?.to_owned(), String::new(), None)
    };
    if crate::model::is_history_pointer(&task) {
        return None;
    }
    Some(Link { task, kind, note })
}

#[cfg(test)]
mod tests;
