//! `mt set <task> <field>=<value>` writes one field of an existing task.
//!
//! `mt` stamped `status:` (`flip`), `links:` (`link`), `reviewed:` (`review`)
//! and the stem (`mv`), and nothing else. Every other field was a hand edit: a
//! title worth correcting, a tag worth adding, a due date worth moving. That
//! is the one path `skills/mindtape/SKILL.md` opens by warning against. It
//! skips what `mt` stamps, resolves and validates, so a wrong value lands and
//! is only reported later, by `mt check`, on a file already saved.
//!
//! So this command is the generic writer for the fields that never earned one.
//! Four things keep it from becoming a second CLI of its own:
//!
//! - the token grammar is `mt add --set`'s, parsed by [`crate::cmd::add::tokens`]
//!   itself rather than re-spelled. `tags+=auth` then means here what it means
//!   there, and a third operator can never appear on only one of them.
//! - the field table and the literal each value renders to live in
//!   [`mindtape::model::writable`], the same ones `mt add --set` uses. The two
//!   commands then cannot drift on a field name, a shape or an escaping rule.
//! - a project's own `x-` field is writable too, with the literal its declared
//!   type spells. [`writable()`] resolves it from the config, so the field list
//!   this command refuses against and the one `mt set --help` prints are the
//!   project's own.
//! - the write goes through [`crate::pre_write`], so a value the project
//!   refuses never reaches the file and there is nothing to repair.
//!
//! What it deliberately does not write is [`mindtape::model::writable::ELSEWHERE`]:
//! a name with its own command or add flag, whose shape carries more than a
//! value. That covers a dated status, a typed edge, a renamed stem and a
//! destination. It also leaves `estimate` alone, whose unit dict lacks an
//! unambiguous `<field>=<value>` spelling to give it, and a list inside a
//! record, whose `+=` is its own task.
//!
//! A dotted path into a record is writable: `x-goals.product.effect=helps`
//! resolves the leaf's declared type, renders its literal, and rewrites that one
//! value span. A key the dict lacks appends at the end of the literal, and a
//! record the task lacks becomes a new `task.with(…)` argument. Every other
//! leaf, the author's order, line breaks and prose stay as written.

use clap::Args;
use mindtape::Atom;
use mindtape::Config;
use mindtape::FieldOp;
use mindtape::RawValue;
use mindtape::model::writable::{self, ListSource, Shape, Writable};

use crate::cmd::add::values_ops::field_op;
use crate::diag::{Command, Diag, Hint, Result, next_line};
use crate::pre_write;
use crate::task_edit::{rewrite_field, rewrite_leaf};
use crate::util;

/// Arguments for `mt set`.
#[derive(Args)]
pub struct SetArgs {
    #[command(flatten)]
    pub task: crate::cli::task_ref::TaskRef,
    /// The change: `<field>=<value>`, `<field>+=<value>` or `<field>@<path>`.
    ///
    /// `<field>+=<value>` adds to a list, and `<field>@<path>` reads the value
    /// from a file. `mt set --help` lists the fields you can set.
    pub assignment: String,
}

/// Run the `set` command.
///
/// # Errors
/// An unresolvable task. A token that is not an assignment. A field this
/// command does not write. A value of the wrong shape for the field. A
/// wrong-shaped file (no `task.with(…)` call). A value the project refuses. A
/// failed write.
pub fn run(args: &SetArgs) -> Result<()> {
    let project = util::open_warned()?;
    run_in(&project, &args.task.task, &args.assignment)
}

fn run_in(project: &util::Project, reference: &str, assignment: &str) -> Result<()> {
    let (task, abs) = util::resolve_task(project, reference)?;
    let (name, op) = parse_assignment(assignment)?;
    let field = writable(&name, &project.config)?;
    let Some(value_text) =
        writable::render_op_in(&field, &op, &task, &project.config).map_err(Diag::from)?
    else {
        println!(
            "unchanged: {} already carries {:?} in {}",
            task.id,
            op_text(&op),
            field.path()
        );
        return Ok(());
    };

    let updated = if field.is_leaf() {
        rewrite_field(&abs, field.name(), &value_text)?
    } else {
        rewrite_leaf(&abs, field.path(), &value_text)?
    };
    let mut expected = task.clone();
    writable::apply_op_in(&mut expected, &field, &op, &project.config).map_err(Diag::from)?;
    pre_write::write_checked(project, &abs, updated, &expected)?;
    util::report_change("set", &task, &format!("{}: {value_text}", field.path()));
    println!("{}", next_line(Command::mt().word("eval").arg(&task.id)));
    Ok(())
}

/// Parse one assignment through `mt add --set`'s own token parser, so the two
/// carriers cannot drift into two grammars.
///
/// # Errors
/// A token carrying no operator, an unreadable `@` file, or the `+@` operator
/// no command line produces.
fn parse_assignment(token: &str) -> Result<(String, FieldOp), Diag> {
    field_op(token)
}

/// The value as the caller typed it, which a refusal or a no-op quotes back
/// before any Typst literal renders from it.
fn op_text(op: &FieldOp) -> &str {
    match op {
        FieldOp::Set(RawValue::Str(text)) | FieldOp::Append(text) => text,
        FieldOp::Set(_) => "",
    }
}

/// Every field this command writes, in the emitter's field order: the core
/// ones, then each `x-` field the project declares.
///
/// Exposed for [`crate::cli::completion`]: the completer for `<field>=<value>`
/// and the refusal below read the same [`writable::names_in`] list, so a tab
/// press can never offer a field this command would then name as unknown.
pub(crate) fn writable_fields(config: &Config) -> impl Iterator<Item = &str> {
    writable::names_in(config)
}

/// The long help of `mt set`, its field list read from [`writable::names_in`]
/// so the help lists exactly the fields this command writes.
pub(crate) fn long_about(config: &Config) -> String {
    let names: Vec<String> = writable::names_in(config)
        .filter_map(|name| writable::get_in(name, config))
        .map(|field| match field.shape(config).and_then(annotation) {
            Some(annotation) => format!("`{}` {annotation}", field.name()),
            None => format!("`{}`", field.name()),
        })
        .collect();
    let list = match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    format!(
        "Change one field of a task: `mt set <task> <field>=<value>`.\n\n\
         You can set {list}. Other fields have their own commands, such as \
         `mt flip` for `status`. mt checks the new value before it writes, so a \
         refused one leaves the file as it was."
    )
}

/// What one value of a field looks like, as the help says it after the field's
/// name. A text field carries no annotation, because a bare name already says
/// it takes text.
fn annotation(shape: Shape) -> Option<&'static str> {
    match shape {
        Shape::Text => None,
        Shape::Num => Some("(as a number)"),
        Shape::Bool => Some("(as true or false)"),
        Shape::Date => Some("(as YYYY-MM-DD)"),
        Shape::DateTime => Some("(as YYYY-MM-DDTHH:MM:SS)"),
        Shape::List(source) => Some(list_annotation(source)),
    }
}

/// What one item of a list field looks like. A list of text keeps the bare
/// `(as a list)`, which already says its items are text. Any other element type
/// names itself and says to pass one item at a time: `=` replaces the whole
/// list with that one item, and `+=` adds it.
fn list_annotation(source: ListSource) -> &'static str {
    match source.element() {
        None | Some(Atom::String | Atom::Path) => "(as a list)",
        Some(Atom::Int | Atom::Number) => "(as a number, one at a time)",
        Some(Atom::Bool) => "(as true or false, one at a time)",
        Some(Atom::Date) => "(as a YYYY-MM-DD date, one at a time)",
        Some(Atom::DateTime) => "(as a YYYY-MM-DDTHH:MM:SS timestamp, one at a time)",
    }
}

/// The writable field `name` names: a core field, or an `x-` field the project
/// declares.
///
/// # Errors
/// A name that another command or add flag owns, named with a hint to it. An
/// unknown name, named with a nearest-match hint and a pointer to the writable
/// fields.
fn writable(name: &str, config: &Config) -> Result<Writable, Diag> {
    if let Some(field) = writable::get_in(name, config) {
        return Ok(field);
    }
    if let Some(owner) = writable::elsewhere(name) {
        return Err(Diag::usage("mt set does not write this field")
            .value(name)
            .hint(Hint::new(owner)));
    }
    if let Some(replacement) = writable::removed(name) {
        return Err(Diag::usage("this field is gone")
            .value(name)
            .hint(Hint::new(replacement)));
    }
    let known: Vec<&str> = writable::names_in(config).collect();
    if name.starts_with("x-") {
        let root = name.split_once('.').map_or(name, |(root, _)| root);
        if !config.tasks.fields.contains_key(root) {
            return Err(Diag::usage("undeclared x-field")
                .value(name)
                .did_you_mean(name, &known)
                .hint(Hint::library(&format!(
                    "declare [tasks.fields.{root}] first"
                ))));
        }
    }
    let diag = Diag::usage("unknown field").value(name);
    let diag = diag.did_you_mean(name, &known);
    Err(diag.hint(Hint::run(
        Command::mt().word("set").word("--help"),
        "to see the fields you can set",
    )))
}

#[cfg(test)]
#[path = "set_tests.rs"]
mod tests;
