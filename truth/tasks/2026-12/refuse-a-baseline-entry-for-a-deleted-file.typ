#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Refuse a baseline entry for a deleted file",
  x-kind: "dev",
  priority: ice(
    impact: 4,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "gating", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 4),
)

== AS-IS

A deleted source file leaves CRAP and jscpd metadata behind, and every gate still passes.

+ Start at commit `2b6f9870`, which deleted `crates/mindtape/src/config/actors.rs` and its tests.
+ Run `jq` over the committed baselines.
+ 🔴 The gates pass while `.config/crap-baseline.json` still scores a function in the deleted file:

```
$ jq -r '.entries[] | select(.file | endswith("config/actors.rs")) | "\(.file):\(.line) \(.function)"' .config/crap-baseline.json
crates/mindtape/src/config/actors.rs:49 roles_of
```

+ 🔴 `.config/jscpd-baseline-reasons.json` still explains a window at `config/actors_tests.rs:43-64`, a file the tree does not hold.


== TO-BE

- 🟢 A baseline entry whose file is not in the tree fails `just check`, naming the file and the repair.
- 🟢 The repair is one command per baseline and drops the dead entry or reason, with no hand edit of a hash key.
- 🟢 The checks carry a positive control, so a matcher that finds nothing cannot report a clean baseline.
- 🟢 An entry whose file is still present passes unchanged.

```
$ just check
error: crap-baseline-check: 1 entry names a file the tree no longer holds
  crates/mindtape/src/config/actors.rs
hint: prune it: `just crap::baseline --prune`

$ just crap::baseline --prune
pruned 1 entry naming a deleted file
$ just check
check: N gates passed
```


== Changes

- `.just/scripts/crap-baseline-check.sh`: the red control first, then fail on an entry whose file is absent from the tree.
- `.just/scripts/crap-baseline.sh`: prune entries for absent files on the mint path, and add the cheap prune mode the check names.
- `.just/scripts/dry-reasons.sh` and `.just/lint.just`: compare the baseline with a fresh jscpd run, and fail when the run reports fewer fingerprints. Prune the difference with its reason in `dry-baseline`.
- `.just/scripts/repeats-gate.sh`: fail on an orphan reason, and prune it in `--mint`.
- `.config/crap-baseline.json`, `.config/jscpd-baseline.json`, `.config/jscpd-baseline-reasons.json`, `.config/jscpd-repeats-baseline.json`, `.config/jscpd-repeats-reasons.json`: the one-time prune.
- `.just/crap.just` and `.just/lint.just`: the recipe docs and the prune argument.
- `.mmz/config.yaml`: the scopes for a new script body, if the change adds one.
- `docs/contributing/coverage-crap.md` and `docs/contributing/gates.md`: the orphan check and the repair.


== Out of scope

- Reviewing every live reason, the jscpd thresholds and the CRAP metric. The task removes dead entries and stops new ones, not live policy.
- A gate that writes a tracked baseline during `just check`. The check fails and the recipe repairs.


== Dogfood

This repo deletes source files, and its three baselines are where the dead metadata collected.


== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a deletion cannot leave a green gate over a baseline that references a file the tree lacks].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).

