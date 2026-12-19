//! One module per `mt` command: the `Args` struct, its `run` function and the
//! helpers only that command uses. `cli/` wires each `Args` into the `Command`
//! enum, and `render/` holds the output code that more than one command shares.
//!
//! A command that outgrows one file becomes a folder with a `mod.rs`.
//!
//! # Files
//!
//! - `add/`, `check/`, `flip/`, `init/`: `mt add`, `mt check`, `mt flip` (with
//!   the status shortcut verbs) and `mt init` (with its wizard, presets, axes).
//! - `graph/`, `import/`, `install/`, `link/`, `ls/`, `packs/`, `recur/`,
//!   `rm/`: the commands split over helper files, or with subcommands of
//!   their own.
//! - `fix/`: `mt fix`, which rewrites an unsupported prelude import.
//! - `allow.rs`, `config.rs`, `dicts.rs`, `eval.rs`, `find.rs`, `go.rs`,
//!   `mv.rs`, `preset.rs`, `review.rs`, `schema.rs`, `set.rs`, `templates.rs`, `at.rs`,
//!   `board.rs`: one file each.
//! - `transition.rs`: verify moves and deletions against the resulting task set.
//! - `rewrite.rs`: the inbound-edge walk `mt rm` and `mt mv` share, which
//!   splices every edge pointing at a task the run takes away.
//! - `hooks.rs`: the `show` / `list` presentation `mt flip` and `mt rm` share
//!   before they run a hook's `run` action.
//! - `hook_env.rs`: the `MINDTAPE_*` variables a hook's `run` command sees, in
//!   one table the three call sites and `/hooks/` read.
//! - `write_guard.rs`: the destination guard `mt add`, `mt import` and
//!   `mt recur` share before they create a file.

pub(crate) mod add;
pub(crate) mod allow;
pub(crate) mod at;
pub(crate) mod board;
pub(crate) mod check;
pub(crate) mod config;
pub(crate) mod dicts;
pub(crate) mod eval;
pub(crate) mod find;
pub(crate) mod fix;
pub(crate) mod flip;
pub(crate) mod go;
pub(crate) mod graph;
pub(crate) mod hook_env;
pub(crate) mod hooks;
pub(crate) mod import;
pub(crate) mod init;
pub(crate) mod install;
pub(crate) mod link;
pub(crate) mod ls;
pub(crate) mod mv;
pub(crate) mod packs;
pub(crate) mod preset;
pub(crate) mod recur;
pub(crate) mod review;
pub(crate) mod rewrite;
pub(crate) mod rm;
pub(crate) mod schema;
pub(crate) mod set;
pub(crate) mod templates;
pub(crate) mod transition;
pub(crate) mod write_guard;
