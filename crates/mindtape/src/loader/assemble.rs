//! Build a [`Task`] from a harvested file's markers and its source.
//!
//! One path serves both a cache hit and a fresh harvest, so the two cannot
//! drift on the body, its spans or its body markers. It also holds the
//! [`LoadItem`] the loader walks, and the folder-derived tags and nesting depth
//! a file's location gives it.

use std::path::{Path, PathBuf};

use typst_harvest::{HVal, Harvest};

use crate::config::Config;
use crate::loader::derive::RootDeriver;
use crate::model::task_spans::TaskCallSpans;
use crate::model::{BodyMarker, Task};

/// One task file to harvest. It holds the path, the project-relative path, the
/// tags its folder location derives, and its nesting depth under the root.
pub(super) struct LoadItem {
    pub(super) file: PathBuf,
    pub(super) rel: PathBuf,
    pub(super) folder_tags: Vec<String>,
    pub(super) depth: u8,
}

/// Build a [`Task`] from a harvested marker, the file's source and the spans
/// of its `task.with(…)` call. Identity comes from the stem (an explicit `id:`
/// still wins), the folder-derived tags come from the item, and the builder
/// slices the prose body from the source. `markers` is every other marker the
/// body emitted, in document order. Both a cache hit and a fresh harvest funnel
/// through this path, so they agree.
///
/// The caller supplies `spans` rather than letting this parse them. A cache hit
/// replays the spans the cold evaluation stored, and a warm load then never
/// parses a task file through Typst. A caller whose source has no entry parses
/// it itself ([`TaskCallSpans::parse`]).
pub(super) fn assemble_task(
    item: &LoadItem,
    marker: &HVal,
    markers: &[BodyMarker],
    source: &str,
    spans: TaskCallSpans,
) -> Task {
    let id = file_stem(&item.file);
    let mut task = Task::from_marker(id, item.rel.clone(), marker);
    task.derived_tags = item.folder_tags.clone();
    task.markers = markers.to_vec();
    task.depth = item.depth;
    task.spans = spans;
    task.body = task.spans.body(source);
    task
}

/// Stamp the task's `modified` from the file's metadata. A warm cache hit and
/// a cold eval both call this, so the two agree. A file with no readable mtime
/// leaves the field `None`.
pub(super) fn stamp_modified(task: &mut Task, file: &Path) {
    task.modified = std::fs::metadata(file)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(crate::date::iso_datetime_of);
}

/// The markers [`assemble_task`] builds a task from: the `mindtape.task` marker
/// that makes the file a task, and every other marker the body emitted, in
/// document order. They travel together because [`assemble_task`] needs both,
/// and a caller that passed them apart would exceed its argument budget.
#[derive(Clone, Copy)]
pub(crate) struct BodyMarkers<'a> {
    /// The `mindtape.task` marker value.
    pub(crate) task: &'a HVal,
    /// Every body marker except that one, in document order.
    pub(crate) body: &'a [BodyMarker],
}

/// Build a [`Task`] for a file at project-relative `rel` from an already
/// harvested [`BodyMarkers`] and the source it came from. This is the
/// [`assemble_task`] path for a file that [`collect_items`](super::collect_items)
/// never walked, because it is not on disk yet
/// ([`crate::validate::candidate`]). The candidate door supplies the markers
/// its own harvest emitted, so a candidate and a load agree on the list.
pub(crate) fn task_at(
    root: &Path,
    config: &Config,
    rel: &Path,
    markers: BodyMarkers<'_>,
    source: &str,
) -> Result<Task, crate::loader::LoadError> {
    let spans = TaskCallSpans::parse(source);
    let marker = apply_field_policy(rel, markers.task, &spans, config)?;
    Ok(assemble_task(
        &item_at(root, config, rel),
        &marker,
        markers.body,
        source,
        spans,
    ))
}

/// [`task_at`] for the add path, where a retired name fails at any status. A
/// terminal filing in `mt add` must not keep one, so this check runs before
/// the terminal allowance in [`apply_retired`]. An undeclared `x-` extra fails
/// at any status too.
pub(crate) fn task_at_strict(
    root: &Path,
    config: &Config,
    rel: &Path,
    markers: BodyMarkers<'_>,
    source: &str,
) -> Result<Task, crate::loader::LoadError> {
    let spans = TaskCallSpans::parse(source);
    if let Some(error) = add_retired_refusal(rel, markers.task, &spans, config) {
        return Err(error);
    }
    let marker = apply_declared(rel, markers.task, &spans, config)?;
    Ok(assemble_task(
        &item_at(root, config, rel),
        &marker,
        markers.body,
        source,
        spans,
    ))
}

/// [`apply_declared`], then [`apply_retired`]: the whole field policy a marker
/// passes before [`assemble_task`] builds a task. Both a cache hit and a fresh
/// harvest call this, and so does every candidate door.
///
/// # Errors
/// The first undeclared extra, or the first retired field an open task writes.
pub fn apply_field_policy(
    rel: &Path,
    marker: &HVal,
    spans: &TaskCallSpans,
    config: &Config,
) -> Result<HVal, crate::loader::LoadError> {
    let marker = apply_declared(rel, marker, spans, config)?;
    apply_retired(rel, &marker, spans, config)
}

/// The marker with every extra the project does not allow removed. The loader
/// accepts a name only from a `[tasks.fields]` declaration or a
/// `[tasks.retired]` entry. A task file may write an `x-` name only from that
/// set. An undeclared one is then a typo or a missing config line, and the
/// refusal reports the table to add.
///
/// # Errors
/// The first undeclared name, in dictionary order, pointing at its argument.
pub fn apply_declared(
    rel: &Path,
    marker: &HVal,
    spans: &TaskCallSpans,
    config: &Config,
) -> Result<HVal, crate::loader::LoadError> {
    let Some(extras) = marker.get("extras").and_then(HVal::as_dict) else {
        return Ok(marker.clone());
    };
    let Some(name) = extras.keys().find(|key| !allowed_extra(key, config)) else {
        return Ok(marker.clone());
    };
    Err(undeclared_refusal(rel, name, spans))
}

/// Whether `[tasks.fields]` declares `name` or `[tasks.retired]` lists it.
fn allowed_extra(name: &str, config: &Config) -> bool {
    config.tasks.fields.contains_key(name)
        || config
            .tasks
            .retired
            .fields
            .iter()
            .any(|field| field == name)
}

/// The refusal for an extra neither table allows, pointing at its argument.
fn undeclared_refusal(rel: &Path, name: &str, spans: &TaskCallSpans) -> crate::loader::LoadError {
    let message = if name.starts_with("x-") {
        format!("undeclared x-field: {name}; declare it in [tasks.fields.{name}]")
    } else {
        format!("undeclared field: {name}; declare it as x-{name} or list it in [tasks.retired]")
    };
    crate::loader::LoadError {
        file: rel.to_path_buf(),
        line: spans.field_line(name),
        message,
        ..crate::loader::LoadError::default()
    }
}

/// The marker with every `[tasks.retired]` field removed, or the refusal an
/// open task that writes one earns. A terminal task keeps the old spelling on
/// disk and loses the value here, so the canonical output, the emitter and a
/// rule never see it. Both a cache hit and a fresh harvest call this.
///
/// # Errors
/// The first retired field an open task writes, pointing at its argument. A
/// malformed status reads as open. `Task::from_marker` reports its shape.
pub fn apply_retired(
    rel: &Path,
    marker: &HVal,
    spans: &TaskCallSpans,
    config: &Config,
) -> Result<HVal, crate::loader::LoadError> {
    let written = written_retired(marker, config);
    if written.is_empty() {
        return Ok(marker.clone());
    }
    let Some(name) = written.first().copied() else {
        return Ok(marker.clone());
    };
    if !is_terminal(marker, config) {
        return Err(retired_refusal(rel, name, spans));
    }
    Ok(without_fields(marker, &written))
}

/// The add path refuses a retired name `marker` writes, at any status, so a
/// terminal filing cannot keep one.
pub(crate) fn add_retired_refusal(
    rel: &Path,
    marker: &HVal,
    spans: &TaskCallSpans,
    config: &Config,
) -> Option<crate::loader::LoadError> {
    let written = written_retired(marker, config);
    let name = written.first().copied()?;
    Some(add_refusal(rel, name, spans))
}

/// The retired names `marker` writes, in config order.
fn written_retired<'a>(marker: &HVal, config: &'a Config) -> Vec<&'a str> {
    let fields = marker.get("fields");
    let extras = marker.get("extras");
    config
        .tasks
        .retired
        .fields
        .iter()
        .map(String::as_str)
        .filter(|name| written_core(fields, name) || written_extra(extras, name))
        .collect()
}

/// Whether the core `fields` dict carries `key` with a value a task wrote. The
/// prelude emits `none` for every unset parameter, and that reads as absent.
fn written_core(dict: Option<&HVal>, key: &str) -> bool {
    dict.and_then(|dict| dict.get(key))
        .is_some_and(|value| !value.is_null())
}

/// Whether the `extras` dict carries `key` at all. A retired name there is one
/// the author wrote, and `old: none` still writes the name.
fn written_extra(dict: Option<&HVal>, key: &str) -> bool {
    dict.and_then(|dict| dict.get(key)).is_some()
}

/// Whether the marker's status is one the legend flags `terminal`.
fn is_terminal(marker: &HVal, config: &Config) -> bool {
    marker
        .get("fields")
        .and_then(|fields| fields.get("status"))
        .and_then(|status| status.get("name"))
        .and_then(HVal::as_str)
        .is_some_and(|name| {
            config
                .tasks
                .status
                .entry(name)
                .is_some_and(|entry| entry.terminal)
        })
}

/// The refusal for a retired field on an open task, pointing at the argument
/// that writes it.
fn retired_refusal(rel: &Path, name: &str, spans: &TaskCallSpans) -> crate::loader::LoadError {
    let hint = if name.starts_with("x-") {
        "write the field that replaced it, or close the task".to_owned()
    } else {
        format!("write `x-{name}` instead, or close the task")
    };
    crate::loader::LoadError {
        file: rel.to_path_buf(),
        line: spans.field_line(name),
        message: format!("retired field `{name}` may only appear on a terminal task"),
        hints: vec![hint],
        ..crate::loader::LoadError::default()
    }
}

/// The add path's refusal for a retired field, at any status.
fn add_refusal(rel: &Path, name: &str, spans: &TaskCallSpans) -> crate::loader::LoadError {
    let hint = if name.starts_with("x-") {
        "write the field that replaced it".to_owned()
    } else {
        format!("write `x-{name}` instead")
    };
    crate::loader::LoadError {
        file: rel.to_path_buf(),
        line: spans.field_line(name),
        message: format!("retired field `{name}` cannot be filed"),
        hints: vec![hint],
        ..crate::loader::LoadError::default()
    }
}

/// `marker` without `names` in its `fields` and `extras` dictionaries.
fn without_fields(marker: &HVal, names: &[&str]) -> HVal {
    let Some(map) = marker.as_dict() else {
        return marker.clone();
    };
    let mut out = map.clone();
    for section in ["fields", "extras"] {
        if let Some(HVal::Dict(entries)) = out.get_mut(section) {
            entries.retain(|key, _| !names.contains(&key.as_str()));
        }
    }
    HVal::Dict(out)
}

/// The [`LoadItem`] that [`collect_items`](super::collect_items) would walk a
/// file at project-relative `rel` as: the folder-derived tags and nesting depth
/// of the first configured root that contains it. A path outside every root
/// derives neither, the same tags and depth a file written outside the roots
/// would carry once it landed there, which is nothing.
pub(super) fn item_at(root: &Path, config: &Config, rel: &Path) -> LoadItem {
    let (folder_tags, depth) = derivation(config, rel);
    LoadItem {
        file: root.join(rel),
        rel: rel.to_path_buf(),
        folder_tags,
        depth,
    }
}

/// The folder-derived tags and nesting depth [`item_at`] would give a file at
/// project-relative `rel`. They come from the first configured root that
/// admits it, with the root path normalized, or neither when no root does. A
/// root admits a file under its directory that its `exclude` globs do not
/// match.
pub(crate) fn derivation(config: &Config, rel: &Path) -> (Vec<String>, u8) {
    config
        .tasks
        .roots
        .iter()
        .find_map(|spec| {
            let rel_within = spec.admits(rel)?;
            let deriver = RootDeriver::new(spec, &config.tasks.derive_tags);
            Some((
                deriver.tags_for(rel_within),
                crate::loader::derive::depth(rel_within),
            ))
        })
        .unwrap_or_default()
}

fn file_stem(file: &Path) -> String {
    file.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// Every marker the harvest emitted except the `mindtape.task` one, in document
/// order, as the [`Task::markers`] a check rule reads. The task marker itself is
/// the task, not a body marker, so it never appears here. An unlabelled marker
/// keeps `label: None`.
pub(crate) fn body_markers(harvested: &Harvest) -> Vec<BodyMarker> {
    harvested
        .markers
        .iter()
        .filter(|marker| marker.value.get("marker").and_then(HVal::as_str) != Some("mindtape.task"))
        .map(|marker| BodyMarker {
            label: marker.label.clone(),
            value: flatten_dates(marker.value.clone()),
        })
        .collect()
}

/// `value` with every [`HVal::Date`] replaced by its `YYYY-MM-DD` text.
///
/// The cache writes JSON, which has no date type, and [`HVal`] reads a
/// serialized date back as a string. A check would then see a `datetime` on a
/// cold load and a string on a warm one. The cold path flattens dates on the
/// way in, and both loads then hand the function the same tree.
fn flatten_dates(value: HVal) -> HVal {
    match value {
        HVal::Date(text) => HVal::Str(text),
        HVal::Array(items) => HVal::Array(items.into_iter().map(flatten_dates).collect()),
        HVal::Dict(map) => HVal::Dict(
            map.into_iter()
                .map(|(key, item)| (key, flatten_dates(item)))
                .collect(),
        ),
        other => other,
    }
}
