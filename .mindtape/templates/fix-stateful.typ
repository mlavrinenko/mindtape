#import "/truth/prelude/2/lib.typ": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` goes when `cut-priority-from-the-core` lands.
#let impact = slot("impact", kind: "int", default: 5)
#let confidence = slot("confidence", kind: "float", default: 0.8)
#let ease = slot("ease", kind: "int", default: 5)

#show: task.with(
  title: slot(
    "title",
    prompt: "Task title, imperative verb first",
    example: "Sort tasks without a due date last",
  ),
  x-kind: "fix",
  priority: ice(impact: impact, confidence: confidence, ease: ease),
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: slot("x-difficulty", kind: "int", default: 3),
  tags: slot(
    "tags",
    kind: "list",
    prompt: "Area tags; this template defaults `stateful`",
    default: ("stateful",),
  ),
)

== AS-IS

#slot(
  "as-is",
  kind: "raw",
  prompt: "One plain line that carries the essence first, then numbered steps anyone can follow, commands in backticks; open the step that shows the defect with 🔴 and quote what it printed",
  example: ````typ
  A task without a `due` sorts first, above the one due tomorrow.

  + Run `mt ls --sort due:asc` in a project where some tasks have no `due`.
  + 🔴 The undated tasks print first:

  ```
  $ mt ls --sort due:asc
  undated-task
  dated-task  due: 2026-11-03
  ```
  ````,
)

== Environment

#slot(
  "environment",
  kind: "raw",
  prompt: "Bullets: the `mt --version` or commit, and the platform, where the AS-IS steps reproduce",
  example: ```typ
  - `mt` built from `main` at the commit that filed this, on Linux.
  ```,
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  prompt: "Bullets opening with 🟢: how it should work, behave and feel once this lands, plus a fenced example",
  example: ````typ
  - 🟢 A task without a `due` sorts after every dated task, in either direction.

  ```
  $ mt ls --sort due:asc
  dated-task  due: 2026-11-03
  undated-task
  ```
  ````,
)

== Changes

#slot(
  "changes",
  kind: "raw",
  prompt: "One bullet per file: `path`, then what changes there; the red test first",
  example: ```typ
  - `crates/mindtape/src/sort_tests.rs`: the red test first, a missing `due` sorting last.
  - `crates/mindtape/src/sort.rs`: order a missing `due` after every present one.
  ```,
)

== Rollback

#slot(
  "rollback",
  kind: "raw",
  prompt: "How to undo the change: the command, the migration back, or the flag to flip",
  example: ```typ
  - Revert the commit; nothing else reads the new field.
  ```,
)

== Out of scope

#slot(
  "out-of-scope",
  kind: "raw",
  prompt: "Bullets: what not to touch, and why",
  example: ```typ
  - The other date fields. Each gets its own task once someone asks for it.
  ```,
)

== Dogfood

#slot(
  "dogfood",
  kind: "raw",
  prompt: "How this repo will use the change, or Not applicable and why",
  example: ```typ
  This repo's `mt ls --sort due:asc` lists the dated backlog first.
  ```,
)

== Goals

#slot(
  "goals",
  kind: "raw",
  required: true,
  prompt: "Under `== Goals`, rate every goal: one `#Helps` with a reason, then `#Neutral` for the rest",
  example: ```typ
  + #Helps(adopter, to: guide-the-implementer)[because one template slot carries the whole goal block].
  + #Neutral(read-tasks-at-a-glance, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
  ```,
)
