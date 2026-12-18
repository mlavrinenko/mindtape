//! The Typst expression engine: a query compiles once and answers every task.
//!
//! An author writes a query such as `status != none and priority >= 7`.
//! [`Compiled`] turns it into a Typst function of the names it may read:
//! [`task`](task_value), [`tasks`](tasks_value), and the bare name of every
//! field [`bindings()`] declares. Each call passes one
//! [`Value`](typst::foundations::Value) per parameter, as often as a caller
//! asks. No call parses the source again.
//!
//! A task reaches a query as one [`task_value`] record.
//! `task.status` and the bare `status` then read one value. The whole loaded
//! set reaches it as one [`tasks_value`]. A set-wide question becomes an array
//! method over it. Only tests reach this engine so far, and the filter swap
//! comes next.
//!
//! A diagnostic arrives as [`ExprError`], placed by the line and column of the
//! string the author wrote rather than of the wrapper around it. That holds
//! with the prelude [`bindings()`] writes in front of it, too.
//!
//! # Files
//!
//! - `bindings.rs`: the `let` lines that give every field its bare name.
//! - `compiled.rs`: the wrapper, the world it evaluates in, and the function
//!   every call goes through.
//! - `error.rs`: [`ExprError`], one Typst diagnostic with its place in the
//!   author's text.
//! - `value.rs`: one task as a Typst record, and the whole loaded set as an
//!   array of them.

mod bindings;
mod compiled;
mod error;
mod value;

pub use self::bindings::{binding_names, bindings};
pub use self::compiled::Compiled;
pub(crate) use self::compiled::{byte_offset, global_names, line_column};
pub use self::error::ExprError;
pub(crate) use self::value::resolved;
pub(crate) use self::value::timestamp;
pub(crate) use self::value::{derived_keys, project, project_with, record_keys, tasks_value_with};
pub use self::value::{task_value, tasks_value};
