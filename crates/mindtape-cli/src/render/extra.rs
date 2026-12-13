//! The cell of a declared field in the `ls` table: an `x-<ns>` field, or a
//! `derived.<name>` collector.
//!
//! A built-in column's cell is a Rust arm in [`crate::render::columns`]. A
//! declared column has no arm: `[tasks.fields]` or the collector's `returns`
//! declares its type, and the cell renders by that type. One reader per tier
//! resolves the value and walks a dotted path: [`mindtape::extra`] for an
//! `x-<ns>` field, [`mindtape::derived_extra`] for a derived one. A column and
//! a filter then agree on what a field holds and on which paths a declared
//! type carries.
//!
//! The table and CSV read the same value and differ in two places: a date and a
//! `display` rule. The table shows a date through `[ls] date-format`, and CSV
//! leaves its ISO text, the way the `due` column's CSV cell does. A matching
//! `display` rule replaces the table's cell text and color, or colors the raw
//! text when it has no `value`, and CSV keeps the raw value.

use mindtape::config::{Atom, DisplayRule, Shape};
use mindtape::{
    CollectorSpec, Config, FieldValue, Task, derived_extra, derived_type, extra, extra_type,
    format_iso, format_num, path_type, root_of,
};

use super::color::parse_color;
use super::columns::plain;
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
/// rule shows the rule's text and color instead, or the raw text in the rule's
/// color when the rule has no `value`. A dotted path renders by its type.
#[must_use]
pub fn cell(task: &Task, name: &str, config: &Config) -> CellSpec {
    let ty = extra_type(config, name);
    let value = extra(task, name, ty);
    let text = raw_text(&value, ty.and_then(|ty| path_type(ty, name)), config);
    if name == root_of(name)
        && let Some(rule) = config
            .tasks
            .fields
            .get(name)
            .and_then(|field| field.display_for(&value, terminal(task, config)))
    {
        return displayed(rule, text);
    }
    plain(text)
}

/// The plain value CSV emits for the `x-` column `name`: as [`cell`], with a
/// date left as its ISO text.
#[must_use]
pub fn raw(task: &Task, name: &str, config: &Config) -> String {
    text(task, name, config, None)
}

/// The `ls` table's cell for the derived column `name`: the value read by the
/// collector's `returns` type, rendered the way that type reads.
///
/// A number reads as its digits, a date through `[ls] date-format`, a list
/// joined, and a string as written. A missing value is blank, as a built-in
/// column's is. A collector with a matching `display` rule shows the rule's
/// text and color instead, or the raw text in the rule's color when the rule
/// has no `value`. A record never reaches here: [`mindtape::is_column`] refuses
/// one.
#[must_use]
pub fn derived_cell(task: &Task, name: &str, config: &Config) -> CellSpec {
    let ty = derived_type(config, name);
    let value = derived_extra(task, name, ty);
    let text = raw_text(&value, ty, config);
    if let Some(rule) =
        collector(config, name).and_then(|spec| spec.display_for(&value, terminal(task, config)))
    {
        return displayed(rule, text);
    }
    plain(text)
}

/// The raw cell text `value` reads as `leaf`, before any `display` rule: a date
/// through `[ls] date-format`, and blank when the type cannot render it.
fn raw_text(value: &FieldValue, leaf: Option<&Shape>, config: &Config) -> String {
    render(value, leaf, Some(date_format(config))).unwrap_or_default()
}

/// The cell a matching `display` rule renders: its text, or `raw` when the rule
/// has no `value`, in its color.
fn displayed(rule: &DisplayRule, raw: String) -> CellSpec {
    CellSpec {
        text: rule.value.clone().unwrap_or(raw),
        glyph: None,
        color: rule.color.as_deref().and_then(parse_color),
    }
}

/// Whether `task`'s status is in the project's terminal set, the flag a
/// `display` rule reads as `terminal`.
fn terminal(task: &Task, config: &Config) -> bool {
    task.is_terminal(&config.tasks.status.terminal())
}

/// The collector `name` reads, when `name` is a collector's own field rather
/// than a record path inside one. A `display` rule sits on the collector. A
/// dotted path carries none.
fn collector<'a>(config: &'a Config, name: &str) -> Option<&'a CollectorSpec> {
    let rest = name.strip_prefix("derived.")?;
    if rest.contains('.') {
        return None;
    }
    config
        .tasks
        .collectors
        .iter()
        .find(|spec| spec.name == rest)
}

/// The plain value CSV emits for the derived column `name`: as
/// [`derived_cell`], with a date left as its ISO text.
#[must_use]
pub fn derived_raw(task: &Task, name: &str, config: &Config) -> String {
    let ty = derived_type(config, name);
    render(&derived_extra(task, name, ty), ty, None).unwrap_or_default()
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
        FieldValue::Bool(flag) => Some(flag.to_string()),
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
        FieldValue::Record(_) | FieldValue::Missing => None,
    }
}

#[cfg(test)]
#[path = "extra_tests.rs"]
mod tests;
