#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Restore the suggestion in commit-rule expression problems",
  x-kind: "dev",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 1,
  estimate: (src-files: 3),
  tags: ("found", "cli"),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: helps[an unknown dict reads the same in a commit rule as in a filter],
      cheap-adoption: neutral,
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: done(
    2026,
    10,
    8,
  )[`commit_expr_problem` and `task_expr_problem` return Problem. An unknown path set carries its nearest name.],
)

== AS-IS

+ Dropping the did-you-mean clause when commit 2 moved suggestions to Unknown data
+ 🔴 #raw("crates/mindtape/src/commit/expr.rs"): `commit_expr_problem` and `task_expr_problem` return plain strings, so an unknown in\_dict in a commits.rules expression loses its did-you-mean and choices hints

```
pub(crate) fn commit_expr_problem(source: &str, config: &Config) -> Option<String>
pub(crate) fn task_expr_problem(source: &str, config: &Config) -> Option<String>
```

This fell outside the task that surfaced it, so I filed it here rather than
leave it in a closing report no one rereads. It belongs in
#raw("crates/mindtape/src/commit/expr.rs").

== TO-BE

- 🟢 An unknown path set in a commit rule prints hint lines with the nearest dict and the dicts to choose from.

== Changes

- `crates/mindtape/src/commit/expr.rs`, `crates/mindtape/src/commit/task_expr.rs`: return Problem, not String.
- `crates/mindtape/src/config/commits.rs`: prefix with Problem::under.

== Rollback

- Revert the commit.

== Out of scope

- Other expression kinds.

== Dogfood

Not applicable: no commit rule here names a path set.
