#import "/truth/prelude/2/lib.typ": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` goes when `cut-priority-from-the-core` lands.
#let impact = slot(
  "impact",
  kind: "int",
  prompt: "1-10, rises with what the unpinned line decides",
  example: 5,
)
#let confidence = slot(
  "confidence",
  kind: "float",
  prompt: "0-1, high: cargo-mutants ran the suite, it did not guess",
  example: 0.9,
)
#let ease = slot(
  "ease",
  kind: "int",
  prompt: "1-10, falls with how far the mutant sits from a seam",
  example: 6,
)

#show: task.with(
  title: slot(
    "title",
    prompt: "pin <function> in <path>",
    example: "Pin compare_due in crates/mindtape/src/sort.rs",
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
    prompt: "swept, mutants",
    default: ("stateless",),
    example: ("swept", "mutants", "stateless"),
  ),
)

== AS-IS

A mutation in this file survived, so nothing asserts on what the line decides.

+ Run `cargo mutants` over the file below.
+ 🔴 #raw(slot("function", prompt: "the mutated function", example: "compare_due")) in #raw(slot("path", prompt: "repo-relative path of the mutated file", example: "crates/mindtape/src/sort.rs")) survived a mutation at line #slot("line", kind: "text", prompt: "line number of the mutant", example: "88"): the suite still passed after #raw(slot("mutation", prompt: "cargo-mutants' own wording for the mutation, so it greps against missed.txt", example: "replace compare_due -> Ordering with Ordering::Equal")).

The line is covered, so something executes it, but nothing asserts on what it
decides. `just advisory ask-refactoring` filed this, and the sweep re-reads the signal
every run, so the task is worth only as much as that measurement still is.

#slot(
  "scope",
  kind: "text",
  prompt: "one sentence naming what that sweep covered",
  example: "That sweep ran 40 mutants across 1 file(s) (crates/mindtape/src/sort.rs) and left 1 unpinned.",
)

== TO-BE

- 🟢 `just mutants::sweep -f` on this file reports the mutant as caught, or
  `.config/mutants.toml` declares it uninteresting with a reason.

== Changes

- `crates/**/*_tests.rs`: write the assertion that kills the mutant, and assert
  on the behavior the mutated line decides, not on the literal it was replaced
  with. The assertion has to be one a reader would want anyway.
- `.config/mutants.toml`: declare the mutant uninteresting with a reason next to
  the entry instead. A written reason is the only thing that suppresses this
  finding on the next sweep; there is no ignore list anywhere else,
  deliberately.

== Out of scope

- A test that pins the replaced constant and nothing else: it moves the
  survivor without buying a regression net.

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
