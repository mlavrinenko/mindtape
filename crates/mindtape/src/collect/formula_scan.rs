//! The static free-name scan behind the formula collector, the board's `hide`
//! expression and a condition: parse a Typst source with `typst-syntax` and
//! collect the free names it reads.
//!
//! The scan walks the syntax tree in scope. `let` bindings, closure parameters,
//! loop patterns and destructuring names bind only where they belong. A field
//! name refers to a slot, a named argument key is not a read, and an assignment
//! is no expression. A formula also skips bare callees and Typst module roots,
//! and refuses the prelude's `round` leaf. A board's `hide` reads a bare callee
//! and any module root a column shadows. A condition reads a bare callee too,
//! and records every `column.<field>` access for its key check.

use std::collections::BTreeSet;

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{LinkedNode, SyntaxKind};

use crate::expr::ExprError;

/// The one prelude definition a formula sees besides Typst's own names.
pub(super) const FORMULA_PRELUDE: &str = "let round = calc.round\n";

/// Names a field access reads as a Typst standard-library module rather than a
/// record leaf.
const MODULES: [&str; 8] = [
    "calc", "datetime", "emoji", "format", "math", "std", "sym", "sys",
];

/// Names the formula prelude binds and a record leaf cannot shadow.
const PRELUDE_NAMES: [&str; 1] = ["round"];

/// The leaf names `source` reads, in order of first appearance. Function
/// callees, field names, named-argument keys and local bindings are not
/// leaves.
pub(super) fn formula_leaves(source: &str) -> Result<Vec<String>, ExprError> {
    let root = typst_syntax::parse_code(source);
    let linked = LinkedNode::new(&root);
    let mut scan = LeafScan::new(source);
    scan.walk(&linked)?;
    Ok(scan.leaves)
}

/// The free identifiers a board `hide` source reads. Fields, methods, named
/// keys and local bindings are not reads. A bare callee is a read because a
/// column parameter shadows a Typst function of the same name.
pub(crate) fn hide_identifiers(source: &str) -> Result<BTreeSet<String>, ExprError> {
    let root = typst_syntax::parse_code(source);
    let linked = LinkedNode::new(&root);
    let mut scan = LeafScan::hide(source);
    scan.walk(&linked)?;
    Ok(scan.seen)
}

/// One name a condition source reads, with the byte offset it starts at: a
/// free identifier, or a field of the ambient `column` dictionary.
pub(crate) enum ConditionName {
    /// A free identifier read, including a bare callee.
    Read { name: String, start: usize },
    /// A `column.<field>` access on the ambient `column` dictionary itself.
    Column { field: String, start: usize },
}

/// Every free identifier and `column.<field>` access `root` reads, in source
/// order. Local bindings in scope are not reads.
pub(crate) fn scan_condition(
    source: &str,
    root: &LinkedNode<'_>,
) -> Result<Vec<ConditionName>, ExprError> {
    let mut scan = LeafScan::condition(source);
    scan.walk(root)?;
    Ok(scan.condition)
}

/// Which surface's free-name rules the walk applies.
#[derive(Clone, Copy)]
enum ScanMode {
    Formula,
    Hide,
    Condition,
}

/// One walk over a source, collecting free bare names.
struct LeafScan<'a> {
    source: &'a str,
    leaves: Vec<String>,
    seen: BTreeSet<String>,
    /// Condition reads in source order, with their start offsets.
    condition: Vec<ConditionName>,
    /// Lexical scopes, innermost last. Each `let` and closure parameter binds a
    /// name in the scope it belongs to.
    scopes: Vec<BTreeSet<String>>,
    mode: ScanMode,
}

impl<'a> LeafScan<'a> {
    fn new(source: &'a str) -> Self {
        Self::with_mode(source, ScanMode::Formula)
    }

    fn hide(source: &'a str) -> Self {
        Self::with_mode(source, ScanMode::Hide)
    }

    fn condition(source: &'a str) -> Self {
        Self::with_mode(source, ScanMode::Condition)
    }

    /// A scan in `mode` with one empty scope.
    fn with_mode(source: &'a str, mode: ScanMode) -> Self {
        Self {
            source,
            leaves: Vec::new(),
            seen: BTreeSet::new(),
            condition: Vec::new(),
            scopes: vec![BTreeSet::new()],
            mode,
        }
    }

    /// Whether `name` has a binding in scope.
    fn bound(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| scope.contains(name))
    }

    /// Bind `name` in the innermost scope.
    fn bind(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned());
        }
    }

    /// Enter a nested scope.
    fn push_scope(&mut self) {
        self.scopes.push(BTreeSet::new());
    }

    /// Leave the innermost scope.
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// Walk one syntax node in its role in the expression.
    fn walk(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let kind = node.get().kind();
        if kind.is_trivia() {
            return Ok(());
        }
        if matches!(kind, SyntaxKind::SetRule | SyntaxKind::ShowRule) {
            return self.rule(node);
        }
        match kind {
            SyntaxKind::Code => self.code(node),
            SyntaxKind::Ident => self.read_ident(node),
            SyntaxKind::FuncCall => self.call(node),
            SyntaxKind::FieldAccess => self.field_access(node),
            SyntaxKind::Closure => self.closure(node),
            SyntaxKind::LetBinding => self.let_binding(node),
            SyntaxKind::ForLoop => self.for_loop(node),
            SyntaxKind::Binary => self.binary(node),
            SyntaxKind::DestructAssignment => self.assignment(node),
            SyntaxKind::Named | SyntaxKind::Keyed => self.entry_value(node),
            SyntaxKind::Params
            | SyntaxKind::Destructuring
            | SyntaxKind::ModuleImport
            | SyntaxKind::ModuleInclude => Ok(()),
            _ => self.children(node),
        }
    }

    /// Walk the direct child of `node` holding `raw`, when it is there.
    fn walk_child(
        &mut self,
        node: &LinkedNode,
        raw: &typst_syntax::SyntaxNode,
    ) -> Result<(), ExprError> {
        if let Some(child) = linked_child(node, raw) {
            self.walk(&child)?;
        }
        Ok(())
    }

    /// Walk every child, in source order.
    fn children(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        for child in node.children() {
            self.walk(&child)?;
        }
        Ok(())
    }

    /// Walk a code sequence in its own scope, so a `let` stays visible to the
    /// expressions after it and disappears at the block's end.
    fn code(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        self.push_scope();
        let walked = self.children(node);
        self.pop_scope();
        walked
    }

    /// Record one identifier as a read unless a binding, the prelude or an
    /// earlier read already claims it.
    fn read_ident(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(ident) = node.get().cast::<ast::Ident>() else {
            return Ok(());
        };
        let name = ident.as_str();
        if self.bound(name) {
            return Ok(());
        }
        if matches!(self.mode, ScanMode::Condition) {
            let range = node.range();
            self.condition.push(ConditionName::Read {
                name: name.to_owned(),
                start: range.start,
            });
            return Ok(());
        }
        if self.seen.contains(name) {
            return Ok(());
        }
        if matches!(self.mode, ScanMode::Formula) && PRELUDE_NAMES.contains(&name) {
            let (line, column) =
                crate::expr::line_column(self.source, node.range().start).unwrap_or((1, 1));
            return Err(ExprError {
                message: format!(
                    "`{name}` is the formula prelude's function, and a formula cannot read a leaf \
                     of that name"
                ),
                hint: Some("rename the leaf in the record and the formula".to_owned()),
                line,
                column,
            });
        }
        self.seen.insert(name.to_owned());
        self.leaves.push(name.to_owned());
        Ok(())
    }

    /// Walk a call: its callee is a function name, never a leaf, and its
    /// arguments are reads.
    fn call(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let mut children = node
            .children()
            .filter(|child| !child.get().kind().is_trivia());
        if let Some(callee) = children.next() {
            let bare = matches!(callee.get().cast::<ast::Expr>(), Some(ast::Expr::Ident(_)));
            if matches!(self.mode, ScanMode::Hide | ScanMode::Condition) || !bare {
                self.walk(&callee)?;
            }
        }
        for child in children {
            self.walk(&child)?;
        }
        Ok(())
    }

    /// Walk a field access: its target is a read unless it is a Typst module,
    /// and the field it names is never a leaf.
    fn field_access(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(access) = node.get().cast::<ast::FieldAccess>() else {
            return self.children(node);
        };
        let target = access.target();
        if matches!(self.mode, ScanMode::Formula) && module_root(&target) {
            return Ok(());
        }
        if let Some(child) = linked_child(node, target.to_untyped()) {
            self.walk(&child)?;
        }
        if matches!(self.mode, ScanMode::Condition)
            && matches!(&target, ast::Expr::Ident(ident) if ident.as_str() == "column")
            && let Some(field) = linked_child(node, access.field().to_untyped())
        {
            let start = field.range().start;
            self.condition.push(ConditionName::Column {
                field: access.field().as_str().to_owned(),
                start,
            });
        }
        Ok(())
    }

    /// Walk a closure: its parameters bind in its body only. A default value
    /// in the parameter list reads the enclosing scope.
    fn closure(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(closure) = node.get().cast::<ast::Closure>() else {
            return self.children(node);
        };
        let mut names = Vec::new();
        if let Some(name) = closure.name() {
            names.push(name.as_str().to_owned());
        }
        let mut defaults = Vec::new();
        for child in node.children() {
            if child.get().kind() == SyntaxKind::Params {
                collect_params(&child, &mut names, &mut defaults);
            }
        }
        for default in &defaults {
            self.walk(default)?;
        }
        self.push_scope();
        for name in &names {
            self.bind(name);
        }
        if let Some(body) = linked_child(node, closure.body().to_untyped()) {
            self.walk(&body)?;
        }
        self.pop_scope();
        Ok(())
    }

    /// Walk a `let` binding: its bound names appear in the current scope after
    /// the initializer, and its value is a read.
    fn let_binding(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(binding) = node.get().cast::<ast::LetBinding>() else {
            return self.children(node);
        };
        if let Some(init) = binding.init()
            && let Some(child) = linked_child(node, init.to_untyped())
        {
            self.walk(&child)?;
        }
        for ident in binding.kind().bindings() {
            self.bind(ident.as_str());
        }
        Ok(())
    }

    /// Walk a `for` loop: the iterable reads the enclosing scope, and the loop
    /// pattern binds in the body only.
    fn for_loop(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(loop_) = node.get().cast::<ast::ForLoop>() else {
            return self.children(node);
        };
        if let Some(iterable) = linked_child(node, loop_.iterable().to_untyped()) {
            self.walk(&iterable)?;
        }
        self.push_scope();
        for ident in loop_.pattern().bindings() {
            self.bind(ident.as_str());
        }
        if let Some(body) = linked_child(node, loop_.body().to_untyped()) {
            self.walk(&body)?;
        }
        self.pop_scope();
        Ok(())
    }

    /// Walk a binary operation, refusing an assignment because a formula is an
    /// expression rather than a statement.
    fn binary(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let Some(binary) = node.get().cast::<ast::Binary>() else {
            return self.children(node);
        };
        if matches!(
            binary.op(),
            ast::BinOp::Assign
                | ast::BinOp::AddAssign
                | ast::BinOp::SubAssign
                | ast::BinOp::MulAssign
                | ast::BinOp::DivAssign
        ) {
            return self.assignment(node);
        }
        self.children(node)
    }

    /// Walk a `set` or `show` rule. Its target or selector is not a leaf. Its
    /// argument values, condition and show transform are reads.
    fn rule(&mut self, node: &LinkedNode<'_>) -> Result<(), ExprError> {
        if let Some(rule) = node.get().cast::<ast::SetRule>() {
            self.walk_child(node, rule.args().to_untyped())?;
            if let Some(condition) = rule.condition() {
                self.walk_child(node, condition.to_untyped())?;
            }
            return Ok(());
        }
        if let Some(rule) = node.get().cast::<ast::ShowRule>() {
            return self.walk_child(node, rule.transform().to_untyped());
        }
        self.children(node)
    }

    /// Refuse a destructuring assignment or a binary assignment, naming the
    /// target the formula tried to assign.
    fn assignment(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        if matches!(self.mode, ScanMode::Condition) {
            return self.children(node);
        }
        let name = assignment_name(node);
        let (line, column) =
            crate::expr::line_column(self.source, node.range().start).unwrap_or((1, 1));
        let subject = match self.mode {
            ScanMode::Formula => "a formula",
            ScanMode::Hide | ScanMode::Condition => "hide",
        };
        Err(ExprError {
            message: format!("assigns `{name}`, and {subject} is an expression, not a statement"),
            hint: None,
            line,
            column,
        })
    }

    /// Walk a named argument or dictionary entry: its key marks a slot and is
    /// not a read.
    fn entry_value(&mut self, node: &LinkedNode) -> Result<(), ExprError> {
        let raw = node.get();
        let value = if let Some(named) = raw.cast::<ast::Named>() {
            Some(named.expr())
        } else {
            raw.cast::<ast::Keyed>().map(ast::Keyed::expr)
        };
        if let Some(value) = value
            && let Some(child) = linked_child(node, value.to_untyped())
        {
            self.walk(&child)?;
        }
        Ok(())
    }
}

/// The target name an assignment node assigns, or a neutral word when the
/// target is not a plain identifier.
fn assignment_name(node: &LinkedNode) -> String {
    if let Some(destruct) = node.get().cast::<ast::DestructAssignment>() {
        if let Some(ident) = destruct.pattern().bindings().first() {
            return ident.as_str().to_owned();
        }
    } else if let Some(binary) = node.get().cast::<ast::Binary>()
        && let ast::Expr::Ident(ident) = binary.lhs()
    {
        return ident.as_str().to_owned();
    }
    "a value".to_owned()
}

/// The bindings and default expressions a closure's `Params` node carries.
fn collect_params<'a>(
    node: &LinkedNode<'a>,
    names: &mut Vec<String>,
    defaults: &mut Vec<LinkedNode<'a>>,
) {
    for child in node.children() {
        let Some(param) = child.get().cast::<ast::Param>() else {
            continue;
        };
        match param {
            ast::Param::Pos(pattern) => {
                names.extend(
                    pattern
                        .bindings()
                        .into_iter()
                        .map(|id| id.as_str().to_owned()),
                );
            }
            ast::Param::Named(named_param) => {
                names.push(named_param.name().as_str().to_owned());
                if let Some(default) = linked_child(&child, named_param.expr().to_untyped()) {
                    defaults.push(default);
                }
            }
            ast::Param::Spread(spread) => {
                if let Some(sink) = spread.sink_ident() {
                    names.push(sink.as_str().to_owned());
                }
            }
        }
    }
}

/// The linked child whose syntax node is `raw`.
fn linked_child<'a>(
    node: &LinkedNode<'a>,
    raw: &typst_syntax::SyntaxNode,
) -> Option<LinkedNode<'a>> {
    node.children().find(|child| std::ptr::eq(child.get(), raw))
}

/// Whether `expr` is a chain of field accesses rooted at a Typst module.
fn module_root(expr: &ast::Expr<'_>) -> bool {
    match expr {
        ast::Expr::Ident(ident) => MODULES.contains(&ident.as_str()),
        ast::Expr::FieldAccess(access) => module_root(&access.target()),
        _ => false,
    }
}

#[cfg(test)]
#[path = "formula_scan_tests.rs"]
mod tests;
