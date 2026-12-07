#import "/truth/prelude/2/lib.typ": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` goes when `cut-priority-from-the-core` lands.
#let impact = slot(
  "impact",
  kind: "int",
  prompt: "1-10, rises with what staying unfiled costs",
  example: 4,
)
#let confidence = slot(
  "confidence",
  kind: "float",
  prompt: "0-1, high: the evidence below is quoted, not recalled",
  example: 0.9,
)
#let ease = slot(
  "ease",
  kind: "int",
  prompt: "1-10, falls with how far the fix reaches",
  example: 7,
)

#show: task.with(
  title: slot(
    "title",
    prompt: "what should change, imperative verb first",
    example: "Silence the cargo machete banner in the machete gate",
  ),
  x-kind: "dev",
  priority: ice(impact: impact, confidence: confidence, ease: ease),
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: slot(
    "x-difficulty",
    kind: "int",
    prompt: "0-9 on the judgment scale",
    example: 1,
  ),
  links: slot(
    "links",
    kind: "links",
    prompt: "one `surfaced-by` edge to the task that surfaced this finding, plus any others",
    example: (
      (
        kind: "surfaced-by",
        task: "route-an-out-of-scope-finding-into-a-filed-task.typ",
      ),
    ),
  ),
  tags: slot(
    "tags",
    kind: "list",
    prompt: "found, plus an area tag, and `stateful` or `stateless`",
    default: ("found", "stateless"),
    example: ("found", "tooling", "stateless"),
  ),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ #slot(
    "context",
    kind: "raw",
    prompt: "what you were doing when you noticed this, one line",
    example: "Running `just check` while fixing the sort order",
  )
+ 🔴 #raw(slot("path", prompt: "repo-relative path the finding is about", example: "Justfile")): #slot(
    "observation",
    kind: "raw",
    prompt: "what is wrong, stated as one fact",
    example: "the `machete` recipe prints two banner lines on every clean run",
  )

#slot(
  "evidence",
  kind: "raw",
  prompt: "the evidence, quoted verbatim from what it printed — command output, a grep hit, a line count",
  example: ````typ
  ```
  Analyzing dependencies of crates in this directory...
  cargo-machete didn't find any unused dependencies in this directory. Good job!
  ```
  ````,
)

== TO-BE

#slot(
  "to-be",
  kind: "raw",
  prompt: "Bullets opening with 🟢: how it should work, behave and feel once this lands, plus a fenced example",
  example: ````typ
  - 🟢 A clean `just lint::machete` prints nothing, and a dirty one prints the unused crates.

  ```
  $ just lint::machete
  error: unused crate `serde` in crates/mindtape
  ```
  ````,
)

== Changes

#slot(
  "changes",
  kind: "raw",
  prompt: "One bullet per file: `path`, then what changes there",
  example: ```typ
  - `Justfile`: send the banner to `/dev/null` and keep the exit code.
  ```,
)

== Out of scope

#slot(
  "out-of-scope",
  kind: "raw",
  prompt: "Bullets: what not to touch, and why",
  example: ```typ
  - The other gates' output. Each noisy gate gets its own finding.
  ```,
)

== Dogfood

#slot(
  "dogfood",
  kind: "raw",
  prompt: "How this repo will use the change, or Not applicable and why",
  example: ```typ
  Every `just check` in this repo prints one line fewer per clean run.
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
