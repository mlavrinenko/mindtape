#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Show a project declaring its own kind",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.85,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "www", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

The docs lack a project that declares an `x-` field and reaches every reader with it.

+ 🔴 `www/content/config.typ` says `x-` fields exist and never says a project must declare one before a task writes it.
+ 🔴 No example declares an `x-` field that `mt add` asks for, a filter reads, a commit rule reads and a filename template resolves.
+ 🔴 `www/content/schema.typ` leaves a task's `kind` out. The docs lack a page that states the eight commit-type values are the shared vocabulary while the field name is the project's.

```
$ ls examples/own-kind
ls: cannot access 'examples/own-kind': No such file or directory
```

== Environment

- `mt` built from `main` at `e336f86e`, on Linux.
- `examples/named-sets`, which declares `[tasks.fields.x-kind]` with an enum.

== TO-BE

- 🟢 An example declares `x-kind` and shows the four readers reaching it.
- 🟢 The example declares `[tasks.fields.x-kind]` before a task writes the name. The page then shows the declaration rule.
- 🟢 `www/content/schema.typ` says the eight commit-type values are the vocabulary `mindtape:tasks` shares, and `x-kind` is the field's name a project declares.
- 🟢 `www/content/config.typ` points at the example and states the declaration rule.

```
$ grep -rn 'x-kind' examples/own-kind/ | head -3
examples/own-kind/.mindtape/config.toml:12:[tasks.fields.x-kind]
examples/own-kind/.mindtape/config.toml:13:type = { type = "string", enum = ["feature", "chore"] }
examples/own-kind/.mindtape/config.toml:14:required = "!terminal"
```

== Changes

- `examples/own-kind/.mindtape/config.toml`: the field, its enum, its required rule, a view that filters it, a `[[commits.rules]]` entry that reads it and a `[tasks.naming]` stem that resolves it.
- `examples/own-kind/tasks/`: one task carrying `x-kind`.
- `www/content/schema.typ`: the shared values, the declared field name and the example.
- `www/content/config.typ`: the pointer and the declaration rule.
- `.just/scripts/check-examples.sh` and `Justfile`: register the example in the gate and the formatter paths.

== Out of scope

- The model change. `move-kind-out-of-the-rust-core` carries it, and this task reads `x-kind` through the ordinary field path either way.
- The declaration rule itself. `refuse-an-undeclared-x-field` carries it.

== Dogfood

The eight commit-type values served every project. `x-kind` serves a project that declares its own term, and the example shows the declaration before the write. A maintainer reading the docs sees both.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields and sees them work].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
