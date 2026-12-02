//! Where a candidate's main source evaluates.
//!
//! [`candidate_source_path`] keeps a destination under the project root at its
//! own path. An outside destination has no such path, so its source reads at a
//! reserved in-root path instead: the field door still harvests the marker,
//! and a package or absolute import resolves as it does from the task.

use std::path::{Component, Path, PathBuf};

/// The path a candidate's main source evaluates at.
pub(super) fn candidate_source_path(root: &Path, rel: &Path) -> PathBuf {
    if !escapes_root(rel) {
        return root.join(rel);
    }
    let name = rel
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("candidate.typ"));
    root.join(".mindtape").join("candidates").join(name)
}

/// Whether `rel`, resolved against the project root, leaves it.
fn escapes_root(rel: &Path) -> bool {
    if rel.is_absolute() {
        return true;
    }
    let mut depth = 0_usize;
    for component in rel.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::ParentDir if depth == 0 => return true,
            Component::ParentDir => depth -= 1,
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return true,
        }
    }
    false
}

#[cfg(test)]
#[path = "candidate_path_tests.rs"]
mod tests;
