#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Make the code-prose gate's control fixture order-independent",
  kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  links: (
    (
      task: "suggest-the-nearest-value-in-an-x-refusal.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Running `just check` in a worktree while adding a `noun` key to `[tasks.fields]`
+ 🔴 #raw(".just/scripts/check-code-prose.sh"): the control fixture compares Vale's output as one exact string, and Vale does not order its findings by file. The gate fails at random

```
check-code-prose: the control fixture gave
demo.sh:2:Prose.History
demo.sh:8:Prose.Shouting
demo.rs:1:Prose.History
demo.rs:4:Prose.History
demo.rs:5:Prose.History
demo.rs:11:Prose.Shouting
expected
demo.rs:1:Prose.History
demo.rs:4:Prose.History
demo.rs:5:Prose.History
demo.rs:11:Prose.Shouting
demo.sh:2:Prose.History
demo.sh:8:Prose.Shouting
```
The same tree passed `just lint::vale-code` on the next run.

== TO-BE

- 🟢 The control fixture sorts both sides before comparing. The gate's verdict then depends on which lines Vale read, not on the order it printed them.
- 🟢 A control that breaks still fails, because the sorted sets differ.

```
$ just lint::vale-code
$ echo $?
0
```

== Changes

- `.just/scripts/check-code-prose.sh`: sort `actual` and `expected` before the comparison, and say in the header why the order is not part of the assertion.

== Out of scope

- The rules the gate applies. Only the control fixture's comparison changes.
- The other gates' control fixtures. Each gets its own finding if it flakes.

== Dogfood

Every `just check` in this repo stops failing at random on the code-prose gate.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a gate that fails on a tree it passed a minute earlier trains a reader to re-run it instead of reading it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
