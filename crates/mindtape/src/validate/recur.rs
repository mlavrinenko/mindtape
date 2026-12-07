//! Task-level `recur` policy check for `mt check`.
//!
//! A thin [`crate::validate::Violation`] adapter over
//! [`crate::recur::check_policy`]'s pure problem strings, the same split as
//! [`crate::validate::links`] over the link resolution/cardinality checks. It
//! also holds the one check that needs the task *and* the declared fields: the
//! `"due"` anchor reads `[tasks.recur] due-field`, so that field must be a
//! declared date.

use crate::config::{Atom, Config};
use crate::model::Task;
use crate::recur::Recur;
use crate::validate::{Violation, push};

/// Push one [`Violation`] per policy problem in `task`'s `recur` field (a
/// no-op when the task does not recur), then the anchor-field check.
pub(crate) fn check_all(task: &Task, config: &Config, out: &mut Vec<Violation>) {
    let Some(recur) = &task.recur else { return };
    for problem in crate::recur::check_policy(recur, &config.tasks.recur) {
        push(out, task, "recur", problem);
    }
    check_anchor_field(task, recur, config, out);
}

/// The `"due"` anchor reads the field `[tasks.recur] due-field` names, so
/// `[tasks.fields]` must declare that field as a date. An `rrule(...)` always
/// resolves to `"due"` ([`crate::recur::dates::effective_anchor`]). The same
/// rule covers it.
fn check_anchor_field(task: &Task, recur: &Recur, config: &Config, out: &mut Vec<Violation>) {
    let recur_config = &config.tasks.recur;
    if crate::recur::dates::effective_anchor(recur, recur_config) != "due" {
        return;
    }
    let name = &recur_config.due_field;
    let declared = config
        .tasks
        .fields
        .get(name)
        .is_some_and(|field| field.ty.ty().is_atom(Atom::Date));
    if !declared {
        push(
            out,
            task,
            "recur",
            format!(
                "the `due` anchor reads `{name}`, which [tasks.fields] does not declare as a \
                 date; set tasks.recur.due-field to a declared date field"
            ),
        );
    }
}

#[cfg(test)]
#[path = "recur_tests.rs"]
mod tests;
