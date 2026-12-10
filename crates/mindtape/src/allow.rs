//! Which config commands the user has allowed to run in a repository.
//!
//! A clone's `.mindtape/config.toml` can name commands that `mt` runs: a
//! `[[tasks.waits]]` checker, which read commands run, an `[[on.flip]]`,
//! `[[on.rm]]` or `[[on.add]]` `run` action, which `mt flip`, `mt rm` and
//! `mt add` run, and the `[go] editor` and `[add] editor` programs, which
//! `mt go` and `mt add` spawn.
//! `mt` runs none of them until the user reads them and runs `mt allow`, which
//! records a digest of every such command ([`commands`]) for the repository. An editor that the user's own
//! `<config home>/mindtape/defaults.toml` sets belongs to the user, and skips
//! approval ([`UserCommands`]). [`runnable_editor`] decides. A changed command
//! changes the digest, so it asks again. A caller that skips a command because
//! the user has not approved it records the command with [`hold`] under its
//! project root, and [`held_back`] lists them for the one warning per process.
//!
//! The record lives outside the clone, under
//! `<data home>/mindtape/allowed/` ([`crate::data_home`]), so no file a repo
//! carries can approve its own commands. The key is the repository's
//! `git rev-parse --git-common-dir`, or the project root outside git, so every
//! worktree of one repository shares one approval.
//!
//! A record file holds the digest on its first line, then the key and each
//! command as `#` comments for a person who opens it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use sha1::{Digest, Sha1};

use crate::config::Config;
use crate::config::add_hooks::AddHook;
use crate::config::hooks::{FlipAction, HookFields};
use crate::config::layers::{Layer, LayerSource};
use crate::fs_atomic::write_atomic;
use crate::shell::ConfigCommand;

/// Every command the config asks `mt` to run, sorted and deduplicated: what
/// [`digest`] covers and what an approval records. It is every [`sites`]
/// command, so a command a caller lists there joins the approval too.
#[must_use]
pub fn commands(config: &Config) -> Vec<ConfigCommand> {
    let mut commands: Vec<ConfigCommand> =
        sites(config).into_iter().map(|site| site.command).collect();
    commands.sort();
    commands.dedup();
    commands
}

/// What a [`Site`] does with its command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SiteKind {
    /// A command `mt` holds back until the user allows it: a checker or gate.
    Gate,
    /// A program `mt` spawns when the user asks for an editor.
    Editor,
}

/// One command the config declares, with the section and hook that declare it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// Whether the site gates a write or opens an editor.
    pub kind: SiteKind,
    /// The config section that declares it: `waits`, `on.flip`, `on.rm`,
    /// `go` or `add`.
    pub moment: &'static str,
    /// The `name` of the `[[on.flip]]` or `[[on.rm]]` hook that declares the
    /// command, when it has one.
    pub label: Option<String>,
    /// The command as it shows.
    pub command: ConfigCommand,
}

/// Every command a config site declares, in declaration order: each
/// `[[tasks.waits]]` checker, then each `[[on.flip]]`, `[[on.rm]]` and
/// `[[on.add]]` action's `run`, then the `[go]` and `[add]` editors unless the
/// user's own layer set them. `mt allow` lists this list and records [`commands`], its sorted,
/// deduplicated commands. A new config section that runs a command joins here,
/// and every approval then asks again.
#[must_use]
pub fn sites(config: &Config) -> Vec<Site> {
    let checkers = config.tasks.waits.iter().map(|checker| Site {
        kind: SiteKind::Gate,
        moment: "waits",
        label: None,
        command: checker.run.clone(),
    });
    let flips = hook_sites("on.flip", &config.on.flip);
    let removals = hook_sites("on.rm", &config.on.rm);
    let adds = add_sites("on.add", &config.on.add);
    let editors = [
        ("go", config.go.editor.as_deref()),
        ("add", config.add.editor.as_deref()),
    ]
    .into_iter()
    .filter_map(|(moment, editor)| {
        Some(Site {
            kind: SiteKind::Editor,
            moment,
            label: None,
            command: ConfigCommand::Line(untrusted_editor(config, editor)?),
        })
    });
    checkers
        .chain(flips)
        .chain(removals)
        .chain(adds)
        .chain(editors)
        .collect()
}

/// The `run` commands of one hook array, each labelled with its hook's `name`
/// when it has one. A hook's after-the-write commands join the same list: they
/// run with the same authority, so they wait for the same approval.
fn hook_sites(moment: &'static str, hooks: &[impl HookFields]) -> Vec<Site> {
    hooks
        .iter()
        .flat_map(|hook| {
            let (label, _, before) = hook.parts();
            sites_of(moment, label, before.iter().chain(hook.after()))
        })
        .collect()
}

/// The `run` commands of one `[[on.add]]` hook array. An add hook's `before`
/// writes fields and runs nothing, so only its `after` list has commands.
fn add_sites(moment: &'static str, hooks: &[AddHook]) -> Vec<Site> {
    hooks
        .iter()
        .flat_map(|hook| sites_of(moment, hook.name.as_deref(), hook.after.iter()))
        .collect()
}

/// One hook's `run` commands, labelled with the hook's `name` when it has one.
fn sites_of<'a>(
    moment: &'static str,
    label: Option<&str>,
    actions: impl Iterator<Item = &'a FlipAction>,
) -> Vec<Site> {
    actions
        .filter_map(|action| {
            let command = action.run.clone()?;
            Some(Site {
                kind: SiteKind::Gate,
                moment,
                label: label.map(str::to_owned),
                command,
            })
        })
        .collect()
}

/// The gate sites the user has not allowed for the repository holding `root`,
/// in declaration order. Empty when the user allowed the config's commands, or
/// the config runs none. An editor is never here: `mt` falls back to `$VISUAL`
/// rather than refusing.
#[must_use]
pub fn refused_gates(root: &Path, config: &Config) -> Vec<Site> {
    refused_gates_in(crate::data_home().as_deref(), root, config)
}

/// [`refused_gates`] against the data home `home`.
fn refused_gates_in(home: Option<&Path>, root: &Path, config: &Config) -> Vec<Site> {
    if allowed_in(home, root, &commands(config)) {
        return Vec::new();
    }
    sites(config)
        .into_iter()
        .filter(|site| site.kind == SiteKind::Gate)
        .collect()
}

/// The editor commands the user's own config layer sets, which run without
/// approval. Derived at load by [`crate::config::layers`], never declared,
/// never equal-compared, like [`crate::rules::RulesRoot`]: it is empty for a
/// [`Config`] built through [`crate::config::parse_config`] alone, so every
/// editor there is a project's. Only `<config home>/mindtape/defaults.toml`
/// counts. An ancestor's `.mindtape/defaults.toml` can sit inside a clone, so
/// it is no more the user's than the project's own file.
#[derive(Debug, Clone, Default)]
pub(crate) struct UserCommands(BTreeSet<String>);

impl PartialEq for UserCommands {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl UserCommands {
    /// The trimmed `[go] editor` and `[add] editor` of every global layer in
    /// `layers`. A layer that is not TOML sets none: the merge reports it.
    pub(crate) fn from_layers(layers: &[Layer]) -> Self {
        let editors = layers
            .iter()
            .filter(|layer| matches!(layer.source, LayerSource::Xdg(_)))
            .filter_map(|layer| layer.text.parse::<toml::Table>().ok())
            .flat_map(|table| [editor_of(&table, "go"), editor_of(&table, "add")])
            .flatten();
        Self(editors.collect())
    }
}

/// `table`'s `[<section>] editor`, trimmed, when it is a non-blank string.
fn editor_of(table: &toml::Table, section: &str) -> Option<String> {
    let editor = table.get(section)?.get("editor")?.as_str()?.trim();
    (!editor.is_empty()).then(|| editor.to_owned())
}

/// `editor` trimmed, unless it is blank or the user's own layer set it.
fn untrusted_editor(config: &Config, editor: Option<&str>) -> Option<String> {
    let editor = editor?.trim();
    (!editor.is_empty() && !config.user_commands.0.contains(editor)).then(|| editor.to_owned())
}

/// The editor command a caller may spawn: `editor`, a `[go] editor` or
/// `[add] editor` of `config`, when the user's own layer set it or the user
/// allowed the config's commands for `root`'s repository. Otherwise `None`.
/// The code then holds the editor back for the warning that requests
/// `mt allow`, and the caller falls back to `$VISUAL`. A blank or absent
/// editor is `None`.
#[must_use]
pub fn runnable_editor(root: &Path, config: &Config, editor: Option<&str>) -> Option<String> {
    runnable_editor_in(crate::data_home().as_deref(), root, config, editor)
}

/// [`runnable_editor`] against the data home `home`.
fn runnable_editor_in(
    home: Option<&Path>,
    root: &Path,
    config: &Config,
    editor: Option<&str>,
) -> Option<String> {
    let editor = editor?.trim();
    if editor.is_empty() {
        return None;
    }
    if untrusted_editor(config, Some(editor)).is_none() || allowed_in(home, root, &commands(config))
    {
        return Some(editor.to_owned());
    }
    hold(root, &[ConfigCommand::Line(editor.to_owned())]);
    None
}

/// Every command this process held back because the user has not allowed it,
/// by the root of the project whose config declares it.
static HELD: Mutex<BTreeMap<PathBuf, BTreeSet<String>>> = Mutex::new(BTreeMap::new());

/// Record `commands` of the project at `root` as held back. A caller found
/// them not allowed and ran none of them. The record keeps each one as it
/// shows, for the warning.
pub fn hold(root: &Path, commands: &[ConfigCommand]) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    held.entry(root.to_path_buf())
        .or_default()
        .extend(commands.iter().map(ToString::to_string));
}

/// The commands this process would have run but held back, from every
/// project, sorted once each. The warning that requests `mt allow` lists them.
/// Empty when the process held back nothing.
#[must_use]
pub fn held_back() -> Vec<String> {
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let all: BTreeSet<&String> = held.values().flatten().collect();
    all.into_iter().cloned().collect()
}

/// Take the commands held back for the project at `root`, sorted, so a caller
/// that warns for one member of a set names that project, and [`held_back`]
/// does not list them.
#[must_use]
pub fn take_held(root: &Path) -> Vec<String> {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    held.remove(root)
        .map(|commands| commands.into_iter().collect())
        .unwrap_or_default()
}

/// The digest an approval records for `commands`, through SHA-1, as
/// lowercase hex. A line goes in with a trailing NUL. An array goes in as it
/// shows, with a NUL after a leading NUL, which no line starts with, since a
/// line holding NUL can't run. So an array and a line that show alike digest
/// apart, and turning one into the other asks again.
#[must_use]
pub fn digest(commands: &[ConfigCommand]) -> String {
    let mut hasher = Sha1::new();
    for command in commands {
        if matches!(command, ConfigCommand::Argv(_)) {
            hasher.update([0]);
        }
        hasher.update(command.to_string().as_bytes());
        hasher.update([0]);
    }
    hex(&hasher.finalize())
}

/// What one approval belongs to: the repository's common git directory, or
/// `root` itself outside git, made absolute.
#[must_use]
pub fn repo_key(root: &Path) -> PathBuf {
    let common = crate::git::state::git(root, &["rev-parse", "--git-common-dir"])
        .ok()
        .map(|out| out.trim().to_owned())
        .filter(|out| !out.is_empty());
    let key = common.map_or_else(|| root.to_path_buf(), |dir| root.join(dir));
    crate::canonical(&key).unwrap_or(key)
}

/// The record file for `key` under `data_home`.
#[must_use]
pub fn record_path(data_home: &Path, key: &Path) -> PathBuf {
    let name = hex(&Sha1::digest(key.as_os_str().as_encoded_bytes()));
    data_home.join("mindtape").join("allowed").join(name)
}

/// Whether the user allowed `commands` for the repository holding `root`.
/// An empty list skips approval. With no data home there is nowhere to record
/// one, and the answer is no.
#[must_use]
pub fn is_allowed(root: &Path, commands: &[ConfigCommand]) -> bool {
    allowed_in(crate::data_home().as_deref(), root, commands)
}

/// [`is_allowed`] against the data home `home`.
fn allowed_in(home: Option<&Path>, root: &Path, commands: &[ConfigCommand]) -> bool {
    if commands.is_empty() {
        return true;
    }
    let Some(home) = home else {
        return false;
    };
    let path = record_path(home, &repo_key(root));
    std::fs::read_to_string(path)
        .is_ok_and(|text| text.lines().next() == Some(digest(commands).as_str()))
}

/// Why [`record`] could not write the approval.
#[derive(Debug, thiserror::Error)]
pub enum AllowError {
    /// `$MINDTAPE_DATA_HOME` holds an empty value, or the platform has no data
    /// directory.
    #[error("no data directory to record the approval in")]
    NoDataHome,
    /// The write to the record file failed.
    #[error("can't write {}: {source}", crate::display_path(path))]
    Write {
        /// The record file.
        path: PathBuf,
        /// The OS's reason.
        source: std::io::Error,
    },
}

/// Record `commands` as allowed for the repository holding `root`, replacing
/// any earlier approval, and return the record file.
///
/// # Errors
/// [`AllowError::NoDataHome`] when no data directory applies, and
/// [`AllowError::Write`] when the write to the file fails.
pub fn record(root: &Path, commands: &[ConfigCommand]) -> Result<PathBuf, AllowError> {
    record_in(crate::data_home().as_deref(), root, commands)
}

/// [`record`] under the data home `home`.
fn record_in(
    home: Option<&Path>,
    root: &Path,
    commands: &[ConfigCommand],
) -> Result<PathBuf, AllowError> {
    let home = home.ok_or(AllowError::NoDataHome)?;
    let key = repo_key(root);
    let path = record_path(home, &key);
    let mut text = format!("{}\n# {}\n", digest(commands), crate::slash_path(&key));
    for command in commands {
        text.push_str("# ");
        text.push_str(&command.to_string());
        text.push('\n');
    }
    let fail = |source| AllowError::Write {
        path: path.clone(),
        source,
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    write_atomic(&path, text.as_bytes()).map_err(fail)?;
    Ok(path)
}

/// `bytes` as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
#[path = "allow_tests.rs"]
mod tests;
