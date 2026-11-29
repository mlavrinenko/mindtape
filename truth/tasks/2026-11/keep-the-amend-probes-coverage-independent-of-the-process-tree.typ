#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Keep the amend probe's coverage independent of the process tree",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

The amend probe reads the live process chain. Its coverage depends on the tree's depth.

+ Run `just cover` in a worktree, as `just fork` and `just land` require.
+ 🔴 `crates/mindtape/src/commit/amend.rs:82` `amending` records 90% coverage instead of 100%, because the loop hits `MAX_DEPTH` before `process(pid)` returns `None`, so the `break` arm never runs.
+ 🔴 `just crap baseline` re-mints the entry at the lower score, and the ratchet stays loosened for every later run.
+ 🔴 The leaf that re-minted it had not touched `amend.rs`: `d16fe057` moved `amending` from 100% to 90% while working on `mt add`.

```console
$ git show 546a07e0:.config/crap-baseline.json | jq '.entries[] | select(.function=="amending") | .coverage'
100
$ git show 02f4bddb:.config/crap-baseline.json | jq '.entries[] | select(.function=="amending") | .coverage'
90
```

== Environment

- `main` at 4aa299b2, `just cover` run inside `../mindtape-1yt`, on Linux.
- The same tree in the main checkout records 100%.

== TO-BE

- 🟢 `amending`'s coverage does not depend on the depth of the process tree the run happens in.
- 🟢 A worktree's `just cover` and the main checkout's agree on every entry in `.config/crap-baseline.json`.
- 🟢 The baseline records `amending` at 100% again.

```json
{ "file": "crates/mindtape/src/commit/amend.rs", "function": "amending", "coverage": 100.0 }
```

== Changes

- `crates/mindtape/src/commit/amend.rs`: split the walk from the decision, so the `break` arm is a function a test calls directly rather than an arm only a shallow tree reaches. `is_amend` already takes the chain. The walk needs the same seam.
- `.config/crap-baseline.json`: re-mint with `amending` at 100%.

== Out of scope

- `MAX_DEPTH`'s value. The walk's bound is correct. Only its coverage is environmental.
- The other entries a worktree run moves. Fix the one that moved, then check whether a second exists.

== Dogfood

This repository runs every leaf in a worktree, so every leaf's `just cover` runs in the deeper tree. The ratchet loosens on whichever leaf happens to re-mint first, and no leaf owns the entry.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a coverage ratchet that moves with the shell's process depth stops being a ratchet].
+ #Helps(maintainer, to: match-docs-to-code)[the baseline records what the code does, not where the gate ran].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself).
