//! The call facts a native scan reads: the tag, view and status arguments,
//! and the `changed()`, `touches()` and `count_paths()` literals the caller
//! computes ahead of time. Split out of `native_scan.rs` for the file-size
//! gate.

use typst_syntax::ast::{self, AstNode};
use typst_syntax::{SyntaxKind, SyntaxNode};

use super::native_scan::{Scan, chain, is_tags, string_of};

/// One call whose value a native query cannot compute in Typst. The caller
/// injects that value as a parameter from the author's literals.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DynCall {
    /// `changed("<states>", "<glob>"…)`.
    Changed {
        /// The git states to read.
        states: String,
        /// The include and `!`-exclude globs.
        globs: Vec<String>,
    },
    /// `touches("<path>")`.
    Touches {
        /// The repository-relative path.
        path: String,
    },
    /// `count_paths(<field>, "<set>"…)`.
    CountPaths {
        /// The `[path]` derived field, as written.
        field: String,
        /// The path sets to count in.
        sets: Vec<String>,
    },
    /// One `x-<ns>` property or record leaf.
    DictField {
        /// The dotted field name, as written.
        name: String,
    },
}

/// Whether every argument is positional. This engine cannot read a named or
/// spread argument ahead of time. A computed call refuses one rather than let
/// one call's value answer another's.
pub(super) fn positional_only(args: &SyntaxNode) -> bool {
    ast::Args::from_untyped(args)
        .is_none_or(|args| args.items().all(|arg| matches!(arg, ast::Arg::Pos(_))))
}

/// The facts one call carries, by name.
pub(super) fn special_call(
    name: &str,
    positional: &[ast::Expr<'_>],
    positional_only: bool,
    scan: &mut Scan,
) {
    match name {
        "has_tag" => {
            if let [tag] = positional
                && let Some(tag) = string_of(tag)
            {
                scan.tags.insert(tag);
            }
        }
        "has" => {
            if let [field, tag] = positional
                && chain(field).is_some_and(is_tags)
                && let Some(tag) = string_of(tag)
            {
                scan.tags.insert(tag);
            }
        }
        "in_view" => match positional {
            [view] => match string_of(view) {
                Some(view) => scan.views.push(view),
                None => scan.view_error = true,
            },
            _ => scan.view_error = true,
        },
        "count" => scan.mark_count(),
        "changed" => changed(positional, positional_only, scan),
        "touches" => touches(positional, positional_only, scan),
        "count_paths" => count_paths(positional, positional_only, scan),
        _ => {}
    }
}

/// Refuse a computed call whose arguments the scan cannot precompute.
fn refuse(scan: &mut Scan, problem: &str, example: &'static str) {
    scan.dyn_error = Some((problem.to_owned(), example));
}

/// Every positional argument as a string literal, or the refusal for the call.
fn string_literals(
    positional: &[ast::Expr<'_>],
    scan: &mut Scan,
    problem: &str,
    example: &'static str,
) -> Option<Vec<String>> {
    let mut out = Vec::with_capacity(positional.len());
    for arg in positional {
        let Some(text) = string_of(arg) else {
            refuse(scan, problem, example);
            return None;
        };
        out.push(text);
    }
    Some(out)
}

/// `changed("<states>", "<glob>"…)`: every argument is a literal.
fn changed(positional: &[ast::Expr<'_>], positional_only: bool, scan: &mut Scan) {
    let problem = "changed() reads the git states and glob patterns as positional quoted strings";
    let example = "changed(\"worktree\") <= 5";
    if !positional_only {
        refuse(scan, problem, example);
        return;
    }
    let Some(literals) = string_literals(positional, scan, problem, example) else {
        return;
    };
    let Some((states, globs)) = literals.split_first() else {
        refuse(
            scan,
            "changed() needs the git states to read",
            "changed(\"staged+worktree\", \"src/**\")",
        );
        return;
    };
    scan.dyn_calls.push(DynCall::Changed {
        states: states.clone(),
        globs: globs.to_vec(),
    });
}

/// `touches("<path>")`: one string literal.
fn touches(positional: &[ast::Expr<'_>], positional_only: bool, scan: &mut Scan) {
    if !positional_only {
        refuse(
            scan,
            "touches() reads its path as one positional quoted string",
            "touches(\"src/lib.rs\")",
        );
        return;
    }
    let [path] = positional else {
        refuse(scan, "touches() takes one path", "touches(\"src/lib.rs\")");
        return;
    };
    let Some(path) = string_of(path) else {
        refuse(
            scan,
            "touches() takes its path in double quotes",
            "touches(\"src/lib.rs\")",
        );
        return;
    };
    scan.dyn_calls.push(DynCall::Touches { path });
}

/// `count_paths(<field>, "<set>"…)`: a field name, then string literals.
fn count_paths(positional: &[ast::Expr<'_>], positional_only: bool, scan: &mut Scan) {
    const EXAMPLE: &str = "count_paths(derived.changes, \"@source\")";
    if !positional_only {
        refuse(
            scan,
            "count_paths() reads its field and path sets positionally",
            EXAMPLE,
        );
        return;
    }
    let Some((field, sets)) = positional.split_first() else {
        refuse(scan, "count_paths() needs a path field", EXAMPLE);
        return;
    };
    let Some((root, path)) = chain(field) else {
        refuse(scan, "count_paths() reads a field by name", EXAMPLE);
        return;
    };
    let field = if path.is_empty() {
        root
    } else {
        format!("{root}.{}", path.join("."))
    };
    // The record prefix is how the source names the task, not part of the
    // field the collectors declare.
    let field = field
        .strip_prefix("task.")
        .map_or(field.clone(), str::to_owned);
    let Some(literals) = string_literals(
        sets,
        scan,
        "count_paths() reads its path sets as quoted strings",
        EXAMPLE,
    ) else {
        return;
    };
    scan.dyn_calls.push(DynCall::CountPaths {
        field,
        sets: literals,
    });
}

/// The first positional argument when it is a string literal.
pub(super) fn first_string(call: &SyntaxNode) -> Option<String> {
    let args = call
        .children()
        .last()
        .filter(|child| child.kind() == SyntaxKind::Args)?;
    let first = positional(args).into_iter().next()?;
    string_of(&first)
}

/// The positional arguments of a call, in order.
pub(super) fn positional(args: &SyntaxNode) -> Vec<ast::Expr<'_>> {
    ast::Args::from_untyped(args).map_or_else(Vec::new, |args| {
        args.items()
            .filter_map(|arg| match arg {
                ast::Arg::Pos(expr) => Some(expr),
                _ => None,
            })
            .collect()
    })
}
