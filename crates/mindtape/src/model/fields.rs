//! Canonical registry of task fields comparable in a filter expression or a
//! `--sort` spec.
//!
//! `filter::field_value` and `sort`'s generic per-field comparator both read
//! [`FIELDS`], so wiring a field in here gives it filter *and* sort support
//! together. There is no second match statement to remember. Before this
//! module existed, `filter/mod.rs` and `sort.rs` each hand-rolled their own
//! field-name match, and they drifted. `assignee` and `reviewed` were
//! comparable in a filter but silently unsortable.
//!
//! Three fields stay outside the generic comparator because their filter and
//! sort semantics differ rather than merely lacking an implementation.
//! `status` and `ready` are two: a comparison reads the lifecycle name or the
//! readiness predicate, and an ordering reads the legend position or the
//! readiness rank. `role` is the third, a virtual, filter-only field with no
//! `Task` field behind it (see `filter::role_field`). `sort.rs` special-cases
//! `status`/`ready`/`priority`/`difficulty` before falling back to this
//! registry for everything else.
//!
//! A filter addresses a field with fixed named parts as `field.property`, a
//! dotted identifier it already parses and a `--sort` spec already carries, so
//! no grammar sits behind this. A property is one [`FieldDef`] like any other.
//! Comparison, `has`/`miss`, `contains`, `matches`, and `--sort` all read it
//! through the same registry lookup, and no downstream match statement
//! mentions the property. Authored parts use the serialized name
//! (`status.name`, `status.date`, `status.note`). A derived part specifies its
//! derivation (`status.index`, the 0-based legend position). Bare `status`
//! keeps its deliberate split, where a comparison reads the name and an
//! ordering reads the position, and the explicit properties spell the two
//! apart. Collections (`links`, `estimate`, `tags`) stay out until an
//! aggregate meaning exists for them, and `has(field, value)` reads `tags` and
//! `estimate` through [`held`].
//!
//! A field with allowed values, a default or a requirement is one
//! [`crate::model::field_descriptor::Descriptor`].
//!
//! `path` is the task's project-root-relative source path
//! ([`Task::file_key`]), and is deliberately not spelled `file`. The `file`
//! column renders the same task's path relative to the working directory, so
//! one name covered two values that coincide inside the project root and
//! diverge under `-w <other-project>`. There a filter copied from the listing
//! silently produced an empty result, which is also what a correct filter over
//! an empty result set looks like
//! (`truth/tasks/2026-09/the-file-filter-field-and-the-file-column-name-different-paths.typ`).
//! Display stays working-directory-relative (the only form openable from where
//! the reader is standing). The comparable value stays root-relative, so a
//! filter saved in `.mindtape/config.toml` means the same thing wherever `mt`
//! runs from.
//!
//! `dir` is `path`'s parent directory, `""` for a task in a root itself, so a
//! rule about placement reads one field instead of splitting a path.
//!
//! The loader derives `depth`, `topo`, `blocks`, `children` and `progress`, and
//! nothing authors them. That covers folder
//! nesting, dependency level, transitive leverage, and the `parent`-edge child
//! count and terminal share (see `crate::graph::dep_rank`). `progress` alone
//! can be missing, because a task with no children has no share to report.
//! They enter here rather than taking a special case, because they are plain
//! numbers on `Task` by the time a filter or a sort sees one. The generic
//! comparator then already orders them right. That is the whole point of a
//! registry: listing a graph-derived rank once gives it both
//! `mt ls 'blocks > 3'` and `--sort blocks:desc`.

use typst_harvest::HVal;

use crate::config::{Config, PriorityConfig, ValueAtom, ValueType};
use crate::model::Task;
use crate::model::numeric::NumValue;

/// A resolved field value. String fields compare lexicographically
/// (ISO-correct for dates), and numeric fields compare as numbers. `Missing`
/// is unequal to every filter literal (see `filter::compare`) and, for sort,
/// orders after every present value. `List` is an `x-<ns>` array: it equals
/// nothing, `has(field, value)` reads its elements, and `--sort` orders it by
/// its joined text.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Str(String),
    Num(f64),
    List(Vec<FieldValue>),
    /// A record value. Presence and membership read it, but it neither
    /// compares nor sorts.
    Record,
    Missing,
}

/// One comparable field, holding its filter and `--sort` name and how to read
/// it off a task.
pub struct FieldDef {
    pub name: &'static str,
    pub get: fn(&Task, &Config) -> FieldValue,
}

/// Every generically comparable field. The order doesn't matter.
pub const FIELDS: &[FieldDef] = &[
    FieldDef {
        name: "status",
        get: |task, _config| opt_str(task.status.as_ref().map(|status| status.name.clone())),
    },
    FieldDef {
        name: "status.name",
        get: |task, _config| opt_str(task.status.as_ref().map(|status| status.name.clone())),
    },
    FieldDef {
        name: "status.date",
        get: |task, _config| opt_str(task.status.as_ref().and_then(|status| status.date.clone())),
    },
    FieldDef {
        name: "status.note",
        get: |task, _config| opt_str(task.status.as_ref().and_then(|status| status.note.clone())),
    },
    FieldDef {
        name: "status.index",
        get: |task, config| {
            task.status
                .as_ref()
                .and_then(|status| {
                    config
                        .tasks
                        .status
                        .entries
                        .iter()
                        .position(|entry| entry.value == status.name)
                })
                .map_or(FieldValue::Missing, |index| FieldValue::Num(index as f64))
        },
    },
    FieldDef {
        name: "priority",
        get: |task, config| num_field(task.priority.as_ref(), Some(&config.tasks.priority)),
    },
    FieldDef {
        name: "difficulty",
        get: |task, _config| num_field(task.difficulty.as_ref(), None),
    },
    FieldDef {
        name: "kind",
        get: |task, _config| opt_str(task.kind.clone()),
    },
    FieldDef {
        name: "title",
        get: |task, _config| FieldValue::Str(task.title.clone()),
    },
    FieldDef {
        name: "id",
        get: |task, _config| FieldValue::Str(task.id.clone()),
    },
    FieldDef {
        name: "due",
        get: |task, _config| opt_str(task.due.clone()),
    },
    FieldDef {
        name: "start",
        get: |task, _config| opt_str(task.start.clone()),
    },
    FieldDef {
        name: "reviewed",
        get: |task, _config| opt_str(task.reviewed.clone()),
    },
    FieldDef {
        name: "path",
        get: |task, _config| FieldValue::Str(task.file_key()),
    },
    FieldDef {
        name: "dir",
        get: dir_field,
    },
    FieldDef {
        name: "assignee",
        get: |task, _config| opt_str(task.assignee.clone()),
    },
    FieldDef {
        name: "depth",
        get: |task, _config| FieldValue::Num(task.depth.into()),
    },
    FieldDef {
        name: "topo",
        get: |task, _config| FieldValue::Num(task.topo.into()),
    },
    FieldDef {
        name: "blocks",
        get: |task, _config| FieldValue::Num(task.blocks.into()),
    },
    FieldDef {
        name: "children",
        get: |task, _config| FieldValue::Num(task.children.into()),
    },
    FieldDef {
        name: "progress",
        get: |task, _config| task.progress().map_or(FieldValue::Missing, FieldValue::Num),
    },
];

/// Every [`FIELDS`] name, in registry order: the fields a filter compares
/// and `--sort` orders, which `mt _cli --json` hands the docs.
pub fn field_names() -> impl Iterator<Item = &'static str> {
    FIELDS.iter().map(|def| def.name)
}

/// Look up a field by its filter/`--sort` name.
#[must_use]
pub fn get(name: &str) -> Option<&'static FieldDef> {
    FIELDS.iter().find(|def| def.name == name)
}

/// `body` holds a task's prose, verbatim and already marker-free (the
/// `#show: task.with(…)` head never reaches it). It is deliberately outside
/// [`FIELDS`]: prose is neither comparable (`==`/`<`) nor sortable, the two
/// jobs `FIELDS` backs, so `contains()` is the one place it is searchable.
pub const BODY_FIELD: &str = "body";

/// Every `links[].note` on a task, concatenated for `contains()` matching.
/// Link notes are prose (`related("x")[why]`) but live on `links[].note`, not
/// in [`BODY_FIELD`]. It is text-only like `body`, so it joins the same tier
/// rather than entering [`FIELDS`].
pub const NOTE_FIELD: &str = "note";

/// A task's authored and derived tags (see `Task::all_tags`), joined for
/// `contains()` matching. `tags` is a controlled vocabulary with `has_tag()`
/// for exact match, so this is the substring-match escape hatch. It is
/// text-only like `body`, so it joins the same tier rather than entering
/// [`FIELDS`].
pub const TAGS_FIELD: &str = "tags";

/// Fields addressable by `contains()` but carrying no comparison or sort
/// semantics, so they stay out of [`FIELDS`]: prose ([`BODY_FIELD`],
/// [`NOTE_FIELD`]) and the tag vocabulary ([`TAGS_FIELD`]).
const TEXT_ONLY_CONTAINS_FIELDS: [&str; 3] = [BODY_FIELD, NOTE_FIELD, TAGS_FIELD];

/// The `contains()` field vocabulary: every [`FIELDS`] name, plus the
/// text-only tier ([`TEXT_ONLY_CONTAINS_FIELDS`]). One derived source of
/// truth, so `contains()` never hand-matches field names of its own. That is
/// exactly the drift this module exists to end (see the module doc).
#[must_use]
pub fn is_contains_field(name: &str) -> bool {
    TEXT_ONLY_CONTAINS_FIELDS.contains(&name) || get(name).is_some()
}

/// Every name [`is_contains_field`] accepts, [`FIELDS`] first then the
/// text-only tier, for "expected one of ..." error messages (an unknown
/// explicit `contains()` field, or an unknown name in a configured default
/// haystack).
#[must_use]
pub fn contains_field_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = field_names().collect();
    names.extend(TEXT_ONLY_CONTAINS_FIELDS);
    names
}

/// Whether `name` names an `x-<ns>` extension slot. Every such name reads,
/// whether `[tasks.fields]` declares it or not: a declaration adds validation,
/// not readability.
#[must_use]
pub fn is_extra(name: &str) -> bool {
    name.starts_with("x-")
}

/// One `x-<ns>` value as a [`FieldValue`], read by the type `[tasks.fields]`
/// declares for it when `ty` is `Some`. A `number` slot then never yields text,
/// a `bool` slot never yields a number, and a `date` reads as its padded ISO
/// text. A value the type does not accept reads [`FieldValue::Missing`], and
/// the write check reports the mismatch. Without a declaration the `HVal`
/// variant decides, and `None` is a dict, which stays presence-only.
#[must_use]
pub fn from_extra(value: &HVal, ty: Option<&ValueType>) -> Option<FieldValue> {
    let entry = ty.and_then(ValueType::entry_type);
    match (value, ty) {
        (HVal::Dict(_), _) => None,
        (HVal::Array(items), None | Some(ValueType::List(_))) => Some(FieldValue::List(
            items
                .iter()
                .filter_map(|item| from_extra(item, entry))
                .collect(),
        )),
        (scalar, Some(ValueType::Atom(atom))) => Some(atom_value(scalar, *atom)),
        (_, Some(_)) | (HVal::Null, _) => Some(FieldValue::Missing),
        (scalar, None) => Some(from_hval(scalar)),
    }
}

/// One scalar read as `atom`: a boolean as `true` or `false`, a number as a
/// number, text as written, and a date as its padded ISO text.
fn atom_value(value: &HVal, atom: ValueAtom) -> FieldValue {
    match (atom, value) {
        (ValueAtom::Bool, HVal::Bool(flag)) => FieldValue::Str(flag.to_string()),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        (ValueAtom::Int | ValueAtom::Number, HVal::Int(num)) => FieldValue::Num(*num as f64),
        (ValueAtom::Number, HVal::Float(num)) => FieldValue::Num(*num),
        (ValueAtom::String | ValueAtom::Path, HVal::Str(text))
        | (ValueAtom::Date, HVal::Date(text)) => FieldValue::Str(text.clone()),
        (ValueAtom::Date, HVal::Str(text)) => ValueType::Atom(atom)
            .parse_text(text)
            .map_or(FieldValue::Missing, |value| from_hval(&value)),
        _ => FieldValue::Missing,
    }
}

/// An `x-<ns>` slot's value on `task`, read by the type `[tasks.fields]`
/// declares for its root. A dotted `name` walks the record path, and the leaf
/// reads by the type the path resolves to. [`FieldValue::Missing`] when the
/// slot is unset, a key misses, or the declared type lacks the path, and
/// [`FieldValue::Record`] for a dict leaf, which has no comparable value.
#[must_use]
pub fn extra(task: &Task, name: &str, ty: Option<&ValueType>) -> FieldValue {
    let leaf = match ty {
        Some(ty) => match path_type(ty, name) {
            Some(leaf) => Some(leaf),
            None => return FieldValue::Missing,
        },
        None => None,
    };
    let Some(value) = walk(task, name) else {
        return FieldValue::Missing;
    };
    from_extra(value, leaf).unwrap_or(FieldValue::Record)
}

/// The type `[tasks.fields]` declares for `name`'s root, or `None`. [`extra`]
/// resolves the leaf of a dotted path from it.
#[must_use]
pub fn extra_type<'a>(config: &'a Config, name: &str) -> Option<&'a ValueType> {
    config
        .tasks
        .fields
        .get(root_of(name))
        .map(|field| field.ty.ty())
}

/// Whether `[tasks.fields]` carries `name`'s dotted path: true for a name it
/// does not declare, and for a declared root whose type holds every key.
#[must_use]
pub fn carries_path(config: &Config, name: &str) -> bool {
    extra_type(config, name).is_none_or(|ty| path_type(ty, name).is_some())
}

/// The record keys `name` walks after its `x-<ns>` slot.
fn keys(name: &str) -> impl Iterator<Item = &str> + '_ {
    split_path(name)
        .1
        .into_iter()
        .flat_map(|rest| rest.split('.'))
}

/// The type `name`'s leaf takes under the declared `root` type: the root itself
/// for a bare name, else each record key. `None` when the type lacks the path.
///
/// [`crate::config::ls::is_column`] resolves a column name through it, so a
/// column and a filter agree on which paths a declared type carries. The `ls`
/// renderer reads a column's leaf type through it too. A date cell then formats
/// through `[ls] date-format`, and a list cell descends into its entry type.
pub fn path_type<'a>(root: &'a ValueType, name: &str) -> Option<&'a ValueType> {
    keys(name).try_fold(root, |ty, key| ty.field(key))
}

/// The value at `name` on `task`: the `x-<ns>` slot, then each record key.
/// `None` when the slot is unset or a key misses.
pub(crate) fn walk<'a>(task: &'a Task, name: &str) -> Option<&'a HVal> {
    keys(name).try_fold(task.extras.get(root_of(name))?, |value, key| value.get(key))
}

/// The `x-<ns>` slot `name` starts with, before any `.`-separated record key.
#[must_use]
pub fn root_of(name: &str) -> &str {
    split_path(name).0
}

/// Whether `name` names a derived field: `derived.<collector>` or a record
/// path inside one.
#[must_use]
pub fn is_derived(name: &str) -> bool {
    name.starts_with("derived.")
}

/// The declared type of `name`, when it is a derived field. `None` for an
/// undeclared collector or an undeclared record field, so a filter that
/// references one fails load.
#[must_use]
pub fn derived_type<'a>(config: &'a Config, name: &str) -> Option<&'a crate::config::ValueType> {
    derived_type_in(&config.tasks.collectors, name)
}

/// [`derived_type`] over the collectors alone, for a caller that doesn't hold
/// a whole config (sort validation).
#[must_use]
pub fn derived_type_in<'a>(
    collectors: &'a [crate::config::CollectorSpec],
    name: &str,
) -> Option<&'a crate::config::ValueType> {
    let rest = name.strip_prefix("derived.")?;
    let (collector, sub) = split_path(rest);
    let spec = collectors.iter().find(|spec| spec.name == collector)?;
    let mut ty = &spec.returns;
    if let Some(sub) = sub {
        for field in sub.split('.') {
            ty = ty.field(field)?;
        }
    }
    Some(ty)
}

/// The raw value of a derived field on `task`, or `None` when the collector's
/// filter excludes the task, the config lacks the collector, or the record path
/// misses.
#[must_use]
pub fn derived_hval<'a>(task: &'a Task, name: &str) -> Option<&'a HVal> {
    let rest = name.strip_prefix("derived.")?;
    let (collector, sub) = split_path(rest);
    let mut value = task.derived.get(collector)?;
    if let Some(sub) = sub {
        for field in sub.split('.') {
            value = value.get(field)?;
        }
    }
    Some(value)
}

/// A derived field as a [`FieldValue`]: a scalar, a list, a record, or
/// missing.
#[must_use]
pub fn derived(task: &Task, name: &str, config: &Config) -> Option<FieldValue> {
    derived_type(config, name)?;
    Some(derived_hval(task, name).map_or(FieldValue::Missing, from_hval))
}

/// Split `name` at its first `.` into the part before it and the record path
/// after it. A name without a `.` has no path.
fn split_path(name: &str) -> (&str, Option<&str>) {
    name.split_once('.')
        .map_or((name, None), |(head, rest)| (head, Some(rest)))
}

/// Any harvested value as a [`FieldValue`]. A dict is a record, not a list.
fn from_hval(value: &HVal) -> FieldValue {
    match value {
        HVal::Null => FieldValue::Missing,
        HVal::Bool(flag) => FieldValue::Str(flag.to_string()),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        HVal::Int(num) => FieldValue::Num(*num as f64),
        HVal::Float(num) => FieldValue::Num(*num),
        HVal::Str(text) | HVal::Date(text) => FieldValue::Str(text.clone()),
        HVal::Array(items) => FieldValue::List(items.iter().map(from_hval).collect()),
        HVal::Dict(_) => FieldValue::Record,
    }
}

/// A task's value for one of the fields a
/// [`crate::model::field_descriptor::Descriptor`] describes, as the marker held
/// it. `kind` and `assignee` read as text, `tags` (authored and derived) as an
/// array of text, `estimate` as a dict of its units, and an `x-<ns>` slot as
/// authored, walking a dotted name's record path. `None` for an unset `kind`,
/// `assignee` or slot, a record key that misses, and any other name.
#[must_use]
pub fn held(task: &Task, name: &str) -> Option<HVal> {
    let text = |value: &Option<String>| value.clone().map(HVal::Str);
    match name {
        "kind" => text(&task.kind),
        "assignee" => text(&task.assignee),
        "tags" => Some(HVal::Array(
            task.all_tags().into_iter().map(HVal::Str).collect(),
        )),
        "estimate" => Some(HVal::Dict(
            task.estimate
                .iter()
                .map(|(unit, quantity)| (unit.clone(), HVal::Float(*quantity)))
                .collect(),
        )),
        slot if is_extra(slot) => walk(task, slot).cloned(),
        _ => None,
    }
}

fn opt_str(value: Option<String>) -> FieldValue {
    value.map_or(FieldValue::Missing, FieldValue::Str)
}

/// `key`'s parent directory, `""` when it references a file in a root itself.
fn parent_dir(key: &str) -> String {
    key.rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_owned())
}

/// The `dir` field: [`parent_dir`] of the task's [`Task::file_key`].
fn dir_field(task: &Task, _config: &Config) -> FieldValue {
    FieldValue::Str(parent_dir(&task.file_key()))
}

/// A numeric scalar field (`priority`/`difficulty`) as a comparable value. A
/// raw number compares numerically, and a label falls back to a string compare,
/// so `priority == "high"` matches the written label. A framework value
/// resolves its score through `priority` when given the priority config.
fn num_field(value: Option<&NumValue>, priority: Option<&PriorityConfig>) -> FieldValue {
    match value {
        Some(NumValue::Num(num)) => FieldValue::Num(*num),
        Some(NumValue::Label(label)) => FieldValue::Str(label.clone()),
        Some(framework @ NumValue::Framework { .. }) => priority
            .and_then(|config| config.resolve(framework))
            .map_or(FieldValue::Missing, FieldValue::Num),
        None => FieldValue::Missing,
    }
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
