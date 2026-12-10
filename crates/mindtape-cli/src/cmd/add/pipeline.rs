//! The `mt add` render pipeline after value collection: fill the slots, run
//! `[[on.add]]` hooks over a draft, and apply the non-slot writable fields.
//!
//! The fast path (no hooks and no non-slot field) is today's full fill. Any hook
//! non-slot field needs a draft task the hook's `when` can read. So the
//! pipeline fills the explicit slot values first, stamps status and id once,
//! and leaves the rest of the slots as `slot(...)` calls until the final fill.
//!
//! An interactive add renders inside a loop. A rule that refuses the filled
//! task re-opens the buffer with every breach above the values. The answers
//! survive a rejection the same way they survive a typo.
//!
//! The pipeline settles whether a run verifies once, before the first render,
//! and carries the answer on [`Ready`]. A run that skips verification fills in
//! [`FillMode::KeepMissing`] and doesn't run a hook. The task it writes is the
//! one the caller asked for, incomplete slots and all.

use std::collections::{BTreeMap, BTreeSet};

use mindtape::model::writable::{self, Writable};
use mindtape::{AddConfig, Condition, Config, FillMode, RawValue, SlotSpec, discover_slots};

use crate::diag::{Diag, Result};
use crate::pre_write::Problem;
use crate::task_edit::task_with;
use crate::util::Project;

use super::seed::seed;
use super::values::Collected;
use super::{draft, field_values, hooks, inject_header, interactive, markup_safe, target};

/// What one render leaves the caller. It holds the filled source, the values
/// that mint the stem, and the hook-chosen destination. It also holds the
/// explicit field names that the refusal hint needs, and the fields a hook
/// touched.
pub(super) struct Ready {
    pub(super) filled: String,
    /// Every value the run collected, keyed by field name: each slot's value,
    /// and each field a `--set` or a hook wrote. A stem template reads the
    /// fields the config declares from it.
    pub(super) values: BTreeMap<String, RawValue>,
    pub(super) dir: Option<String>,
    pub(super) explicit: BTreeSet<String>,
    pub(super) env_keys: BTreeSet<String>,
    /// The `[[on.add]]` hooks' effect: the fields they wrote, and the hooks
    /// whose `when` matched, whose `after` actions run once the file lands.
    pub(super) outcome: hooks::Outcome,
    /// The status the file carries.
    pub(super) status: Option<String>,
    pub(super) interactive: bool,
    /// Whether this run verifies the task it files. A run that skips it leaves
    /// an unfilled required slot as its `slot(...)` call, runs no `[[on.add]]`
    /// hook, and writes without `pre_verify`.
    pub(super) verify: bool,
}

/// What one `mt add` render fills: the template's name and source, the status
/// to stamp, and the check a rule breach re-opens on.
pub(super) struct Request<'a> {
    pub(super) template: &'a str,
    pub(super) source: &'a str,
    pub(super) status: Option<&'a str>,
    pub(super) check: &'a dyn Fn(&Ready) -> Result<Option<Vec<Problem>>>,
}

/// What one interactive round renders: the template, the caller's values and
/// the fields they set. The loop owns the fields, since each round adds the
/// keys the editor changed.
struct Session<'a> {
    args: &'a super::AddArgs,
    project: &'a Project,
    template: &'a str,
    source: &'a str,
    specs: &'a [SlotSpec],
    collected: &'a Collected,
    aliases: &'a BTreeMap<String, String>,
    seed: &'a BTreeMap<String, RawValue>,
    explicit: BTreeSet<String>,
    env_keys: BTreeSet<String>,
    status: Option<&'a str>,
    verify: bool,
}

impl Session<'_> {
    /// Render the task from `values`, with the fields the caller set so far.
    fn render(&self, values: &BTreeMap<String, RawValue>, interactive: bool) -> Result<Ready> {
        let input = Input {
            args: self.args,
            project: self.project,
            template: self.template,
            source: self.source,
            specs: self.specs,
            collected: self.collected,
            values,
            explicit: &self.explicit,
            status: self.status,
            verify: self.verify,
        };
        render_ready(&input, self.env_keys.clone(), interactive)
    }
}

/// Collect the caller's values, run the interactive fill, then [`render`]. An
/// interactive add renders inside the loop, so a rule that refuses the filled
/// task re-opens the buffer instead of parking it.
pub(super) fn collect_and_render(
    args: &super::AddArgs,
    project: &Project,
    request: &Request<'_>,
    tty: bool,
) -> Result<Ready> {
    let config = &project.config;
    let specs = discover_slots(request.source);
    let aliases = field_aliases(request.source, config);
    let title_slot = title_slot(&aliases);
    let seeded = seed(args, &specs, &aliases, &title_slot, config)?;
    let interactive =
        interactive::should_open(args.edit, &config.add, &specs, &seeded.values, tty)?;
    let mut session = Session {
        args,
        project,
        template: request.template,
        source: request.source,
        specs: &specs,
        collected: &seeded.collected,
        aliases: &aliases,
        seed: &seeded.values,
        explicit: seeded.explicit,
        env_keys: seeded.env_keys,
        status: request.status,
        verify: verify(args, project)?,
    };
    if !interactive {
        let mut values = seeded.values.clone();
        ensure_title_value(&mut values, &aliases);
        let ready = session.render(&values, false)?;
        super::notes::report_escaped_spans(&values, &specs);
        return Ok(ready);
    }
    let editor =
        mindtape::allow::runnable_editor(&project.root, config, config.add.editor.as_deref());
    fill_until_it_passes(&mut session, &config.add, editor.as_deref(), request.check)
}

/// The most rounds the editor loop runs before it gives up and lets the final
/// check park the task. A real session fixes a breach in one or two rounds.
/// The bound only stops an editor that keeps changing the buffer without
/// fixing it from spinning forever.
const MAX_ROUNDS: usize = 20;

/// Open the editor until the buffer it saves parses, fills and passes the
/// candidate check. A refusal re-opens the same buffer with every breach above
/// the values. The answers survive a rule the task breaks.
///
/// # Errors
/// Returns an error when the editor fails to spawn or exits without saving, or
/// when the check itself fails.
fn fill_until_it_passes(
    session: &mut Session<'_>,
    config: &AddConfig,
    editor: Option<&str>,
    check: &dyn Fn(&Ready) -> Result<Option<Vec<Problem>>>,
) -> Result<Ready> {
    let fill = interactive::Fill {
        specs: session.specs,
        source: session.source,
        seed: session.seed,
        verify: session.verify,
        config: &session.project.config,
    };
    let mut retry: Option<interactive::Rejected> = None;
    let mut previous: Option<String> = None;
    let mut rounds = 0;
    loop {
        rounds += 1;
        let edited = interactive::fill_until_it_fills(config, editor, &fill, retry.take())?;
        let mut values = edited.values;
        session.explicit.extend(edited.changed);
        ensure_title_value(&mut values, session.aliases);
        let ready = session.render(&values, true)?;
        match check(&ready)? {
            None => {
                super::notes::report_escaped_spans(&values, session.specs);
                return Ok(ready);
            }
            Some(problems) => {
                // An editor that hands back the same buffer cannot fix the
                // breach by re-opening it. Stop, so the final check parks the
                // task and reports the breach instead of spinning. The round
                // bound is the same stop for an editor that keeps changing the
                // buffer without fixing it.
                if previous.as_deref() == Some(edited.buffer.as_str()) || rounds >= MAX_ROUNDS {
                    super::notes::report_escaped_spans(&values, session.specs);
                    return Ok(ready);
                }
                previous = Some(edited.buffer.clone());
                retry = Some(interactive::Rejected::from_problems(
                    edited.buffer,
                    &problems,
                ));
            }
        }
    }
}

/// Render one round and canonicalize its source, so the check and the write
/// see the same bytes.
fn render_ready(input: &Input<'_>, env_keys: BTreeSet<String>, interactive: bool) -> Result<Ready> {
    let rendered = render(input)?;
    Ok(Ready {
        filled: crate::util::canonical_source(&input.project.config, rendered.source),
        values: rendered.values,
        dir: rendered.dir,
        explicit: input.explicit.clone(),
        env_keys,
        outcome: rendered.outcome,
        status: input.status.map(str::to_owned),
        interactive,
        verify: input.verify,
    })
}

/// The candidate check the interactive loop re-opens on: the problems that
/// refuse the rendered task at the path it would land at, or `None` when it
/// passes. A run that skips verification skips it, as it skips the final
/// check.
pub(super) fn check_candidate(
    args: &super::AddArgs,
    project: &Project,
    template: &str,
    ready: &Ready,
) -> Result<Option<Vec<Problem>>> {
    if !ready.verify {
        return Ok(None);
    }
    let dest = target::resolve_dir(args, project, ready.dir.as_deref())?;
    let stem = target::output_stem(args, &ready.values, &project.config)?;
    let file = dest.join(format!("{stem}.typ"));
    crate::task_edit::candidate_problems(project, &file, &ready.filled, template)
}

/// Whether this run verifies the task it files: `--verify` and `--no-verify`
/// first, else `[add] verify-when` against the ambient facts, else always.
///
/// The facts come from the one builder `mt ls` uses, so `tty()` and the rest
/// mean the same thing in either place. `format()` is empty: `mt add` writes a
/// file rather than rendering a listing, and its `--format` names a report
/// shape, not a listing one.
///
/// # Errors
/// Returns an error when `verify-when` fails to parse or evaluate. Config load
/// already refuses both, so this only recurs for a hand-built config.
fn verify(args: &super::AddArgs, project: &Project) -> Result<bool> {
    if args.verify {
        return Ok(true);
    }
    if args.no_verify {
        return Ok(false);
    }
    let Some(expr) = &project.config.add.verify_when else {
        return Ok(true);
    };
    let env = crate::cmd::ls::rules::build_env(project, "");
    Condition::parse(expr)
        .and_then(|condition| condition.matches(&env))
        .map_err(|err| Diag::from(err).context("in add.verify-when", expr))
}

/// The template's whole-value slot for a writable field, keyed by the slot
/// name: `kind: slot("type")` yields `type`, not `kind`, and
/// `x-machine: slot("machine")` yields `machine`.
pub(super) fn field_aliases(source: &str, config: &Config) -> BTreeMap<String, String> {
    let mut aliases = BTreeMap::new();
    let Ok(call) = task_with(source) else {
        return aliases;
    };
    for arg in &call.args {
        let Some(name) = arg.name.as_deref() else {
            continue;
        };
        if writable::get_in(name, config).is_none() {
            continue;
        }
        let value = source.get(arg.value_range.clone()).unwrap_or_default();
        let hashed = format!("#{value}");
        let whole: Vec<SlotSpec> = discover_slots(&hashed)
            .into_iter()
            .filter(|slot| slot.range.start == 1 && slot.range.end == hashed.len())
            .collect();
        if let [slot] = whole.as_slice() {
            aliases.insert(slot.name.clone(), name.to_owned());
        }
    }
    aliases
}

/// The slot a template uses for the core `title` field, or `title` itself when
/// it has no aliased title slot.
fn title_slot(aliases: &BTreeMap<String, String>) -> String {
    aliases
        .iter()
        .find(|(_, field)| field.as_str() == "title")
        .map_or_else(|| "title".to_owned(), |(slot, _)| slot.clone())
}

/// Keep the core `title` value that mints the stem when the template fills it
/// through an aliased slot. `fill` ignores the extra key: no slot reads it.
fn ensure_title_value(values: &mut BTreeMap<String, RawValue>, aliases: &BTreeMap<String, String>) {
    if values.contains_key("title") {
        return;
    }
    let slot = title_slot(aliases);
    if slot == "title" {
        return;
    }
    if let Some(value) = values.get(&slot).cloned() {
        values.insert("title".to_owned(), value);
    }
}

/// The final source, the slot values the fill used, and the hook-chosen
/// destination.
pub(super) struct Rendered {
    /// The rendered task source.
    pub(super) source: String,
    /// Every value the run collected, keyed by field name: each slot's value,
    /// and each field a `--set` or a hook wrote.
    pub(super) values: BTreeMap<String, RawValue>,
    /// The last hook's `dir`, project-root-relative.
    pub(super) dir: Option<String>,
    /// The fields the hooks filled, which lets a note tell a hook's value from
    /// config's, and the hooks whose `when` matched.
    pub(super) outcome: hooks::Outcome,
}

/// Everything one render reads, grouped to keep the call under the argument
/// limit.
pub(super) struct Input<'a> {
    pub(super) args: &'a super::AddArgs,
    pub(super) project: &'a Project,
    pub(super) template: &'a str,
    pub(super) source: &'a str,
    pub(super) specs: &'a [SlotSpec],
    pub(super) collected: &'a Collected,
    pub(super) values: &'a BTreeMap<String, RawValue>,
    pub(super) explicit: &'a BTreeSet<String>,
    pub(super) status: Option<&'a str>,
    pub(super) verify: bool,
}

/// Fill, hook and field-write one new task, in the fill mode `input.verify`
/// implies.
///
/// # Errors
/// A value the template refuses, a draft that does not evaluate, or a hook that
/// cannot run. Also a field write the writer refuses, or an outside-root
/// explicit destination when hooks run.
pub(super) fn render(input: &Input<'_>) -> Result<Rendered> {
    let Input {
        args,
        project,
        template,
        source,
        specs,
        collected,
        values,
        explicit,
        status,
        verify,
    } = *input;
    let fields = field_values::touched(collected, specs, &project.config);
    let leaves = field_values::leaves(collected, specs, &project.config);
    // A run that skips verification runs no hook: a hook reads fields the fill
    // has not written, and the task it would read is incomplete.
    let hooks_on = verify && !args.no_hooks && !project.config.on.add.is_empty();
    if !hooks_on && fields.is_empty() && leaves.is_empty() {
        let filled = mindtape::fill_with(
            source,
            &markup_safe(values, specs),
            FillMode::for_verification(verify),
        )
        .map_err(Diag::from)?;
        let filled = inject_header(&filled, &project.config, status)?;
        return Ok(Rendered {
            source: filled,
            values: values.clone(),
            dir: None,
            outcome: hooks::Outcome::default(),
        });
    }

    if hooks_on {
        target::refuse_outside_explicit(args.dir.as_deref(), project)?;
    }
    let mut task = draft::build(project, source, values, specs, status)?;
    draft::apply_fields(&mut task.task, &fields, &project.config)?;
    let outcome = if hooks_on {
        let hooked_explicit = hook_explicit(source, explicit, &project.config);
        let hook_input = hooks::Input {
            root: &project.root,
            template,
            explicit_sets: &hooked_explicit,
            explicit_dir: args.dir.is_some(),
        };
        hooks::run(&project.config, &hook_input, &mut task.task)?
    } else {
        hooks::Outcome::default()
    };

    let touched = field_names(&fields, &leaves, &outcome.touched, &project.config);
    finish(&task, input, &touched, &leaves, outcome)
}

/// The explicit field names that a hook may not override. They are the
/// caller's `=` tokens, plus each core field whose whole `task.with(…)` value
/// is a slot the caller set under another name (`kind: slot("type")` with
/// `--set type=bug`). The token names stay as written for the caller-facing
/// hints.
fn hook_explicit(source: &str, explicit: &BTreeSet<String>, config: &Config) -> BTreeSet<String> {
    let mut expanded = explicit.clone();
    for (slot, field) in field_aliases(source, config) {
        if explicit.contains(&slot) || explicit.contains(&field) {
            expanded.insert(field);
        }
    }
    expanded
}

/// The final source after the hooks. The pipeline upserts every touched field
/// into the still-slot-bearing template, then one fill applies the caller's
/// values, the template's defaults and every value a hook changed.
///
/// Upserting a touched field replaces its whole named argument. A composite
/// expression (`("base",) + slot("tags")`) that a hook appended to loses its
/// embedded slot instead of gaining the hook's value on top. A strict-framework
/// priority a caller set by number loses the leaf slots a hook replaced. The
/// refusal then cites the real problem.
fn finish(
    task: &draft::Draft,
    input: &Input<'_>,
    touched: &BTreeSet<String>,
    leaves: &[(Writable, Vec<writable::FieldOp>)],
    outcome: hooks::Outcome,
) -> Result<Rendered> {
    let specs = input.specs;
    let config = &input.project.config;
    let mut final_values = input.values.clone();
    for name in touched {
        if let Some(field) = writable::get_in(name, config)
            && let Some(raw) = writable::current_raw_in(&field, &task.task, config)
        {
            final_values.insert(name.clone(), raw);
        }
    }
    let upsert: Vec<Writable> = touched
        .iter()
        .filter_map(|name| writable::get_in(name, config))
        .collect();
    let source = field_values::upsert(&task.source, &upsert, leaves, &task.task, config)?;
    let filled = mindtape::fill_with(
        &source,
        &markup_safe(&final_values, specs),
        FillMode::for_verification(input.verify),
    )
    .map_err(Diag::from)?;
    if !final_values.contains_key("title") && !task.task.title.trim().is_empty() {
        final_values.insert("title".to_owned(), RawValue::Str(task.task.title.clone()));
    }
    Ok(Rendered {
        source: filled,
        values: final_values,
        dir: outcome.dir.clone(),
        outcome,
    })
}

/// Every field the caller's non-slot operations and the hooks touched.
fn field_names(
    fields: &[(Writable, Vec<writable::FieldOp>)],
    leaves: &[(Writable, Vec<writable::FieldOp>)],
    hook_touched: &BTreeSet<String>,
    config: &Config,
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = field_values::names(fields)
        .into_iter()
        .chain(field_values::names(leaves))
        .map(str::to_owned)
        .collect();
    names.extend(
        hook_touched
            .iter()
            .filter_map(|name| writable::get_in(name, config).map(|field| field.name().to_owned())),
    );
    names
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
