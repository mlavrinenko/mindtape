//! The writable fields share one table, one renderer and one mutation path
//! across `mt set`, `mt add --set` and the add hooks.
//!
//! A field is writable when its value is one unambiguous Typst literal: a
//! quoted string, a bare number, an `on(y, m, d)` call, `true` or `false`, or
//! an array of quoted strings. Everything with a richer argument shape keeps
//! its own command or flag: a dated status, a typed edge, a renamed stem, an
//! estimate's unit dict or a destination. [`ELSEWHERE`] names it instead of
//! reporting a typo.
//!
//! A core field comes from [`WRITABLE`], a fixed table in the task emitter's
//! field order. A project's own `x-` field comes from its config: [`get_in`]
//! resolves a declared name to a [`Writable::Extra`], which carries the path
//! into `task.extras` and the type the project declared. The literal it renders
//! is then the project's own. A dotted path resolves to the leaf's declared
//! type, so `x-goals.product.effect` renders as the string `effect` declares,
//! and a dict-key span edit writes that one leaf in place. A record field takes
//! one leaf at a time, and a list inside a record stays a hand edit.
//!
//! The rendering lives here, not in the CLI, so the value `mt set` writes and
//! the value `mt add` inserts cannot drift. Two siblings hold it, and this
//! module re-exports both: `writable_render.rs` turns a value into a literal
//! and reads a field's current value back, and `writable_apply.rs` writes a
//! value into a [`Task`].

use crate::config::Config;
use crate::config::value_type::{Atom, Atoms, Shape as ValueShape};
use crate::model::Task;
use crate::model::fields::is_extra;
use crate::template::RawValue;

pub use super::writable_apply::{apply_op, apply_op_in};
pub use super::writable_render::{
    current_literal, current_literal_in, current_raw, current_raw_in, render_op, render_op_in,
    scalar_raw,
};

/// What a writable field's value looks like once rendered as Typst.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// A quoted, escaped string literal.
    Text,
    /// A bare number. The validator checks whether it is in bounds, or on the
    /// configured scale at all.
    Num,
    /// A `YYYY-MM-DD` argument, rendered as the prelude's `on(y, m, d)`.
    Date,
    /// A `YYYY-MM-DDTHH:MM:SS` timestamp, rendered as a quoted string.
    DateTime,
    /// `true` or `false`, the only two Typst spells.
    Bool,
    /// An array literal. The source reads the field's current items, which
    /// `+=` appends to, and names the type each item renders as. Naming it per
    /// field is what stops a second list field from silently appending to
    /// `tags`.
    List(ListSource),
}

/// Where a list field's current items come from, and what one item is.
#[derive(Debug, Clone, Copy)]
pub enum ListSource {
    /// A core list field, read from the task by its own accessor. Its items are
    /// strings.
    Core(fn(&Task) -> &[String]),
    /// A declared `x-` list field, held as an `HVal::Array` in `task.extras`.
    /// Each item renders as this element atom, which the field's `type`
    /// declares.
    Extra(Atom),
}

impl ListSource {
    /// The atom a declared list's items render as, or `None` for a core list,
    /// whose items are strings.
    #[must_use]
    pub fn element(self) -> Option<Atom> {
        match self {
            Self::Core(_) => None,
            Self::Extra(atom) => Some(atom),
        }
    }
}

/// One field a write command may set.
#[derive(Debug)]
pub struct WritableField {
    /// The field's name, as the task DSL spells it.
    pub name: &'static str,
    /// The literal its value renders to.
    pub shape: Shape,
}

/// One field a write command may set: a core field from [`WRITABLE`], or a
/// field the project declares.
#[derive(Debug, Clone)]
pub enum Writable {
    /// A core field, one of the seven the task emitter writes.
    Core(&'static WritableField),
    /// A declared `x-` field.
    Extra(ExtraField),
}

impl Writable {
    /// The field's name, as the task DSL spells it: the `task.with(…)`
    /// argument a write replaces.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Core(field) => field.name,
            Self::Extra(field) => field.name(),
        }
    }

    /// The literal its value renders to, or `None` for a record, for a list
    /// inside a record, and for a path the declared type does not carry.
    #[must_use]
    pub fn shape(&self, config: &Config) -> Option<Shape> {
        match self {
            Self::Core(field) => Some(field.shape),
            Self::Extra(field) => field.shape(config),
        }
    }

    /// The path into `task.extras`: the field's name, or the dotted path to a
    /// record leaf.
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Core(field) => field.name,
            Self::Extra(field) => &field.path,
        }
    }

    /// Whether the field is a whole `task.with(…)` argument rather than a leaf
    /// inside a record one.
    #[must_use]
    pub fn is_leaf(&self) -> bool {
        match self {
            Self::Core(_) => true,
            Self::Extra(field) => field.is_leaf(),
        }
    }

    /// The literal its value renders to, or the refusal it earns.
    ///
    /// # Errors
    /// [`WritableError::Record`] for a record and for a list inside a record,
    /// which no single literal spells.
    pub fn shape_or_refuse(&self, config: &Config) -> Result<Shape, WritableError> {
        match self {
            Self::Core(field) => Ok(field.shape),
            Self::Extra(field) => field.shape_or_refuse(config),
        }
    }
}

/// A declared `x-` field a write command may set: the path into
/// `task.extras`, and the type its config declares.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtraField {
    /// The path into `task.extras`: the field's name, or a dotted path to a
    /// record leaf. A write replaces the `task.with(…)` argument its root
    /// spells.
    pub path: String,
    /// What the field holds, as `[tasks.fields.<name>] type` spells it.
    pub ty: ValueShape,
}

impl ExtraField {
    /// The `task.with(…)` argument the field lives in: the path's root.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path
            .split_once('.')
            .map_or(self.path.as_str(), |(root, _)| root)
    }

    /// Whether the path points at the field itself rather than at a leaf of a
    /// record it holds.
    #[must_use]
    pub fn is_leaf(&self) -> bool {
        !self.path.contains('.')
    }

    /// The type the path's leaf declares: the field's own type for a leaf, and
    /// the type each dotted segment resolves to for a path into a record.
    /// `None` when a segment points at a key the declared type does not carry.
    #[must_use]
    pub fn leaf_ty<'a>(&'a self, config: &'a Config) -> Option<&'a ValueShape> {
        let mut ty = self.ty_in(config);
        for key in self.path.split('.').skip(1) {
            ty = ty.field(key)?;
        }
        Some(ty)
    }

    /// The literal the leaf's value renders to, or `None` for a record, for a
    /// list inside a record, and for a path the declared type does not carry.
    #[must_use]
    pub fn shape(&self, config: &Config) -> Option<Shape> {
        self.shape_or_refuse(config).ok()
    }

    /// The literal the leaf's value renders to, or the refusal it earns.
    ///
    /// # Errors
    /// [`WritableError::Record`] for a record, and [`WritableError::ListLeaf`]
    /// for a list inside one, which no single literal spells.
    pub(super) fn shape_or_refuse(&self, config: &Config) -> Result<Shape, WritableError> {
        let ty = self.leaf_ty(config).ok_or_else(|| WritableError::Record {
            field: self.path.clone(),
        })?;
        let shape = shape_of(ty);
        if !self.is_leaf()
            && (matches!(ty.resolved(), ValueShape::List(..))
                || matches!(shape, Some(Shape::List(_))))
        {
            return Err(WritableError::ListLeaf {
                field: self.path.clone(),
            });
        }
        shape.ok_or_else(|| WritableError::Record {
            field: self.path.clone(),
        })
    }

    /// The type the project declares for this field, or the one [`get_in`]
    /// resolved when the config does not declare it.
    pub(super) fn ty_in<'a>(&'a self, config: &'a Config) -> &'a ValueShape {
        config
            .tasks
            .fields
            .get(self.name())
            .map_or(&self.ty, |field| field.ty.ty())
    }
}

/// The literal shape `ty` renders to. `None` for a record, whose leaves a
/// dict-key span edit writes, and for a list of anything but a scalar, which no
/// single literal spells. A union renders the first branch that has a shape,
/// the branch [`ValueShape::entry_type`] follows.
pub(super) fn shape_of(ty: &ValueShape) -> Option<Shape> {
    match ty.resolved() {
        ValueShape::Atom(..) => match ty.atoms().and_then(Atoms::single) {
            Some(Atom::String) => Some(Shape::Text),
            Some(Atom::Int | Atom::Number) => Some(Shape::Num),
            Some(Atom::Date) => Some(Shape::Date),
            Some(Atom::DateTime) => Some(Shape::DateTime),
            Some(Atom::Bool) => Some(Shape::Bool),
            Some(Atom::Path) | None => None,
        },
        ValueShape::List(inner, _) => {
            scalar_atom(inner).map(|atom| Shape::List(ListSource::Extra(atom)))
        }
        ValueShape::Union(branches, ..) => branches.iter().find_map(shape_of),
        _ => None,
    }
}

/// The atom `ty` is, or `None` for a list or a record. A list's items render
/// as the atom its element type is. A list of a list or of a record has none,
/// because no single literal spells one item.
pub(super) fn scalar_atom(ty: &ValueShape) -> Option<Atom> {
    ty.atoms().and_then(Atoms::single)
}

/// Every writable field, in the task emitter's own field order: the scalars
/// and lists whose Typst literal is unambiguous. A project's own `x-` field
/// comes from its config instead, through [`get_in`].
pub const WRITABLE: &[WritableField] = &[
    WritableField {
        name: "title",
        shape: Shape::Text,
    },
    WritableField {
        name: "waits-on",
        shape: Shape::List(ListSource::Core(|task| &task.waits_on)),
    },
    WritableField {
        name: "tags",
        shape: Shape::List(ListSource::Core(|task| &task.tags)),
    },
    WritableField {
        name: "start",
        shape: Shape::Date,
    },
];

/// The names that a generic writer cannot set, and the hint that says what to
/// do instead. The writer refuses them by name rather than as unknown: `status`
/// is not a typo for `start`, and a message that suggested so would point the
/// reader at the wrong CLI.
pub const ELSEWHERE: &[(&str, &str)] = &[
    (
        "status",
        "use mt flip <status> <task>, which dates it and follows the legend's transitions",
    ),
    (
        "links",
        "use mt link <task> <kind> <target>, which writes typed edges and checks each target",
    ),
    (
        "reviewed",
        "use mt review <task>, which stamps today's date",
    ),
    (
        "recur",
        "use mt recur <task>, the only command that advances a recurrence",
    ),
    (
        "estimate",
        "an estimate is a unit dict, not a scalar, so edit it by hand and run mt check",
    ),
    (
        "id",
        "use mt mv <task> <new-stem>, which renames it and retargets every inbound edge",
    ),
    (
        "dir",
        "a directory is not a field; --dir chooses it when adding, and mt mv only renames a filed task",
    ),
];

/// The field that replaces a removed core field, and the hint that says how to
/// write it. `priority` left the core for the `x-priority` record a project
/// declares and the `derived.priority` collector that scores it, so a write on
/// the old name points at both.
#[must_use]
pub fn removed(name: &str) -> Option<&'static str> {
    match name {
        "priority" => {
            Some("use x-priority.impact=<n> (and its siblings) instead; derived.priority scores it")
        }
        "due" => Some("use x-due instead; declare it in [tasks.fields.x-due]"),
        _ => None,
    }
}

/// One ordered write to a field: a value to set, or one item to append.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldOp {
    /// `<field>=<value>` (or `<field>@<path>`).
    Set(RawValue),
    /// `<field>+=<value>`.
    Append(String),
}

/// Why a value cannot reach a field.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WritableError {
    /// `+=` on a field that holds one value.
    #[error("+= appends to a list field")]
    AppendToScalar {
        /// The field the token named.
        field: String,
    },
    /// A value for a numeric field that is not a finite number.
    #[error("a number is expected")]
    NotANumber {
        /// The field the value was for.
        field: String,
        /// The value as the caller gave it.
        value: String,
    },
    /// A value for a date field that is not `YYYY-MM-DD`.
    #[error("a YYYY-MM-DD date is expected")]
    NotADate {
        /// The field the value was for.
        field: String,
        /// The value as the caller gave it.
        value: String,
    },
    /// A value for a date-time field that is not `YYYY-MM-DDTHH:MM:SS`.
    #[error("a YYYY-MM-DDTHH:MM:SS timestamp is expected")]
    NotADateTime {
        /// The field the value was for.
        field: String,
        /// The value as the caller gave it.
        value: String,
    },
    /// A value for a boolean field that is neither `true` nor `false`.
    #[error("true or false is expected")]
    NotABool {
        /// The field the value was for.
        field: String,
        /// The value as the caller gave it.
        value: String,
    },
    /// A whole array given to a field that holds one value.
    #[error("one value is expected")]
    ManyValues {
        /// The field the array was for.
        field: String,
    },
    /// A value shape outside every writable field, such as a list of typed
    /// edges.
    #[error("this value shape does not fit the field")]
    WrongShape {
        /// The field the value was for.
        field: String,
    },
    /// A record, which no single literal spells. A record field takes one leaf
    /// at a time.
    #[error("a record field is a hand edit")]
    Record {
        /// The field the token named.
        field: String,
    },
    /// A list inside a record, which stays a hand edit: `+=` on a leaf is its
    /// own task, and `=` would replace the whole list the author laid out.
    #[error("a list inside a record is a hand edit")]
    ListLeaf {
        /// The path the token named.
        field: String,
    },
    /// A dotted path through an authored value that is not a record.
    #[error("a record leaf is a hand edit")]
    Leaf {
        /// The path the token named.
        field: String,
    },
}

/// The writable core field `name` names.
#[must_use]
pub fn get(name: &str) -> Option<&'static WritableField> {
    WRITABLE.iter().find(|field| field.name == name)
}

/// Every writable core field name, in the emitter's field order.
pub fn names() -> impl Iterator<Item = &'static str> {
    WRITABLE.iter().map(|field| field.name)
}

/// [`names`] at a caller's own lifetime, so it chains with the names a config
/// declares.
fn core_names<'a>() -> impl Iterator<Item = &'a str> {
    WRITABLE.iter().map(|field| field.name)
}

/// Whether `name` is a writable core list field.
#[must_use]
pub fn is_list(name: &str) -> bool {
    matches!(get(name).map(|field| field.shape), Some(Shape::List(..)))
}

/// The hint for a core field another command owns, or `None` for any other
/// name. A caller names the field with `Diag::value`.
#[must_use]
pub fn elsewhere(name: &str) -> Option<&'static str> {
    ELSEWHERE
        .iter()
        .find_map(|(field, hint)| (*field == name).then_some(*hint))
}

/// The writable field `name` names: a core field, or an `x-` field the project
/// declares. `None` for any other name, and for a dotted path whose root the
/// project does not declare or whose leaf the declared type does not carry.
#[must_use]
pub fn get_in(name: &str, config: &Config) -> Option<Writable> {
    if let Some(field) = get(name) {
        return Some(Writable::Core(field));
    }
    let root = name.split_once('.').map_or(name, |(root, _)| root);
    if !is_extra(root) {
        return None;
    }
    let declared = config.tasks.fields.get(root)?;
    let field = ExtraField {
        path: name.to_owned(),
        ty: declared.ty.ty().clone(),
    };
    // A dotted path must name a key the declared type carries, so an unknown
    // key reads as an unknown field rather than as a record.
    field.leaf_ty(config)?;
    Some(Writable::Extra(field))
}

/// Every writable field name: the core ones in the emitter's field order, then
/// each `x-` field the project declares that a write can render.
pub fn names_in(config: &Config) -> impl Iterator<Item = &str> + '_ {
    core_names().chain(
        config
            .tasks
            .fields
            .iter()
            .filter(|(name, field)| is_extra(name) && shape_of(field.ty.ty()).is_some())
            .map(|(name, _)| name.as_str()),
    )
}

#[cfg(test)]
#[path = "writable_tests.rs"]
mod tests;
