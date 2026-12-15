//! Fixtures over a task's typed `links:` edge list.

/// One link edge, the fixture the link tests build.
#[cfg(test)]
pub(super) fn edge(target: &str, kind: &str) -> crate::link::Link {
    crate::link::Link {
        task: target.to_owned(),
        kind: kind.to_owned(),
        note: None,
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
