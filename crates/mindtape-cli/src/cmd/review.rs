//! `mt review <id>` stamps `reviewed:` with today's date.
//!
//! Resolves the task by slug, relative path, or absolute path, and refuses
//! terminal statuses. It writes the `reviewed:` slot via [`typst_edit`],
//! idempotent on the same day.
//!
//! The rewrite goes through [`crate::pre_write`] first. The command then refuses
//! a stamp that would leave the task invalid rather than landing it and
//! reporting it.

use crate::diag::Result;
use clap::Args;
use mindtape::{parse_ymd, today_iso};

use crate::diag::{Command, Diag, Hint, next_line};
use crate::pre_write;
use crate::task_edit::rewrite_field;
use crate::util;

/// Arguments for `mt review`.
#[derive(Args)]
pub struct ReviewArgs {
    #[command(flatten)]
    pub task: crate::cli::task_ref::TaskRef,
}

/// Run the `review` command.
///
/// # Errors
/// Returns an error if the task does not resolve, is terminal, or the file is
/// wrong-shaped (no `task.with(…)` call found).
pub fn run(args: &ReviewArgs) -> Result<()> {
    let project = util::open_warned()?;
    run_in(&project, &args.task.task, &today_iso())
}

fn run_in(project: &util::Project, reference: &str, today: &str) -> Result<()> {
    let (mut task, abs) = util::resolve_task(project, reference)?;

    if task.is_terminal(&project.config.tasks.status.terminal()) {
        return Err(Diag::refused("can't review a task with a terminal status")
            .value(&task.id)
            .hint(Hint::new("a finished task needs no review")));
    }

    if task.reviewed.as_deref() == Some(today) {
        println!("unchanged: {} was already reviewed today", task.id);
        return Ok(());
    }

    let updated = rewrite_field(&abs, "reviewed", &on_date(today)?)?;
    task.reviewed = Some(today.to_owned());
    pre_write::write_checked(project, &abs, updated, &task)?;
    util::report_change("reviewed", &task, today);
    println!("{}", next_line(Command::mt().word("eval").arg(&task.id)));
    Ok(())
}

/// `today`, a `YYYY-MM-DD` string, as the `on(y, m, d)` call `reviewed:` holds.
fn on_date(today: &str) -> Result<String> {
    let (year, month, day) = parse_ymd(today)
        .ok_or_else(|| Diag::failed("not a date in YYYY-MM-DD form").value(today))?;
    Ok(format!("on({year}, {month}, {day})"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use mindtape::test_support::PRELUDE;

    use super::{on_date, rewrite_field, run_in};
    use crate::test_util::make_project_with_lib;

    /// `source` with today's `reviewed:` stamp written in, as `mt review` does.
    fn stamp(source: &str, today: &str) -> crate::diag::Result<String> {
        let dir = mindtape::test_support::tempdir();
        let file = dir.path().join("task.typ");
        std::fs::write(&file, source).unwrap();
        rewrite_field(&file, "reviewed", &on_date(today)?)
    }

    const TASK_SOURCE: &str = mindtape::typst_task!(
        r#"(
  title: "Do thing",
  status: proposed(2026, 6, 1),
  priority: "low",
)

== Body
"#
    );

    const TASK_WITH_REVIEWED: &str = mindtape::typst_task!(
        r#"(
  title: "Do thing",
  status: proposed(2026, 6, 1),
  priority: "low",
  reviewed: on(2026, 1, 1),
)

== Body
"#
    );

    #[test]
    fn stamps_reviewed_whether_absent_or_present() {
        for source in [TASK_SOURCE, TASK_WITH_REVIEWED] {
            let stamped = stamp(source, "2026-06-18").unwrap();
            assert!(stamped.contains("reviewed: on(2026, 6, 18)"), "{stamped}");
            assert!(!stamped.contains("on(2026, 1, 1)"), "{stamped}");
        }
        // An absent stamp lands after the last field.
        let inserted = stamp(TASK_SOURCE, "2026-06-18").unwrap();
        assert!(inserted.contains("priority: \"low\",\n  reviewed: on(2026, 6, 18),"));
    }

    #[test]
    fn refuses_a_stamp_overridden_by_a_later_spread() {
        let source = mindtape::typst_task!(
            r#"(
  title: "Do thing",
  status: wip(2026, 6, 1),
  reviewed: on(2026, 1, 1),
  ..(reviewed: on(2026, 2, 1)),
)
"#
        );
        let (dir, project) = make_project_with_lib(PRELUDE, &[("a.typ", source)], "");
        let file = dir.path().join("tasks/a.typ");
        let (task, _) = crate::util::resolve_task(&project, "a").unwrap();
        assert_eq!(task.reviewed.as_deref(), Some("2026-02-01"));

        let error = run_in(&project, "a", "2026-06-18").unwrap_err();
        assert!(
            error
                .to_string()
                .ends_with("unexpected value for: 'reviewed'")
        );
        assert_eq!(std::fs::read_to_string(file).unwrap(), source);
    }

    #[test]
    fn errors_on_missing_task_call() {
        assert!(stamp("not a task file", "2026-06-18").is_err());
    }
}
