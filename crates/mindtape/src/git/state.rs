//! What git says has changed, per state, read on demand and strictly
//! read-only.
//!
//! A change sits in one or both of two states: `staged` (the index differs
//! from `HEAD`) and `worktree` (the working tree differs from the index,
//! untracked paths included). One `git status --porcelain -z
//! --untracked-files=all` answers both. Its `X` column is the staged side,
//! its `Y` column the worktree side. A command then runs it at most once,
//! through the [`GitCache`] its [`crate::config::Config`] carries.
//!
//! Consumers: the filter language's `changed(<states>, <glob>…)`
//! ([`crate::filter`]), and the commit states a `scope = "task"` commit rule
//! reads ([`crate::commit::tasks`]). Paths are relative to the repository
//! root, whichever directory git runs from.
//!
//! Every git call passes `--no-optional-locks`: reading must not even refresh
//! `.git/index`'s stat cache, because every command that reads is a read
//! command under the project's read/write split.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::config::dicts::{DictCase, Dicts};
use crate::suggest::Unknown;

/// The state names `changed()` accepts, in the order an error lists them.
const STATE_NAMES: [&str; 2] = ["staged", "worktree"];

/// Which states a count reads: parsed from `staged`, `worktree`, or both
/// joined with `+`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateSet {
    /// The index against `HEAD`.
    pub staged: bool,
    /// The working tree against the index, untracked paths included.
    pub worktree: bool,
}

impl StateSet {
    /// Both states, so every change git can see.
    pub const ALL: Self = Self {
        staged: true,
        worktree: true,
    };

    /// Parse `staged`, `worktree`, or a `+`-join of them.
    ///
    /// # Errors
    /// A message that reports the unknown part and the known state names.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut set = Self {
            staged: false,
            worktree: false,
        };
        for part in spec.split('+') {
            match part.trim() {
                "staged" => set.staged = true,
                "worktree" => set.worktree = true,
                other => {
                    return Err(format!(
                        "'{other}' isn't a git state in '{spec}'; use {} or both joined with '+'",
                        STATE_NAMES.join(" or ")
                    ));
                }
            }
        }
        Ok(set)
    }
}

/// One changed path and the states it changed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEntry {
    /// Repository-root-relative path, the destination of a rename.
    pub path: String,
    /// Changed in the index against `HEAD`.
    pub staged: bool,
    /// Changed in the working tree against the index, or untracked.
    pub worktree: bool,
}

impl StatusEntry {
    /// Whether this path changed in any state `states` names.
    #[must_use]
    pub const fn is_in(&self, states: StateSet) -> bool {
        (states.staged && self.staged) || (states.worktree && self.worktree)
    }
}

/// Every changed path git reports, one entry per path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitStatus {
    entries: Vec<StatusEntry>,
}

impl GitStatus {
    /// Run `git status` under `root`.
    ///
    /// # Errors
    /// The reason git gave (`not a git repository`), or that git could not
    /// start at all.
    pub fn read(root: &Path) -> Result<Self, String> {
        git(
            root,
            &["status", "--porcelain", "-z", "--untracked-files=all"],
        )
        .map(|out| Self::parse(&out))
    }

    /// [`Self::read`] with every rename split into its two sides, the source
    /// deleted and the destination added, for a caller that needs both paths
    /// rather than the path the tree holds.
    ///
    /// # Errors
    /// As [`Self::read`].
    pub fn read_unpaired(root: &Path) -> Result<Self, String> {
        git(
            root,
            &[
                "status",
                "--porcelain",
                "-z",
                "--untracked-files=all",
                "--no-renames",
            ],
        )
        .map(|out| Self::parse(&out))
    }

    /// Parse `git status --porcelain -z` output. A rename or copy record
    /// carries a following record that holds its source path, and the parse
    /// skips that record: the change counts against the path the tree holds.
    /// The parse drops a record too short to carry a path.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut entries = Vec::new();
        let mut records = text.split('\0');
        while let Some(record) = records.next() {
            let (Some(code), Some(path)) = (record.get(..2), record.get(3..)) else {
                continue;
            };
            let mut columns = code.chars();
            let (x, y) = (columns.next().unwrap_or(' '), columns.next().unwrap_or(' '));
            if matches!(x, 'R' | 'C') {
                records.next();
            }
            entries.push(StatusEntry {
                path: path.to_owned(),
                staged: !matches!(x, ' ' | '?' | '!'),
                worktree: y != ' ',
            });
        }
        Self { entries }
    }

    /// Every entry, in git's order.
    #[must_use]
    pub fn entries(&self) -> &[StatusEntry] {
        &self.entries
    }

    /// The paths changed in any of `states`, each once.
    pub fn paths(&self, states: StateSet) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(move |entry| entry.is_in(states))
            .map(|entry| entry.path.as_str())
    }
}

/// Why the loader could not resolve a `@name` path set into a [`PathFilter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSetError {
    /// No `[dicts.<name>]` set, and no built-in, has this name.
    Unknown {
        /// The set as written, without its `@`.
        name: String,
        /// The nearest dictionary and the dictionaries to choose from.
        unknown: Unknown,
    },
    /// The set folds case, or a glob fails to compile.
    Invalid(String),
}

/// Which paths count: include globs, and `!`-prefixed exclude globs. No
/// include admits every path. An exclude wins over an include.
#[derive(Debug, Clone)]
pub struct PathFilter {
    include: Option<GlobSet>,
    exclude: Option<GlobSet>,
}

impl PathFilter {
    /// The filter that admits every path, for a consumer with no path set.
    #[must_use]
    pub(crate) const fn all() -> Self {
        Self {
            include: None,
            exclude: None,
        }
    }

    /// Compile `globs`, a leading `!` marking an exclude.
    ///
    /// # Errors
    /// A message that reports the first glob that fails to compile.
    pub fn new(globs: &[String]) -> Result<Self, String> {
        let (excludes, includes): (Vec<&str>, Vec<&str>) = globs
            .iter()
            .map(String::as_str)
            .partition(|glob| glob.starts_with('!'));
        let excludes: Vec<&str> = excludes
            .iter()
            .map(|glob| glob.trim_start_matches('!'))
            .collect();
        Ok(Self {
            include: glob_set(&includes)?,
            exclude: glob_set(&excludes)?,
        })
    }

    /// [`Self::new`] after replacing each `@name` glob with the entries of the
    /// `[dicts.<name>]` set it names. A project then writes its path set once,
    /// and every `changed()` and `count(files, …)` call reads it.
    ///
    /// # Errors
    /// [`PathSetError::Unknown`] for an unknown set, [`PathSetError::Invalid`]
    /// for a set that folds case (which would lowercase its globs) or the
    /// first glob that fails to compile.
    pub fn resolve(globs: &[String], dicts: &Dicts) -> Result<Self, PathSetError> {
        let mut expanded = Vec::new();
        for glob in globs {
            let Some(name) = glob.strip_prefix('@') else {
                expanded.push(glob.clone());
                continue;
            };
            let dict = dicts.get(name).ok_or_else(|| {
                let known: Vec<String> = dicts.names().map(|known| format!("@{known}")).collect();
                PathSetError::Unknown {
                    name: name.to_owned(),
                    unknown: Unknown::among(&format!("@{name}"), known.iter().map(String::as_str)),
                }
            })?;
            if dict.case() != DictCase::Exact {
                return Err(PathSetError::Invalid(format!(
                    "path set '@{name}' folds case; declare it with case = \"exact\""
                )));
            }
            expanded.extend(dict.entries().map(ToOwned::to_owned));
        }
        Self::new(&expanded).map_err(PathSetError::Invalid)
    }

    /// Whether `path` counts.
    #[must_use]
    pub fn admits(&self, path: &str) -> bool {
        self.admits_path(Path::new(path))
    }

    /// Whether `path` counts, without turning it into text.
    #[must_use]
    pub fn admits_path(&self, path: &Path) -> bool {
        self.include.as_ref().is_none_or(|set| set.is_match(path))
            && !self.exclude.as_ref().is_some_and(|set| set.is_match(path))
    }

    /// How many of `paths` count, a rename once. A path in `renamed_from` is
    /// the source side of a rename whose destination `paths` also lists, and
    /// the count leaves it out. `changed()` and `count(files, …)` both count
    /// through here.
    pub fn count<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
        renamed_from: &[String],
    ) -> usize {
        paths
            .into_iter()
            .filter(|path| self.admits(path) && !renamed_from.iter().any(|from| from == path))
            .count()
    }
}

/// Compile `patterns` into one set, or `None` when there are none.
fn glob_set(patterns: &[&str]) -> Result<Option<GlobSet>, String> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|err| format!("'{pattern}' isn't a glob: {err}"))?;
        builder.add(glob);
    }
    builder
        .build()
        .map(Some)
        .map_err(|err| format!("invalid globs: {err}"))
}

/// The [`GitStatus`] of one project root, read the first time something asks
/// and shared by every clone after. Carried on [`crate::config::Config`] so a
/// filter reads git without a `root` parameter, like
/// [`crate::rules::RulesRoot`]. Empty root (a config built without a
/// project) reads the process's current directory. Never equal-compared.
#[derive(Debug, Clone, Default)]
pub struct GitCache {
    root: PathBuf,
    status: Arc<OnceLock<Result<GitStatus, String>>>,
    refs: crate::commit::refs::RefsCache,
}

impl PartialEq for GitCache {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl GitCache {
    /// Point the cache at `root`, dropping anything read before.
    pub fn set_root(&mut self, root: &Path) {
        self.root = root.to_owned();
        self.status = Arc::default();
        self.refs = crate::commit::refs::RefsCache::default();
    }

    /// The directory this cache reads, empty for the process's working
    /// directory. A filter includes it in its compiled-query key, because
    /// `changed()` answers from this root.
    #[must_use]
    pub(crate) fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Answer every later [`Self::status`] with `status`, without running git.
    /// A caller holding an evaluation to a change set other than the working
    /// tree's builds it here.
    pub fn set_status(&mut self, status: GitStatus) {
        self.status = Arc::new(OnceLock::from(Ok(status)));
    }

    /// The root's git status, read at most once.
    ///
    /// # Errors
    /// Why git could not answer (see [`GitStatus::read`]).
    pub fn status(&self) -> Result<&GitStatus, String> {
        self.status
            .get_or_init(|| GitStatus::read(&self.root))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The tasks the commits changing `path` name, `set` being the loaded
    /// tasks when there are any. This is `touches()`'s answer, read from
    /// `git log` at most once ([`crate::commit::refs`]).
    ///
    /// # Errors
    /// Why git could not answer (see [`GitStatus::read`]).
    pub(crate) fn touching(
        &self,
        path: &str,
        config: &crate::config::Config,
        set: Option<&[crate::model::Task]>,
    ) -> Result<Arc<crate::commit::refs::Touched>, String> {
        self.refs.touching(&self.root, path, config, set)
    }

    /// Every stem a `touches()` answer met that matches no loaded task, even
    /// through a rename: the retired tasks, sorted.
    #[must_use]
    pub(crate) fn retired_refs(&self) -> Vec<String> {
        self.refs.retired()
    }
}

/// Run one read-only git command in `root` and return its stdout.
///
/// # Errors
/// Git's own first stderr line on a non-zero exit, or why it could not start.
pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    git_bytes(root, args).map(|stdout| String::from_utf8_lossy(&stdout).into_owned())
}

/// Run one read-only git command in `root` and return its stdout bytes, for a
/// caller that must keep a path git printed raw.
///
/// # Errors
/// Git's own first stderr line on a non-zero exit, or why it could not start.
pub(crate) fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|err| format!("can't run git: {err}"))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = stderr.lines().next().unwrap_or("git failed").trim();
    Err(reason.trim_start_matches("fatal: ").to_owned())
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
