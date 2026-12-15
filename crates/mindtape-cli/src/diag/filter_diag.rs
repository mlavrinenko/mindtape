//! A failed filter expression as a [`Diag`]: the parse and evaluation errors,
//! the unknown field and dictionary-property refusals, and the hint each
//! carries. Split out of `from_lib.rs` for the file-size gate.

use mindtape::{FilterError, Unknown};

use super::{Diag, Hint, Kind};

/// A filter that failed to parse or evaluate. `expr` is the user's filter,
/// quoted in the message. Pass it whenever the call site has it.
pub(crate) fn filter(err: FilterError, expr: Option<&str>) -> Diag {
    let of_filter = |diag: Diag| match expr {
        Some(expr) => diag.value(expr),
        None => diag,
    };
    match err {
        FilterError::Parse(reason) => of_filter(Diag::usage("can't parse filter")).reason(reason),
        FilterError::Unsupported(reason) => {
            of_filter(Diag::usage("unsupported in filter")).reason(reason)
        }
        FilterError::Invalid(reason) => of_filter(Diag::usage("invalid filter")).reason(reason),
        FilterError::Expr(err) => expr_filter(&err, expr),
        FilterError::Call { problem, example } => of_filter(Diag::usage("invalid filter"))
            .reason(problem)
            .hint(Hint::example(example)),
        FilterError::UnknownFunction { name, nearest } => {
            let diag = in_filter(Diag::usage("unknown function").value(name), expr);
            match nearest {
                Some(nearest) => diag.hint(Hint::did_you_mean(format!("{nearest}()"))),
                None => diag,
            }
        }
        FilterError::UnknownField(name) => unknown_field(&name, expr),
        FilterError::UnknownProperty {
            name,
            dictionary,
            property,
            known,
        } => unknown_property(&name, &dictionary, &property, &known, expr),
        FilterError::NoDictionary { name, root } => no_dictionary(&name, &root, expr),
        FilterError::UndeclaredXField { name, root } => Diag::usage("undeclared x-field")
            .value(name)
            .reason(format!("declare it in [tasks.fields.{root}]")),
        FilterError::UnknownPath {
            name,
            root,
            declared,
        } => Diag::verbatim(Kind::Usage, format!("`{name}` is not a field of `{root}`")).hint(
            Hint::library(&mindtape::filter::declared_type_hint(&root, &declared)),
        ),
        FilterError::UnknownStatus { value, unknown } => in_filter(
            Diag::usage("unknown status")
                .value(value)
                .unknown(Some(&unknown)),
            expr,
        ),
        FilterError::UnknownView(name) => in_filter(Diag::usage("unknown view").value(name), expr),
        FilterError::UnknownDict { name, unknown } => in_filter(
            Diag::usage("unknown dict")
                .value(name)
                .unknown(Some(&unknown)),
            expr,
        ),
        FilterError::UnknownPathSet { name, unknown } => in_filter(
            Diag::usage("unknown path set")
                .value(format!("@{name}"))
                .reason(format!("declare it as [dicts.{name}]"))
                .unknown(Some(&unknown)),
            expr,
        ),
        FilterError::Git { call, reason } => {
            Diag::failed("can't read git").reason(format!("{call}(): {reason}"))
        }
    }
}

/// A Typst query failure: its own message, the author's line and column, and
/// the hint typed there. The expression itself stays out of the message. A
/// typo reads as one `error:` line followed by its place:
///
/// ```text
/// error: unknown variable: stauts
///   --> your filter, line 1, column 1
/// hint: did you mean status?
/// ```
fn expr_filter(err: &mindtape::ExprError, _expr: Option<&str>) -> Diag {
    let diag = Diag::verbatim(Kind::Usage, err.message.clone()).arrow(format!(
        "your filter, line {}, column {}",
        err.line, err.column
    ));
    match &err.hint {
        Some(hint) => diag.hint(Hint::library(hint)),
        None => diag,
    }
}

/// `diag` carrying the filter it ran against, when the call site has it.
fn in_filter(diag: Diag, expr: Option<&str>) -> Diag {
    match expr {
        Some(expr) => diag.context("in filter", expr),
        None => diag,
    }
}

/// Word an unknown field as a usage error. The removed `role` and the core
/// fields that left for a declared one point at their replacements, and a bare
/// word compared with a field gets the quoted form.
fn unknown_field(name: &str, expr: Option<&str>) -> Diag {
    let diag = Diag::usage("unknown field").value(name);
    let diag = if name == "role" {
        diag.hint(Hint::new(mindtape::filter::ROLE_HINT))
    } else if let Some(hint) = mindtape::filter::removed_field_hint(name) {
        diag.hint(Hint::library(hint))
    } else {
        quote_hint(diag, expr, name)
    };
    in_filter(diag, expr)
}

/// A dotted name the dictionary a field references does not carry.
fn unknown_property(
    name: &str,
    dictionary: &str,
    property: &str,
    known: &[String],
    expr: Option<&str>,
) -> Diag {
    let unknown = Unknown::among(property, known.iter().map(String::as_str));
    in_filter(
        Diag::usage("unknown field")
            .value(name)
            .reason(format!("`{dictionary}` has no such property"))
            .unknown(Some(&unknown)),
        expr,
    )
}

/// A dotted name under a field whose `enum` references no dictionary.
fn no_dictionary(name: &str, root: &str, expr: Option<&str>) -> Diag {
    in_filter(
        Diag::usage("unknown field")
            .value(name)
            .hint(Hint::library(&format!(
                "add `enum = [\"@dicts.<name>\"]` to [tasks.fields.{root}]"
            ))),
        expr,
    )
}

/// `diag` with the filter rebuilt with `name` quoted as text as its hint, when
/// `expr` compares `name` with a field: `status == wip` means `status == "wip"`.
fn quote_hint(diag: Diag, expr: Option<&str>, name: &str) -> Diag {
    let quoted = expr.and_then(|expr| super::quoting::quoted_form(expr, name));
    match quoted {
        Some(quoted) => diag.hint(Hint::as_in("to match text, quote it", quoted)),
        None => diag,
    }
}
