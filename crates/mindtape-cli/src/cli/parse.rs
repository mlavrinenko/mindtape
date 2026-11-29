//! Parse the command line, with `mt set`'s help read from the project's
//! config.
//!
//! clap builds the whole tree before it can tell whether the argv carries a
//! help flag, and a config load costs more than most commands' own work. So the
//! tree comes up once, and `set`'s help is rebuilt from the config only for a
//! run that carries the flag. Every other run pays nothing.
//!
//! The config here is the one exception to "a command loads its own project":
//! [`config`] resolves the root the way [`crate::util::resolve_root`] does, so
//! a `-w` in the same argv does not reach it. clap parses that flag after the
//! tree exists, and a help text that lists the wrong project's fields costs
//! less than a config load on every `mt --version`.

use std::ffi::OsString;
use std::sync::OnceLock;

use clap::{Command, CommandFactory, FromArgMatches};
use mindtape::{Config, load_config};

use crate::cli::{Cli, set};
use crate::diag::Diag;
use crate::util;

/// Parse the command line, with `mt set`'s help read from the project's
/// config.
pub(crate) fn parse(argv: Vec<OsString>) -> Cli {
    let command = if asks_for_set_help(&argv) {
        with_set_help(Cli::command())
    } else {
        Cli::command()
    };
    match command.try_get_matches_from(argv) {
        Ok(matches) => Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit()),
        Err(err) => err.exit(),
    }
}

/// `command` with `mt set`'s long help read from the project's config. The
/// help then lists the fields the project declares. `mt _cli` calls it too,
/// because the generated CLI reference renders that help.
pub(crate) fn with_set_help(mut command: Command) -> Command {
    // In place, not `mut_subcommand`: that one removes the subcommand and
    // pushes it back, which moves `set` to the end of `mt --help` and of the
    // generated CLI reference.
    for sub in command.get_subcommands_mut() {
        if sub.get_name() == "set" {
            *sub = std::mem::take(sub).long_about(set::long_about(config()));
        }
    }
    command
}

/// `--path-separator`'s value: one ASCII character, as ripgrep and fd take.
pub(crate) fn separator(text: &str) -> std::result::Result<char, String> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii() => Ok(c),
        _ => Err("give one ASCII character, such as / or \\. \
                  Git Bash turns a lone / into a path, so write // there"
            .to_owned()),
    }
}

/// Whether the argv carries `set` and a help request, the one run that reads
/// the project's config before a command does. `mt help set` asks for the same
/// help as `mt set --help`, so both count.
fn asks_for_set_help(argv: &[OsString]) -> bool {
    let words: Vec<&str> = argv.iter().filter_map(|arg| arg.to_str()).collect();
    let flag = words.iter().any(|word| *word == "-h" || *word == "--help");
    // The program name leads the argv, so `help` is a word after it.
    let subcommand = words.iter().skip(1).any(|word| *word == "help");
    (flag || subcommand) && words.contains(&"set")
}

/// The project's config, loaded at most once per process, or the built-in
/// default when discovery or the load failed.
///
/// A failure is quiet: help outside a project, and help in a project whose
/// config does not load, list the core fields alone.
pub(crate) fn config() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        util::resolve_root()
            .and_then(|root| load_config(&root).map_err(Diag::from))
            .unwrap_or_default()
    })
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
