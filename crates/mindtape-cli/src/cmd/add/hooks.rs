//! `[[on.add]]` execution: the ordered actions that fill a new task and choose
//! where it lands.
//!
//! One mutable draft task flows through the hook list in declaration order, so
//! each `when` sees what the earlier hooks left. `set` and `append` go through
//! the shared writable writer ([`mindtape::model::writable`]). `derive` calls a
//! project Typst function over the sanitized draft
//! ([`mindtape::rules::typst`]) and writes its value back. `dir` expands after
//! them in the same action, over the draft's scalar values and the process
//! date, and the last hook that specifies one wins.
//!
//! An explicit `=` from the caller owns its field. The hook list skips and
//! reports a hook `set` or `derive` on that field, while an explicit `+=` does
//! not block a later `set`. Hook appends always accumulate, and a later hook's
//! `set` replaces the draft value (and so drops earlier appends). The draft is
//! the one source of truth both the next `when` and the final fill read.
//!
//! A hook's `after` list runs once the file lands
//! ([`crate::cmd::hooks::run_after`]), once per hook whose `when` matched. It cannot
//! refuse the add: the file is already there. `gate` is a config error there,
//! and a failing command only warns.

use std::collections::BTreeSet;
use std::fmt;
use std::io::IsTerminal as _;
use std::path::Path;

use mindtape::config::add_hooks::{
    AddAction, AddHook, AddValue, DeriveAction, DirTemplate, DirValue, date_macro_value,
    desugar_add_when, validate_derived_dir,
};
use mindtape::model::writable::{self, FieldOp, Shape, Writable};
use mindtape::rules::typst::{self, TypstCall};
use mindtape::{Config, Filter, FilterError, RawValue, Readiness, Task, today_ymd};
use typst_harvest::HVal;

use super::pipeline::Ready;
use crate::cmd::hooks::{Written, run_after};
use crate::diag::{Diag, Hint, Kind, Note, Result, emit_text};
use crate::util::Project;

/// The last `dir` the hook list chose, every field an action wrote, and the
/// hooks whose `when` matched.
#[derive(Debug, Default)]
pub(super) struct Outcome {
    /// The last hook's expanded `dir`, project-root-relative.
    pub(super) dir: Option<String>,
    /// Every field a hook set, appended or derived.
    pub(super) touched: BTreeSet<String>,
    /// Positions in `config.on.add` of the hooks whose `when` matched, in
    /// declaration order. Each one's `after` actions run once the file lands.
    pub(super) matched: Vec<usize>,
}

/// The caller's own input, which a hook may not override: the fields an
/// explicit `=` owns, and whether `--dir` already chose the destination.
pub(super) struct Input<'a> {
    /// The project root that a derive action resolves its Typst file against.
    pub(super) root: &'a Path,
    /// The template `mt add` used, readable as `{template}` and `template ==`.
    pub(super) template: &'a str,
    /// The fields an explicit `=` from the caller owns.
    pub(super) explicit_sets: &'a BTreeSet<String>,
    /// An explicit `--dir` wins, so a hook's `dir` is not expanded at all.
    pub(super) explicit_dir: bool,
}

/// Run every `[[on.add]]` hook whose `when` matches `draft`, in order.
///
/// # Errors
/// A `when` the parser or evaluator rejects, a value the shared writer
/// refuses, or a derive call that fails or returns the wrong type. Also a `dir`
/// whose macro has no value, or one that expands to a path component the
/// template cannot hold.
pub(super) fn run(config: &Config, input: &Input<'_>, draft: &mut Task) -> Result<Outcome> {
    let mut outcome = Outcome::default();
    let pre_hook = draft.clone();
    for (index, hook) in config.on.add.iter().enumerate() {
        let label = label(index, hook);
        let run = Run {
            root: input.root,
            template: input.template,
            explicit_set: input.explicit_sets,
            explicit_dir: input.explicit_dir,
            config,
            label: &label,
        };
        if !fires(hook, draft, &pre_hook, &run)? {
            continue;
        }
        outcome.matched.push(index);
        for action in &hook.before {
            apply(action, &run, draft, &mut outcome)?;
        }
    }
    Ok(outcome)
}

/// The label a report gives a hook: its name, or its position.
fn label(index: usize, hook: &AddHook) -> String {
    hook.name
        .clone()
        .unwrap_or_else(|| format!("on.add[{index}]"))
}

/// Whether this hook's `when` matches the current draft.
fn fires(hook: &AddHook, draft: &Task, old: &Task, run: &Run<'_>) -> Result<bool> {
    let when = desugar_add_when(&hook.when, run.template)
        .map_err(|message| error(run.label, format!("can't read the when: {message}")))?;
    let filter = Filter::parse(&when).map_err(|err| filter_error(err, run.label))?;
    filter
        .matches_add(draft, old, run.config, &Readiness::empty())
        .map_err(|err| filter_error(err, run.label))
}

/// A `when` that cannot parse or evaluate, placed on the hook that holds it.
fn filter_error(err: FilterError, label: &str) -> Diag {
    Diag::from(err)
        .reclassified(Kind::Failed)
        .rule(format!("on.add {label}"))
}

/// What every action of one hook run needs, grouped so `apply` stays under the
/// argument limit.
struct Run<'a> {
    root: &'a Path,
    template: &'a str,
    explicit_set: &'a BTreeSet<String>,
    explicit_dir: bool,
    config: &'a Config,
    label: &'a str,
}

/// Apply one action: its sets, appends, derive, then its `dir`.
fn apply(action: &AddAction, run: &Run<'_>, draft: &mut Task, outcome: &mut Outcome) -> Result<()> {
    for (name, value) in &action.set {
        set(name, value, run, draft, outcome)?;
    }
    for (name, items) in &action.append {
        append(name, items, run, draft, outcome)?;
    }
    if let Some(derive) = &action.derive {
        field_derive(derive, run, draft, outcome)?;
    }
    if let Some(dir) = &action.dir
        && !run.explicit_dir
    {
        apply_dir(dir, run, draft, outcome)?;
    }
    Ok(())
}

/// Apply a `set`, unless the caller's explicit `=` owns the field.
fn set(
    name: &str,
    value: &AddValue,
    run: &Run<'_>,
    draft: &mut Task,
    outcome: &mut Outcome,
) -> Result<()> {
    let field = field(name, run.label, run.config)?;
    if run.explicit_set.contains(name) {
        emit_text(&format!(
            "on.add {}: {name} keeps the explicit value\n",
            run.label
        ));
        return Ok(());
    }
    writable::apply_op_in(draft, &field, &FieldOp::Set(value.raw()), run.config)
        .map_err(|err| field_error(err, run.label))?;
    outcome.touched.insert(name.to_owned());
    emit_text(&format!("on.add {}: set {name}\n", run.label));
    Ok(())
}

/// Apply an `append`: one item at a time, deduped by the writer.
fn append(
    name: &str,
    items: &[String],
    run: &Run<'_>,
    draft: &mut Task,
    outcome: &mut Outcome,
) -> Result<()> {
    let field = field(name, run.label, run.config)?;
    for item in items {
        writable::apply_op_in(draft, &field, &FieldOp::Append(item.clone()), run.config)
            .map_err(|err| field_error(err, run.label))?;
    }
    outcome.touched.insert(name.to_owned());
    emit_text(&format!("on.add {}: append {name}\n", run.label));
    Ok(())
}

/// Apply a `derive`: call the function over the sanitized draft and replace the
/// field with what it returns. An explicit `=` still wins.
fn field_derive(
    derive: &DeriveAction,
    run: &Run<'_>,
    draft: &mut Task,
    outcome: &mut Outcome,
) -> Result<()> {
    let Some(name) = derive.field.as_deref() else {
        return Err(error(run.label, "a derive action needs a field"));
    };
    let field = field(name, run.label, run.config)?;
    if run.explicit_set.contains(name) {
        emit_text(&format!(
            "on.add {}: {name} keeps the explicit value\n",
            run.label
        ));
        return Ok(());
    }
    let call = Derivation::of(&derive.typst, &derive.function);
    let value = call.evaluate(run, draft)?;
    let raw =
        field_value(&field, &value, run.config).ok_or_else(|| call.type_error(name, run.label))?;
    writable::apply_op_in(draft, &field, &FieldOp::Set(raw), run.config)
        .map_err(|err| call.field_error(err, run.label))?;
    outcome.touched.insert(name.to_owned());
    emit_text(&format!("on.add {}: derive {name} via {call}\n", run.label));
    Ok(())
}

/// Apply a `dir`: expand a static template, or call a derive function and
/// validate the relative path it returns.
fn apply_dir(dir: &DirValue, run: &Run<'_>, draft: &mut Task, outcome: &mut Outcome) -> Result<()> {
    match dir {
        DirValue::Path(text) => {
            let expanded = expand(text, run.template, draft, run.label, run.config)?;
            emit_text(&format!("on.add {}: dir = {expanded}\n", run.label));
            outcome.dir = Some(expanded);
        }
        DirValue::Derived { derive } => {
            let call = Derivation::of(&derive.typst, &derive.function);
            let value = call.evaluate(run, draft)?;
            let dir = value
                .as_str()
                .ok_or_else(|| call.type_error("dir", run.label))?;
            validate_derived_dir(dir).map_err(|message| call.fail(&message, run.label))?;
            emit_text(&format!("on.add {}: dir via {call}\n", run.label));
            outcome.dir = Some(dir.to_owned());
        }
    }
    Ok(())
}

/// The writable field an action names, or a clear refusal.
fn field(name: &str, label: &str, config: &Config) -> Result<Writable> {
    writable::get_in(name, config).ok_or_else(|| {
        let replacement = format!("x-{name}");
        let diag = error(label, format!("an action names an unknown field: {name}"));
        if config.tasks.declares(&replacement) {
            diag.hint(Hint::library(&format!("use {replacement} instead")))
        } else {
            diag
        }
    })
}

/// One hook's failure, prefixed with the hook's name or position.
fn error(label: &str, message: impl fmt::Display) -> Diag {
    Diag::verbatim(Kind::Failed, format!("on.add {label}: {message}"))
}

/// An action's write refusal, placed on the hook that asked for it. The shared
/// writer's message already names the field and the value.
fn field_error(err: writable::WritableError, label: &str) -> Diag {
    Diag::from(err)
        .reclassified(Kind::Failed)
        .rule(format!("on.add {label}"))
}

/// A derived value as the writer's input shape. A list field takes a Typst
/// array of strings and nothing else. A scalar field takes one scalar. `None`
/// is a value the field cannot hold.
fn field_value(field: &Writable, value: &HVal, config: &Config) -> Option<RawValue> {
    if matches!(field.shape(config), Some(Shape::List(..))) {
        let items: Option<Vec<String>> = value
            .as_array()?
            .iter()
            .map(|item| item.as_str().map(ToOwned::to_owned))
            .collect();
        return items.map(RawValue::List);
    }
    writable::scalar_raw(value)
}

/// Expand a `dir` template over the draft's current scalar values.
fn expand(
    text: &str,
    template: &str,
    draft: &Task,
    label: &str,
    config: &Config,
) -> Result<String> {
    let parsed = DirTemplate::parse(text)
        .map_err(|message| error(label, format!("can't read the dir: {message}")))?;
    parsed
        .expand(|name| macro_value(name, template, draft, config))
        .map_err(|message| error(label, format!("can't choose the task directory: {message}")))
}

/// One `dir` macro's value: the template name, a date macro from the process's
/// pinned or system date, or the text of a writable scalar, a declared `x-`
/// field included.
fn macro_value(name: &str, template: &str, draft: &Task, config: &Config) -> Option<String> {
    if name == "template" {
        return Some(template.to_owned());
    }
    if let Some(value) = date_macro_value(name, today_ymd()) {
        return Some(value);
    }
    let field = writable::get_in(name, config)?;
    match writable::current_raw_in(&field, draft, config)? {
        RawValue::Str(text) => Some(text),
        _ => None,
    }
}

/// One derive call's module and function: the pair every report and the
/// [`TypstCall`] itself need.
#[derive(Debug, Clone, Copy)]
struct Derivation<'a> {
    typst: &'a str,
    function: &'a str,
}

impl<'a> Derivation<'a> {
    /// The call `typst` and `function` name.
    fn of(typst: &'a str, function: &'a str) -> Self {
        Self { typst, function }
    }

    /// Call the function over the sanitized draft.
    fn evaluate(&self, run: &Run<'_>, draft: &Task) -> Result<HVal> {
        let call = TypstCall::new(run.config, run.root, self.typst, self.function);
        let argument = typst::add_argument(draft, run.config, run.template);
        call.call(&argument, "mindtape.derive")
            .map_err(|message| self.fail(&message, run.label))
    }

    /// A value the field cannot hold, naming the hook, field and function.
    fn type_error(&self, name: &str, label: &str) -> Diag {
        Diag::failed("a derive returned a value the field cannot hold")
            .value(name)
            .context("via", self.to_string())
            .rule(format!("on.add {label}"))
    }

    /// A write the shared writer refused, with the function that returned the
    /// value as a note under the writer's own message.
    fn field_error(&self, err: writable::WritableError, label: &str) -> Diag {
        Diag::from(err)
            .reclassified(Kind::Failed)
            .rule(format!("on.add {label}"))
            .note(Note::new("derived by").value(self.to_string()))
    }

    /// A failed call in the hook's words, keeping Typst's message.
    fn fail(&self, message: &str, label: &str) -> Diag {
        error(label, format!("{self}: {message}"))
    }
}

impl fmt::Display for Derivation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.typst, self.function)
    }
}

#[cfg(test)]
#[path = "hooks_tests.rs"]
mod tests;

/// [`run_after`] for the run that just wrote `file`, rendering `show` / `list`
/// only to a terminal, as `mt rm` does.
///
/// # Errors
/// As [`run_after`].
pub(super) fn after_write(project: &Project, ready: &Ready, file: &Path) -> Result<()> {
    let written = Written {
        path: file,
        stem: file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default(),
        status: ready.status.as_deref(),
    };
    let show = std::io::stdout().is_terminal();
    run_after(
        project,
        &ready.outcome.matched,
        &written,
        show,
        &mut std::io::stdout(),
    )
}
