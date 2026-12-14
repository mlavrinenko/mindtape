//! The Typst prelude a filter query runs before its own source.
//!
//! Every word a project writes is a Typst function here. The generated source
//! reads the task record values: text as `str`, a number as `int` or `float`,
//! a date as `datetime`, a list as `array`, a record as `dict`, and an absent
//! optional as `none`. [`TEXT`] turns any of those back into the text the old
//! walk compared. [`COMPARE`] keeps the old missing-field rule and coercions.
//!
//! The prelude splits into a module section and a call section. The module
//! section holds the dictionaries, the regexes, and the pure helpers. The call
//! section holds the bare field bindings, `status`, and the helpers that read
//! those bindings or `__mt_old`. The caller injects `__mt_old`, `__mt_now`,
//! `__mt_terminal`, `__mt_ready`, `__mt_blocked`, and one `__mt_dyn_<n>` per
//! precomputed value.

use std::sync::Arc;

use crate::config::{Config, DictCase, Dicts};
use crate::filter::typst_source::quoted;

/// The prelude sections that only change with the config. A filter's
/// [`crate::filter::record::Query`] keeps them. A listing then builds them
/// once.
///
/// The module section uses the shared [`Arc`] the config owns as its key. A
/// different compiled dictionary set has a different identity. The call
/// section uses the exact `x-<ns>` and collector names it writes as its key.
#[derive(Default)]
pub(crate) struct Cache {
    module: Option<(Arc<Dicts>, String)>,
    call: Option<(Vec<String>, Vec<String>, String)>,
}

/// The two prelude sections. `module` runs once at compile time: the
/// dictionaries, the regexes and every pure helper. `call` runs inside the
/// query function on every task: the bare field bindings, `status`, and the
/// helpers that read those bindings or `__mt_old`.
pub(crate) struct Prelude {
    pub(crate) module: String,
    pub(crate) call: String,
}

impl Cache {
    /// The prelude source for `config`, reusing the sections that did not
    /// change.
    pub(crate) fn source(&mut self, config: &Config) -> Prelude {
        let shared = config.dict_cache.shared();
        let module = match &self.module {
            Some((cached, text)) if Arc::ptr_eq(cached, &shared) => text.clone(),
            _ => {
                let text = module_source(config);
                self.module = Some((shared, text.clone()));
                text
            }
        };
        let extras: Vec<String> = config
            .tasks
            .fields
            .keys()
            .filter(|name| crate::model::fields::is_extra(name))
            .cloned()
            .collect();
        let derived: Vec<String> = config
            .tasks
            .collectors
            .iter()
            .map(|spec| spec.name.clone())
            .collect();
        let call = match &self.call {
            Some((cached_extras, cached_derived, text))
                if cached_extras == &extras && cached_derived == &derived =>
            {
                text.clone()
            }
            _ => {
                let text = call_source(config);
                self.call = Some((extras, derived, text.clone()));
                text
            }
        };
        Prelude { module, call }
    }
}

/// The module prelude holds the dictionaries, the regexes and every pure
/// helper.
fn module_source(config: &Config) -> String {
    let mut module = String::with_capacity(TEXT.len() + COMPARE.len() + WORDS.len() + 512);
    module.push_str(&add_unsafe());
    module.push_str(&dictionaries(config));
    module.push_str(TEXT);
    module.push_str(COMPARE);
    module.push_str(WORDS);
    // The module prelude is markup, not a code block: each top-level `let`
    // needs its `#` to define a module binding the query closes over.
    let mut markup = String::with_capacity(module.len() + 64);
    for line in module.lines() {
        if line.starts_with("let ") {
            markup.push('#');
        }
        markup.push_str(line);
        markup.push('\n');
    }
    markup
}

/// The call prelude holds the bare field bindings, `status`, and the helpers
/// that read them or `__mt_old`.
fn call_source(config: &Config) -> String {
    let bindings = crate::expr::bindings(config);
    let mut call =
        String::with_capacity(bindings.len() + STATUS.len() + LOCAL.len() + LOCAL_OLD.len() + 64);
    call.push_str(&bindings);
    call.push_str(STATUS);
    call.push_str("let tasks = __mt_tasks\n");
    call.push_str(LOCAL);
    call.push_str(LOCAL_OLD);
    call
}

/// The roots an `old("field")` read refuses: the identity, destination and
/// derived values an add hook cannot know yet. The list is
/// [`crate::rules::typst::ADD_UNSAFE`], so the native and old readers refuse
/// the same names.
fn add_unsafe() -> String {
    let mut text = String::from("let __mt_add_unsafe = (");
    for name in crate::rules::typst::ADD_UNSAFE {
        text.push_str(&quoted(name));
        text.push_str(", ");
    }
    text.push_str(")\n");
    text
}

/// The dictionaries `in_dict()` reads, keyed by the name the call writes. A
/// `fold` dictionary stores its keys folded. A lookup lowers the word first.
fn dictionaries(config: &Config) -> String {
    let mut text = String::from("let __mt_dicts = (\n");
    for (name, dict) in config.compiled_dicts().iter() {
        let case = match dict.case() {
            DictCase::Exact => "exact",
            DictCase::Fold => "fold",
        };
        text.push_str("  ");
        text.push_str(&quoted(name));
        text.push_str(": (case: ");
        text.push_str(&quoted(case));
        text.push_str(", items: (");
        for entry in dict.entries() {
            text.push_str(&quoted(entry));
            text.push_str(": true, ");
        }
        text.push_str(")),\n");
    }
    text.push_str(")\n");
    text
}

/// `status` reads its lifecycle name, so a bare `status == "wip"` still holds,
/// and each dotted part keeps a name of its own.
const STATUS: &str = "\
let __status = task.at(\"status\", default: none)
let status = if __status == none { none } else { __status.at(\"name\", default: none) }
let status_date = if __status == none { none } else { __status.at(\"date\", default: none) }
let status_note = if __status == none { none } else { __status.at(\"note\", default: none) }
let status_index = if __status == none { none } else { __status.at(\"index\", default: none) }
let __mt_status_name(v) = if v == none { none } else {
  let s = v.at(\"status\", default: none)
  if s == none { none } else { s.at(\"name\", default: none) }
}
let __mt_status_part(v, part) = if v == none { none } else {
  let s = v.at(\"status\", default: none)
  if s == none { none } else { s.at(part, default: none) }
}
let __mt_get(v, key) = if v == none or type(v) != dictionary { none } else { v.at(key, default: none) }
let __mt_path(v, keys) = if keys.len() == 0 { v } else if v == none or type(v) != dictionary {
  none
} else {
  __mt_path(v.at(keys.at(0), default: none), keys.slice(1))
}
";

/// Value-to-text and the presence helpers.
const TEXT: &str = r#"
let __mt_and(a, b) = a and b
let __mt_or(a, b) = a or b
let __mt_not(a) = not a
// A dictionary folds ASCII only, like its compiled entries.
let __mt_ascii_lower(text) = {
  let out = ""
  for c in text {
    out = out + if c >= "A" and c <= "Z" { lower(c) } else { c }
  }
  out
}
let __mt_text(v) = if v == none { none } else if type(v) == str { v } else if type(v) == int {
  str(v)
} else if type(v) == float {
  if v == float(int(v)) { str(int(v)) } else { str(v) }
} else if type(v) == bool {
  if v { "true" } else { "false" }
} else if type(v) == datetime {
  if v.hour() == none {
    v.display("[year]-[month padding:zero]-[day padding:zero]")
  } else {
    v.display("[year]-[month padding:zero]-[day padding:zero]T[hour padding:zero]:[minute padding:zero]:[second padding:zero]")
  }
} else {
  none
}
let __mt_num_text(v) = __mt_text(v)
let __mt_date_re = regex("^(([0-9]{4})-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01]))(?:[T ](?:[01][0-9]|2[0-3]):[0-5][0-9](?::[0-5][0-9](?:\\.[0-9]+)?)?(?:[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])?)?$")
let __mt_number_re = regex("^[+-]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)([eE][+-]?[0-9]+)?$")
let __mt_word_trim_re = regex("[^\\p{L}\\p{N}]")
let __mt_days_in_month(y, m) = if m == 2 {
  if calc.rem(y, 4) == 0 and (calc.rem(y, 100) != 0 or calc.rem(y, 400) == 0) {
    29
  } else {
    28
  }
} else if m == 4 or m == 6 or m == 9 or m == 11 {
  30
} else {
  31
}
let __mt_date_valid(caps) = {
  let y = int(caps.at(1))
  let m = int(caps.at(2))
  let d = int(caps.at(3))
  d >= 1 and d <= __mt_days_in_month(y, m)
}
let __mt_date_part(text) = {
  let m = text.match(__mt_date_re)
  if m == none or not __mt_date_valid(m.at("captures")) {
    text
  } else {
    m.at("captures").at(0)
  }
}
let __mt_datetime_align(text) = {
  let m = text.match(__mt_date_re)
  if m != none and m.at("captures").at(0) == text and __mt_date_valid(m.at("captures")) {
    text + "T00:00:00"
  } else {
    text
  }
}
let __mt_present(v) = v != none
let __mt_present_collection(v) = type(v) == array and v.len() > 0
let __mt_present_estimate(v) = type(v) == dictionary and v.len() > 0
let __mt_tags_text_of(v) = v.at("tags", default: ()).join(" ")
"#;

/// The helpers that read the per-call bindings: the bare `tags` and `links`
/// arrays, and `__mt_old`. Those bindings exist only inside the query function.
const LOCAL: &str = r#"
let __mt_has_tag(tag) = tags.contains(tag)
let __mt_tags_text() = tags.join(" ")
let __mt_has_link(kind) = links.any(l => l.at("kind", default: none) == kind)
"#;

/// The comparison helpers keep the walk's ordering, coercion and missing rule.
const COMPARE: &str = r#"
let __mt_ord(op, a, b) = if op == "==" {
  a == b
} else if op == "!=" {
  a != b
} else if op == "<" {
  a < b
} else if op == ">" {
  a > b
} else if op == "<=" {
  a <= b
} else {
  a >= b
}
let __mt_is_number(text) = text.match(__mt_number_re) != none
let __mt_cmp_num_lit(op, v, lit) = if __mt_is_number(lit) {
  __mt_ord(op, v, float(lit))
} else {
  __mt_ord(op, __mt_num_text(v), lit)
}
let __mt_cmp_bool(op, v, lit) = if lit == "true" {
  __mt_ord(op, v, true)
} else if lit == "false" {
  __mt_ord(op, v, false)
} else {
  op == "!="
}
let __mt_cmp_lit(op, v, lit, atom) = {
  let l = if atom == "date" { __mt_date_part(lit) } else if atom == "datetime" { __mt_datetime_align(lit) } else { lit }
  if v == none or type(v) == array { op == "!=" }
  else if type(v) == dictionary { op == "!=" }
  else if type(v) == bool { __mt_cmp_bool(op, v, l) }
  else if type(v) == int or type(v) == float { __mt_cmp_num_lit(op, v, l) }
  else if type(v) == datetime { __mt_ord(op, __mt_text(v), l) }
  else if type(v) == str { __mt_ord(op, v, l) }
  else { op == "!=" }
}
let __mt_cmp_lit_named(op, v, lit, atom, name) = if type(v) == dictionary {
  panic("'" + name + "' holds a dict; test it with has(), as in has(" + name + ", \"key\")")
} else {
  __mt_cmp_lit(op, v, lit, atom)
}
let __mt_cmp_values(op, a, b) = if a == none or b == none or type(a) == array or type(b) == array or type(a) == dictionary or type(b) == dictionary {
  op == "!="
} else if type(a) == int or type(a) == float {
  if type(b) == int or type(b) == float { __mt_ord(op, a, b) }
  else if type(b) == str { __mt_cmp_num_lit(op, a, b) }
  else if type(b) == datetime { __mt_cmp_num_lit(op, a, __mt_text(b)) }
  else { op == "!=" }
} else if type(a) == bool {
  if type(b) == bool { __mt_ord(op, a, b) }
  else if type(b) == str { __mt_cmp_bool(op, a, b) }
  else { op == "!=" }
} else if type(a) == datetime {
  if type(b) == datetime { __mt_ord(op, __mt_text(a), __mt_text(b)) }
  else if type(b) == str { __mt_ord(op, __mt_text(a), b) }
  else if type(b) == int or type(b) == float { __mt_ord(op, __mt_text(a), __mt_num_text(b)) }
  else { op == "!=" }
} else if type(a) == str {
  if type(b) == str { __mt_ord(op, a, b) }
  else if type(b) == datetime { __mt_ord(op, a, __mt_text(b)) }
  else if type(b) == bool { __mt_cmp_bool(op, b, a) }
  else if type(b) == int or type(b) == float { __mt_ord(op, a, __mt_num_text(b)) }
  else { op == "!=" }
} else {
  op == "!="
}
let __mt_cmp_values_named(op, a, b, aname, bname) = if type(a) == dictionary {
  panic("'" + aname + "' holds a dict; test it with has(), as in has(" + aname + ", \"key\")")
} else if type(b) == dictionary {
  panic("'" + bname + "' holds a dict; test it with has(), as in has(" + bname + ", \"key\")")
} else {
  __mt_cmp_values(op, a, b)
}
"#;

/// The words cover presence, membership, text, dates, staleness, `old` and
/// the precomputed values the caller injects.
const WORDS: &str = r#"
let __mt_has_value(v, needle, atom) = if type(v) == dictionary {
  v.keys().contains(needle)
} else if type(v) == array {
  v.any(item => __mt_cmp_lit("==", item, needle, none))
} else {
  __mt_cmp_lit("==", v, needle, atom)
}
let __mt_contains_one(v, needle) = if type(v) == str {
  lower(v).contains(needle)
} else if type(v) == int or type(v) == float {
  __mt_num_text(v).contains(needle)
} else if type(v) == datetime {
  lower(__mt_text(v)).contains(needle)
} else {
  false
}
let __mt_contains(needle, values) = {
  let n = lower(needle)
  values.any(v => __mt_contains_one(v, n))
}
let __mt_starts_with(needle, v, name) = if v == none {
  false
} else if type(v) == str or type(v) == datetime {
  lower(__mt_text(v)).starts-with(lower(needle))
} else {
  panic("starts_with() reads text, and '" + name + "' is not text")
}
let __mt_text_arg(v, name) = if v == none or type(v) == array {
  none
} else if type(v) == dictionary {
  panic("'" + name + "' holds a dict; test it with has(), as in has(" + name + ", \"key\")")
} else if type(v) == str {
  v
} else if type(v) == datetime {
  __mt_text(v)
} else if type(v) == int or type(v) == float {
  panic("'" + name + "' is a number; word(), matches() and in_dict() read text fields")
} else if type(v) == bool {
  panic("'" + name + "' is a boolean; word(), matches() and in_dict() read text fields")
} else {
  none
}
let __mt_matches(v, pattern, name) = {
  let text = __mt_text_arg(v, name)
  if text == none { false } else { text.match(regex(pattern)) != none }
}
let __mt_in_dict(name, v, field) = {
  let text = __mt_text_arg(v, field)
  if text == none { false } else {
    let d = __mt_dicts.at(name, default: none)
    if d == none { false }
    else if d.at("case") == "fold" { d.at("items").keys().contains(__mt_ascii_lower(text)) }
    else { d.at("items").keys().contains(text) }
  }
}
let __mt_word(v, n, name) = {
  let text = __mt_text_arg(v, name)
  if text == none { none } else {
    let words = text.split()
    if n > words.len() { none } else {
      let w = words.at(n - 1).trim(__mt_word_trim_re)
      if w == "" { none } else { w }
    }
  }
}
let __mt_len(v) = if v == none { 0 } else if type(v) == array { v.len() } else {
  panic("len() reads a list field")
}
let __mt_date(v) = if v == none { none } else if type(v) == datetime {
  v.display("[year]-[month padding:zero]-[day padding:zero]")
} else if type(v) == str {
  let m = v.match(__mt_date_re)
  if m == none or not __mt_date_valid(m.at("captures")) { panic("date() reads a date or a timestamp, not '" + v + "'") } else { m.at("captures").at(0) }
} else {
  panic("date() reads a date or a timestamp")
}
let __mt_stale(reviewed, status_date, threshold) = {
  let r = __mt_text(reviewed)
  let s = __mt_text(status_date)
  if r != none { r < threshold } else if s != none { s < threshold } else { true }
}
"#;

/// The old-draft readers. They are per call because `__mt_old` is a parameter.
const LOCAL_OLD: &str = r#"
let __mt_old_value(field) = {
  let root = field.split(regex("[.\\[]")).first(default: "")
  if root in __mt_add_unsafe {
    panic("old(\"" + field + "\") reads a value the add cannot know until the task is filed")
  } else if __mt_old == none {
    panic("old() reads the draft before the add hooks, and only an [[on.add]] when has one")
  } else if field == "status" or field == "status.name" {
    __mt_status_name(__mt_old)
  } else if field == "status.date" {
    __mt_status_part(__mt_old, "date")
  } else if field == "status.note" {
    __mt_status_part(__mt_old, "note")
  } else if field == "status.index" {
    __mt_status_part(__mt_old, "index")
  } else if field == "tags" {
    __mt_tags_text_of(__mt_old)
  } else {
    let parts = field.split(".")
    if parts.len() == 1 {
      __mt_old.at(field, default: none)
    } else {
      __mt_path(__mt_old.at(parts.at(0), default: none), parts.slice(1))
    }
  }
}
let __mt_old_text(field) = {
  let v = __mt_old_value(field)
  if v == none or type(v) == array or type(v) == dictionary { none }
  else if type(v) == str or type(v) == datetime { __mt_text(v) }
  else if type(v) == bool { panic("old() reads a boolean here; word(), matches() and in_dict() read text fields") }
  else { panic("old() reads a number here; word(), matches() and in_dict() read text fields") }
}
let __mt_exists() = panic("'exists' reads a commit state, and only a task-scope commit rule has one")
"#;

#[cfg(test)]
#[path = "prelude_tests.rs"]
mod tests;
