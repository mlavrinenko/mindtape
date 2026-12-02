//! Where a candidate outside the project root evaluates.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use super::candidate_source_path;

#[test]
fn an_in_root_destination_keeps_its_path() {
    assert_eq!(
        candidate_source_path(Path::new("/project"), Path::new("tasks/t.typ")),
        Path::new("/project/tasks/t.typ")
    );
}

#[test]
fn an_escaping_destination_reads_at_a_reserved_path() {
    let relative = candidate_source_path(Path::new("/project"), Path::new("../outside/t.typ"));
    assert_eq!(relative, Path::new("/project/.mindtape/candidates/t.typ"));
    let absolute = candidate_source_path(Path::new("/project"), Path::new("/outside/t.typ"));
    assert_eq!(absolute, Path::new("/project/.mindtape/candidates/t.typ"));
}
