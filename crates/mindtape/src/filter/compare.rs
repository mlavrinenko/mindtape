//! The comparison arm of the filter walk, split out of `filter/mod.rs`
//! (file-size gate). It resolves each side (a field, a `changed()` or `count()`
//! count, a `date()` date, a literal or `now()`) and orders the two under the
//! missing-field rule. A field's declared atom reaches the comparison, so a
//! `date` and a `date-time` order as instants rather than as text.

use std::borrow::Cow;

use evalexpr::{DefaultNumericTypes, Node, Operator};

use crate::config::{Atom, Legend};
use crate::filter::expr::{
    call_args, compare_ordering, extract_identifier, extract_literal, identifier_of,
    is_instant_ago, resolve_now_or_literal, restore_name, unwrap_root,
};
use crate::filter::predicates::changed_count;
use crate::filter::{Ctx, FilterError, eval_bool, field_value};
use crate::model::fields::{self, FieldValue};
use crate::num_text::format_num;

/// A comparison. The left side is a field or a `changed()`/`count()` count, and
/// the right side a literal, `now()`, another field, or a count.
pub(crate) fn comparison(node: &Node<DefaultNumericTypes>, ctx: &Ctx) -> Result<bool, FilterError> {
    let [lhs, rhs] = node.children() else {
        return Err(FilterError::Invalid("the filter is incomplete".to_owned()));
    };
    let op = node.operator();
    crate::filter::predicates::refuse_derived_collection(lhs, ctx.config)?;
    crate::filter::predicates::refuse_derived_collection(rhs, ctx.config)?;
    if let Some(right) = operand(rhs, ctx)? {
        return Ok(compare_values(op, &left_operand(lhs, ctx)?, &right, None));
    }
    let literal = resolve_now_or_literal(rhs).map_err(FilterError::Invalid)?;
    check_status(lhs, &literal, &ctx.config.tasks.status)?;
    let atom = field_atom(lhs, ctx.config).filter(|_| !is_instant_ago(rhs, &literal));
    Ok(compare(op, &left_operand(lhs, ctx)?, &literal, atom))
}

/// The atom the left side of a comparison carries, which decides how a literal
/// reads. A `date` field truncates a `date-time` literal, and a `date-time`
/// field reads a `date` literal as its start of day.
fn field_atom(node: &Node<DefaultNumericTypes>, config: &crate::config::Config) -> Option<Atom> {
    comparison_field(node).and_then(|name| fields::atom_of(config, &name))
}

/// Refuse `literal` when `lhs` reads the status and the legend does not
/// declare it: such a comparison never matches, so a typo would pass for an
/// empty answer. An empty legend accepts any status.
fn check_status(
    lhs: &Node<DefaultNumericTypes>,
    literal: &str,
    legend: &Legend,
) -> Result<(), FilterError> {
    let reads_status =
        comparison_field(lhs).is_some_and(|name| name == "status" || name == "status.name");
    let declared = |value: &str| legend.entries.iter().any(|entry| entry.value == value);
    if !reads_status || legend.entries.is_empty() || declared(literal) {
        return Ok(());
    }
    let known: Vec<&str> = legend
        .entries
        .iter()
        .map(|entry| entry.value.as_str())
        .collect();
    Err(FilterError::UnknownStatus {
        value: literal.to_owned(),
        unknown: crate::suggest::Unknown::among(literal, known),
    })
}

/// The field a comparison side reads: a bare identifier, or the literal field
/// name of an `old("field")` call.
fn comparison_field(node: &Node<DefaultNumericTypes>) -> Option<Cow<'_, str>> {
    let node = unwrap_root(node);
    if let Operator::FunctionIdentifier { identifier } = node.operator()
        && identifier == "old"
        && let [arg] = call_args(node.children())[..]
        && let Ok(field) = extract_literal(arg)
    {
        return Some(Cow::Owned(field));
    }
    identifier_of(node)
}

/// [`check_status`] over every comparison under `node`.
pub(crate) fn check_statuses(
    node: &Node<DefaultNumericTypes>,
    legend: &Legend,
) -> Result<(), FilterError> {
    if let ([lhs, rhs], true) = (
        node.children(),
        matches!(
            node.operator(),
            Operator::Eq
                | Operator::Neq
                | Operator::Lt
                | Operator::Gt
                | Operator::Leq
                | Operator::Geq
        ),
    ) && let Ok(literal) = extract_literal(rhs)
    {
        check_status(lhs, &literal, legend)?;
    }
    node.children()
        .iter()
        .try_for_each(|child| check_statuses(child, legend))
}

/// A comparison side that resolves on the task rather than appearing in the
/// source: a field, a `changed()` count, a `count()` count, or a `date()`
/// date. `None` for a literal or `now()`.
fn operand(node: &Node<DefaultNumericTypes>, ctx: &Ctx) -> Result<Option<FieldValue>, FilterError> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::VariableIdentifierRead { identifier } => {
            let name = restore_name(identifier);
            if let Some(field) = crate::model::collection::collection(&name)
                && let Some(refusal) = field.text_refusal()
            {
                return Err(FilterError::call(
                    format!("a comparison reads a scalar, and {refusal}"),
                    "links.any(l => l.kind == \"depends-on\")",
                ));
            }
            field_value(ctx.task, &name, ctx.config).map(Some)
        }
        Operator::FunctionIdentifier { identifier } if identifier == "old" => {
            crate::filter::strings::old_value(node.children(), ctx.old, ctx.config).map(Some)
        }
        Operator::FunctionIdentifier { identifier } if identifier == "date" => {
            date_value(node.children(), ctx).map(Some)
        }
        Operator::FunctionIdentifier { identifier } if identifier == "changed" => {
            changed_count(node.children(), ctx.config, ctx.dry)
                .map(|count| Some(FieldValue::Num(count)))
        }
        Operator::FunctionIdentifier { identifier } if identifier == "count" && ctx.legacy => {
            count(node.children(), ctx).map(|total| Some(FieldValue::Num(total)))
        }
        Operator::FunctionIdentifier { identifier } if identifier == "len" && ctx.legacy => {
            counted(crate::filter::legacy::len_value(node.children(), ctx))
        }
        Operator::FunctionIdentifier { identifier } if identifier == "count_paths" => counted(
            crate::filter::predicates::count_paths_value(node.children(), ctx),
        ),
        _ => Ok(None),
    }
}

/// A count call's result as the value a comparison reads.
fn counted(count: Result<f64, FilterError>) -> Result<Option<FieldValue>, FilterError> {
    count.map(|total| Some(FieldValue::Num(total)))
}

/// `date(<value>)`: the date part of a field or literal, `YYYY-MM-DD`. A
/// timestamp (`YYYY-MM-DDTHH:MM:SS`) truncates to its date.
/// `date(modified) == status.date` then matches a task whose file changed on
/// the day the status records. A missing field stays missing, and the
/// missing-field rule applies to it as it does to the field itself.
fn date_value(
    children: &[Node<DefaultNumericTypes>],
    ctx: &Ctx,
) -> Result<FieldValue, FilterError> {
    let [arg] = call_args(children)[..] else {
        return Err(FilterError::call(
            "date() takes one field or date",
            "date(modified) == status.date",
        ));
    };
    let value = match operand(arg, ctx)? {
        Some(value) => value,
        None => FieldValue::Str(
            extract_literal(arg).map_err(|err| FilterError::Invalid(format!("date(): {err}")))?,
        ),
    };
    match value {
        FieldValue::Missing => Ok(FieldValue::Missing),
        FieldValue::Str(text) => crate::date::date_part(&text)
            .map(FieldValue::Str)
            .ok_or_else(|| {
                FilterError::call(
                    format!("date() reads a date or a timestamp, not '{text}'"),
                    "date(modified) == status.date",
                )
            }),
        _ => Err(FilterError::call(
            "date() reads a date or a timestamp",
            "date(modified) == status.date",
        )),
    }
}

/// `count(<expr>)`: how many loaded tasks satisfy `<expr>`, each read as the
/// task in context. Reached only by a task-scope commit rule's legacy state
/// wrapper. An ordinary filter rejects the retired word before the walk.
fn count(children: &[Node<DefaultNumericTypes>], ctx: &Ctx) -> Result<f64, FilterError> {
    let [arg] = call_args(children)[..] else {
        return Err(FilterError::call(
            "count() takes one condition",
            "count(status == \"wip\") <= 1",
        ));
    };
    let total = ctx
        .readiness
        .set()
        .count(arg, ctx.task, |task| eval_bool(arg, &ctx.over(task)))?;
    // A task count is far below 2^52, so the conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    let total = total as f64;
    Ok(total)
}

/// The left side of a comparison, which must be a field or a count. It is also
/// what a task-scope commit rule's `staged(<field>)` resolves to
/// ([`crate::commit::task_expr`]).
pub(crate) fn left_operand(
    node: &Node<DefaultNumericTypes>,
    ctx: &Ctx,
) -> Result<FieldValue, FilterError> {
    match operand(node, ctx)? {
        Some(value) => Ok(value),
        None => Err(FilterError::Invalid(
            extract_identifier(node).err().unwrap_or_default(),
        )),
    }
}

/// Compare one resolved field value against a literal.
///
/// Missing-field rule: a field the task does not carry is unequal to every
/// literal and orders against none. `!=` holds, and `==` / `<` / `>` / `<=` /
/// `>=` are all false. So `kind != "umbrella"` matches a task with no `kind` at
/// all, and the pair `kind == "umbrella"` / `kind != "umbrella"` partitions the
/// whole set with no third case. A `[[tasks.rules]]` assertion that counts each
/// half of such a pair with `count(...)` rests on that. Each count covers every
/// task by construction, including the ones leaving the field unset. Pinned by
/// `missing_field_is_unequal_to_every_literal` in `tests.rs`, so do not relax it
/// without revisiting that rule.
///
/// A list follows the same rule: `x-machine == "alpha"` selects the tasks
/// whose value is exactly `"alpha"`, and `has(x-machine, "alpha")` every task
/// whose list holds it ([`crate::filter::predicates::has_call`]).
///
/// `atom` is the format the field declares, which decides how the literal
/// reads: see [`align_literal`]. `None` compares the two as text.
pub(crate) fn compare(
    op: &Operator<DefaultNumericTypes>,
    value: &FieldValue,
    literal: &str,
    atom: Option<Atom>,
) -> bool {
    let aligned = align_literal(literal, atom);
    let literal = aligned.as_deref().unwrap_or(literal);
    match value {
        FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_) => {
            matches!(op, Operator::Neq)
        }
        FieldValue::Bool(flag) => {
            compare_ordering(op, parse_bool(literal).map(|rhs| flag.cmp(&rhs)))
        }
        FieldValue::Str(text) => compare_ordering(op, Some(text.as_str().cmp(literal))),
        FieldValue::Num(num) => match literal.parse::<f64>() {
            Ok(rhs) => compare_ordering(op, num.partial_cmp(&rhs)),
            Err(_) => compare_ordering(op, Some(format_num(*num).as_str().cmp(literal))),
        },
    }
}

/// `text` as a boolean, or `None` when it spells neither `true` nor `false`.
/// A boolean value compares with those two words only: any other literal is
/// incomparable to it, so `!=` holds and the rest read false.
fn parse_bool(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Compare two resolved values. A missing or list side follows the
/// missing-field rule of [`compare`]. Two numbers compare numerically, two
/// booleans false before true, and otherwise the right side's text stands in as
/// the literal. A boolean against a value that is not one follows the same
/// rule whichever side it sits on: only `!=` holds, and text that spells
/// `true` or `false` is the boolean it spells.
pub(crate) fn compare_values(
    op: &Operator<DefaultNumericTypes>,
    left: &FieldValue,
    right: &FieldValue,
    atom: Option<Atom>,
) -> bool {
    match (left, right) {
        (FieldValue::Num(lhs), FieldValue::Num(rhs)) => compare_ordering(op, lhs.partial_cmp(rhs)),
        (FieldValue::Bool(lhs), FieldValue::Bool(rhs)) => compare_ordering(op, Some(lhs.cmp(rhs))),
        (_, FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_))
        | (FieldValue::Missing | FieldValue::List(_) | FieldValue::Record(_), _) => {
            matches!(op, Operator::Neq)
        }
        (_, FieldValue::Str(text)) => compare(op, left, text, atom),
        (FieldValue::Str(text), FieldValue::Bool(flag)) => {
            compare(op, &FieldValue::Bool(*flag), text, atom)
        }
        (_, FieldValue::Num(num)) => compare(op, left, &format_num(*num), atom),
        (_, FieldValue::Bool(_)) => matches!(op, Operator::Neq),
    }
}

/// `literal` as `atom` reads it: a `date` field truncates a `date-time` literal
/// to its date, and a `date-time` field reads a `date` literal as its start of
/// day. `None` when the literal already spells the atom's shape, or the atom is
/// not a date format.
///
/// Both sides then spell one shape, so the text ordering is the instant
/// ordering. The two rules differ on purpose. A `date` field is a day, so
/// `x-due == now()` holds on the due day and `x-due < now()` still means
/// overdue. A `date-time` field is an instant, so `x-reviewed.at >
/// "2026-12-09"` holds at 08:00 that day.
///
/// A clock-unit `ago()` never reaches here: [`is_instant_ago`] drops the atom
/// first, because that span is an instant a `date` field must not truncate.
fn align_literal(literal: &str, atom: Option<Atom>) -> Option<String> {
    match atom {
        Some(Atom::Date) => crate::date::date_part(literal).filter(|date| date != literal),
        Some(Atom::DateTime) => crate::date::date_part(literal)
            .filter(|date| date == literal)
            .map(|date| format!("{date}T00:00:00")),
        _ => None,
    }
}
