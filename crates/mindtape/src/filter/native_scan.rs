//! A Typst source read without evaluating it: the names, calls, tags and view
//! references a filter shows the rest of the crate.
//!
//! The old `evalexpr` tree answered [`crate::filter::Filter::names`] and its
//! neighbours. A native filter has no such tree. This module parses the
//! author's text with `typst-syntax` and walks the syntax tree, never
//! `evalexpr`. It reports:
//!
//! - every field-ish name, with a record prefix (`task.`, `tasks.`) or a
//!   closure parameter (`t => t.status`) removed: `status.name`,
//!   `x-goals.product.effect`
//! - every call name, including a method call's (`tasks.filter` becomes
//!   `filter`)
//! - `has_tag("x")`, `has(tags, "x")`, `"x" in tags` and
//!   `tags.contains("x")` as tag reads
//! - `in_view("x")` as a view reference (`@x` becomes that call before the
//!   scan)
//! - a string compared with `status` or `status.name`, for the status legend
//!   check
//! - whether the source reads `tasks` or calls `count(...)`, which decides
//!   whether the caller must pass the loaded set
//! - the `changed()`, `touches()` and `count_paths()` calls whose literal
//!   arguments the caller computes ahead of time, and each `x-<ns>` property
//!   or record leaf the source reads, which the caller computes per task
//!
//! # Limits
//!
//! The scan stays static. A name built at runtime, a view passed as a
//! variable, and a call behind a function value go unread here. The compile
//! reports the first and the prelude refuses the rest at runtime.

use std::collections::BTreeSet;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

pub(crate) use super::native_scan_calls::DynCall;
use super::native_scan_calls::{first_string, positional, positional_only, special_call};

/// Everything the rest of the crate reads out of a native source once.
#[derive(Debug, Default, Clone)]
pub(crate) struct Scan {
    /// Field-ish names, as [`crate::filter::Filter::names`] returns them.
    pub(crate) names: BTreeSet<String>,
    /// Call names, as [`crate::filter::Filter::calls`] returns them.
    pub(crate) calls: BTreeSet<String>,
    /// Tags read through `has_tag`, `has(tags, …)`, `in tags` or
    /// `tags.contains`.
    pub(crate) tags: BTreeSet<String>,
    /// Views referenced through `in_view("x")`, in source order, duplicates
    /// kept so traversal order stays as written.
    pub(crate) views: Vec<String>,
    /// String literals compared with `status` or `status.name`.
    pub(crate) status_literals: Vec<String>,
    /// Whether the source reads `tasks` or calls `count(...)`.
    set: SetRead,
    /// Whether the source reads the bare `exists` predicate.
    pub(crate) reads_exists: bool,
    /// The literal calls, in source order, duplicates kept.
    pub(crate) dyn_calls: Vec<DynCall>,
    /// A call with an argument this engine cannot compute ahead of time, as the
    /// problem and a correct example.
    pub(crate) dyn_error: Option<(String, &'static str)>,
    /// Whether an `in_view(...)` argument is not a string literal.
    pub(crate) view_error: bool,
}

/// How a source reads the loaded set. `Named` implies `Count`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SetRead {
    #[default]
    None,
    Count,
    Named,
}

impl Scan {
    /// Whether the source reads the loaded set through `tasks` or `count`.
    pub(crate) fn reads_tasks(&self) -> bool {
        self.set != SetRead::None
    }

    /// Whether the source reads the bare `tasks` array.
    pub(crate) fn uses_tasks(&self) -> bool {
        self.set == SetRead::Named
    }

    /// Note a `count(...)` call.
    pub(super) fn mark_count(&mut self) {
        self.set = self.set.max(SetRead::Count);
    }

    /// Note a bare `tasks` read.
    fn mark_tasks(&mut self) {
        self.set = SetRead::Named;
    }
}

/// Read `source` as the facts above.
pub(crate) fn scan(source: &str) -> Scan {
    let root = typst_syntax::parse_code(source);
    let mut scan = Scan::default();
    walk(&root, &mut scan, &BTreeSet::new());
    scan
}

/// Walk one syntax node. `bound` names the closure parameters in scope, whose
/// own identifiers are bindings rather than reads.
fn walk(node: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    match node.kind() {
        SyntaxKind::FuncCall => walk_call(node, scan, bound),
        SyntaxKind::FieldAccess => walk_field(node, scan, bound),
        SyntaxKind::Closure => walk_closure(node, scan, bound),
        // A named argument or dictionary entry names a key, not a value, and a
        // `let` names a binding: only the right-hand side is a read.
        SyntaxKind::Named | SyntaxKind::Keyed | SyntaxKind::LetBinding => {
            if let Some(value) = node.children().last() {
                walk(value, scan, bound);
            }
        }
        // A closure parameter list holds bindings. `walk_closure` reads it.
        SyntaxKind::Params => {}
        SyntaxKind::Ident => {
            if let Some(text) = leaf(node) {
                read_ident(text, scan, bound);
            }
        }
        SyntaxKind::Binary => walk_binary(node, scan, bound),
        _ => {
            for child in node.children() {
                walk(child, scan, bound);
            }
        }
    }
}

/// Walk a function call: its callee is a call name, never a field read, and
/// its arguments are reads.
fn walk_call(node: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    let mut children = node.children();
    let Some(callee) = children.next() else {
        return;
    };
    let mut name = None;
    match callee.kind() {
        SyntaxKind::Ident => {
            let Some(text) = leaf(callee) else {
                return;
            };
            scan.calls.insert(text.to_owned());
            name = Some(text.to_owned());
        }
        SyntaxKind::FieldAccess => {
            let method = callee
                .children()
                .last()
                .filter(|child| child.kind() == SyntaxKind::Ident)
                .and_then(leaf)
                .map(str::to_owned);
            if let Some(method) = &method {
                scan.calls.insert(method.clone());
            }
            // A method receiver is still a read: `tasks.filter` reads `tasks`.
            if let Some(target) = callee.children().next() {
                walk(target, scan, bound);
            }
            if method.as_deref() == Some("contains")
                && let Some(target) = callee.children().next()
                && chain_of(target).is_some_and(is_tags)
                && let Some(tag) = first_string(node)
            {
                scan.tags.insert(tag);
            }
            name = method;
        }
        _ => walk(callee, scan, bound),
    }
    let Some(args) = node
        .children()
        .last()
        .filter(|child| child.kind() == SyntaxKind::Args)
    else {
        return;
    };
    let positional = positional(args);
    if let Some(name) = &name {
        special_call(name, &positional, positional_only(args), scan);
    }
    walk_args(args, scan, bound);
}

/// Whether a chain reads the task's tags, through the bare `tags` or the record
/// prefix `task.tags`.
pub(super) fn is_tags((root, path): (String, Vec<String>)) -> bool {
    (root == "tags" && path.is_empty()) || (root == "task" && path == ["tags"])
}

/// Walk every argument, named or positional.
fn walk_args(args: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    let Some(args) = ast::Args::from_untyped(args) else {
        return;
    };
    for arg in args.items() {
        match arg {
            ast::Arg::Pos(expr) => walk(expr.to_untyped(), scan, bound),
            ast::Arg::Named(named) => walk(named.expr().to_untyped(), scan, bound),
            ast::Arg::Spread(spread) => {
                for child in spread.to_untyped().children() {
                    walk(child, scan, bound);
                }
            }
        }
    }
}

/// A field access that is not a call: `x-goals.product` reads one dotted name.
fn walk_field(node: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    if let Some((root, path)) = chain_of(node) {
        read_chain(&root, &path, scan, bound);
        return;
    }
    // A field off a call result (`word(title, 1).len`) reads only its target.
    if let Some(target) = node.children().next() {
        walk(target, scan, bound);
    }
}

/// A closure binds its parameters for its body only.
fn walk_closure(node: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    let mut bound = bound.clone();
    if let Some(params) = node.children().next() {
        collect_params(params, &mut bound);
    }
    if let Some(body) = node.children().last() {
        walk(body, scan, &bound);
    }
}

/// Every identifier a parameter list binds.
fn collect_params(node: &SyntaxNode, bound: &mut BTreeSet<String>) {
    if node.kind() == SyntaxKind::Ident
        && let Some(text) = leaf(node)
    {
        bound.insert(text.to_owned());
    }
    for child in node.children() {
        collect_params(child, bound);
    }
}

/// A comparison: `status` against a literal, a tag, or nothing special.
fn walk_binary(node: &SyntaxNode, scan: &mut Scan, bound: &BTreeSet<String>) {
    let Some(ast::Expr::Binary(binary)) = ast::Expr::from_untyped(node) else {
        for child in node.children() {
            walk(child, scan, bound);
        }
        return;
    };
    match binary.op() {
        ast::BinOp::In | ast::BinOp::NotIn => {
            let lhs = binary.lhs();
            let rhs = binary.rhs();
            if let Some(tag) = string_of(&lhs)
                && chain(&rhs).is_some_and(is_tags)
            {
                scan.tags.insert(tag);
            }
        }
        ast::BinOp::Eq
        | ast::BinOp::Neq
        | ast::BinOp::Lt
        | ast::BinOp::Leq
        | ast::BinOp::Gt
        | ast::BinOp::Geq => {
            let lhs = binary.lhs();
            let rhs = binary.rhs();
            if reads_status_name(&lhs) || reads_old_status(&lhs) {
                if let Some(value) = string_of(&rhs) {
                    scan.status_literals.push(value);
                }
            } else if (reads_status_name(&rhs) || reads_old_status(&rhs))
                && let Some(value) = string_of(&lhs)
            {
                scan.status_literals.push(value);
            }
        }
        _ => {}
    }
    walk(binary.lhs().to_untyped(), scan, bound);
    walk(binary.rhs().to_untyped(), scan, bound);
}

/// Whether `expr` reads the lifecycle name as `status` or `status.name`, with
/// or without the `task.` record prefix.
fn reads_status_name(expr: &ast::Expr<'_>) -> bool {
    chain(expr).is_some_and(|(root, path)| {
        (root == "status" && (path.is_empty() || path == ["name"]))
            || (root == "task" && (path == ["status"] || path == ["status", "name"]))
    })
}

/// Whether `expr` is `old("status")` or `old("status.name")`, the pre-hook
/// draft's lifecycle name. The legend check reads a literal compared with it
/// the same way it reads a literal compared with `status`.
fn reads_old_status(expr: &ast::Expr<'_>) -> bool {
    let ast::Expr::FuncCall(call) = expr else {
        return false;
    };
    let ast::Expr::Ident(callee) = call.callee() else {
        return false;
    };
    if callee.as_str() != "old" {
        return false;
    }
    let mut items = call.args().items();
    let Some(ast::Arg::Pos(ast::Expr::Str(name))) = items.next() else {
        return false;
    };
    items.next().is_none() && matches!(name.get().as_str(), "status" | "status.name")
}

/// Record one identifier as a read, unless it is a record or a closure
/// parameter.
fn read_ident(name: &str, scan: &mut Scan, bound: &BTreeSet<String>) {
    if name == "tasks" {
        scan.mark_tasks();
        return;
    }
    if name == "task" || bound.contains(name) {
        return;
    }
    if name == "exists" {
        scan.reads_exists = true;
    }
    scan.names.insert(name.to_owned());
}

/// Record one dotted chain with the record and closure prefixes removed.
/// A field then keeps the spelling a rule and a sort spec write.
fn read_chain(root: &str, path: &[String], scan: &mut Scan, bound: &BTreeSet<String>) {
    if root == "tasks" {
        scan.mark_tasks();
        return;
    }
    if root == "task" {
        if let Some(name) = extra_path(path) {
            scan.dyn_calls.push(DynCall::DictField { name });
        }
        if !path.is_empty() {
            scan.names.insert(path.join("."));
        }
        return;
    }
    if bound.contains(root) {
        if !path.is_empty() {
            scan.names.insert(path.join("."));
        }
        return;
    }
    if root.starts_with("x-") && !path.is_empty() {
        let name = format!("{root}.{}", path.join("."));
        scan.dyn_calls
            .push(DynCall::DictField { name: name.clone() });
        scan.names.insert(name);
        return;
    }
    let name = if path.is_empty() {
        root.to_owned()
    } else {
        format!("{root}.{}", path.join("."))
    };
    scan.names.insert(name);
}

/// The `x-<ns>` path a `task.` read specifies, when the read specifies one.
fn extra_path(path: &[String]) -> Option<String> {
    let root = path.first()?;
    (path.len() > 1 && root.starts_with("x-")).then(|| path.join("."))
}

/// A field-access chain as its root and the names after it, or `None` when the
/// access starts at something other than a bare name.
pub(super) fn chain(expr: &ast::Expr<'_>) -> Option<(String, Vec<String>)> {
    match expr {
        ast::Expr::Ident(ident) => Some((ident.as_str().to_owned(), Vec::new())),
        ast::Expr::FieldAccess(access) => {
            let target = access.target();
            let (root, mut path) = chain(&target)?;
            path.push(access.field().as_str().to_owned());
            Some((root, path))
        }
        _ => None,
    }
}

/// [`chain`] over an untyped node.
fn chain_of(node: &SyntaxNode) -> Option<(String, Vec<String>)> {
    chain(&ast::Expr::from_untyped(node)?)
}

/// A string literal's value.
pub(super) fn string_of(expr: &ast::Expr<'_>) -> Option<String> {
    match expr {
        ast::Expr::Str(text) => Some(text.get().to_string()),
        _ => None,
    }
}

/// A leaf node's text, `None` for an inner node (whose text is empty).
fn leaf(node: &SyntaxNode) -> Option<&str> {
    let text = node.leaf_text().as_str();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
#[path = "native_scan_tests.rs"]
mod tests;
