#import "/truth/prelude/2/lib.typ": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` goes when `cut-priority-from-the-core` lands.
#let impact = slot(
  "impact",
  kind: "int",
  prompt: "1-10, rises with how many paths go unexercised",
  example: 5,
)
#let confidence = slot(
  "confidence",
  kind: "float",
  prompt: "0-1, high: llvm-cov and cargo-crap counted, they did not guess",
  example: 0.9,
)
#let ease = slot(
  "ease",
  kind: "int",
  prompt: "1-10, falls with how many paths a test must construct",
  example: 6,
)

#show: task.with(
  title: slot(
    "title",
    prompt: "cover <function> in <path>",
    example: "Cover compare_due in crates/mindtape/src/sort.rs",
  ),
  x-kind: "test",
  priority: ice(impact: impact, confidence: confidence, ease: ease),
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: slot(
    "x-difficulty",
    kind: "int",
    prompt: "0-9 on the judgment scale",
    example: 2,
  ),
  x-assignee: "agent",
  tags: slot(
    "tags",
    kind: "list",
    prompt: "swept, coverage",
    default: ("stateless",),
    example: ("swept", "coverage", "stateless"),
  ),
)

== AS-IS

A function in this file sits inside the undertested band.

+ Run `just cover`, then `just advisory ask-refactoring`.
+ 🔴 #raw(slot("function", prompt: "the undertested function", example: "compare_due")) in #raw(slot("path", prompt: "repo-relative path of the file it lives in", example: "crates/mindtape/src/sort.rs")) is #slot("percent", kind: "text", prompt: "the function's covered lines as a percentage", example: "40")% covered at cyclomatic complexity #slot("complexity", kind: "text", prompt: "the function's cyclomatic complexity", example: "9"), inside this arm's band: complexity #slot("cc_floor", kind: "text", prompt: "the complexity floor the band starts at", example: "5") or above, coverage under #slot("cov_floor", kind: "text", prompt: "the coverage floor the band ends at", example: "60")%.

Nothing else reports this: `just cover` gates the workspace total only, and a
file-shaped signal cannot see a function nobody exercises inside a well-covered
file. The sweep re-reads the signal every run, so the task is worth only as
much as that measurement still is.

== TO-BE

- 🟢 A re-run of `just cover`, then `just advisory ask-refactoring`, no longer names this
  function.

== Changes

- `crates/**/*_tests.rs`: exercise the paths nothing reaches. Take the branches
  that decide something first; `just mutants::sweep -f` on the same file says
  whether the new tests actually pin behavior.
- `.just/crap.just`: exclude the file from scoring in `CRAP_EXCLUDES`, with the
  reason beside it. An exclusion is file-shaped, with no per-function
  suppression, so its reason has to be good enough to drop the file from the
  `just crap::check` gate too.

== Out of scope

- Splitting the function: `just crap::check` already gates complexity, at 30 and
  against a committed baseline.
- The CRAP score `cargo crap` also prints: this repo's coverage makes it
  indistinguishable from complexity alone.

== Dogfood

Not applicable: a sweep finding changes no feature this repo could use.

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
