//! One Typst query compiled once and called per task.
//!
//! # The wrapper
//!
//! The wrapper turns the author's source into a function of the names it may
//! read, so a name the author spells wrong fails at the character that spells
//! it:
//!
//! ```text
//! #let __query(rate) = {
//! rate * 2
//! }
//! ```
//!
//! A query that reads a task's fields also runs a prelude before its own
//! source: the `let` lines [`crate::expr::bindings()`] writes, one per field, so
//! `status` and `task.at("status")` read one value. The prelude is part of the
//! wrapper's head, never of the author's text.
//!
//! [`Wrapper::head`] measures the bytes the wrapper adds before the source.
//! Typst reports a span as an offset into the whole text, and subtracting that
//! head turns it back into an offset of the author's own string. The line and
//! column come from there. A name on the third line of a three-line body
//! reports line 3, not the line of the wrapper it landed on.
//!
//! # What stays alive
//!
//! A [`typst::engine::Engine`] borrows its world. The two cannot share one struct, so
//! `Compiled` owns the world and keeps a copy of its library from compile time.
//! Each [`Compiled::call`] builds a fresh engine over both. The function value
//! borrows neither: Typst captures what a closure reads as the closure forms.
//!
//! # Cost
//!
//! [`Compiled::new`] evaluates one module. Every call after it runs one
//! function, about 4 µs against the 164 µs a fresh world per task costs
//! [`crate::rules::typst`].
//!
//! # Imports
//!
//! A query reads the values its parameters carry. A relative import fails with
//! Typst's own file-not-found diagnostic, since the world's root stays empty.

use std::path::PathBuf;
use std::sync::OnceLock;

use typst::Library;
use typst::World as _;
use typst::WorldExt as _;
use typst::comemo::Track;
use typst::diag::{FileResult, SourceDiagnostic, SourceResult};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Bytes, Context, Datetime, Duration, Func, Module, Value};
use typst::introspection::EmptyIntrospector;
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::{LazyHash, Protected};
use typst_eval::eval;
use typst_harvest::HarvestWorld;
use typst_world::root_file_id;

use crate::expr::ExprError;

/// The name the wrapper gives the function holding the author's source.
const QUERY: &str = "__query";

/// The virtual path the synthetic module lives at, the path a diagnostic
/// reports.
const VIRTUAL_PATH: &str = ".mindtape/expr/query.typ";

/// The synthetic Typst module the author's source became, the world it
/// evaluated in, and the function every call goes through.
pub struct Compiled {
    world: PinnedWorld,
    library: LazyHash<Library>,
    query: Func,
    /// Bytes the wrapper's head adds before the author's source.
    head: usize,
    /// The author's source, unmoved. A span offset maps back into this string.
    source: String,
}

impl Compiled {
    /// Compile `source` into one function of `params`, evaluated once. The
    /// wrapper binds each parameter in the source, in the order given, and
    /// every call passes the argument at the same position.
    ///
    /// # Errors
    /// Returns [`ExprError`] when the source fails to evaluate as a Typst
    /// module: a syntax error, an unbound name, a value of the wrong type.
    pub fn new(source: &str, params: &[&str]) -> Result<Self, ExprError> {
        Self::with_prelude(source, params, "")
    }

    /// [`Compiled::new`], with `prelude` run before the source in the same
    /// body: the `let` lines [`crate::expr::bindings()`] writes, which give every
    /// field its bare name.
    ///
    /// The prelude is wrapper, not author: a diagnostic still counts lines from
    /// the source's own first line.
    ///
    /// # Errors
    /// Returns [`ExprError`] under [`Compiled::new`]'s rules. A prelude that
    /// does not evaluate fails the compile, and one whose names are not
    /// identifiers fails it as a syntax error.
    pub fn with_prelude(source: &str, params: &[&str], prelude: &str) -> Result<Self, ExprError> {
        Self::with_preludes(source, params, "", prelude)
    }

    /// [`Compiled::with_prelude`] split into source the module evaluates once
    /// (`module`, before the function) and source the function runs on every
    /// call (`call`, after the per-call bindings). A filter keeps its
    /// dictionaries, regexes and pure helpers in the module prelude, so no
    /// task call rebuilds them.
    ///
    /// # Errors
    /// Returns [`ExprError`] under [`Compiled::with_prelude`]'s rules.
    pub fn with_preludes(
        source: &str,
        params: &[&str],
        module: &str,
        call: &str,
    ) -> Result<Self, ExprError> {
        let wrapper = Wrapper::around(source, params, module, call);
        let world = synthetic_world(wrapper.text)?;
        let library = world.library().clone();
        let module_source = world
            .source(world.main())
            .map_err(|err| ExprError::at_start(err.to_string()))?;
        let module = evaluate(&world, &library, &module_source)
            .map_err(|diags| placed(&world, &diags, wrapper.head, source))?;
        Ok(Self {
            query: function(&module)?,
            world,
            library,
            head: wrapper.head,
            source: source.to_owned(),
        })
    }

    /// Call the query on `args`, one per parameter, in the order declared.
    /// Every call runs the function value that the compile kept, and no call
    /// parses the source again.
    ///
    /// # Errors
    /// Returns [`ExprError`] when the source raises one: a division by zero, a
    /// value of the wrong type, a `panic()` the author wrote, or an argument
    /// count that does not match the parameters.
    pub fn call(&mut self, args: &[Value]) -> Result<Value, ExprError> {
        let outcome = {
            let mut sink = Sink::new();
            let traced = Traced::default();
            let mut engine = Engine {
                library: &self.library,
                world: (&self.world as &dyn typst::World).track(),
                introspector: Protected::new(EmptyIntrospector.track()),
                traced: traced.track(),
                sink: sink.track_mut(),
                route: Route::default(),
            };
            let none = Context::none();
            self.query
                .call(&mut engine, none.track(), args.iter().cloned())
        };
        outcome.map_err(|diags| placed(&self.world, &diags, self.head, &self.source))
    }
}

/// Every name the Typst standard library binds in its global module, cached
/// once per process. The condition validator accepts these as standard Typst
/// functions, types and methods without keeping its own list.
pub(crate) fn global_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: Vec<String> = synthetic_world(String::new())
            .map(|world| {
                world
                    .library()
                    .global
                    .scope()
                    .iter()
                    .map(|(name, _)| name.as_str().to_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    })
}

/// The eval-only world, with `datetime.today()` reading the pinned clock so
/// `$MINDTAPE_NOW` pins a Typst query too.
struct PinnedWorld(HarvestWorld);

impl typst::World for PinnedWorld {
    fn library(&self) -> &LazyHash<Library> {
        self.0.library()
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.0.book()
    }

    fn main(&self) -> FileId {
        self.0.main()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.0.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.0.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.0.font(index)
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        let (year, month, day) = crate::date::today_ymd();
        Datetime::from_ymd(year, month, day)
    }
}

/// The world the synthetic module evaluates in. Its source is the wrapper,
/// never a file on disk.
fn synthetic_world(text: String) -> Result<PinnedWorld, ExprError> {
    let id = root_file_id(VIRTUAL_PATH).map_err(|err| ExprError::at_start(err.to_string()))?;
    Ok(PinnedWorld(HarvestWorld::with_main_source(
        id,
        PathBuf::new(),
        text,
    )))
}

/// The synthetic module an author's source becomes, and the bytes the
/// wrapper's head adds before that source.
struct Wrapper {
    text: String,
    head: usize,
}

impl Wrapper {
    /// Wrap `source` as a function of `params`, with `module` evaluated before
    /// it, `call` inside it and the source starting on its own line after the
    /// head that `head` measures.
    fn around(source: &str, params: &[&str], module: &str, call: &str) -> Self {
        let mut text = String::with_capacity(module.len() + call.len() + source.len() + 64);
        text.push_str(module);
        if !module.is_empty() && !module.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("#let {QUERY}({}) = {{\n", params.join(", ")));
        text.push_str(call);
        let head = text.len();
        text.push_str(source);
        text.push_str("\n}");
        Self { text, head }
    }
}

/// Evaluate the wrapper into the module that holds [`QUERY`].
fn evaluate(
    world: &PinnedWorld,
    library: &LazyHash<Library>,
    source: &Source,
) -> SourceResult<Module> {
    let mut sink = Sink::new();
    let traced = Traced::default();
    let route = Route::default();
    eval(
        (world as &dyn typst::World).track(),
        library,
        traced.track(),
        sink.track_mut(),
        route.track(),
        source,
    )
}

/// The [`QUERY`] function out of the module that evaluated, or why it has none.
fn function(module: &Module) -> Result<Func, ExprError> {
    let value = module
        .scope()
        .get(QUERY)
        .map(|binding| binding.read().clone())
        .ok_or_else(|| ExprError::at_start(format!("the wrapper defined no `{QUERY}`")))?;
    match value {
        Value::Func(func) => Ok(func),
        other => Err(ExprError::at_start(format!(
            "`{QUERY}` is {}, not a function",
            other.ty()
        ))),
    }
}

/// `diags` as the one [`ExprError`] the author reads: the first diagnostic,
/// because Typst reports a cascade and the first is the one to fix.
fn placed(world: &PinnedWorld, diags: &[SourceDiagnostic], head: usize, source: &str) -> ExprError {
    diags.first().map_or_else(
        || ExprError::at_start("the query failed without a diagnostic".to_owned()),
        |first| {
            let (line, column) = spot(world, first, head, source).unwrap_or((1, 1));
            ExprError {
                message: first.message.as_str().to_owned(),
                hint: first.hints.first().map(|hint| hint.v.as_str().to_owned()),
                line,
                column,
            }
        },
    )
}

/// The 1-based line and column of `diag`'s span inside `source`, or `None` when
/// the span lies outside it: in the wrapper, or in no file at all.
fn spot(
    world: &PinnedWorld,
    diag: &SourceDiagnostic,
    head: usize,
    source: &str,
) -> Option<(usize, usize)> {
    let range = world.range(diag.span)?;
    let offset = range.start.checked_sub(head)?;
    line_column(source, offset)
}

/// The 1-based line and column of byte `offset` in `source`, the column counted
/// in characters.
pub(crate) fn line_column(source: &str, offset: usize) -> Option<(usize, usize)> {
    let before = source.get(..offset)?;
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |index| index + 1);
    Some((line, before.get(start..)?.chars().count() + 1))
}

/// The byte offset of a 1-based `line` and character `column`, or `None` when
/// the place lies outside `source`. The inverse of [`line_column`].
pub(crate) fn byte_offset(source: &str, line: usize, column: usize) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        let newline = source.get(start..)?.find('\n')?;
        start += newline + 1;
    }
    let rest = source.get(start..)?;
    let mut offset = start;
    for (index, ch) in rest.chars().enumerate() {
        if index + 1 == column {
            return Some(offset);
        }
        if ch == '\n' {
            return None;
        }
        offset += ch.len_utf8();
    }
    (rest.chars().count() + 1 == column).then_some(offset)
}

#[cfg(test)]
#[path = "compiled_tests.rs"]
mod tests;
