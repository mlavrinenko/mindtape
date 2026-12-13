//! `len(field)`: the one count over a list value, split out of `predicates.rs`
//! (file-size gate).
//!
//! A collection (`tags`, `links`), an `x-<ns>` array and a list derived field
//! all read through [`crate::filter::field_value`], so this reads one place.

use evalexpr::{DefaultNumericTypes, Node};

use crate::filter::expr::one_field;
use crate::filter::{Ctx, FilterError, field_value};
use crate::model::fields::FieldValue;

/// `len(field)`: how many items a list field holds. A missing field counts
/// zero, so a gated collector and an empty section read alike.
pub(crate) fn len_value(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<f64, FilterError> {
    let name = one_field(children, "len").map_err(FilterError::Invalid)?;
    match field_value(ctx.task, &name, ctx.config)? {
        FieldValue::List(items) => Ok(items.len() as f64),
        FieldValue::Missing => Ok(0.0),
        _ => Err(FilterError::call(
            "len() reads a list field",
            "len(derived.changes) <= 5",
        )),
    }
}
