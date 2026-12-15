//! The static leaf scan behind the formula collector: free names, bindings,
//! module reads, refusals, and malformed-source fallbacks.

#![allow(clippy::unwrap_used)]

use typst_syntax::{LinkedNode, SyntaxKind, SyntaxNode};

use super::{LeafScan, formula_leaves, hide_identifiers};
use crate::expr::ExprError;

type FallbackRead<'a> = fn(&mut LeafScan<'a>, &LinkedNode<'_>) -> Result<(), ExprError>;

/// The leaves `read` collects from `node` in a scan of `source`.
fn leaves_after<'a>(node: &SyntaxNode, source: &'a str, read: FallbackRead<'a>) -> Vec<String> {
    let linked = LinkedNode::new(node);
    let mut scan = LeafScan::new(source);
    read(&mut scan, &linked).unwrap();
    scan.leaves
}

/// A synthetic code node holding one identifier leaf, `x`.
fn code_with_x() -> SyntaxNode {
    SyntaxNode::inner(
        SyntaxKind::Code,
        vec![SyntaxNode::leaf(SyntaxKind::Ident, "x")],
    )
}

/// Typst modules read the standard library rather than the record.
#[test]
fn a_module_call_is_not_a_leaf() {
    assert_eq!(
        formula_leaves("calc.round(x) + math.abs(y)").unwrap(),
        ["x", "y"]
    );
    assert_eq!(
        formula_leaves("datetime.today().weekday()").unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(formula_leaves("sys.version").unwrap(), Vec::<String>::new());
    assert_eq!(formula_leaves("config.limit.value").unwrap(), ["config"]);
}

/// The scan skips a module include and still reads the expression after it.
#[test]
fn a_module_include_is_not_a_leaf() {
    assert_eq!(formula_leaves("include \"x\"\nimpact").unwrap(), ["impact"]);
}

/// Named arguments and dictionary keys mark their slots, not reads.
#[test]
fn named_and_keyed_slots_are_not_leaves() {
    assert_eq!(
        formula_leaves("str(impact) + str(confidence, base: 10)").unwrap(),
        ["impact", "confidence"]
    );
    assert_eq!(formula_leaves("(a: impact).a").unwrap(), ["impact"]);
    assert_eq!(formula_leaves("(\"a\": impact).a").unwrap(), ["impact"]);
}

/// Closure parameters and loop patterns bind only inside their body, and a
/// default value reads the enclosing scope.
#[test]
fn locals_bind_inside_their_scope_only() {
    for (source, expected) in [
        ("let f = x => x + y; f(1) + x", &["y", "x"][..]),
        ("let f(x) = x + y; f(a)", &["y", "a"]),
        ("(x, y: base) => x + y + extra", &["base", "extra"]),
        ("{ for x in xs { x + y } }", &["xs", "y"]),
        ("{ let (a: b) = meta; b + a }", &["meta", "a"]),
        ("(..args) => args.len()", &[]),
    ] {
        assert_eq!(formula_leaves(source).unwrap(), expected, "{source}");
    }
}

/// Incomplete syntax still walks the parts the scan can read.
#[test]
fn incomplete_syntax_walks_the_parts_it_can() {
    for (source, expected) in [
        ("x + .", &["x"][..]),
        ("x =>", &[]),
        ("let x; x", &[]),
        ("for", &[]),
        ("(_:", &[]),
    ] {
        assert_eq!(formula_leaves(source).unwrap(), expected, "{source}");
    }
}

/// A formula assignment reports the target it tries to write, or a neutral
/// word for a computed target.
#[test]
fn an_assignment_names_its_target_or_a_value() {
    for (source, target) in [
        ("(a, b) = (impact, ease)", "assigns `a`"),
        ("() = (impact, ease)", "assigns `a value`"),
        ("x.y = 1", "assigns `a value`"),
        ("(impact + ease) = 1", "assigns `a value`"),
    ] {
        let message = formula_leaves(source).unwrap_err().message;
        assert!(message.contains(target), "{source}: {message}");
    }
}

/// A node of another kind falls back to walking its children, and an empty
/// call node leaves the scan untouched.
#[test]
fn a_dispatch_fallback_walks_a_node_it_does_not_cast() {
    for read in [
        LeafScan::field_access,
        LeafScan::closure,
        LeafScan::let_binding,
        LeafScan::for_loop,
        LeafScan::binary,
        LeafScan::rule,
    ] {
        assert_eq!(leaves_after(&code_with_x(), "x", read), ["x"]);
    }
    let empty_call = SyntaxNode::inner(SyntaxKind::FuncCall, Vec::new());
    assert!(leaves_after(&empty_call, "", LeafScan::call).is_empty());
}

/// A non-identifier node in the identifier arm returns early.
#[test]
fn a_non_identifier_node_reads_no_leaf() {
    let int = SyntaxNode::leaf(SyntaxKind::Int, "1");
    assert!(leaves_after(&int, "1", LeafScan::read_ident).is_empty());
}

/// A rule without its argument or transform children leaves the scan empty.
#[test]
fn a_rule_without_children_leaves_the_scan_empty() {
    let set = SyntaxNode::inner(SyntaxKind::SetRule, Vec::new());
    assert!(leaves_after(&set, "", LeafScan::rule).is_empty());
    let show = SyntaxNode::inner(SyntaxKind::ShowRule, Vec::new());
    assert!(leaves_after(&show, "", LeafScan::rule).is_empty());
}

/// Set and show rules skip their target and read their values and transform.
#[test]
fn set_and_show_rules_do_not_read_their_target() {
    assert_eq!(
        formula_leaves("{ set text(size: impact); ease }").unwrap(),
        ["impact", "ease"]
    );
    assert_eq!(
        formula_leaves("{ set text(impact) if flag; ease }").unwrap(),
        ["impact", "flag", "ease"]
    );
    assert_eq!(
        formula_leaves("{ show heading: it => it; impact }").unwrap(),
        ["impact"]
    );
    assert_eq!(
        formula_leaves("{ show heading: set text(size: impact); ease }").unwrap(),
        ["impact", "ease"]
    );
    assert_eq!(
        formula_leaves("show heading.where(level: 1): it => impact").unwrap(),
        ["impact"]
    );
}

/// A hide scan reads free names, including a bare callee a column shadows, and
/// skips fields, methods, named keys and local bindings.
#[test]
fn hide_reads_free_names_and_skips_fields_keys_and_locals() {
    for (source, expected) in [
        ("\"x\".len() > 0", &[][..]),
        ("len(\"x\")", &["len"][..]),
        ("abc.contains(x)", &["abc", "x"][..]),
        ("calc.abs(x)", &["calc", "x"][..]),
        ("str(width: inner)", &["inner", "str"][..]),
        ("(key: value).key", &["value"][..]),
        (
            "{ let f = len => len + other; f(len) }",
            &["len", "other"][..],
        ),
        ("{ let at = 1; at + other }", &["other"][..]),
        ("{ for len in xs { len } }", &["xs"][..]),
        ("{ set text(size: other); len }", &["len", "other"][..]),
        ("{ show heading: it => it; other }", &["other"][..]),
        ("round(x) + len + len", &["len", "round", "x"][..]),
    ] {
        let got: Vec<String> = hide_identifiers(source).unwrap().into_iter().collect();
        let expected: Vec<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(got, expected, "{source}");
    }
}

/// The scan refuses a hide assignment with its target and place.
#[test]
fn a_hide_assignment_is_refused_with_its_place() {
    let err = hide_identifiers("len += 1").unwrap_err();
    assert!(
        err.message
            .contains("assigns `len`, and hide is an expression, not a statement"),
        "{}",
        err.message
    );
    assert_eq!((err.line, err.column), (1, 1));
}
