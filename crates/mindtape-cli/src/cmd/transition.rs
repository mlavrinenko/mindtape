//! A rename, folder move or deletion changes both the task set and its links.
//! Compute expected links from the loaded values, independently of the source walk.

use std::collections::HashSet;
use std::path::Path;

use mindtape::Task;
use mindtape::link::kind_targets_tasks;
use typst_cleanup::Rewrite;

use crate::diag::{Diag, Result};
use crate::pre_write::{self, Pending};
use crate::util::{Project, canonical_source};

pub(super) fn format_rewrites(project: &Project, rewrites: &mut [Rewrite]) {
    for rewrite in rewrites {
        rewrite.contents = canonical_source(&project.config, std::mem::take(&mut rewrite.contents));
    }
}

pub(super) fn verify(
    project: &Project,
    world: &[Task],
    removed: &[&Path],
    moved: Option<(&Task, &str)>,
    rewrites: &[Rewrite],
) -> Result<Vec<Task>> {
    let destination = moved.map(|(task, _)| project.root.join(&task.file));
    let mut pending = Vec::new();
    if let Some(((_, source), file)) = moved.zip(destination.as_deref()) {
        pending.push(Pending { file, source });
    }
    pending.extend(rewrites.iter().map(|rewrite| Pending {
        file: &rewrite.abs,
        source: &rewrite.contents,
    }));
    let mut actual = pre_write::verify_change(project, world, removed, &pending)?.into_iter();
    let mut verified = Vec::with_capacity(pending.len());
    if let Some((task, _)) = moved {
        let evaluated = pre_write::verify_edit(task, actual.next())?;
        if destination
            .as_deref()
            .is_some_and(|path| project.holds(path))
        {
            verified.push(evaluated);
        }
    }
    let target = verified
        .first()
        .map(|task| (task.file.clone(), task.id.clone()));
    let removed: HashSet<_> = removed.iter().copied().collect();
    for rewrite in rewrites {
        let mut expected = original(world, &rewrite.rel)?.clone();
        expected.links.retain_mut(|link| {
            let path = mindtape::resolve_link_path(&expected.file, &link.task);
            let Some(path) = path.filter(|path| {
                removed.contains(path.as_path())
                    && kind_targets_tasks(&link.kind, &project.config.tasks.links)
            }) else {
                return true;
            };
            // A strip and a history pointer both remove the evaluated edge.
            let Some((to, stem)) = &target else {
                return false;
            };
            link.task = if path.parent() == to.parent() {
                super::rewrite::retarget_raw(&link.task, stem)
            } else {
                relative_link(&expected.file, to)
            };
            true
        });
        verified.push(pre_write::verify_edit(&expected, actual.next())?);
    }
    Ok(verified)
}

pub(super) fn original<'a>(world: &'a [Task], file: &Path) -> Result<&'a Task> {
    world
        .iter()
        .find(|task| task.file == file)
        .ok_or_else(|| Diag::failed("can't find the task to move or rewrite").at_file(file))
}

pub(super) fn relative_link(file: &Path, target: &Path) -> String {
    let parent = file.parent().unwrap_or(Path::new(""));
    mindtape::slash_path(&mindtape::relative_target(parent, target))
}
