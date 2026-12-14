//! One `let __mt_view_<n>()` per view a filter reaches, and the `in_view`
//! dispatcher the native source calls.
//!
//! A view's filter may be old-language or native. An old one goes through
//! [`crate::filter::codegen`], exactly as the old engine inlined it. A native
//! one keeps its own text. Either way `in_view("x")` inside a view body
//! becomes the function that holds `x`. That lets the definitions come
//! dependencies-first, and a cycle fails instead of recursing.
//!
//! The rewrite touches config data, not the author's command-line source.
//! A diagnostic in a stored view is load-time. The filter's own line and
//! column stay as written.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::Config;
use crate::filter::Filter;
use crate::filter::FilterError;
use crate::filter::codegen::{self, Dyn};
use crate::filter::typst_source::quoted;

use super::native::{
    ident_end, ident_start, skip_block_comment, skip_line_comment, skip_string, view_function_name,
};
use super::native_scan::Scan;

/// The view functions and dispatcher a filter needs, plus the facts the caller
/// collects from the native views it reached.
pub(crate) struct ViewPlan {
    /// `let __mt_view_<n>() = …` lines, dependencies first, followed by
    /// `let in_view(name) = …`.
    pub(crate) call: String,
    /// Whether a reached native view reads `tasks` or calls `count`.
    pub(crate) reads_tasks: bool,
    /// Whether a reached native view reads the bare `tasks` array.
    pub(crate) uses_tasks: bool,
    /// The native views' scans, for the computed-call collection.
    pub(crate) native_scans: Vec<Scan>,
}

/// Build the view functions `filter` reaches. `dyns` grows with every value an
/// old-language view's generated source reads. The caller's parameter list
/// stays aligned. `parsed` caches each view source's parse, keyed by the text.
/// A listing then scans a stored view once, not once per task.
///
/// # Errors
/// [`FilterError::UnknownView`] for an undeclared name, a malformed native
/// view reference, a view that does not parse, and the cycle refusal.
pub(crate) fn view_functions(
    filter: &Filter,
    config: &Config,
    dyns: &mut Vec<Dyn>,
    parsed: &mut BTreeMap<String, Filter>,
) -> Result<ViewPlan, FilterError> {
    let mut builder = ViewBuilder {
        config,
        dyns,
        parsed,
        functions: Vec::new(),
        done: BTreeSet::new(),
        visiting: BTreeSet::new(),
        reads_tasks: false,
        uses_tasks: false,
        native_scans: Vec::new(),
    };
    for name in filter.view_refs() {
        builder.visit(&name)?;
    }
    Ok(builder.finish())
}

/// The state one depth-first walk of the view graph threads.
struct ViewBuilder<'a> {
    config: &'a Config,
    dyns: &'a mut Vec<Dyn>,
    parsed: &'a mut BTreeMap<String, Filter>,
    functions: Vec<(String, String, String)>,
    done: BTreeSet<String>,
    visiting: BTreeSet<String>,
    reads_tasks: bool,
    uses_tasks: bool,
    native_scans: Vec<Scan>,
}

impl ViewBuilder<'_> {
    fn visit(&mut self, name: &str) -> Result<(), FilterError> {
        if self.done.contains(name) {
            return Ok(());
        }
        if !self.visiting.insert(name.to_owned()) {
            return Err(FilterError::Invalid(format!(
                "view '{name}' is nested too deep; check the views for a cycle"
            )));
        }
        let spec = self
            .config
            .views
            .get(name)
            .ok_or_else(|| FilterError::UnknownView(name.to_owned()))?;
        let filter = if let Some(parsed) = self.parsed.get(&spec.filter) {
            parsed.clone()
        } else {
            let parsed = Filter::parse(&spec.filter)?;
            self.parsed.insert(spec.filter.clone(), parsed.clone());
            parsed
        };
        for dependency in filter.view_refs() {
            self.visit(&dependency)?;
        }
        let body = if let Some(native) = filter.native() {
            if native.scan.view_error {
                return Err(view_call_error());
            }
            self.reads_tasks |= native.scan.reads_tasks();
            self.uses_tasks |= native.scan.uses_tasks();
            self.native_scans.push(native.scan.clone());
            rewrite_view_calls(&native.source, self.config)
        } else {
            let generated =
                codegen::generate_with_dyns(&filter, self.config, std::mem::take(self.dyns))?;
            *self.dyns = generated.dyns;
            generated.source
        };
        self.functions
            .push((name.to_owned(), view_function_name(self.config, name), body));
        self.visiting.remove(name);
        self.done.insert(name.to_owned());
        Ok(())
    }

    fn finish(self) -> ViewPlan {
        let mut call = String::new();
        for (_, function, body) in &self.functions {
            call.push_str("let ");
            call.push_str(function);
            call.push_str("() = {\n");
            call.push_str(body);
            call.push_str("\n}\n");
        }
        call.push_str("let in_view(name) = ");
        for (index, (view, function, _)) in self.functions.iter().enumerate() {
            if index > 0 {
                call.push_str(" else ");
            }
            call.push_str("if name == ");
            call.push_str(&quoted(view));
            call.push_str(" { ");
            call.push_str(function);
            call.push_str("() }");
        }
        if self.functions.is_empty() {
            call.push_str("panic(\"unknown view in filter: \" + name)");
        } else {
            call.push_str(" else { panic(\"unknown view in filter: \" + name) }");
        }
        call.push('\n');
        ViewPlan {
            call,
            reads_tasks: self.reads_tasks,
            uses_tasks: self.uses_tasks,
            native_scans: self.native_scans,
        }
    }
}

/// The refusal a view source's non-literal `in_view` earns, matching the old
/// `single_literal` error.
fn view_call_error() -> FilterError {
    FilterError::call(
        "in_view() takes one view name in double quotes",
        "in_view(\"ready\")",
    )
}

/// Rewrite every `in_view("name")` in `source` to the function that holds the
/// view.
fn rewrite_view_calls(source: &str, config: &Config) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 16);
    let mut index = 0;
    while let Some(&ch) = chars.get(index) {
        if ch == '"' {
            index = copy_span(&chars, index, skip_string(&chars, index), &mut out);
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'/') {
            index = copy_span(&chars, index, skip_line_comment(&chars, index), &mut out);
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'*') {
            index = copy_span(&chars, index, skip_block_comment(&chars, index), &mut out);
            continue;
        }
        if ident_start(ch) {
            let end = ident_end(&chars, index);
            let word: String = chars
                .get(index..end)
                .map_or_else(String::new, |slice| slice.iter().collect());
            if word == "in_view"
                && let Some((name, after)) = literal_view_call(&chars, end)
            {
                out.push_str(&view_function_name(config, &name));
                out.push_str("()");
                index = after;
                continue;
            }
            out.extend(chars.get(index..end).unwrap_or_default());
            index = end;
            continue;
        }
        out.push(ch);
        index += 1;
    }
    out
}

/// Copy `chars[start..end]` to `out` and answer `end`.
fn copy_span(chars: &[char], start: usize, end: usize, out: &mut String) -> usize {
    out.extend(chars.get(start..end).unwrap_or_default());
    end
}

/// Read `("name")` starting after `in_view`, or `None` when the call is not a
/// parenthesised string literal.
fn literal_view_call(chars: &[char], mut index: usize) -> Option<(String, usize)> {
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    if chars.get(index) != Some(&'(') {
        return None;
    }
    index += 1;
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    if chars.get(index) != Some(&'"') {
        return None;
    }
    let start = index + 1;
    let end = skip_string(chars, index);
    let name: String = chars.get(start..end - 1)?.iter().collect();
    index = end;
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    if chars.get(index) != Some(&')') {
        return None;
    }
    Some((name, index + 1))
}

#[cfg(test)]
#[path = "native_view_tests.rs"]
mod tests;
