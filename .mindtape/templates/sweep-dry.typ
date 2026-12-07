#import "/truth/prelude/2/lib.typ": *

// One slot per ICE leaf feeds both `priority` and `x-priority`, so the two
// agree. `x-priority` goes when `cut-priority-from-the-core` lands.
#let impact = slot(
  "impact",
  kind: "int",
  prompt: "1-10, rises with the tokens an extraction saves",
  example: 5,
)
#let confidence = slot(
  "confidence",
  kind: "float",
  prompt: "0-1, short of high: a repeated shape can be a coincidence",
  example: 0.7,
)
#let ease = slot(
  "ease",
  kind: "int",
  prompt: "1-10, falls with how many files hold a copy",
  example: 6,
)

#show: task.with(
  title: slot(
    "title",
    prompt: "extract the clone at <path>:<line> (<N> copies)",
    example: "Extract the clone at crates/mindtape-cli/src/cmd/add/tests_subprocess.rs:40 (3 copies)",
  ),
  x-kind: "refactor",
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
    prompt: "swept, dry",
    default: ("stateless",),
    example: ("swept", "dry", "stateless"),
  ),
)

== AS-IS

One clone predates the dry gate, and extracting it saves tokens.

+ Run `just advisory ask-refactoring`.
#slot(
  "measured",
  kind: "raw",
  prompt: "one 🔴 line with the copies, files, tokens and gain, then the locations as a nested list",
  example: ```typ
  + 🔴 This clone appears 3 times across 2 files, 62 jscpd tokens at most. Extracting it saves about 99 tokens net of the helper and its calls.
    - #raw("crates/mindtape-cli/src/cmd/add/tests_subprocess.rs:40")
  ```,
)

The first copy reads:

#slot(
  "snippet",
  kind: "raw",
  prompt: "the first copy's first lines, verbatim, in a rust code block",
  example: ````typ
  ```rust
  let project = util::open()?;
  util::warn_errors(&project.outcome);
  ```
  ````,
)

`just lint::dry` fails a new clone, and `.config/jscpd-baseline.json` lists
this one as older than the gate. Its reason in
`.config/jscpd-baseline-reasons.json` names an extraction, so the arm files
it. The arm joins jscpd's pairs into a family by fragment, so a location may
belong to a neighboring window.

== TO-BE

- 🟢 The clone lives in one helper, or its copies carry a `jscpd:ignore`
  marker whose comment says why they match, and `just lint::dry-baseline` has
  dropped it from the baseline.

== Changes

#slot(
  "remedy",
  kind: "raw",
  prompt: "one bullet naming the first copy's file in backticks: extract a helper, or mark the copies as intended",
  example: ```typ
  - `crates/mindtape-cli/src/cmd/add/tests_subprocess.rs` and every other file the AS-IS lists: extract a helper and call it from each copy, or mark the copies as intended with `// jscpd:ignore-start` and `// jscpd:ignore-end` and a comment saying why the match is a coincidence. Either way, re-mint the baseline with `just lint::dry-baseline` in the same commit.
  ```,
)
- `crates/**/*_tests.rs`: in tests, a fixture or setup function is the helper.
  A test still reads top to bottom when the helper's name says what it sets up.

== Out of scope

- Other clones in the same files. Each has its own task, or none.
- The gate's threshold and modes.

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
