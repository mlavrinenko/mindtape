//! The Typst expression engine: a query compiles once and answers every task.
//!
//! An author writes a query such as `rate * 2`, and [`Compiled::new`] turns it
//! into a Typst function of the names it may read. [`Compiled::call`] passes
//! that function one [`Value`](typst::foundations::Value) per parameter, as
//! often as a caller asks, and no call parses the source again. Only tests
//! reach this engine so far: a task record and the field bindings come next.
//!
//! A diagnostic arrives as [`ExprError`], placed by the line and column of the
//! string the author wrote rather than of the wrapper around it.
//!
//! # Files
//!
//! - `compiled.rs`: the wrapper, the world it evaluates in, and the function
//!   every call goes through.
//! - `error.rs`: [`ExprError`], one Typst diagnostic with its place in the
//!   author's text.

mod compiled;
mod error;

pub use self::compiled::Compiled;
pub use self::error::ExprError;
