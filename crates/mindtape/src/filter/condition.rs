//! The condition language for `[[ls.rules]]`, `[ls.columns.<name>] when` and
//! `[add] verify-when`: one Typst expression over the ambient record.
//!
//! A condition reads one ambient record, never a task:
//!
//! - `branch`: the current git branch name (`str`), or `none` when the project
//!   is not a git working copy or `HEAD` has no branch.
//! - `tty`: whether stdout is a terminal, that is, whether a human reads this
//!   output directly.
//! - `stdin-tty`: whether stdin is a terminal, that is, whether a human can type
//!   an answer. The two differ on a harness that shows output on a pty and
//!   hands its shell `/dev/null`, so a policy about a person at a terminal reads
//!   both (`not tty or not stdin-tty`).
//! - `today`: today's date as a `datetime`, the day [`ConditionEnv::today`]
//!   names. `today.weekday()` is `1..7` (Monday..Sunday), and
//!   `today < datetime(year: 2026, month: 12, day: 31)` orders dates.
//! - `format`: the active output format name (`table`, `csv`, `json`, `path`,
//!   `path0`), empty when there is no format to speak of.
//! - `env`: a dictionary of process environment variables. An unset variable is
//!   absent, so read it with `env.at("NAME", default: "")`.
//! - `column`: a dictionary of the listing facts a column's `when` decides
//!   against, with keys `empty`, `contested`, `named` and `blocked`. See
//!   [`ColumnFacts`] for what each means and what they answer for a caller
//!   resolving no column: `column.empty` is `true` there and the other three
//!   are `false`. `column.empty` is true when no cell of the column carries
//!   text. `not column.empty` is the non-empty test.
//! - `on_branch("glob")`: a prelude function over `branch`. Glob-matches the
//!   current branch with the same [`globset`] matcher
//!   [`crate::loader::derive`] uses for `derive-tags` globs. `false` when not a
//!   git repo or on a detached `HEAD`. Typst strings have no glob matching.
//!   Each literal call compiles ahead of the query, and the function returns
//!   the precomputed boolean.
//!
//! The expression returns a bool. Standard Typst globals and methods are
//! available, while a task field and a misspelled name fail before the compile
//! even in a short-circuited branch. A name Typst cannot resolve, a value of
//! the wrong type and a bad key is a compile-time error placed at the author's
//! own line and column. [`Condition::parse`] compiles the query once and
//! dry-runs it against [`ConditionEnv::probe`]. A malformed condition fails
//! config load rather than a render.
//!
//! Purity: this module never reads the clock or the filesystem itself.
//! [`ConditionEnv`] carries every fact it needs (mirrors [`crate::at`]'s
//! injected-fs pattern). The CLI populates it from `std::env`,
//! [`crate::current_branch`], and [`crate::today_iso`], and the render layer
//! supplies [`ColumnFacts`] per column.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;

use globset::GlobMatcher;
use thiserror::Error;
use typst::foundations::{Datetime, Dict, Value};

use super::condition_names::{expr_at, name_hint, seed_env_literals, validate_names};
use crate::expr::{Compiled, ExprError};
use crate::filter::condition_env::{ColumnFacts, ConditionEnv};
use crate::problem::Problem;

/// How many arguments a condition word takes: `max` is `None` when it is
/// variadic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arity {
    /// The fewest arguments the word accepts.
    pub min: u8,
    /// The most arguments the word accepts, or `None` when variadic.
    pub max: Option<u8>,
}

pub(crate) const fn exactly(count: u8) -> Arity {
    Arity {
        min: count,
        max: Some(count),
    }
}

/// The parameters the compiled condition function takes, in order. One dict of
/// precomputed `on_branch` answers follows the ambient record.
const PARAMS: [&str; 8] = [
    "branch",
    "tty",
    "stdin-tty",
    "today",
    "format",
    "env",
    "column",
    "__mt_branches",
];

/// The one prelude function a condition may call. The dict key is the literal
/// pattern the source spelled, and the value is whether the current branch
/// matches it. A pattern the source did not spell directly fails instead of
/// silently reading false.
const CALL_PRELUDE: &str = "let on_branch(pattern) = __mt_branches.at(pattern)\n";

/// A compiled, reusable condition expression. `None` is the always-matching
/// condition (an absent or empty/whitespace-only `condition`, such as an
/// `[[ls.rules]]` entry with no `condition` key).
#[derive(Clone)]
pub struct Condition {
    compiled: Option<Rc<ConditionQuery>>,
}

impl fmt::Debug for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condition")
            .field("always", &self.compiled.is_none())
            .finish()
    }
}

/// One compiled condition query and the branch globs it precomputed.
struct ConditionQuery {
    query: RefCell<Compiled>,
    branches: Vec<(String, GlobMatcher)>,
}

thread_local! {
    /// One compiled query per condition source on this thread, so config load,
    /// `ls` rule matching and column resolution compile each expression once.
    static COMPILED: RefCell<HashMap<String, Rc<ConditionQuery>>> =
        RefCell::new(HashMap::new());
}

/// Errors from parsing or evaluating a condition expression.
#[derive(Debug, Clone, Error)]
pub enum ConditionError {
    /// Typst failed to compile or evaluate the condition, with Typst's message
    /// and the place in the author's text.
    #[error(transparent)]
    Expr(#[from] ExprError),
    /// An `on_branch` argument that is not a string literal, a malformed glob,
    /// or an expression that returns something other than a bool.
    #[error("invalid condition: {0}")]
    Invalid(String),
}

/// Whether a condition name yields a yes-or-no or a value to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionKind {
    /// Usable bare, or under `not`, `and` and `or`.
    Bool,
    /// A value to compare, index or call a method on.
    Value,
}

/// One name the condition record accepts: its name, its arity and whether it
/// yields a bool or a value.
#[derive(Debug, Clone, Copy)]
pub struct ConditionFunction {
    /// The name as written.
    pub name: &'static str,
    /// How many arguments it takes (zero for an ambient binding).
    pub arity: Arity,
    /// Whether it yields a bool or a value.
    pub kind: ConditionKind,
}

const fn cond(name: &'static str, arity: Arity, kind: ConditionKind) -> ConditionFunction {
    ConditionFunction { name, arity, kind }
}

/// An ambient name that takes no argument, which is most of the table.
const fn bool0(name: &'static str) -> ConditionFunction {
    cond(name, exactly(0), ConditionKind::Bool)
}

/// A value-producer that takes no argument.
const fn value0(name: &'static str) -> ConditionFunction {
    cond(name, exactly(0), ConditionKind::Value)
}

/// Every name the condition record accepts, in the order the module doc lists
/// them. `mt _cli --json` carries it, so `/conditions/` renders the table the
/// code binds.
pub const FUNCTIONS: [ConditionFunction; 8] = [
    cond("on_branch", exactly(1), ConditionKind::Bool),
    value0("branch"),
    bool0("tty"),
    bool0("stdin-tty"),
    value0("today"),
    value0("format"),
    value0("env"),
    value0("column"),
];

/// Every name the condition record accepts, in [`FUNCTIONS`] order.
#[must_use]
pub fn functions() -> &'static [ConditionFunction] {
    &FUNCTIONS
}

impl Condition {
    /// Parse a condition expression. An empty or whitespace-only expression is
    /// the always-matching condition. Structural problems fail here: a
    /// non-literal `on_branch` argument and a malformed glob. Typst compile or
    /// type errors also fail here, caught by the dry-run against
    /// [`ConditionEnv::probe`]. A bad condition then fails at load.
    ///
    /// # Errors
    /// Returns [`ConditionError`] on a Typst syntax or compile error, or on a
    /// structural problem caught before the compile.
    pub fn parse(expr: &str) -> Result<Self, ConditionError> {
        if expr.trim().is_empty() {
            return Ok(Self { compiled: None });
        }
        if let Some(cached) = COMPILED.with(|cache| cache.borrow().get(expr).cloned()) {
            return Ok(Self {
                compiled: Some(cached),
            });
        }
        let branches = branch_globs(expr)?;
        let compiled = Compiled::with_preludes(expr, &PARAMS, "", CALL_PRELUDE)?;
        let query = Rc::new(ConditionQuery {
            query: RefCell::new(compiled),
            branches,
        });
        let condition = Self {
            compiled: Some(Rc::clone(&query)),
        };
        let mut probe = ConditionEnv::probe();
        seed_env_literals(&mut probe, expr);
        condition.matches(&probe)?;
        COMPILED.with(|cache| {
            cache.borrow_mut().insert(expr.to_owned(), query);
        });
        Ok(condition)
    }

    /// Whether `env` satisfies the condition.
    ///
    /// # Errors
    /// Returns [`ConditionError::Expr`] when Typst refuses a value at run time
    /// (an invalid date in `today`, a missing dictionary key), or
    /// [`ConditionError::Invalid`] when the expression answers something other
    /// than a bool.
    pub fn matches(&self, env: &ConditionEnv) -> Result<bool, ConditionError> {
        let Some(compiled) = &self.compiled else {
            return Ok(true);
        };
        let mut args = ambient_args(env);
        let mut branches = Dict::new();
        for (pattern, matcher) in &compiled.branches {
            let hit = env
                .branch
                .as_deref()
                .is_some_and(|branch| matcher.is_match(branch));
            branches.insert(pattern.as_str().into(), Value::Bool(hit));
        }
        args.push(Value::Dict(branches));
        let value = compiled.query.borrow_mut().call(&args)?;
        match value {
            Value::Bool(flag) => Ok(flag),
            other => Err(ConditionError::Invalid(format!(
                "a condition must answer a bool, not {}",
                other.ty()
            ))),
        }
    }
}

/// A condition error as a load problem at `at`, with a nearest-name hint.
pub(crate) fn problem(at: &str, err: &ConditionError) -> Problem {
    let mut problem = Problem::new(format!("{at}: {err}"));
    if let ConditionError::Expr(expr) = err
        && let Some(name) = expr.message.strip_prefix("unknown variable: ")
        && let Some(near) = name_hint(name)
    {
        problem = problem.hint(format!("did you mean {near}?"));
    }
    problem
}

/// The ambient record as the function's positional arguments.
fn ambient_args(env: &ConditionEnv) -> Vec<Value> {
    vec![
        env.branch
            .as_deref()
            .map_or(Value::None, |branch| Value::Str(branch.into())),
        Value::Bool(env.tty),
        Value::Bool(env.stdin_tty),
        today_value(&env.today),
        Value::Str(env.format.as_str().into()),
        Value::Dict(env_dict(&env.env)),
        Value::Dict(column_dict(env.column)),
    ]
}

/// [`ConditionEnv::today`] as a Typst date. A malformed date stands as
/// `none`, so reading it fails at the call that needs a date rather than
/// calling the real clock.
fn today_value(today: &str) -> Value {
    crate::date::parse_ymd(today)
        .and_then(|(year, month, day)| Datetime::from_ymd(year, month, day))
        .map_or(Value::None, Value::Datetime)
}

/// The process environment as a Typst dictionary.
fn env_dict(env: &BTreeMap<String, String>) -> Dict {
    let mut dict = Dict::new();
    for (name, value) in env {
        dict.insert(name.as_str().into(), Value::Str(value.as_str().into()));
    }
    dict
}

/// The listing facts as a Typst dictionary, with `empty` the negation of
/// [`ColumnFacts::nonempty`].
fn column_dict(facts: ColumnFacts) -> Dict {
    let mut dict = Dict::new();
    dict.insert("empty".into(), Value::Bool(!facts.nonempty));
    dict.insert("contested".into(), Value::Bool(facts.contested));
    dict.insert("named".into(), Value::Bool(facts.named));
    dict.insert("blocked".into(), Value::Bool(facts.blocked));
    dict
}

/// Every literal `on_branch("glob")` call in `source`, each pattern once, with
/// its glob compiled. A call with any other argument shape fails here, and a
/// malformed glob fails here too, so both are load-time errors.
fn branch_globs(source: &str) -> Result<Vec<(String, GlobMatcher)>, ConditionError> {
    let root = typst_syntax::parse_code(source);
    let (errors, _warnings) = root.errors_and_warnings();
    if !errors.is_empty() {
        // Let the compile report the syntax error with its own place.
        return Ok(Vec::new());
    }
    let linked = typst_syntax::LinkedNode::new(&root);
    validate_names(source, &linked)?;
    let mut patterns = Vec::new();
    walk_on_branch(&linked, source, &mut patterns)?;
    patterns
        .into_iter()
        .map(|(pattern, offset)| {
            let matcher = globset::Glob::new(&pattern)
                .map_err(|err| {
                    expr_at(
                        source,
                        offset,
                        format!("on_branch() was given a bad glob '{pattern}': {err}"),
                    )
                })?
                .compile_matcher();
            Ok((pattern, matcher))
        })
        .collect()
}

/// Collect the string literal of every `on_branch(...)` call in `node`.
fn walk_on_branch(
    node: &typst_syntax::LinkedNode<'_>,
    source: &str,
    patterns: &mut Vec<(String, usize)>,
) -> Result<(), ConditionError> {
    use typst_syntax::SyntaxKind;
    use typst_syntax::ast::{self, AstNode};

    let raw = node.get();
    if raw.kind() == SyntaxKind::FuncCall
        && let Some(ast::Expr::FuncCall(call)) = ast::Expr::from_untyped(raw)
        && let ast::Expr::Ident(callee) = call.callee()
        && callee.as_str() == "on_branch"
    {
        let mut items = call.args().items();
        let pattern = match (items.next(), items.next()) {
            (Some(ast::Arg::Pos(ast::Expr::Str(text))), None) => text.get().to_string(),
            _ => {
                return Err(expr_at(
                    source,
                    node.range().start,
                    "on_branch() takes one string literal, such as on_branch(\"release/*\")"
                        .to_owned(),
                ));
            }
        };
        if !patterns.iter().any(|(known, _)| known == &pattern) {
            patterns.push((pattern, node.range().start));
        }
    }
    for child in node.children() {
        walk_on_branch(&child, source, patterns)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "condition_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "condition_globals_tests.rs"]
mod globals_tests;
