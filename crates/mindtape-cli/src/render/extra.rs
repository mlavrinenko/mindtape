//! The cell of a declared `x-` field in the `ls` table.
//!
//! A built-in column's cell is a Rust arm in [`crate::render::columns`]. An
//! `x-` column has no arm: `[tasks.fields]` declares its type, and the cell
//! renders by that type. One reader, [`mindtape::extra`], resolves the value
//! and walks a dotted path, so a column and a filter agree on what a field
//! holds and on which paths a declared type carries.
//!
//! The table and CSV read the same value and differ in one place: a date. The
//! table shows it through `[ls] date-format`, and CSV leaves its ISO text, the
//! way the `due` column's CSV cell does.

use mindtape::config::{Atom, Shape};
use mindtape::{
    Config, FieldValue, Task, extra, extra_type, format_iso, format_num, path_type, root_of,
};

use super::color::parse_color;
use super::field::CellSpec;

/// What a list cell joins its elements with. The same separator
/// [`mindtape::waits_on`] puts between a task's blockers.
const LIST_SEP: &str = ", ";

/// The `ls` table's cell for the `x-` column `name`: the value read by the
/// type `[tasks.fields]` declares, rendered the way that type reads.
///
/// A number reads as its digits, a bool as `true` or `false`, a date through
/// `[ls] date-format`, a list joined, and a string as written. A missing value
/// is blank, as a built-in column's is. A root field with a matching `display`
/// rule shows the rule's text and color instead. A dotted path renders by its
/// type.
#[must_use]
pub fn cell(task: &Task, name: &str, config: &Config) -> CellSpec {
    let ty = extra_type(config, name);
    let value = extra(task, name, ty);
    if name == root_of(name)
        && let Some(rule) = config
            .tasks
            .fields
            .get(name)
            .and_then(|field| field.display_for(&value))
    {
        return CellSpec {
            text: rule.value.clone(),
            glyph: None,
            color: rule.color.as_deref().and_then(parse_color),
        };
    }
    CellSpec {
        text: render(
            &value,
            ty.and_then(|ty| path_type(ty, name)),
            Some(date_format(config)),
        )
        .unwrap_or_default(),
        glyph: None,
        color: None,
    }
}

/// The plain value CSV emits for the `x-` column `name`: as [`cell`], with a
/// date left as its ISO text.
#[must_use]
pub fn raw(task: &Task, name: &str, config: &Config) -> String {
    text(task, name, config, None)
}

/// `[ls] date-format`, or the default `YYYY-MM-DD`.
fn date_format(config: &Config) -> &str {
    config.ls.date_format.as_deref().unwrap_or("YYYY-MM-DD")
}

/// The text `name` reads on `task`. A date goes through `date_format` when that
/// is `Some`.
fn text(task: &Task, name: &str, config: &Config, date_format: Option<&str>) -> String {
    let ty = extra_type(config, name);
    let leaf = ty.and_then(|ty| path_type(ty, name));
    render(&extra(task, name, ty), leaf, date_format).unwrap_or_default()
}

/// One value as its column reads it, or `None` when it has none: a missing
/// value, and a record, which [`mindtape::is_column`] refuses as a root and as
/// a path's leaf.
///
/// A list drops the items it cannot render before it joins them, and one
/// unreadable item leaves the separator out.
fn render(value: &FieldValue, leaf: Option<&Shape>, date_format: Option<&str>) -> Option<String> {
    match value {
        FieldValue::Num(num) => Some(format_num(*num)),
        FieldValue::Str(text) => Some(match (leaf, date_format) {
            (Some(ty), Some(fmt)) if ty.is_atom(Atom::Date) => format_iso(text, fmt),
            _ => text.clone(),
        }),
        FieldValue::List(items) => {
            let entry = leaf.and_then(Shape::entry_type);
            let rendered: Vec<String> = items
                .iter()
                .filter_map(|item| render(item, entry, date_format))
                .collect();
            Some(rendered.join(LIST_SEP))
        }
        FieldValue::Record | FieldValue::Missing => None,
    }
}

#[cfg(test)]
#[path = "extra_tests.rs"]
mod tests;
