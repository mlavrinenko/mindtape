#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a commit as a Typst record",
  x-kind: "refactor",
  x-priority: (
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

Commit rules use `evalexpr` over a `CommitRecord` and, for `scope = "task"`, a second walk over `TaskScope`.

+ Run `mt check --commit-msg`. `commit/expr.rs` parses `!tasks_only && !matches(subject, "^fixup! ")`.
+ Run `mt check --commits`. `commit/task_expr.rs` adds `head()`, `staged()`, `worktree()`, `exists`, `named`, `retires-other`, `records-other` and `into()`.
+ 🔴 A commit field and a task field cannot meet in one expression, because the two walks read different trees.

== TO-BE

- 🟢 A commit is a record: `subject`, `refs`, `files`, `trailers`, `tasks-only`, `in-range`, `is-merge`, plus the task-scope facts when the scope has one.
- 🟢 `matches(subject, "re")` becomes `subject.contains(regex("re"))`, `has(refs)` becomes `refs.len() > 0`, and `count(files, "glob")` a `files.filter(…).len()`.
- 🟢 `into("done")` stays a prelude function, because it reads the staged and head task states.
- 🟢 30 commit tests and 14 config tests are rewritten to the record.

```toml
[[commits.rules]]
when = 'not tasks-only and not subject.contains(regex("^(fixup|squash|amend)! "))'
```

== Changes

- `crates/mindtape/src/commit/expr.rs`: `CommitExpr::parse` compiles one query of the commit record.
- `crates/mindtape/src/commit/task_expr.rs`: the task-scope facts become record fields and two prelude functions.
- As built, `count(files, …)` uses the surviving `count_paths(files, …)` spelling, and a task-scope wrapper reads the task record's `status.name` for a lifecycle comparison.
- `crates/mindtape/src/commit/tip.rs`: the `scope = "tip"` filter reads the task record the swap built.
- `crates/mindtape/src/commit/expr_tests.rs` and `task_expr_tests.rs`: 31 expressions rewritten.
- `.mindtape/config.toml`, and the `rules`, `own-kind`, `docs-shapes` and `api-service` example configs: the commit rules and `on.flip` hooks, in this commit, so the hook that runs this suite still parses.


== Out of scope

- The commit-msg and range plumbing: `mt check` decides what a rule sees.
- The `Refs:` trailer parser.

== Dogfood

This repo's own `[[commits.rules]]` and the `verify-when` on its commit hook are the fixtures.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a commit rule reads values the project can name instead of a walk this crate owns].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
