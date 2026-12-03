//! Validate a rendered task *before* a writer writes it
//! (`truth/tasks/2026-09/mt-add-writes-an-invalid-task-before-it-validates-one.typ`).
//!
//! [`load_project`](crate::load_project) answers "what do the files on disk
//! say". This module answers "what would they say if this one more file
//! landed here", without landing it. A writer (`mt add`) renders into a
//! buffer, asks [`check_candidate`], and only then commits the buffer to its
//! path. A rejected write leaves the project as it was.
//!
//! [`check_candidates`] asks the same question of many buffers at once, for
//! the writers whose unit of work is a batch (`mt import`, `mt link`,
//! `mt recur --advance`). It is not a convenience wrapper over a loop: the
//! rules that span tasks have no answer for one member of a batch taken alone.
//!
//! The check evaluates the candidate exactly where it would live.
//! [`Candidate::rel`] is the file id Typst resolves relative imports against,
//! and the loader reads the folder-derived tags and nesting depth off that
//! same path. What makes this possible without a file is
//! [`World::with_main_source`](typst_world::World::with_main_source), which
//! holds the main source in memory and reads every import from disk.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use typst_harvest::{HVal, HarvestWorld, harvest};
use typst_world::project_file_id;

use crate::body::{BodyRules, check_body_rules};
use crate::config::Config;
use crate::link::acyclic_kinds;
use crate::loader::{LoadError, StatePackages};
use crate::model::task_spans::TaskCallSpans;
use crate::model::{BodyMarker, Task};
use crate::validate::Violation;

use super::candidate_path::candidate_source_path;

pub use super::candidate_add::{field_candidate, policy_candidate};

/// A task source that does not exist on disk, with the path a writer would
/// give it. That path is project-relative, or absolute when the destination
/// lies outside the project and has no relative path to give.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    /// Destination path. An outside destination still evaluates the marker at
    /// a reserved in-root path, and the error keeps this file.
    pub rel: &'a Path,
    /// The rendered task source, exactly as the writer would write it.
    pub source: &'a str,
}

/// A candidate that evaluated, and what the project makes of it.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The task the candidate would load as, once written.
    pub task: Task,
    /// The violations naming that task, with every candidate in the same batch
    /// already standing beside the rest of the project.
    pub violations: Vec<Violation>,
    /// The breaches the batch opens or closes on a task it never writes, a
    /// link cycle or a rule reading the whole set. They name the other task
    /// and are the same for every candidate of the batch. They refuse the
    /// write as a candidate's own do. A caller prints them once per batch.
    pub elsewhere: Vec<Violation>,
}

/// Validate `candidate` against `existing` as if a writer had already put it at
/// [`Candidate::rel`], returning the violations that name the candidate itself,
/// then those the write raises on another task ([`Checked::elsewhere`]).
///
/// `existing` holds the project's already-loaded tasks, so no second load
/// happens here. The check replaces any task already at `rel`, which makes a
/// rewrite count as a rewrite rather than as a duplicate id.
///
/// `body_rules` holds `mt check`'s own header ([`crate::body::gate`]) and
/// content ([`crate::body::content_gate`]) rules. The caller compiles them once
/// and this function runs them over `candidate.source` directly, the
/// candidate's own text rather than a loaded file's, beside
/// [`crate::validate::validate`]. This function also refuses a body-rule breach
/// that `mt check` would report, before anything reaches disk.
///
/// # Errors
/// Returns a [`LoadError`] when the source fails to evaluate or harvests no
/// `mindtape.task` marker. Both are failures of the source, not of the project.
pub fn check_candidate(
    root: &Path,
    config: &Config,
    existing: &[Task],
    candidate: Candidate<'_>,
    body_rules: BodyRules<'_>,
) -> Result<Vec<Violation>, LoadError> {
    check_candidates(
        root,
        config,
        existing,
        std::slice::from_ref(&candidate),
        body_rules,
    )
    .into_iter()
    .next()
    // One answer per candidate, and exactly one candidate was asked about;
    // the fallback is unreachable rather than a policy.
    .map_or_else(
        || Ok(Vec::new()),
        |result| {
            result.map(|mut ok| {
                ok.violations.append(&mut ok.elsewhere);
                ok.violations
            })
        },
    )
}

/// Validate a whole batch of candidates as if a writer had written every one of
/// them, answering one entry per candidate in input order.
///
/// The check runs over a batch together rather than one at a time. The rules
/// that span tasks cannot answer for one candidate without the others: id
/// uniqueness, edge resolution and cardinality, cycles, and the dependency
/// ranks a `required` filter reads. `mt link --apply` merging an adjacency map
/// and `mt recur --advance` chaining occurrences that name their predecessor
/// are both batches whose members only make sense as a set.
///
/// Failure stays per entry, though. A candidate that does not evaluate gets
/// its own `Err` and simply never joins the set. One unparseable entry does
/// not cost the rest their verdict.
///
/// The check replaces every task already sitting at one of the candidates'
/// paths. A batch of rewrites then counts as rewrites rather than as duplicate
/// ids.
///
/// `body_rules` holds `mt check`'s own header and content rules
/// ([`crate::body`]). The caller compiles them once for the whole batch, and
/// this function runs them over each candidate's own `source`, never over an
/// existing task's. A body-rule breach already on disk cannot leak onto an
/// unrelated candidate.
#[must_use]
pub fn check_candidates(
    root: &Path,
    config: &Config,
    existing: &[Task],
    candidates: &[Candidate<'_>],
    body_rules: BodyRules<'_>,
) -> Vec<Result<Checked, LoadError>> {
    check_candidates_mode(
        CheckInput {
            root,
            config,
            existing,
            candidates,
            body_rules,
        },
        false,
    )
}

/// [`check_candidates`] for `mt add`, where a retired name fails at any status.
#[must_use]
pub fn check_candidates_add(
    root: &Path,
    config: &Config,
    existing: &[Task],
    candidates: &[Candidate<'_>],
    body_rules: BodyRules<'_>,
) -> Vec<Result<Checked, LoadError>> {
    check_candidates_mode(
        CheckInput {
            root,
            config,
            existing,
            candidates,
            body_rules,
        },
        true,
    )
}

/// One candidate batch and the project it lands in.
#[derive(Clone, Copy)]
struct CheckInput<'a> {
    root: &'a Path,
    config: &'a Config,
    existing: &'a [Task],
    candidates: &'a [Candidate<'a>],
    body_rules: BodyRules<'a>,
}

fn check_candidates_mode(input: CheckInput<'_>, strict: bool) -> Vec<Result<Checked, LoadError>> {
    let CheckInput {
        root,
        config,
        existing,
        candidates,
        body_rules,
    } = input;
    let mut harvested: Vec<Result<Task, LoadError>> = candidates
        .iter()
        .map(|candidate| harvest_candidate_mode(root, config, *candidate, strict))
        .collect();

    let replaced: HashSet<&Path> = candidates.iter().map(|candidate| candidate.rel).collect();
    let mut tasks: Vec<Task> = existing
        .iter()
        .filter(|task| !replaced.contains(task.file.as_path()))
        .cloned()
        .collect();
    tasks.extend(
        harvested
            .iter()
            .filter_map(|result| result.as_ref().ok())
            .cloned(),
    );
    tasks.sort_by(|left, right| left.id.cmp(&right.id));
    crate::graph::dep_rank::annotate(&mut tasks, config);
    crate::waits::annotate(&mut tasks, config, root);
    crate::estimate_queries::annotate(&mut tasks, config, root);
    crate::collect::annotate(&mut tasks, config);
    for result in &mut harvested {
        if let Ok(task) = result
            && let Some(annotated) = tasks.iter().find(|candidate| candidate.file == task.file)
        {
            task.derived.clone_from(&annotated.derived);
        }
    }
    let violations = crate::validate::validate(&tasks, config);
    let ids: HashSet<&str> = harvested
        .iter()
        .filter_map(|result| result.as_ref().ok())
        .map(|task| task.id.as_str())
        .collect();
    let closed = elsewhere_violations(existing, config, &ids, &violations);

    harvested
        .into_iter()
        .zip(candidates)
        .map(|(result, candidate)| {
            result.map(|task| {
                let mut task_violations: Vec<Violation> = violations
                    .iter()
                    .filter(|violation| violation.task_id == task.id)
                    .cloned()
                    .collect();
                task_violations.extend(check_body_rules(
                    &task,
                    candidate.source,
                    body_rules,
                    config,
                ));
                Checked {
                    violations: task_violations,
                    elsewhere: closed.clone(),
                    task,
                }
            })
        })
        .collect()
}

/// The add path's retirement refusal for `candidate`, or `None` when it leaves
/// the retirement list alone. The add path refuses a retired name at any
/// status. An eval or missing-marker failure reads as no refusal, so
/// `mt add --no-verify` keeps its other semantics.
#[must_use]
pub fn retired_candidate(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
) -> Option<LoadError> {
    let harvested = eval_marker(root, config, candidate, None).ok()?;
    let marker = harvested.task?;
    let spans = TaskCallSpans::parse(candidate.source);
    crate::loader::add_retired_refusal(candidate.rel, &marker, &spans, config)
}

/// Whether `violation` is a breach only the set around a task can cause or
/// cure. Such a breach is a link cycle on an acyclic kind, or a rule whose
/// expression reads the whole set (`count(...)`, `ready`, `topo`). It is also
/// an edge to a task that is not in the set. A task checked apart from its
/// backlog drops these, as the task cannot fix them. It also drops a rule
/// skipped for lack of git, a breach of the config reported once at its entry.
#[must_use]
pub fn reads_set_breach(config: &Config, violation: &Violation) -> bool {
    crate::validate::links::is_unresolved(violation)
        || violation.kind == crate::validate::violation::ViolationKind::SkippedRule
        || acyclic_kinds(&config.tasks.links).contains(&violation.field.as_str())
        || crate::rules::set_labels(config).contains(&violation.field)
}

/// The violations the batch opens or closes elsewhere that `validate` names on
/// a task outside it. Such a violation is a link cycle, or a `[[tasks.rules]]`
/// breach whose `assert` reads the whole set (`count(...)`, or the `links:`
/// graph through `ready`/`blocked`/`blocks`/`topo`).
///
/// Both share the same shape: a fact about a task outside the batch that only
/// changed because a candidate did. Both go to every candidate's
/// [`Checked::elsewhere`], worded as `mt check` words them and naming the task
/// they are on. A cycle reports on its first member, which need not be a task
/// the batch writes. Filtering by candidate id alone drops it, and the write
/// then lands a graph `mt check` rejects on a neighbour. A WIP-cap rule the
/// batch pushes over its cap reports on the task(s) already occupying it, which
/// the batch never touched. Either kind the project already carried before the
/// batch is not the batch's doing and never counts.
fn elsewhere_violations(
    existing: &[Task],
    config: &Config,
    ids: &HashSet<&str>,
    after: &[Violation],
) -> Vec<Violation> {
    let acyclic = acyclic_kinds(&config.tasks.links);
    let rule_labels = crate::rules::labels(config);
    let elsewhere: Vec<&Violation> = after
        .iter()
        .filter(|violation| {
            !ids.contains(violation.task_id.as_str())
                && (acyclic.contains(&violation.field.as_str())
                    || rule_labels.contains(&violation.field))
        })
        .collect();
    if elsewhere.is_empty() {
        return Vec::new();
    }
    let mut before_tasks = existing.to_vec();
    before_tasks.sort_by(|left, right| left.id.cmp(&right.id));
    let before = crate::validate::validate(&before_tasks, config);
    elsewhere
        .into_iter()
        .filter(|violation| {
            !before.iter().any(|old| {
                old.task_id == violation.task_id
                    && old.field == violation.field
                    && old.message == violation.message
            })
        })
        .cloned()
        .collect()
}

/// Evaluate `candidate`'s source at its destination path and build the [`Task`]
/// it would load as. Identity comes from the stem, folder-derived tags and
/// depth from the path, and the body with its markers from the source.
///
/// # Errors
/// Returns a [`LoadError`] when the world fails to build, evaluation fails, or
/// the source carries no `mindtape.task` marker.
pub fn harvest_candidate(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
) -> Result<Task, LoadError> {
    harvest_candidate_mode(root, config, candidate, false)
}

/// [`harvest_candidate`] under the add path's strict retirement rule, which
/// refuses a retired name at any status.
fn harvest_candidate_mode(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
    strict: bool,
) -> Result<Task, LoadError> {
    harvest_source_mode(root, config, candidate, None, strict)?
        .task
        .ok_or_else(|| LoadError {
            file: candidate.rel.to_path_buf(),
            message: "source harvested no task marker".to_owned(),
            ..LoadError::default()
        })
}

/// Harvest one source with a commit state's own package files tried first. A
/// past tree's imports then resolve against that tree's `lib/`. The result
/// carries every project file the evaluation read, which a caller that caches
/// the task keys its reuse by ([`crate::commit::state_cache`] does).
pub(crate) fn harvest_source_with(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
    packages: Option<StatePackages>,
) -> Result<HarvestedSource, LoadError> {
    harvest_source_mode(root, config, candidate, packages, false)
}

/// [`harvest_source_with`] with `strict` selecting the add path's retirement
/// rule over the load path's terminal allowance.
fn harvest_source_mode(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
    packages: Option<StatePackages>,
    strict: bool,
) -> Result<HarvestedSource, LoadError> {
    let harvested = eval_marker(root, config, candidate, packages)?;
    let task = match harvested.task {
        Some(marker) => {
            let at = if strict {
                crate::loader::task_at_strict
            } else {
                crate::loader::task_at
            };
            Some(at(
                root,
                config,
                candidate.rel,
                crate::loader::BodyMarkers {
                    task: &marker,
                    body: &harvested.body,
                },
                candidate.source,
            )?)
        }
        None => None,
    };
    Ok(HarvestedSource {
        task,
        dependencies: harvested.dependencies,
    })
}

/// What one candidate's evaluation yielded: the task it loads as, when its
/// source carries a task marker, and the project files the harvest read.
pub(crate) struct HarvestedSource {
    /// The task, or `None` for a source that emitted no `mindtape.task` marker,
    /// the way the loader reads a `.typ` beside the tasks that is not one.
    pub(crate) task: Option<Task>,
    /// Every project-local file the evaluation read, relative to the root
    /// ([`typst_harvest::Harvest::dependencies`]). An imported module's bytes
    /// decide the markers the task carries. A reuse key needs the same list.
    pub(crate) dependencies: Vec<PathBuf>,
}

/// What one harvest of a candidate yields: the marker that makes it a task,
/// every other marker its body emitted in document order, and the project
/// files it read. They travel together because the task builder needs the
/// markers and the caller that caches the task needs the imports.
pub(super) struct Harvested {
    pub(super) task: Option<HVal>,
    body: Vec<BodyMarker>,
    dependencies: Vec<PathBuf>,
}

/// Evaluate the candidate source and return its `mindtape.task` marker, when it
/// has one, with the full body marker list and the project files it read. One
/// harvest provides all three. The candidate door then reads exactly the
/// markers a load of the written file would, and a caller that caches the
/// evaluation keys it by the same imports.
pub(super) fn eval_marker(
    root: &Path,
    config: &Config,
    candidate: Candidate<'_>,
    packages: Option<StatePackages>,
) -> Result<Harvested, LoadError> {
    let fail = |message: String| LoadError {
        file: candidate.rel.to_path_buf(),
        message,
        ..LoadError::default()
    };
    let root_abs = crate::canonical(root).unwrap_or_else(|_| root.to_path_buf());
    let id = project_file_id(&root_abs, &candidate_source_path(&root_abs, candidate.rel))
        .map_err(|err| fail(err.to_string()))?;
    let world = HarvestWorld::with_main_source(id, root_abs, candidate.source);
    let overrides = crate::loader::package_overrides(root, config);
    let world = match packages {
        Some(packages) => crate::loader::with_packages_and(world, &overrides, packages),
        None => crate::loader::with_packages(world, &overrides),
    };
    let world = world
        .with_input("mindtape-retired", config.tasks.retired.sys_input())
        .with_input("mindtape-declared", config.tasks.declared_sys_input());

    let harvested = harvest(&world).map_err(|err| {
        LoadError::harvest(candidate.rel.to_path_buf(), &err, candidate.source, config)
    })?;
    let task = harvested
        .with_marker("mindtape.task")
        .next()
        .map(|found| found.value.clone());
    Ok(Harvested {
        task,
        body: crate::loader::body_markers(&harvested),
        dependencies: harvested.dependencies,
    })
}

#[cfg(test)]
#[path = "candidate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "candidate_tests_body.rs"]
mod tests_body;

#[cfg(test)]
#[path = "candidate_tests_markers.rs"]
mod tests_markers;
