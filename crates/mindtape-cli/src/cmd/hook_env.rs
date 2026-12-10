//! The environment a hook's `run` command sees, in one table.
//!
//! `[[on.flip]]`, `[[on.rm]]` and `[[on.add]]` commands run with `MINDTAPE_*`
//! variables set. The names live here once, and each call site reads the row
//! it sets. `mt _cli --json` exports the table so `/hooks/` renders it, and a
//! fifth variable is one row here that the page shows without an edit.

/// The task's absolute path.
pub(crate) const ENV_FILE: &str = "MINDTAPE_TASK_FILE";
/// The task's identity.
pub(crate) const ENV_STEM: &str = "MINDTAPE_TASK_STEM";
/// The status the write stamps.
pub(crate) const ENV_STATUS: &str = "MINDTAPE_TASK_STATUS";
/// The flips in progress.
pub(crate) const ENV_CHAIN: &str = "MINDTAPE_FLIP_CHAIN";

/// One variable a hook's `run` command sees.
pub(crate) struct HookEnv {
    /// The variable's name.
    pub name: &'static str,
    /// What it carries, as `/hooks/` states it.
    pub carries: &'static str,
}

/// Every variable a hook's `run` command sees, in the order `/hooks/` lists
/// them.
pub(crate) const HOOK_ENV: [HookEnv; 4] = [
    HookEnv {
        name: ENV_FILE,
        carries: "The absolute path of the task file.",
    },
    HookEnv {
        name: ENV_STEM,
        carries: "The task's `id` is its file stem, unless `id:` sets one.",
    },
    HookEnv {
        name: ENV_STATUS,
        carries: "The status `mt` is stamping. A removal stamps none, so it is unset.",
    },
    HookEnv {
        name: ENV_CHAIN,
        carries: "The flips in progress, this one last, one per line. `mt` reads it, so leave it be. A removal sets none.",
    },
];
