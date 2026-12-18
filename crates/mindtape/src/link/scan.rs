//! Locate quoted task targets in `link("…")` and inside a task's `links:`
//! value.
//!
//! The cleanup path (`mt rm`) rewrites a retired task's inbound references into
//! SWHID tombstones. It locates them here on the parse plane, without eval or a
//! `World`. The scan splices the exact quoted string literal and leaves notes,
//! sibling edges and prose byte-for-byte intact.
//!
//! [`crate::link::parse_links`] projects the evaluated `links:` value into the
//! model. This scan reads source text and reports ranges, because a rewriter
//! needs spans rather than values. It covers edge calls inside
//! `task.with(links: …)` whose targets are plain stem strings authored without
//! `link(...)`.
//!
//! The scan walks the syntax tree, so it doesn't need a fixed list of helper
//! names. A call inside the `links:` value skips its leading kind argument when
//! its callee ends in `.edge`. Every other call there offers its positional
//! string literals as targets, which covers legacy named helpers and
//! project-defined wrappers. Calls outside `links:` never count as edges and
//! stay untouched.
//!
//! When the caller supplies the task's evaluated [`Link`]s, the scan uses them
//! as the authority. Only literals that account for an evaluated edge become
//! rewritable spans. The scan reports ambiguous calls and duplicate literals
//! separately, and reports evaluated edges with no literal source (computed
//! targets, variables) as unresolved. A caller refuses those instead of leaving
//! a dangling edge behind.

use std::collections::HashSet;
use std::ops::Range;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{LinkedNode, Source, SyntaxKind, SyntaxNode};

use super::Link;
use crate::model::{is_history_pointer, normalize_link};

/// A located link target, holding the raw string as authored (such as
/// `"other.typ"`, unquoted and unescaped) and the byte range of its quoted
/// string literal (quotes included), ready to feed to `typst_edit::Edit::new`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSpan {
    /// Raw target string, unquoted and unescaped, as authored.
    pub raw: String,
    /// Byte range of the `"…"` literal in the source, quotes included.
    pub range: Range<usize>,
}

/// What [`link_target_scan`] found, split by how safely each span ties to an
/// evaluated edge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetScan {
    /// Literal target spans that a rewriter can replace.
    pub spans: Vec<TargetSpan>,
    /// Literals that may be targets but cannot tie safely to an evaluated edge
    /// because of an ambiguous call shape or an extra literal. A rewriter
    /// refuses rather than guess.
    pub ambiguous: Vec<TargetSpan>,
    /// Evaluated edge targets with no unambiguous literal span in the source,
    /// such as a computed expression or a variable. A caller rewriting one of
    /// these refuses.
    pub unresolved: Vec<String>,
}

/// One edge call located inside `task.with(links: …)`, with enough shape
/// information for a caller to decide how to rewrite it safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeScan {
    /// Callee name as written (`edge`, `depends-on`, a project helper, …).
    pub name: String,
    /// Byte range of the whole call in the source, note block included.
    pub range: Range<usize>,
    /// The call's positional string-literal targets, with the `edge` kind
    /// argument excluded.
    pub targets: Vec<TargetSpan>,
    /// Every string-literal argument other than an `edge` kind, positional and
    /// named. Safety checks use these to refuse dropping a history pointer.
    pub string_args: Vec<TargetSpan>,
    /// For generic `edge("kind", …)`, the literal kind string when the first
    /// positional is a string literal. `None` for a computed kind or a
    /// non-generic helper.
    pub generic_kind: Option<String>,
    /// The call's argument shape makes target or kind identification ambiguous,
    /// such as named, spread or computed arguments, or a computed `edge` kind.
    pub ambiguous: bool,
}

/// A located edge helper call, holding the helper name, the whole call's byte
/// range (a trailing note content block included), and its string-literal
/// targets. Enough to strip an inbound edge wholesale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeCall {
    /// The helper name (`edge`, `depends-on`, a project helper, …).
    pub name: String,
    /// Byte range of the whole call in the source, note block included.
    pub range: Range<usize>,
    /// The call's string-literal targets (the `edge` kind argument excluded).
    pub targets: Vec<TargetSpan>,
}

/// One parse of a task source: literal targets in `link("…")` calls anywhere,
/// and edge calls in the first `task.with(links: …)` value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceScan {
    /// Literal targets in `link("…")` calls anywhere in the document.
    pub link_targets: Vec<TargetSpan>,
    /// Edge calls in the first `task.with(links: …)` value, in document order.
    pub edges: Vec<EdgeScan>,
    /// Whether the first `task.with(…)` carried a `links:` argument.
    has_links: bool,
}

impl SourceScan {
    /// Resolve rewritable spans, using `edges` as authority when given.
    #[must_use]
    pub fn targets(&self, edges: Option<&[Link]>) -> TargetScan {
        let mut scan = TargetScan {
            spans: self.link_targets.clone(),
            ..TargetScan::default()
        };
        match edges {
            Some(edges) => extend_authoritative(&mut scan, self, edges),
            None => extend_candidates(&mut scan, &self.edges),
        }
        scan
    }
}

/// Every string-literal task target in `source`, across `link("…")` calls
/// anywhere and edge calls inside `task.with(links: …)`. Non-literal arguments
/// (a computed value, a note content block) never appear. The scan returns only
/// quoted literals, because only they have a range to splice.
///
/// This source-only scan serves callers without evaluated edges. Prefer
/// [`link_target_scan`] with the task's evaluated edges so a shape mismatch
/// cannot mistake a literal for a target.
#[must_use]
pub fn link_target_spans(source: &str) -> Vec<TargetSpan> {
    link_target_scan(source, None).spans
}

/// Scan task targets using `edges` (the task's evaluated `links:` value) as
/// authority when given.
///
/// Without `edges`, every positional string literal in an edge call inside
/// `links:` is a candidate target, and ambiguous calls report their string
/// arguments in [`TargetScan::ambiguous`]. With `edges`, only literals that
/// account for an evaluated edge become accepted spans. The scan reports
/// ambiguous calls and extra literals separately, and puts evaluated edges with
/// no literal span in [`TargetScan::unresolved`].
#[must_use]
pub fn link_target_scan(source: &str, edges: Option<&[Link]>) -> TargetScan {
    scan_source(source).targets(edges)
}

/// Parse `source` once and collect both legacy `link("…")` targets and scoped
/// edge calls.
#[must_use]
pub fn scan_source(source: &str) -> SourceScan {
    let parsed = Source::detached(source);
    let root = LinkedNode::new(parsed.root());
    let mut scan = SourceScan::default();
    let mut claimed_task_with = false;
    visit(&root, source, &mut scan, &mut claimed_task_with);
    scan.edges.sort_by_key(|call| call.range.start);
    scan
}

/// Walk the whole syntax tree to find legacy `link("…")` calls and, once, the
/// first `task.with(…)` call's `links:` value.
fn visit(node: &LinkedNode<'_>, source: &str, scan: &mut SourceScan, claimed_task_with: &mut bool) {
    if let Some(call) = node.get().cast::<ast::FuncCall>() {
        match call.callee() {
            ast::Expr::Ident(ident) if ident.as_str() == "link" => {
                if let Some(span) = first_string_arg(node, call) {
                    scan.link_targets.push(span);
                }
            }
            ast::Expr::FieldAccess(access) if !*claimed_task_with && is_task_with(access) => {
                *claimed_task_with = true;
                if let Some(value) = named_arg(node, call, "links") {
                    scan.has_links = true;
                    collect_calls(&value, source, &mut scan.edges);
                }
            }
            _ => {}
        }
    }
    for child in node.children() {
        visit(&child, source, scan, claimed_task_with);
    }
}

/// Whether `access` is the callee `task.with`.
fn is_task_with(access: ast::FieldAccess<'_>) -> bool {
    matches!(access.target(), ast::Expr::Ident(target) if target.as_str() == "task")
        && access.field().as_str() == "with"
}

/// The argument list of `call`, as a linked node.
fn args_node<'a>(call: &LinkedNode<'a>, ast: ast::FuncCall<'a>) -> Option<LinkedNode<'a>> {
    find_child(call, ast.args().to_untyped())
}

/// The value node of the named argument `key` in `call`.
fn named_arg<'a>(
    call: &LinkedNode<'a>,
    ast: ast::FuncCall<'a>,
    key: &str,
) -> Option<LinkedNode<'a>> {
    args_node(call, ast)?.children().find_map(|arg| {
        let named = arg.get().cast::<ast::Named>()?;
        if named.name().as_str() != key {
            return None;
        }
        find_child(&arg, named.expr().to_untyped())
    })
}

/// The first string-literal argument of `call`, named or positional, matching
/// what `typst_edit::find_link_targets` reads.
fn first_string_arg(call: &LinkedNode<'_>, ast: ast::FuncCall<'_>) -> Option<TargetSpan> {
    args_node(call, ast)?.children().find_map(|arg| {
        if let Some(named) = arg.get().cast::<ast::Named>() {
            return find_child(&arg, named.expr().to_untyped())
                .and_then(|value| string_span(&value));
        }
        string_span(&arg)
    })
}

/// Source-only scan: every positional target is a candidate, and ambiguous
/// calls also expose their other string literals for safety checks.
fn extend_candidates(scan: &mut TargetScan, calls: &[EdgeScan]) {
    for call in calls {
        scan.spans.extend(call.targets.iter().cloned());
        if call.ambiguous {
            scan.ambiguous.extend(call.string_args.iter().cloned());
        }
    }
}

/// Match source literals against evaluated edges: each evaluated edge licenses
/// one literal with the same normalized target.
fn extend_authoritative(scan: &mut TargetScan, source: &SourceScan, edges: &[Link]) {
    let mut remaining: Vec<String> = edges.iter().map(|link| link.task.clone()).collect();
    let known: HashSet<String> = edges
        .iter()
        .map(|link| normalize_link(&link.task))
        .collect();
    for call in &source.edges {
        let spans = if call.ambiguous {
            &call.string_args
        } else {
            &call.targets
        };
        for span in spans {
            if is_history_pointer(&span.raw) {
                continue;
            }
            let key = normalize_link(&span.raw);
            if take_target(&mut remaining, &key) {
                if call.ambiguous {
                    scan.ambiguous.push(span.clone());
                } else {
                    scan.spans.push(span.clone());
                }
            } else if !call.ambiguous && known.contains(&key) {
                // More literals name this target than the evaluated edges
                // license, so a duplicate note string or a dead branch cannot
                // be told apart.
                scan.ambiguous.push(span.clone());
            }
        }
    }
    // Without a `links:` argument an evaluated edge can only be matched from a
    // legacy body `link("…")`, which stays rewritable either way. When
    // `links:` exists, every evaluated edge must come from its scan; a leftover
    // is computed and must stay unresolved, not be masked by a body link.
    if !source.has_links {
        for span in &source.link_targets {
            if !is_history_pointer(&span.raw) {
                take_target(&mut remaining, &normalize_link(&span.raw));
            }
        }
    }
    scan.unresolved.extend(remaining);
}

/// Remove one evaluated target whose normalized form is `key`.
fn take_target(remaining: &mut Vec<String>, key: &str) -> bool {
    let Some(at) = remaining.iter().position(|raw| normalize_link(raw) == key) else {
        return false;
    };
    remaining.remove(at);
    true
}

/// Every edge call in `source`'s `task.with(links: …)` value, in document
/// order. Whole calls, not just target spans, so one edit can strip an inbound
/// edge.
#[must_use]
pub fn link_edges(source: &str) -> Vec<EdgeCall> {
    scan_edges(source)
        .into_iter()
        .map(|call| EdgeCall {
            name: call.name,
            range: call.range,
            targets: call.targets,
        })
        .collect()
}

/// Every edge call inside `source`'s `task.with(links: …)` value, in document
/// order, with its shape information.
#[must_use]
pub fn scan_edges(source: &str) -> Vec<EdgeScan> {
    scan_source(source).edges
}

/// Walk a links expression, finding calls that compose it without descending
/// into any call's arguments.
fn collect_calls(node: &LinkedNode<'_>, source: &str, out: &mut Vec<EdgeScan>) {
    let Some(expr) = node.get().cast::<ast::Expr>() else {
        return;
    };
    match expr {
        ast::Expr::FuncCall(call) => {
            if let Some(scanned) = scan_call(node, call, source) {
                out.push(scanned);
            }
        }
        ast::Expr::Binary(binary) => {
            collect_child(node, binary.lhs(), source, out);
            collect_child(node, binary.rhs(), source, out);
        }
        ast::Expr::Array(array) => {
            for item in array.items() {
                if let ast::ArrayItem::Pos(inner) = item {
                    collect_child(node, inner, source, out);
                }
            }
        }
        ast::Expr::Parenthesized(paren) => collect_child(node, paren.expr(), source, out),
        ast::Expr::Conditional(cond) => {
            collect_child(node, cond.if_body(), source, out);
            if let Some(else_body) = cond.else_body() {
                collect_child(node, else_body, source, out);
            }
        }
        ast::Expr::CodeBlock(_) => {
            for code in node
                .children()
                .filter(|child| child.kind() == SyntaxKind::Code)
            {
                for inner in code.children() {
                    collect_calls(&inner, source, out);
                }
            }
        }
        ast::Expr::LetBinding(binding) => {
            if let Some(init) = binding.init() {
                collect_child(node, init, source, out);
            }
        }
        _ => {}
    }
}

/// Recurse into the direct linked child that holds `expr`.
fn collect_child(
    node: &LinkedNode<'_>,
    expr: ast::Expr<'_>,
    source: &str,
    out: &mut Vec<EdgeScan>,
) {
    if let Some(child) = find_child(node, expr.to_untyped()) {
        collect_calls(&child, source, out);
    }
}

/// Find the direct child of `node` whose underlying syntax node is `target`.
fn find_child<'a>(node: &LinkedNode<'a>, target: &SyntaxNode) -> Option<LinkedNode<'a>> {
    node.children()
        .find(|child| std::ptr::eq(child.get(), target))
}

/// Read one call's arguments into an [`EdgeScan`]. Generic `edge(...)` skips
/// its first positional kind argument, while every other call treats its
/// positional strings as targets.
fn scan_call(node: &LinkedNode<'_>, ast: ast::FuncCall<'_>, source: &str) -> Option<EdgeScan> {
    let name = match ast.callee() {
        ast::Expr::Ident(ident) => ident.as_str().to_owned(),
        callee => {
            let child = find_child(node, callee.to_untyped())?;
            source.get(child.range())?.to_owned()
        }
    };
    if name == "link" {
        return None;
    }
    let generic = name.rsplit('.').next() == Some("edge");
    let mut targets = Vec::new();
    let mut string_args = Vec::new();
    let mut generic_kind = None;
    let mut ambiguous = false;
    let mut positionals = 0_usize;
    let args = args_node(node, ast);
    for arg in args.into_iter().flat_map(|args| args.children()) {
        match arg.kind() {
            SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::Comma => {}
            SyntaxKind::Named => {
                ambiguous = true;
                if let Some(named) = arg.get().cast::<ast::Named>()
                    && let Some(value) = find_child(&arg, named.expr().to_untyped())
                    && let Some(span) = string_span(&value)
                {
                    string_args.push(span);
                }
            }
            SyntaxKind::Spread => ambiguous = true,
            _ => {
                if arg.get().cast::<ast::Expr>().is_none() {
                    continue;
                }
                let span = string_span(&arg);
                if generic && positionals == 0 {
                    match span {
                        Some(span) => generic_kind = Some(span.raw),
                        None => ambiguous = true,
                    }
                } else if let Some(span) = span {
                    targets.push(span.clone());
                    string_args.push(span);
                } else if arg.kind() != SyntaxKind::ContentBlock {
                    ambiguous = true;
                }
                positionals += 1;
            }
        }
    }
    if generic && positionals == 0 {
        ambiguous = true;
    }
    Some(EdgeScan {
        name,
        range: node.range(),
        targets,
        string_args,
        generic_kind,
        ambiguous,
    })
}

/// A string-literal expression as a target span, or `None` for any other
/// expression (including a content note).
fn string_span(node: &LinkedNode<'_>) -> Option<TargetSpan> {
    let literal = node.get().cast::<ast::Str>()?;
    Some(TargetSpan {
        raw: literal.get().as_str().to_owned(),
        range: node.range(),
    })
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
