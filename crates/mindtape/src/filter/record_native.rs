//! Assembling the one compiled query: the word prelude, the view functions,
//! the computed values and the source that calls them.
//!
//! An old-language filter still gets its Typst from [`codegen`]. A native
//! filter keeps the author's own text. Both compile with the same module and
//! call preludes, so a diagnostic inside the author's text subtracts the same
//! head and reports the author's line and column.
//!
//! # Order
//!
//! Typst resolves a closure's free names at its definition. The call prelude
//! uses this order. First the old bindings, the native words, and the
//! computed-call dispatchers. Then the view functions, each dependency named
//! first. Then the `in_view` dispatcher, and finally the author's source.
//! A view body never calls `in_view` itself. Its references become the
//! function names, which keeps the graph acyclic and the definition order
//! linear.

use crate::config::Config;
use crate::filter::Filter;
use crate::filter::FilterError;
use crate::filter::codegen::{self, Dyn};
use crate::filter::native;
use crate::filter::native_scan::Scan;

/// Everything [`crate::filter::record::Query`] needs to compile and call the
/// query, besides the prelude's module section.
pub(super) struct Prepared {
    /// The source the query function returns: the generated old-language
    /// text, or the author's own Typst.
    pub(super) source: String,
    /// The call prelude, after the old bindings section.
    pub(super) call: String,
    /// The precomputed values, in parameter order.
    pub(super) dyns: Vec<Dyn>,
    /// Whether the query reads the loaded set. A call passes it when set.
    pub(super) reads_tasks: bool,
    /// Whether the query or a native view reads the bare `tasks` array.
    pub(super) uses_tasks: bool,
    /// Whether the query or a native view reads `exists`.
    pub(super) reads_exists: bool,
}

/// Build the query for `filter` under `config`, with `call` the prelude's
/// bindings section.
///
/// # Errors
/// A view the config does not declare, a view cycle, a native call with an
/// argument this engine cannot precompute, and every refusal generation
/// raises.
pub(super) fn prepare(
    filter: &Filter,
    config: &Config,
    call: String,
    parsed_views: &mut std::collections::BTreeMap<String, Filter>,
) -> Result<Prepared, FilterError> {
    let mut dyns: Vec<Dyn> = Vec::new();
    let views = native::view_functions(filter, config, &mut dyns, parsed_views)?;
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
    let base = dyns.len();
    dyns.extend(native::values(&calls));

    let mut call = call;
    call.push_str(&native::words(
        config,
        main.is_some() || !views.native_scans.is_empty(),
    ));
    call.push_str(&native::dynamic_dispatch(&calls, base));
    call.push_str(&views.call);

    let source = if let Some(native) = main {
        native.source.clone()
    } else {
        let generated = codegen::generate_with_dyns(filter, config, dyns)?;
        dyns = generated.dyns;
        generated.source
    };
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
