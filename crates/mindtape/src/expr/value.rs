//! A task as the Typst record a query reads, and the whole loaded set as an
//! array of those records.
//!
//! [`task_value`] is the one builder that fixes the value each name carries.
//! `task.status` and the bare `status` the prelude binds
//! ([`crate::expr::bindings()`]) then read one value. [`tasks_value`] is that
//! record per task, in the order the caller holds them. A set-wide question
//! becomes an array method rather than a second Rust walk:
//! `tasks.filter(t => t.status.name == "wip").len()`.
//!
//! # Shapes
//!
//! Text arrives as `str`, a number as `int` or `float`, a boolean as `bool`, a
//! date and a date-time as a real `datetime`, a list as `array`, a dict as
//! `dict`, and an absent optional as `none`. A date arrives as `datetime`'s own
//! value rather than the `YYYY-MM-DD` text the task file writes. A dict arrives
//! all the way down.
//!
//! Every value comes from the reader the filter already reads that name
//! through, and a record cannot then disagree with a filter:
//!
//! - a [`FIELDS`] entry calls its own getter, which is how `dir`, `depth` and
//!   the rest keep the meaning they have in a filter. A `date` field is the day
//!   its text names and a `date-time` a real timestamp. `modified` is a
//!   timestamp on the task and a `date` in the registry, the shape
//!   `mt ls 'modified >= now()'` compares. The record carries that day.
//! - `tags` and `links` call their [`COLLECTIONS`] getter. That is the one
//!   table listing what an edge holds: `task` as written, `kind`, `note`, and
//!   the derived local target `path` (`none` when missing or external).
//! - `estimate` is [`fields::held`], a dict of unit to quantity.
//! - `body` and `note` are [`predicates::text_only_value`], the text a
//!   substring search reads. `body` is the task's prose after the
//!   `#show: task.with(…)` marker, verbatim and marker-free. `note` is every
//!   `links[].note`, space-joined.
//! - `derived` is one entry per collector the config declares, read through
//!   [`derived_hval`]. A collector whose `when` excluded the task reads `none`.
//! - an `x-<ns>` slot is [`fields::walk`], the raw harvest value. A dict then
//!   arrives whole, and a `date`-declared slot reads a text date as a date, the
//!   rule [`fields::extra`] applies.
//!
//! The record's keys are exactly the names a query may write. The record
//! carries a key only for a name that is a field, and a misspelling fails the
//! compile instead of answering `none`.
//!
//! # Numbers
//!
//! A number a [`FIELDS`] entry answers as a [`FieldValue::Num`] arrives as a
//! `float`, the shape a comparison reads it as. Typst compares a float with an
//! int, and `depth == 2` and `progress < 1` read as they always did. A number an
//! [`HVal`] carries keeps the variant it has, and a collector whose `returns`
//! is an `integer` arrives as an `int`.
//!
//! # What is not here
//!
//! `ready` and `blocked` are predicates the filter prelude binds, not values a
//! record holds. `terminal` is a record boolean read off the configured status
//! legend, so both `terminal` and `task.terminal` work. A task's file, its waits,
//! its recurrence and its body markers stay out, since no filter reads them
//! today.

use typst::foundations::{Array, Datetime, Dict, Value};
use typst_harvest::HVal;

use crate::config::{Atom, Config};
use crate::filter::predicates;
use crate::model::Task;
use crate::model::collection::{self, COLLECTIONS, LinkResolver};
use crate::model::derived::derived_hval;
use crate::model::fields::{self, FIELDS, FieldDef, FieldValue};

/// The terminal boolean, the estimate dict, the two prose fields, and the dict
/// holding each declared collector's value sit outside every registry.
const OWN_KEYS: [&str; 5] = ["estimate", "body", "note", "derived", "terminal"];

/// One task as the record a query reads.
#[must_use]
pub fn task_value(task: &Task, config: &Config) -> Value {
    project(task, config, |_| true)
}

/// A query that never sees `task` itself needs only the fields its bare
/// bindings read. Keep their values and order identical to the whole record.
pub(crate) fn project(task: &Task, config: &Config, reads: impl Fn(&str) -> bool) -> Value {
    project_with(task, config, reads, None)
}

/// [`project`] with a loaded-set index resolving `links[].path`. `None` leaves
/// every edge's `path` as `none`.
pub(crate) fn project_with(
    task: &Task,
    config: &Config,
    reads: impl Fn(&str) -> bool,
    links: Option<&LinkResolver>,
) -> Value {
    let mut record = Dict::new();
    if reads("status") {
        record.insert("status".into(), status_value(task, config));
    }
    for def in FIELDS {
        if reads(def.name) && top_level(def) {
            record.insert(def.name.into(), field_value(def, task, config));
        }
    }
    for field in COLLECTIONS {
        if reads(field.name) {
            record.insert(
                field.name.into(),
                resolved(field.value(task, config, links), None),
            );
        }
    }
    if reads("estimate") {
        record.insert("estimate".into(), estimate_value(task));
    }
    if reads("body") {
        record.insert("body".into(), prose_value(task, fields::BODY_FIELD));
    }
    if reads("note") {
        record.insert("note".into(), prose_value(task, fields::NOTE_FIELD));
    }
    if reads("derived") {
        record.insert("derived".into(), Value::Dict(derived_value(task, config)));
    }
    if reads("terminal") {
        record.insert(
            "terminal".into(),
            Value::Bool(task.is_terminal(&config.tasks.status.terminal())),
        );
    }
    for name in extra_keys(config).filter(|name| reads(name)) {
        record.insert(name.into(), extra_value(task, name, config));
    }
    Value::Dict(record)
}

/// The whole loaded set as the same records, one per task, in the order given.
/// Each edge's `path` resolves against this set.
#[must_use]
pub fn tasks_value(tasks: &[Task], config: &Config) -> Value {
    let links = LinkResolver::new(tasks);
    tasks_value_with(tasks, config, Some(&links))
}

/// [`tasks_value`] over an index the caller already built, so a set-wide query
/// and the per-task record share one lookup instead of scanning the set again.
pub(crate) fn tasks_value_with(
    tasks: &[Task],
    config: &Config,
    links: Option<&LinkResolver>,
) -> Value {
    Value::Array(
        tasks
            .iter()
            .map(|task| project_with(task, config, |_| true, links))
            .collect::<Array>(),
    )
}

/// Every top-level key [`task_value`] writes, in the order it writes them: the
/// [`FIELDS`] roots, the [`COLLECTIONS`], the dict and prose keys, and every
/// `x-<ns>` root `[tasks.fields]` declares.
#[must_use]
pub fn record_keys<'a>(config: &'a Config) -> Vec<&'a str> {
    let mut keys: Vec<&'a str> = Vec::new();
    for def in FIELDS {
        let root = fields::split_path(def.name).0;
        if !keys.contains(&root) {
            keys.push(root);
        }
    }
    for name in collection::collection_names() {
        keys.push(name);
    }
    for name in OWN_KEYS {
        keys.push(name);
    }
    for name in extra_keys(config) {
        keys.push(name);
    }
    keys
}

/// The names the `derived` dict carries: one per collector the config declares,
/// in declaration order.
pub fn derived_keys(config: &Config) -> impl Iterator<Item = &str> + '_ {
    config
        .tasks
        .collectors
        .iter()
        .map(|spec| spec.name.as_str())
}

/// The `x-<ns>` roots `[tasks.fields]` declares, in config order.
fn extra_keys(config: &Config) -> impl Iterator<Item = &str> + '_ {
    config
        .tasks
        .fields
        .keys()
        .filter(|name| fields::is_extra(name.as_str()))
        .map(String::as_str)
}

/// Whether `def` is a top-level record key. `status` gathers its named parts
/// into one dict, so neither it nor a part of it is one.
fn top_level(def: &FieldDef) -> bool {
    matches!(fields::split_path(def.name), (root, None) if root != "status")
}

/// `status` as the dict a filter reads: the lifecycle name, the date the task
/// entered it, its note, and the legend position. `none` when the task carries
/// no status at all.
fn status_value(task: &Task, config: &Config) -> Value {
    if task.status.is_none() {
        return Value::None;
    }
    let mut dict = Dict::new();
    for def in FIELDS {
        if let ("status", Some(part)) = fields::split_path(def.name) {
            dict.insert(part.into(), field_value(def, task, config));
        }
    }
    Value::Dict(dict)
}

/// One [`FieldDef`]'s value on `task`, through its own getter and with the
/// format its text carries.
fn field_value(def: &FieldDef, task: &Task, config: &Config) -> Value {
    resolved((def.get)(task, config), def.atom)
}

/// `estimate` as the dict of unit to quantity a filter reads, empty when the
/// task carries none.
fn estimate_value(task: &Task) -> Value {
    fields::held(task, "estimate").map_or_else(|| Value::Dict(Dict::new()), |held| held.to_value())
}

/// One prose field's text, `none` for a name that carries none.
fn prose_value(task: &Task, name: &str) -> Value {
    predicates::text_only_value(task, name)
        .map_or(Value::None, |text| Value::Str(text.as_str().into()))
}

/// The `derived` dict: one key per collector the config declares, `none` when
/// the collector's `when` excluded the task.
fn derived_value(task: &Task, config: &Config) -> Dict {
    let mut dict = Dict::new();
    for name in derived_keys(config) {
        let value =
            derived_hval(task, &format!("derived.{name}")).map_or(Value::None, HVal::to_value);
        dict.insert(name.into(), value);
    }
    dict
}

/// One declared `x-<ns>` slot as Typst reads it, `none` when the task leaves it
/// unset. The raw harvest value is the reader, which keeps a dict whole. A slot
/// the declared type makes a date reads a text date as a date, as
/// [`fields::extra`] does.
fn extra_value(task: &Task, name: &str, config: &Config) -> Value {
    let Some(raw) = fields::walk(task, name) else {
        return Value::None;
    };
    match (raw, fields::atom_of(config, name)) {
        // A declared scalar reads the way `fields::extra` reads it: text the
        // declared atom refuses is absent, not a string. The record keeps the
        // native `datetime` a valid date names.
        (HVal::Str(text), Some(atom)) => {
            let accepted = fields::from_extra(raw, fields::extra_type(config, name))
                .is_some_and(|value| !matches!(value, FieldValue::Missing));
            if accepted {
                text_value(text, Some(atom))
            } else {
                Value::None
            }
        }
        _ => raw.to_value(),
    }
}

/// A field value as Typst reads it, `atom` being the format its text carries.
pub(crate) fn resolved(value: FieldValue, atom: Option<Atom>) -> Value {
    match value {
        FieldValue::Str(text) => text_value(&text, atom),
        FieldValue::Num(num) => Value::Float(num),
        FieldValue::Bool(flag) => Value::Bool(flag),
        FieldValue::List(items) => {
            Value::Array(items.into_iter().map(|item| resolved(item, None)).collect())
        }
        FieldValue::Record(entries) => Value::Dict(record(entries)),
        FieldValue::Missing => Value::None,
    }
}

/// A record of named values, the shape a `links` edge carries.
fn record(entries: Vec<(String, FieldValue)>) -> Dict {
    let mut dict = Dict::new();
    for (name, value) in entries {
        dict.insert(name.as_str().into(), resolved(value, None));
    }
    dict
}

/// One field's text as Typst reads it: a `date` becomes the day its text names,
/// a timestamp included, and a `date-time` the whole timestamp. Text that names
/// neither stays the text, the fallback [`HVal::to_value`] takes.
fn text_value(text: &str, atom: Option<Atom>) -> Value {
    match atom {
        // A `date` field is the day its text names, padded as the declared
        // type reads it. Text that also carries a time keeps it, so
        // `modified >= ago("3 hours")` still measures an instant; a
        // comparison reads the whole spelling either way.
        Some(Atom::Date) => timestamp(text)
            .or_else(|| padded_day(text))
            .map_or_else(|| Value::Str(text.into()), Value::Datetime),
        Some(Atom::DateTime) => {
            timestamp(text).map_or_else(|| Value::Str(text.into()), Value::Datetime)
        }
        _ => Value::Str(text.into()),
    }
}

/// A date's text padded to `YYYY-MM-DD` and read as a `datetime`.
fn padded_day(text: &str) -> Option<Datetime> {
    let (year, month, day) = crate::date::parse_ymd(text)?;
    Datetime::from_ymd(year, month, day)
}

/// The `datetime` a `YYYY-MM-DDTHH:MM:SS` local timestamp names.
pub(crate) fn timestamp(text: &str) -> Option<Datetime> {
    let stamp: jiff::civil::DateTime = crate::date::parse_datetime(text)?.parse().ok()?;
    Datetime::from_ymd_hms(
        i32::from(stamp.year()),
        u8::try_from(stamp.month()).ok()?,
        u8::try_from(stamp.day()).ok()?,
        u8::try_from(stamp.hour()).ok()?,
        u8::try_from(stamp.minute()).ok()?,
        u8::try_from(stamp.second()).ok()?,
    )
}

#[cfg(test)]
#[path = "value_tests.rs"]
mod tests;
