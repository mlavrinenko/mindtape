//! Plan a recurrence step as both a source edit and the task it must produce.

use chrono::NaiveDate;
use mindtape::link::Link;
use mindtape::recur::Recur;
use mindtape::recur::dates::{carry_count, format_iso};
use mindtape::{Config, Task};
use typst_harvest::HVal;

use super::edit::{
    apply_edits, count_edit, due_start_edits, set_recurred_from, shift_start, status_edit,
};
use super::stem_of;
use crate::diag::Result;
use crate::task_edit::task_with;

pub(super) struct Occurrence {
    pub today: NaiveDate,
    pub due: NaiveDate,
    pub start: Option<NaiveDate>,
    pub count: Option<u32>,
}

impl Occurrence {
    pub(super) fn new(
        today: NaiveDate,
        old_due: Option<NaiveDate>,
        old_start: Option<NaiveDate>,
        due: NaiveDate,
        recur: &Recur,
    ) -> Self {
        Self {
            today,
            due,
            start: shift_start(old_due, old_start, due),
            count: carry_count(recur),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Materialize<'a> {
    Skip,
    Mutate,
    Spawn { stem: &'a str, kind: &'a str },
}

pub(super) struct Rewrite {
    pub source: String,
    pub expected: Task,
}

impl Rewrite {
    pub(super) fn build(
        source: &str,
        task: &Task,
        config: &Config,
        occurrence: &Occurrence,
        mode: Materialize<'_>,
    ) -> Result<Self> {
        let call = task_with(source)?;
        let mut expected = task.clone();
        let field = &config.tasks.recur.due_field;
        let mut edits = due_start_edits(source, &call, field, occurrence.due, occurrence.start)?;
        if !matches!(mode, Materialize::Skip) {
            let (edit, status) = status_edit(source, &call, config, occurrence.today)?;
            // Insertions at the same offset keep their order in the edit list.
            edits.insert(0, edit);
            expected.status = Some(status);
        }
        expected
            .extras
            .insert(field.clone(), HVal::Date(format_iso(occurrence.due)));
        if let Some(start) = occurrence.start {
            expected.start = Some(format_iso(start));
        }
        if let Some(recur) = &mut expected.recur {
            recur.count = occurrence.count;
        }

        if let Materialize::Spawn { stem, kind } = mode {
            let predecessor = stem_of(&task.file);
            edits.push(set_recurred_from(source, &predecessor, kind)?);
            expected.id = stem.to_owned();
            expected.file.set_file_name(format!("{stem}.typ"));
            expected.links.retain(|link| link.kind != kind);
            expected.links.push(Link {
                task: format!("{predecessor}.typ"),
                kind: kind.to_owned(),
                note: None,
            });
        }
        edits.extend(count_edit(source, &call, occurrence.count)?);
        Ok(Self {
            source: apply_edits(source, edits)?,
            expected,
        })
    }
}
