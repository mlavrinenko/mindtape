//! The presentation half of a hook action, shared by `mt flip`'s `[[on.flip]]`
//! runner, `mt rm`'s `[[on.rm]]` runner and `mt add`'s `[[on.add]]` one.
//!
//! A `show` prints text and a `list` prints a table. Both are presentation, so
//! both fall silent when the caller says so. A `run` is the caller's to
//! execute: [`present`] hands its fields back, and each runner judges the exit
//! code its own way, since `mt flip` has `--force` and `mt rm` does not.
//!
//! [`report_after`] is the one judgement every `after` list shares. The write
//! already landed. A failure prints its output and a warning, and refuses
//! nothing.
//!
//! [`run_after`] drives `[[on.add]]`'s `after` phase: the commands a hook runs
//! once the file lands. The `before` list fills the draft and chooses where it
//! lands. It runs before the write, and a refusal doesn't write the file.
//! `after` runs once the file is there, once per hook whose `when` matched. It
//! cannot refuse the add: the write already happened. `gate` is a config error
//! there, and a failing command only warns. That is the phase a project
//! refreshes what its own add staled, such as a memoized listing over the task
//! files.

use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;

use mindtape::Readiness;
use mindtape::config::hooks::{ActionKind, FlipAction};
use mindtape::shell::{ConfigCommand, ShellOutput};

use crate::cmd::hook_env::{ENV_FILE, ENV_STATUS, ENV_STEM};
use crate::diag::{Diag, Kind, Result};
use crate::util::Project;

/// A `run` action's fields, handed back by [`present`] for the caller to
/// execute.
#[derive(Clone, Copy)]
pub(crate) struct RunAction<'a> {
    /// The command, or `None` for a run-less gate. `kind()` only ever pairs
    /// that with `gate: true`.
    pub(crate) command: Option<&'a ConfigCommand>,
    /// Whether a non-zero exit refuses the write.
    pub(crate) gate: bool,
    /// Explanation printed on a non-zero exit or an unconditional refusal.
    pub(crate) message: Option<&'a str>,
}

/// The project, the readiness a `list` filter reads, and whether presentation is
/// on at all.
pub(crate) struct Presenter<'a> {
    project: &'a Project,
    readiness: &'a Readiness,
    show: bool,
}

impl<'a> Presenter<'a> {
    /// Build the presenter for one command invocation.
    pub(crate) fn new(project: &'a Project, readiness: &'a Readiness, show: bool) -> Self {
        Self {
            project,
            readiness,
            show,
        }
    }
}

/// Run the presentation-only actions (`show` and `list`) and hand a `run` back
/// to the caller. `section` names the hook array in the error an action with no
/// single kind produces.
///
/// # Errors
/// Returns an error when the action doesn't declare a single kind, or the
/// `list` filter does not parse or evaluate.
pub(crate) fn present<'a>(
    action: &'a FlipAction,
    section: &str,
    presenter: &Presenter<'_>,
    out: &mut dyn Write,
) -> Result<Option<RunAction<'a>>> {
    match action
        .kind()
        .map_err(|message| Diag::verbatim(Kind::Failed, format!("{section} action: {message}")))?
    {
        ActionKind::Show(text) => {
            if presenter.show {
                writeln!(out, "{text}")?;
            }
            Ok(None)
        }
        ActionKind::List { filter, title } => {
            if presenter.show {
                crate::cmd::ls::print_matching(
                    presenter.project,
                    presenter.readiness,
                    filter,
                    title,
                    out,
                )?;
            }
            Ok(None)
        }
        ActionKind::Run {
            command,
            gate,
            message,
        } => Ok(Some(RunAction {
            command,
            gate,
            message,
        })),
        // A `dir` moves a file rather than presenting or running anything, so
        // the flip runner handles it before it reaches here. Config load
        // refuses one in every other list.
        ActionKind::Dir(_) => Ok(None),
    }
}

/// The project, the presentation flag and the advice a failure prints, which
/// every after-the-write report of one runner shares.
pub(crate) struct AfterCtx<'a> {
    /// The project, whose allow record names the commands a skip holds back.
    pub(crate) project: &'a Project,
    /// Whether a passing command's output renders at all.
    pub(crate) show: bool,
    /// What a failure says when the config doesn't declare a `message`.
    pub(crate) advice: &'a str,
}

/// One after-the-write `run`, as [`report_after`] needs it.
pub(crate) struct AfterRun<'a> {
    /// The command, as the config spells it.
    pub(crate) command: &'a ConfigCommand,
    /// The config's `message`, which replaces the default advice.
    pub(crate) message: Option<&'a str>,
    /// The runner's shared context.
    pub(crate) ctx: &'a AfterCtx<'a>,
    /// Whether the user allowed the config's commands.
    pub(crate) allowed: bool,
}

impl<'a> AfterRun<'a> {
    /// Build the report for one after-the-write `run`.
    pub(crate) fn new(
        command: &'a ConfigCommand,
        message: Option<&'a str>,
        ctx: &'a AfterCtx<'a>,
        allowed: bool,
    ) -> Self {
        Self {
            command,
            message,
            ctx,
            allowed,
        }
    }
}

/// Run an after-the-write `run` and report what it did. `exec` runs the command
/// and returns its exit code and combined output. A spawn failure warns like a
/// non-zero exit.
///
/// Nothing here can refuse the write: it already happened. A failure prints its
/// output and a warning, and the command still exits zero. A command the user
/// has not allowed prints a skip note and records itself as held back.
///
/// # Errors
/// Returns an error only when writing to `out` fails.
pub(crate) fn report_after(
    run: &AfterRun<'_>,
    out: &mut dyn Write,
    exec: impl FnOnce() -> Result<(Option<i32>, String)>,
) -> Result<()> {
    let command = run.command.to_string();
    if !run.allowed {
        let project = run.ctx.project;
        mindtape::allow::hold(&project.root, &mindtape::allow::commands(&project.config));
        writeln!(out, "skipped: {command} (not allowed)")?;
        return Ok(());
    }
    let (code, text) = match exec() {
        Ok(pair) => pair,
        Err(err) => {
            writeln!(out, "warning: {command} could not run — {err}")?;
            return Ok(());
        }
    };
    if code == Some(0) {
        // A passing after command's output is informational, suppressed on the
        // same terms as `show` and `list`.
        if run.ctx.show {
            write_output(out, &command, &text)?;
        }
        return Ok(());
    }
    // A failure always surfaces: the project asked to be told about it.
    write_output(out, &command, &text)?;
    let advice = run.message.unwrap_or(run.ctx.advice);
    writeln!(out, "warning: {command} ({}) — {advice}", verdict(code))?;
    Ok(())
}

/// One hook value as TOML spells it in the config.
pub(crate) fn add_value(value: &mindtape::config::add_hooks::AddValue) -> String {
    use mindtape::config::add_hooks::AddValue;
    match value {
        AddValue::Text(text) => format!("{text:?}"),
        AddValue::Int(number) => number.to_string(),
        AddValue::Float(number) => mindtape::format_num(*number),
        AddValue::Bool(flag) => flag.to_string(),
        AddValue::List(items) => format!("{items:?}"),
    }
}

/// One hook action as the one-line description `mt add --describe` prints.
pub(crate) fn action_summary(action: &mindtape::config::add_hooks::AddAction) -> String {
    use mindtape::config::add_hooks::DirValue;
    let mut parts = Vec::new();
    if !action.set.is_empty() {
        let fields: Vec<String> = action
            .set
            .iter()
            .map(|(name, value)| format!("{name} = {}", add_value(value)))
            .collect();
        parts.push(format!("set {{ {} }}", fields.join(", ")));
    }
    if !action.append.is_empty() {
        let fields: Vec<String> = action
            .append
            .iter()
            .map(|(name, items)| format!("{name} = {items:?}"))
            .collect();
        parts.push(format!("append {{ {} }}", fields.join(", ")));
    }
    if let Some(derive) = &action.derive {
        parts.push(derive_summary(derive));
    }
    if let Some(dir) = &action.dir {
        parts.push(match dir {
            DirValue::Path(text) => format!("dir = {text:?}"),
            DirValue::Derived { derive } => format!("dir via {}:{}", derive.typst, derive.function),
        });
    }
    parts.join(", ")
}

/// One `derive` action as `--describe` prints it, naming the function.
fn derive_summary(derive: &mindtape::config::add_hooks::DeriveAction) -> String {
    let field = derive.field.as_deref().unwrap_or("-");
    format!("derive {field} via {}:{}", derive.typst, derive.function)
}

/// One `[[on.flip]]`-shaped action as `mt add --describe` prints it: the one
/// kind it declares, with its text. An `[[on.add]]` `after` list holds these,
/// and config load refuses `gate` there. A run-less entry prints an empty
/// string.
pub(crate) fn flip_summary(action: &FlipAction) -> String {
    if let Some(text) = &action.show {
        return format!("show {text:?}");
    }
    if let Some(filter) = &action.list {
        return format!("list {filter:?}");
    }
    if let Some(dir) = &action.dir {
        return format!("dir {dir:?}");
    }
    action
        .run
        .as_ref()
        .map_or_else(String::new, |command| format!("run {command}"))
}

/// The run's outcome for a message: an exit code, or a signal.
pub(crate) fn verdict(code: Option<i32>) -> String {
    code.map_or_else(
        || "terminated by signal".to_owned(),
        |code| format!("exit {code}"),
    )
}

/// Run `command` from the project root with `env` in its environment, naming
/// `what` in the error a spawn failure produces.
///
/// # Errors
/// Returns an error when the shell itself fails to spawn. A command that runs
/// and fails is not an error here: its exit code says how it ended.
pub(crate) fn shell_run(
    command: &ConfigCommand,
    root: &Path,
    env: &[(&str, &OsStr)],
    what: &'static str,
) -> Result<ShellOutput> {
    mindtape::shell::run(command, root, env)
        .map_err(|err| Diag::failed(what).value(command.to_string()).io(&err))
}

/// Print a command's combined output under a header naming it.
pub(crate) fn write_output(out: &mut dyn Write, command: &str, text: &str) -> Result<()> {
    writeln!(out, "$ {command}")?;
    for line in text.lines() {
        writeln!(out, "  {line}")?;
    }
    Ok(())
}

/// The task `mt add` just wrote, which an `after` action runs for.
pub(crate) struct Written<'a> {
    /// Absolute path of the file.
    pub(crate) path: &'a Path,
    /// The task's identity, which is its file stem.
    pub(crate) stem: &'a str,
    /// The status the file carries.
    pub(crate) status: Option<&'a str>,
}

/// What an after-the-write `run` that fails says when it doesn't declare a
/// `message`: the file is already there, so the command is the user's to rerun.
const AFTER_ADVICE: &str = "fix it, then run the command yourself; the task is already filed";

/// Run the `after` actions of the hooks at `matched`, once for the task `mt add`
/// just wrote, in declaration order.
///
/// Nothing here can refuse the add: the file is already there. A command that
/// fails prints its output and a warning, and the add still exits zero.
///
/// # Errors
/// Returns an error when a `list` expression fails to evaluate, an action
/// doesn't declare a single kind, or writing to `out` fails.
pub(crate) fn run_after(
    project: &Project,
    matched: &[usize],
    written: &Written<'_>,
    show: bool,
    out: &mut dyn Write,
) -> Result<()> {
    if matched.is_empty() {
        return Ok(());
    }
    let readiness = Readiness::compute(&project.outcome.tasks, &project.config);
    let presenter = Presenter::new(project, &readiness, show);
    let ctx = AfterCtx {
        project,
        show,
        advice: AFTER_ADVICE,
    };
    let hooks = &project.config.on.add;
    for hook in matched.iter().filter_map(|index| hooks.get(*index)) {
        for action in &hook.after {
            if let Some(RunAction {
                command: Some(spec),
                message,
                ..
            }) = present(action, "on.add", &presenter, out)?
            {
                exec_after(&ctx, spec, message, written, out)?;
            }
        }
    }
    Ok(())
}

/// Execute an after-the-write `run` and report what it did.
fn exec_after(
    ctx: &AfterCtx<'_>,
    spec: &ConfigCommand,
    message: Option<&str>,
    written: &Written<'_>,
    out: &mut dyn Write,
) -> Result<()> {
    let after = AfterRun::new(spec, message, ctx, allowed(ctx.project));
    report_after(&after, out, || {
        run_command(spec, ctx.project, written)
            .map(|output| (output.code, output.stdout + &output.stderr))
    })
}

/// Whether the user allowed the config's commands.
fn allowed(project: &Project) -> bool {
    let commands = mindtape::allow::commands(&project.config);
    mindtape::allow::is_allowed(&project.root, &commands)
}

/// Run `command` from the project root with the written task in its
/// environment. The run captures its output rather than inheriting it.
///
/// # Errors
/// Returns an error when the shell itself fails to spawn. A command that runs
/// and fails is not an error here: its exit code says how it ended.
fn run_command(
    command: &ConfigCommand,
    project: &Project,
    written: &Written<'_>,
) -> Result<mindtape::shell::ShellOutput> {
    let status = written.status.unwrap_or_default();
    let env = [
        (ENV_FILE, written.path.as_os_str()),
        (ENV_STEM, written.stem.as_ref()),
        (ENV_STATUS, status.as_ref()),
    ];
    shell_run(command, &project.root, &env, "can't run on.add command")
}
