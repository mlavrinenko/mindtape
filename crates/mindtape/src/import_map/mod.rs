//! The config-aware middle layer between the canonical task-JSON schema
//! (`model/canonical.rs`) and a project's `.mindtape/config.toml` policy, as
//! `truth/tasks/2026-07/canonical-json-to-task-mapping.typ` describes.
//!
//! The jq adapter upstream has already done the *structural* map (foreign
//! tracker → canonical, config-blind). [`map_canonical`] does the *policy* map
//! (canonical → valid-for-this-project), the only part that needs the loaded
//! [`Config`]. Pure over `(&CanonicalTask, &Config, &MapOptions)`: no I/O, no
//! source writing. `mt import` (a later CLI task) deserializes JSON into
//! [`CanonicalTask`] via its existing `serde::Deserialize`, calls this, then
//! hands the resulting [`Task`] to `emit::emit_task`.
//!
//! Every policy check reports a [`ReportEntry`] rather than panicking or
//! silently discarding data. An out-of-legend status, an unknown priority
//! framework and an out-of-allow-list tag still land on the mapped [`Task`].
//! Extras that violate the `x-<ns>` discipline get dropped and reported. The
//! CLI then decides fail, skip or continue per record.
//!
//! # Files
//!
//! - `body.rs`: body synthesis and the fallback when a record has none.
//! - `enum_fields.rs`: enum-valued fields checked against the config.
//! - `extras.rs`: `x-<ns>` extras, kept or dropped by the namespace rule.
//! - `priority.rs`: priority framework and score mapping.
//! - `report.rs`: [`ReportEntry`], [`ImportReport`] and [`MapOptions`].
//! - `status.rs`: `status:` legend membership, `--map` overrides, the default.
//! - `stem.rs`: stems derived from titles.

mod body;
mod enum_fields;
mod extras;
mod priority;
mod report;
mod status;
mod stem;

use crate::config::Config;
use crate::link::Link;
use crate::model::Task;
use crate::model::canonical::CanonicalTask;
use crate::recur::CanonicalRecur;

pub use report::{EntryKind, ImportReport, MapOptions, ReportEntry};
pub use stem::{slug_from_title, stem_for_title};

/// The result of mapping one canonical record.
#[derive(Debug, Clone)]
pub struct Mapped {
    /// The reconciled task. `id`/`file` are placeholders, the canonical
    /// record's own `id` and an empty path, because this layer leaves the
    /// destination file to the CLI. The CLI assigns the real stem (see
    /// [`stem_for_title`]) and path before writing.
    pub task: Task,
    /// What happened while mapping: defaults applied, values dropped or
    /// remapped, and policy violations.
    pub report: ImportReport,
}

/// Reverse-project a canonical task-JSON record onto a [`Task`], reconciling
/// it against `config`'s policy. The policy covers the status legend, the
/// priority/difficulty scale and framework strictness, the `kind` enum and the
/// tag allow-list. It also covers the `x-<ns>` extras discipline and the
/// body-header "every file passes `mt check`" guarantee. See the module doc for
/// the overall contract.
#[must_use]
pub fn map_canonical(canonical: &CanonicalTask, config: &Config, opts: &MapOptions) -> Mapped {
    let mut entries = Vec::new();

    let status = status::map_status(canonical.status.as_ref(), config, opts, &mut entries);
    let priority = priority::map_priority(canonical.priority.as_ref(), config, &mut entries);
    let difficulty = priority::map_difficulty(canonical.difficulty.as_ref(), config, &mut entries);
    enum_fields::check_kind(canonical.kind.as_deref(), config, &mut entries);
    let tags = enum_fields::map_tags(canonical.tags.clone(), config, opts, &mut entries);
    let body = body::map_body(canonical, config, &mut entries);
    let (mut extras, carried_extras) = extras::map_extras(&canonical.extras, &mut entries);
    // `kind` is a configured field, so it lands in the extras map the emitter
    // writes it back from.
    if let Some(kind) = &canonical.kind {
        extras.insert(
            crate::model::fields::KIND.to_owned(),
            typst_harvest::HVal::Str(kind.clone()),
        );
    }
    let links = canonical.links.iter().map(map_link).collect();
    let mut estimate_counts = std::collections::BTreeMap::new();
    for (unit, count) in &canonical.estimate_counts {
        estimate_counts.insert(unit.clone(), count.to_count());
    }

    let task = Task {
        id: canonical.id.clone(),
        file: std::path::PathBuf::new(),
        title: canonical.title.clone(),
        status,
        priority,
        difficulty,
        assignee: canonical.assignee.clone(),
        estimate: canonical.estimate.clone(),
        estimate_counts,
        links,
        waits_on: canonical.waits_on.clone(),
        answers: std::collections::BTreeMap::new(),
        tags,
        derived_tags: Vec::new(),
        depth: 0,
        topo: 0,
        blocks: 0,
        children: 0,
        children_done: 0,
        due: canonical.due.clone(),
        start: canonical.start.clone(),
        reviewed: canonical.reviewed.clone(),
        recur: canonical.recur.as_ref().map(CanonicalRecur::to_recur),
        extras,
        derived: std::collections::BTreeMap::new(),
        collector_problems: Vec::new(),
        shape_errors: Vec::new(),
        body,
        markers: Vec::new(),
        spans: crate::model::task_spans::TaskCallSpans::default(),
    };

    Mapped {
        task,
        report: ImportReport {
            entries,
            carried_extras,
        },
    }
}

fn map_link(link: &crate::model::canonical::CanonicalLink) -> Link {
    Link {
        task: link.task.clone(),
        kind: link.kind.clone(),
        note: link.note.clone(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_status;
