//! `mt _cli` dumps the command tree as JSON for the docs generator.
//!
//! Hidden. Reflects `Cli::command()` (the clap tree the parser already builds
//! from the `#[derive(Parser)]` structs) into a stable JSON schema consumed by
//! the docs site's rendered CLI reference (`www/content/cli.typ`). The derive
//! structs are the single source of truth. This only reads them back, so the
//! docs can never restate a flag fact, or drift from one.
//!
//! Every leaf command node also carries a `class` field: its read/write
//! classification from [`crate::cli::command_class`]. That way
//! `www/generated/cli.json` carries the CQRS split for
//! `docs/src/contributing.typ` and `tests/it/read_no_write_e2e.rs` to read,
//! instead of either retyping it. A container with subcommands (`config`,
//! `preset`) carries `class: null`: it is not a leaf, and only its children
//! carry a class. A parent that runs itself carries its class and reach too.
//! A leaf, and a runnable parent the registry names, also carries
//! `runs_on_set`, whether the registry marks it as running on a set. The docs
//! then list the set commands from the table `main` refuses a set by. A node
//! with subcommands and no class carries `runs_on_set: null`.
//!
//! The dump hoists a global argument once to the root. The exception is one a
//! subcommand declares for its own subtree, which rides on that node so the
//! docs show the flag at the node that declares it.
//!
//! Refs: `truth/tasks/2026-07/structured-cli-reference-from-command-dump.typ`,
//! `truth/tasks/2026-08/gate-the-cqrs-split-against-the-command-tree.typ`.

use crate::diag::Result;
use clap::{Arg, ArgAction, Command, CommandFactory};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::cli::command_class::{self, Class};
use crate::cli::completion::{self, Source};

/// Arguments for the hidden `_cli` dump command.
#[derive(Debug, clap::Args)]
pub struct CliDumpArgs {
    /// Emit the command tree as JSON (the only supported format).
    #[arg(long)]
    pub json: bool,

    /// Judge one `mt ...` command line the way `mt` would parse it.
    ///
    /// It exits non-zero with the reason when `mt` would refuse the line. A
    /// missing required argument passes.

    #[arg(long, value_name = "LINE")]
    pub check_argv: Option<String>,

    /// Status verbs `--check-argv` accepts as commands (`mt done ...`).
    #[arg(long, value_delimiter = ',', requires = "check_argv")]
    pub statuses: Vec<String>,
}

/// Run `mt _cli`: print the reflected command tree as pretty JSON.
///
/// The dump accepts `--json` for an explicit invocation. JSON is the only
/// format, and the dump emits it regardless.
///
/// # Errors
/// Propagates a JSON serialization failure (not expected for this fixed shape).
pub fn run(args: &CliDumpArgs) -> Result<()> {
    if let Some(line) = &args.check_argv {
        return crate::cli::check_argv::run(line, &args.statuses);
    }
    println!("{}", dump_json()?);
    Ok(())
}

/// Build the pretty-printed JSON command tree. Split out from [`run`] so it is
/// testable without printing to stdout.
///
/// `mt set`'s long help comes from the project's config. The reference then
/// lists the fields a project declares rather than the core ones alone.
fn dump_json() -> Result<String> {
    let command = crate::cli::parse::with_set_help(Cli::command());
    serde_json::to_string_pretty(&dump(&command)).map_err(Into::into)
}

/// The top-level document holds about, version, the once-captured globals, and
/// the recursive command tree.
fn dump(root: &Command) -> Value {
    let global_ids: Vec<clap::Id> = root
        .get_arguments()
        .filter(|a| a.is_global_set())
        .map(|a| a.get_id().clone())
        .collect();
    let globals: Vec<Value> = root
        .get_arguments()
        .filter(|a| a.is_global_set())
        // A global belongs to the root, so its completion entry is keyed by
        // the empty path — the same key `crate::cli::completion` walks it under.
        .map(|arg| arg_json(arg, ""))
        .collect();
    json!({
        "schema": 1,
        "bin": root.get_name(),
        "version": root.get_version(),
        "about": opt_str(root.get_about()),
        "after_help": opt_str(root.get_after_help()),
        "globals": globals,
        "commands": subcommands(root, "", &global_ids),
        "filter_functions": filter_functions(),
        "rule_arrays": rule_arrays(),
        "header_examples": header_examples(),
        "prelude_supported": mindtape::PRELUDE_SUPPORTED,
        "pack_change_marks": pack_change_marks(),
        "condition_functions": condition_functions(),
        "ls_column_whens": ls_column_whens(),
        "date_tokens": date_tokens(),
        "slot_kinds": slot_kinds(),
        "fields": fields(),
        "link_kinds": link_kinds(),
        "hook_env": hook_env(),
        "pack_tags": pack_tags(),
        "reserved_components": reserved_components(),
    })
}

/// The `MINDTAPE_*` variables a hook's `run` command sees, in the order
/// `/hooks/` lists them, off `HOOK_ENV` in `cmd/hook_env.rs`, which the three
/// call sites read. The page doesn't hold a name by hand.
fn hook_env() -> Vec<Value> {
    crate::cmd::hook_env::HOOK_ENV
        .iter()
        .map(|row| json!({"name": row.name, "carries": row.carries}))
        .collect()
}

/// Every tag a built-in pack's `when` or `assert` reads from `tags`,
/// with the pack that reads it, off `pack_tags()` in
/// `crates/mindtape/src/config/pack_registry.rs`. `/require-a-task-shape/`
/// renders the names and `www/utils/pack-tag-notes.typ` the meanings.
fn pack_tags() -> Vec<Value> {
    mindtape::pack_tags()
        .iter()
        .map(|entry| json!({"tag": entry.tag, "pack": entry.pack}))
        .collect()
}

/// The path components no task source may sit under, off
/// `RESERVED_COMPONENTS` in `crates/mindtape/src/task_source.rs`, which the
/// loader compares against. `/concepts/` renders the row.
fn reserved_components() -> Vec<Value> {
    mindtape::RESERVED_COMPONENTS
        .iter()
        .map(|name| json!(name))
        .collect()
}

/// The arrays that merge by name across layers and packs, as dotted TOML
/// paths. `/config/` renders the list. A ninth array appears without an edit.
fn rule_arrays() -> Vec<Value> {
    mindtape::config::rule_array_paths()
        .iter()
        .map(|path| json!(path.join(".")))
        .collect()
}

/// The marks `mt packs update` prints for a changed entry, off the `Change`
/// enum's own `sign`. `/packs/sources/` renders the table.
fn pack_change_marks() -> Vec<Value> {
    use mindtape::config::pack_sources::Change;
    [Change::Added, Change::Changed, Change::Removed]
        .iter()
        .map(|c| json!({"sign": c.sign().to_string(), "name": format!("{c:?}")}))
        .collect()
}

/// The worked examples of the `x-` header rule, off `WORKED` in
/// `render/headers.rs`, which the tests hold the algorithm to. `/columns/`
/// renders the table.
fn header_examples() -> Vec<Value> {
    use crate::render::headers::{WORKED, WORKED_BUILT_IN};
    let mut rows: Vec<Value> = WORKED
        .iter()
        .map(|(keys, headers)| json!({"keys": keys, "headers": headers}))
        .collect();
    rows.extend(
        WORKED_BUILT_IN
            .iter()
            .map(|(key, header)| {
                json!({"keys": [key, "status"], "headers": [header, "STATUS"], "built_in": true})
            }),
    );
    rows
}

/// The filter vocabulary holds the binding list `expr/bindings.rs` emits plus
/// the prelude's words. Each entry is a field binding, a bare value or a
/// function with its arity (`max` is null when variadic). A non-function
/// carries no arity. The docs read this same list the load-time diagnostics
/// use.
fn filter_functions() -> Vec<Value> {
    mindtape::filter::vocabulary_entries()
        .into_iter()
        .map(|(name, kind)| {
            let arity = if kind != "function" {
                (None, None)
            } else {
                match name.as_str() {
                    "changed" | "count_paths" => (Some(1), None),
                    "touches" | "stale" | "in_view" | "old" | "date" | "ago" => (Some(1), Some(1)),
                    _ => (Some(0), Some(0)),
                }
            };
            json!({
                "name": name,
                "kind": kind,
                "min_args": arity.0,
                "max_args": arity.1,
            })
        })
        .collect()
}

/// The condition grammar's registry, each with its arity and whether it yields
/// a bool or a value. The docs render the table the code dispatches.
fn condition_functions() -> Vec<Value> {
    use mindtape::filter::condition::{ConditionKind, functions};
    functions()
        .iter()
        .map(|entry| {
            json!({
                "name": entry.name,
                "min_args": entry.arity.min,
                "max_args": entry.arity.max,
                "kind": match entry.kind {
                    ConditionKind::Bool => "bool",
                    ConditionKind::Value => "value",
                },
            })
        })
        .collect()
}

/// The `when` expression the embedded floor gives each built-in column, in
/// render order. The docs render the expressions the floor applies.
fn ls_column_whens() -> Vec<Value> {
    mindtape::config::builtin_whens()
        .into_iter()
        .map(|(name, when)| json!({"name": name, "when": when}))
        .collect()
}

/// The `{date:FMT}` tokens `format_iso` reads, in match order. The docs render
/// the table the code runs.
fn date_tokens() -> Vec<Value> {
    mindtape::DATE_TOKENS
        .iter()
        .map(|t| json!({"token": t.token, "expands_to": t.expands_to}))
        .collect()
}

/// The slot kinds a template may declare, in the order `SlotKind::ALL` lists
/// them. The docs render the kinds the parser accepts.
fn slot_kinds() -> Vec<Value> {
    mindtape::SlotKind::ALL
        .iter()
        .map(|kind| json!({"name": kind.as_str()}))
        .collect()
}

/// The fields a filter reads, the scalar registry then the collections, each
/// marked with whether `--sort` takes it. The docs render the sort rule the
/// code applies, so a collection of records reads as unsortable there.
fn fields() -> Vec<Value> {
    mindtape::field_names()
        .chain(mindtape::collection_names())
        .map(|name| json!({"name": name, "sortable": mindtape::sort::is_sort_field(name)}))
        .collect()
}

/// The default link kinds in pack order, each with the rule `mt check` holds
/// its edges to. The docs render the kinds the code resolves.
fn link_kinds() -> Vec<Value> {
    mindtape::link::default_kinds()
        .iter()
        .map(|kind| {
            json!({
                "name": kind.name,
                "max": kind.max,
                "blocking": kind.blocking,
                "acyclic": kind.acyclic,
            })
        })
        .collect()
}

/// Visible, non-`help` child commands, each reflected recursively. `prefix` is
/// the flattened path of `cmd` itself (empty at the root), threaded down so
/// each child can compute its own [`flattened_name`].
fn subcommands(cmd: &Command, prefix: &str, global_ids: &[clap::Id]) -> Vec<Value> {
    cmd.get_subcommands()
        // clap's synthetic `help` pseudo-command and any `hide = true` command
        // (`_cli` itself) never appear in the reference.
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .map(|c| command_json(c, prefix, global_ids))
        .collect()
}

/// One command node holds name, both about levels, visible aliases, local args,
/// read/write `class`, `runs_on_set`, and nested subcommands. The dump drops
/// global args here, because they live once at the top.
fn command_json(cmd: &Command, prefix: &str, global_ids: &[clap::Id]) -> Value {
    let name = cmd.get_name();
    let path = flattened_name(prefix, name);
    let args: Vec<Value> = cmd
        .get_arguments()
        // A root global is shown once at the top; a global a subcommand
        // declares belongs to that subtree.
        .filter(|a| !(a.is_global_set() && global_ids.contains(a.get_id())))
        // clap's auto `-h/--help` and `-V/--version` are formatter artifacts,
        // not real args; the reference synthesizes its own affordances.
        .filter(|a| !matches!(a.get_id().as_str(), "help" | "version"))
        .map(|arg| arg_json(arg, &path))
        .collect();
    let subs = subcommands(cmd, &path, global_ids);
    // A leaf is classified, and so is a parent that runs itself. `config`
    // and `preset` are containers and carry null.
    let runnable = !cmd.is_subcommand_required_set();
    let (class, runs_on_set) = if subs.is_empty() || (runnable && has_class(&path)) {
        (
            class_json(&path),
            Value::Bool(command_class::runs_on_set(&path)),
        )
    } else {
        (Value::Null, Value::Null)
    };
    json!({
        "name": name,
        "about": opt_str(cmd.get_about()),
        "long_about": opt_str(cmd.get_long_about()),
        "aliases": cmd.get_visible_aliases().collect::<Vec<_>>(),
        "args": args,
        "class": class,
        "runs_on_set": runs_on_set,
        "subcommands": subs,
    })
}

/// The flattened path of a node is its own name if `prefix` is empty, else
/// `"<prefix> <name>"`. That is the same joining
/// [`crate::cli::command_class::CLASSIFICATION`]'s keys use for a nested leaf
/// like `"config show"`.
fn flattened_name(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix} {name}")
    }
}

/// Whether the registry names `path` at all, so a runnable parent can carry
/// the entry it declares.
fn has_class(path: &str) -> bool {
    command_class::classify(path).is_some()
}

/// A leaf's classification as JSON: `"read"`/`"write"`, or `{"kind":
/// "exempt", "reason": "..."}`. `null` for a name with no
/// [`crate::cli::command_class`] entry. The dump never expects that case to
/// reach a release (the exhaustiveness tests below catch it first), but this
/// function stays total rather than panicking the dump itself.
fn class_json(path: &str) -> Value {
    match command_class::classify(path) {
        Some(Class::Read(_)) => json!({"kind": "read", "reason": null}),
        Some(Class::Write) => json!({"kind": "write", "reason": null}),
        Some(Class::Exempt(reason)) => json!({"kind": "exempt", "reason": reason}),
        None => Value::Null,
    }
}

/// One argument (positional, flag, or option), discriminated by `kind`.
///
/// Boolean/count flags carry a clap-synthesized value placeholder and
/// `true`/`false` possible-values. Both are formatter noise, and the dump nulls
/// them for `flag` kinds, because a flag takes no value.
fn arg_json(arg: &Arg, path: &str) -> Value {
    let is_flag = kind_of(arg) == "flag";
    json!({
        "id": arg.get_id().as_str(),
        "kind": kind_of(arg),
        "short": arg.get_short().map(|c| c.to_string()),
        "long": arg.get_long(),
        "value_name": if is_flag { None } else { value_name(arg) },
        "about": opt_str(arg.get_help()),
        "long_about": opt_str(arg.get_long_help()),
        "required": arg.is_required_set(),
        "multiple": matches!(arg.get_action(), ArgAction::Append | ArgAction::Count),
        "default": default_value(arg),
        "possible_values": if is_flag { None } else { possible_values(arg) },
        "completion": completion_json(path, arg.get_id().as_str()),
    })
}

/// Where the argument's values come from, as [`crate::cli::completion::SOURCES`]
/// declares it. An argument with a value source reads `{"source": "stems",
/// "reason": null}`, and one deliberately without reads `{"source": null,
/// "reason": "..."}`. An argument the table does not name at all reads `null`.
///
/// `just docs::facts` fails on that third state. The dump reflects it here
/// rather than grepping it out of `cli/completion/mod.rs`. The gate then
/// reads the same table the completers come from, so a mention the parser never
/// sees cannot satisfy it.
fn completion_json(path: &str, id: &str) -> Value {
    match completion::lookup(path, id) {
        Some(Source::None(reason)) => json!({"source": Value::Null, "reason": reason}),
        Some(source) => json!({"source": source.label(), "reason": Value::Null}),
        None => Value::Null,
    }
}

/// Classify an arg: positional, boolean/count `flag`, or value-taking `option`.
fn kind_of(arg: &Arg) -> &'static str {
    if arg.is_positional() {
        "positional"
    } else if matches!(
        arg.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count
    ) {
        "flag"
    } else {
        "option"
    }
}

/// The first value placeholder (`FILTER`, `LIMIT`, …), if the arg takes one.
fn value_name(arg: &Arg) -> Option<String> {
    arg.get_value_names()
        .and_then(<[clap::builder::Str]>::first)
        .map(ToString::to_string)
}

/// The default value rendered as a string, when the arg declares one.
fn default_value(arg: &Arg) -> Option<String> {
    arg.get_default_values()
        .first()
        .map(|v| v.to_string_lossy().into_owned())
}

/// Enum-valued args' accepted values, each with its own help.
fn possible_values(arg: &Arg) -> Option<Vec<Value>> {
    let values = arg.get_possible_values();
    if values.is_empty() {
        return None;
    }
    Some(
        values
            .iter()
            .map(|pv| json!({ "name": pv.get_name(), "about": opt_str(pv.get_help()) }))
            .collect(),
    )
}

/// Flatten an optional `StyledStr` (or any displayable) to plain text.
fn opt_str<T: ToString>(styled: Option<&T>) -> Option<String> {
    styled.map(ToString::to_string)
}

#[cfg(test)]
#[path = "tree_json_tests.rs"]
mod tests;
