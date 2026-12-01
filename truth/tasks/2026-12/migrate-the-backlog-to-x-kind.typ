#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Migrate the backlog to `x-kind`",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

Every task file in the backlog writes `kind:`, and the prelude is about to stop accepting it.

+ 🔴 `truth/tasks/` holds 1200 task files, and each open one writes `kind: "feat"` or another of the eight values.
+ 🔴 `truth/prelude/2/lib.typ` declares `kind` as a core argument.
+ 🔴 `.mindtape/config.toml` declares `[tasks.fields.kind]` with `required = "!terminal"`.

```
$ grep -rl 'kind: "' truth/tasks/ | wc -l
1200
```

== Environment

- `mt` built from `main` at `9d487f2d`, on Linux.
- `truth/tasks/`, the backlog this repo reads with the in-tree `lib/`.

== TO-BE

- 🟢 Every task file writes `x-kind:`.
- 🟢 `.mindtape/config.toml` declares `[tasks.fields.x-kind]` with the same enum and the same required rule.
- 🟢 `mt check` reports every task, and `mt ls` shows the same board.

```
$ grep -rl 'kind: "' truth/tasks/ | wc -l
0
```

== Changes

- `truth/tasks/**`: `kind:` becomes `x-kind:`.
- `.mindtape/config.toml`: the field moves to `x-kind`.
- `truth/prelude/2/lib.typ`: the argument it passes.

== Rollback

Revert the commit. Every task file returns to `kind:`, and the reverted prelude accepts it.

== Out of scope

- The prelude's own change. `drop-kind-from-the-prelude` carries it.
- A project outside this repo. `let-a-project-retire-a-field` carries the allowlist.

== Dogfood

The product owner ruled that `kind` leaves the core and the prelude, and that this repo migrates its own backlog rather than leaning on the allowlist it offers adopters.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[this repo runs the practice it documents].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
