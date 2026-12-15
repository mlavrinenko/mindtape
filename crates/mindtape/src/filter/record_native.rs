//! Assembling the one compiled query: the word prelude, the view functions,
//! the computed values and the author's source that calls them.
//!
//! The author's own text runs unchanged. It compiles with the same module and
//! call preludes, so a diagnostic inside the author's text subtracts the same
//! head and reports the author's line and column.
//!
//! # Order
//!
//! Typst resolves a closure's free names at its definition. The call prelude
//! uses this order. First the field bindings, the words and the computed-call
//! dispatchers. Then the view functions, each dependency named first. Then the
//! `in_view` dispatcher, and finally the author's source. A view body never
//! calls `in_view` itself. Its references become the function names, which
//! keeps the graph acyclic and the definition order linear.

use crate::config::Config;
use crate::filter::Filter;
use crate::filter::FilterError;
use crate::filter::native;
use crate::filter::native_scan::Scan;

/// A value the caller computes on its own and passes as one parameter.
#[derive(Clone)]
pub(crate) enum Dyn {
    /// A property a dictionary item carries, which only the task's item can
    /// answer (`x-assignee.kind`).
    DictField(String),
    /// A `changed("…")` call with literal arguments.
    NativeChanged {
        /// The git states to read.
        states: String,
        /// The include and `!`-exclude globs.
        globs: Vec<String>,
    },
    /// A `touches("path")` call.
    NativeTouches(String),
    /// A `count_paths(field, "set"…)` call.
    NativeCountPaths {
        /// The `[path]` derived field, as written.
        field: String,
        /// The path sets to count in.
        sets: Vec<String>,
    },
}

/// Everything [`crate::filter::record::Query`] needs to compile and call the
/// query, besides the prelude's module section.
pub(super) struct Prepared {
    /// The source the query function returns: the author's own Typst.
    pub(super) source: String,
    /// The call prelude, after the field bindings section.
    pub(super) call: String,
    /// The precomputed values, in parameter order.
    pub(super) dyns: Vec<Dyn>,
    /// Whether the query reads the loaded set. A call passes it when set.
    pub(super) reads_tasks: bool,
    /// Whether the query reads the bare `tasks` array, which has no answer
    /// without a loaded set.
    pub(super) uses_tasks: bool,
    /// Whether the query or a native view reads `exists`.
    pub(super) reads_exists: bool,
}

/// Build the query for `filter` under `config`, with `call` the prelude's
/// bindings section.
///
/// # Errors
/// A view the config does not declare, a view cycle, a call with an argument
/// this engine cannot precompute, and every refusal preparation raises.
pub(super) fn prepare(
    filter: &Filter,
    config: &Config,
    call: String,
    parsed_views: &mut std::collections::BTreeMap<String, Filter>,
) -> Result<Prepared, FilterError> {
    let views = native::view_functions(filter, config, parsed_views)?;
    let main = filter.native();
    if main.is_some_and(|native| native.scan.view_error) {
        return Err(FilterError::call(
            "in_view() takes one view name in double quotes",
            "in_view(\"ready\")",
        ));
    }
    let mut scans: Vec<&Scan> = Vec::with_capacity(views.native_scans.len() + 1);
    if let Some(native) = main {
        scans.push(&native.scan);
    }
    scans.extend(views.native_scans.iter());
    let calls = native::dynamics(&scans)?;
    let dyns = native::values(&calls);

    let mut call = call;
    call.push_str(&native::words(config));
    call.push_str(&native::dynamic_dispatch(&calls));
    call.push_str(&views.call);

    let source = main.map_or_else(|| "true".to_owned(), |native| native.source.clone());
    let reads_exists = main.is_some_and(|native| native.scan.reads_exists)
        || views.native_scans.iter().any(|scan| scan.reads_exists);
    Ok(Prepared {
        source,
        call,
        dyns,
        reads_tasks: main.is_some_and(|native| native.scan.reads_tasks()) || views.reads_tasks,
        uses_tasks: main.is_some_and(|native| native.scan.uses_tasks()) || views.uses_tasks,
        reads_exists,
    })
}
