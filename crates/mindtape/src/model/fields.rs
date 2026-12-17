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
//! Two fields stay outside the generic comparator because their filter and
//! sort semantics differ rather than merely lacking an implementation.
//! `status` and `ready`: a comparison reads the lifecycle name or the
//! readiness predicate, and an ordering reads the legend position or the
//! readiness rank. `sort.rs` special-cases `status`/`ready` before falling back
//! to this registry for everything else.
//!
//! A declared `x-<ns>` field whose `enum` references a dictionary reads an
//! item's property through a dotted name, as in `x-assignee.roles`. See
//! `crate::model::dict_field`.
//!
//! A filter addresses a field with fixed named parts as `field.property`, a
//! dotted identifier it already parses and a `--sort` spec already carries, so
//! no grammar sits behind this. A property is one [`FieldDef`] like any other.
//! Comparison, `contains`, membership tests and `--sort` all read it through
//! the same registry lookup, and no downstream match statement mentions the
//! property. Authored parts use the serialized name
//! (`status.name`, `status.date`, `status.note`). A derived part specifies its
//! derivation (`status.index`, the 0-based legend position). Bare `status`
//! keeps its deliberate split, where a comparison reads the name and an
//! ordering reads the position, and the explicit properties spell the two
//! apart. A collection (`tags`, `links`) is a list, so it sits beside this
//! registry in [`crate::model::collection`] rather than in it: a comparison
//! reads a scalar. `estimate` is a dict, and `estimate.at("files", default: 0)`
//! reads a unit through [`held`].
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

use crate::config::{Atom, Config, Shape};
use crate::model::Task;

// The computed tier reads beside the authored one, so a caller that already
// holds this registry reaches a derived field through it too.
pub use crate::model::derived::{
    derived, derived_extra, derived_hval, derived_type, derived_type_in, is_derived,
};

/// A resolved field value. String fields compare lexicographically
/// (ISO-correct for dates), and numeric fields compare as numbers. A `date` or
/// `date-time` field's text is ISO, and its lexicographic order is the instant
/// order. [`FieldDef::atom`] says which of the two it is, which is how a
/// comparison aligns a literal to it.
///
/// `Missing` is unequal to every literal, and sorts after every present value.
/// `List` is a list value, an `x-<ns>` array or a collection field. Equality
/// against a literal is false, `"x" in field` tests its elements, and
/// `--sort` orders it by its joined text. `Bool` is a boolean
/// field's own value. It compares with `true` and `false`, and orders false
/// before true. A text literal that spells neither is incomparable to it, so
/// only `!=` holds, the same rule a missing value follows.
///
/// `Record` is a value of named fields. No expression addresses one field of a
/// record yet, so this records the shape a later reader takes. A record as a
/// whole neither compares nor sorts, so `--sort` refuses it with the name of
/// what it holds.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Str(String),
    Num(f64),
    Bool(bool),
    List(Vec<FieldValue>),
    /// A value of named fields, in the order it lists them. A dict an `x-<ns>`
    /// slot holds carries none, because nothing reads inside one.
    Record(Vec<(String, FieldValue)>),
    Missing,
}

/// One comparable field, holding its filter and `--sort` name, how to read it
/// off a task, and the scalar atom its text carries.
pub struct FieldDef {
    pub name: &'static str,
    pub get: fn(&Task, &Config) -> FieldValue,
    /// The atom a comparison reads the field's text as, for the two formats
    /// that order as an instant: `date` and `date-time`. `None` for every
    /// other field, whose text orders as text.
    pub atom: Option<Atom>,
}

// jscpd:ignore-start
// A table of `(name, getter, atom)` entries: any two such tables share a shape
// and nothing else, so there is no logic to extract.
/// Every generically comparable field. The order doesn't matter.
pub const FIELDS: &[FieldDef] = &[
    FieldDef {
        name: "status",
        get: |task, _config| opt_str(task.status.as_ref().map(|status| status.name.clone())),
        atom: None,
    },
    FieldDef {
        name: "status.name",
        get: |task, _config| opt_str(task.status.as_ref().map(|status| status.name.clone())),
        atom: None,
    },
    FieldDef {
        name: "status.date",
        get: |task, _config| opt_str(task.status.as_ref().and_then(|status| status.date.clone())),
        atom: Some(Atom::Date),
    },
    FieldDef {
        name: "status.note",
        get: |task, _config| opt_str(task.status.as_ref().and_then(|status| status.note.clone())),
        atom: None,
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
        atom: None,
    },
    FieldDef {
        name: "title",
        get: |task, _config| FieldValue::Str(task.title.clone()),
        atom: None,
    },
    FieldDef {
        name: "id",
        get: |task, _config| FieldValue::Str(task.id.clone()),
        atom: None,
    },
    FieldDef {
        name: "start",
        get: |task, _config| opt_str(task.start.clone()),
        atom: Some(Atom::Date),
    },
    FieldDef {
        name: "reviewed",
        get: |task, _config| opt_str(task.reviewed.clone()),
        atom: Some(Atom::Date),
    },
    FieldDef {
        name: "modified",
        get: |task, _config| opt_str(task.modified.clone()),
        atom: Some(Atom::Date),
    },
    FieldDef {
        name: "path",
        get: |task, _config| FieldValue::Str(task.file_key()),
        atom: None,
    },
    FieldDef {
        name: "dir",
        get: dir_field,
        atom: None,
    },
    FieldDef {
        name: "depth",
        get: |task, _config| FieldValue::Num(task.depth.into()),
        atom: None,
    },
    FieldDef {
        name: "topo",
        get: |task, _config| FieldValue::Num(task.topo.into()),
        atom: None,
    },
    FieldDef {
        name: "blocks",
        get: |task, _config| FieldValue::Num(task.blocks.into()),
        atom: None,
    },
    FieldDef {
        name: "children",
        get: |task, _config| FieldValue::Num(task.children.into()),
        atom: None,
    },
    FieldDef {
        name: "progress",
        get: |task, _config| task.progress().map_or(FieldValue::Missing, FieldValue::Num),
        atom: None,
    },
];
// jscpd:ignore-end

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
/// jobs `FIELDS` backs, so a substring match is the one place it is searchable.
pub const BODY_FIELD: &str = "body";

/// Every `links[].note` on a task, concatenated for substring matching.
/// Link notes are prose (`edge("related", "x")[why]`) but live on `links[].note`, not
/// in [`BODY_FIELD`]. It is text-only like `body`, so it joins the same tier
/// rather than entering [`FIELDS`].
pub const NOTE_FIELD: &str = "note";

/// A task's authored and derived tags (see `Task::all_tags`), joined for
/// substring matching. `tags` is a controlled vocabulary with `"tag" in tags`
/// for exact membership, so this is the substring-match escape hatch. It is
/// text-only like `body`, so it joins the same tier rather than entering
/// [`FIELDS`].
pub const TAGS_FIELD: &str = "tags";

/// Fields addressable by substring matching but carrying no comparison or sort
/// semantics, so they stay out of [`FIELDS`]: prose ([`BODY_FIELD`],
/// [`NOTE_FIELD`]) and the tag vocabulary ([`TAGS_FIELD`]).
const TEXT_ONLY_CONTAINS_FIELDS: [&str; 3] = [BODY_FIELD, NOTE_FIELD, TAGS_FIELD];

/// The substring-match field vocabulary holds every [`FIELDS`] name plus the
/// text-only tier ([`TEXT_ONLY_CONTAINS_FIELDS`]). One derived source of
/// truth, so substring matching never hand-matches field names of its own.
/// That is exactly the drift this module exists to end (see the module doc).
#[must_use]
pub fn is_contains_field(name: &str) -> bool {
    TEXT_ONLY_CONTAINS_FIELDS.contains(&name) || get(name).is_some()
}

/// Every name [`is_contains_field`] accepts, [`FIELDS`] first then the
/// text-only tier, for "expected one of ..." error messages (an unknown
/// explicit substring field, or an unknown name in a configured default
/// haystack).
#[must_use]
pub fn contains_field_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = field_names().collect();
    names.extend(TEXT_ONLY_CONTAINS_FIELDS);
    names
}

/// Whether `name` names an `x-<ns>` extension slot, the only field kind a
/// project declares and [`Task::extras`] holds.
#[must_use]
pub fn is_extra(name: &str) -> bool {
    name.starts_with("x-")
}

/// One `x-<ns>` value as a [`FieldValue`], read by the type `[tasks.fields]`
/// declares for it when `ty` is `Some`. A value the type does not accept reads
/// [`FieldValue::Missing`]. Without a declaration the `HVal` variant decides.
#[must_use]
pub fn from_extra(value: &HVal, ty: Option<&Shape>) -> Option<FieldValue> {
    let entry = ty.and_then(Shape::entry_type);
    match (value, ty) {
        (HVal::Dict(_), _) => None,
        (HVal::Array(items), None | Some(Shape::List(..))) => Some(FieldValue::List(
            items
                .iter()
                .filter_map(|item| from_extra(item, entry))
                .collect(),
        )),
        (scalar, Some(Shape::Atom(atoms, _))) => Some(atom_value(scalar, atoms.single())),
        (_, Some(_)) | (HVal::Null, _) => Some(FieldValue::Missing),
        (scalar, None) => Some(from_hval(scalar)),
    }
}

/// One scalar read as `atom`, or missing when the union allows more than one.
fn atom_value(value: &HVal, atom: Option<Atom>) -> FieldValue {
    let Some(atom) = atom else {
        return FieldValue::Missing;
    };
    match (atom, value) {
        (Atom::Bool, HVal::Bool(flag)) => FieldValue::Bool(*flag),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        (Atom::Int | Atom::Number, HVal::Int(num)) => FieldValue::Num(*num as f64),
        (Atom::Int, HVal::Float(num)) if num.fract() == 0.0 => FieldValue::Num(*num),
        (Atom::Number, HVal::Float(num)) => FieldValue::Num(*num),
        (Atom::String | Atom::Path, HVal::Str(text)) | (Atom::Date, HVal::Date(text)) => {
            FieldValue::Str(text.clone())
        }
        (Atom::Date | Atom::DateTime, HVal::Str(text)) => Shape::atom(atom)
            .parse_text(text)
            .map_or(FieldValue::Missing, |value| from_hval(&value)),
        _ => FieldValue::Missing,
    }
}

/// An `x-<ns>` slot's value on `task`, read by the type `[tasks.fields]`
/// declares for its root. A dotted `name` walks the record path, and the leaf
/// reads by the type the path resolves to. [`FieldValue::Missing`] when the
/// slot is unset or the declared type lacks the path, and [`FieldValue::Record`]
/// for a dict leaf, which has no comparable value.
#[must_use]
pub fn extra(task: &Task, name: &str, ty: Option<&Shape>) -> FieldValue {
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
    from_extra(value, leaf).unwrap_or(FieldValue::Record(Vec::new()))
}

/// The type `[tasks.fields]` declares for `name`'s root, or `None`. [`extra`]
/// resolves the leaf of a dotted path from it.
#[must_use]
pub fn extra_type<'a>(config: &'a Config, name: &str) -> Option<&'a Shape> {
    config
        .tasks
        .fields
        .get(root_of(name))
        .map(|field| field.ty.ty())
}

/// The scalar atom `name` carries, when a comparison must read its text as
/// more than text: a `date` or a `date-time`. A core field reads it off its
/// [`FieldDef`], and an `x-<ns>` name off the leaf of the type
/// `[tasks.fields]` declares for it. `None` for every other name, and for a
/// name that is not a field.
#[must_use]
pub fn atom_of(config: &Config, name: &str) -> Option<Atom> {
    if is_extra(name) {
        return extra_type(config, name)
            .and_then(|ty| path_type(ty, name))
            .and_then(Shape::single_atom);
    }
    get(name).and_then(|def| def.atom)
}

/// Whether `[tasks.fields]` carries `name`'s dotted path: true for a name it
/// does not declare, and for a declared root whose type holds every key or
/// opens the record that holds one.
#[must_use]
pub fn carries_path(config: &Config, name: &str) -> bool {
    extra_type(config, name).is_none_or(|ty| accepts_path(ty, name))
}

/// Whether `ty` accepts `name`'s dotted path: every key is a declared field, or
/// the record that holds it allows an undeclared one.
fn accepts_path(ty: &Shape, name: &str) -> bool {
    keys(name)
        .try_fold(ty, |ty, key| {
            ty.field(key)
                .or_else(|| ty.allows_undeclared().then_some(ty))
        })
        .is_some()
}

/// The record keys `name` walks after its `x-<ns>` slot.
fn keys(name: &str) -> impl Iterator<Item = &str> + '_ {
    let (_, path) = split_path(name);
    path.into_iter().flat_map(|rest| rest.split('.'))
}

/// The type `name`'s leaf takes under the declared `root` type: the root itself
/// for a bare name, else each record key. `None` when the type lacks the path.
///
/// [`crate::config::ls::is_column`] resolves a column name through it, so a
/// column and a filter agree on which paths a declared type carries. The `ls`
/// renderer reads a column's leaf type through it too. A date cell then formats
/// through `[ls] date-format`, and a list cell descends into its entry type.
pub fn path_type<'a>(root: &'a Shape, name: &str) -> Option<&'a Shape> {
    keys(name).try_fold(root, |ty, key| ty.field(key))
}

/// The value at `name` on `task`: the `x-<ns>` slot, then each record key.
/// `None` when the slot is unset, a key misses, or the leaf is `none`.
pub(crate) fn walk<'a>(task: &'a Task, name: &str) -> Option<&'a HVal> {
    let leaf = keys(name).try_fold(task.extras.get(root_of(name))?, |value, key| value.get(key));
    leaf.filter(|leaf| !leaf.is_null())
}

/// The `x-<ns>` slot `name` starts with, before any `.`-separated record key.
#[must_use]
pub fn root_of(name: &str) -> &str {
    split_path(name).0
}

/// Split `name` at its first `.` into the part before it and the record path
/// after it. A name without a `.` has no path.
pub(crate) fn split_path(name: &str) -> (&str, Option<&str>) {
    name.split_once('.')
        .map_or((name, None), |(head, rest)| (head, Some(rest)))
}

/// Any harvested value as a [`FieldValue`]. A dict is a record, not a list.
pub(crate) fn from_hval(value: &HVal) -> FieldValue {
    match value {
        HVal::Null => FieldValue::Missing,
        HVal::Bool(flag) => FieldValue::Bool(*flag),
        // An authored integer is far below 2^52, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        HVal::Int(num) => FieldValue::Num(*num as f64),
        HVal::Float(num) => FieldValue::Num(*num),
        HVal::Str(text) | HVal::Date(text) => FieldValue::Str(text.clone()),
        HVal::Array(items) => FieldValue::List(items.iter().map(from_hval).collect()),
        HVal::Dict(_) => FieldValue::Record(Vec::new()),
    }
}

/// A task's value for one of the fields a
/// [`crate::model::field_descriptor::Descriptor`] describes, as the marker held
/// it. `tags` (authored and derived) reads as an array of text, `estimate` as a
/// dict of its units, and a declared field as authored, walking a dotted
/// name's record path. `None` for an unset field.
#[must_use]
pub fn held(task: &Task, name: &str) -> Option<HVal> {
    match name {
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

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
