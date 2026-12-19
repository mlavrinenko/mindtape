//! Compare the planned fields with the candidate, not its source spelling or
//! load-time annotations. A valid task can still be the wrong result.

use std::collections::BTreeMap;

use mindtape::Task;
use typst_harvest::HVal;

use crate::diag::{Diag, Hint, Result};

pub(crate) fn verify_edit(expected: &Task, actual: Option<Task>) -> Result<Task> {
    let actual = actual.ok_or_else(|| {
        Diag::refused("can't verify an edit without an evaluated task")
            .at_file(&expected.file)
            .hint(Hint::new("edit the file by hand"))
    })?;
    if let Some(field) = mismatch(expected, &actual) {
        return Err(Diag::refused("the edit produced an unexpected value for")
            .value(field)
            .at_file(&actual.file)
            .hint(Hint::new("check the task helpers or edit the file by hand")));
    }
    Ok(actual)
}

fn mismatch<'a>(expected: &'a Task, actual: &'a Task) -> Option<&'a str> {
    macro_rules! compare {
        ($($field:ident),+) => {
            $(if expected.$field != actual.$field { return Some(stringify!($field)); })+
        };
    }
    compare!(id, title, tags, start, reviewed, recur);
    if status(expected) != status(actual) {
        return Some("status");
    }
    if !links(expected).eq(links(actual)) {
        return Some("links");
    }
    if expected.waits_on != actual.waits_on {
        return Some("waits-on");
    }
    if !same_estimates(expected, actual) {
        return Some("estimate");
    }
    changed_key(&expected.extras, &actual.extras)
}

// Formatting a multiline content block can leave a space at its boundary.
fn status(task: &Task) -> Option<(&str, Option<&str>, Option<&str>)> {
    task.status.as_ref().map(|s| {
        (
            s.name.as_str(),
            s.date.as_deref(),
            s.note.as_deref().map(str::trim),
        )
    })
}

fn links(task: &Task) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
    task.links.iter().map(|link| {
        (
            link.kind.as_str(),
            link.task.as_str(),
            link.note.as_deref().map(str::trim),
        )
    })
}

// A loaded count has match totals and possibly a query diagnostic. The
// candidate has only the manual part and the queries that produced them.
fn same_estimates(left: &Task, right: &Task) -> bool {
    fn plain(task: &Task) -> impl Iterator<Item = (&String, &f64)> {
        task.estimate
            .iter()
            .filter(|(key, _)| !task.estimate_counts.contains_key(*key))
    }
    plain(left).eq(plain(right))
        && left.estimate_counts.len() == right.estimate_counts.len()
        && left.estimate_counts.iter().all(|(key, count)| {
            right
                .estimate_counts
                .get(key)
                .is_some_and(|other| count.manual == other.manual && count.queries == other.queries)
        })
}

fn changed_key<'a>(
    left: &'a BTreeMap<String, HVal>,
    right: &'a BTreeMap<String, HVal>,
) -> Option<&'a str> {
    left.iter()
        .find(|(key, value)| {
            !right
                .get(*key)
                .is_some_and(|other| same_value(value, other))
        })
        .map(|(key, _)| key.as_str())
        .or_else(|| {
            right
                .keys()
                .find(|key| !left.contains_key(*key))
                .map(String::as_str)
        })
}

// Cache entries store dates as ISO text. A declared number can be rendered
// as an integer even when its in-memory representation is a float.
fn same_value(left: &HVal, right: &HVal) -> bool {
    match (left, right) {
        (HVal::Date(a), HVal::Str(b)) | (HVal::Str(a), HVal::Date(b)) => a == b,
        (HVal::Int(_), HVal::Float(_)) | (HVal::Float(_), HVal::Int(_)) => {
            left.as_f64() == right.as_f64()
        }
        (HVal::Dict(a), HVal::Dict(b)) => changed_key(a, b).is_none(),
        (HVal::Array(a), HVal::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_value(x, y))
        }
        _ => left == right,
    }
}
