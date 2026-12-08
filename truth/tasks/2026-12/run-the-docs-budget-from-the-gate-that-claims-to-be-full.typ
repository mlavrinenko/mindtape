#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Run the docs budget from the gate that claims to be full",
  x-kind: "dev",
  x-priority: (
    impact: 3,
    confidence: 0.95,
    ease: 8,
  ),
  x-difficulty: 1,
  links: (
    (
      task: "strip-a-templates-comments-from-the-filed-task.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "tooling", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 9),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Running `just check` before closing the template comment strip
+ 🔴 #raw(".mmz/config.yaml"): the config tags `docs::budget` as a gate and it reads `CHANGELOG.md`, yet no `just check` stage runs it

```
$ just check
check: 48 gates passed (1 run, 47 cached)
$ ./target/mt-dev/debug/mt done strip-a-templates-comments-from-the-filed-task
$ mmz --is-fresh --tag gate
  mmz: `just docs::budget` is stale (inputs changed since it last passed)
  mmz: re-run each listed command under mmz (e.g. `mmz just docs::budget`) to record a pass; a standalone run is not tracked
error: gate failed: 'mmz --is-fresh --tag gate': exit 1
```


== TO-BE

- 🟢 `just check` runs `mmz just docs::budget`. A green check then leaves every gate-tagged arm fresh.
- 🟢 A `CHANGELOG.md` edit leaves the close gate fresh behind a green `just check`.

```
$ just check
check: 49 gates passed
$ ./target/mt-dev/debug/mt done <stem>
flipped <stem>: wip → done
```


== Changes

- `Justfile`: add `(mmz "docs::budget")` to `_check-build`, after `docs::check` so the two never build `www/public` at once.
- `www/gates.jq`: the gate table row for the budget arm.


== Out of scope

- The budget's cap and its script. The arm passes, and only its place in the gate is wrong.


== Dogfood

Every `mt done` in this repo closes on a gate cache that `just check` left fresh.


== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a green check leaves the close gate fresh].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code, break-rather-than-hoard).

