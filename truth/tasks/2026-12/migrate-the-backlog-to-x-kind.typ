#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Migrate the backlog to `x-kind`",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: done(2026, 12, 2),
)

== AS-IS

Every task file that carries a kind writes `kind:`, and the prelude is about to stop accepting it.

+ 🔴 `truth/tasks/` holds 1208 task files, and 880 write `kind:`.
+ 🔴 `truth/prelude/2/lib.typ` imports prelude/1, which pins `@local/mindtape:0.4.0`, whose `task` declares `kind`.
+ 🔴 `mindtape:tasks` declares `[tasks.fields.kind]` with `required = "!terminal"`.

```
$ grep -rl '^  kind: "' truth/tasks | wc -l
880
```

== Environment

- `mt` built from `main` at `9d487f2d`, on Linux.
- `truth/tasks/`, the backlog this repo reads with the in-tree `lib/`.

== TO-BE

- 🟢 Every task file that carries a kind writes `x-kind:`.
- 🟢 `mindtape:tasks` declares `[tasks.fields.x-kind]` with the same enum and required rule, and every pack rule reads it.
- 🟢 `mt check` reports every task, and `mt ls` shows the same board.

```
$ grep -rl '^  kind: "' truth/tasks | wc -l
0
```

== Changes

- `truth/tasks/**` and `.mindtape/templates/*.typ`: the marker field.
- `crates/mindtape/src/packs/tasks.toml`, `budget.toml` and `wip-caps.toml`: the declaration and every rule.
- `examples/api-service`, `examples/named-sets` and `examples/rules`: the declarations, templates and tasks.
- `www/generate-*.sh`, `www/utils/filter-field-notes.typ` and the filters reference: the captures and the facts.
- `crates/mindtape*/tests/` and `crates/mindtape/src/config/packs_tests_*`: the fixtures and assertions.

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
