//! The native dialect's prelude words and the dispatchers for the values only
//! Rust can compute.
//!
//! The words keep every helper the old language had until the retirement task
//! deletes them. They add the record itself: `task`, `tasks`, a `status`
//! dictionary, the bare `terminal` / `ready` / `blocked` booleans, and `count`
//! over the loaded set. `now()` is the caller's local instant. `date()`
//! truncates a `datetime` to its day, since Typst will not order a date
//! against an instant.
//!
//! `changed()`, `touches()` and `count_paths()` need git or a derived field
//! name, which pure Typst cannot read. [`dynamics`] collects their literal
//! arguments into [`Dyn`] values. [`dynamic_dispatch`] writes a function that
//! picks the value matching the author's call. It also writes `__mt_extra`,
//! which picks the dictionary property or record leaf the rewriter spelled
//! there from an `x-<ns>` path.

use std::collections::BTreeMap;

use crate::config::Config;
use crate::filter::FilterError;
use crate::filter::codegen::Dyn;
use crate::filter::typst_source::quoted;

use super::native_scan::{DynCall, Scan};

/// The prelude lines a native source reads. `__mt_today` and `__mt_now_stamp`
/// are the caller's local midnight and instant. `__mt_tasks` is `none` when no
/// loaded set exists. `bind_dicts` writes one array per dictionary. An
/// old-language source keeps its field bindings untouched.
pub(crate) fn words(config: &Config, bind_dicts: bool) -> String {
    let mut defaults = String::from("(");
    for name in crate::filter::predicates::default_contains_fields(config) {
        defaults.push_str(&name);
        defaults.push_str(", ");
    }
    defaults.push(')');
    let mut out = String::with_capacity(3_600);
    if bind_dicts {
        out.push_str(&dictionary_bindings(config));
    }
    out.push_str(WORDS_HEAD);
    out.push_str(
        "let contains(needle, ..fields) = {\n  if fields.named().len() > 0 { panic(\"contains() takes its fields positionally\") }\n  let values = if fields.pos().len() == 0 { ",
    );
    out.push_str(&defaults);
    out.push_str(
        " } else { fields.pos() }\n  __mt_contains(needle, values.map(__mt_native_text))\n}\n",
    );
    out.push_str(WORDS_TAIL);
    out
}

/// One array binding per compiled dictionary, under the dictionary's name.
/// A `fold` dictionary stores its entries lowercased. A source spells the
/// fold as `lower(word) in verbs`. An `exact` dictionary keeps the entries as
/// written. A name Typst cannot read as an identifier has no binding. A name
/// a record binding or prelude word already spells keeps the earlier meaning.
fn dictionary_bindings(config: &Config) -> String {
    let mut out = String::new();
    for (name, dict) in config.compiled_dicts().iter() {
        if !bindable(config, name) {
            continue;
        }
        out.push_str("let ");
        out.push_str(name);
        out.push_str(" = (");
        for entry in dict.entries() {
            out.push_str(&quoted(entry));
            out.push_str(", ");
        }
        out.push_str(")\n");
    }
    out
}

/// The prelude words and record bindings a dictionary name may not shadow.
const RESERVED: &str = "status status_date status_note status_index tasks \
     terminal ready blocked exists has miss has_tag has_link contains \
     starts_with matches in_dict word len now date ago stale old count \
     changed touches count_paths in_view";

/// Whether `name` can stand on the left of a `let`. Typst's parser decides.
/// A record binding or prelude word reserves its name.
fn bindable(config: &Config, name: &str) -> bool {
    if name.starts_with("__mt_") || RESERVED.split_whitespace().any(|word| word == name) {
        return false;
    }
    if crate::expr::record_keys(config).contains(&name) {
        return false;
    }
    let (errors, _warnings) =
        typst_syntax::parse_code(&format!("let {name} = none")).errors_and_warnings();
    errors.is_empty()
}

/// The words before `contains`, whose default haystack comes from the config.
const WORDS_HEAD: &str = r#"
let terminal = __mt_terminal
let ready = __mt_ready
let blocked = __mt_blocked
let exists = __mt_exists_state
let status = task.at("status", default: none)
let __mt_native_present(v) = if v == none { false } else if type(v) == array or type(v) == dictionary {
  v.len() > 0
} else { true }
let __mt_native_member(v, needle) = if v == none { false } else if type(v) == dictionary {
  v.keys().contains(needle)
} else if type(v) == array { v.any(item => item == needle) } else { v == needle }
let __mt_native_text(v) = if type(v) == array { v.join(" ") } else { v }
let has(value, ..needle) = {
  if needle.named().len() > 0 { panic("has() takes a field and an optional value") }
  if needle.pos().len() > 1 { panic("has() takes a field and an optional value") }
  if needle.pos().len() == 0 { __mt_native_present(value) } else {
    __mt_native_member(value, needle.pos().at(0))
  }
}
let miss(value) = not (has(value))
let has_tag(tag) = tags.contains(tag)
let has_link(kind) = links.any(l => l.at("kind", default: none) == kind)
"#;

/// The words after `contains`.
const WORDS_TAIL: &str = r#"
let starts_with(needle, value) = __mt_starts_with(needle, __mt_native_text(value), "the value")
let matches(value, pattern) = __mt_matches(__mt_native_text(value), pattern, "the value")
let in_dict(name, value) = __mt_in_dict(name, __mt_native_text(value), "the value")
let word(value, n) = __mt_word(__mt_native_text(value), n, "the value")
let len(value) = __mt_len(value)
let now() = __mt_now_stamp
let date(value) = if value == none { none } else if type(value) == datetime {
  if value.hour() == none { value } else {
    datetime(year: value.year(), month: value.month(), day: value.day())
  }
} else { __mt_date(value) }
let __mt_native_ago(spec) = {
  let parts = spec.split()
  if parts.len() != 2 { panic("ago() takes a duration like \"1 day\" or \"3 hours\", not '" + spec + "'") }
  let n = int(parts.at(0))
  let unit = parts.at(1)
  let clock = unit.starts-with("hour") or unit.starts-with("minute") or unit.starts-with("second")
  let span = if unit.starts-with("second") { duration(seconds: n) }
    else if unit.starts-with("minute") { duration(minutes: n) }
    else if unit.starts-with("hour") { duration(hours: n) }
    else if unit.starts-with("day") { duration(days: n) }
    else if unit.starts-with("week") { duration(weeks: n) }
    else { panic("ago() takes a duration like \"1 day\" or \"3 hours\", not '" + spec + "'") }
  let then = if clock { __mt_now_stamp - span } else { __mt_today - span }
  if then.hour() == none {
    datetime(year: then.year(), month: then.month(), day: then.day(), hour: 0, minute: 0, second: 0)
  } else { then }
}
let ago(spec) = __mt_native_ago(spec)
let stale(days) = {
  if type(days) != int { panic("stale() takes a whole number of days, not '" + str(days) + "'") }
  let threshold = __mt_today - duration(days: days)
  __mt_stale(reviewed, __mt_get(status, "date"), threshold.display("[year]-[month padding:zero]-[day padding:zero]"))
}
let old(field) = __mt_old_value(field)
let count(predicate) = if __mt_tasks == none {
  panic("count() reads every task, and this expression sees only one")
} else { __mt_tasks.filter(predicate).len() }
"#;

/// The unique literal calls across `scans`, in first-seen order.
///
/// # Errors
/// A call with a non-literal argument. Also two `count_paths()` calls over
/// different fields with the same path sets, which would share one runtime
/// branch.
pub(crate) fn dynamics(scans: &[&Scan]) -> Result<Vec<DynCall>, FilterError> {
    let mut calls: Vec<DynCall> = Vec::new();
    for scan in scans {
        if let Some((problem, example)) = &scan.dyn_error {
            return Err(FilterError::call(problem.clone(), example));
        }
        for call in &scan.dyn_calls {
            if !calls.contains(call) {
                calls.push(call.clone());
            }
        }
    }
    let mut fields: BTreeMap<Vec<String>, String> = BTreeMap::new();
    for call in &calls {
        if let DynCall::CountPaths { field, sets } = call {
            if let Some(known) = fields.get(sets)
                && known != field
            {
                return Err(FilterError::call(
                    "count_paths() over two fields with the same path sets cannot share one query",
                    "count_paths(derived.changes, \"@source\")",
                ));
            }
            fields.insert(sets.clone(), field.clone());
        }
    }
    Ok(calls)
}

/// The [`Dyn`] value behind each call from [`dynamics`], in order.
pub(crate) fn values(calls: &[DynCall]) -> Vec<Dyn> {
    calls
        .iter()
        .map(|call| match call {
            DynCall::Changed { states, globs } => Dyn::NativeChanged {
                states: states.clone(),
                globs: globs.clone(),
            },
            DynCall::Touches { path } => Dyn::NativeTouches(path.clone()),
            DynCall::CountPaths { field, sets } => Dyn::NativeCountPaths {
                field: field.clone(),
                sets: sets.clone(),
            },
            DynCall::DictField { name } => Dyn::DictField(name.clone()),
        })
        .collect()
}

/// The `changed`, `touches`, `count_paths` and `__mt_extra` functions, each
/// picking the value `base + index` that the author's same literal call names.
pub(crate) fn dynamic_dispatch(calls: &[DynCall], base: usize) -> String {
    let mut out = String::new();
    let specs: [(Dispatcher<'_>, Condition); 4] = [
        (
            Dispatcher {
                signature: "changed(states, ..globs)",
                refusal: "changed() reads arguments this query did not precompute",
            },
            changed_condition,
        ),
        (
            Dispatcher {
                signature: "touches(path)",
                refusal: "touches() reads a path this query did not precompute",
            },
            touches_condition,
        ),
        (
            Dispatcher {
                signature: "count_paths(value, ..sets)",
                refusal: "count_paths() reads path sets this query did not precompute",
            },
            count_paths_condition,
        ),
        (
            Dispatcher {
                signature: "__mt_extra(name)",
                refusal: "a dictionary leaf this query did not precompute",
            },
            extra_condition,
        ),
    ];
    for (spec, condition) in specs {
        push_dispatch(&mut out, spec, calls, base, condition);
    }
    out
}

/// The branch `changed()` takes for one precomputed call.
fn changed_condition(call: &DynCall) -> Option<String> {
    let DynCall::Changed { states, globs } = call else {
        return None;
    };
    let mut condition = format!("states == {}", quoted(states));
    condition.push_str(" and globs.pos() == ");
    condition.push_str(&tuple(globs));
    Some(condition)
}

/// The branch `touches()` takes for one precomputed call.
fn touches_condition(call: &DynCall) -> Option<String> {
    let DynCall::Touches { path } = call else {
        return None;
    };
    Some(format!("path == {}", quoted(path)))
}

/// The branch `count_paths()` takes for one precomputed call.
fn count_paths_condition(call: &DynCall) -> Option<String> {
    let DynCall::CountPaths { sets, .. } = call else {
        return None;
    };
    Some(format!("sets.pos() == {}", tuple(sets)))
}

/// The branch `__mt_extra()` takes for one `x-<ns>` path.
fn extra_condition(call: &DynCall) -> Option<String> {
    let DynCall::DictField { name } = call else {
        return None;
    };
    Some(format!("name == {}", quoted(name)))
}

/// A condition that picks one precomputed call's branch.
type Condition = fn(&DynCall) -> Option<String>;

/// The name and refusal of one dispatcher function.
#[derive(Clone, Copy)]
struct Dispatcher<'a> {
    signature: &'a str,
    refusal: &'a str,
}

/// One dispatcher: `let signature = if … { __mt_dyn_n } else … { panic(…) }`.
fn push_dispatch(
    out: &mut String,
    spec: Dispatcher<'_>,
    calls: &[DynCall],
    base: usize,
    condition: fn(&DynCall) -> Option<String>,
) {
    out.push_str("let ");
    out.push_str(spec.signature);
    out.push_str(" = ");
    let mut branched = false;
    for (index, call) in calls.iter().enumerate() {
        let Some(condition) = condition(call) else {
            continue;
        };
        if branched {
            out.push_str(" else ");
        }
        out.push_str("if ");
        out.push_str(&condition);
        out.push_str(" { __mt_dyn_");
        out.push_str(&(base + index).to_string());
        out.push_str(" }");
        branched = true;
    }
    if branched {
        out.push_str(" else { panic(");
        out.push_str(&quoted(spec.refusal));
        out.push_str(") }");
    } else {
        out.push_str("panic(");
        out.push_str(&quoted(spec.refusal));
        out.push(')');
    }
    out.push('\n');
}

/// A list as the Typst tuple literal the dispatcher compares against.
fn tuple(items: &[String]) -> String {
    let mut out = String::from("(");
    for item in items {
        out.push_str(&quoted(item));
        out.push_str(", ");
    }
    out.push(')');
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::words;
    use crate::parse_config;

    /// A dictionary's entries bind as an array under its own name, folded or
    /// exact. A reserved word, a record binding and a name Typst cannot read
    /// as an identifier keep their earlier meaning instead.
    #[test]
    fn dictionary_bindings_keep_the_case_and_skip_shadowing_names() {
        let config = parse_config(
            "[dicts.verbs]\nvalues = [\"Add\", \"wire\"]\n\n\
             [dicts.strict]\nvalues = [\"Add\"]\ncase = \"exact\"\n\n\
             [dicts.word]\nvalues = [\"x\"]\n\n\
             [dicts.title]\nvalues = [\"x\"]\n\n\
             [dicts.\"two words\"]\nvalues = [\"x\"]\n\n\
             [dicts.__mt_private]\nvalues = [\"x\"]\n",
        )
        .unwrap();
        let text = words(&config, true);
        assert!(text.contains("let verbs = (\"add\", \"wire\", )"), "{text}");
        assert!(text.contains("let strict = (\"Add\", )"), "{text}");
        for skipped in [
            "let word =",
            "let title =",
            "let two words =",
            "let __mt_private =",
        ] {
            assert!(!text.contains(skipped), "{skipped}: {text}");
        }
        assert!(!words(&config, false).contains("let verbs ="));
    }
}
