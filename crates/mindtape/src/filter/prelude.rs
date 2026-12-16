//! The Typst prelude a filter query runs before its own source.
//!
//! The task record binds its fields as bare names. This prelude adds the
//! helpers those bindings and the language's words read: text conversion, date
//! parsing and staleness, comparison helpers, and the `old()` draft reader.
//! Values keep their Typst shapes: text as `str`, a number as `int` or `float`,
//! a date as `datetime`, a list as `array`, a record as `dict`, and an absent
//! optional as `none`. [`TEXT`] turns a value into the text a comparison reads.
//! [`COMPARE`] supplies the ordering, coercion and missing-field rules.
//!
//! The prelude splits into a module section and a call section. The module
//! section holds the regexes and the pure helpers. The call section holds the
//! bare field bindings, the status helpers, `tasks`, and the helpers that read
//! those bindings or `__mt_old`. The caller injects the task record, the loaded
//! set, the pre-hook draft, `now()`, the readiness predicates, the commit state,
//! the local day and instant, and one `__mt_dyn_<n>` per precomputed value.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use typst_syntax::{SyntaxKind, SyntaxNode};

use crate::config::{Config, Dicts, FieldConfig, Legend, Shape};
use crate::filter::typst_source::quoted;

/// A filter owns its source. Compare the other inputs before generating any
/// Typst. Include both the shapes `check_declared` validates and the legend
/// the cached `tasks` array uses.
pub(super) struct Key {
    dicts: Arc<Dicts>,
    fields: BTreeMap<String, FieldConfig>,
    derived: Vec<(String, Shape)>,
    units: Vec<String>,
    views: Vec<(String, String)>,
    legend: Legend,
    root: PathBuf,
}

impl Key {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            dicts: config.dict_cache.shared(),
            fields: config.tasks.fields.clone(),
            derived: derived(config)
                .map(|(name, shape)| (name.clone(), shape.clone()))
                .collect(),
            units: config.tasks.estimate.units.clone(),
            views: views(config)
                .map(|(name, body)| (name.clone(), body.clone()))
                .collect(),
            legend: config.tasks.status.clone(),
            root: config.git.root().to_owned(),
        }
    }

    pub(super) fn matches(&self, config: &Config) -> bool {
        Arc::ptr_eq(&self.dicts, &config.dict_cache.shared())
            && self.root == config.git.root()
            && self.fields == config.tasks.fields
            && self.legend == config.tasks.status
            && self.units == config.tasks.estimate.units
            && self
                .derived
                .iter()
                .map(|(name, shape)| (name, shape))
                .eq(derived(config))
            && self
                .views
                .iter()
                .map(|(name, body)| (name, body))
                .eq(views(config))
    }
}

fn derived(config: &Config) -> impl Iterator<Item = (&String, &Shape)> {
    config
        .tasks
        .collectors
        .iter()
        .map(|spec| (&spec.name, &spec.returns))
}

fn views(config: &Config) -> impl Iterator<Item = (&String, &String)> {
    config.views.iter().map(|(name, spec)| (name, &spec.filter))
}

pub(super) struct Prelude {
    pub(super) module: String,
    pub(super) call: String,
    pub(super) inputs: Inputs,
}

/// An identifier in a local binding or member name can keep an extra input.
/// Missing a read would change the answer, so prefer that conservative choice.
#[derive(Default)]
pub(super) struct Inputs {
    names: BTreeSet<String>,
    whole_task: bool,
}

impl Inputs {
    pub(super) fn reads(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub(super) fn field(&self, name: &str) -> bool {
        self.whole_task || self.reads(name)
    }

    fn collect(&mut self, node: &SyntaxNode) {
        if matches!(node.kind(), SyntaxKind::Ident | SyntaxKind::MathIdent) {
            self.names.insert(node.leaf_text().to_string());
        }
        for child in node.children() {
            self.collect(child);
        }
    }

    /// Only generated declarations start with `let` in column one. Walk them
    /// backwards: each selected declaration may read earlier bindings. Never
    /// split a user's source or a view body, which can contain arbitrary Typst.
    fn select(&mut self, generated: &str, prefix: &str) -> String {
        let mut selected = Vec::new();
        for declaration in generated.rsplit("\nlet ") {
            let name = declaration.split([' ', '(']).next().unwrap_or_default();
            if self.reads(name) {
                let line = format!("let {declaration}\n");
                self.collect(&typst_syntax::parse_code(&line));
                selected.push(line);
            }
        }
        let mut output = String::new();
        for declaration in selected.into_iter().rev() {
            output.push_str(prefix);
            output.push_str(&declaration);
        }
        output
    }
}

/// A view can pass `task` to a closure or read a computed key. Only project
/// fields when `task` is absent from both the query and all reachable views.
pub(super) fn select(config: &Config, source: &str, views: &str, dispatch: &str) -> Prelude {
    let mut inputs = Inputs::default();
    inputs.collect(&typst_syntax::parse_code(source));
    if inputs.reads("in_view") {
        inputs.collect(&typst_syntax::parse_code(views));
    }
    inputs.whole_task = inputs.reads("task");

    let mut bindings = String::from("\n");
    bindings.push_str(&crate::expr::bindings(config));
    bindings.push_str(STATUS);
    bindings.push_str("let tasks = __mt_tasks\n");
    bindings.push_str(LOCAL_OLD);
    bindings.push_str(&crate::filter::native::words(config));
    bindings.push_str(dispatch);
    let mut call = inputs.select(&bindings, "");
    if inputs.reads("in_view") {
        call.push_str(views);
    }
    let helpers = ["\n", &add_unsafe(), TEXT, COMPARE, WORDS].concat();
    let module = inputs.select(&helpers, "#");
    Prelude {
        module,
        call,
        inputs,
    }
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

/// The flat status-part bindings and the status helpers the prelude's words and
/// the `old()` draft reader call. `native_prelude` binds `status` to the status
/// record. A comparison spells `status.name == "wip"`.
const STATUS: &str = "\
let __status = status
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

/// Value-to-text, date parsing and the text a comparison reads.
const TEXT: &str = r#"
let __mt_and(a, b) = a and b
let __mt_or(a, b) = a or b
let __mt_not(a) = not a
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
let __mt_tags_text_of(v) = v.at("tags", default: ()).join(" ")
"#;

/// The comparison helpers spell the ordering, coercion and missing-field rules.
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
  panic("'" + name + "' holds a dict; test a key with \"key\" in " + name)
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
  panic("'" + aname + "' holds a dict; test a key with \"key\" in " + aname)
} else if type(b) == dictionary {
  panic("'" + bname + "' holds a dict; test a key with \"key\" in " + bname)
} else {
  __mt_cmp_values(op, a, b)
}
"#;

/// The date and staleness helpers the prelude keeps.
const WORDS: &str = r#"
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
"#;

#[cfg(test)]
#[path = "prelude_tests.rs"]
mod tests;
