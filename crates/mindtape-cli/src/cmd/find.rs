//! `mt find TERM…` is sugar over the native Typst filter dialect, sharing
//! `ls`'s code path.
//!
//! Pure desugaring: `mt find login bug` becomes the case-insensitive Typst
//! expression `lower(field).contains("login") or …` `and` the same for `bug`,
//! over the configured `[ls] contains-fields` default haystack. It goes to
//! [`crate::cmd::ls::run_with`] exactly as a manual `mt ls '...'` filter would.
//! There is no second matcher and no field vocabulary of its own. `find` grows
//! no options past its terms. The moment it did, it would become a second query
//! engine that drifts from the filter language, the failure
//! `crate::model::fields` (`mindtape::model::fields`) exists to end (see
//! `truth/tasks/2026-08/mt-find-as-sugar-over-contains.typ`).

use mindtape::Config;

use crate::diag::Result;

use crate::cmd::ls::{LsArgs, LsFlags};
use crate::util;

/// Arguments for `find`. Every flag is [`LsFlags`], flattened, the same struct
/// `ls` uses, so a flag can never exist on one and not the other. No `--in`:
/// field targeting stays in the filter language
/// (`mt ls 'lower(title).contains("bug")'`).
#[derive(Debug, clap::Args)]
pub struct FindArgs {
    /// Words to search for.
    ///
    /// A task matches when it contains every word.

    #[arg(required = true, value_name = "TERM")]
    pub terms: Vec<String>,

    #[command(flatten)]
    pub flags: LsFlags,
}

/// Run `find`: desugar `terms` and hand the result to [`crate::cmd::ls::run_with`].
///
/// # Errors
/// Returns an error if the project does not open or the desugared filter does
/// not pass (not expected for this shape, but propagated all the same).
pub fn run(args: &FindArgs) -> Result<()> {
    if let Some(held) = crate::project_set::held_set() {
        let base = LsArgs {
            filter: None,
            flags: args.flags.clone(),
        };
        return crate::cmd::ls::set::run_with(&base, held, |config| Some(filter_for(args, config)));
    }
    run_with(args, util::open_warned()?)
}

pub(crate) fn run_with(args: &FindArgs, project: util::Project) -> Result<()> {
    let ls = ls_args(args, &project.config);
    crate::cmd::ls::run_with(&ls, project)
}

/// The `ls` run `args` stands for under `config`.
fn ls_args(args: &FindArgs, config: &Config) -> LsArgs {
    LsArgs {
        filter: Some(filter_for(args, config)),
        flags: args.flags.clone(),
    }
}

/// The native Typst filter `args.terms` stands for under `config`.
fn filter_for(args: &FindArgs, config: &Config) -> String {
    let fields = mindtape::filter::default_contains_fields(config);
    desugar(&args.terms, &fields)
}

/// `["login", "bug"]` → `(lower(title).contains("login") or …) and …`. Each
/// field in `fields` is one case-insensitive haystack arm. Terms join with
/// `and`. The haystack is the project's `[ls] contains-fields` default.
fn desugar(terms: &[String], fields: &[String]) -> String {
    terms
        .iter()
        .map(|term| {
            let needle = needle(term);
            let arms = fields
                .iter()
                .map(|field| field_arm(field, &needle))
                .collect::<Vec<_>>()
                .join(" or ");
            format!("({arms})")
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// One field of the haystack as a type-safe, case-insensitive contains arm.
/// A missing optional field answers false instead of failing the query, and a
/// date or number reads the text the old `contains()` compared.
fn field_arm(field: &str, needle: &str) -> String {
    match field {
        "title" | "id" | "path" | "dir" | "body" | "note" => {
            format!("lower({field}).contains({needle})")
        }
        "tags" => format!("lower(tags.join(\" \")).contains({needle})"),
        "status" | "status.name" => format!(
            "(status != none and status.name != none and lower(status.name).contains({needle}))"
        ),
        "status.note" => format!(
            "(status != none and status.note != none and lower(status.note).contains({needle}))"
        ),
        "status.date" => date_arm(
            "status != none and status.date != none",
            "status.date",
            needle,
        ),
        "status.index" => format!(
            "(status != none and status.index != none and str(status.index).contains({needle}))"
        ),
        "start" | "reviewed" | "modified" => date_arm(&format!("{field} != none"), field, needle),
        "progress" => format!("(progress != none and str(progress).contains({needle}))"),
        "depth" | "topo" | "blocks" | "children" => {
            format!("({field} != none and str({field}).contains({needle}))")
        }
        other => format!("({other} != none and str({other}).contains({needle}))"),
    }
}

/// A date or timestamp field's old text format, which includes the `T` between
/// day and time. A date has no hour. A timestamp keeps its time.
fn date_arm(guard: &str, value: &str, needle: &str) -> String {
    let day = "[year]-[month padding:zero]-[day padding:zero]";
    let stamp = "[year]-[month padding:zero]-[day padding:zero]T[hour padding:zero]:[minute padding:zero]:[second padding:zero]";
    format!(
        "({guard} and (if {value}.hour() == none {{ {value}.display(\"{day}\") }} else {{ {value}.display(\"{stamp}\") }}).contains({needle}))"
    )
}

/// A term as a Typst case-folded needle. An already-lowercase term stays a
/// plain literal. One with uppercase letters folds through Typst's `lower`.
fn needle(term: &str) -> String {
    let literal = quote(term);
    if term == term.to_lowercase() {
        literal
    } else {
        format!("lower({literal})")
    }
}

/// Quote `term` as a Typst string literal. Backslash escapes come first, so an
/// already-escaped sequence in the term is not double-escaped, then the
/// closing-quote character and the control characters Typst spells with an
/// escape.
fn quote(term: &str) -> String {
    let mut out = String::with_capacity(term.len() + 2);
    out.push('"');
    for ch in term.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
