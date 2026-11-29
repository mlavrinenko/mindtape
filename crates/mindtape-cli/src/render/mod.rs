//! Terminal-output discipline for `mindtape-cli`.
//!
//! This module owns all decisions about terminal capabilities so that
//! individual command modules never re-decide colour, glyph style, or
//! separator policy on their own.
//!
//! # Submodules
//!
//! - [`color`]: colour decision honouring `--color`, `NO_COLOR`, and TTY
//!   detection.
//! - [`glyph`]: emoji vs. ASCII vs. no-glyph mode, with TTY-aware resolution.
//! - [`width`]: Unicode display-width-aware truncation and padding helpers.
//! - [`sep`]: stable separator policy for machine-readable output.
//! - [`field`]: `Field` trait and generic cell rendering seam.
//! - [`file_uri`]: a path as an RFC 8089 `file:` URI, for hyperlinks.
//!
//! # Files
//!
//! - `breach.rs`: one rendered line per rule breach.
//! - `envelope.rs`: the `$schema` wrapper every object output carries.
//! - `objects.rs`: the payloads of the object outputs other than `ls`.
//! - `output.rs`: rendering tasks as a table, JSON or CSV.
//! - `payload.rs`: the `mt ls --json` document and its `$schema` context.
//! - `stdout.rs`: closed-pipe-safe `print!` and `println!` writers.
//!
//! The submodules expose infrastructure that command modules consume as the
//! migration proceeds. `dead_code` stays unsuppressed here: see the
//! `#[allow(dead_code)]` on the `mod render` declaration in `main.rs`.

pub(crate) mod breach;
pub(crate) mod envelope;
pub(crate) mod objects;
pub(crate) mod output;
pub(crate) mod payload;
pub(crate) mod stdout;

use std::path::Path;

use mindtape::{ConditionEnv, Config, Readiness, StemHashes};

/// What every `ls` renderer needs beyond the tasks themselves.
///
/// They travel together because [`columns::resolve_order`] needs the first
/// three at once. The config supplies the column vocabulary, the readiness
/// supplies the rows' `ready` state, and the environment supplies the
/// conditions a column's `rules` evaluate. The table and CSV renderers must
/// also hand it the *same* three, or they would stop agreeing on the column
/// set.
#[derive(Debug, Clone, Copy)]
pub struct RenderCtx<'a> {
    pub config: &'a Config,
    pub readiness: &'a Readiness,
    /// Ambient facts a column's `when` expression resolves against. Per-column
    /// [`mindtape::ColumnFacts`] come from `resolve_order`, the only place that
    /// knows them.
    pub env: &'a ConditionEnv,
    /// The stem hashes of every task the project loaded, not only the rows
    /// printed, so the `slug#` column agrees across listings.
    pub hashes: &'a StemHashes,
    /// The project root the tasks' `file` paths are relative to. Empty when no
    /// project is in play, which leaves paths root-relative.
    pub root: &'a Path,
    /// Whether the `slug#` and `file` cells print as OSC 8 hyperlinks, resolved
    /// for this project from `--hyperlinks` and `[ls] hyperlinks`.
    pub hyperlinks: bool,
    /// The name of the set member these rows come from, which shows the
    /// `PROJECT` column. `None` outside a set.
    pub project: Option<&'a str>,
}

/// Owned backing for a [`RenderCtx`] in a test.
///
/// The context borrows its pieces, so a test that built them inline would be
/// handing `render` references to temporaries. This holds them instead. The
/// default is the built-in floor, with no readiness, no ambient facts and no
/// stem hashes: the unconfigured-project case nearly every render test needs.
///
/// The floor rather than [`Config::default`], because every column's
/// visibility lives in `defaults.toml` as a `when` expression. A config that
/// never went through `parse_config` describes no column, so it renders none,
/// and a render test built on one would assert against an empty table.
#[cfg(test)]
pub struct TestCtx {
    pub config: Config,
    pub readiness: Readiness,
    pub env: ConditionEnv,
    pub hashes: StemHashes,
    pub root: std::path::PathBuf,
    pub hyperlinks: bool,
}

#[cfg(test)]
impl Default for TestCtx {
    fn default() -> Self {
        Self {
            config: mindtape::test_support::floor_config(),
            readiness: Readiness::default(),
            env: ConditionEnv::default(),
            hashes: StemHashes::new([]),
            root: std::path::PathBuf::new(),
            hyperlinks: false,
        }
    }
}

#[cfg(test)]
impl TestCtx {
    /// A fixture pinning `config`, leaving readiness and the environment
    /// empty.
    pub fn with_config(config: Config) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// A fixture pinning `readiness`, leaving the config and environment empty.
    pub fn with_readiness(readiness: Readiness) -> Self {
        Self {
            readiness,
            ..Self::default()
        }
    }

    pub fn ctx(&self) -> RenderCtx<'_> {
        RenderCtx {
            config: &self.config,
            readiness: &self.readiness,
            env: &self.env,
            hashes: &self.hashes,
            root: &self.root,
            hyperlinks: self.hyperlinks,
            project: None,
        }
    }
}

/// The character count of the widest of `items`, for padding a name column.
pub(crate) fn widest<'a>(items: impl Iterator<Item = &'a str>) -> usize {
    items.map(|item| item.chars().count()).max().unwrap_or(0)
}

pub mod color;
pub mod columns;
pub mod extra;
pub mod field;
pub mod fields;
pub mod file_path;
pub mod file_uri;
pub mod glyph;
pub mod headers;
pub mod link;
pub mod sep;
pub mod table;
pub mod width;
