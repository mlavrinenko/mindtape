#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Name the wip flip in the pre-commit budget message",
  kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  links: (
    (
      task: "make-the-code-prose-gates-control-fixture-order-independent.typ",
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

+ Committing a leaf's first work commit, after `just check` and `mt wip`
+ 🔴 #raw(".githooks/pre-commit"): the two untagged task arms re-run after a `wip` flip, the hook overruns its 10 s budget, and the message blames an after hook that a `wip` flip never runs

```
pre-commit: the hook passed but took 20.4s, over its 10.0s budget.
pre-commit: a commit after `just check` must stay cheap, so a slow step is a bug.
pre-commit: per-step time:
   13012 ms  just mmz mt-check
    4786 ms  just mmz docs::vale-tasks
    2054 ms  mmz --is-fresh --tag gate
     453 ms  typstyle --check truth
      49 ms  .githooks/local-paths
pre-commit: the task arms re-ran: just mmz docs::vale-tasks just mmz mt-check
pre-commit: `mt flip` refreshes them after a status write, so a re-run here means its after hook did not (see `mt allow`).
```

`.mindtape/config.toml` runs that after hook on a close alone:

```
when = 'into("done") || into("cancelled") || into("failed")'
```

So a `wip` flip stales both arms and nothing refreshes them, and `mt allow` has nothing to approve. The commit passes on the second attempt, because the first recorded both arms.

== TO-BE

- 🟢 The documented order leaves the first work commit inside the budget, with no retry.
- 🟢 The message points at `mt allow` only when the after hook could have run.

```
$ mt wip <stem> && git commit
[prose 20ee6cc9] fix(lint): sort the code-prose control's findings
```

== Changes

- `.mindtape/config.toml`: refresh the two task arms on the flip that staled them, whatever the status.
- `.githooks/pre-commit`: point at the flip that staled the arms, not at an after hook a `wip` flip never runs.

== Out of scope

- The arms' own cost. A task write stales `mt-check` and `docs::vale-tasks`, which read `truth/tasks/**`.
- The 10 s budget. Raising it hides the cost instead of moving it to the write that caused it.

== Dogfood

Every leaf's first work commit stops failing the budget and re-running the arms.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a commit the documented order produces must not fail a gate that a retry then passes].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
