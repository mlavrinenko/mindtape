//! The literals a `choice` slot accepts: reading them off a `choices: (...)`
//! argument, and rendering one back as the Typst source it spells.
//!
//! A choice keeps its own type. `choices: (1, 2, 3)` holds three integers and
//! `choices: ("a", "b")` two strings. A filled slot then writes `1` for the
//! first and `"a"` for the second. Reading every entry as a string, as this
//! once did, quoted each one: a `number` field's choice filed `"3"`, and the
//! type check refused it.
//!
//! Split out of `template/mod.rs` to keep that file under its line budget.

use typst_syntax::ast;

use crate::config::FieldLiteral;
use crate::model::numeric::format_num;

/// The literals a `choices: (...)` argument spells, in written order. An entry
/// that is not a string, a number or a bool drops out, since a slot cannot
/// render it. A bare literal, such as `choices: "a"`, reads as a one-entry
/// list, and `none` or an empty array reads as none.
pub(super) fn parse_literal_array(source: &str) -> Vec<FieldLiteral> {
    let root = typst_syntax::parse_code(source);
    let Some(expr) = root
        .children()
        .find_map(typst_syntax::SyntaxNode::cast::<ast::Expr>)
    else {
        return Vec::new();
    };
    match unwrap_parens(expr) {
        ast::Expr::Array(array) => array.items().filter_map(item_literal).collect(),
        other => literal(&other).into_iter().collect(),
    }
}

/// `expr` with a grouping paren peeled off, so `(1)` reads as `1`.
fn unwrap_parens(expr: ast::Expr<'_>) -> ast::Expr<'_> {
    match expr {
        ast::Expr::Parenthesized(inner) => unwrap_parens(inner.expr()),
        other => other,
    }
}

/// One array item as the literal it spells, or `None` for a spread and for a
/// value a config cannot write.
fn item_literal(item: ast::ArrayItem<'_>) -> Option<FieldLiteral> {
    match item {
        ast::ArrayItem::Pos(expr) => literal(&unwrap_parens(expr)),
        ast::ArrayItem::Spread(_) => None,
    }
}

/// One expression as the literal it spells, or `None` for anything else.
fn literal(expr: &ast::Expr<'_>) -> Option<FieldLiteral> {
    match expr {
        ast::Expr::Str(text) => Some(FieldLiteral::Str(text.get().to_string())),
        ast::Expr::Int(num) => Some(FieldLiteral::Int(num.get())),
        ast::Expr::Float(num) => Some(FieldLiteral::Float(num.get())),
        ast::Expr::Bool(flag) => Some(FieldLiteral::Bool(flag.get())),
        _ => None,
    }
}

/// One literal as the Typst source it spells: a string quoted, a number and a
/// bool bare, a list and a record through
/// [`hval_to_typ`](crate::emit::format::hval_to_typ). A field's own type may
/// spell a string differently, as a `date` does.
/// [`crate::model::field_descriptor::literal_of`] reads the type first and
/// falls back to this.
pub(super) fn literal_source(literal: &FieldLiteral) -> String {
    match literal {
        FieldLiteral::Str(text) => format!("{text:?}"),
        FieldLiteral::Int(num) => num.to_string(),
        FieldLiteral::Float(num) => format_num(*num),
        FieldLiteral::Bool(flag) => flag.to_string(),
        FieldLiteral::List(_) | FieldLiteral::Record(_) => {
            crate::emit::format::hval_to_typ(&literal.to_hval())
        }
    }
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
