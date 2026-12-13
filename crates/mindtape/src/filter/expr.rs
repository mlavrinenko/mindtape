//! Shared `evalexpr` syntax-tree helpers, used purely as a parser by both
//! [`crate::filter`] (task-field comparisons) and [`crate::filter::condition`]
//! (environment-predicate comparisons). `evalexpr` never evaluates these
//! trees itself: both callers walk the parsed [`Node`] by hand.
//!
//! These helpers return error messages as plain `String`s. Each caller wraps
//! them into its own error type (`FilterError`, `ConditionError`) so the two
//! languages keep independent error surfaces while sharing the walk logic.

use std::borrow::Cow;
use std::collections::BTreeSet;

use evalexpr::{DefaultNumericTypes, Node, Operator, Value};

/// The stand-in a kebab-case name's `-` travels through `evalexpr` as.
/// `evalexpr` lexes `-` as minus, so [`crate::filter`] rewrites a `-` inside a
/// name to this private-use character before parsing. Every place that reads a
/// name back out of the tree restores it with [`restore_name`].
pub(crate) const NAME_HYPHEN: char = '\u{E000}';

/// A name as written: [`NAME_HYPHEN`] back to `-`. Borrows `name` when it holds
/// no [`NAME_HYPHEN`], which is every name spelled without a `-`, so a per-task
/// field read doesn't allocate.
#[must_use]
pub(crate) fn restore_name(name: &str) -> Cow<'_, str> {
    if name.contains(NAME_HYPHEN) {
        Cow::Owned(name.replace(NAME_HYPHEN, "-"))
    } else {
        Cow::Borrowed(name)
    }
}

/// The pre-lex pass keeps a kebab-case name one token. A `-` between two name
/// characters, inside a name that began with a letter or `_`, becomes
/// [`NAME_HYPHEN`], which `evalexpr` lexes as a name character. That is Typst's
/// identifier rule. A filter then spells a name the way the task file does.
///
/// A `-` anywhere else stays an operator: a leading one (`> -1`), one after a
/// number (`1e-5`), one beside a space (`a - b`). The pass copies string
/// literals verbatim, escapes included.
#[must_use]
pub(crate) fn join_kebab_names(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    let mut chars = expr.chars().peekable();
    let (mut in_string, mut escaped) = (false, false);
    // Whether the current run of name characters began as a name.
    let mut in_name = false;
    // Whether the previous character belongs to a run of name characters.
    let mut in_run = false;
    while let Some(ch) = chars.next() {
        if in_string {
            in_string = escaped || ch != '"';
            escaped = !escaped && ch == '\\';
            out.push(ch);
            continue;
        }
        let name_char = ch.is_alphanumeric() || ch == '_' || ch == '.';
        let joins = ch == '-'
            && in_name
            && chars
                .peek()
                .is_some_and(|next| next.is_alphanumeric() || *next == '_');
        if joins {
            out.push(NAME_HYPHEN);
            continue;
        }
        if !in_run && name_char {
            in_name = ch.is_alphabetic() || ch == '_';
        }
        in_run = name_char;
        in_name &= name_char;
        in_string = ch == '"';
        out.push(ch);
    }
    out
}

/// Recurse through nested [`Operator::RootNode`] wrappers down to the real
/// node underneath.
pub(crate) fn unwrap_root(node: &Node<DefaultNumericTypes>) -> &Node<DefaultNumericTypes> {
    if let Operator::RootNode = node.operator()
        && let [child] = node.children()
    {
        return unwrap_root(child);
    }
    node
}

/// Read a bare identifier (a field or predicate name in comparison position),
/// or `None` for any other node. Unlike [`extract_identifier`] it never formats
/// an error, so a caller that only asks which field a node reads pays for a
/// match alone.
#[must_use]
pub(crate) fn identifier_of(node: &Node<DefaultNumericTypes>) -> Option<Cow<'_, str>> {
    match unwrap_root(node).operator() {
        Operator::VariableIdentifierRead { identifier } => Some(restore_name(identifier)),
        _ => None,
    }
}

/// Read a bare identifier (a field or predicate name in comparison
/// position).
///
/// # Errors
/// Returns a message if `node` is not a variable-identifier read.
pub(crate) fn extract_identifier(node: &Node<DefaultNumericTypes>) -> Result<String, String> {
    identifier_of(node)
        .map(Cow::into_owned)
        .ok_or_else(|| format!("expected a field, got {}", describe(node)))
}

/// A node as the user wrote it, for an error that reports what it found: a
/// literal with its quotes, a call as `name(...)`, an operator by its symbol.
/// Never a Rust type.
pub(crate) fn describe(node: &Node<DefaultNumericTypes>) -> String {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::Const { value } => match value {
            Value::String(text) => format!("'\"{text}\"'"),
            other => format!("'{other}'"),
        },
        Operator::VariableIdentifierRead { identifier } => {
            format!("'{}'", restore_name(identifier))
        }
        Operator::FunctionIdentifier { identifier } => {
            format!("'{}(...)'", restore_name(identifier))
        }
        other => operator_symbol(other).map_or_else(
            || "an operator the filter language doesn't have".to_owned(),
            |symbol| format!("'{symbol}'"),
        ),
    }
}

// jscpd:ignore-start
// A table of `(variant, spelling)` pairs: any two such tables share a shape
// and nothing else, so there is no logic to extract.
/// The symbol each operator uses.
static SYMBOLS: [(Operator<DefaultNumericTypes>, &str); 27] = [
    (Operator::Add, "+"),
    (Operator::Sub, "-"),
    (Operator::Neg, "-"),
    (Operator::Mul, "*"),
    (Operator::Div, "/"),
    (Operator::Mod, "%"),
    (Operator::Exp, "^"),
    (Operator::Eq, "=="),
    (Operator::Neq, "!="),
    (Operator::Gt, ">"),
    (Operator::Lt, "<"),
    (Operator::Geq, ">="),
    (Operator::Leq, "<="),
    (Operator::And, "&&"),
    (Operator::Or, "||"),
    (Operator::Not, "!"),
    (Operator::Assign, "="),
    (Operator::AddAssign, "+="),
    (Operator::SubAssign, "-="),
    (Operator::MulAssign, "*="),
    (Operator::DivAssign, "/="),
    (Operator::ModAssign, "%="),
    (Operator::ExpAssign, "^="),
    (Operator::AndAssign, "&&="),
    (Operator::OrAssign, "||="),
    (Operator::Tuple, ","),
    (Operator::Chain, ";"),
];
// jscpd:ignore-end

/// The symbol an operator uses, or `None` for a node that is not one (a value,
/// a name, a call, the root) or one this table leaves out.
pub(crate) fn operator_symbol(op: &Operator<DefaultNumericTypes>) -> Option<&'static str> {
    SYMBOLS
        .iter()
        .find_map(|(known, symbol)| (known == op).then_some(*symbol))
}

/// Read a literal value (string / int / float / bool, or a negated
/// numeric literal) as its string form.
///
/// # Errors
/// Returns a message if `node` is not a literal (or a negation of one).
pub(crate) fn extract_literal(node: &Node<DefaultNumericTypes>) -> Result<String, String> {
    let node = unwrap_root(node);
    match node.operator() {
        Operator::Const { value } => literal_to_string(value),
        Operator::Neg => match node.children() {
            [child] => Ok(format!("-{}", extract_literal(child)?)),
            _ => Err("'-' has nothing to negate".to_owned()),
        },
        _ => Err(format!("expected a literal, got {}", describe(node))),
    }
}

fn literal_to_string(value: &Value<DefaultNumericTypes>) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Int(num) => Ok(num.to_string()),
        Value::Float(num) => Ok(num.to_string()),
        Value::Boolean(flag) => Ok(if *flag { "true" } else { "false" }.to_owned()),
        _ => Err("only a string, a number, true or false can stand here".to_owned()),
    }
}

/// All arguments of a call, left to right. `evalexpr` wraps a call's argument
/// list in one child: zero args unwrap to an empty `RootNode`, one arg is the
/// bare node, two or more is a `Tuple`.
pub(crate) fn call_args(children: &[Node<DefaultNumericTypes>]) -> Vec<&Node<DefaultNumericTypes>> {
    let [wrapper] = children else {
        return Vec::new();
    };
    match unwrap_root(wrapper).operator() {
        Operator::RootNode => Vec::new(),
        Operator::Tuple => unwrap_root(wrapper).children().iter().collect(),
        _ => vec![wrapper],
    }
}

/// The arguments of a call that takes exactly two, in order. `None` when the
/// call has any other count. The caller then gives its own arity error naming
/// the call.
pub(crate) fn two_args(
    children: &[Node<DefaultNumericTypes>],
) -> Option<[&Node<DefaultNumericTypes>; 2]> {
    match call_args(children).as_slice() {
        [first, second] => Some([*first, *second]),
        _ => None,
    }
}

/// The boolean connectives every expression walker shares (a root wrapper,
/// `&&`, `||` and `!`), evaluating each child through `eval`. The walk
/// evaluates both sides of a binary connective and never short-circuits, so a
/// load-time dry run reaches every call. `None` for any other node, which the
/// caller evaluates itself.
pub(crate) fn connective<E>(
    node: &Node<DefaultNumericTypes>,
    eval: &dyn Fn(&Node<DefaultNumericTypes>) -> Result<bool, E>,
    invalid: fn(String) -> E,
) -> Option<Result<bool, E>> {
    let result = match (node.operator(), node.children()) {
        (Operator::RootNode | Operator::Not, [child]) => {
            let negate = matches!(node.operator(), Operator::Not);
            eval(child).map(|value| value != negate)
        }
        (Operator::And | Operator::Or, [left, right]) => {
            let is_and = matches!(node.operator(), Operator::And);
            eval(left).and_then(|left| {
                let right = eval(right)?;
                Ok(if is_and { left && right } else { left || right })
            })
        }
        (Operator::RootNode | Operator::Not | Operator::And | Operator::Or, _) => {
            Err(invalid("the expression is incomplete".to_owned()))
        }
        _ => return None,
    };
    Some(result)
}

/// Apply a comparison operator to a resolved ordering. `None` (incomparable
/// operands) only satisfies `!=`, matching how a missing field or a
/// type-mismatched comparison behaves elsewhere in both languages.
pub(crate) fn compare_ordering(
    op: &Operator<DefaultNumericTypes>,
    ordering: Option<std::cmp::Ordering>,
) -> bool {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let Some(ordering) = ordering else {
        return matches!(op, Operator::Neq);
    };
    match op {
        Operator::Eq => ordering == Equal,
        Operator::Neq => ordering != Equal,
        Operator::Lt => ordering == Less,
        Operator::Gt => ordering == Greater,
        Operator::Leq => ordering != Greater,
        Operator::Geq => ordering != Less,
        _ => false,
    }
}

/// Resolve a comparison-side node that may be a date call (`now()`, the
/// current local instant, or `ago("1 day")`, the local date or timestamp that
/// span before it) or a literal. The code rejects any other function name
/// at this position. This is the filter language's narrower "field ==
/// `literal-or-date()`" grammar. The condition language resolves its comparison
/// sides differently (either side may be a value-producing call), so it does
/// not use this helper.
///
/// # Errors
/// Returns a message if `node` is neither a date call nor a literal.
pub(crate) fn resolve_now_or_literal(node: &Node<DefaultNumericTypes>) -> Result<String, String> {
    let node = unwrap_root(node);
    if let Operator::FunctionIdentifier { identifier } = node.operator() {
        return match identifier.as_str() {
            "now" => Ok(crate::date::now_iso()),
            "ago" => ago(node.children()),
            other => Err(format!(
                "'{other}(...)' can't be a comparison value; only 'now()' and 'ago()' can"
            )),
        };
    }
    extract_literal(node)
}

/// Whether `node` is an `ago()` call that resolved to `text` for an instant: a
/// span with a clock unit, which `ago()` writes as a timestamp. Such a literal
/// is an instant, so a `date` field must not truncate it to a day:
/// `modified >= ago("3 hours")` is the last three hours, not today.
pub(crate) fn is_instant_ago(node: &Node<DefaultNumericTypes>, text: &str) -> bool {
    let node = unwrap_root(node);
    matches!(
        node.operator(),
        Operator::FunctionIdentifier { identifier } if identifier == "ago"
    ) && crate::date::parse_datetime(text).is_some()
}

/// `ago("1 day")`: the local date or timestamp that span before the current
/// instant.
fn ago(children: &[Node<DefaultNumericTypes>]) -> Result<String, String> {
    let [arg] = call_args(children)[..] else {
        return Err("ago() takes one duration, like \"1 day\" or \"3 hours\"".to_owned());
    };
    let spec = extract_literal(arg)?;
    crate::date::ago_iso(&spec)
}

/// Every tag a filter tree reads through `has_tag("name")` or
/// `has(tags, "name")`, collected into `tags`. A call whose tag argument is
/// not a literal counts for nothing, and so does `has()` on any other field.
pub(crate) fn collect_tag_reads(node: &Node<DefaultNumericTypes>, tags: &mut BTreeSet<String>) {
    let node = unwrap_root(node);
    if let Operator::FunctionIdentifier { identifier } = node.operator() {
        let args = call_args(node.children());
        match (identifier.as_str(), args.as_slice()) {
            ("has_tag", [tag]) => push_tag(tag, tags),
            ("has", [field, tag]) if names_tags(field) => push_tag(tag, tags),
            _ => {}
        }
    }
    for child in node.children() {
        collect_tag_reads(child, tags);
    }
}

/// Whether `field` is the `tags` field `has(field, value)` tests.
fn names_tags(field: &Node<DefaultNumericTypes>) -> bool {
    extract_identifier(field).is_ok_and(|name| name == "tags")
}

fn push_tag(tag: &Node<DefaultNumericTypes>, tags: &mut BTreeSet<String>) {
    if let Ok(tag) = extract_literal(tag) {
        tags.insert(tag);
    }
}

#[cfg(test)]
#[path = "expr_tests.rs"]
mod tests;

/// The one field identifier a call takes, as `len(field)` names its subject.
pub(crate) fn one_field(
    children: &[Node<DefaultNumericTypes>],
    function: &str,
) -> Result<String, String> {
    let args = call_args(children);
    let [field] = args.as_slice() else {
        return Err(format!("{function}() needs one field"));
    };
    extract_identifier(field)
}
