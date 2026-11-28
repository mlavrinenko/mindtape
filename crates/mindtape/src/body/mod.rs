//! The shared per-source entry point for body-rule gating.
//!
//! [`crate::body::gate`] checks heading structure and [`crate::body::content_gate`] checks
//! section content. Both take one task's source and a pre-compiled rule set.
//! [`check_body_rules`] runs the two in the order `mt check` always has, so
//! `mt check` and the candidate seam ([`crate::validate::candidate`]) call one function
//! rather than each carrying its own copy of "run headers, then content." A
//! rule added to either gate reaches both callers for free.
//!
//! # Files
//!
//! - `content.rs`: config types for `[tasks.body.content]`.
//! - `content_gate/`: section-content gating, compiled from those rules.
//! - `gate.rs`: body-header gating, rule compilation and heading-tree matching.
//! - `headers.rs`: config types for `[tasks.body.headers]`.

pub(crate) mod content;
pub mod content_gate;
pub mod gate;
pub(crate) mod headers;

use crate::body::content_gate::{CompiledContentRule, check_content};
use crate::body::gate::{CompiledRule, check_headers};
use crate::config::Config;
use crate::filter::Filter;
use crate::model::Task;
use crate::validate::severity::Severity;
use crate::validate::violation::{ViolationKind, reads_of};
use crate::validate::{Location, Violation};

/// How loudly a body rule's breach reports. A body rule has no `severity`
/// key, so both gates report every breach at this one level.
pub(crate) const BODY_RULE_SEVERITY: Severity = Severity::Error;

/// Whether a body rule whose `when` is `when` applies to `task`. No `when`
/// means every task, and a `when` that fails to evaluate means none.
pub(crate) fn applies(when: Option<&Filter>, task: &Task, config: &Config) -> bool {
    when.is_none_or(|filter| filter.matches(task, config).unwrap_or(false))
}

/// One breach of a body rule: under the rule's `label`, at
/// [`BODY_RULE_SEVERITY`], reading the fields its `when` names.
pub(crate) fn body_violation(
    task: &Task,
    label: &str,
    message: String,
    location: Location,
    when: Option<&Filter>,
) -> Violation {
    Violation {
        task_id: task.id.clone(),
        field: label.to_owned(),
        message,
        location,
        severity: BODY_RULE_SEVERITY,
        kind: ViolationKind::Other,
        reads: reads_of(when),
        unknown: None,
        detail: None,
        dict_miss: None,
        hint: None,
    }
}

/// One source's compiled body rules, `[[tasks.body.headers.rules]]` and
/// `[[tasks.body.content.rules]]`, compiled once per run (`mt check`) or once
/// per write (the candidate seam) and handed to every [`check_body_rules`]
/// call that follows.
#[derive(Debug, Clone, Copy, Default)]
pub struct BodyRules<'a> {
    /// Compiled `[[tasks.body.headers.rules]]`.
    pub headers: &'a [CompiledRule],
    /// Compiled `[[tasks.body.content.rules]]`.
    pub content: &'a [CompiledContentRule],
}

/// Run the header-structure gate then the section-content gate over `task`'s
/// `source`, in that order, and return every violation either one reports.
#[must_use]
pub fn check_body_rules(
    task: &Task,
    source: &str,
    rules: BodyRules<'_>,
    config: &Config,
) -> Vec<Violation> {
    let mut violations = check_headers(task, source, rules.headers, config);
    violations.extend(check_content(task, source, rules.content, config));
    violations
}

#[cfg(test)]
mod tests;
